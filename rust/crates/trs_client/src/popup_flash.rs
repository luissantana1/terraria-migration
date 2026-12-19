//! Plan 72, 10a.7 follow-up item 3e: `PopupText.EmitFancyFlashDust` (pristine `PopupText.cs` 442-496), the fire dust of a popup
//! with an effect at its frame 8 (`PopupText.Update`, the call before the overlap loop). Client-only: the dust is presentation
//! (vanilla's `Main.rand` draws), so it runs on the client's dust pool and cannot touch the simulation.
//!
//! The randomness is the client's own `UnifiedRandom` (not the host's stream); the dust type is 306 (vanilla's fire flash).

use std::f32::consts::PI;

use terraria_rs::unified_random::UnifiedRandom;
use trs_present::dust::{Color, Dust, Spawn, Vec2};
use trs_present::player_shampoo::BodyDust;
use trs_ui::item_popup::FlashDust;

/// `Dust.NewDustPerfect(..., 306, ...)`: the flash dust's type.
pub const FLASH_DUST: i32 = 306;

/// `Main.rand.NextFloat()` (`UnifiedRandom.NextDouble` as a float).
fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

/// `Main.rand.NextFloatDirection()`: `NextFloat() * 2 - 1`.
fn next_float_direction(rng: &mut UnifiedRandom) -> f32 {
    next_float(rng) * 2.0 - 1.0
}

/// The counts of one flash: `(bright, trailing)`. Vanilla: `6 + intensity / 2` bright dust less `4 * max(0, -3 + intensity)`
/// trailing dust (the bright count may be negative: the loops emit none); a potion emits none (both counts zero).
pub fn flash_counts(effect_intensity: i32, potion: bool) -> (i32, i32) {
    let mut num2 = 6 + effect_intensity / 2;
    let mut num3 = (-3 + effect_intensity) * 4;
    if num3 < 0 {
        num3 = 0;
    }
    num2 -= num3;
    if potion {
        num2 = 0;
        num3 = 0;
    }
    (num2, num3)
}

/// `EmitFancyFlashDust(somePopup)`: the bright dust rise from the text's lower edge (`y` by `1 + 0.4 sin`), the trailing dust
/// from its middle (`0.6 + 0.4 sin`, drifting sideways). A dust of scale 0.9 or more has a white clone (scale times 0.65, fade 1.1).
/// The draws are in vanilla's order; the clone is a copy of the dust's fields in a new slot.
pub fn emit(sink: &mut dyn BodyDust, rng: &mut UnifiedRandom, f: &FlashDust) {
    let inv = 1.0 / f.scale;
    let hitbox = [f.text_hitbox[0] * inv, f.text_hitbox[1] * inv];
    let (num2, num3) = flash_counts(f.effect_intensity, f.potion);
    let color = Color { r: f.color[0], g: f.color[1], b: f.color[2], a: f.color[3] };
    for _ in 0..num2.max(0) {
        let num4 = -0.1 + 1.2 * next_float(rng);
        let x = f.position[0] + hitbox[0] * num4;
        let y = f.position[1] + hitbox[1] * (1.0 + 0.4 * (num4 * PI).sin());
        let spawn = flash_spawn(x, y, next_float_direction(rng), color);
        let i = sink.new_dust(spawn.clone(), rng);
        let d = sink.dust(i);
        d.no_gravity = true;
        d.no_light = true;
        d.no_light_emittance = true;
        d.velocity.y += -2.0;
        d.fade_in = 1.4 * (1.0 + 0.4 * next_float(rng));
        d.scale = 0.6 + 0.4 * next_float(rng);
        if d.scale >= 0.9 {
            clone_white(sink, rng, i, &spawn, 1.1);
        }
    }
    for _ in 0..num3.max(0) {
        let num5 = -0.1 + 1.2 * next_float(rng);
        let x = f.position[0] + hitbox[0] * num5;
        let y = f.position[1] + hitbox[1] * (0.6 + 0.4 * (num5 * PI).sin());
        let spawn = flash_spawn(x, y, next_float_direction(rng), color);
        let i = sink.new_dust(spawn.clone(), rng);
        // `velocity.RotatedBy(2 pi * NextFloatDirection()).X` of the (0, dir) velocity: -dir * sin(angle).
        let angle = PI * 2.0 * next_float_direction(rng);
        let d = sink.dust(i);
        d.no_light = true;
        d.no_light_emittance = true;
        let dir = d.velocity.y;
        d.velocity.x = -dir * angle.sin();
        d.velocity.y += -2.0;
        d.fade_in = 2.4 * (1.0 + 0.4 * next_float(rng));
        d.scale = 0.6 + 0.4 * next_float(rng);
        if d.scale >= 0.9 {
            clone_white(sink, rng, i, &spawn, 1.1);
        }
    }
}

/// `NewDustPerfect(position, 306, (0, velocity_y), 0, color, 2)` as the spawn record.
fn flash_spawn(x: f32, y: f32, velocity_y: f32, color: Color) -> Spawn {
    Spawn { position: Vec2::new(x, y), width: 0, height: 0, kind: FLASH_DUST, speed_x: 0.0, speed_y: velocity_y, alpha: 0, color, scale: 2.0 }
}

/// `Dust.CloneDust(dust)` with the white colour, the scale times 0.65 and the fade-in `fade`: the copy of the dust at `i` in a new
/// slot (the slot is taken with the same spawn and then overwritten by the copy).
fn clone_white(sink: &mut dyn BodyDust, rng: &mut UnifiedRandom, i: usize, spawn: &Spawn, fade: f32) {
    let mut copy: Dust = sink.dust(i).clone();
    copy.color = Color { r: 255, g: 255, b: 255, a: 255 };
    copy.scale *= 0.65;
    copy.fade_in = fade;
    let j = sink.new_dust(spawn.clone(), rng);
    *sink.dust(j) = copy;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sink of plain dust slots for the tests (the pool is the client's; the rule is the same).
    #[derive(Default)]
    struct Sink {
        dusts: Vec<Dust>,
    }

    impl BodyDust for Sink {
        fn new_dust(&mut self, s: Spawn, _rng: &mut UnifiedRandom) -> usize {
            self.dusts.push(Dust { position: s.position, velocity: Vec2::new(s.speed_x, s.speed_y), kind: s.kind, color: s.color, scale: s.scale, alpha: s.alpha, ..Dust::default() });
            self.dusts.len() - 1
        }

        fn dust(&mut self, i: usize) -> &mut Dust {
            &mut self.dusts[i]
        }
    }

    fn popup(intensity: i32, potion: bool) -> FlashDust {
        FlashDust { position: [100.0, 200.0], text_hitbox: [40.0, 10.0], scale: 1.0, effect_intensity: intensity, potion, color: [200, 100, 50, 255] }
    }

    /// The counts at the vanilla breakpoints: intensity 0 is 6 bright and no trailing dust; 3 is 7 and 0; 5 is 0 and 8 (the bright
    /// count is cancelled by the trailing ones).
    #[test]
    fn the_counts_follow_the_intensity() {
        assert_eq!(flash_counts(0, false), (6, 0));
        assert_eq!(flash_counts(3, false), (7, 0));
        assert_eq!(flash_counts(5, false), (0, 8));
        // Vanilla's bright count goes negative here (10 - 24); the loop then emits none.
        assert_eq!(flash_counts(9, false), (-14, 24));
    }

    /// A potion emits no dust at all.
    #[test]
    fn a_potion_emits_nothing() {
        let mut sink = Sink::default();
        let mut rng = UnifiedRandom::new(7);
        emit(&mut sink, &mut rng, &popup(4, true));
        assert!(sink.dusts.is_empty());
    }

    /// The bright dust are fire dust (type 306) with no gravity; the count is at least the bright count (the white clones add more).
    #[test]
    fn the_bright_dust_are_fire_dust_without_gravity() {
        let mut sink = Sink::default();
        let mut rng = UnifiedRandom::new(7);
        emit(&mut sink, &mut rng, &popup(0, false));
        assert!(sink.dusts.len() >= 6);
        assert!(sink.dusts.iter().all(|d| d.kind == FLASH_DUST));
        assert!(sink.dusts[..6].iter().all(|d| d.no_gravity));
    }
}
