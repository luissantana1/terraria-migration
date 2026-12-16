//! The UI dust (plan 70, 8g9c): `GameContent/UI/UIDust.cs` (296). The UI keeps its own pool of 201 dust (`dust[201]`); only the
//! first 200 are used. Slot 200 is never active: it is the vanilla fallback when the pool is full, so a write to it has no effect.
//! The two types are 6 (the small spark, `NewDust` gravity) and 267 (the golf and UI shape: no gravity, it grows and turns).
//!
//! The record is `trs_present::dust::Dust` (the same fields as vanilla's `Dust`), the colour helpers are
//! `trs_present::dust_draw` (`GetVisualScale`, `GetVisualRotation`, `GetColor`), and the random draws come from the caller's
//! presentation stream through `trs_present::dust::DustRandom` (vanilla's `Main.rand`, the 2026-12-09 rule).
//!
//! The draw needs two caller inputs that this crate cannot compute: the light at a tile (`Lighting.GetColor`) and the alpha
//! (`Dust.GetAlpha`). The alpha is the caller's closure, because it takes the `trs_world` random stream for type 327 at night
//! and `trs_ui` has no edge to `trs_world`. The caller wraps `trs_present::dust_draw::get_alpha` with its own stream.
//!
//! `Sandstorm.ShowSandstormVisuals()` in `UpdateDust` is a pure query with no effect: not called. Vanilla's `CloneDust` copies
//! from the slot it is given; with a source that is itself free, the port copies the value before the new slot is taken (the
//! vanilla object would be the new slot, a difference that only matters if the source is inactive; no pristine caller).
//!
//! No snapshot, input, CALL, command-kind or ABI change; nothing here is written to the sim.

use trs_present::dust::{Color, CustomData, Dust, DustRandom, Rect, Vec2};
use trs_present::dust_draw::{get_color, visual_rotation, visual_scale};
use trs_render::ui::{UiBatch, UiError};

use crate::draw::Tex;

/// The sprite colour of the UI draws (`[r, g, b, a]`, as `draw_at` takes it).
type Rgba = [u8; 4];

/// `UIDust.maxDust`: the usable slots.
pub const MAX_DUST: usize = 200;
/// `UIDust.dust` has 201 entries: the spare slot 200 is the fallback that `NewDust` returns when the pool is full.
pub const POOL_SLOTS: usize = 201;
/// `Images/Dust` (`TextureAssets.Dust`).
pub const DUST_TEXTURE: &str = "Images/Dust";

/// `NewDust` throws for a type other than 6 or 267 (`new Exception()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiDustError {
    BadType(i32),
}

/// The draw record of one `SpriteBatch.Draw` of `DrawDust`, in call order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiDustDraw {
    pub frame: Rect,
    pub position: Vec2,
    pub color: Color,
    pub rotation: f32,
    pub origin: [f32; 2],
    pub scale: f32,
}

/// `UIDust`: the 201-slot pool.
#[derive(Clone, Debug, PartialEq)]
pub struct UiDustPool {
    pub dust: Vec<Dust>,
}

impl Default for UiDustPool {
    fn default() -> Self {
        UiDustPool { dust: vec![Dust::default(); POOL_SLOTS] }
    }
}

/// `MathHelper.Lerp` (f32).
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Vector2.RotatedBy(radians, center)` (XNA/FNA: cos and sin in double, the result in single). Not checked against FNA.dll.
fn rotated_by(v: Vec2, radians: f32, center: Vec2) -> Vec2 {
    let c = f64::from(radians).cos();
    let s = f64::from(radians).sin();
    let x = f64::from(v.x - center.x);
    let y = f64::from(v.y - center.y);
    Vec2::new((c * x - s * y + f64::from(center.x)) as f32, (s * x + c * y + f64::from(center.y)) as f32)
}

impl UiDustPool {
    /// `Clear`: every slot is a fresh dust.
    pub fn clear(&mut self) {
        self.dust = vec![Dust::default(); POOL_SLOTS];
    }

    /// `NewDust(Position, Width, Height, Type, SpeedX, SpeedY, Alpha, newColor, Scale)`. Returns the slot: the first inactive one
    /// of 0..200, or 200 (the spare, untouched) when the pool is full. The random draws come in vanilla's order.
    #[allow(clippy::too_many_arguments)]
    pub fn new_dust<R: DustRandom + ?Sized>(&mut self, rng: &mut R, position: Vec2, width: i32, height: i32, kind: i32, speed: Vec2, alpha: i32, color: Color, scale: f32) -> Result<usize, UiDustError> {
        if kind != 6 && kind != 267 {
            return Err(UiDustError::BadType(kind));
        }
        let mut num = MAX_DUST;
        for i in 0..MAX_DUST {
            if self.dust[i].active {
                continue;
            }
            let num2 = width.max(5);
            let num3 = height.max(5);
            num = i;
            let d = &mut self.dust[i];
            d.fade_in = 0.0;
            d.active = true;
            d.kind = kind;
            d.no_gravity = false;
            d.color = color;
            d.alpha = alpha;
            d.position.x = position.x + rng.draw_max(num2 - 4) as f32 + 4.0;
            d.position.y = position.y + rng.draw_max(num3 - 4) as f32 + 4.0;
            d.velocity.x = rng.draw_range(-20, 21) as f32 * 0.1 + speed.x;
            d.velocity.y = rng.draw_range(-20, 21) as f32 * 0.1 + speed.y;
            d.frame.x = 10 * kind;
            d.frame.y = 10 * rng.draw_max(3);
            d.shader = None;
            d.custom_data = CustomData::None;
            d.no_light_emittance = false;
            d.full_bright = false;
            let mut num4 = kind;
            while num4 >= 100 {
                num4 -= 100;
                d.frame.x -= 1000;
                d.frame.y += 30;
            }
            d.frame.width = 8;
            d.frame.height = 8;
            d.rotation = 0.0;
            d.scale = 1.0 + rng.draw_range(-20, 21) as f32 * 0.01;
            d.scale *= scale;
            d.no_light = false;
            d.first_frame = true;
            if d.kind == 6 {
                d.velocity.y = rng.draw_range(-10, 6) as f32 * 0.1;
                d.velocity.x *= 0.3;
                d.scale *= 0.7;
            }
            break;
        }
        Ok(num)
    }

    /// `NewDustPerfect`: `NewDust` at 0 by 0 with the given speed and alpha, then the exact position and, if given, the velocity.
    pub fn new_dust_perfect<R: DustRandom + ?Sized>(&mut self, rng: &mut R, position: Vec2, kind: i32, velocity: Option<Vec2>, alpha: i32, color: Color, scale: f32) -> Result<usize, UiDustError> {
        let i = self.new_dust(rng, position, 0, 0, kind, Vec2::ZERO, alpha, color, scale)?;
        self.dust[i].position = position;
        if let Some(v) = velocity {
            self.dust[i].velocity = v;
        }
        Ok(i)
    }

    /// `NewDustDirect`: `NewDust`, and a velocity with a NaN becomes zero.
    #[allow(clippy::too_many_arguments)]
    pub fn new_dust_direct<R: DustRandom + ?Sized>(&mut self, rng: &mut R, position: Vec2, width: i32, height: i32, kind: i32, speed: Vec2, alpha: i32, color: Color, scale: f32) -> Result<usize, UiDustError> {
        let i = self.new_dust(rng, position, width, height, kind, speed, alpha, color, scale)?;
        let v = self.dust[i].velocity;
        if v.x.is_nan() || v.y.is_nan() {
            self.dust[i].velocity = Vec2::ZERO;
        }
        Ok(i)
    }

    /// `CloneDust(Dust rf)`: a new dust of `rf`'s type, with the fields vanilla copies (not `first_frame`, the light flags except
    /// `no_light`, or `full_bright`). The source is copied first (see the module note).
    pub fn clone_dust_of<R: DustRandom + ?Sized>(&mut self, rng: &mut R, rf: &Dust) -> Result<usize, UiDustError> {
        let rf = rf.clone();
        let i = self.new_dust(rng, rf.position, 0, 0, rf.kind, Vec2::ZERO, 0, Color::TRANSPARENT, 1.0)?;
        let d = &mut self.dust[i];
        d.position = rf.position;
        d.velocity = rf.velocity;
        d.fade_in = rf.fade_in;
        d.no_gravity = rf.no_gravity;
        d.scale = rf.scale;
        d.rotation = rf.rotation;
        d.no_light = rf.no_light;
        d.active = rf.active;
        d.kind = rf.kind;
        d.color = rf.color;
        d.alpha = rf.alpha;
        d.frame = rf.frame;
        d.shader = rf.shader;
        d.custom_data = rf.custom_data;
        Ok(i)
    }

    /// `CloneDust(int dustIndex)`.
    pub fn clone_dust<R: DustRandom + ?Sized>(&mut self, rng: &mut R, index: usize) -> Result<usize, UiDustError> {
        let rf = self.dust[index].clone();
        self.clone_dust_of(rng, &rf)
    }

    /// `QuickDust(pos, color)`: a still, glowless, gravity-free type 267 dust with `fadeIn` 1.
    pub fn quick_dust<R: DustRandom + ?Sized>(&mut self, rng: &mut R, pos: Vec2, color: Color) -> usize {
        // Type 267 is valid, so `new_dust` does not fail.
        let i = self.new_dust(rng, pos, 0, 0, 267, Vec2::ZERO, 0, Color::TRANSPARENT, 1.0).expect("type 267 is a valid UI dust");
        let d = &mut self.dust[i];
        d.position = pos;
        d.velocity = Vec2::ZERO;
        d.fade_in = 1.0;
        d.no_light = true;
        d.no_gravity = true;
        d.color = color;
        i
    }

    /// `QuickDustSmall(pos, color, floorPositionValues)`.
    pub fn quick_dust_small<R: DustRandom + ?Sized>(&mut self, rng: &mut R, pos: Vec2, color: Color, floor_position_values: bool) -> usize {
        let i = self.quick_dust(rng, pos, color);
        let d = &mut self.dust[i];
        d.fade_in = 0.0;
        d.scale = 0.35;
        if floor_position_values {
            d.position = Vec2::new(d.position.x.floor(), d.position.y.floor());
        }
        i
    }

    /// `QuickDustLine(start, end, splits, color)`: the two ends and the points at `k / splits` below 1, each at scale 0.3.
    pub fn quick_dust_line<R: DustRandom + ?Sized>(&mut self, rng: &mut R, start: Vec2, end: Vec2, splits: f32, color: Color) {
        let i = self.quick_dust(rng, start, color);
        self.dust[i].scale = 0.3;
        let i = self.quick_dust(rng, end, color);
        self.dust[i].scale = 0.3;
        let num = 1.0 / splits;
        let mut num2 = 0.0f32;
        while num2 < 1.0 {
            let p = Vec2::new(lerp(start.x, end.x, num2), lerp(start.y, end.y, num2));
            let i = self.quick_dust(rng, p, color);
            self.dust[i].scale = 0.3;
            num2 += num;
        }
    }

    /// `QuickBox(topLeft, bottomRight, divisions, color, manipulator)`: four edges of `divisions + 3` points each. The manipulator
    /// gets the pool and the slot of each new dust.
    pub fn quick_box<R: DustRandom + ?Sized>(&mut self, rng: &mut R, top_left: Vec2, bottom_right: Vec2, divisions: i32, color: Color, manip: &mut dyn FnMut(&mut UiDustPool, usize)) {
        let num = (divisions + 2) as f32;
        let mut num2 = 0.0f32;
        while num2 <= (divisions + 2) as f32 {
            let t = num2 / num;
            let i = self.quick_dust(rng, Vec2::new(lerp(top_left.x, bottom_right.x, t), top_left.y), color);
            manip(self, i);
            let i = self.quick_dust(rng, Vec2::new(lerp(top_left.x, bottom_right.x, t), bottom_right.y), color);
            manip(self, i);
            let i = self.quick_dust(rng, Vec2::new(top_left.x, lerp(top_left.y, bottom_right.y, t)), color);
            manip(self, i);
            let i = self.quick_dust(rng, Vec2::new(bottom_right.x, lerp(top_left.y, bottom_right.y, t)), color);
            manip(self, i);
            num2 += 1.0;
        }
    }

    /// `QuickCircle(center, radius, divisions, color, manipulator)`: `1 / divisions` steps of the turn, from angle 0.
    pub fn quick_circle<R: DustRandom + ?Sized>(&mut self, rng: &mut R, center: Vec2, radius: f32, divisions: i32, color: Color, manip: &mut dyn FnMut(&mut UiDustPool, usize)) {
        let num = 1.0f32 / (divisions as f32).max(1.0);
        let mut num2 = 0.0f32;
        while num2 < 1.0 {
            let num3 = num2 * (std::f32::consts::PI * 2.0);
            let mut pos = center;
            pos += rotated_by(Vec2::new(radius, 0.0), num3, Vec2::ZERO);
            let i = self.quick_dust(rng, pos, color);
            manip(self, i);
            num2 += num;
        }
    }

    /// `UpdateDust()`: every active dust moves, turns, fades and is deactivated at the end when small (the `scale > 10` check
    /// is at the start, and the motion still runs in that frame, as vanilla).
    pub fn update(&mut self) {
        for i in 0..MAX_DUST {
            let d = &mut self.dust[i];
            if !d.active {
                continue;
            }
            if d.scale > 10.0 {
                d.active = false;
            }
            d.position += d.velocity;
            if d.kind == 6 {
                if !d.no_gravity {
                    d.velocity.y += 0.05;
                }
            } else if d.kind == 267 {
                if d.velocity.x < 0.0 {
                    d.rotation -= 1.0;
                } else {
                    d.rotation += 1.0;
                }
                d.velocity.y *= 0.98;
                d.velocity.x *= 0.98;
                d.scale += 0.02;
            }
            d.velocity.x *= 0.99;
            d.rotation += d.velocity.x * 0.5;
            if d.fade_in > 0.0 && d.fade_in < 100.0 {
                d.scale += 0.03;
                if d.scale > d.fade_in {
                    d.fade_in = 0.0;
                }
            } else {
                d.scale -= 0.01;
            }
            if d.no_gravity {
                d.velocity *= 0.92;
                if d.fade_in == 0.0 {
                    d.scale -= 0.04;
                }
            }
            if d.scale < 0.1 {
                d.active = false;
            }
        }
    }

    /// `DrawDust()` as records. For each active dust: the light at its centre (`Lighting.GetColor` at the tile of
    /// `(position + 4) / 16`, white for type 6), then `alpha` (the caller's `Dust.GetAlpha`), one draw in that colour, and a
    /// second in `GetColor` when the dust has its own colour. A dust whose final colour is black is deactivated after its draw.
    pub fn draw_records(&mut self, light: &dyn Fn(i32, i32) -> Color, alpha: &dyn Fn(&Dust, Color) -> Color) -> Vec<UiDustDraw> {
        let mut out = Vec::new();
        for i in 0..MAX_DUST {
            if !self.dust[i].active {
                continue;
            }
            let d = &self.dust[i];
            let visual_scale = visual_scale(d);
            let tx = ((f64::from(d.position.x) + 4.0) as i32) / 16;
            let ty = ((f64::from(d.position.y) + 4.0) as i32) / 16;
            let mut new_color = light(tx, ty);
            if d.kind == 6 {
                new_color = Color::new(255, 255, 255, 255);
            }
            new_color = alpha(d, new_color);
            let frame = d.frame;
            let position = d.position;
            let rotation = visual_rotation(d);
            out.push(UiDustDraw { frame, position, color: new_color, rotation, origin: [4.0, 4.0], scale: visual_scale });
            if d.color != Color::TRANSPARENT {
                let c = get_color(d, new_color);
                if c != Color::TRANSPARENT {
                    out.push(UiDustDraw { frame, position, color: c, rotation, origin: [4.0, 4.0], scale: visual_scale });
                }
            }
            if new_color == Color::new(0, 0, 0, 255) {
                self.dust[i].active = false;
            }
        }
        out
    }
}

/// The draws on the batch, in record order, from `Images/Dust` (the caller's texture).
pub fn draw_ui_dust(batch: &mut UiBatch, tex: Tex, draws: &[UiDustDraw]) -> Result<(), UiError> {
    for d in draws {
        let rgba: Rgba = [d.color.r, d.color.g, d.color.b, d.color.a];
        batch.draw_at(tex.id, tex.size, Some([d.frame.x, d.frame.y, d.frame.width, d.frame.height]), [d.position.x, d.position.y], rgba, d.rotation, d.origin, [d.scale, d.scale], 0, 0.0)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test stream (a 32-bit LCG). The real stream is the caller's `UnifiedRandom`; `trs_ui` has no edge to it.
    struct Lcg(u32);

    impl Lcg {
        fn next(&mut self) -> i32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.0 >> 1) as i32
        }
    }

    impl DustRandom for Lcg {
        fn draw_max(&mut self, max: i32) -> i32 {
            self.next() % max
        }
        fn draw_range(&mut self, min: i32, max: i32) -> i32 {
            min + self.next() % (max - min)
        }
    }

    const NONE: Color = Color::TRANSPARENT;

    fn white(_: &Dust, c: Color) -> Color {
        c
    }

    #[test]
    fn only_types_6_and_267_are_made() {
        let mut p = UiDustPool::default();
        let mut r = Lcg(1);
        assert_eq!(p.new_dust(&mut r, Vec2::ZERO, 0, 0, 5, Vec2::ZERO, 0, NONE, 1.0), Err(UiDustError::BadType(5)));
        assert!(p.new_dust(&mut r, Vec2::ZERO, 0, 0, 6, Vec2::ZERO, 0, NONE, 1.0).is_ok());
    }

    #[test]
    fn the_pool_takes_200_slots_then_the_spare_200() {
        let mut p = UiDustPool::default();
        let mut r = Lcg(7);
        for want in 0..200 {
            assert_eq!(p.new_dust(&mut r, Vec2::ZERO, 0, 0, 267, Vec2::ZERO, 0, NONE, 1.0), Ok(want));
        }
        assert_eq!(p.new_dust(&mut r, Vec2::ZERO, 0, 0, 267, Vec2::ZERO, 0, NONE, 1.0), Ok(200), "full: the spare slot");
        assert!(!p.dust[200].active, "the spare is never active");
    }

    #[test]
    fn a_type_267_dust_has_the_frame_of_its_type_and_a_random_row() {
        let mut p = UiDustPool::default();
        let mut r = Lcg(3);
        for _ in 0..50 {
            let i = p.new_dust(&mut r, Vec2::ZERO, 0, 0, 267, Vec2::ZERO, 0, NONE, 1.0).unwrap();
            let d = &p.dust[i];
            assert_eq!(d.frame.x, 670, "2670 less two steps of 1000");
            assert!([60, 70, 80].contains(&d.frame.y), "60 plus 10 times a row of 0..3, got {}", d.frame.y);
            assert_eq!((d.frame.width, d.frame.height), (8, 8));
            assert!(d.first_frame && !d.no_light && d.active);
        }
    }

    #[test]
    fn a_type_6_dust_falls_slower_and_is_smaller() {
        let mut p = UiDustPool::default();
        let mut r = Lcg(5);
        for _ in 0..50 {
            let i = p.new_dust(&mut r, Vec2::ZERO, 0, 0, 6, Vec2::ZERO, 0, NONE, 1.0).unwrap();
            let d = &p.dust[i];
            assert_eq!(d.frame.x, 60);
            assert!([0, 10, 20].contains(&d.frame.y));
            assert!(d.velocity.y >= -1.0 && d.velocity.y <= 0.5, "vy {}", d.velocity.y);
            assert!(d.scale >= 0.56 - 1e-5 && d.scale <= 0.84 + 1e-5, "scale {}", d.scale);
        }
    }

    #[test]
    fn the_position_is_random_in_the_box_from_four_px_in() {
        let mut p = UiDustPool::default();
        let mut r = Lcg(9);
        for _ in 0..50 {
            let i = p.new_dust(&mut r, Vec2::new(100.0, 200.0), 20, 20, 267, Vec2::ZERO, 0, NONE, 1.0).unwrap();
            let d = &p.dust[i];
            assert!(d.position.x >= 104.0 && d.position.x <= 119.0, "x {}", d.position.x);
            assert!(d.position.y >= 204.0 && d.position.y <= 219.0, "y {}", d.position.y);
        }
    }

    #[test]
    fn a_perfect_dust_is_at_the_given_point() {
        let mut p = UiDustPool::default();
        let mut r = Lcg(11);
        let i = p.new_dust_perfect(&mut r, Vec2::new(33.0, 44.0), 267, Some(Vec2::new(1.0, -2.0)), 0, NONE, 1.0).unwrap();
        assert_eq!(p.dust[i].position, Vec2::new(33.0, 44.0));
        assert_eq!(p.dust[i].velocity, Vec2::new(1.0, -2.0));
    }

    #[test]
    fn a_still_glowless_dust_grows_then_shrinks_in_one_update() {
        let mut p = UiDustPool::default();
        p.dust[0] = Dust { active: true, kind: 267, scale: 1.0, no_gravity: true, fade_in: 0.0, ..Default::default() };
        p.update();
        let d = &p.dust[0];
        // 267: scale +0.02; no fade: -0.01; no gravity with fade 0: -0.04. Velocity 0 turns the dust by +1.
        assert!((d.scale - 0.97).abs() < 1e-6, "scale {}", d.scale);
        assert_eq!(d.rotation, 1.0);
    }

    #[test]
    fn a_small_dust_is_deactivated_below_a_tenth() {
        let mut p = UiDustPool::default();
        p.dust[0] = Dust { active: true, kind: 6, scale: 0.105, fade_in: 0.0, ..Default::default() };
        p.update();
        assert!(!p.dust[0].active);
    }

    #[test]
    fn the_quick_shapes_place_their_points() {
        let mut p = UiDustPool::default();
        let mut r = Lcg(13);
        let col = Color::new(1, 2, 3, 255);
        p.quick_dust_line(&mut r, Vec2::ZERO, Vec2::new(40.0, 0.0), 4.0, col);
        assert_eq!(p.dust.iter().filter(|d| d.active).count(), 6, "two ends and four steps at 0, 1/4, 1/2, 3/4");
        let mut q = UiDustPool::default();
        let mut hits = 0;
        q.quick_box(&mut r, Vec2::ZERO, Vec2::new(10.0, 10.0), 2, col, &mut |_, _| hits += 1);
        assert_eq!(hits, 20, "five points on each of four edges");
        let mut c = UiDustPool::default();
        let mut first = None;
        c.quick_circle(&mut r, Vec2::new(50.0, 50.0), 10.0, 8, col, &mut |pool, i| {
            if first.is_none() {
                first = Some(pool.dust[i].position);
            }
        });
        assert_eq!(c.dust.iter().filter(|d| d.active).count(), 8);
        assert_eq!(first, Some(Vec2::new(60.0, 50.0)));
    }

    #[test]
    fn draws_are_one_per_dust_and_a_second_when_it_has_its_own_colour() {
        let mut p = UiDustPool::default();
        p.dust[0] = Dust { active: true, kind: 6, scale: 1.0, position: Vec2::new(100.0, 40.0), frame: Rect { x: 60, y: 0, width: 8, height: 8 }, ..Default::default() };
        p.dust[1] = Dust { active: true, kind: 6, scale: 1.0, position: Vec2::new(100.0, 40.0), color: Color::new(10, 20, 30, 255), frame: Rect { x: 60, y: 0, width: 8, height: 8 }, ..Default::default() };
        let light = |x: i32, y: i32| {
            assert_eq!((x, y), (6, 2), "(100 + 4) / 16 and (40 + 4) / 16");
            Color::new(9, 9, 9, 255)
        };
        let out = p.draw_records(&light, &white);
        assert_eq!(out.len(), 3, "dust 0: one draw; dust 1: two");
        assert_eq!(out[0].color, Color::new(255, 255, 255, 255), "type 6 is lit white, whatever the light");
        assert_eq!(out[1].color, Color::new(255, 255, 255, 255));
        assert_eq!(out[2].color, Color::new(10, 20, 30, 255), "GetColor of the dust's own colour against white");
        assert_eq!(out[0].origin, [4.0, 4.0]);
    }

    #[test]
    fn a_black_result_deactivates_the_dust_after_its_draw() {
        let mut p = UiDustPool::default();
        p.dust[0] = Dust { active: true, kind: 267, scale: 1.0, position: Vec2::ZERO, frame: Rect::default(), ..Default::default() };
        let out = p.draw_records(&|_, _| Color::new(0, 0, 0, 255), &white);
        assert_eq!(out.len(), 1, "drawn once, then deactivated");
        assert!(!p.dust[0].active);
    }
}
