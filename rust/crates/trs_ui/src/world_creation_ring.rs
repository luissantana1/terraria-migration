//! `UIWorldCreation` 1027-1194 (plan 70, 8g3f): `Draw`, the special seed ring (`ResetSpecialSeedRing`,
//! `DrawSpecialSeedRingCallback`, `DrawSpecialSeedRingCallbackWithoutCondition`, `UpdateSpecialSeedRing`, `DrawSpecialSeedRing`,
//! `StripColors`, `StripWidth`) and `DrawSeedSystems`.
//!
//! The ring is a client timer ([`SeedRing`]: the phase and 61 trail points). The rainbow rod shader strip is not a sprite batch
//! draw: the draw produces its vertices as a record ([`SeedRingDraw`]) for the renderer (the shader is the renderer's, step 10).
//! The record is made where vanilla runs the callback, which is before the advanced seed button's own draw (`UIElement.Draw`
//! calls `OnDraw` first); the record carries no batch position, so the renderer draws it first. `SetupGamepadPoints` is not
//! ported (decision 127). `DrawSeedSystems` (`SeedDust.UpdateDust/DrawDust`, `SeedParticleSystem.Update/Draw`) belongs to the
//! host's effect (see [`crate::world_creation::WorldCreationOut::SecretSeedUnlockedEffect`]); this screen keeps no particle state.

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{self, DrawInput};
use crate::world_creation::{GoBackTarget, WorldCreationScreen};
use trs_present::npc_draw::hsl_to_rgb;

/// `numSteps`.
pub const NUM_STEPS: usize = 61;

/// The ring's state (`ringPoint`, `oldPos`, `oldTangent`, `specialSeedIndex`; client timer, UI only).
#[derive(Clone, Debug, PartialEq)]
pub struct SeedRing {
    pub ring_point: f32,
    pub old_pos: [[f32; 2]; NUM_STEPS],
    pub old_tangent: [[f32; 2]; NUM_STEPS],
    pub special_seed_index: i32,
}

impl Default for SeedRing {
    fn default() -> Self {
        Self { ring_point: 0.0, old_pos: [[0.0; 2]; NUM_STEPS], old_tangent: [[0.0; 2]; NUM_STEPS], special_seed_index: 0 }
    }
}

/// One `VertexStrip.AddVertexPair(positionA, positionB, uvA, uvB, color)` of the ring.
#[derive(Clone, Debug, PartialEq)]
pub struct RingVertexPair {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub uv: [f32; 3],
    pub color: [u8; 4],
}

/// The `RainbowRod` shader strip of one draw: `UseSaturation(trial)`, `UseOpacity`, the pairs, with the backsides.
#[derive(Clone, Debug, PartialEq)]
pub struct SeedRingDraw {
    pub saturation: f32,
    pub opacity: f32,
    pub pairs: Vec<RingVertexPair>,
}

/// `opacity`, `opacity2`, `trial`, `animationSpeed`, `saturation`.
const OPACITY: f32 = 0.6;
const OPACITY2: f32 = 0.5;
const TRIAL: f32 = 0.0;
const ANIMATION_SPEED: f32 = 0.5;
const SATURATION: f32 = 0.5;

/// `Utils.GetLerpValue(from, to, t, clamped: true)` for `from < to`.
fn lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

impl WorldCreationScreen {
    /// `ResetSpecialSeedRing` (1033-1037).
    pub fn reset_special_seed_ring(&mut self) {
        self.ring = SeedRing::default();
    }

    /// `Draw` (1027-1037): the go-back target is this screen again, the ring callback of the advanced seed button runs (its
    /// `OnDraw`, before the button), then the tree. `global_time` is `Main.GlobalTimeWrappedHourly`.
    pub fn draw(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.go_back_target != GoBackTarget::This {
            self.go_back_target = GoBackTarget::This;
        }
        self.ring_draw = None;
        let d = self.ui.tree.dimensions(self.nodes.advanced_seed);
        self.draw_special_seed_ring_callback([d.x, d.y, d.width, d.height], None, input.text.glyph_time);
        draw::draw_tree(&mut self.ui.tree, self.root, *input, batch)
    }

    /// `DrawSpecialSeedRingCallback` (1039-1070): only when a secret seed is entered. `button` is the advanced seed button's
    /// dimensions; `secret_seed_element` is the rectangle of the calling element when it is a `GroupOptionButton<SecretSeed>`
    /// (the secret seeds list, 8g3h). The result is [`WorldCreationScreen::ring_draw`].
    pub fn draw_special_seed_ring_callback(&mut self, button: [f32; 4], secret_seed_element: Option<[f32; 4]>, time: f32) {
        if !self.has_entered_special_seed() {
            return;
        }
        if self.ring.old_pos[0] == [0.0, 0.0] {
            for _ in 0..NUM_STEPS {
                self.update_special_seed_ring(button, secret_seed_element);
            }
        } else {
            self.ring.special_seed_index = (self.ring.special_seed_index + 1) % 4;
            if self.ring.special_seed_index % 4 == 0 {
                self.update_special_seed_ring(button, secret_seed_element);
            }
        }
        self.ring_draw = Some(self.draw_special_seed_ring(time));
    }

    /// `DrawSpecialSeedRingCallbackWithoutCondition` (1072-1090): the same without the entered-seed test, and the ring moves one
    /// step every draw.
    pub fn draw_special_seed_ring_callback_without_condition(&mut self, button: [f32; 4], secret_seed_element: Option<[f32; 4]>, time: f32) {
        if self.ring.old_pos[0] == [0.0, 0.0] {
            for _ in 0..NUM_STEPS {
                self.update_special_seed_ring(button, secret_seed_element);
            }
        } else {
            self.update_special_seed_ring(button, secret_seed_element);
        }
        self.ring_draw = Some(self.draw_special_seed_ring(time));
    }

    /// `UpdateSpecialSeedRing` (1092-1146). The rectangle is `GetDimensions().ToRectangle()` (the fields truncated) less one on
    /// each side; the integer arithmetic is C#'s.
    fn update_special_seed_ring(&mut self, button: [f32; 4], secret_seed_element: Option<[f32; 4]>) {
        let mut dims = button;
        if self.go_back_target != GoBackTarget::This {
            if let Some(r) = self.advanced_secret_seed_rect {
                dims = r;
            }
        }
        if let Some(r) = secret_seed_element {
            dims = r;
        }
        let (x, y, w, h) = (dims[0] as i32 + 1, dims[1] as i32 + 1, dims[2] as i32 - 2, dims[3] as i32 - 2);
        let num = w * 2 + h * 2;
        let num2 = num as f32 / 60.0;
        let ring = &mut self.ring;
        ring.ring_point += num2;
        if ring.ring_point >= num as f32 {
            ring.ring_point -= num as f32;
        }
        let num3 = ((w / 2 * w / 2 + h / 2 * h / 2) as f64).sqrt() as f32;
        let num4 = std::f32::consts::PI * 2.0 * ring.ring_point / num as f32;
        let mut v = [(num4 as f64).cos() as f32, (num4 as f64).sin() as f32];
        let mut v2 = [v[0] * num3, v[1] * num3];
        let num5 = v2[0].abs() / (w as f32 / 2.0);
        let num6 = v2[1].abs() / (h as f32 / 2.0);
        let d = if num5 > num6 { num5 } else { num6 };
        v2 = [v2[0] / d, v2[1] / d];
        v = [v[0] / d, v[1] / d];
        v2[0] += (x + w / 2) as f32;
        v2[1] += (y + h / 2) as f32;
        for i in (1..NUM_STEPS).rev() {
            ring.old_pos[i] = ring.old_pos[i - 1];
            ring.old_tangent[i] = ring.old_tangent[i - 1];
        }
        ring.old_pos[0] = v2;
        ring.old_tangent[0] = v;
    }

    /// `DrawSpecialSeedRing` (1148-1176): the strip's vertex pairs. The tangent is scaled by 4, or 5 while the advanced screen is
    /// the go-back target (then also the opacity is `opacity2`).
    fn draw_special_seed_ring(&self, time: f32) -> SeedRingDraw {
        let away = self.go_back_target != GoBackTarget::This;
        let num = if away { 5.0 } else { 4.0 };
        let mut pairs = Vec::new();
        for i in 0..NUM_STEPS {
            if self.ring.old_pos[i] == [0.0, 0.0] {
                break;
            }
            let p = self.ring.old_pos[i];
            let t = (i as f32 / (NUM_STEPS - 1) as f32) * 0.6;
            let mut color = hsl_to_rgb((t - time * ANIMATION_SPEED) % 1.0, SATURATION, 0.5);
            color[3] = 0;
            let width = 24.0 * lerp_value_clamped(0.0, 0.2, t);
            let tan = self.ring.old_tangent[i];
            pairs.push(RingVertexPair { a: [p[0] + tan[0] * num, p[1] + tan[1] * num], b: p, uv: [t, width / 2.0, width], color });
        }
        SeedRingDraw { saturation: TRIAL, opacity: if away { OPACITY2 } else { OPACITY }, pairs }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_creation::tests::{frame, input};

    fn screen() -> WorldCreationScreen {
        let mut s = WorldCreationScreen::new(input(false, 0));
        s.open(&frame());
        s
    }

    const BTN: [f32; 4] = [160.0, 254.0, 40.0, 40.0];

    #[test]
    fn no_ring_without_a_secret_seed() {
        let mut s = screen();
        s.draw_special_seed_ring_callback(BTN, None, 0.0);
        assert!(s.ring_draw.is_none() && s.ring.old_pos[0] == [0.0, 0.0]);
    }

    #[test]
    fn the_first_draw_fills_the_trail_with_61_steps_around_the_button() {
        let mut s = screen();
        s.state.secret_seed_texts_entered.push("x".into());
        s.draw_special_seed_ring_callback(BTN, None, 0.0);
        // The rectangle is 38 by 38 at (161, 255): perimeter 152, 152 / 60 per step, 61 steps.
        let step = 152.0f32 / 60.0;
        let mut p = 0.0f32;
        for _ in 0..61 {
            p += step;
            if p >= 152.0 {
                p -= 152.0;
            }
        }
        assert_eq!(s.ring.ring_point, p);
        let d = s.ring_draw.clone().unwrap();
        assert_eq!(d.pairs.len(), 61);
        assert_eq!((d.opacity, d.saturation), (0.6, 0.0));
        // Every point lies on the rectangle's border (centre (180, 274), half size 19).
        for q in &s.ring.old_pos {
            let (dx, dy) = ((q[0] - 180.0).abs(), (q[1] - 274.0).abs());
            assert!((dx - 19.0).abs() < 0.01 || (dy - 19.0).abs() < 0.01, "{q:?}");
        }
        // The first pair has width 0 (progress 0), the strip's last progress is 0.6 and the width 24; alpha is 0.
        assert_eq!(d.pairs[0].uv, [0.0, 0.0, 0.0]);
        assert!((d.pairs[60].uv[0] - 0.6).abs() < 1e-6 && d.pairs[60].uv[2] == 24.0);
        assert!(d.pairs.iter().all(|p| p.color[3] == 0));
        // The offset of the pair is 4 times the stored tangent.
        let (a, b, t) = (d.pairs[0].a, d.pairs[0].b, s.ring.old_tangent[0]);
        assert_eq!(a, [b[0] + t[0] * 4.0, b[1] + t[1] * 4.0]);
    }

    #[test]
    fn later_draws_move_the_ring_one_step_in_four() {
        let mut s = screen();
        s.state.secret_seed_texts_entered.push("x".into());
        s.draw_special_seed_ring_callback(BTN, None, 0.0);
        let first = s.ring.old_pos[0];
        for i in 1..=4 {
            s.draw_special_seed_ring_callback(BTN, None, 0.0);
            assert_eq!(s.ring.old_pos[0] != first, i == 4, "draw {i}");
        }
        assert_eq!(s.ring.old_pos[1], first);
        // Without the condition it moves at every draw and draws without a secret seed.
        let mut u = screen();
        u.draw_special_seed_ring_callback_without_condition(BTN, None, 0.0);
        let f = u.ring.old_pos[0];
        u.draw_special_seed_ring_callback_without_condition(BTN, None, 0.0);
        assert_ne!(u.ring.old_pos[0], f);
        assert!(u.ring_draw.is_some());
    }

    #[test]
    fn the_advanced_target_and_the_element_rectangle_change_the_ring() {
        let mut s = screen();
        s.state.secret_seed_texts_entered.push("x".into());
        s.go_back_target = GoBackTarget::Advanced;
        s.advanced_secret_seed_rect = Some([0.0, 0.0, 102.0, 52.0]);
        s.draw_special_seed_ring_callback(BTN, None, 0.0);
        let d = s.ring_draw.clone().unwrap();
        assert_eq!(d.opacity, 0.5);
        let (a, b, t) = (d.pairs[0].a, d.pairs[0].b, s.ring.old_tangent[0]);
        assert_eq!(a, [b[0] + t[0] * 5.0, b[1] + t[1] * 5.0]);
        assert!(s.ring.old_pos.iter().all(|q| (q[0] - 51.0).abs() <= 50.01 && (q[1] - 26.0).abs() <= 25.01));
        s.reset_special_seed_ring();
        s.draw_special_seed_ring_callback(BTN, Some([100.0, 100.0, 22.0, 22.0]), 0.0);
        assert!(s.ring.old_pos.iter().all(|q| (q[0] - 111.0).abs() <= 10.01 && (q[1] - 111.0).abs() <= 10.01));
    }

    #[test]
    fn draw_resets_the_go_back_target_and_runs_the_ring_before_the_tree() {
        let mut s = screen();
        s.go_back_target = GoBackTarget::Advanced;
        s.state.secret_seed_texts_entered.push("x".into());
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&DrawInput::default(), &mut batch).expect("draw");
        assert_eq!(s.go_back_target, GoBackTarget::This);
        assert_eq!(s.ring_draw.as_ref().unwrap().opacity, 0.6);
        // The colour follows the time: hue (progress - time * 0.5) % 1.
        let mut inp = DrawInput::default();
        inp.text.glyph_time = 1.0;
        s.draw(&inp, &mut batch).expect("draw");
        let c1 = s.ring_draw.as_ref().unwrap().pairs[10].color;
        s.draw(&DrawInput::default(), &mut batch).expect("draw");
        let c0 = s.ring_draw.as_ref().unwrap().pairs[10].color;
        assert_ne!(c1, c0);
    }
}
