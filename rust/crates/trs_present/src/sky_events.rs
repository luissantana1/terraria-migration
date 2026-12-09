//! Plan 69 (7f7b): the event and boss skies of pristine `GameContent/Skies/`, ported literally (vanilla's float order, branch
//! order and RNG order). This file: the helpers the event skies share, Aurora (state only), Blizzard, Sandstorm, Moon Lord,
//! Nebula, Solar, Stardust and Vortex. `sky_events_drift.rs`: Lantern, Martian, Party and Slime.
//!
//! What is here, per sky (the rest of each sky's draw is listed in plan 69, "7f7b status"):
//! * Aurora (`AuroraSky.cs`): the opacity ramp and the flags. Its draw is the vertex strip under `GameShaders.Misc["Aurora"]`
//!   (a shader pass, 7g5): not ported, so the sky draws nothing here, and `ModifyTileColor` (which reads the strip's colour)
//!   is not ported either.
//! * Blizzard, Sandstorm: the ramp and the full-screen tint (`MagicPixel` fill).
//! * Moon Lord (`MoonLordSky.cs`): the player fade (`forPlayer`) and the scene intensity (the black fill, the tile colour).
//! * Nebula, Solar, Stardust, Vortex: the fade, the planet and backdrop, and the sorted sprite arrays (pillars, meteors,
//!   stars, bolts), with each sky's own draws.
//!
//! Inputs: the time step (`SkyWorld::elapsed_seconds`), the world size and surface, the camera (`camera_unscaled` is
//! `Main.screenPosition`), the textures' sizes (`Sizes`, filled by the caller), and the `SkyWorld` fields the skies read.
//! Activation takes the world (`CustomSky::activate_with`): vanilla reads `Main` there, and so does the port.
//! The sky's own `Random` (vanilla's `new UnifiedRandom()`, seeded from the clock) is `rng`: the probe seeds it, the client
//! uses a fixed seed (a stand-in, listed in plan 69).

use crate::bg_draw::{BgDraw, Dst, Sheet, WHITE};
use crate::sky_ambient::{color_mul, Sizes};
use crate::sky_registry::{CustomSky, SkyWorld};
use trs_world::rng::UnifiedRandom;

pub const BLACK: [u8; 4] = [0, 0, 0, 255];

pub const SOLAR_PLANET: &str = "Images/Misc/SolarSky/Planet";
pub const SOLAR_BG: &str = "Images/Misc/SolarSky/Background";
pub const SOLAR_METEOR: &str = "Images/Misc/SolarSky/Meteor";
pub const STAR_PLANET: &str = "Images/Misc/StarDustSky/Planet";
pub const STAR_BG: &str = "Images/Misc/StarDustSky/Background";
pub const STAR_TEX: [&str; 2] = ["Images/Misc/StarDustSky/Star 0", "Images/Misc/StarDustSky/Star 1"];
pub const VORTEX_PLANET: &str = "Images/Misc/VortexSky/Planet";
pub const VORTEX_BG: &str = "Images/Misc/VortexSky/Background";
pub const VORTEX_BOLT: &str = "Images/Misc/VortexSky/Bolt";
pub const VORTEX_FLASH: &str = "Images/Misc/VortexSky/Flash";
pub const NEBULA_PLANET: &str = "Images/Misc/NebulaSky/Planet";
pub const NEBULA_BG: &str = "Images/Misc/NebulaSky/Background";
pub const NEBULA_BEAM: &str = "Images/Misc/NebulaSky/Beam";
pub const NEBULA_ROCK: [&str; 3] = ["Images/Misc/NebulaSky/Rock_0", "Images/Misc/NebulaSky/Rock_1", "Images/Misc/NebulaSky/Rock_2"];

/// `Color` from a `Vector4` (`new Color(Vector4)`): each channel times 255, clamped to 0..255, truncated.
pub fn color_from_vec4(v: [f32; 4]) -> [u8; 4] {
    // `new Color(Vector4)`: the channel is truncated (`(byte)(c * 255)`), checked against the probe (MoonLord, Solar).
    v.map(|c| (c * 255.0).clamp(0.0, 255.0) as u8)
}

/// `Array.Sort(array, comparison)` of .NET (introsort: quicksort with median-of-three pivots, insertion sort for 16 or
/// fewer, heapsort past the depth limit). It is not stable: the order of equal keys is part of vanilla's draw order
/// (Stardust's 2,000 stars share depths). `cmp(a, b) < 0` means `a` sorts first. Follows `ArraySortHelper<T>`.
pub fn net_sort<T: Clone>(v: &mut [T], cmp: impl Fn(&T, &T) -> i32 + Copy) {
    let n = v.len();
    if n > 1 {
        let log2 = (usize::BITS - 1 - n.leading_zeros()) as i32;
        net_intro_sort(v, 2 * (log2 + 1), cmp);
    }
}

/// `CompareTo` of two floats as a sign.
pub fn float_cmp(x: f32, y: f32) -> i32 {
    if x < y {
        -1
    } else if x > y {
        1
    } else {
        0
    }
}

fn net_intro_sort<T: Clone>(keys: &mut [T], mut depth_limit: i32, cmp: impl Fn(&T, &T) -> i32 + Copy) {
    let mut partition = keys.len();
    while partition > 1 {
        if partition <= 16 {
            match partition {
                2 => net_swap_if_greater(&mut keys[..2], cmp, 0, 1),
                3 => {
                    net_swap_if_greater(&mut keys[..3], cmp, 0, 1);
                    net_swap_if_greater(&mut keys[..3], cmp, 0, 2);
                    net_swap_if_greater(&mut keys[..3], cmp, 1, 2);
                }
                _ => net_insertion_sort(&mut keys[..partition], cmp),
            }
            return;
        }
        if depth_limit == 0 {
            net_heap_sort(&mut keys[..partition], cmp);
            return;
        }
        depth_limit -= 1;
        let p = net_pick_pivot_and_partition(&mut keys[..partition], cmp);
        net_intro_sort(&mut keys[p + 1..partition], depth_limit, cmp);
        partition = p;
    }
}

fn net_swap_if_greater<T: Clone>(keys: &mut [T], cmp: impl Fn(&T, &T) -> i32, i: usize, j: usize) {
    if i != j && cmp(&keys[i], &keys[j]) > 0 {
        keys.swap(i, j);
    }
}

fn net_pick_pivot_and_partition<T: Clone>(keys: &mut [T], cmp: impl Fn(&T, &T) -> i32 + Copy) -> usize {
    let hi = keys.len() - 1;
    let middle = hi >> 1;
    net_swap_if_greater(keys, cmp, 0, middle);
    net_swap_if_greater(keys, cmp, 0, hi);
    net_swap_if_greater(keys, cmp, middle, hi);
    let pivot = keys[middle].clone();
    keys.swap(middle, hi - 1);
    let mut left = 0usize;
    let mut right = hi - 1;
    while left < right {
        loop {
            left += 1;
            if cmp(&keys[left], &pivot) >= 0 {
                break;
            }
        }
        loop {
            right -= 1;
            if cmp(&pivot, &keys[right]) >= 0 {
                break;
            }
        }
        if left >= right {
            break;
        }
        keys.swap(left, right);
    }
    if left != hi - 1 {
        keys.swap(left, hi - 1);
    }
    left
}

fn net_insertion_sort<T: Clone>(keys: &mut [T], cmp: impl Fn(&T, &T) -> i32) {
    for i in 0..keys.len() - 1 {
        let t = keys[i + 1].clone();
        let mut j = i as isize;
        while j >= 0 && cmp(&t, &keys[j as usize]) < 0 {
            keys[(j + 1) as usize] = keys[j as usize].clone();
            j -= 1;
        }
        keys[(j + 1) as usize] = t;
    }
}

fn net_heap_sort<T: Clone>(keys: &mut [T], cmp: impl Fn(&T, &T) -> i32 + Copy) {
    let n = keys.len();
    for i in (1..=n >> 1).rev() {
        net_down_heap(keys, i, n, cmp);
    }
    for i in (2..=n).rev() {
        keys.swap(0, i - 1);
        net_down_heap(keys, 1, i - 1, cmp);
    }
}

fn net_down_heap<T: Clone>(keys: &mut [T], mut i: usize, n: usize, cmp: impl Fn(&T, &T) -> i32) {
    let d = keys[i - 1].clone();
    while i <= n >> 1 {
        let mut child = 2 * i;
        if child < n && cmp(&keys[child - 1], &keys[child]) < 0 {
            child += 1;
        }
        if !(cmp(&d, &keys[child - 1]) < 0) {
            break;
        }
        keys[i - 1] = keys[child - 1].clone();
        i = child;
    }
    keys[i - 1] = d;
}

/// `Color.ToVector4()`.
pub fn to_vec4(c: [u8; 4]) -> [f32; 4] {
    c.map(|v| v as f32 / 255.0)
}

/// `Vector4.Lerp(a, b, amount)`: `a + (b - a) * amount` per component.
pub fn vec4_lerp(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The fade step of the sky ramps: `Math.Min(1f, 0.01f + f)` while active, `Math.Max(0f, f - 0.01f)` otherwise.
pub fn fade_step(fade: &mut f32, active: bool) {
    if active {
        *fade = (0.01f32 + *fade).min(1.0);
    } else {
        *fade = (*fade - 0.01f32).max(0.0);
    }
}

/// `Main.screenWidth`, `Main.screenHeight` (the probe's `maxScreenW`/`maxScreenH`).
pub fn screen_size(w: &SkyWorld) -> (i32, i32) {
    (w.screen_width, w.screen_height)
}

/// `new Rectangle(-1000, -1000, sw + 1000, sh + 1000).Contains((int)x, (int)y)`.
pub fn in_cull_rect(sw: i32, sh: i32, p: [f32; 2]) -> bool {
    let (x, y) = (p[0] as i32, p[1] as i32);
    x >= -1000 && x < -1000 + sw + 1000 && y >= -1000 && y < -1000 + sh + 1000
}

/// The vanilla depth loop over a list sorted by depth (descending): `num` is the first index with depth < max, `num2` the
/// last index visited before depth <= min (the loop runs `num..num2`). `None` when no index qualifies (`num == -1`).
pub fn depth_band(depths: impl Iterator<Item = f32>, min: f32, max: f32) -> Option<(usize, usize)> {
    let mut num: Option<usize> = None;
    let mut num2 = 0usize;
    for (i, d) in depths.enumerate() {
        if num.is_none() && d < max {
            num = Some(i);
        }
        if d <= min {
            break;
        }
        num2 = i;
    }
    num.map(|n| (n, num2))
}

/// `Draw(texture, position/rectangle, source, color, rotation, origin, scale, effects, 0f)` with every argument given.
pub fn draw_full(sheet: Sheet, dst: Dst, src: Option<[i32; 4]>, color: [u8; 4], rot: f32, origin: [f32; 2], scale: [f32; 2], fx: i32) -> BgDraw {
    BgDraw { sheet, dst, src, color, rot, origin, scale, fx, depth: 0.0, corners: None }
}

/// The sky backdrop the sun-less event skies share: the black fill, the backdrop (`Background`), and the planet, in
/// vanilla's order. `vortex_bg` is Vortex's backdrop tint, which takes the minimum before the fade (the others multiply first).
pub fn sky_backdrop(out: &mut Vec<BgDraw>, w: &SkyWorld, fade: f32, planet: &'static str, bg: &'static str, vortex_bg: bool, sizes: &Sizes) {
    let (sw, sh) = screen_size(w);
    let sp = w.camera_unscaled;
    out.push(BgDraw::rect(Sheet::BlackTile, [0, 0, sw, sh], color_mul(BLACK, fade)));
    let top = ((w.world_surface * 16.0 - f64::from(sp[1]) - 2400.0) * 0.100_000_001_490_116_12) as i32;
    let bg_tint = if vortex_bg {
        color_mul(color_mul(WHITE, ((sp[1] - 800.0) / 1000.0).min(1.0)), fade)
    } else {
        color_mul(WHITE, (((sp[1] - 800.0) / 1000.0) * fade).min(1.0))
    };
    out.push(BgDraw::rect(Sheet::Event(bg), [0, top.max(0), sw, sh], bg_tint));
    let vector = [(sw >> 1) as f32, (sh >> 1) as f32];
    let k = [w.max_tiles_x as f32 * 8.0 - sp[0], (w.world_surface as f32) / 2.0 - sp[1]];
    let v2 = [0.01 * k[0], 0.01 * k[1]];
    let pos = [vector[0] + -200.0 + v2[0], vector[1] + -200.0 + v2[1]];
    let (pw, ph) = sizes.get(planet);
    let origin = [(pw >> 1) as f32, (ph >> 1) as f32];
    let color = color_mul(color_mul(WHITE, 0.9), fade);
    out.push(draw_full(Sheet::Event(planet), Dst::Pos(pos), None, color, 0.0, origin, [1.0, 1.0], 0));
}

/// The visible flag of a fading sky: `IsActive()` is the flag, or the fade above 0.001 while the flag is off.
pub fn fading_is_active(active: bool, fade: f32) -> bool {
    if !active {
        fade > 0.001
    } else {
        true
    }
}

/// Aurora (`AuroraSky.cs`): the state and the opacity ramp. The draw is the shader pass (7g5), not ported here.
#[derive(Clone, Debug, PartialEq)]
pub struct AuroraSky {
    pub active: bool,
    pub leaving: bool,
    pub opacity: f32,
}

impl AuroraSky {
    pub fn new() -> Self {
        AuroraSky { active: false, leaving: false, opacity: 0.0 }
    }
}

impl Default for AuroraSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for AuroraSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        if w.game_paused {
            return;
        }
        let dt = w.elapsed_seconds as f32;
        if self.leaving {
            self.opacity -= dt * 0.5;
            if self.opacity < 0.0 {
                self.active = false;
                self.opacity = 0.0;
            }
        } else {
            self.opacity += dt * 0.3;
            if self.opacity > 1.0 {
                self.opacity = 1.0;
            }
        }
    }
    fn draw(&mut self, _w: &SkyWorld, _l: &dyn Fn(&str) -> bool, _min: f32, _max: f32, _out: &mut Vec<BgDraw>) {}
    fn is_active(&self) -> bool {
        self.active
    }
    fn activate(&mut self, _position: [f32; 2]) {
        self.active = true;
        self.leaving = false;
    }
    fn deactivate(&mut self) {
        self.leaving = true;
    }
    fn reset(&mut self) {
        self.opacity = 0.0;
        self.active = false;
    }
}

/// Blizzard (`BlizzardSky.cs`): the ramp (one unit of time per second) and the full-screen tint.
#[derive(Clone, Debug, PartialEq)]
pub struct BlizzardSky {
    pub active: bool,
    pub leaving: bool,
    pub opacity: f32,
}

impl BlizzardSky {
    pub fn new() -> Self {
        BlizzardSky { active: false, leaving: false, opacity: 0.0 }
    }
}

impl Default for BlizzardSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for BlizzardSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        if w.game_paused {
            return;
        }
        let dt = w.elapsed_seconds as f32;
        if self.leaving {
            self.opacity -= dt;
            if self.opacity < 0.0 {
                self.active = false;
                self.opacity = 0.0;
            }
        } else {
            self.opacity += dt;
            if self.opacity > 1.0 {
                self.opacity = 1.0;
            }
        }
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if min < 1.0 || max == f32::MAX {
            let num = (w.cloud_alpha * 2.0).min(1.0);
            let cols = to_vec4(w.color_of_the_skies);
            let base = color_from_vec4(cols);
            let color = color_mul(color_mul(color_mul(base, self.opacity), 0.7), num);
            let (sw, sh) = screen_size(w);
            out.push(BgDraw::rect(Sheet::MagicPixel, [0, 0, sw, sh], color));
        }
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn activate(&mut self, _position: [f32; 2]) {
        self.active = true;
        self.leaving = false;
    }
    fn deactivate(&mut self) {
        self.leaving = true;
    }
    fn reset(&mut self) {
        self.opacity = 0.0;
        self.active = false;
    }
}

/// Sandstorm (`SandstormSky.cs`): the ramp (the same as Blizzard's) and the tint by the storm's severity.
#[derive(Clone, Debug, PartialEq)]
pub struct SandstormSky {
    pub active: bool,
    pub leaving: bool,
    pub opacity: f32,
}

impl SandstormSky {
    pub fn new() -> Self {
        SandstormSky { active: false, leaving: false, opacity: 0.0 }
    }
}

impl Default for SandstormSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for SandstormSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        if w.game_paused {
            return;
        }
        let dt = w.elapsed_seconds as f32;
        if self.leaving {
            self.opacity -= dt;
            if self.opacity < 0.0 {
                self.active = false;
                self.opacity = 0.0;
            }
        } else {
            self.opacity += dt;
            if self.opacity > 1.0 {
                self.opacity = 1.0;
            }
        }
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if min < 1.0 || max == f32::MAX {
            let num = (w.sandstorm_severity * 1.5).min(1.0);
            let tint = to_vec4(w.color_of_the_skies);
            let v = [0.85f32 * 0.8, 0.66f32 * 0.8, 0.33f32 * 0.8, 1.0f32 * 0.8];
            let mixed = std::array::from_fn(|i| v[i] * tint[i]);
            let color = color_mul(color_mul(color_from_vec4(mixed), self.opacity), num);
            let (sw, sh) = screen_size(w);
            out.push(BgDraw::rect(Sheet::MagicPixel, [0, 0, sw, sh], color));
        }
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn activate(&mut self, _position: [f32; 2]) {
        self.active = true;
        self.leaving = false;
    }
    fn deactivate(&mut self) {
        self.leaving = true;
    }
    fn reset(&mut self) {
        self.opacity = 0.0;
        self.active = false;
    }
}

/// Moon Lord (`MoonLordSky.cs`). `for_player` is the monolith's sky (its own fade); otherwise the scene's intensity
/// (`SceneMetrics.MoonLordSkyIntensity`, read at each update: the tile colour and the black fill use the last one).
#[derive(Clone, Debug, PartialEq)]
pub struct MoonLordSky {
    pub for_player: bool,
    pub active: bool,
    pub fade: f32,
    pub scene_intensity: f32,
}

impl MoonLordSky {
    pub fn new(for_player: bool) -> Self {
        MoonLordSky { for_player, active: false, fade: 0.0, scene_intensity: 0.0 }
    }

    fn intensity(&self) -> f32 {
        if self.for_player {
            self.fade
        } else {
            self.scene_intensity
        }
    }
}

impl CustomSky for MoonLordSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        if !self.for_player {
            self.scene_intensity = w.moon_lord_sky_intensity.unwrap_or(0.0);
        }
        if self.for_player {
            fade_step(&mut self.fade, self.active);
        }
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if max >= 0.0 && min < 0.0 {
            let intensity = self.intensity();
            let (sw, sh) = screen_size(w);
            out.push(BgDraw::rect(Sheet::BlackTile, [0, 0, sw, sh], color_mul(BLACK, intensity)));
        }
    }
    fn is_active(&self) -> bool {
        if !self.active {
            self.fade > 0.001
        } else {
            true
        }
    }
    fn activate(&mut self, _position: [f32; 2]) {
        self.active = true;
        self.fade = if self.for_player { 0.002 } else { 1.0 };
    }
    fn deactivate(&mut self) {
        self.active = false;
        if !self.for_player {
            self.fade = 0.0;
        }
    }
    fn reset(&mut self) {
        self.active = false;
        self.fade = 0.0;
    }
    fn on_tile_color(&self, color: [u8; 4]) -> [u8; 4] {
        let intensity = self.intensity();
        color_from_vec4(vec4_lerp([0.5, 0.8, 1.0, 1.0], to_vec4(color), 1.0 - intensity))
    }
    fn cloud_alpha(&self) -> f32 {
        1.0 - self.fade
    }
}

/// One Nebula light pillar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pillar {
    pub pos: [f32; 2],
    pub depth: f32,
}

/// Nebula (`NebulaSky.cs`): 40 light pillars, each with its rocks rising along the beam.
#[derive(Clone, Debug)]
pub struct NebulaSky {
    pub active: bool,
    pub fade: f32,
    pub pillars: Vec<Pillar>,
    pub rng: UnifiedRandom,
    pub sizes: Sizes,
}

impl NebulaSky {
    pub fn new() -> Self {
        NebulaSky { active: false, fade: 0.0, pillars: Vec::new(), rng: UnifiedRandom::new(0), sizes: Sizes::default() }
    }
}

impl Default for NebulaSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for NebulaSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn update(&mut self, _w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        fade_step(&mut self.fade, self.active);
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if max >= f32::MAX && min < f32::MAX {
            sky_backdrop(out, w, self.fade, NEBULA_PLANET, NEBULA_BG, false, &self.sizes);
        }
        let Some((num, num2)) = depth_band(self.pillars.iter().map(|p| p.depth), min, max) else { return };
        let (sw, sh) = screen_size(w);
        let sp = w.camera_unscaled;
        let v3 = [sp[0] + (sw >> 1) as f32, sp[1] + (sh >> 1) as f32];
        let num3 = ((sp[1] - 1000.0) / 1000.0).min(1.0);
        let gt = w.global_time_wrapped_hourly;
        for j in num..num2 {
            let d = self.pillars[j].depth;
            let v4 = [1.0 / d, 0.9 / d];
            let p = self.pillars[j].pos;
            let position = [(p[0] - v3[0]) * v4[0] + v3[0] - sp[0], (p[1] - v3[1]) * v4[1] + v3[1] - sp[1]];
            if !in_cull_rect(sw, sh, position) {
                continue;
            }
            let num4 = v4[0] * 450.0;
            let beam_scale = [num4 / 70.0, num4 / 45.0];
            out.push(draw_full(
                Sheet::Event(NEBULA_BEAM),
                Dst::Pos(position),
                None,
                color_mul(color_mul(color_mul(WHITE, 0.2), num3), self.fade),
                0.0,
                [0.0, 0.0],
                beam_scale,
                0,
            ));
            let mut num5 = 0usize;
            let mut num6: f32 = 0.0;
            while num6 <= 1.0 {
                let num7 = 1.0 - (num6 + gt * 0.02 + (j as f64).sin() as f32) % 1.0;
                let rock = NEBULA_ROCK[num5];
                let (rw, rh) = self.sizes.get(rock);
                let sx = ((f64::from(num6 * 1582.0)).sin() as f32) * (num4 * 0.5) + num4 * 0.5;
                let pos2 = [position[0] + sx, position[1] + num7 * 2000.0];
                out.push(draw_full(
                    Sheet::Event(rock),
                    Dst::Pos(pos2),
                    None,
                    color_mul(color_mul(color_mul(WHITE, num7), num3), self.fade),
                    num7 * 20.0,
                    [(rw >> 1) as f32, (rh >> 1) as f32],
                    [0.9, 0.9],
                    0,
                ));
                num5 = (num5 + 1) % NEBULA_ROCK.len();
                num6 += 0.03;
            }
        }
    }
    fn is_active(&self) -> bool {
        fading_is_active(self.active, self.fade)
    }
    fn activate(&mut self, _position: [f32; 2]) {
        // Without the world the pillars are not built: the registry's `activate_with` builds them (vanilla reads Main).
        self.fade = 0.002;
        self.active = true;
    }
    fn activate_with(&mut self, w: &SkyWorld, _position: [f32; 2]) {
        self.fade = 0.002;
        self.active = true;
        self.pillars = vec![Pillar::default(); 40];
        for i in 0..self.pillars.len() {
            let mut p = Pillar::default();
            p.pos[0] = (i as f32) / (self.pillars.len() as f32) * ((w.max_tiles_x as f32) * 16.0 + 20000.0) + self.rng.next_float() * 40.0 - 20.0 - 20000.0;
            p.pos[1] = self.rng.next_float() * 200.0 - 2000.0;
            p.depth = self.rng.next_float() * 8.0 + 7.0;
            self.pillars[i] = p;
        }
        net_sort(&mut self.pillars, |a, b| float_cmp(b.depth, a.depth));
    }
    fn deactivate(&mut self) {
        self.active = false;
    }
    fn reset(&mut self) {
        self.active = false;
    }
    fn on_tile_color(&self, color: [u8; 4]) -> [u8; 4] {
        color_from_vec4(vec4_lerp(to_vec4(color), [1.0; 4], self.fade * 0.5))
    }
    fn cloud_alpha(&self) -> f32 {
        (1.0 - self.fade) * 0.3 + 0.7
    }
}

/// One Solar meteor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meteor {
    pub pos: [f32; 2],
    pub depth: f32,
    pub frame_counter: i32,
    pub scale: f32,
    pub start_x: f32,
}

/// Solar (`SolarSky.cs`): 150 meteors falling along the sky, the planet and backdrop.
#[derive(Clone, Debug)]
pub struct SolarSky {
    pub active: bool,
    pub fade: f32,
    pub meteors: Vec<Meteor>,
    pub rng: UnifiedRandom,
    pub sizes: Sizes,
}

impl SolarSky {
    pub fn new() -> Self {
        SolarSky { active: false, fade: 0.0, meteors: Vec::new(), rng: UnifiedRandom::new(0), sizes: Sizes::default() }
    }
}

impl Default for SolarSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for SolarSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn activate(&mut self, _position: [f32; 2]) {
        // Without the world the arrays are not built: the registry's `activate_with` builds them (vanilla reads Main).
        self.fade = 0.002;
        self.active = true;
    }
    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        fade_step(&mut self.fade, self.active);
        let num = 1200.0f32;
        let dt = w.elapsed_seconds as f32;
        for m in self.meteors.iter_mut() {
            m.pos[0] -= num * dt;
            m.pos[1] += num * dt;
            if f64::from(m.pos[1]) > w.world_surface * 16.0 {
                m.pos[0] = m.start_x;
                m.pos[1] = -10000.0;
            }
        }
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if max >= f32::MAX && min < f32::MAX {
            sky_backdrop(out, w, self.fade, SOLAR_PLANET, SOLAR_BG, false, &self.sizes);
        }
        let Some((num, num2)) = depth_band(self.meteors.iter().map(|m| m.depth), min, max) else { return };
        let (sw, sh) = screen_size(w);
        let sp = w.camera_unscaled;
        let num3 = ((sp[1] - 1000.0) / 1000.0).min(1.0);
        let v3 = [sp[0] + (sw >> 1) as f32, sp[1] + (sh >> 1) as f32];
        let (mw, mh) = self.sizes.get(SOLAR_METEOR);
        for j in num..num2 {
            let d = self.meteors[j].depth;
            let v4 = [1.0 / d, 0.9 / d];
            let m = self.meteors[j];
            let position = [(m.pos[0] - v3[0]) * v4[0] + v3[0] - sp[0], (m.pos[1] - v3[1]) * v4[1] + v3[1] - sp[1]];
            let num4 = m.frame_counter / 3;
            self.meteors[j].frame_counter = (m.frame_counter + 1) % 12;
            if in_cull_rect(sw, sh, position) {
                out.push(draw_full(
                    Sheet::Event(SOLAR_METEOR),
                    Dst::Pos(position),
                    Some([0, num4 * (mh / 4), mw, mh / 4]),
                    color_mul(color_mul(WHITE, num3), self.fade),
                    0.0,
                    [0.0, 0.0],
                    [v4[0] * 5.0 * m.scale; 2],
                    0,
                ));
            }
        }
    }
    fn is_active(&self) -> bool {
        fading_is_active(self.active, self.fade)
    }
    fn activate_with(&mut self, w: &SkyWorld, _position: [f32; 2]) {
        self.fade = 0.002;
        self.active = true;
        let n = 150usize;
        self.meteors = vec![Meteor::default(); n];
        for i in 0..n {
            let num = (i as f32) / (n as f32);
            let mut m = Meteor::default();
            m.pos[0] = num * ((w.max_tiles_x as f32) * 16.0) + self.rng.next_float() * 40.0 - 20.0;
            m.pos[1] = self.rng.next_float() * (0.0 - ((w.world_surface as f32) * 16.0 + 10000.0)) - 10000.0;
            if self.rng.next_max(3) != 0 {
                m.depth = self.rng.next_float() * 3.0 + 1.8;
            } else {
                m.depth = self.rng.next_float() * 5.0 + 4.8;
            }
            m.frame_counter = self.rng.next_max(12);
            m.scale = self.rng.next_float() * 0.5 + 1.0;
            m.start_x = m.pos[0];
            self.meteors[i] = m;
        }
        net_sort(&mut self.meteors, |a, b| float_cmp(b.depth, a.depth));
    }
    fn deactivate(&mut self) {
        self.active = false;
    }
    fn reset(&mut self) {
        self.active = false;
    }
    fn on_tile_color(&self, color: [u8; 4]) -> [u8; 4] {
        color_from_vec4(vec4_lerp(to_vec4(color), [1.0; 4], self.fade * 0.5))
    }
    fn cloud_alpha(&self) -> f32 {
        (1.0 - self.fade) * 0.3 + 0.7
    }
}

/// One Stardust star.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Star {
    pub pos: [f32; 2],
    pub depth: f32,
    pub texture_index: usize,
    pub sin_offset: f32,
    pub alpha_frequency: f32,
    pub alpha_amplitude: f32,
}

/// Stardust (`StardustSky.cs`): 2,000 stars (200 columns of 10) with their twinkle, the planet and backdrop.
#[derive(Clone, Debug)]
pub struct StardustSky {
    pub active: bool,
    pub fade: f32,
    pub stars: Vec<Star>,
    pub rng: UnifiedRandom,
    pub sizes: Sizes,
}

impl StardustSky {
    pub fn new() -> Self {
        StardustSky { active: false, fade: 0.0, stars: Vec::new(), rng: UnifiedRandom::new(0), sizes: Sizes::default() }
    }
}

impl Default for StardustSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for StardustSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn activate(&mut self, _position: [f32; 2]) {
        // Without the world the arrays are not built: the registry's `activate_with` builds them (vanilla reads Main).
        self.fade = 0.002;
        self.active = true;
    }
    fn update(&mut self, _w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        fade_step(&mut self.fade, self.active);
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if max >= f32::MAX && min < f32::MAX {
            sky_backdrop(out, w, self.fade, STAR_PLANET, STAR_BG, false, &self.sizes);
        }
        let Some((num, num2)) = depth_band(self.stars.iter().map(|s| s.depth), min, max) else { return };
        let (sw, sh) = screen_size(w);
        let sp = w.camera_unscaled;
        let num3 = ((sp[1] - 1000.0) / 1000.0).min(1.0);
        let v3 = [sp[0] + (sw >> 1) as f32, sp[1] + (sh >> 1) as f32];
        let gt = w.global_time_wrapped_hourly;
        for j in num..num2 {
            let s = self.stars[j];
            let v4 = [1.0 / s.depth, 1.1 / s.depth];
            let position = [(s.pos[0] - v3[0]) * v4[0] + v3[0] - sp[0], (s.pos[1] - v3[1]) * v4[1] + v3[1] - sp[1]];
            if !in_cull_rect(sw, sh, position) {
                continue;
            }
            let value0 = ((s.alpha_frequency * gt + s.sin_offset) as f64).sin() as f32;
            let mut value = value0 * s.alpha_amplitude + s.alpha_amplitude;
            let num4 = ((s.alpha_frequency * gt * 5.0 + s.sin_offset) as f64).sin() as f32 * 0.1 - 0.1;
            value = value.clamp(0.0, 1.0);
            let tex = STAR_TEX[s.texture_index];
            let (tw, th) = self.sizes.get(tex);
            let color = color_mul(color_mul(color_mul(color_mul(color_mul(WHITE, num3), value), 0.8), 1.0 - num4), self.fade);
            out.push(draw_full(
                Sheet::Event(tex),
                Dst::Pos(position),
                None,
                color,
                0.0,
                [(tw >> 1) as f32, (th >> 1) as f32],
                [(v4[0] * 0.5 + 0.5) * (value * 0.3 + 0.7); 2],
                0,
            ));
        }
    }
    fn is_active(&self) -> bool {
        fading_is_active(self.active, self.fade)
    }
    fn activate_with(&mut self, w: &SkyWorld, _position: [f32; 2]) {
        self.fade = 0.002;
        self.active = true;
        let num = 200usize;
        let num2 = 10usize;
        self.stars = vec![Star::default(); num * num2];
        let mut num3 = 0usize;
        for i in 0..num {
            let num4 = (i as f32) / (num as f32);
            for j in 0..num2 {
                let num5 = (j as f32) / (num2 as f32);
                let mut s = Star::default();
                s.pos[0] = num4 * (w.max_tiles_x as f32) * 16.0;
                s.pos[1] = num5 * ((w.world_surface as f32) * 16.0 + 2000.0) - 1000.0;
                s.depth = self.rng.next_float() * 8.0 + 1.5;
                s.texture_index = self.rng.next_max(2) as usize;
                s.sin_offset = self.rng.next_float() * 6.28;
                s.alpha_amplitude = self.rng.next_float() * 5.0;
                s.alpha_frequency = self.rng.next_float() + 1.0;
                self.stars[num3] = s;
                num3 += 1;
            }
        }
        net_sort(&mut self.stars, |a, b| float_cmp(b.depth, a.depth));
    }
    fn deactivate(&mut self) {
        self.active = false;
    }
    fn reset(&mut self) {
        self.active = false;
    }
    fn on_tile_color(&self, color: [u8; 4]) -> [u8; 4] {
        color_from_vec4(vec4_lerp(to_vec4(color), [1.0; 4], self.fade * 0.5))
    }
    fn cloud_alpha(&self) -> f32 {
        (1.0 - self.fade) * 0.3 + 0.7
    }
}

/// One Vortex lightning bolt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bolt {
    pub pos: [f32; 2],
    pub depth: f32,
    pub life: i32,
    pub alive: bool,
}

/// Vortex (`VortexSky.cs`): 500 bolt slots, one new bolt every 1-4 ticks, the planet and backdrop.
#[derive(Clone, Debug)]
pub struct VortexSky {
    pub active: bool,
    pub fade: f32,
    pub ticks_until_next_bolt: i32,
    pub bolts: Vec<Bolt>,
    pub rng: UnifiedRandom,
    pub sizes: Sizes,
}

impl VortexSky {
    pub fn new() -> Self {
        VortexSky { active: false, fade: 0.0, ticks_until_next_bolt: 0, bolts: Vec::new(), rng: UnifiedRandom::new(0), sizes: Sizes::default() }
    }
}

impl Default for VortexSky {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomSky for VortexSky {
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn activate(&mut self, _position: [f32; 2]) {
        // Without the world the arrays are not built: the registry's `activate_with` builds them (vanilla reads Main).
        self.fade = 0.002;
        self.active = true;
    }
    fn update(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
        fade_step(&mut self.fade, self.active);
        if self.ticks_until_next_bolt <= 0 {
            self.ticks_until_next_bolt = self.rng.next_range(1, 5);
            let last = self.bolts.len() - 1;
            let mut i = 0usize;
            while self.bolts[i].alive && i != last {
                i += 1;
            }
            let mut b = Bolt { alive: true, ..Bolt::default() };
            b.pos[0] = self.rng.next_float() * ((w.max_tiles_x as f32) * 16.0 + 4000.0) - 2000.0;
            b.pos[1] = self.rng.next_float() * 500.0;
            b.depth = self.rng.next_float() * 8.0 + 2.0;
            b.life = 30;
            self.bolts[i] = b;
        }
        self.ticks_until_next_bolt -= 1;
        for b in self.bolts.iter_mut() {
            if b.alive {
                b.life -= 1;
                if b.life <= 0 {
                    b.alive = false;
                }
            }
        }
    }
    fn draw(&mut self, w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
        if max >= f32::MAX && min < f32::MAX {
            sky_backdrop(out, w, self.fade, VORTEX_PLANET, VORTEX_BG, true, &self.sizes);
        }
        let (sw, sh) = screen_size(w);
        let sp = w.camera_unscaled;
        let num = ((sp[1] - 1000.0) / 1000.0).min(1.0);
        let v3 = [sp[0] + (sw >> 1) as f32, sp[1] + (sh >> 1) as f32];
        for i in 0..self.bolts.len() {
            let b = self.bolts[i];
            if !b.alive || !(b.depth > min) || !(b.depth < max) {
                continue;
            }
            let v4 = [1.0 / b.depth, 0.9 / b.depth];
            let position = [(b.pos[0] - v3[0]) * v4[0] + v3[0] - sp[0], (b.pos[1] - v3[1]) * v4[1] + v3[1] - sp[1]];
            if !in_cull_rect(sw, sh, position) {
                continue;
            }
            let mut tex = VORTEX_BOLT;
            if b.life > 26 && b.life % 2 == 0 {
                tex = VORTEX_FLASH;
            }
            let num2 = b.life as f32 / 30.0;
            let color = color_mul(color_mul(color_mul(WHITE, num), num2), self.fade);
            out.push(draw_full(Sheet::Event(tex), Dst::Pos(position), None, color, 0.0, [0.0, 0.0], [v4[0] * 5.0; 2], 0));
        }
    }
    fn is_active(&self) -> bool {
        fading_is_active(self.active, self.fade)
    }
    fn activate_with(&mut self, _w: &SkyWorld, _position: [f32; 2]) {
        self.fade = 0.002;
        self.active = true;
        self.bolts = vec![Bolt::default(); 500];
    }
    fn deactivate(&mut self) {
        self.active = false;
    }
    fn reset(&mut self) {
        self.active = false;
    }
    fn on_tile_color(&self, color: [u8; 4]) -> [u8; 4] {
        color_from_vec4(vec4_lerp(to_vec4(color), [1.0; 4], self.fade * 0.5))
    }
    fn cloud_alpha(&self) -> f32 {
        (1.0 - self.fade) * 0.3 + 0.7
    }
}
