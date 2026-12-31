//! The ambient strengths `Main.Ambience` reads (plan 70, 8h8b, decision g1): the waterfall scan and tally of
//! `WaterfallManager.cs` 107-970 WITHOUT the draws, and the lava tally of `Main.oldDrawWater` (`Main.cs` 59150-59226).
//!
//! In vanilla these numbers are a by-product of drawing code: `WaterfallManager.DrawWaterfall(Style, Alpha)` walks every
//! waterfall column to draw it and, at its end, overwrites `Main.ambientWaterfall*` and `Main.ambientLavafall*`
//! (WaterfallManager.cs 962-967); `Main.oldDrawWater` (retro and trippy lighting only) overwrites `Main.ambientLava*`
//! (Main.cs 59221-59226). The port draws neither, so this module runs the same walk with the draw calls removed and
//! keeps every variable that steers it (`num17`, `num29`, `k = 1000`, ...).
//!
//! What was found while reading the C#, and how it is ported:
//! * There is NO per-frame reset. The statics are set to `(-1, -1, 0)` once, in `Main`'s constructor (Main.cs 68165-68171),
//!   and are overwritten at the end of each `DrawWaterfall` call. [`AmbientStrengths::default`] is that initial state. If
//!   no `DrawWaterfall` call runs (all of the twelve `liquidAlpha` entries `Draw` checks are 0) the statics keep their
//!   old values: [`AmbientScan::draw_waterfalls`] does the same.
//! * `Draw` calls `DrawWaterfall` once per liquid style whose `liquidAlpha` is above 0 (twelve styles at most) and each
//!   call overwrites the statics, so the last call wins. The tally does not depend on `Style` (only type 0 uses it,
//!   and none of the twelve styles is in the tally's exclusion list 1, 11, 12, 14, 22, 25), so one walk gives the
//!   same statics as the last of N walks. `Main.drewLava` is false throughout `Draw` (set false at 1172, set true only by
//!   the lava draw).
//! * `Main.ambientLavaStrength` is written only by `oldDrawWater`, which runs only when `!Lighting.NotRetro` (Retro or
//!   Trippy lighting, Main.cs 58791-58794). With Color or White lighting (the default) the lava statics stay at
//!   `(-1, -1, 0)` for the whole session. [`LavaPassEnv::retro`] carries that.
//! * Rain waterfalls (types 11, 22, 26) leave the tally before it counts; type 26 (lava rain) adds light. They are
//!   walked here only for that light.
//! * `Main.tileSolid[546]` is set false for the duration of `DrawWaterfall` (330) and true again at its end (970), so the
//!   walk treats tile 546 as non-solid and `FindWaterfalls` as solid.
//! * Not ported (draw side only, no effect on the statics): `TrySparkling` (spends `Main.rand` and spawns a dust),
//!   colours, alpha, textures, frames (`UpdateFrame`).
//!
//! Output: [`AmbientStrengths`], converted by [`to_ambience_env`] into `trs_audio::ambience::AmbienceEnv`.

use crate::scene_metrics::{in_world, TileView, Vec2f};
use crate::draw::{color_mul, DrawCmd, DrawEnv, Tex};
use crate::tables::{main as tbl_main, tile_sets};
use crate::Tile;
use trs_audio::ambience::AmbienceEnv;
use trs_audio::env::Vec2;

/// `WaterfallManager.maxWaterfallCountDefault` (23) and the default of `maxWaterfallCount` (45); `Configuration_OnLoad`
/// (89) takes `WaterfallDrawLimit` from the config.
pub const MAX_WATERFALL_COUNT_DEFAULT: usize = 1000;
/// The waterfall types `FindWaterfalls` produces: water 0, lava 1, honey 14, shimmer 25, rain 11 (tile 196), snow 22
/// (tile 460), lava rain 26 (tile 717).
pub const WF_WATER: i32 = 0;
pub const WF_LAVA: i32 = 1;
pub const WF_HONEY: i32 = 14;
pub const WF_SHIMMER: i32 = 25;
pub const WF_RAIN: i32 = 11;
pub const WF_SNOW: i32 = 22;
pub const WF_LAVA_RAIN: i32 = 26;
/// `Main.liquidAlpha` indices `Draw` tests (1166-1230) with the `DrawWaterfall` style each one draws.
pub const WATERFALL_ALPHA_INDICES: [usize; 12] = [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13];
pub const WATERFALL_STYLES: [i32; 12] = [0, 3, 4, 5, 6, 7, 8, 9, 10, 13, 23, 24];

/// One entry of `WaterfallManager.waterfalls` (the struct at 11; `stopAtStep` is draw-pass state and is not kept).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaterfallData {
    pub x: i32,
    pub y: i32,
    pub r#type: i32,
}

/// The `Main.ambient*` statics (Main.cs 2285-2301), as `f32` like vanilla. `Default` is the constructor's state (68165-68171).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbientStrengths {
    pub waterfall_x: f32,
    pub waterfall_y: f32,
    pub waterfall_strength: f32,
    pub lavafall_x: f32,
    pub lavafall_y: f32,
    pub lavafall_strength: f32,
    pub lava_x: f32,
    pub lava_y: f32,
    pub lava_strength: f32,
}

impl Default for AmbientStrengths {
    fn default() -> Self {
        AmbientStrengths {
            waterfall_x: -1.0,
            waterfall_y: -1.0,
            waterfall_strength: 0.0,
            lavafall_x: -1.0,
            lavafall_y: -1.0,
            lavafall_strength: 0.0,
            lava_x: -1.0,
            lava_y: -1.0,
            lava_strength: 0.0,
        }
    }
}

/// A `Lighting.AddLight(x, y, r, g, b)` call of `WaterfallManager.AddLight` (the port has no lighting hook here; the
/// caller feeds these to its light engine or ignores them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterfallLight {
    pub x: i32,
    pub y: i32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

/// The counters of `WaterfallManager.UpdateFrame` (257-325), one step per tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaterfallFrames {
    regular_counter: i32,
    regular: i32,
    slow_counter: i32,
    slow: i32,
    rain_counter: i32,
    rain_front: i32,
    rain_back: i32,
    lava_rain_counter: i32,
    lava_rain_front: i32,
    lava_rain_back: i32,
    snow_counter: i32,
    snow_front: i32,
}

impl WaterfallFrames {
    pub fn update(&mut self) {
        self.regular_counter += 1;
        if self.regular_counter > 2 {
            self.regular_counter = 0;
            self.regular = (self.regular + 1) % 16;
        }
        self.slow_counter += 1;
        if self.slow_counter > 6 {
            self.slow_counter = 0;
            self.slow = (self.slow + 1) % 16;
        }
        self.rain_counter += 1;
        self.rain_front = (self.rain_front + 1) % 8;
        if self.rain_counter > 2 {
            self.rain_counter = 0;
            self.rain_back = (self.rain_back + 7) % 8;
        }
        self.lava_rain_counter += 1;
        if self.lava_rain_counter == 1 || self.lava_rain_counter == 3 {
            self.lava_rain_front = (self.lava_rain_front + 1) % 8;
        } else if self.lava_rain_counter > 3 {
            self.lava_rain_counter = 0;
            self.lava_rain_back = (self.lava_rain_back + 7) % 8;
        }
        self.snow_counter += 1;
        if self.snow_counter > 3 {
            self.snow_counter = 0;
            self.snow_front = (self.snow_front + 1) % 8;
        }
    }
}

/// What [`AmbientScan::draw_waterfalls_with`] draws with, and what it gives: the quads of one frame, and where vanilla would try a sparkle
/// (`TrySparkling`: tile x, y, direction, the light there), which the caller throws the dice for.
pub struct WaterfallDraw<'a> {
    pub env: &'a DrawEnv,
    pub frames: WaterfallFrames,
    pub world_surface: f64,
    pub cmds: Vec<DrawCmd>,
    pub sparkles: Vec<(i32, i32, i32, [u8; 4])>,
}

impl WaterfallDraw<'_> {
    /// `GetAlpha` (1008-1024).
    fn alpha(&self, alpha: f32, max_steps: i32, t: i32, y: i32, s: i32, tile: &Tile) -> f32 {
        let mut num = match t {
            1 => 1.0,
            14 => 0.8,
            25 => 0.75,
            _ => {
                let walled = tile.wall != 0 && (self.env.show_invisible || (tile.wall != 318 && !tile.invisible_wall()));
                if walled || (y as f64) >= self.world_surface {
                    0.6 * alpha
                } else {
                    alpha
                }
            }
        };
        if s > max_steps - 10 {
            num *= (max_steps - s) as f32 / 10.0;
        }
        num
    }

    /// `StylizeColor` (966-1006).
    fn stylize(&self, alpha: f32, t: i32, c: [u8; 4]) -> [u8; 4] {
        let mut v = c.map(|v| v as f32 * alpha);
        match t {
            1 => v[..3].iter_mut().for_each(|v| *v = v.max(190.0 * alpha)),
            2 => {
                let d = self.env.disco();
                (0..3).for_each(|i| v[i] = d[i] as f32 * alpha);
            }
            15..=21 => v[..3].fill(255.0 * alpha),
            _ => {}
        }
        v.map(|v| (v as i32).clamp(0, 255) as u8)
    }

    /// `DrawWaterfall(type, x, y, opacity, position, source, color, effects)` (946-964): one quad, two for shimmer.
    #[allow(clippy::too_many_arguments)]
    fn quad(&mut self, t: i32, x: i32, y: i32, opacity: f32, pos: [i32; 2], src: [i32; 4], color: [u8; 4], flip_x: bool) {
        if src[2] <= 0 || src[3] <= 0 {
            return;
        }
        let pos = pos.map(|v| v as f32);
        let tex = Tex::Waterfall(t as u16);
        if t == WF_SHIMMER {
            let time = self.env.anim.time_for_visual_effects;
            let base = crate::draw::liquid::shimmer_vertex_colors(opacity, x, y, time);
            let sparkle = crate::draw::liquid::shimmer_sparkle_colors(opacity, x, y, true, time);
            self.cmds.push(DrawCmd { pieces: None, tex, src, pos, color: base[0], flip_x, corners: Some(base), size: None, paint: None });
            self.cmds.push(DrawCmd { pieces: None, tex, src: [src[0], src[1] + 42, src[2], src[3]], pos, color: sparkle[0], flip_x, corners: Some(sparkle), size: None, paint: None });
        } else {
            self.cmds.push(DrawCmd { pieces: None, tex, src, pos, color, flip_x, corners: None, size: None, paint: None });
        }
    }
}

/// What one step of the walk hands to the draws (vanilla's local names).
struct Step {
    t: i32,
    before: i32,
    x: i32,
    y: i32,
    n11: i32,
    n15: i32,
    n16: i32,
    n17: i32,
    n18: i32,
    n19: i32,
    n30: i32,
    n31: i32,
    n32: i32,
    n33: i32,
    slope_below: bool,
}

/// Caller inputs of the waterfall scan (statics `FindWaterfalls` and `DrawWaterfall` read; C# line in each comment).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterfallEnv {
    /// `Main.screenPosition` (FindWaterfalls 120-123; the tally 487, 524, 528, 600-604), `Main.screenWidth`, `screenHeight`.
    pub screen_position: Vec2f,
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.gfxQuality` (117-118, 893; 0 to 1, vanilla changes it with the frame rate, 17155-17173, 17244-17252).
    pub gfx_quality: f32,
    /// `Main.mouseTextColor` (`AddLight`, 1043, 1051, 1108), `Main.DiscoR`, `DiscoG`, `DiscoB` (type 2, 1059-1061).
    pub mouse_text_color: u8,
    pub disco: (u8, u8, u8),
    /// `Main.liquidAlpha` (`Draw` 1166-1230): which `DrawWaterfall` calls run. See [`step_liquid_alpha`].
    pub liquid_alpha: [f32; 15],
}

impl WaterfallEnv {
    pub fn new(screen_position: Vec2f, screen_width: i32, screen_height: i32) -> Self {
        WaterfallEnv {
            screen_position,
            screen_width,
            screen_height,
            gfx_quality: 1.0,
            mouse_text_color: 255,
            disco: (255, 255, 255),
            liquid_alpha: [0.0; 15],
        }
    }

    /// True if `Draw` makes at least one `DrawWaterfall` call (some tested `liquidAlpha` entry is above 0).
    pub fn any_draw_call(&self) -> bool {
        WATERFALL_ALPHA_INDICES.iter().any(|&i| self.liquid_alpha[i] > 0.0)
    }
}

/// `Main.IsLiquidStyleWater` (Main.cs 58728).
pub fn is_liquid_style_water(style: i32) -> bool {
    style != 1 && style != 11 && style != 14
}

/// The `liquidAlpha` update of `Main.DrawWaters` (Main.cs 58747-58762, once per non-background call): `water_style` is
/// `CalculateWaterStyle()` (caller; biome logic, not ported here).
pub fn step_liquid_alpha(alpha: &mut [f32; 15], water_style: i32) {
    for (i, a) in alpha.iter_mut().enumerate() {
        if is_liquid_style_water(water_style) {
            if water_style != i as i32 {
                *a = (*a - 0.2).max(0.0);
            } else {
                *a = (*a + 0.2).min(1.0);
            }
        }
    }
}

/// `Main.tileSolid[type]` with the `tileSolid[546]` toggle of `DrawWaterfall` (330, 970).
fn tile_solid(ty: u16, solid_546: bool) -> bool {
    if ty == 546 {
        return solid_546;
    }
    tbl_main::TILE_SOLID.has(ty as u32)
}

/// `WorldGen.SolidTile(Tile)` (WorldGen.cs 70732); a null tile is solid, but every call site makes the tile first.
fn solid_tile(t: &Tile, solid_546: bool) -> bool {
    t.nactive() && tile_solid(t.tile_type, solid_546) && !tbl_main::TILE_SOLID_TOP.has(t.tile_type as u32) && !t.half_brick() && t.slope() == 0
}

/// `Main.tile[x, y]` with vanilla's "null: make a default tile" (`new Tile()`) and the out-of-grid read that vanilla
/// would throw on both reading as a default tile.
fn get(tiles: &dyn TileView, x: i32, y: i32) -> Tile {
    tiles.tile(x, y).copied().unwrap_or_default()
}

/// The `WaterfallManager` state the scan keeps between calls (client-kept; nothing is saved or sent).
#[derive(Clone, Debug)]
pub struct AmbientScan {
    /// The `Main.ambient*` statics.
    pub strengths: AmbientStrengths,
    /// `maxWaterfallCount` (45).
    pub max_waterfall_count: usize,
    /// `waterfalls[0..currentMax]` (50, 59).
    pub waterfalls: Vec<WaterfallData>,
    /// `findWaterfallCount` (65).
    find_waterfall_count: i32,
    /// `waterfallDist` (69), set by `FindWaterfalls`; 100 before the first scan.
    waterfall_dist: i32,
    /// `Main.drewLava` between `begin_draw_waters` and the lava pass.
    drew_lava: bool,
}

impl Default for AmbientScan {
    fn default() -> Self {
        AmbientScan {
            strengths: AmbientStrengths::default(),
            max_waterfall_count: MAX_WATERFALL_COUNT_DEFAULT,
            waterfalls: Vec::new(),
            find_waterfall_count: 0,
            waterfall_dist: 100,
            drew_lava: false,
        }
    }
}

/// The draws of one step (DrawWaterfall 640-880): gives back `num11` and the colour the next step knows this one by.
fn draw_step(d: &mut WaterfallDraw, s: &Step, col: i32, alpha: f32, color: [u8; 4], before_color: [u8; 4], (here, below): (&Tile, &Tile)) -> (i32, [u8; 4]) {
    let &Step { t, before, x, y, mut n11, n15, n16, mut n17, n18, n19, mut n30, n31, n32, n33, slope_below } = s;
    let mut color = color;
    let (px, py) = (x * 16, y * 16);
    let full = 16 - here.liquid as i32 / 16;
    if slope_below && n17 != n31 {
        let (px, flip) = if n31 == 1 { (px - 16, true) } else { (px, false) };
        d.quad(t, x, y, alpha, [px, py + 14], [col, 24, 32, full - 2], color, flip);
    }
    if n15 == 0 && n30 != 0 && n16 == 1 && n17 != n18 {
        n30 = 0;
        n17 = n18;
        color = [255; 4];
        d.quad(t, x, y, alpha, [px - 16, py + 16], [col, 24, 32, full], color, true);
    }
    // The bend's first quads belong to the water of the step before when it was another one.
    let (bend, bend_color) = if before != t { (before, before_color) } else { (t, color) };
    if n19 != 0 && n32 == 0 && n33 == 1 {
        let c = if n17 == 1 { bend_color } else { color };
        d.quad(t, x, y, alpha, [px, py + n11 + 8], [col, 0, 16, full - 8], c, n17 == 1);
    }
    if n11 == 8 && n16 == 1 && n19 == 0 {
        let (px, flip) = if n18 == -1 { (px, false) } else { (px - 16, true) };
        d.quad(bend, x, y, alpha, [px, py], [col, 24, 32, 8], bend_color, flip);
    }
    if n30 != 0 && n15 == 0 {
        let (px, flip) = if n31 == 1 { (px - 16, true) } else { (px, false) };
        d.quad(bend, x, y, alpha, [px, py], [col, 24, 32, full], bend_color, flip);
    }
    if n33 == 1 && n30 == 0 && n19 == 0 {
        let left = n17 == -1;
        if n16 == 0 {
            d.quad(t, x, y, alpha, [px, py + n11], [col, 0, 16, full], color, !left);
        } else {
            d.quad(bend, x, y, alpha, [if left { px } else { px - 16 }, py], [col, 24, 32, full], bend_color, !left);
        }
    } else if here.liquid == 0 || here.half_brick() {
        match n32 {
            1 | -1 if n30 == n32 => {
                n11 = 8;
                for m in 0..8 {
                    let (from, mut down) = if n32 == 1 { (14 - m * 2, m * 2) } else { (m * 2, 14 - m * 2) };
                    if n15 == 0 && (if n32 == 1 { m < 2 } else { m > 5 }) {
                        down = 4;
                    }
                    d.quad(t, x, y, alpha, [px + m * 2, py + n11 + down], [16 + col + from, 0, 2, 16 - n11], color, true);
                }
            }
            1 | -1 => {
                let blocks = |t: &Tile| tile_sets::BLOCKS_WATER_DRAWING_BEHIND_SELF.has(t.tile_type as u32);
                let height = if blocks(here) || blocks(below) { 8 } else { 16 };
                d.quad(t, x, y, alpha, [px, py + n11], [16 + col, 0, 16, height], color, n32 == 1);
            }
            0 if n33 == 0 => d.quad(t, x, y, alpha, [px, py + n11], [16 + col, 0, 16, 16], color, false),
            _ => {}
        }
    }
    (n11, color)
}

/// The running totals of one `DrawWaterfall` call (locals `num`, `num2` .. `num10`, 332-340).
struct Tally {
    water: f32,
    water_min_x: f32,
    water_min_y: f32,
    water_x: i32,
    water_y: i32,
    lava: f32,
    lava_min_x: f32,
    lava_min_y: f32,
    lava_x: i32,
    lava_y: i32,
}

impl Tally {
    fn new() -> Tally {
        Tally { water: 0.0, water_min_x: 99999.0, water_min_y: 99999.0, water_x: -1, water_y: -1, lava: 0.0, lava_min_x: 99999.0, lava_min_y: 99999.0, lava_x: -1, lava_y: -1 }
    }

    /// The tally block at 592-635 for a waterfall step at tile (x, y) of walk type `t`.
    fn add(&mut self, t: i32, x: i32, y: i32, env: &WaterfallEnv) {
        let cx = env.screen_position.x + (env.screen_width / 2) as f32;
        let cy = env.screen_position.y + (env.screen_height / 2) as f32;
        let dx = ((x * 16 + 8) as f32 - cx).abs();
        let dy = ((y * 16 + 8) as f32 - cy).abs();
        let near = dx < (env.screen_width * 2) as f32 && dy < (env.screen_height * 2) as f32;
        let strength = |dx: f32, dy: f32| -> f32 {
            let d = ((dx * dx + dy * dy) as f64).sqrt() as f32;
            1.0 - d / (env.screen_width as f32 * 0.75)
        };
        if t == WF_LAVA {
            if near {
                let s = strength(dx, dy);
                if s > 0.0 {
                    self.lava += s;
                }
            }
            if dx < self.lava_min_x {
                self.lava_min_x = dx;
                self.lava_x = x * 16 + 8;
            }
            // Vanilla stores the X distance here (`num8 = num35`), not `dy`.
            if dy < self.lava_min_y {
                self.lava_min_y = dx;
                self.lava_y = y * 16 + 8;
            }
        } else if t != WF_LAVA && t != WF_HONEY && t != WF_SHIMMER && t != WF_RAIN && t != 12 && t != WF_SNOW {
            if near {
                let s = strength(dx, dy);
                if s > 0.0 {
                    self.water += s;
                }
            }
            if dx < self.water_min_x {
                self.water_min_x = dx;
                self.water_x = x * 16 + 8;
            }
            // Same quirk: `num3 = num39` (the X distance).
            if dy < self.water_min_y {
                self.water_min_y = dx;
                self.water_y = y * 16 + 8;
            }
        }
    }
}

/// `WaterfallManager.AddLight` (1030-1135) for one step.
fn add_light(t: i32, x: i32, y: i32, env: &WaterfallEnv) -> Option<WaterfallLight> {
    let mtc = env.mouse_text_color as i32;
    let l = |r: f32, g: f32, b: f32| Some(WaterfallLight { x, y, r, g, b });
    match t {
        1 => {
            let r = (0.55 + (270 - mtc) as f32 / 900.0) * 0.4;
            l(r, r * 0.3, r * 0.1)
        }
        26 => {
            let r = (0.55 + (270 - mtc) as f32 / 900.0) * 0.6;
            l(r, r * 0.3, r * 0.1)
        }
        2 => {
            let r = env.disco.0 as f32 / 255.0;
            let g = env.disco.1 as f32 / 255.0;
            let b = env.disco.2 as f32 / 255.0;
            l(r * 0.2, g * 0.2, b * 0.2)
        }
        15 | 17 => l(0.0, 0.0, 0.2),
        16 | 18 => l(0.0, 0.2, 0.0),
        19 | 21 => l(0.2, 0.0, 0.0),
        20 => l(0.2, 0.2, 0.2),
        25 => {
            let mut a = 0.7f32;
            let mut b = 0.7f32;
            a += (270 - mtc) as f32 / 900.0;
            b += (270 - mtc) as f32 / 125.0;
            l(a * 0.6, b * 0.25, a * 0.9)
        }
        _ => None,
    }
}

/// The caller inputs of one `Main.oldDrawWater` pass (Main.cs 58837-59227) that are not in the tile grid.
pub struct LavaPassEnv<'a> {
    /// `!Lighting.NotRetro` (Lighting.cs 63-72): Retro or Trippy lighting. False (Color or White lighting, the default)
    /// makes the whole pass a no-op: `DrawLiquid` then uses `LiquidRenderer` (58791-58794), which never writes the lava statics.
    pub retro: bool,
    /// `bg` argument (the background pass lets dark tiles through, 58870).
    pub bg: bool,
    /// `Main.drawToScreen`, `Main.offScreenRange` (the draw offset `vector`, 58829-58833; 0 when drawing to the screen).
    pub draw_to_screen: bool,
    pub off_screen_range: i32,
    pub screen_position: Vec2f,
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Lighting.Brightness(x, y)` (58870; read for liquid tiles that are not solid).
    pub brightness: &'a dyn Fn(i32, i32) -> f32,
}

impl AmbientScan {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Configuration_OnLoad` (87-91): `maxWaterfallCount = Math.Max(0, WaterfallDrawLimit)`.
    pub fn set_max_waterfall_count(&mut self, limit: i32) {
        self.max_waterfall_count = limit.max(0) as usize;
        self.waterfalls.clear();
    }

    /// `WaterfallManager.CheckForWaterfall` (100-110).
    pub fn check_for_waterfall(&self, i: i32, j: i32) -> bool {
        self.waterfalls.iter().any(|w| w.x == i && w.y == j)
    }

    /// `FindWaterfalls(forced)` (113-263). Vanilla calls it once per client tick from `Main.DoUpdate` (Main.cs 63208:
    /// `!gameMenu && !onlyDrawFancyUI`, `forced: instantBGTransitionCounter == 10`); it scans on every 30th call.
    pub fn find_waterfalls(&mut self, tiles: &dyn TileView, env: &WaterfallEnv, forced: bool) {
        self.find_waterfall_count += 1;
        if self.find_waterfall_count < 30 && !forced {
            return;
        }
        self.find_waterfall_count = 0;
        self.waterfall_dist = (75.0 * env.gfx_quality) as i32 + 25;
        let quality_max = (self.max_waterfall_count as f32 * env.gfx_quality) as i32;
        self.waterfalls.clear();
        let (mx, my) = (tiles.max_tiles_x(), tiles.max_tiles_y());
        let sp = env.screen_position;
        let mut x0 = (sp.x / 16.0 - 1.0) as i32;
        let mut x1 = ((sp.x + env.screen_width as f32) / 16.0) as i32 + 2;
        let mut y0 = (sp.y / 16.0 - 1.0) as i32;
        let mut y1 = ((sp.y + env.screen_height as f32) / 16.0) as i32 + 2;
        x0 -= self.waterfall_dist;
        x1 += self.waterfall_dist;
        y0 -= self.waterfall_dist;
        y1 += 20;
        if x0 <= 0 {
            x0 = 1;
        }
        if x1 >= mx {
            x1 = mx - 1;
        }
        if y0 <= 0 {
            y0 = 1;
        }
        if y1 >= my {
            y1 = my - 1;
        }
        let room = |n: usize| (n as i32) < quality_max;
        for i in x0..x1 {
            for j in y0..y1 {
                let tile = get(tiles, i, j);
                if !tile.active() {
                    continue;
                }
                if tile.half_brick() {
                    let t2 = get(tiles, i, j - 1);
                    if t2.liquid < 16 || solid_tile(&t2, true) {
                        let t3 = get(tiles, i - 1, j);
                        let t4 = get(tiles, i + 1, j);
                        if (t3.liquid > 160 || t4.liquid > 160)
                            && ((t3.liquid == 0 && !solid_tile(&t3, true) && t3.slope() == 0) || (t4.liquid == 0 && !solid_tile(&t4, true) && t4.slope() == 0))
                            && room(self.waterfalls.len())
                        {
                            let ty = if t2.lava() || t4.lava() || t3.lava() {
                                WF_LAVA
                            } else if t2.honey() || t4.honey() || t3.honey() {
                                WF_HONEY
                            } else if t2.shimmer() || t4.shimmer() || t3.shimmer() {
                                WF_SHIMMER
                            } else {
                                WF_WATER
                            };
                            self.waterfalls.push(WaterfallData { x: i, y: j, r#type: ty });
                        }
                    }
                }
                let spout = match tile.tile_type {
                    196 => Some(WF_RAIN),
                    460 => Some(WF_SNOW),
                    717 => Some(WF_LAVA_RAIN),
                    _ => None,
                };
                if let Some(ty) = spout {
                    let below = get(tiles, i, j + 1);
                    if !solid_tile(&below, true) && below.liquid == 0 && below.slope() == 0 && room(self.waterfalls.len()) {
                        self.waterfalls.push(WaterfallData { x: i, y: j + 1, r#type: ty });
                    }
                }
            }
        }
    }

    /// `WaterfallManager.Draw` (1160-1230) without drawing: the walk of every waterfall column, the tally and the
    /// waterfall lights. Vanilla runs it once per drawn frame; the statics change only if some `DrawWaterfall` call
    /// runs ([`WaterfallEnv::any_draw_call`]). Returns the `AddLight` calls (once each; vanilla repeats them per call,
    /// the same values).
    pub fn draw_waterfalls(&mut self, tiles: &dyn TileView, env: &WaterfallEnv) -> Vec<WaterfallLight> {
        self.draw_waterfalls_with(tiles, env, None)
    }

    /// [`Self::draw_waterfalls`] with the draws: the rain columns lie under the falls (`Layer_Rain`, `Layer_Waterfall`).
    pub fn draw_waterfalls_with(&mut self, tiles: &dyn TileView, env: &WaterfallEnv, mut draw: Option<&mut WaterfallDraw>) -> Vec<WaterfallLight> {
        self.drew_lava = false; // 1172
        let mut lights = Vec::new();
        if !env.any_draw_call() {
            return lights;
        }
        let mut tally = Tally::new();
        let list = self.waterfalls.clone();
        for w in list.iter().filter(|w| matches!(w.r#type, WF_RAIN | WF_SNOW | WF_LAVA_RAIN)) {
            self.rain_light(tiles, env, w, &mut lights, draw.as_deref_mut());
        }
        // One pass per water that shows, the first with the light and the sound's tally (the others would give the same).
        let shown = WATERFALL_ALPHA_INDICES.iter().zip(WATERFALL_STYLES).filter(|(i, _)| env.liquid_alpha[**i] > 0.0);
        for (n, (i, style)) in shown.enumerate() {
            let alpha = env.liquid_alpha[*i];
            if n > 0 && draw.is_none() {
                break;
            }
            let (mut other_tally, mut other_lights) = (Tally::new(), Vec::new());
            for w in list.iter().filter(|w| !matches!(w.r#type, WF_RAIN | WF_SNOW | WF_LAVA_RAIN)) {
                let (t, l) = if n == 0 { (&mut tally, &mut lights) } else { (&mut other_tally, &mut other_lights) };
                self.walk(tiles, env, w, t, l, draw.as_deref_mut().map(|d| (d, style, alpha)));
            }
        }
        let s = &mut self.strengths;
        s.waterfall_x = tally.water_x as f32;
        s.waterfall_y = tally.water_y as f32;
        s.waterfall_strength = tally.water;
        s.lavafall_x = tally.lava_x as f32;
        s.lavafall_y = tally.lava_y as f32;
        s.lavafall_strength = tally.lava;
        lights
    }

    /// Types 11, 22 and 26 in `DrawWaterfall` (360-525), the light of type 26 only (rain columns never reach the tally).
    fn rain_light(&self, tiles: &dyn TileView, env: &WaterfallEnv, w: &WaterfallData, lights: &mut Vec<WaterfallLight>, mut draw: Option<&mut WaterfallDraw>) {
        let (x, mut y) = (w.x, w.y);
        let mut steps = self.waterfall_dist / 4;
        if w.r#type == WF_SNOW {
            steps = self.waterfall_dist / 2;
        }
        let stop_at = self.waterfall_dist.min(steps); // `stopAtStep` starts at waterfallDist and is clamped to `steps`
        let sp = env.screen_position;
        if stop_at == 0
            || ((y + steps) as f32) < sp.y / 16.0
            || (x as f32) < sp.x / 16.0 - 20.0
            || (x as f32) > (sp.x + env.screen_width as f32) / 16.0 + 20.0
        {
            return;
        }
        if !in_world(tiles, x, y - 1, 0) {
            return;
        }
        let mut stopped = false;
        let even = x % 2 == 0;
        // The front and the back sheet with their frames, and how strong each is (383-470).
        let (front, back) = draw.as_ref().map_or(((0, 0), None), |d| {
            let f = &d.frames;
            let front = |v: i32| if even { (v + 3) % 8 } else { v };
            let back = |v: i32| if even { (v + 2) % 8 } else { v };
            match w.r#type {
                WF_SNOW => ((22, front(f.snow_front)), None),
                WF_LAVA_RAIN => ((26, front(f.lava_rain_front)), Some((27, back(f.lava_rain_back)))),
                _ => ((11, front(f.rain_front)), Some((12, back(f.rain_back)))),
            }
        });
        let mut pos = [if y % 2 != 0 { x * 16 } else { x * 16 + 1 }, y * 16];
        let above = get(tiles, x, y - 1);
        if above.active() && above.bottom_slope() {
            pos[1] -= 16;
        }
        let mut height = 16;
        for j in 0..steps {
            if let Some(d) = draw.as_deref_mut() {
                let mut color = d.env.light(x, y);
                let (mut strong, mut weak) = (0.6f32, 0.3f32);
                if w.r#type == WF_LAVA_RAIN {
                    color = [255, 255, 255, 127];
                    (strong, weak) = (0.9, 0.4);
                }
                if j > steps - 8 {
                    let fade = (steps - j) as f32 / 8.0;
                    strong *= fade;
                    weak *= fade;
                }
                let at = pos.map(|v| v as f32);
                let mut one = |(sheet, frame): (u16, i32), color: [u8; 4]| {
                    d.cmds.push(DrawCmd { pieces: None, tex: Tex::Waterfall(sheet), src: [frame * 18, 0, 16, height], pos: at, color, flip_x: false, corners: None, size: None, paint: None });
                };
                if let Some(back) = back {
                    one(back, color_mul(color, weak));
                }
                one(front, color_mul(color, strong));
            }
            if w.r#type == WF_LAVA_RAIN {
                if let Some(l) = add_light(26, x, y, env) {
                    lights.push(l);
                }
            }
            if stopped {
                break;
            }
            y += 1;
            if y >= tiles.max_tiles_y() {
                break;
            }
            let t2 = get(tiles, x, y);
            if solid_tile(&t2, false) {
                stopped = true;
            }
            if t2.liquid > 0 {
                let h = (16.0 * (t2.liquid as f32 / 255.0)) as i32 & 0xFE;
                if h >= 15 {
                    break;
                }
                height -= h;
                if height <= 0 {
                    break;
                }
            }
            pos[0] += if y % 2 == 0 { 1 } else { -1 };
            pos[1] += 16;
        }
    }

    /// The column walk of `DrawWaterfall` (565-884) for one non-rain waterfall. `draw`: the draws, `Style` and `Alpha`; without it `Style`
    /// is 0 (it only replaces type 0 and none of the styles changes the tally or the light).
    fn walk(&self, tiles: &dyn TileView, env: &WaterfallEnv, w: &WaterfallData, tally: &mut Tally, lights: &mut Vec<WaterfallLight>, mut draw: Option<(&mut WaterfallDraw, i32, f32)>) {
        let mut t = w.r#type; // num12
        // num21: the sheet's column.
        let column = draw.as_ref().map_or(0, |(d, ..)| 32 * if matches!(t, WF_LAVA | WF_HONEY | WF_SHIMMER) { d.frames.slow } else { d.frames.regular });
        if let (Some((_, style, _)), WF_WATER) = (&draw, t) {
            t = *style;
        }
        let mut before_type = 0; // num20
        let mut before_color = [255u8; 4]; // color4
        let mut n11 = 0;
        let (mut x, mut y) = (w.x, w.y); // num13, num14
        let mut n15 = 0; // previous num32
        let mut n16 = 0; // previous num33
        let mut n17 = 0; // direction
        let mut n18 = 0; // previous direction
        let mut n19 = 0; // previous num30
        let mut n29 = 0;
        let mut limit = self.waterfall_dist; // num22
        let mx = tiles.max_tiles_x();
        let mut k = 0;
        while k < limit {
            if n29 >= 2 {
                break;
            }
            if let Some(l) = add_light(t, x, y, env) {
                lights.push(l);
            }
            let t3 = get(tiles, x, y);
            if t3.nactive() && tile_solid(t3.tile_type, false) && !tbl_main::TILE_SOLID_TOP.has(t3.tile_type as u32) && !tile_sets::PLATFORMS.has(t3.tile_type as u32) && t3.block_type() == 0 {
                break;
            }
            let t4 = get(tiles, x - 1, y);
            let t5 = get(tiles, x, y + 1);
            let t6 = get(tiles, x + 1, y);
            let solid = |t: &Tile| solid_tile(t, false);
            if solid(&t5) && !t3.half_brick() {
                n11 = 8;
            } else if n16 != 0 {
                n11 = 0;
            }
            let mut n30 = 0;
            let n31 = n18;
            let n32;
            let n33;
            let slope_below = t5.top_slope() && !t3.half_brick() && t5.tile_type != 19;
            if t5.top_slope() && !t3.half_brick() && t5.tile_type != 19 {
                if t5.slope() == 1 {
                    n30 = 1;
                    n32 = 1;
                    n17 = 1;
                } else {
                    n30 = -1;
                    n32 = -1;
                    n17 = -1;
                }
                n18 = n17;
                n33 = 1;
            } else if (!solid(&t5) && !t5.bottom_slope() && !t3.half_brick()) || (!t5.active() && !t3.half_brick()) {
                n29 = 0;
                n33 = 1;
                n32 = 0;
            } else if (solid(&t4) || t4.top_slope() || t4.liquid > 0) && !solid(&t6) && t6.liquid == 0 {
                if n17 == -1 {
                    n29 += 1;
                }
                n32 = 1;
                n33 = 0;
                n17 = 1;
            } else if (solid(&t6) || t6.top_slope() || t6.liquid > 0) && !solid(&t4) && t4.liquid == 0 {
                if n17 == 1 {
                    n29 += 1;
                }
                n32 = -1;
                n33 = 0;
                n17 = -1;
            } else if ((!solid(&t6) && !t3.top_slope()) || t6.liquid == 0) && !solid(&t4) && !t3.top_slope() && t4.liquid == 0 {
                n33 = 0;
                n32 = n17;
            } else {
                n29 += 1;
                n33 = 0;
                n32 = 0;
            }
            let mut n32 = n32;
            if n29 >= 2 {
                n17 *= -1;
                n32 *= -1;
            }
            let mut n34 = -1i32;
            if t != WF_LAVA && t != WF_HONEY && t != WF_SHIMMER {
                if t5.active() {
                    n34 = t5.tile_type as i32;
                }
                if t3.active() {
                    n34 = t3.tile_type as i32;
                }
            }
            match n34 {
                160 => t = 2,
                262..=268 => t = 15 + n34 - 262,
                _ => {}
            }
            tally.add(t, x, y, env);
            if let Some((d, _, strength)) = &mut draw {
                let light = d.env.light(x, y);
                if k > 50 {
                    d.sparkles.push((x, y, n17, light));
                }
                let alpha = d.alpha(*strength, limit, t, y, k, &t3);
                let color = d.stylize(alpha, t, light);
                let step = Step { t, before: before_type, x, y, n11, n15, n16, n17, n18, n19, n30, n31, n32, n33, slope_below };
                (n11, before_color) = draw_step(d, &step, column, alpha, color, before_color, (&t3, &t5));
                before_type = t;
            }
            // 676-686: a slope joint rewinds the direction and drops the slope.
            if n15 == 0 && n30 != 0 && n16 == 1 && n17 != n18 {
                n30 = 0;
                n17 = n18;
            }
            // 827-879: the final `else`: `case 0` with `num33 == 0` ends the walk (`k = 1000`).
            if !(n33 == 1 && n30 == 0 && n19 == 0) && n32 == 0 && n33 == 0 {
                k = 1000;
            }
            if t3.liquid > 0 && !t3.half_brick() {
                k = 1000;
            }
            n16 = n33;
            n18 = n17;
            n15 = n32;
            x += n32;
            y += n33;
            n19 = n30;
            let spring = |q: &Tile| q.active() && (q.tile_type == 189 || q.tile_type == 196);
            if spring(&t4) || spring(&t6) || spring(&t5) {
                limit = (40.0 * (mx as f32 / 4200.0) * env.gfx_quality) as i32;
            }
            if !in_world(tiles, x, y, 0) {
                break;
            }
            k += 1;
        }
    }

    /// `Main.drewLava = false` at the start of `DrawWaters` (Main.cs 58744); call it where vanilla draws the waters.
    pub fn begin_draw_waters(&mut self) {
        self.drew_lava = false;
    }

    /// One `Main.oldDrawWater` pass (Main.cs 58837-59227), reduced to the lava tally. Call it once for every
    /// `oldDrawWater` call, in draw order (vanilla makes one call per visible water style per `DrawWaters`; only the first
    /// call after `begin_draw_waters` counts lava, later ones skip lava tiles). Returns true if it wrote the statics.
    pub fn lava_pass(&mut self, tiles: &dyn TileView, env: &LavaPassEnv) -> bool {
        if !env.retro || self.drew_lava {
            return false;
        }
        let (mx, my) = (tiles.max_tiles_x(), tiles.max_tiles_y());
        let off = if env.draw_to_screen { 0.0 } else { env.off_screen_range as f32 };
        let sp = env.screen_position;
        let mut x0 = ((sp.x - off) / 16.0 - 1.0) as i32;
        let mut x1 = ((sp.x + env.screen_width as f32 + off) / 16.0) as i32 + 2;
        let mut y0 = ((sp.y - off) / 16.0 - 1.0) as i32;
        let mut y1 = ((sp.y + env.screen_height as f32 + off) / 16.0) as i32 + 5;
        if x0 < 5 {
            x0 = 5;
        }
        if x1 > mx - 5 {
            x1 = mx - 5;
        }
        if y0 < 5 {
            y0 = 5;
        }
        if y1 > my - 5 {
            y1 = my - 5;
        }
        let (mut strength, mut best_x, mut best_y) = (0.0f32, 99999.0f32, 99999.0f32);
        let (mut px, mut py) = (-1i32, -1i32);
        let cx = sp.x + (env.screen_width / 2) as f32;
        let cy = sp.y + (env.screen_height / 2) as f32;
        for i in y0..y1 + 4 {
            for j in x0 - 2..x1 + 2 {
                let t = get(tiles, j, i);
                if t.liquid == 0 || (t.nactive() && tile_solid(t.tile_type, true) && !tbl_main::TILE_SOLID_TOP.has(t.tile_type as u32)) || !((env.brightness)(j, i) > 0.0 || env.bg) {
                    continue;
                }
                if !t.lava() {
                    continue;
                }
                let dx = ((j * 16 + 8) as f32 - cx).abs();
                let dy = ((i * 16 + 8) as f32 - cy).abs();
                if dx < (env.screen_width * 2) as f32 && dy < (env.screen_height * 2) as f32 {
                    let d = ((dx * dx + dy * dy) as f64).sqrt() as f32;
                    let s = 1.0 - d / (env.screen_width as f32 * 0.75);
                    if s > 0.0 {
                        strength += s;
                    }
                }
                if dx < best_x {
                    best_x = dx;
                    px = j * 16 + 8;
                }
                // Vanilla stores the X distance (`num3 = num13`).
                if dy < best_y {
                    best_y = dx;
                    py = i * 16 + 8;
                }
            }
        }
        self.strengths.lava_x = px as f32;
        self.strengths.lava_y = py as f32;
        self.strengths.lava_strength = strength;
        self.drew_lava = true;
        true
    }
}

/// Fills `AmbienceEnv` (8h8a) from the strengths: `Main.screenPosition`, `screenWidth`, `screenHeight` and `Camera.Center`
/// are the caller's (`Main.Ambience` reads them at 13667-13688).
pub fn to_ambience_env(s: &AmbientStrengths, screen_position: Vec2f, screen_width: i32, screen_height: i32, camera_center: Vec2f) -> AmbienceEnv {
    AmbienceEnv {
        waterfall_strength: s.waterfall_strength,
        waterfall_x: s.waterfall_x,
        waterfall_y: s.waterfall_y,
        lava_x: s.lava_x,
        lava_y: s.lava_y,
        lava_strength: s.lava_strength,
        lavafall_x: s.lavafall_x,
        lavafall_y: s.lavafall_y,
        lavafall_strength: s.lavafall_strength,
        screen_position: Vec2::new(screen_position.x, screen_position.y),
        screen_width,
        screen_height,
        camera_center: Vec2::new(camera_center.x, camera_center.y),
    }
}

#[cfg(test)]
mod tests {
    //! Hand-built fixtures; every expected number is traced from `WaterfallManager.cs` / `Main.cs` by hand (see the
    //! comments), not from the Rust code. World 1000 x 700; screen 1920 x 1080.
    use super::*;
    use crate::World;
    use trs_audio::ambience::{ambience, AmbienceState};

    const SW: i32 = 1920;
    const SH: i32 = 1080;

    fn world() -> World {
        World::new(1000, 700)
    }

    /// Screen position that puts the screen centre on pixel (cx, cy).
    fn screen_at(cx: f32, cy: f32) -> Vec2f {
        Vec2f::new(cx - (SW / 2) as f32, cy - (SH / 2) as f32)
    }

    fn env_at(cx: f32, cy: f32) -> WaterfallEnv {
        let mut e = WaterfallEnv::new(screen_at(cx, cy), SW, SH);
        e.liquid_alpha[0] = 1.0;
        e
    }

    /// A half brick at (500, 300) with a pool to its left (liquid 255 at (499, 300), type `liquid_type`) and an open
    /// right side: `FindWaterfalls` 144-176 finds one waterfall at (500, 300). The column then falls along x = 501 from
    /// y = 300 to the liquid tile (501, 305), where `k = 1000` ends the walk (850-853).
    fn fall_world(liquid_type: u8) -> World {
        let mut w = world();
        let t = w.tile_mut(500, 300);
        t.tile_type = 0;
        t.set_active(true);
        t.set_half_brick(true);
        let p = w.tile_mut(499, 300);
        p.liquid = 255;
        p.set_liquid_type(liquid_type);
        let e = w.tile_mut(501, 305);
        e.liquid = 100;
        w
    }

    /// The step positions of `fall_world`'s walk, in tiles.
    const WALK: [(i32, i32); 7] = [(500, 300), (501, 300), (501, 301), (501, 302), (501, 303), (501, 304), (501, 305)];

    fn falloff(x: i32, y: i32, cx: f32, cy: f32) -> f64 {
        let dx = ((x * 16 + 8) as f64 - cx as f64).abs();
        let dy = ((y * 16 + 8) as f64 - cy as f64).abs();
        if dx < 3840.0 && dy < 2160.0 {
            let s = 1.0 - (dx * dx + dy * dy).sqrt() / (1920.0 * 0.75);
            if s > 0.0 {
                return s;
            }
        }
        0.0
    }

    fn near(a: f32, b: f64) {
        assert!((a as f64 - b).abs() < 1e-3, "{a} vs {b}");
    }

    #[test]
    fn waterfall_found_and_tallied() {
        let w = fall_world(0);
        let env = env_at(8024.0, 4840.0);
        let mut s = AmbientScan::new();
        s.find_waterfalls(&w, &env, true);
        assert_eq!(s.waterfalls, vec![WaterfallData { x: 500, y: 300, r#type: 0 }]);
        s.draw_waterfalls(&w, &env);
        // Centre (8024, 4840): the seven steps are at (16,32) (0,32) (0,16) (0,0) (0,16) (0,32) (0,48) pixels
        // (dx, dy), so strength = 7 - (sqrt(1280) + 32 + 16 + 0 + 16 + 32 + 48) / 1440 = 6.8974.
        let hand = 7.0 - (1280.0f64.sqrt() + 32.0 + 16.0 + 0.0 + 16.0 + 32.0 + 48.0) / 1440.0;
        near(s.strengths.waterfall_strength, hand);
        let exp: f64 = WALK.iter().map(|&(x, y)| falloff(x, y, 8024.0, 4840.0)).sum();
        near(s.strengths.waterfall_strength, exp);
        // X: 8008 at the first step (dx 16), then 501 gives dx 0 < 16 -> 8024.
        assert_eq!(s.strengths.waterfall_x, 8024.0);
        // Y: vanilla stores the X distance (`num3 = num39`): step 1 stores 16 (y 4808), steps 2 and 3 have dy 32 and 16,
        // not below 16; step 4 has dy 0 < 16 -> y 4840 and the stored value becomes dx = 0.
        assert_eq!(s.strengths.waterfall_y, 4840.0);
        // No lava anywhere: the lavafall statics are written with their empty values.
        assert_eq!(s.strengths.lavafall_x, -1.0);
        assert_eq!(s.strengths.lavafall_strength, 0.0);
    }

    #[test]
    fn lavafall_goes_to_the_lavafall_statics() {
        let w = fall_world(1);
        let env = env_at(8024.0, 4840.0);
        let mut s = AmbientScan::new();
        s.find_waterfalls(&w, &env, true);
        assert_eq!(s.waterfalls[0].r#type, WF_LAVA);
        let lights = s.draw_waterfalls(&w, &env);
        let exp: f64 = WALK.iter().map(|&(x, y)| falloff(x, y, 8024.0, 4840.0)).sum();
        near(s.strengths.lavafall_strength, exp);
        assert_eq!(s.strengths.lavafall_x, 8024.0);
        assert_eq!(s.strengths.lavafall_y, 4840.0);
        assert_eq!(s.strengths.waterfall_strength, 0.0);
        assert_eq!(s.strengths.waterfall_x, -1.0);
        // AddLight type 1 at every step (mouseTextColor 255): r = (0.55 + 15/900) * 0.4, g = r * 0.3, b = r * 0.1.
        assert_eq!(lights.len(), 7);
        let r = (0.55f32 + 15.0 / 900.0) * 0.4;
        assert_eq!(lights[0], WaterfallLight { x: 500, y: 300, r, g: r * 0.3, b: r * 0.1 });
    }

    #[test]
    fn honey_and_shimmer_types_and_the_water_to_lava_priority() {
        let mut w = fall_world(2);
        let env = env_at(8024.0, 4840.0);
        let mut s = AmbientScan::new();
        s.find_waterfalls(&w, &env, true);
        assert_eq!(s.waterfalls[0].r#type, WF_HONEY);
        // Honey and shimmer give no ambient strength at all (the tally excludes 14 and 25).
        s.draw_waterfalls(&w, &env);
        assert_eq!(s.strengths, AmbientStrengths::default());
        w.tile_mut(499, 300).set_liquid_type(3);
        s.find_waterfalls(&w, &env, true);
        assert_eq!(s.waterfalls[0].r#type, WF_SHIMMER);
        // Lava on any of the three tiles wins over honey on another (the `if` chain at 151-166).
        w.tile_mut(500, 299).liquid = 5;
        w.tile_mut(500, 299).set_liquid_type(1);
        s.find_waterfalls(&w, &env, true);
        assert_eq!(s.waterfalls[0].r#type, WF_LAVA);
    }

    #[test]
    fn spouts_and_rain_light() {
        let mut w = world();
        w.tile_mut(500, 300).tile_type = 717;
        w.tile_mut(500, 300).set_active(true);
        w.tile_mut(600, 300).tile_type = 196;
        w.tile_mut(600, 300).set_active(true);
        w.tile_mut(640, 300).tile_type = 460;
        w.tile_mut(640, 300).set_active(true);
        w.tile_mut(500, 310).set_active(true); // floor: tile type 0 is solid
        // A spout with a solid tile below it makes no waterfall.
        w.tile_mut(620, 300).tile_type = 196;
        w.tile_mut(620, 300).set_active(true);
        w.tile_mut(620, 301).set_active(true);
        let env = env_at(8008.0, 4900.0);
        let mut s = AmbientScan::new();
        s.find_waterfalls(&w, &env, true);
        let types: Vec<(i32, i32, i32)> = s.waterfalls.iter().map(|d| (d.x, d.y, d.r#type)).collect();
        assert_eq!(types, vec![(500, 301, 26), (600, 301, 11), (640, 301, 22)]);
        let lights = s.draw_waterfalls(&w, &env);
        // Type 26: waterfallDist 100 / 4 = 25 steps; the floor at y = 310 is reached at step 9 (y = 301 + 9), the light
        // of that step is added and the loop ends: y = 301..=310. The other two rain types add no light.
        assert_eq!(lights.iter().map(|l| l.y).collect::<Vec<_>>(), (301..=310).collect::<Vec<_>>());
        let r = (0.55f32 + 15.0 / 900.0) * 0.6;
        assert_eq!(lights[0], WaterfallLight { x: 500, y: 301, r, g: r * 0.3, b: r * 0.1 });
        // Rain columns never reach the tally.
        assert_eq!(s.strengths, AmbientStrengths::default());
    }

    #[test]
    fn rescan_cadence_cap_and_quality() {
        let w = fall_world(0);
        let env = env_at(8024.0, 4840.0);
        let mut s = AmbientScan::new();
        for _ in 0..29 {
            s.find_waterfalls(&w, &env, false);
            assert!(s.waterfalls.is_empty());
        }
        s.find_waterfalls(&w, &env, false);
        assert_eq!(s.waterfalls.len(), 1, "the 30th call scans");
        assert!(s.check_for_waterfall(500, 300));
        assert!(!s.check_for_waterfall(501, 300));
        // The cap is `(int)(maxWaterfallCount * gfxQuality)`: 0 allows none, and half quality of a limit of 1 gives (int)0.5 = 0.
        let mut s2 = AmbientScan::new();
        s2.set_max_waterfall_count(1);
        let mut half = env;
        half.gfx_quality = 0.5;
        s2.find_waterfalls(&w, &half, true);
        assert!(s2.waterfalls.is_empty());
        s2.find_waterfalls(&w, &env, true);
        assert_eq!(s2.waterfalls.len(), 1);
        s2.set_max_waterfall_count(-4);
        assert_eq!(s2.max_waterfall_count, 0);
    }

    #[test]
    fn distance_falloff() {
        let w = fall_world(0);
        // Screen centre moved right by 720 px: each step is ~720 px away: strength 1 - d/1440 ~ 0.5 per step.
        let env = env_at(8024.0 + 720.0, 4840.0);
        let mut s = AmbientScan::new();
        s.find_waterfalls(&w, &env, true);
        s.draw_waterfalls(&w, &env);
        let exp: f64 = WALK.iter().map(|&(x, y)| falloff(x, y, 8744.0, 4840.0)).sum();
        assert!(exp > 3.0 && exp < 4.0);
        near(s.strengths.waterfall_strength, exp);
        // 1500 px away (> 0.75 screen widths): in range of the 2-screen box but the term is negative and is skipped.
        let env = env_at(8024.0 + 1500.0, 4840.0);
        s.draw_waterfalls(&w, &env);
        assert_eq!(s.strengths.waterfall_strength, 0.0);
        assert_eq!(s.strengths.waterfall_x, 8024.0, "the nearest column is still recorded");
        // 4000 px away (beyond 2 screen widths): no strength; the position is still the nearest step.
        let env = env_at(8024.0 + 4000.0, 4840.0);
        s.draw_waterfalls(&w, &env);
        assert_eq!(s.strengths.waterfall_strength, 0.0);
        assert_eq!(s.strengths.waterfall_x, 8024.0);
    }

    #[test]
    fn statics_are_overwritten_per_draw_and_kept_without_one() {
        let mut w = fall_world(0);
        let env = env_at(8024.0, 4840.0);
        let mut s = AmbientScan::new();
        assert_eq!(s.strengths, AmbientStrengths::default());
        s.find_waterfalls(&w, &env, true);
        s.draw_waterfalls(&w, &env);
        let first = s.strengths;
        assert!(first.waterfall_strength > 6.0);
        // No liquid style is visible: no DrawWaterfall call, the statics stay.
        let mut dark = env;
        dark.liquid_alpha = [0.0; 15];
        dark.liquid_alpha[1] = 1.0; // index 1, 11 and 14 are not among the styles `Draw` tests
        dark.liquid_alpha[11] = 1.0;
        dark.liquid_alpha[14] = 1.0;
        assert!(!dark.any_draw_call());
        s.draw_waterfalls(&w, &dark);
        assert_eq!(s.strengths, first);
        // The waterfall disappears; the next draw overwrites the statics with the empty values (not a gradual decay).
        w.tile_mut(499, 300).liquid = 0;
        s.find_waterfalls(&w, &env, true);
        assert!(s.waterfalls.is_empty());
        s.draw_waterfalls(&w, &env);
        assert_eq!(s.strengths, AmbientStrengths::default());
        // Each of the twelve tested indices alone is enough for a draw call.
        for &i in &WATERFALL_ALPHA_INDICES {
            let mut e = env;
            e.liquid_alpha = [0.0; 15];
            e.liquid_alpha[i] = 0.2;
            assert!(e.any_draw_call());
        }
    }

    #[test]
    fn liquid_alpha_steps_like_draw_waters() {
        let mut a = [0.0f32; 15];
        for _ in 0..3 {
            step_liquid_alpha(&mut a, 2);
        }
        assert!((a[2] - 0.6).abs() < 1e-6);
        step_liquid_alpha(&mut a, 3);
        assert!((a[2] - 0.4).abs() < 1e-6);
        assert!((a[3] - 0.2).abs() < 1e-6);
        // A lava, honey or shimmer water style changes nothing (58750).
        let b = a;
        step_liquid_alpha(&mut a, 1);
        assert_eq!(a, b);
    }

    fn pool_world() -> World {
        let mut w = world();
        for x in 500..=502 {
            let t = w.tile_mut(x, 300);
            t.liquid = 255;
            t.set_liquid_type(1);
        }
        w
    }

    fn lava_env<'a>(b: &'a dyn Fn(i32, i32) -> f32, retro: bool) -> LavaPassEnv<'a> {
        LavaPassEnv {
            retro,
            bg: false,
            draw_to_screen: true,
            off_screen_range: 0,
            screen_position: screen_at(8024.0, 4808.0),
            screen_width: SW,
            screen_height: SH,
            brightness: b,
        }
    }

    #[test]
    fn lava_pool_tally() {
        let w = pool_world();
        let lit = |_: i32, _: i32| 1.0f32;
        let mut s = AmbientScan::new();
        assert!(s.lava_pass(&w, &lava_env(&lit, true)));
        // Three tiles at 16, 0, 16 px from the centre, all at dy 0: 3 - 32 / 1440.
        near(s.strengths.lava_strength, 3.0 - 32.0 / 1440.0);
        assert_eq!(s.strengths.lava_x, 8024.0);
        assert_eq!(s.strengths.lava_y, 4808.0);
        // A second oldDrawWater call in the same DrawWaters skips lava tiles and leaves the statics alone (59221).
        let moved = LavaPassEnv { screen_position: screen_at(0.0, 0.0), ..lava_env(&lit, true) };
        assert!(!s.lava_pass(&w, &moved));
        near(s.strengths.lava_strength, 3.0 - 32.0 / 1440.0);
        // The next DrawWaters resets `drewLava`; an empty view overwrites with the empty values (-1, -1, 0).
        s.begin_draw_waters();
        assert!(s.lava_pass(&w, &moved));
        assert_eq!((s.strengths.lava_x, s.strengths.lava_y, s.strengths.lava_strength), (-1.0, -1.0, 0.0));
    }

    #[test]
    fn lava_pool_needs_retro_light_and_non_solid() {
        let w = pool_world();
        let lit = |_: i32, _: i32| 1.0f32;
        let dark = |_: i32, _: i32| 0.0f32;
        let mut s = AmbientScan::new();
        // Colour lighting (the default): `DrawLiquid` never reaches `oldDrawWater`; the statics never change.
        assert!(!s.lava_pass(&w, &lava_env(&lit, false)));
        assert_eq!(s.strengths, AmbientStrengths::default());
        // Retro, but no light on the tiles: they are skipped (58870); the pass still writes its empty result.
        assert!(s.lava_pass(&w, &lava_env(&dark, true)));
        assert_eq!(s.strengths.lava_strength, 0.0);
        assert_eq!(s.strengths.lava_x, -1.0);
        // The background pass ignores the light.
        s.begin_draw_waters();
        let bg = LavaPassEnv { bg: true, ..lava_env(&dark, true) };
        assert!(s.lava_pass(&w, &bg));
        assert!(s.strengths.lava_strength > 2.9);
        // A solid active tile in the same cell hides the lava.
        let mut w2 = pool_world();
        for x in 500..=502 {
            w2.tile_mut(x, 300).set_active(true);
        }
        s.begin_draw_waters();
        assert!(s.lava_pass(&w2, &lava_env(&lit, true)));
        assert_eq!(s.strengths.lava_strength, 0.0);
        // Water in the pool is not lava.
        let mut w3 = pool_world();
        for x in 500..=502 {
            w3.tile_mut(x, 300).set_liquid_type(0);
        }
        s.begin_draw_waters();
        s.lava_pass(&w3, &lava_env(&lit, true));
        assert_eq!(s.strengths.lava_strength, 0.0);
    }

    #[test]
    fn pipeline_scan_to_ambience_to_sound_request() {
        // Waterfall: the strength 6.897 becomes sound 34 with Style (int) 6 at the nearest column.
        let w = fall_world(0);
        let env = env_at(8024.0, 4840.0);
        let mut s = AmbientScan::new();
        s.find_waterfalls(&w, &env, true);
        s.draw_waterfalls(&w, &env);
        let cam = Vec2f::new(8024.0, 4840.0);
        let aenv = to_ambience_env(&s.strengths, env.screen_position, SW, SH, cam);
        assert_eq!(aenv.waterfall_x, 8024.0);
        let mut st = AmbienceState::default();
        let mut got = Vec::new();
        for tick in 0..30 {
            for r in ambience(&mut st, &aenv) {
                got.push((tick, r));
            }
        }
        assert_eq!(got.iter().map(|(t, _)| *t).collect::<Vec<_>>(), vec![14, 29]);
        let r = got[0].1;
        assert_eq!((r.style_id, r.x, r.y, r.style), (34, 8024, 4840, 6));
        // The waterfall dries up: the next run sends the stop request at the camera centre.
        let mut w2 = w.clone();
        w2.tile_mut(499, 300).liquid = 0;
        s.find_waterfalls(&w2, &env, true);
        s.draw_waterfalls(&w2, &env);
        let aenv = to_ambience_env(&s.strengths, env.screen_position, SW, SH, cam);
        let mut stop = Vec::new();
        for _ in 0..15 {
            stop.extend(ambience(&mut st, &aenv));
        }
        assert_eq!(stop.len(), 1);
        assert_eq!((stop[0].style_id, stop[0].x, stop[0].y, stop[0].style), (34, 8024, 4840, 0));

        // Lavafall plus lava pool: sound 35 starts only because the lavafall strength is above 0; the Style is
        // (int)(lavafall + lava) and the position is the nearer source by Manhattan distance to the screen centre.
        let mut w = fall_world(1);
        for x in 520..=522 {
            let t = w.tile_mut(x, 302);
            t.liquid = 255;
            t.set_liquid_type(1);
        }
        let mut s = AmbientScan::new();
        s.find_waterfalls(&w, &env, true);
        s.draw_waterfalls(&w, &env);
        let lit = |_: i32, _: i32| 1.0f32;
        let lenv = LavaPassEnv { screen_position: env.screen_position, ..lava_env(&lit, true) };
        s.begin_draw_waters();
        assert!(s.lava_pass(&w, &lenv));
        let fall: f64 = WALK.iter().map(|&(x, y)| falloff(x, y, 8024.0, 4840.0)).sum();
        // The lava pool of `fall_world(1)` at (499, 300) is lava too and is counted.
        let pool: f64 = (520..=522).map(|x| falloff(x, 302, 8024.0, 4840.0)).sum::<f64>() + falloff(499, 300, 8024.0, 4840.0);
        near(s.strengths.lavafall_strength, fall);
        near(s.strengths.lava_strength, pool);
        // Lava pool nearest tile is (520, 302): dx 320. Lavafall nearest is (8024, 4840): distance 0 -> the lavafall wins.
        let aenv = to_ambience_env(&s.strengths, env.screen_position, SW, SH, cam);
        let mut st = AmbienceState::default();
        let mut out = Vec::new();
        for _ in 0..15 {
            out.extend(ambience(&mut st, &aenv));
        }
        assert_eq!(out.len(), 1);
        let r = out[0];
        assert_eq!((r.style_id, r.x, r.y), (35, 8024, 4840));
        assert_eq!(r.style, (fall + pool) as i32);
        // A lava pool alone never starts the loop (vanilla tests the lavafall strength only).
        let mut s = AmbientScan::new();
        s.lava_pass(&w, &lenv);
        let aenv = to_ambience_env(&s.strengths, env.screen_position, SW, SH, cam);
        let mut st = AmbienceState::default();
        let mut none = Vec::new();
        for _ in 0..15 {
            none.extend(ambience(&mut st, &aenv));
        }
        assert!(none.is_empty());
    }

    #[test]
    fn walk_follows_a_slope_and_stops_at_a_dead_end() {
        // A column that lands on a right-facing floor: the walk turns, runs along the floor and ends by the `num29 >= 2`
        // rule at a wall. Floor y = 306 from x = 495 to 505 with a wall tile at (503, 305): the water running right along
        // y = 305 hits it. Steps: (501,300) .. (501,305) down (6), then (502,305); at (502,305) t6 is solid and
        // t4 empty: direction -1 (n29 stays 0: n17 was 1 -> n29 += 1 = 1); at (501,305) ... the walk ends when n29 reaches 2.
        let mut w = fall_world(0);
        w.tile_mut(501, 305).liquid = 0;
        for x in 495..=505 {
            w.tile_mut(x, 306).set_active(true);
        }
        w.tile_mut(503, 305).set_active(true);
        w.tile_mut(499, 305).set_active(true);
        let env = env_at(8024.0, 4840.0);
        let mut s = AmbientScan::new();
        s.find_waterfalls(&w, &env, true);
        s.draw_waterfalls(&w, &env);
        // Hand trace (state n17, n29 at each step, all steps are tallied once):
        //  (500,300) half brick, water on the left: n32 = 1, n17 = 1.
        //  (501,300)..(501,304): open below, n33 = 1 (n29 = 0).
        //  (501,305): floor below; t4 = (500,305) empty, t6 = (502,305) empty: branch 5 (n32 = n17 = 1).
        //  (502,305): t6 = (503,305) solid, t4 empty: branch 4 (n17 = 1: n29 = 1), n32 = -1, n17 = -1.
        //  (501,305): branch 4 again? t6 is now (502,305) empty; t4 = (500,305) empty: branch 5: n32 = n17 = -1.
        //  (500,305): t4 = (499,305) solid, t6 empty: branch 3 (n17 = -1: n29 = 2), n32 = 1 then `n29 >= 2` flips n17 = 1, n32 = -1.
        //  loop top: n29 >= 2 -> break.
        let steps = [(500, 300), (501, 300), (501, 301), (501, 302), (501, 303), (501, 304), (501, 305), (502, 305), (501, 305), (500, 305)];
        let exp: f64 = steps.iter().map(|&(x, y)| falloff(x, y, 8024.0, 4840.0)).sum();
        near(s.strengths.waterfall_strength, exp);
    }

    #[test]
    fn conversion_copies_every_field() {
        let st = AmbientStrengths { waterfall_x: 1.0, waterfall_y: 2.0, waterfall_strength: 3.0, lavafall_x: 4.0, lavafall_y: 5.0, lavafall_strength: 6.0, lava_x: 7.0, lava_y: 8.0, lava_strength: 9.0 };
        let e = to_ambience_env(&st, Vec2f::new(10.0, 11.0), 12, 13, Vec2f::new(14.0, 15.0));
        assert_eq!((e.waterfall_x, e.waterfall_y, e.waterfall_strength), (1.0, 2.0, 3.0));
        assert_eq!((e.lavafall_x, e.lavafall_y, e.lavafall_strength), (4.0, 5.0, 6.0));
        assert_eq!((e.lava_x, e.lava_y, e.lava_strength), (7.0, 8.0, 9.0));
        assert_eq!((e.screen_position, e.screen_width, e.screen_height, e.camera_center), (Vec2::new(10.0, 11.0), 12, 13, Vec2::new(14.0, 15.0)));
    }
}
