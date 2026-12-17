//! `Main.UpdateWindyDayState` (`Main.cs` 13167-13206; plan 70, 8h6b): the two flags the music ladders read,
//! `_shouldUseWindyDayMusic` and `_shouldUseStormMusic`, and the four thresholds (`Main.cs` 68161-68164). Vanilla calls it
//! once per `Main.Update` (17379), before the world update, not from `UpdateAudio`: the caller runs [`WindyDayState::update`]
//! once per client tick and keeps the struct (client-kept, decision g6). `Main.IsItStorming` in the snapshot (v43) is
//! `storm`; the windy flag is not in the snapshot.

/// The inputs of one update.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindyInputs {
    /// `Main.cloudAlpha` (13169).
    pub cloud_alpha: f32,
    /// `Main.time` (13172) and `Main.dayTime` (13172).
    pub time: f64,
    pub day_time: bool,
    /// `Main.windSpeedTarget` (13177; not in the snapshot: the world file has it, `trs_world` `wld.rs`).
    pub wind_speed_target: f32,
    /// `Main.remixWorld` (13196).
    pub remix_world: bool,
}

/// The client-kept flags and thresholds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindyDayState {
    /// `_shouldUseWindyDayMusic` (2263).
    pub should_use_windy_day_music: bool,
    /// `_shouldUseStormMusic` (2265).
    pub should_use_storm_music: bool,
    /// `_minWind` 0.34, `_maxWind` 0.4, `_minRain` 0.4, `_maxRain` 0.5 (68161-68164).
    pub min_wind: f32,
    pub max_wind: f32,
    pub min_rain: f32,
    pub max_rain: f32,
}

impl Default for WindyDayState {
    fn default() -> WindyDayState {
        WindyDayState {
            should_use_windy_day_music: false,
            should_use_storm_music: false,
            min_wind: 0.34,
            max_wind: 0.4,
            min_rain: 0.4,
            max_rain: 0.5,
        }
    }
}

impl WindyDayState {
    /// `Main.UpdateWindyDayState`.
    pub fn update(&mut self, i: &WindyInputs) {
        if i.cloud_alpha == 0.0 {
            self.should_use_storm_music = false;
            if i.time < 10800.0 || i.time > 43200.0 || !i.day_time {
                self.should_use_windy_day_music = false;
                return;
            }
            if i.wind_speed_target.abs() < self.min_wind {
                self.should_use_windy_day_music = false;
            }
            if i.wind_speed_target.abs() >= self.max_wind {
                self.should_use_windy_day_music = true;
            }
        } else {
            if i.cloud_alpha < self.min_rain || i.wind_speed_target.abs() < self.min_wind {
                self.should_use_storm_music = false;
            } else if i.cloud_alpha >= self.max_rain && i.wind_speed_target.abs() >= self.max_wind {
                self.should_use_storm_music = true;
            }
            if i.remix_world {
                self.should_use_storm_music = false;
            } else {
                self.should_use_windy_day_music = false;
            }
        }
    }

    /// `Main.WindyEnoughForKiteDrops` (3003).
    pub fn windy_enough_for_kite_drops(&self, wind_speed_target: f32) -> bool {
        wind_speed_target.abs() >= self.max_wind
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inp(cloud: f32, time: f64, day: bool, wind: f32, remix: bool) -> WindyInputs {
        WindyInputs { cloud_alpha: cloud, time, day_time: day, wind_speed_target: wind, remix_world: remix }
    }

    #[test]
    fn clear_sky_windy_day_has_hysteresis() {
        let mut w = WindyDayState::default();
        // 13177-13184: 0.41 >= 0.4 sets it; 0.36 is between the bounds and keeps it; 0.30 < 0.34 clears it.
        w.update(&inp(0.0, 20000.0, true, 0.41, false));
        assert!(w.should_use_windy_day_music);
        w.update(&inp(0.0, 20000.0, true, -0.36, false));
        assert!(w.should_use_windy_day_music);
        w.update(&inp(0.0, 20000.0, true, 0.30, false));
        assert!(!w.should_use_windy_day_music);
        // Between the bounds from clear: stays clear.
        w.update(&inp(0.0, 20000.0, true, 0.36, false));
        assert!(!w.should_use_windy_day_music);
    }

    #[test]
    fn time_window_clears_windy_day() {
        let mut w = WindyDayState { should_use_windy_day_music: true, ..Default::default() };
        // 13172: before 10800, after 43200 and at night clear the flag and return.
        w.update(&inp(0.0, 10799.0, true, 0.5, false));
        assert!(!w.should_use_windy_day_music);
        w.update(&inp(0.0, 20000.0, true, 0.5, false));
        assert!(w.should_use_windy_day_music);
        w.update(&inp(0.0, 43201.0, true, 0.5, false));
        assert!(!w.should_use_windy_day_music);
        w.update(&inp(0.0, 20000.0, true, 0.5, false));
        w.update(&inp(0.0, 20000.0, false, 0.5, false));
        assert!(!w.should_use_windy_day_music);
        // The bounds are inclusive of 10800 and 43200 (not `<` and `>`).
        w.update(&inp(0.0, 10800.0, true, 0.5, false));
        assert!(w.should_use_windy_day_music);
        w.update(&inp(0.0, 43200.0, true, 0.5, false));
        assert!(w.should_use_windy_day_music);
    }

    #[test]
    fn storm_needs_rain_and_wind_and_clears_the_windy_flag() {
        let mut w = WindyDayState { should_use_windy_day_music: true, ..Default::default() };
        // 13188-13194: cloud 0.5 and wind 0.4 start the storm; 13202 clears the windy flag outside remix.
        w.update(&inp(0.5, 20000.0, true, 0.4, false));
        assert!(w.should_use_storm_music);
        assert!(!w.should_use_windy_day_music);
        // Cloud 0.45 is between the rain bounds: keeps it.
        w.update(&inp(0.45, 20000.0, true, 0.4, false));
        assert!(w.should_use_storm_music);
        // Wind below _minWind clears it; so does cloud below _minRain.
        w.update(&inp(0.45, 20000.0, true, 0.33, false));
        assert!(!w.should_use_storm_music);
        w.update(&inp(0.5, 20000.0, true, 0.4, false));
        w.update(&inp(0.39, 20000.0, true, 0.4, false));
        assert!(!w.should_use_storm_music);
        // Clear sky clears the storm (13171).
        w.update(&inp(0.5, 20000.0, true, 0.4, false));
        w.update(&inp(0.0, 20000.0, true, 0.1, false));
        assert!(!w.should_use_storm_music);
    }

    #[test]
    fn remix_world_never_storms_and_keeps_the_windy_flag() {
        let mut w = WindyDayState { should_use_windy_day_music: true, ..Default::default() };
        // 13196-13203: remix clears the storm flag and leaves the windy flag alone.
        w.update(&inp(0.5, 20000.0, true, 0.4, true));
        assert!(!w.should_use_storm_music);
        assert!(w.should_use_windy_day_music);
    }

    #[test]
    fn kite_drop_wind() {
        let w = WindyDayState::default();
        assert!(w.windy_enough_for_kite_drops(-0.4));
        assert!(!w.windy_enough_for_kite_drops(0.39));
    }
}
