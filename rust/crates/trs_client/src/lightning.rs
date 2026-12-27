//! `Main.lightning` (Main.cs 60005-60130): the flash value of the sky. `NewLightning` picks a speed and a decay; each tick the value
//! rises by the speed to 1, then falls by the decay to 0; while idle and at the surface the graveyard (intensity 0.9 or more)
//! starts one with 1 in 120. The thunder sound is the audio driver's and not done here.

use trs_world::rng::UnifiedRandom;

pub struct Lightning {
    rng: UnifiedRandom,
    pub value: f32,
    speed: f32,
    decay: f32,
    thunder_delay: i32,
}

impl Lightning {
    pub fn new() -> Self {
        Self { rng: UnifiedRandom::new(0x1167), value: 0.0, speed: 0.0, decay: 0.0, thunder_delay: 0 }
    }

    fn new_lightning(&mut self) {
        if !crate::look_settings::now().flashy_world {
            return;
        }
        self.thunder_delay = if self.rng.next_max(3) == 0 {
            self.rng.next_range(1, 31)
        } else if self.rng.next_max(2) == 0 {
            self.rng.next_range(31, 121)
        } else {
            self.rng.next_range(11, 61)
        };
        self.decay = self.rng.next_float() * 0.05 + 0.008;
        self.speed = self.rng.next_float() * 0.05 + 0.05;
    }

    /// `NewLightning(instant: true)`: a bolt that struck near.
    pub fn strike(&mut self) {
        self.new_lightning();
        if crate::look_settings::now().flashy_world {
            (self.speed, self.thunder_delay) = (0.2, 1);
        }
    }

    /// One tick; returns `Main.lightning`.
    pub fn tick(&mut self, graveyard: f32, near_surface: bool) -> f32 {
        if self.thunder_delay > 0 {
            self.thunder_delay -= 1;
        }
        if self.speed > 0.0 {
            self.value += self.speed;
            if self.value >= 1.0 {
                self.value = 1.0;
                self.speed = 0.0;
            }
        } else if self.value > 0.0 {
            self.value -= self.decay;
        } else if self.thunder_delay <= 0 && near_surface && graveyard >= 0.9 && self.rng.next_max(120) == 0 {
            self.new_lightning();
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flash_rises_to_one_and_falls_to_zero() {
        let mut l = Lightning::new();
        let mut peak = 0f32;
        let mut seen = false;
        for _ in 0..5000 {
            let v = l.tick(1.0, true);
            assert!((-0.06..=1.0).contains(&v));
            peak = peak.max(v);
            seen |= v > 0.0;
        }
        assert!(seen && peak >= 0.99);
    }

    #[test]
    fn no_flash_without_a_graveyard() {
        let mut l = Lightning::new();
        for _ in 0..5000 {
            assert!(l.tick(0.0, true) <= 0.0);
        }
    }
}
