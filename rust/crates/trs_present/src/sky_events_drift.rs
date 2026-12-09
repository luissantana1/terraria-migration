//! Plan 69 (7f7b): the event skies of pristine `GameContent/Skies/` that move sprite arrays: Lantern (`LanternSky.cs`),
//! Martian (`MartianSky.cs`), Party (`PartySky.cs`) and Slime (`SlimeSky.cs`), ported literally (vanilla's float order, branch
//! order and RNG order). The shared helpers are in `sky_events.rs`.
//!
//! The RNGs: each sky's own `_random` is `rng` (vanilla's `new UnifiedRandom()`, clock-seeded: the probe seeds it, the client
//! uses a fixed seed as a stand-in). Martian's `Ufo.Random` (a static in vanilla) is `ufo_rand`; its `GenerateUfos` draws from
//! `Main.rand`, which the caller passes as `main_rand` (the probe seeds it; the client's stream is a stand-in, plan 69).
//! Party never draws: vanilla never sets its `Opacity` (`GameEffect.Opacity` stays 0), so its draw returns after the menu
//! block. The port keeps the field and the early return, so the draw stays literal.

use crate::bg_draw::{BgDraw, Dst, Sheet, WHITE};
use crate::sky_ambient::{color_mul, to_rotation_vector2, Sizes};
use crate::sky_events::{color_from_vec4, depth_band, draw_full, float_cmp, in_cull_rect, net_sort, screen_size, to_vec4};
use crate::sky_registry::{CustomSky, SkyWorld};
use trs_world::rng::UnifiedRandom;

pub const LANTERN_TEX: &str = "Images/Extra_134";
pub const UFO_TEX: [&str; 2] = ["Images/Extra_5", "Images/Extra_6"];
pub const UFO_GLOW: [&str; 2] = ["Images/Glow_90", "Images/Glow_91"];
pub const PARTY_TEX: [&str; 3] = ["Images/Extra_69", "Images/Extra_70", "Images/Extra_71"];
pub const SLIME_TEX: [&str; 4] = ["Images/Misc/Sky_Slime_1", "Images/Misc/Sky_Slime_2", "Images/Misc/Sky_Slime_3", "Images/Misc/Sky_Slime_4"];

/// `Main.screenPosition` (the camera's unscaled position) plus half the screen, `vector` in vanilla's code.
fn screen_centre(w: &SkyWorld) -> [f32; 2] {
    let (sw, sh) = screen_size(w);
    let sp = w.camera_unscaled;
    [sp[0] + (sw >> 1) as f32, sp[1] + (sh >> 1) as f32]
}

/// The vanilla x wrap of the drifting sprites: `(x + 500) % 4000`, made non-negative, then `- 500`.
fn wrap_x(x: f32) -> f32 {
    let mut p = (x + 500.0) % 4000.0;
    if p < 0.0 {
        p += 4000.0;
    }
    p - 500.0
}

/// `Vector2(0f, 2f).RotatedBy(radians)` (FNA: the double `Math.Cos`/`Math.Sin`, then the float components).
fn rotated_up(radians: f32) -> [f32; 2] {
    let (s, c) = (f64::from(radians).sin(), f64::from(radians).cos());
    [(0.0 * c - 2.0 * s) as f32, (0.0 * s + 2.0 * c) as f32]
}

/// The size of a sheet as its frame cut: `(w / cols, h / rows)`.
fn frame_of(sizes: &Sizes, tex: &str, cols: i32, rows: i32) -> (i32, i32) {
    let (w, h) = sizes.get(tex);
    (w / cols, h / rows)
}

/// One Lantern (`LanternSky.Lantern`). The texture is `Extra_134`: three frames across.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lantern {
    pub variant: i32,
    pub time_until_float: i32,
    pub time_until_float_max: i32,
    pub pos: [f32; 2],
    pub depth: f32,
    pub rotation: f32,
    pub speed: f32,
    pub active: bool,
}

/// Lantern night's sky (`LanternSky.cs`): the lanterns rise and float away, the opacity follows `LanternsUp`.
#[derive(Clone, Debug)]
pub struct LanternSky {
    pub active: bool,
    pub leaving: bool,
    pub opacity: f32,
    pub lanterns: Vec<Lantern>,
    pub lanterns_drawing: i32,
    pub rng: UnifiedRandom,
    pub sizes: Sizes,
}

impl LanternSky {
    pub fn new() -> Self {
        LanternSky { active: false, leaving: false, opacity: 0.0, lanterns: Vec::new(), lanterns_drawing: 0, rng: UnifiedRandom::new(0), sizes: Sizes::default() }
    }

    fn reset_lantern(&mut self, i: usize) {
        let n = self.lanterns.len() as f32;
        self.lanterns[i].depth = (1.0f32 - (i as f32) / n) * 4.4 + 1.6;
        self.lanterns[i].speed = -1.5 - 2.5 * (self.rng.next_double() as f32);
        self.lanterns[i].variant = self.rng.next_max(3);
        let t = ((2000 + self.rng.next_max(1200)) as f32 * 2.0) as i32;
        self.lanterns[i].time_until_float = t;
        self.lanterns[i].time_until_float_max = t;
    }

    fn generate(&mut self, w: &SkyWorld, only_missing: bool) {
        if !only_missing {
            self.lanterns = vec![Lantern::default(); w.max_tiles_y.max(0) as usize / 4];
        }
        let n = self.lanterns.len();
        let (_, sh) = screen_size(w);
        for i in 0..n {
            if !only_missing || !self.lanterns[i].active {
                let num = (w.camera_unscaled[1] as f64 * 0.7 - sh as f64) as i32;
                let min_value = (num as f64 - w.world_surface * 16.0) as i32;
                let x = self.rng.next_range(0, w.max_tiles_x) * 16;
                let y = self.rng.next_range(min_value, num);
                self.lanterns[i].pos = [x as f32, y as f32];
                self.reset_lantern(i);
                self.lanterns[i].active = true;
            }
        }
        self.lanterns_drawing = n as i32;
    }

    fn draw_lantern(&self, out: &mut Vec<BgDraw>, l: &Lantern, color: [u8; 4], depth_scale: [f32; 2], position: [f32; 2], alpha: f32, w: &SkyWorld) {
        let (fw, fh) = frame_of(&self.sizes, LANTERN_TEX, 3, 1);
        let y = to_rotation_vector2(w.global_time_wrapped_hourly % 6.0 / 6.0 * (std::f32::consts::PI * 2.0))[1];
        let num = y * 0.2 + 0.8;
        let halo = color_mul(color_mul(color_mul(color_mul([255, 255, 255, 0], self.opacity), alpha), num), 0.4);
        let src = [fw * l.variant, 0, fw, fh];
        let origin = [fw as f32 / 2.0, fh as f32 / 2.0];
        let mut num2: f32 = 0.0;
        while num2 < 1.0 {
            let v = rotated_up(std::f32::consts::PI * 2.0 * num2 + l.rotation);
            let v = [v[0] * y, v[1] * y];
            out.push(draw_full(Sheet::Event(LANTERN_TEX), Dst::Pos([position[0] + v[0], position[1] + v[1]]), Some(src), halo, l.rotation, origin, [depth_scale[0] * 2.0; 2], 0));
            num2 += 1.0 / 3.0;
        }
        out.push(draw_full(Sheet::Event(LANTERN_TEX), Dst::Pos(position), Some(src), color_mul(color, self.opacity), l.rotation, origin, [depth_scale[0] * 2.0; 2], 0));
    }
}

impl Default for LanternSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for LanternSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        if w.game_paused {
            return;
        }
        let step = (if w.lanterns_up { 1.0f32 } else { -1.0 }) * 0.01;
        self.opacity = (self.opacity + step).clamp(0.0, 1.0);
        let n = self.lanterns.len();
        for i in 0..n {
            if !self.lanterns[i].active {
                continue;
            }
            let mut num = w.wind_speed_current;
            if num == 0.0 {
                num = 0.1;
            }
            let num2 = ((self.lanterns[i].pos[0] / 120.0) as f64).sin() as f32 * 0.5;
            self.lanterns[i].pos[1] += num2 * 0.5;
            let fas = self.lanterns[i].speed * ((self.lanterns[i].time_until_float as f32) / (self.lanterns[i].time_until_float_max as f32));
            self.lanterns[i].pos[1] += fas * 0.5;
            self.lanterns[i].pos[0] += (0.1 + num) * (3.0 - self.lanterns[i].speed) * 0.5 * ((i as f32) / (n as f32) + 1.5) / 2.5;
            self.lanterns[i].rotation = num2 * (if num < 0.0 { -1.0 } else { 1.0 }) * 0.5;
            self.lanterns[i].time_until_float = (self.lanterns[i].time_until_float - 1).max(0);
            if self.lanterns[i].pos[1] < 300.0 {
                if !self.leaving {
                    self.reset_lantern(i);
                    let x = self.rng.next_range(0, w.max_tiles_x) * 16;
                    self.lanterns[i].pos = [x as f32, (w.world_surface as f32) * 16.0 + 1600.0];
                } else {
                    self.lanterns[i].active = false;
                    self.lanterns_drawing -= 1;
                }
            }
        }
        self.active = true;
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if w.game_menu && self.active {
            self.active = false;
            self.leaving = false;
            for l in self.lanterns.iter_mut() {
                l.active = false;
            }
        }
        if w.camera_unscaled[1] as f64 > w.world_surface * 16.0 || w.game_menu || self.opacity <= 0.0 {
            return;
        }
        let Some((num, num2)) = depth_band(self.lanterns.iter().map(|l| l.depth), min, max) else { return };
        let vector = screen_centre(w);
        let (sw, sh) = screen_size(w);
        let sp = w.camera_unscaled;
        for k in num..num2 {
            if !self.lanterns[k].active {
                continue;
            }
            let d = self.lanterns[k].depth;
            let mut color = [250u8, 120, 60, 120];
            let num3 = if d > 5.0 {
                0.3f32
            } else if f64::from(d) > 4.5 {
                0.4
            } else if d > 4.0 {
                0.5
            } else if f64::from(d) > 3.5 {
                0.6
            } else if d > 3.0 {
                0.7
            } else if f64::from(d) > 2.5 {
                0.8
            } else if d > 2.0 {
                0.9
            } else {
                1.0
            };
            color = color_mul(color, num3);
            let v2 = [1.0 / d, 0.9 / d];
            let v2 = [v2[0] * 1.2, v2[1] * 1.2];
            let p = self.lanterns[k].pos;
            let mut position = [(p[0] - vector[0]) * v2[0] + vector[0] - sp[0], (p[1] - vector[1]) * v2[1] + vector[1] - sp[1]];
            position[0] = wrap_x(position[0]);
            let l = self.lanterns[k];
            if in_cull_rect(sw, sh, position) {
                self.draw_lantern(out, &l, color, v2, position, num3, w);
            }
        }
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn activate(&mut self, _position: [f32; 2]) {
        // Without the world the lanterns are not built: the registry's `activate_with` builds them.
        self.active = true;
        self.leaving = false;
    }
    fn activate_with(&mut self, w: &SkyWorld, _position: [f32; 2]) {
        if self.active {
            self.leaving = false;
            self.generate(w, true);
        } else {
            self.generate(w, false);
            self.active = true;
            self.leaving = false;
        }
    }
    fn deactivate(&mut self) {
        self.leaving = true;
    }
    fn reset(&mut self) {
        self.active = false;
    }
}

/// The UFO's controller (`MartianSky.IUfoController`): the zip across the sky or the hover in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UfoCtl {
    Zip { speed: [f32; 2], ticks: i32, max_ticks: i32 },
    Hover { ticks: i32, max_ticks: i32 },
}

/// One UFO slot (`MartianSky.Ufo`): the big one (`Extra_5`, glow 90) or the small one (`Extra_6`, glow 91, half scale).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ufo {
    pub frame: i32,
    pub small: bool,
    pub position: [f32; 2],
    pub depth: f32,
    pub opacity: f32,
    pub rotation: f32,
    pub scale: f32,
    pub active: bool,
    pub ctl: Option<UfoCtl>,
}

impl Ufo {
    fn new(small: bool, depth: f32) -> Ufo {
        Ufo { frame: 0, small, position: [0.0; 2], depth, opacity: 0.0, rotation: 0.0, scale: 1.0, active: false, ctl: None }
    }

    fn tex(&self) -> &'static str {
        UFO_TEX[usize::from(self.small)]
    }
}

/// `ZipBehavior.InitializeUfo` / `HoverBehavior.InitializeUfo` and `Ufo.AssignNewBehavior` (the `Ufo.Random` draws in
/// vanilla's order).
fn assign_behavior(u: &mut Ufo, max_tiles_x: i32, r: &mut UnifiedRandom) {
    match r.next_max(2) {
        0 => {
            u.position[0] = (r.next_double() * f64::from(max_tiles_x << 4)) as f32;
            u.position[1] = (r.next_double() * 5000.0) as f32;
            u.opacity = 0.0;
            let num = (r.next_double() as f32) * 5.0 + 10.0;
            let mut num2 = r.next_double() * 0.600_000_023_841_857_9 - 0.300_000_011_920_928_96;
            u.rotation = num2 as f32;
            if r.next_max(2) == 0 {
                num2 += 3.141_592_741_012_573_2;
            }
            let speed = [(num2.cos() as f32) * num, (num2.sin() as f32) * num];
            let max_ticks = r.next_range(400, 500);
            u.ctl = Some(UfoCtl::Zip { speed, ticks: 0, max_ticks });
        }
        _ => {
            u.position[0] = (r.next_double() * f64::from(max_tiles_x << 4)) as f32;
            u.position[1] = (r.next_double() * 5000.0) as f32;
            u.opacity = 0.0;
            u.rotation = 0.0;
            let max_ticks = r.next_range(120, 240);
            u.ctl = Some(UfoCtl::Hover { ticks: 0, max_ticks });
        }
    }
}

/// `Ufo.Update()`: the controller's update on the slot. `None` (no controller) is not reachable for an active slot.
fn ufo_update(u: &mut Ufo) -> bool {
    match u.ctl {
        Some(UfoCtl::Zip { speed, mut ticks, max_ticks }) => {
            if ticks < 10 {
                u.opacity += 0.1;
            } else if ticks > max_ticks - 10 {
                u.opacity -= 0.1;
            }
            u.position[0] += speed[0];
            u.position[1] += speed[1];
            if ticks == max_ticks {
                return false;
            }
            ticks += 1;
            u.ctl = Some(UfoCtl::Zip { speed, ticks, max_ticks });
            true
        }
        Some(UfoCtl::Hover { mut ticks, max_ticks }) => {
            if ticks < 10 {
                u.opacity += 0.1;
            } else if ticks > max_ticks - 10 {
                u.opacity -= 0.1;
            }
            if ticks == max_ticks {
                return false;
            }
            ticks += 1;
            u.ctl = Some(UfoCtl::Hover { ticks, max_ticks });
            true
        }
        None => false,
    }
}

/// Martian's sky (`MartianSky.cs`): up to 256 UFOs (scaled by the world's width), each zipping or hovering, the glow.
#[derive(Clone, Debug)]
pub struct MartianSky {
    pub active: bool,
    pub leaving: bool,
    pub ufos: Vec<Ufo>,
    pub max_ufos: i32,
    pub active_ufos: i32,
    /// `Main.rand` (the generation at activation draws from it).
    pub main_rand: UnifiedRandom,
    /// `Ufo.Random` (a static in vanilla: one stream for every slot).
    pub ufo_rand: UnifiedRandom,
    pub sizes: Sizes,
}

impl MartianSky {
    pub fn new() -> Self {
        MartianSky {
            active: false,
            leaving: false,
            ufos: Vec::new(),
            max_ufos: 0,
            active_ufos: 0,
            main_rand: UnifiedRandom::new(0),
            ufo_rand: UnifiedRandom::new(0),
            sizes: Sizes::default(),
        }
    }

    fn generate(&mut self, w: &SkyWorld) {
        let num = w.max_tiles_x as f32 / 4200.0;
        self.max_ufos = (256.0 * num) as i32;
        let n = self.max_ufos.max(0) as usize;
        let num2 = (self.max_ufos >> 4).max(0) as usize;
        let mut ufos = Vec::with_capacity(n);
        for _ in 0..num2 {
            let d = (self.main_rand.next_double() as f32) * 4.0 + 6.6;
            ufos.push(Ufo::new(false, d));
        }
        for _ in num2..n {
            let d = (self.main_rand.next_double() as f32) * 5.0 + 1.6;
            let mut u = Ufo::new(true, d);
            u.scale = 0.5;
            ufos.push(u);
        }
        self.ufos = ufos;
    }
}

impl Default for MartianSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for MartianSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        if w.game_paused {
            return;
        }
        let mut num = self.active_ufos;
        for i in 0..self.ufos.len() {
            let mut u = self.ufos[i];
            if u.active {
                u.frame = (u.frame + 1) % 12;
                if !ufo_update(&mut u) {
                    if !self.leaving {
                        assign_behavior(&mut u, w.max_tiles_x, &mut self.ufo_rand);
                    } else {
                        u.active = false;
                        num -= 1;
                    }
                }
            }
            self.ufos[i] = u;
        }
        if !self.leaving && num != self.max_ufos {
            let k = num as usize;
            self.ufos[k].active = true;
            let mut u = self.ufos[k];
            assign_behavior(&mut u, w.max_tiles_x, &mut self.ufo_rand);
            self.ufos[k] = u;
            num += 1;
        }
        self.active = !self.leaving || num != 0;
        self.active_ufos = num;
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if w.camera_unscaled[1] > 10000.0 {
            return;
        }
        let Some((num, num2)) = depth_band(self.ufos.iter().map(|u| u.depth), min, max) else { return };
        let cols = to_vec4(w.color_of_the_skies);
        let color = color_from_vec4(std::array::from_fn(|i| cols[i] * 0.9 + 0.1));
        let vector = screen_centre(w);
        let (sw, sh) = screen_size(w);
        let sp = w.camera_unscaled;
        for j in num..num2 {
            let u = self.ufos[j];
            let v2 = [1.0 / u.depth, 0.9 / u.depth];
            let position = [(u.position[0] - vector[0]) * v2[0] + vector[0] - sp[0], (u.position[1] - vector[1]) * v2[1] + vector[1] - sp[1]];
            if u.active && in_cull_rect(sw, sh, position) {
                let (fw, fh) = frame_of(&self.sizes, u.tex(), 1, 3);
                let src = [0, u.frame / 4 * fh, fw, fh];
                let scale = v2[0] * 5.0 * u.scale;
                out.push(draw_full(Sheet::Event(u.tex()), Dst::Pos(position), Some(src), color_mul(color, u.opacity), u.rotation, [0.0, 0.0], [scale; 2], 0));
                out.push(draw_full(Sheet::Event(UFO_GLOW[usize::from(u.small)]), Dst::Pos(position), Some(src), color_mul(WHITE, u.opacity), u.rotation, [0.0, 0.0], [scale; 2], 0));
            }
        }
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn activate(&mut self, _position: [f32; 2]) {
        // Without the world the UFOs are not built: the registry's `activate_with` builds them.
        self.active_ufos = 0;
        self.active = true;
        self.leaving = false;
    }
    fn activate_with(&mut self, w: &SkyWorld, _position: [f32; 2]) {
        self.active_ufos = 0;
        self.generate(w);
        net_sort(&mut self.ufos, |a, b| float_cmp(b.depth, a.depth));
        self.active = true;
        self.leaving = false;
    }
    fn deactivate(&mut self) {
        self.leaving = true;
    }
    fn reset(&mut self) {
        self.active = false;
    }
}

/// One Party balloon (`PartySky.Balloon`): the texture index (0-2), the variant (3 across), the frame (of 42).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Balloon {
    pub variant: i32,
    pub pos: [f32; 2],
    pub depth: f32,
    pub speed: f32,
    pub active: bool,
    pub frame: i32,
    pub tex: usize,
}

/// Party sky (`PartySky.cs`): the balloons. Its `Opacity` is never set in vanilla, so its draw returns at the opacity check.
#[derive(Clone, Debug)]
pub struct PartySky {
    pub active: bool,
    pub leaving: bool,
    pub opacity: f32,
    pub balloons: Vec<Balloon>,
    pub balloons_drawing: i32,
    /// `PartySky.MultipleSkyWorkaroundFix` (static in vanilla).
    pub multiple_sky_workaround_fix: bool,
    pub rng: UnifiedRandom,
    pub sizes: Sizes,
}

impl PartySky {
    pub fn new() -> Self {
        PartySky {
            active: false,
            leaving: false,
            opacity: 0.0,
            balloons: Vec::new(),
            balloons_drawing: 0,
            multiple_sky_workaround_fix: false,
            rng: UnifiedRandom::new(0),
            sizes: Sizes::default(),
        }
    }

    fn reset_balloon(&mut self, w: &SkyWorld, i: usize) {
        let _ = w;
        let n = self.balloons.len() as f32;
        self.balloons[i].depth = (i as f32) / n * 1.75 + 1.6;
        self.balloons[i].speed = -1.5 - 2.5 * (self.rng.next_double() as f32);
        self.balloons[i].tex = self.rng.next_max(2) as usize;
        self.balloons[i].variant = self.rng.next_max(3);
        if self.rng.next_max(30) == 0 {
            self.balloons[i].tex = 2;
        }
    }

    fn generate(&mut self, w: &SkyWorld, only_missing: bool) {
        if !only_missing {
            self.balloons = vec![Balloon::default(); w.max_tiles_y.max(0) as usize / 4];
        }
        let n = self.balloons.len();
        let (_, sh) = screen_size(w);
        for i in 0..n {
            if !only_missing || !self.balloons[i].active {
                let num = (w.camera_unscaled[1] as f64 * 0.7 - sh as f64) as i32;
                let min_value = (num as f64 - w.world_surface * 16.0) as i32;
                let x = self.rng.next_range(0, w.max_tiles_x) * 16;
                let y = self.rng.next_range(min_value, num);
                self.balloons[i].pos = [x as f32, y as f32];
                self.reset_balloon(w, i);
                self.balloons[i].active = true;
            }
        }
        self.balloons_drawing = n as i32;
    }
}

impl Default for PartySky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for PartySky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        if !self.multiple_sky_workaround_fix && w.day_rate == 0 {
            return;
        }
        self.multiple_sky_workaround_fix = false;
        if w.game_paused {
            return;
        }
        for i in 0..self.balloons.len() {
            if !self.balloons[i].active {
                continue;
            }
            self.balloons[i].frame = (self.balloons[i].frame + 1) % 42;
            self.balloons[i].pos[1] += self.balloons[i].speed;
            self.balloons[i].pos[0] += w.wind_speed_current * (3.0 - self.balloons[i].speed);
            if !(self.balloons[i].pos[1] < 300.0) {
                continue;
            }
            if !self.leaving {
                self.reset_balloon(w, i);
                let x = self.rng.next_range(0, w.max_tiles_x) * 16;
                self.balloons[i].pos = [x as f32, (w.world_surface as f32) * 16.0 + 1600.0];
                if self.rng.next_max(30) == 0 {
                    self.balloons[i].tex = 2;
                }
            } else {
                self.balloons[i].active = false;
                self.balloons_drawing -= 1;
            }
        }
        if self.balloons_drawing == 0 {
            self.active = false;
        }
        self.active = true;
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if w.game_menu && self.active {
            self.active = false;
            self.leaving = false;
            for b in self.balloons.iter_mut() {
                b.active = false;
            }
        }
        if w.camera_unscaled[1] as f64 > w.world_surface * 16.0 || w.game_menu || self.opacity <= 0.0 {
            return;
        }
        let Some((num, num2)) = depth_band(self.balloons.iter().map(|b| b.depth), min, max) else { return };
        let vector = screen_centre(w);
        let (sw, sh) = screen_size(w);
        let sp = w.camera_unscaled;
        let cols = to_vec4(w.color_of_the_skies);
        for k in num..num2 {
            if !self.balloons[k].active {
                continue;
            }
            let b = self.balloons[k];
            let base = color_mul(color_from_vec4(std::array::from_fn(|i| cols[i] * 0.9 + 0.1)), 0.8);
            let d = b.depth;
            let mut num3 = if d > 3.0 {
                0.6f32
            } else if f64::from(d) > 2.5 {
                0.7
            } else if d > 2.0 {
                0.8
            } else if f64::from(d) > 1.5 {
                0.9
            } else {
                1.0
            };
            num3 *= 0.9;
            let color = color_mul(base, num3);
            let v2 = [1.0 / d, 0.9 / d];
            let mut position = [(b.pos[0] - vector[0]) * v2[0] + vector[0] - sp[0], (b.pos[1] - vector[1]) * v2[1] + vector[1] - sp[1]];
            position[0] = wrap_x(position[0]);
            if in_cull_rect(sw, sh, position) {
                let tex = PARTY_TEX[b.tex];
                let (fw, fh) = frame_of(&self.sizes, tex, 3, 3);
                let src = [fw * b.variant, b.frame / 14 * fh, fw, fh];
                out.push(draw_full(Sheet::Event(tex), Dst::Pos(position), Some(src), color_mul(color, self.opacity), 0.0, [0.0, 0.0], [v2[0] * 2.0; 2], 0));
            }
        }
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn activate(&mut self, _position: [f32; 2]) {
        // Without the world the balloons are not built: the registry's `activate_with` builds them.
        self.active = true;
        self.leaving = false;
    }
    fn activate_with(&mut self, w: &SkyWorld, _position: [f32; 2]) {
        if self.active {
            self.leaving = false;
            self.generate(w, true);
        } else {
            self.generate(w, false);
            self.active = true;
            self.leaving = false;
        }
    }
    fn deactivate(&mut self) {
        self.leaving = true;
    }
    fn reset(&mut self) {
        self.active = false;
    }
}

/// One Slime (`SlimeSky.Slime`): the texture index (0-3, the 3rd and 4th are the rare ones), the frame (of 24).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slime {
    pub tex: usize,
    pub pos: [f32; 2],
    pub depth: f32,
    pub speed: f32,
    pub active: bool,
    pub frame: i32,
}

/// Slime sky (`SlimeSky.cs`): slimes falling past the sky, one column per 6 tiles of world height.
#[derive(Clone, Debug)]
pub struct SlimeSky {
    pub active: bool,
    pub leaving: bool,
    pub slimes: Vec<Slime>,
    pub slimes_remaining: i32,
    pub rng: UnifiedRandom,
    pub sizes: Sizes,
}

impl SlimeSky {
    pub fn new() -> Self {
        SlimeSky { active: false, leaving: false, slimes: Vec::new(), slimes_remaining: 0, rng: UnifiedRandom::new(0), sizes: Sizes::default() }
    }

    fn generate(&mut self, w: &SkyWorld) {
        let n = w.max_tiles_y.max(0) as usize / 6;
        self.slimes = vec![Slime::default(); n];
        let (_, sh) = screen_size(w);
        for i in 0..n {
            let num = (w.camera_unscaled[1] as f64 * 0.7 - sh as f64) as i32;
            let min_value = (num as f64 - w.world_surface * 16.0) as i32;
            let x = self.rng.next_range(0, w.max_tiles_x) * 16;
            let y = self.rng.next_range(min_value, num);
            let mut s = Slime { pos: [x as f32, y as f32], ..Slime::default() };
            s.speed = 5.0 + 3.0 * (self.rng.next_double() as f32);
            s.depth = (i as f32) / (n as f32) * 1.75 + 1.6;
            s.tex = self.rng.next_max(2) as usize;
            if self.rng.next_max(60) == 0 {
                s.tex = 3;
                s.speed = 6.0 + 3.0 * (self.rng.next_double() as f32);
                s.depth += 0.5;
            } else if self.rng.next_max(30) == 0 {
                s.tex = 2;
                s.speed = 6.0 + 2.0 * (self.rng.next_double() as f32);
            }
            s.active = true;
            self.slimes[i] = s;
        }
        self.slimes_remaining = n as i32;
    }
}

impl Default for SlimeSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for SlimeSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        if w.game_paused {
            return;
        }
        let ws16 = w.world_surface * 16.0;
        for i in 0..self.slimes.len() {
            if !self.slimes[i].active {
                continue;
            }
            self.slimes[i].frame = (self.slimes[i].frame + 1) % 24;
            self.slimes[i].pos[1] += self.slimes[i].speed;
            if !(f64::from(self.slimes[i].pos[1]) > ws16) {
                continue;
            }
            if !self.leaving {
                let n = self.slimes.len();
                self.slimes[i].depth = (i as f32) / (n as f32) * 1.75 + 1.6;
                let x = self.rng.next_range(0, w.max_tiles_x) * 16;
                self.slimes[i].pos = [x as f32, -100.0];
                self.slimes[i].tex = self.rng.next_max(2) as usize;
                self.slimes[i].speed = 5.0 + 3.0 * (self.rng.next_double() as f32);
                if self.rng.next_max(60) == 0 {
                    self.slimes[i].tex = 3;
                    self.slimes[i].speed = 6.0 + 3.0 * (self.rng.next_double() as f32);
                    self.slimes[i].depth += 0.5;
                } else if self.rng.next_max(30) == 0 {
                    self.slimes[i].tex = 2;
                    self.slimes[i].speed = 6.0 + 2.0 * (self.rng.next_double() as f32);
                }
            } else {
                self.slimes[i].active = false;
                self.slimes_remaining -= 1;
            }
        }
        if self.slimes_remaining == 0 {
            self.active = false;
        }
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if w.camera_unscaled[1] > 10000.0 || w.game_menu {
            return;
        }
        let Some((num, num2)) = depth_band(self.slimes.iter().map(|s| s.depth), min, max) else { return };
        let vector = screen_centre(w);
        let (sw, sh) = screen_size(w);
        let sp = w.camera_unscaled;
        let cols = to_vec4(w.color_of_the_skies);
        for j in num..num2 {
            if !self.slimes[j].active {
                continue;
            }
            let s = self.slimes[j];
            let base = color_mul(color_from_vec4(std::array::from_fn(|i| cols[i] * 0.9 + 0.1)), 0.8);
            let d = s.depth;
            let mut num3 = if d > 3.0 {
                0.6f32
            } else if f64::from(d) > 2.5 {
                0.7
            } else if d > 2.0 {
                0.8
            } else if f64::from(d) > 1.5 {
                0.9
            } else {
                1.0
            };
            num3 *= 0.8;
            let color = color_mul(base, num3);
            let v2 = [1.0 / d, 0.9 / d];
            let mut position = [(s.pos[0] - vector[0]) * v2[0] + vector[0] - sp[0], (s.pos[1] - vector[1]) * v2[1] + vector[1] - sp[1]];
            position[0] = wrap_x(position[0]);
            if in_cull_rect(sw, sh, position) {
                let tex = SLIME_TEX[s.tex];
                let (fw, fh) = frame_of(&self.sizes, tex, 1, 4);
                let src = [0, s.frame / 6 * fh, fw, fh];
                out.push(draw_full(Sheet::Event(tex), Dst::Pos(position), Some(src), color, 0.0, [0.0, 0.0], [v2[0] * 2.0; 2], 0));
            }
        }
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn activate(&mut self, _position: [f32; 2]) {
        // Without the world the slimes are not built: the registry's `activate_with` builds them.
        self.active = true;
        self.leaving = false;
    }
    fn activate_with(&mut self, w: &SkyWorld, _position: [f32; 2]) {
        self.generate(w);
        self.active = true;
        self.leaving = false;
    }
    fn deactivate(&mut self) {
        self.leaving = true;
    }
    fn reset(&mut self) {
        self.active = false;
    }
}
