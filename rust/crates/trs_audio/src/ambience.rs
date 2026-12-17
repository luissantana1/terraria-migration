//! `Main.Ambience` (plan 70, 8h8a; `Main.cs` 13649-13693): every 15th tick, request the waterfall loop (sound 34) and
//! the lava loop (sound 35) from the ambient strengths, or the "stop" request when the strength has dropped to 0.
//!
//! The strengths and positions are CALLER values: vanilla's waterfall draw and lava draw leave them in statics, and
//! the port has neither (decision g1, part 8h8b, not built). Until 8h8b exists the caller passes zeros, which makes
//! this a no-op (no request is ever made, `playing` flags stay false).
//!
//! Output is the `SoundRequest`s for `LegacySoundPlayer::play_sound`, in vanilla order. The caller builds the
//! `LegacyEnv` for them (focus values from `focus::FocusOutputs::apply_legacy`).

use crate::env::Vec2;
use crate::legacy_player::SoundRequest;

/// Ticks between two runs (`ambientCounter < 15`, 13652).
pub const AMBIENCE_PERIOD: i32 = 15;

/// What `Main.Ambience` reads (statics set by the waterfall and lava code, the camera and the screen).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AmbienceEnv {
    /// `ambientWaterfallStrength` (13658, 13660), `ambientWaterfallX` and `Y` (13660).
    pub waterfall_strength: f32,
    pub waterfall_x: f32,
    pub waterfall_y: f32,
    /// `ambientLavaX`, `ambientLavaY` (13671, 13674-13675), `ambientLavaStrength` (13681).
    pub lava_x: f32,
    pub lava_y: f32,
    pub lava_strength: f32,
    /// `ambientLavafallX`, `ambientLavafallY` (13672, 13677-13678), `ambientLavafallStrength` (13681, 13682).
    pub lavafall_x: f32,
    pub lavafall_y: f32,
    pub lavafall_strength: f32,
    /// `Main.screenPosition` (13671, 13672), `screenWidth`, `screenHeight` (13671, 13672: integer halves).
    pub screen_position: Vec2,
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Camera.Center` (13667, 13688: the "stop" request's position).
    pub camera_center: Vec2,
}

/// Client-kept `AmbienceState` (decision g6): `ambientCounter` (2303), `_isWaterfallMusicPlaying` (2305),
/// `_isLavafallMusicPlaying` (2307).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AmbienceState {
    pub counter: i32,
    pub waterfall_playing: bool,
    pub lavafall_playing: bool,
}

/// `Main.Ambience()`. Returns the requests in the order vanilla makes them (0 to 2 of them).
pub fn ambience(state: &mut AmbienceState, env: &AmbienceEnv) -> Vec<SoundRequest> {
    let mut out = Vec::new();
    state.counter += 1;
    if state.counter < AMBIENCE_PERIOD {
        return out;
    }
    state.counter = 0;
    // `LocalPlayer.Center.ToPoint();` (13657) has no effect.

    // Waterfall (sound 34); `PlaySound(type, x, y, Style)`: the strength is the Style argument.
    if env.waterfall_strength > 0.0 {
        out.push(request(34, env.waterfall_x as i32, env.waterfall_y as i32, env.waterfall_strength as i32));
        state.waterfall_playing = true;
    } else {
        if state.waterfall_playing {
            out.push(request(34, env.camera_center.x as i32, env.camera_center.y as i32, 0));
        }
        state.waterfall_playing = false;
    }

    // Lava: the nearer of lava and lavafall (Manhattan distance to the screen centre) gives the position.
    let cx = env.screen_position.x + (env.screen_width / 2) as f32;
    let cy = env.screen_position.y + (env.screen_height / 2) as f32;
    let num = (env.lava_x - cx).abs() + (env.lava_y - cy).abs();
    let num2 = (env.lavafall_x - cx).abs() + (env.lavafall_y - cy).abs();
    let (mut x, mut y) = (env.lava_x, env.lava_y);
    if num2 < num {
        x = env.lavafall_x;
        y = env.lavafall_y;
    }
    let strength = env.lavafall_strength + env.lava_strength;
    // Vanilla starts the loop only on the lavafall strength; lava alone never plays (13682).
    if env.lavafall_strength > 0.0 {
        out.push(request(35, x as i32, y as i32, strength as i32));
        state.lavafall_playing = true;
        return out;
    }
    if state.lavafall_playing {
        out.push(request(35, env.camera_center.x as i32, env.camera_center.y as i32, 0));
    }
    state.lavafall_playing = false;
    out
}

fn request(ty: i32, x: i32, y: i32, style: i32) -> SoundRequest {
    SoundRequest { x, y, style, ..SoundRequest::new(ty) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::InstanceState;
    use crate::legacy_player::testkit::Rig;

    fn run(state: &mut AmbienceState, env: &AmbienceEnv, ticks: usize) -> Vec<(usize, SoundRequest)> {
        let mut v = Vec::new();
        for t in 0..ticks {
            for r in ambience(state, env) {
                v.push((t, r));
            }
        }
        v
    }

    fn base() -> AmbienceEnv {
        AmbienceEnv { screen_width: 1920, screen_height: 1080, camera_center: Vec2::new(960.0, 540.0), ..AmbienceEnv::default() }
    }

    #[test]
    fn cadence_is_every_15th_tick() {
        let mut s = AmbienceState::default();
        let env = AmbienceEnv { waterfall_strength: 40.0, waterfall_x: 800.0, waterfall_y: 600.0, ..base() };
        let v = run(&mut s, &env, 100);
        let ticks: Vec<usize> = v.iter().map(|(t, _)| *t).collect();
        assert_eq!(ticks, vec![14, 29, 44, 59, 74, 89]);
        assert_eq!(s.counter, 100 - 90);
        assert!(v.iter().all(|(_, r)| *r == request(34, 800, 600, 40)));
    }

    #[test]
    fn nothing_when_silent() {
        let mut s = AmbienceState::default();
        assert!(run(&mut s, &base(), 100).is_empty());
        assert_eq!(s, AmbienceState { counter: 10, ..AmbienceState::default() });
    }

    #[test]
    fn waterfall_start_then_stop_once() {
        let mut s = AmbienceState::default();
        let mut env = AmbienceEnv { waterfall_strength: 12.9, waterfall_x: 100.7, waterfall_y: 200.2, ..base() };
        let v = run(&mut s, &env, 15);
        // Truncating casts: strength 12.9 -> Style 12.
        assert_eq!(v, vec![(14, request(34, 100, 200, 12))]);
        assert!(s.waterfall_playing);
        env.waterfall_strength = 0.0;
        let v = run(&mut s, &env, 30);
        // One stop request at the camera centre with Style 0, then nothing.
        assert_eq!(v, vec![(14, request(34, 960, 540, 0))]);
        assert!(!s.waterfall_playing);
    }

    #[test]
    fn negative_strength_counts_as_none() {
        let mut s = AmbienceState { waterfall_playing: true, ..AmbienceState::default() };
        let env = AmbienceEnv { waterfall_strength: -1.0, ..base() };
        let v = run(&mut s, &env, 15);
        assert_eq!(v, vec![(14, request(34, 960, 540, 0))]);
    }

    #[test]
    fn lava_position_is_the_nearer_source() {
        // Screen centre (960, 540). Lava at distance 300, lavafall at 100: lavafall wins.
        let env = AmbienceEnv {
            lava_x: 1160.0,
            lava_y: 640.0,
            lava_strength: 5.0,
            lavafall_x: 1000.0,
            lavafall_y: 600.0,
            lavafall_strength: 7.0,
            ..base()
        };
        let mut s = AmbienceState::default();
        let v = run(&mut s, &env, 15);
        assert_eq!(v, vec![(14, request(35, 1000, 600, 12))]);
        assert!(s.lavafall_playing);
        // Tie or lava nearer: the lava position, strengths still summed.
        let env2 = AmbienceEnv { lavafall_x: 1160.0, lavafall_y: 640.0, ..env };
        let mut s = AmbienceState::default();
        assert_eq!(run(&mut s, &env2, 15), vec![(14, request(35, 1160, 640, 12))]);
    }

    #[test]
    fn lava_alone_never_plays_and_stop_follows_lavafall() {
        let mut s = AmbienceState::default();
        let env = AmbienceEnv { lava_strength: 30.0, lava_x: 1.0, lava_y: 2.0, ..base() };
        assert!(run(&mut s, &env, 100).is_empty());
        assert!(!s.lavafall_playing);
        // Lavafall on, then off: one stop request at the camera centre.
        let mut s = AmbienceState::default();
        let on = AmbienceEnv { lavafall_strength: 3.0, lavafall_x: 10.0, lavafall_y: 20.0, ..base() };
        assert_eq!(run(&mut s, &on, 15), vec![(14, request(35, 10, 20, 3))]);
        let off = AmbienceEnv { lava_strength: 30.0, ..base() };
        assert_eq!(run(&mut s, &off, 30), vec![(14, request(35, 960, 540, 0))]);
        assert!(!s.lavafall_playing);
    }

    #[test]
    fn both_in_vanilla_order_and_integer_half_screen() {
        // Odd screen size: the halves are integer divisions (1081 / 2 = 540).
        let env = AmbienceEnv {
            waterfall_strength: 1.0,
            waterfall_x: 5.0,
            waterfall_y: 6.0,
            lavafall_strength: 2.0,
            lavafall_x: 7.0,
            lavafall_y: 8.0,
            screen_position: Vec2::new(10.0, 20.0),
            screen_width: 1921,
            screen_height: 1081,
            ..base()
        };
        let mut s = AmbienceState::default();
        let v = run(&mut s, &env, 15);
        assert_eq!(v, vec![(14, request(34, 5, 6, 1)), (14, request(35, 7, 8, 2))]);
        // Stop both in one run: waterfall first, then lava.
        let off = base();
        let v = run(&mut s, &off, 15);
        assert_eq!(v, vec![(14, request(34, 960, 540, 0)), (14, request(35, 960, 540, 0))]);
    }

    /// The requests drive the real legacy player: start, retune, stop (arms 34 and 35 of 8h4b).
    #[test]
    fn requests_reach_the_legacy_player() {
        let mut rig = Rig::new();
        rig.env.listener.camera_center = Vec2::new(960.0, 540.0);
        let mut s = AmbienceState::default();
        let env = AmbienceEnv { waterfall_strength: 50.0, waterfall_x: 960.0, waterfall_y: 540.0, ..base() };
        let reqs = run(&mut s, &env, 15);
        let id = rig.play(reqs[0].1).expect("waterfall loop starts");
        assert_eq!(rig.asset_of(id), "Sounds/Liquid_0");
        assert_eq!(rig.be.get(id).state, InstanceState::Playing);
        let stop = run(&mut s, &AmbienceEnv { waterfall_strength: 0.0, ..env }, 15);
        rig.play(stop[0].1);
        assert_eq!(rig.be.get(id).state, InstanceState::Stopped);
    }
}
