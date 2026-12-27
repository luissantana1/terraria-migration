//! `LightingEngine` (the scan, decay rates, per-frame lights, blur and present) and `Lighting`'s colour helpers
//! (`GetColor`, `GetCornerColors`, `GetColor9Slice`), on the CPU: the reference the GPU path must match.
//!
//! Vanilla spreads the work over four frames (minimap export, scene metrics, scan, blur + present). [`Engine::frame`]
//! keeps that cadence; [`Engine::scan`] and [`Engine::blur_and_present`] run the two lighting stages directly.

use super::map::LightMap;
use super::scanner::Scanner;
use super::legacy::{Legacy, LightMode};
use super::LightEnv;
use crate::draw::DrawEnv;
use crate::World;

/// `LightingEngine.AREA_PADDING`: the scan covers the screen area grown by this many tiles.
pub const AREA_PADDING: i32 = 28;
/// `NON_VISIBLE_PADDING`: the blur's sweeps start this far inside the map's far edges.
pub const NON_VISIBLE_PADDING: usize = 18;
/// `Lighting.GlobalBrightness` (1.2; 1 when blind).
pub const GLOBAL_BRIGHTNESS: f32 = 1.2;

/// A tile rectangle (x, y, width, height), as XNA's `Rectangle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

pub struct Engine {
    pub scanner: Scanner,
    pub working: LightMap,
    pub active: LightMap,
    pub working_area: Rect,
    pub active_area: Rect,
    /// `AddLight` calls since the last blur: (x, y, colour) (vanilla's `_perFrameLights`).
    pub per_frame_lights: Vec<(i32, i32, [f32; 3])>,
    /// The list of the last game update (vanilla's `_oldPerFrameLights`): applied on every blur until the next update's
    /// lights replace it (plan 69, 7g6 s4; `LightingEngine.ApplyPerFrameLights`).
    pub old_per_frame_lights: Vec<(i32, i32, [f32; 3])>,
    /// `_perFrameLightSwapUpdateCount`: the update count at the last swap.
    swap_update_count: u32,
    /// The caller's `Main.GameUpdateCount`, set before each frame. `None`: every blur counts as a new update (the list
    /// of the calls since the last blur is applied and dropped), as before 7g6.
    pub game_update_count: Option<u32>,
    auto_count: u32,
    /// The four-frame cycle position (`EngineState`): 0 minimap, 1 metrics, 2 scan, 3 blur.
    pub state: u8,
    /// `Lighting.Mode`; the other three have their own engine, which leaves its map in `active` too.
    mode: LightMode,
    legacy: Legacy,
}

impl Engine {
    /// Seeds: the scanner's flicker stream and the two maps' water jitter streams (vanilla seeds all three at
    /// random).
    pub fn new(scanner_seed: u64, map_seed_a: u64, map_seed_b: u64) -> Self {
        Self {
            scanner: Scanner::new(scanner_seed),
            working: LightMap::new(map_seed_a),
            active: LightMap::new(map_seed_b),
            working_area: Rect::default(),
            active_area: Rect::default(),
            per_frame_lights: Vec::new(),
            old_per_frame_lights: Vec::new(),
            swap_update_count: 0,
            game_update_count: None,
            auto_count: 0,
            state: 0,
            mode: LightMode::Color,
            legacy: Legacy::new(map_seed_a),
        }
    }

    pub fn mode(&self) -> LightMode {
        self.mode
    }

    /// `Lighting.Mode`. True when it changed: the caller then lights the view anew ([`Self::whole`]).
    pub fn set_mode(&mut self, mode: LightMode) -> bool {
        let changed = self.mode != mode;
        self.mode = mode;
        changed
    }

    /// A finished map at once.
    pub fn whole(&mut self, w: &World, env: &DrawEnv, le: &LightEnv, area: Rect, gpu: Option<&mut dyn FnMut(&mut [[f32; 3]], &[[f32; 3]], usize, usize, usize)>) {
        self.state = 0;
        if self.mode == LightMode::Color {
            self.scan(w, env, le, area);
            return self.blur_and_present_with(le, gpu);
        }
        let lights = self.lights_now();
        self.legacy.whole(self.mode, w, env, le, &mut self.scanner, area, &lights);
        self.legacy.show(&mut self.active, &mut self.active_area);
    }

    /// `AddLight(x, y, color)`.
    pub fn add_light(&mut self, x: i32, y: i32, color: [f32; 3]) {
        self.per_frame_lights.push((x, y, color));
    }

    /// `ProcessArea(area)` for one frame of the four-frame cycle (`area` is the screen's tile area).
    pub fn frame(&mut self, w: &World, env: &DrawEnv, le: &LightEnv, area: Rect) {
        self.frame_with(w, env, le, area, None);
    }

    /// The same, with the blur done by `gpu` when given.
    pub fn frame_with(
        &mut self,
        w: &World,
        env: &DrawEnv,
        le: &LightEnv,
        area: Rect,
        gpu: Option<&mut dyn FnMut(&mut [[f32; 3]], &[[f32; 3]], usize, usize, usize)>,
    ) {
        if self.mode != LightMode::Color {
            let mut legacy = std::mem::replace(&mut self.legacy, Legacy::new(0));
            let mut scanner = self.scanner.clone();
            let done = legacy.frame(self.mode, w, env, le, &mut scanner, area, &mut || self.lights_now());
            (self.legacy, self.scanner) = (legacy, scanner);
            if done {
                self.legacy.show(&mut self.active, &mut self.active_area);
            }
            self.state = u8::from(!done);
            return;
        }
        match self.state {
            2 => self.scan(w, env, le, area),
            3 => self.blur_and_present_with(le, gpu),
            _ => {}
        }
        self.state = (self.state + 1) % 4;
    }

    /// `ProcessScan(area)`.
    pub fn scan(&mut self, w: &World, env: &DrawEnv, le: &LightEnv, area: Rect) {
        let a = Rect { x: area.x - AREA_PADDING, y: area.y - AREA_PADDING, w: area.w + 2 * AREA_PADDING, h: area.h + 2 * AREA_PADDING };
        self.working_area = a;
        self.working.set_size(a.w as usize, a.h as usize);
        self.working.non_visible_padding = NON_VISIBLE_PADDING;
        self.scanner.update();
        self.scanner.export_to(w, env, le, a.x, a.y, a.w, a.h, &mut self.working);
    }

    /// `ProcessBlur()` then `Present()`.
    pub fn blur_and_present(&mut self, le: &LightEnv) {
        self.blur_and_present_with(le, None);
    }

    /// The same, with the blur done by `gpu` when given ([`LightMap::blur_with`]).
    pub fn blur_and_present_with(
        &mut self,
        le: &LightEnv,
        gpu: Option<&mut dyn FnMut(&mut [[f32; 3]], &[[f32; 3]], usize, usize, usize)>,
    ) {
        update_light_decay(&mut self.working, le);
        self.apply_per_frame_lights();
        match gpu {
            Some(g) => self.working.blur_with(g),
            None => self.working.blur(),
        }
        std::mem::swap(&mut self.active, &mut self.working);
        std::mem::swap(&mut self.active_area, &mut self.working_area);
    }

    /// `GetColor(x, y)` on the presented map.
    pub fn light(&self, x: i32, y: i32) -> [f32; 3] {
        if !self.active_area.contains(x, y) {
            return [0.0; 3];
        }
        self.active.get((x - self.active_area.x) as usize, (y - self.active_area.y) as usize)
    }

    /// `ApplyPerFrameLights`: each light raises its cell to at least its colour. Vanilla applies the list of the last game
    /// update on every blur: when the update count has not moved since the last swap (a frame without an update, at more
    /// than 60 frames a second) the old list is applied again; when it has moved, the calls since the last swap are applied
    /// and become the old list (`LightingEngine.cs` 208-234).
    fn apply_per_frame_lights(&mut self) {
        let a = self.working_area;
        for (x, y, c) in self.lights_now() {
            if a.contains(x, y) {
                let (mx, my) = ((x - a.x) as usize, (y - a.y) as usize);
                let mut v = self.working.get(mx, my);
                for k in 0..3 {
                    v[k] = v[k].max(c[k]);
                }
                self.working.set(mx, my, v);
            }
        }
    }

    fn lights_now(&mut self) -> Vec<(i32, i32, [f32; 3])> {
        let count = match self.game_update_count {
            Some(c) => c,
            None => {
                self.auto_count = self.auto_count.wrapping_add(1);
                self.auto_count
            }
        };
        let reuse_old = count == self.swap_update_count;
        if !reuse_old {
            std::mem::swap(&mut self.per_frame_lights, &mut self.old_per_frame_lights);
        }
        self.per_frame_lights.clear();
        self.swap_update_count = count;
        self.old_per_frame_lights.clone()
    }

    /// The presented map as a [`LightView`] for drawing.
    pub fn view(&self) -> LightView {
        let a = self.active_area;
        let n = (a.w.max(0) * a.h.max(0)) as usize;
        LightView { area: a, colors: self.active.colors[..n.min(self.active.colors.len())].to_vec() }
    }
}

/// A presented light map: what drawing reads (`Lighting.GetColor` and its helpers).
#[derive(Clone, Debug, Default)]
pub struct LightView {
    pub area: Rect,
    /// Column-major, `area.w × area.h`.
    pub colors: Vec<[f32; 3]>,
}

impl LightView {
    /// `GetColor(x, y)`: the light, zero outside the processed area.
    pub fn light(&self, x: i32, y: i32) -> [f32; 3] {
        if !self.area.contains(x, y) {
            return [0.0; 3];
        }
        self.colors[((x - self.area.x) * self.area.h + (y - self.area.y)) as usize]
    }

    /// `Lighting.GetColor(x, y)`: light × brightness × 255, clamped, opaque.
    pub fn color(&self, x: i32, y: i32) -> [u8; 4] {
        let c = self.light(x, y);
        let k = GLOBAL_BRIGHTNESS * 255.0;
        let ch = |v: f32| ((v * k) as i32).min(255).max(0) as u8;
        [ch(c[0]), ch(c[1]), ch(c[2]), 255]
    }

    /// `Lighting.GetCornerColors(x, y, out vertices, scale)`: top left, top right, bottom left, bottom right, each the
    /// average of the four cells meeting at that corner.
    pub fn corner_colors(&self, x: i32, y: i32, scale: f32) -> [[u8; 4]; 4] {
        let c = self.light(x, y);
        let up = self.light(x, y - 1);
        let down = self.light(x, y + 1);
        let left = self.light(x - 1, y);
        let right = self.light(x + 1, y);
        let ul = self.light(x - 1, y - 1);
        let ur = self.light(x + 1, y - 1);
        let dl = self.light(x - 1, y + 1);
        let dr = self.light(x + 1, y + 1);
        let k = GLOBAL_BRIGHTNESS * scale * 63.75;
        let corner = |a: [f32; 3], b: [f32; 3], d: [f32; 3]| {
            let ch = |i: usize| (((a[i] + b[i] + d[i] + c[i]) * k) as i32).min(255).max(0) as u8;
            [ch(0), ch(1), ch(2), 255]
        };
        [corner(up, ul, left), corner(up, ur, right), corner(down, dl, left), corner(down, dr, right)]
    }

    /// `Lighting.GetColor4Slice(x, y, ref Vector3[] slices)`: per quarter, the brighter of its two edge neighbours ×
    /// brightness (top left, top right, bottom left, bottom right).
    pub fn four_slice(&self, x: i32, y: i32) -> [[f32; 3]; 4] {
        let up = self.light(x, y - 1);
        let down = self.light(x, y + 1);
        let left = self.light(x - 1, y);
        let right = self.light(x + 1, y);
        let sum = |c: [f32; 3]| c[0] + c[1] + c[2];
        let (su, sd, sr, sl) = (sum(up), sum(down), sum(right), sum(left));
        let b = |c: [f32; 3]| [c[0] * GLOBAL_BRIGHTNESS, c[1] * GLOBAL_BRIGHTNESS, c[2] * GLOBAL_BRIGHTNESS];
        [
            if su >= sl { b(left) } else { b(up) },
            if su >= sr { b(right) } else { b(up) },
            if sd >= sl { b(left) } else { b(down) },
            if sd >= sr { b(right) } else { b(down) },
        ]
    }

    /// `Lighting.GetColor9Slice(x, y, ref Vector3[] slices)`: the 3×3 lights around the cell × brightness, in vanilla's
    /// slice order (row-major: top row 0-2, middle 3-5, bottom 6-8).
    pub fn nine_slice(&self, x: i32, y: i32) -> [[f32; 3]; 9] {
        let mut out = [[0.0; 3]; 9];
        for (dy, row) in [-1, 0, 1].iter().enumerate() {
            for (dx, col) in [-1, 0, 1].iter().enumerate() {
                let c = self.light(x + col, y + row);
                out[dy * 3 + dx] = [c[0] * GLOBAL_BRIGHTNESS, c[1] * GLOBAL_BRIGHTNESS, c[2] * GLOBAL_BRIGHTNESS];
            }
        }
        out
    }
}

fn scale3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

/// `UpdateLightDecay`: the decay rates for this blur.
pub fn update_light_decay(m: &mut LightMap, le: &LightEnv) {
    m.decay_air = 0.91;
    m.decay_solid = 0.56;
    m.decay_honey = scale3([0.75, 0.7, 0.6], 0.91);
    let water = match le.water_style {
        0 | 1 | 7 | 8 => Some([0.88, 0.96, 1.015]),
        2 => Some([0.94, 0.85, 1.01]),
        3 => Some([0.84, 0.95, 1.015]),
        4 => Some([0.9, 0.86, 1.01]),
        5 => Some([0.84, 0.99, 1.01]),
        6 => Some([0.83, 0.93, 0.98]),
        9 => Some([1.0, 0.88, 0.84]),
        10 => Some([0.83, 1.0, 1.0]),
        12 => Some([0.95, 0.98, 0.85]),
        13 => Some([0.9, 1.0, 1.02]),
        // Styles 11 and 14 keep the map's previous water decay, as vanilla's switch has no case for them.
        _ => None,
    };
    if let Some(wd) = water {
        m.decay_water = scale3(wd, 0.91);
    }
    for (on, f) in [(le.night_vision, 1.03), (le.blind, 0.95), (le.blackout, 0.85), (le.head_covered, 0.85)] {
        if on {
            m.decay_air *= f;
            m.decay_solid *= f;
        }
    }
    m.decay_air *= le.air_light_decay;
    m.decay_solid *= le.solid_light_decay;
}
