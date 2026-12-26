//! Plan 69 (7f1b-geo, surface part): the geometry that vanilla's `DrawSurfaceBG` (Main.cs 60628-62868) and `DrawBG`'s
//! prelude (65360) write, with the draws removed. Each function follows vanilla's float order and branch order.
//!
//! Ported (the writes of `bgTopY`, `bgStartX`, `bgStartY`, `bgLoopsY`, `bgScale`, `bgParallax`, `bgWidthScaled`,
//! `ColorOfSurfaceBackgroundsModified`, and the cloud background's `cloudBGAlpha` and `cloudBGX`):
//! * `DrawBG`'s prelude: `scAdj` (`ComputeScAdj`), `bgScale = 1`, `bgWidthScaled`, and the colour copy.
//! * `DrawSurfaceBG` (60628): the cloud background, the back mountains (`BackMountainsStep1` / `Step2`), the front layers
//!   (forest, corruption, desert, jungle, hallow, snow, crimson, mushroom, the good/evil desert swaps) and the fog.
//! * `SetBackgroundOffsets` (61729), through the table `bg_offsets_table` (generated from the C# text).
//! * `DrawSurfaceBG_GetLayerYOffset` (61082).
//!
//! NOT ported here (the rest of 7f1b-geo):
//! * `DrawBackground`'s layers (53971-56200), which write the same fields after `DrawBG`; the recorded final values
//!   are theirs wherever they write, so the final check stays FAIL until they are ported.
//! * `Cloud.resetClouds` / `Cloud.UpdateClouds` and the other `Main.rand` calls before the mushroom draw: they consume the
//!   same `rand` stream, so the mushroom colour (`rand.Next(28, 42)`) of a glowshroom state differs until they are ported.
//! * `UpdateOceanWaterLineForAmbience` (writes the ambience cache, not one of the fields), the sky calls (`SkyManager`,
//!   `HorizonRenderer`), `DrawChangeOverlay`, `GetBackgroundRect` and every sprite draw (7f3-7f4).
//! * the hallow block's `color` (a draw-only local) and the clouds' draws.

use crate::bg_cloud::{cloud_colour, draw_clouds_closer, draw_clouds_closest, draw_clouds_distant, Cloud, CloudDraw};
use crate::bg_draw::{BgDraw, Sheet};
use crate::bg_offsets_table::offset_case;
use crate::bg_state::BgState;
use crate::sky_registry::{SkyRegistry, SkyWorld};
use trs_world::rng::UnifiedRandom;

/// `Math.IEEERemainder(x, y)` with the exact `fmod` remainder and round-half-even on ties, as .NET computes it.
pub fn ieee_remainder(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    let reg = x % y;
    if reg.is_nan() {
        return f64::NAN;
    }
    if reg == 0.0 {
        return 0.0f64.copysign(x);
    }
    let ay = y.abs();
    let ar = reg.abs();
    let alt = ay - ar;
    if alt < ar {
        return -reg.signum() * alt;
    }
    if alt == ar {
        let q = ((x - reg) / y).round();
        let odd = (q % 2.0).abs() == 1.0;
        return if odd { -reg } else { reg };
    }
    reg
}

/// XNA's `Color * float` on a packed colour (R | G << 8 | B << 16 | A << 24), as `trs_world::draw::color_mul` does it.
fn unpack(c: u32) -> [u8; 4] {
    [(c & 0xff) as u8, ((c >> 8) & 0xff) as u8, ((c >> 16) & 0xff) as u8, (c >> 24) as u8]
}

fn pack(c: [u8; 4]) -> u32 {
    c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16 | (c[3] as u32) << 24
}

fn color_mul(c: u32, s: f32) -> u32 {
    let v = unpack(c).map(|x| ((x as f32 * s) as i32).clamp(0, 255) as u8);
    pack(v)
}

/// The sheet sizes (`Main.backgroundWidth` / `backgroundHeight`), indexed by the background texture index.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SheetSizes {
    pub width: Vec<i32>,
    pub height: Vec<i32>,
}

impl SheetSizes {
    pub fn w(&self, i: i32) -> i32 {
        self.width[i as usize]
    }
    pub fn h(&self, i: i32) -> i32 {
        self.height[i as usize]
    }
}

/// The sheets of four frames, two by two: `LoadBackground` (Main.cs 60350) keeps the size of one frame for them, and
/// `GetBackgroundRect` gives the frame. The ticks of a frame, or `None` for a still sheet.
pub fn frame_ticks(tex: i32) -> Option<u32> {
    match tex {
        235 => Some(20),
        219 | 220 | 221 | 271 | 272 | 273 | 302 | 303 | 305 | 307 | 309 | 311 | 313 | 315 | 317 | 326 | 337 | 338 | 341 => Some(15),
        281 => Some(5),
        _ => None,
    }
}

/// One `BackgroundVariant` of `Main.desertBackgroundSet`: its three ids and `HasAny`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DesertVariant {
    pub backgrounds: [i32; 3],
    pub has_any: bool,
}

/// The background ids the surface draw reads: `Main.treeBGSet1..4`, `cloudBG`, `snowMntBG`, `oceanBG`, the `*BG` arrays,
/// `Main.background`, the desert variant sets, and the `WorldGen` scalars the draw compares with (`desertBG`,
/// `crimsonBG`, `hallowBG`). All of them are world data (the probe's sweep sets them per state).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SurfaceIds {
    pub tree_bg_set: [[i32; 3]; 4],
    pub cloud_bg: [i32; 2],
    pub snow_mnt_bg: [i32; 2],
    pub ocean_bg: i32,
    pub background: i32,
    pub mushroom_bg: [i32; 3],
    pub corrupt_bg: [i32; 3],
    pub crimson_bg: [i32; 3],
    pub hallow_bg: [i32; 3],
    pub snow_bg: [i32; 3],
    pub jungle_bg: [i32; 3],
    pub desert_pure: DesertVariant,
    pub desert_corrupt: DesertVariant,
    pub desert_crimson: DesertVariant,
    pub desert_hallow: DesertVariant,
    /// `WorldGen.desertBG`, `WorldGen.crimsonBG`, `WorldGen.hallowBG`.
    pub world_desert_bg: i32,
    pub world_crimson_bg: i32,
    pub world_hallow_bg: i32,
}

/// The per-frame inputs of the surface draw (explicit fields; the client takes them from the world, the camera, the
/// sky and the settings).
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceEnv {
    /// The sun near the horizon (`HorizonRenderer`).
    pub horizon: crate::bg_horizon::Horizon,
    /// `Main.screenPosition` (x, y) and the screen size.
    pub screen_x: f32,
    pub screen_y: f32,
    pub screen_width: i32,
    pub screen_height: i32,
    pub world_surface: f64,
    pub max_tiles_y: i32,
    /// `Main.atmo`.
    pub atmo: f32,
    /// `Main.dayRate`.
    pub day_rate: i32,
    /// `Main.windSpeedCurrent`.
    pub wind_speed_current: f32,
    /// `Main.cloudBGActive`.
    pub cloud_bg_active: f32,
    /// `SkyManager.Instance.ProcessCloudAlpha()` (the active skies' cloud alpha).
    pub process_cloud_alpha: f32,
    /// `Main.cloudAlpha` and `Main.GraveyardVisualIntensity` (the fog power).
    pub cloud_alpha: f32,
    pub graveyard_visual_intensity: f32,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: i32,
    /// `FocusHelper.AllowSkyMovement`.
    pub allow_sky_movement: bool,
    pub game_menu: bool,
    pub map_fullscreen: bool,
    pub remix_world: bool,
    /// `WorldGen.remixWorldGen`, `WorldGen.drunkWorldGen`, `onlyShimmerOceanWorldsGeneration`, `vampireSeed`, `notTheBeesWorld`.
    pub remix_world_gen: bool,
    pub drunk_world_gen: bool,
    pub only_shimmer_ocean_worlds_generation: bool,
    pub vampire_seed: bool,
    pub not_the_bees_world: bool,
    /// `Main.BackgroundEnabled` (the port covers the enabled path only).
    pub background_enabled: bool,
    /// `Main.backgroundWidth` / `backgroundHeight`.
    pub sizes: SheetSizes,
    /// `GetBackgroundCounter()` (Main.cs 62814): `GameUpdateCount`, or the menu's clock. Drives the animated sheets' frames.
    pub background_counter: u32,
    /// `SceneMetrics.HolyTileCount` (the hallow block's gate; the block itself is not drawn here, see `draw_surface_bg`).
    pub holy_tile_count: i32,
    /// `WorldGen.BackgroundsCache.GetFlashPower(id)` for the areas 0..=12 (the change overlay's black fill).
    pub flash_power: [f32; 13],
}

/// `GetBackgroundRect` (Main.cs 62565): the frame of an animated sheet, or `None` (the whole sheet). The frame is
/// `Frame(2, 2, num % 2, num / 2)` with `Inflate(0, -2)`.
pub fn background_rect(tex: i32, env: &SurfaceEnv) -> Option<[i32; 4]> {
    let div = frame_ticks(tex)?;
    let num = ((env.background_counter / div) % 4) as i32;
    let (w, h) = (env.sizes.w(tex), env.sizes.h(tex));
    // Texture2D.Frame: (w * x, h * y, w, h). Rectangle.Inflate(0, -2): Y += 2, Height -= 4.
    Some([w * (num % 2), h * (num / 2) + 2, w, h - 4])
}

/// `DrawSurfaceBG_DrawChangeOverlay` (Main.cs 62443): a black fill of the screen at the area's flash power.
fn change_overlay(env: &SurfaceEnv, id: usize, out: &mut Vec<BgDraw>) {
    let c = trs_world::draw::color_mul([0, 0, 0, 255], env.flash_power[id]);
    if c == [0, 0, 0, 0] {
        return;
    }
    out.push(BgDraw::rect(Sheet::MagicPixel, [0, 0, env.screen_width, env.screen_height], c));
}

/// `DrawUnderworldBackground`'s last call, `DrawSurfaceBG_DrawChangeOverlay(12)` (Main.cs 53792): the black fill at area
/// 12's flash power, after the underworld layers, inside the underworld gate (`screenY + screenHeight < (maxTilesY - 220)
/// * 16` returns first). Its caller is a `DrawSurfaceBG*` method, so it is in the surface digest; the caller draws it after
/// the underworld layers (the client's order), not after `draw_surface_bg`'s own draws.
pub fn underworld_flash_overlay(env: &SurfaceEnv, out: &mut Vec<BgDraw>) {
    if env.screen_y + (env.screen_height as f32) < (env.max_tiles_y - 220) as f32 * 16f32 {
        return;
    }
    change_overlay(env, 12, out);
}

/// The geometry the surface writes, with the cloud background's own state. The sweep carries it from state to state, as
/// vanilla's statics carry it.
/// The sky calls of the background (plan 69, 7f7a part D): the registry and the sky's world for this tick. `None` (the sky
/// off) draws nothing at a marker, so the output is the sky-less one.
pub struct SkyCalls<'a> {
    pub reg: &'a mut SkyRegistry,
    pub w: &'a SkyWorld,
}

/// `SkyManager.Instance.DrawToDepth(spriteBatch, depth)`: the sky draws of the depth band, at this point of the draw list.
pub(crate) fn sky_to_depth(sky: &mut Option<SkyCalls>, depth: f32, out: &mut Vec<BgDraw>) {
    if let Some(s) = sky.as_mut() {
        s.reg.draw_to_depth(s.w, depth, out);
    }
}

/// `SkyManager.Instance.DrawRemainingDepth(spriteBatch)`.
pub(crate) fn sky_remaining(sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    if let Some(s) = sky.as_mut() {
        s.reg.draw_remaining_depth(s.w, out);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SurfaceGeo {
    pub bg_top_y: f32,
    pub bg_start_x: i32,
    pub bg_start_y: i32,
    pub bg_loops: i32,
    pub bg_loops_y: i32,
    pub bg_scale: f32,
    pub bg_parallax: f64,
    pub bg_width_scaled: i32,
    /// `ColorOfSurfaceBackgroundsModified`, packed.
    pub color_modified: u32,
    pub cloud_bg_alpha: f32,
    pub cloud_bg_x: [f32; 2],
    /// `scAdj`, computed in `DrawBG` by `ComputeScAdj`.
    pub sc_adj: f32,
    /// `hellBlackBoxBottom` (written by `DrawBackground` and its layers, `bg_layers`).
    pub hell_black_box_bottom: f32,
}

/// `Main.DrawSurfaceBG_GetLayerYOffset` (Main.cs 61082).
pub fn layer_y_offset(index: i32) -> i32 {
    match index {
        59 => -550,
        93 | 168 | 169 | 170 => -50,
        171 => -100,
        172 => 130,
        176 => -760,
        177 => -200,
        179 => -100,
        180..=183 => -350,
        246 => -150,
        247 => -150,
        263 => -700,
        269 => -600,
        270 => -50,
        271 => -300,
        272 => -380,
        277 => -260,
        278 => -120,
        280 => -170,
        281 => -300,
        283 => -800,
        332 => -25,
        340 => -25,
        _ => 0,
    }
}

/// `Main.ComputeScAdj` (Main.cs 65337).
pub fn compute_sc_adj(screen_y: f32, screen_height: f32, world_surface: f64, max_tiles_y: i32) -> f32 {
    let mut num = (world_surface * 16.0) as f32 / (screen_y + screen_height);
    let mut num2 = max_tiles_y as f32 * 0.15f32 * 16f32;
    num2 -= screen_y;
    if num2 < 0f32 {
        num2 = 0f32;
    }
    num2 *= 0.00025f32;
    let num3 = num2 * num2;
    num *= 0.45f32 - num3;
    if max_tiles_y <= 1200 {
        return num * -500f32;
    }
    if max_tiles_y <= 1800 {
        return num * -300f32;
    }
    num * -150f32
}

/// `Main.ShouldDrawSurfaceBackground` (Main.cs 60969).
pub fn should_draw_surface_background(env: &SurfaceEnv) -> bool {
    let mut result = false;
    if (!env.remix_world || (env.game_menu && !env.remix_world_gen)) && (!env.remix_world_gen || !env.drunk_world_gen) {
        result = true;
    }
    if env.map_fullscreen {
        result = false;
    }
    result
}

/// The part of `DrawBG` (Main.cs 65360) before its style transition that writes the surface geometry: `scAdj`, the scale
/// reset, `bgWidthScaled` (from `treeMntBGSet1[0]`) and the colour copy. Vanilla's `Cloud.resetClouds` (called first)
/// is not here (see the module note).
pub fn draw_bg_prelude(st: &BgState, g: &mut SurfaceGeo, env: &SurfaceEnv) {
    g.sc_adj = compute_sc_adj(env.screen_y, env.screen_height as f32, env.world_surface, env.max_tiles_y);
    if env.game_menu {
        g.sc_adj = 0f32;
    }
    g.bg_scale = 1f32;
    g.bg_width_scaled = (env.sizes.w(st.tree_mnt_bg_set[0][0]) as f32 * g.bg_scale) as i32;
    g.color_modified = st.color_of_the_skies;
}

/// `SetBackgroundOffsets` (Main.cs 61729).
fn set_background_offsets(g: &mut SurfaceGeo, id: i32, mag: f32, push: i32) {
    let mut num = 0;
    let mut num2 = 0;
    if let Some(case) = offset_case(id) {
        if let Some(s) = case.scale {
            g.bg_scale = s;
        }
        if let Some(p) = case.parallax {
            g.bg_parallax = p;
        }
        num = case.num;
        num2 = case.num2;
    }
    if num != 0 || num2 != 0 {
        g.bg_top_y = mag * (num as f32) + (num2 as f32) + g.sc_adj + (push as f32);
    }
}

/// `DrawSurfaceBG_DrawBackMountainsLayer` (Main.cs 61067): `bgTopY` moves by the layer's offset, the layer's loop draws at
/// `ColorOfSurfaceBackgroundsModified`, and `bgTopY` moves back.
fn back_mountains_layer(g: &mut SurfaceGeo, env: &SurfaceEnv, tex: i32, out: &mut Vec<BgDraw>) {
    if tex >= 0 {
        let num = layer_y_offset(tex);
        g.bg_top_y += num as f32;
        for i in 0..g.bg_loops {
            let x = g.bg_start_x.wrapping_add(g.bg_width_scaled.wrapping_mul(i)) as f32;
            out.push(BgDraw::sprite_full(Sheet::Background(tex), [x, g.bg_top_y], background_rect(tex, env), unpack(g.color_modified), g.bg_scale, 0));
        }
        g.bg_top_y -= num as f32;
    }
}

/// `DrawSurfaceBG_BackMountainsStep1` (Main.cs 61146).
fn back_mountains_step1(st: &BgState, g: &mut SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    let base = st.color_of_surface_backgrounds_base;
    g.bg_top_y = mag * 1300f32 + 1090f32 + g.sc_adj + (push as f32);
    g.bg_scale = 1f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.15;
    // Main.cs 61154: DrawToDepth(1 / bgParallax) after the parallax set, before any draw.
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_width_scaled = (1024f32 * g.bg_scale) as i32;
    g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, g.bg_width_scaled as f64) - ((g.bg_width_scaled / 2) as f64)) as i32;
    if g.bg_width_scaled == 0 {
        g.bg_width_scaled = 1024;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    if env.game_menu {
        g.bg_top_y = (100 + push) as f32;
    }
    if !((env.screen_y as f64) < env.world_surface * 16.0 + 16.0) {
        return;
    }
    let a = st.alpha_far_back_layer;
    let tm = st.tree_mnt_bg_set;
    if a[0] > 0f32 {
        g.color_modified = color_mul(base, a[0]);
        back_mountains_layer(g, env, tm[0][0], out);
    }
    if a[10] > 0f32 {
        g.color_modified = color_mul(base, a[10]);
        back_mountains_layer(g, env, tm[1][0], out);
    }
    if a[11] > 0f32 {
        g.color_modified = color_mul(base, a[11]);
        back_mountains_layer(g, env, tm[2][0], out);
    }
    if a[12] > 0f32 {
        g.color_modified = color_mul(base, a[12]);
        back_mountains_layer(g, env, tm[3][0], out);
    }
    if a[1] > 0f32 {
        g.color_modified = color_mul(base, a[1]);
        if ids.world_desert_bg != 4 {
            back_mountains_layer(g, env, 23, out);
        }
    }
    if a[2] > 0f32 {
        g.color_modified = color_mul(base, a[2]);
        back_mountains_layer(g, env, 24, out);
    }
    if a[4] > 0f32 {
        g.color_modified = color_mul(base, a[4]);
        back_mountains_layer(g, env, ids.snow_mnt_bg[0], out);
    }
    if a[5] > 0f32 {
        g.color_modified = color_mul(base, a[5]);
        if ids.world_crimson_bg != 5 {
            back_mountains_layer(g, env, 24, out);
        }
    }
    if a[6] > 0f32 && ids.world_hallow_bg == 3 {
        g.color_modified = color_mul(base, a[6]);
        back_mountains_layer(g, env, 246, out);
    }
    // Main.cs 61220: DrawToDepth(5f) after the layers (the non-returning path).
    sky_to_depth(sky, 5f32, out);
}

/// `DrawSurfaceBG_BackMountainsStep2` (Main.cs 61223).
fn back_mountains_step2(st: &BgState, g: &mut SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    if env.game_menu {
        g.bg_top_y = (230 + push) as f32;
        g.bg_start_x -= 500;
    }
    let base = st.color_of_surface_backgrounds_base;
    update_ocean_water_line_for_ambience(st, g, ids);
    // Main.cs 61232: DrawToDepth(1 / bgParallax) before the screen-height return.
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    if !((env.screen_y as f64) < env.world_surface * 16.0 + 16.0) {
        return;
    }
    let a = st.alpha_far_back_layer;
    let tm = st.tree_mnt_bg_set;
    if a[0] > 0f32 {
        g.color_modified = color_mul(base, a[0]);
        if tm[0][1] > -1 {
            back_mountains_layer(g, env, tm[0][1], out);
        }
    }
    if a[1] > 0f32 {
        g.color_modified = color_mul(base, a[1]);
        if ids.world_desert_bg != 4 {
            back_mountains_layer(g, env, 22, out);
        }
    }
    if a[2] > 0f32 {
        g.color_modified = color_mul(base, a[2]);
        back_mountains_layer(g, env, 25, out);
    }
    if a[3] > 0f32 {
        g.color_modified = color_mul(base, a[3]);
        back_mountains_layer(g, env, ids.ocean_bg, out);
    }
    if a[4] > 0f32 {
        g.color_modified = color_mul(base, a[4]);
        back_mountains_layer(g, env, ids.snow_mnt_bg[1], out);
    }
    if a[5] > 0f32 {
        g.color_modified = color_mul(base, a[5]);
        if ids.world_crimson_bg != 5 {
            back_mountains_layer(g, env, 42, out);
        }
    }
    if a[6] > 0f32 && ids.world_hallow_bg == 3 {
        g.color_modified = color_mul(base, a[6]);
        back_mountains_layer(g, env, 247, out);
    }
    if a[10] > 0f32 {
        g.color_modified = color_mul(base, a[10]);
        if tm[1][1] > -1 {
            back_mountains_layer(g, env, tm[1][1], out);
        }
    }
    if a[11] > 0f32 {
        g.color_modified = color_mul(base, a[11]);
        if tm[2][1] > -1 {
            back_mountains_layer(g, env, tm[2][1], out);
        }
    }
    if a[12] > 0f32 {
        g.color_modified = color_mul(base, a[12]);
        if tm[3][1] > -1 {
            back_mountains_layer(g, env, tm[3][1], out);
        }
    }
}

/// `UpdateOceanWaterLineForAmbience` (Main.cs 61307): it writes the ambience cache only, not one of the recorded fields,
/// so the port reads what it reads and writes nothing (the cache belongs to the ambience step).
fn update_ocean_water_line_for_ambience(st: &BgState, g: &SurfaceGeo, ids: &SurfaceIds) {
    let _ = (st, g, ids);
}

/// Vanilla's `colorOfSurfaceBackgroundsModified` local of a mushroom pass (Main.cs 61328-61531): the field's colour with
/// `x`, `y`, `z` (the pass's vector, scaled) raised into R, G and B where they exceed it (`(byte)` truncation); alpha is
/// the field's. `num` is the pass's layer factor, `num5` its random-and-pulse term (the caller computes it).
fn mushroom_color(base: [u8; 4], num4: f32, v: [f32; 3], num: f32, num5: f32) -> [u8; 4] {
    let mut x = v[0];
    let mut y = v[1] + num5 / 2f32;
    let mut z = v[2] + num5;
    x *= 255f32;
    y *= 255f32;
    z *= 255f32;
    x *= num * num4;
    y *= num * num4;
    z *= num * num4;
    merge_surface_color(base, x, y, z)
}

/// The third pass (Main.cs 61500-61523): the 255 factor and `num3` are one multiplier, `255f * num4 * num3`, with no
/// separate 255 multiply on the vector.
fn mushroom_color3(base: [u8; 4], num4: f32, v: [f32; 3], num3: f32, num5: f32) -> [u8; 4] {
    let k = 255f32 * num4 * num3;
    let mut x = v[0];
    let mut y = v[1] + num5 / 2f32;
    let mut z = v[2] + num5;
    x *= k;
    y *= k;
    z *= k;
    merge_surface_color(base, x, y, z)
}

fn merge_surface_color(base: [u8; 4], mut x: f32, mut y: f32, mut z: f32) -> [u8; 4] {
    let mut c = base;
    if x > 255f32 {
        x = 255f32;
    }
    if y > 255f32 {
        y = 255f32;
    }
    if z > 255f32 {
        z = 255f32;
    }
    if x > c[0] as f32 {
        c[0] = x as u8;
    }
    if y > c[1] as f32 {
        c[1] = y as u8;
    }
    if z > c[2] as f32 {
        c[2] = z as u8;
    }
    c
}

/// `DrawSurfaceBG_Mushroom` (Main.cs 61328): the three layers with their colour passes. Each pass draws
/// `Main.rand.Next(28, 42)` once (the first before layer 0, the second after its draw, the third after layer 1's), and
/// its colour is the field raised by the pass's vector. A pass runs only when the earlier layers did not return.
/// `SkyManager.DrawToDepth` (the sky calls) is not ported (7f5, 7f7a).
fn mushroom(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, rand: &mut UnifiedRandom, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    let base = unpack(g.color_modified);
    let num4 = base[3] as f32 / 255f32;
    let v1 = [0.1f32 * 3f32, 0.15f32 * 3f32, 0.3f32 * 3f32];
    let v2 = [0.1f32 * 3f32, 0.175f32 * 3f32, 0.3f32 * 3f32];
    let v3 = [0.125f32 * 3f32, 0.2f32 * 3f32, 0.3f32 * 3f32];
    // Pass 1, then layer 0.
    let num5 = rand.next_range(28, 42) as f32 * 0.001f32 + (270 - env.mouse_text_color) as f32 / 5000f32;
    let c0 = mushroom_color(base, num4, v1, 0.5f32, num5);
    g.bg_scale = 1.25f32;
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
    g.bg_parallax = 0.4;
    // Main.cs 61385: DrawToDepth(1 / bgParallax) after pass 1's parallax, before its return check.
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    set_background_offsets(g, t[0], mag, push);
    g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, g.bg_width_scaled as f64) - ((g.bg_width_scaled / 2) as f64)) as i32;
    g.bg_top_y = mag * 1800f32 + 1400f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[0], mag, push);
    if env.game_menu {
        g.bg_top_y = (320 + push) as f32;
    }
    if g.bg_width_scaled != 0 {
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    }
    if env.sizes.w(t[0]) == 0 {
        // The sheet's texture is not loaded (vanilla: `Value == null`): the draw returns here.
        return;
    }
    put_loop_color(out, env, g, t[0], background_rect(t[0], env), 0, c0);
    // Pass 2, then layer 1. Main.cs 61450: DrawToDepth(1 / bgParallax) with pass 2's parallax, before its return check.
    g.bg_parallax = 0.43;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    let num5 = rand.next_range(28, 42) as f32 * 0.001f32 + (270 - env.mouse_text_color) as f32 / 5000f32;
    let c1 = mushroom_color(base, num4, v2, 0.625f32, num5);
    g.bg_scale = 1.32f32;
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[1]) as f32 * g.bg_scale) as i32;
    g.bg_parallax = 0.43;
    set_background_offsets(g, t[1], mag, push);
    g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, g.bg_width_scaled as f64) - ((g.bg_width_scaled / 2) as f64)) as i32;
    g.bg_top_y = mag * 1950f32 + 1675f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[1], mag, push);
    if env.game_menu {
        g.bg_top_y = (400 + push) as f32;
        g.bg_start_x -= 80;
    }
    if g.bg_width_scaled == 0 {
        return;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop_color(out, env, g, t[1], background_rect(t[1], env), 0, c1);
    // Pass 3, then layer 2. Main.cs 61510: DrawToDepth(1 / bgParallax) with pass 3's parallax, before its return check.
    g.bg_parallax = 0.49;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    let num5 = rand.next_range(28, 42) as f32 * 0.001f32 + (270 - env.mouse_text_color) as f32 / 3000f32;
    let c2 = mushroom_color3(base, num4, v3, 0.75f32, num5);
    g.bg_scale = 1.36f32;
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[2]) as f32 * g.bg_scale) as i32;
    g.bg_parallax = 0.49;
    set_background_offsets(g, t[2], mag, push);
    g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, g.bg_width_scaled as f64) - ((g.bg_width_scaled / 2) as f64)) as i32;
    g.bg_top_y = mag * 2100f32 + 1950f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[2], mag, push);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    if g.bg_width_scaled == 0 {
        return;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop_color(out, env, g, t[2], background_rect(t[2], env), 0, c2);
    // Main.cs 61531: DrawToDepth(1f) after layer 2 (reached only when pass 3 did not return).
    sky_to_depth(sky, 1f32, out);
}

/// Vanilla's `(int)(0.0 - Math.IEEERemainder(sx * parallax, width) - (double)(width / 2))` with the width as an int.
fn start_x_int(g: &SurfaceGeo, screen_x: f32, width: i32) -> i32 {
    (0.0 - ieee_remainder(screen_x as f64 * g.bg_parallax, width as f64) - ((width / 2) as f64)) as i32
}

/// `DrawSurfaceBG_Forest` (Main.cs 62618), the state part. `t` is the forest set (`treeBGSet1..4`).
fn forest(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    g.bg_scale = 1.25f32;
    g.bg_parallax = 0.4;
    g.bg_top_y = mag * 1800f32 + 1500f32 + g.sc_adj + (push as f32);
    if t[0] == 91 {
        g.bg_parallax = 0.27000001072883606;
        g.bg_scale = 1.2f32;
    }
    if t[0] == 173 {
        g.bg_parallax = 0.25;
        g.bg_scale = 1.3f32;
    }
    if t[0] == 178 {
        g.bg_parallax = 0.30000001192092896;
        g.bg_scale = 1.2f32;
    }
    if t[0] == 184 {
        g.bg_parallax = 0.25;
        g.bg_scale = 1.2f32;
    }
    if t[0] == 282 {
        g.bg_scale = 1.4f32;
    }
    set_background_offsets(g, t[0], mag, push);
    g.bg_scale *= mult;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    if t[0] >= 0 {
        set_background_offsets(g, t[0], mag, push);
        g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        if t[0] == 91 {
            g.bg_top_y = mag * 1600f32 + 1400f32 + g.sc_adj + (push as f32);
        }
        if t[0] == 173 {
            g.bg_top_y = mag * 1600f32 + 1400f32 + g.sc_adj + (push as f32);
        }
        if t[0] == 184 {
            g.bg_top_y = mag * 1600f32 + 1400f32 + g.sc_adj + (push as f32);
        }
        if env.game_menu {
            g.bg_top_y = (320 + push) as f32;
        }
        if t[0] == 50 {
            g.bg_top_y -= 50f32;
        }
        if t[0] == 53 {
            g.bg_top_y -= 100f32;
        }
        if t[0] == 91 {
            g.bg_top_y += 200f32;
        }
        if t[0] == 173 {
            g.bg_top_y += 200f32;
        }
        if t[0] == 178 {
            g.bg_top_y += 75f32;
        }
        if t[0] == 330 {
            g.bg_top_y -= 150f32;
        }
        if t[0] == 335 {
            g.bg_top_y -= 150f32;
        }
        if t[0] == 343 {
            g.bg_top_y -= 300f32;
        }
        if g.bg_width_scaled == 0 {
            return;
        }
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        // The layer's loop (Main.cs 62690-62705): the animated sheet 173 draws the frame of 251..254 by the counter, and
        // the rect is `GetBackgroundRect(t[0])` (null for 173).
        if (env.screen_y as f64) < env.world_surface * 16.0 + 16.0 {
            for i in 0..g.bg_loops {
                let sheet = if t[0] == 173 { 251 + ((env.background_counter / 10) % 4) as i32 } else { t[0] };
                let x = g.bg_start_x.wrapping_add(g.bg_width_scaled.wrapping_mul(i)) as f32;
                out.push(BgDraw::sprite_full(Sheet::Background(sheet), [x, g.bg_top_y], background_rect(t[0], env), unpack(g.color_modified), g.bg_scale, 0));
            }
        }
    }
    if t[1] >= 0 {
        g.bg_scale = 1.31f32;
        g.bg_scale *= mult;
        g.bg_parallax = 0.43;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        set_background_offsets(g, t[1], mag, push);
        g.bg_width_scaled = (env.sizes.w(t[1]) as f32 * g.bg_scale) as i32;
        if g.bg_width_scaled == 0 {
            g.bg_width_scaled = 1;
        }
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        g.bg_top_y = mag * 1950f32 + 1750f32 + g.sc_adj + (push as f32);
        if t[1] == 329 {
            g.bg_top_y = mag * 1900f32 + 1600f32 + g.sc_adj + (push as f32);
        }
        if t[1] == 334 {
            g.bg_top_y = mag * 1900f32 + 1650f32 + g.sc_adj + (push as f32);
        }
        if t[1] == 334 {
            g.bg_top_y = mag * 1900f32 + 1650f32 + g.sc_adj + (push as f32);
        }
        if env.game_menu {
            g.bg_top_y = (400 + push) as f32;
            g.bg_start_x -= 80;
        }
        if t[1] == 51 {
            g.bg_top_y -= 50f32;
        }
        if t[1] == 54 {
            g.bg_top_y -= 100f32;
        }
        if t[1] == 329 {
            g.bg_top_y -= 150f32;
        }
        if t[1] == 334 {
            g.bg_top_y -= 150f32;
        }
        if t[1] == 342 {
            g.bg_top_y -= 300f32;
        }
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        // Main.cs 62776-62782: the second layer, flipped for the sheets 51 and 54.
        if (env.screen_y as f64) < env.world_surface * 16.0 + 16.0 {
            let fx = if t[1] == 51 || t[1] == 54 { 1 } else { 0 };
            for j in 0..g.bg_loops {
                let x = g.bg_start_x.wrapping_add(g.bg_width_scaled.wrapping_mul(j)) as f32;
                out.push(BgDraw::sprite_full(Sheet::Background(t[1]), [x, g.bg_top_y], background_rect(t[1], env), unpack(g.color_modified), g.bg_scale, fx));
            }
        }
    }
    if t[2] < 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.49;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    set_background_offsets(g, t[2], mag, push);
    if t[0] == 91 {
        g.bg_scale = 1.3f32;
        g.bg_scale *= mult;
        g.bg_parallax = 0.42;
    }
    if t[2] < 0 {
        return;
    }
    g.bg_width_scaled = (env.sizes.w(t[2]) as f32 * g.bg_scale) as i32;
    if g.bg_width_scaled == 0 {
        g.bg_width_scaled = 1;
    }
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    g.bg_top_y = mag * 2100f32 + 2000f32 + g.sc_adj + (push as f32);
    if t[2] == 328 {
        g.bg_top_y = mag * 2600f32 + 2300f32 + g.sc_adj + (push as f32);
    }
    if t[2] == 333 {
        g.bg_top_y = mag * 2800f32 + 2550f32 + g.sc_adj + (push as f32);
    }
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    if t[2] == 52 {
        g.bg_top_y -= 50f32;
    }
    if t[2] == 55 {
        g.bg_top_y -= 100f32;
    }
    if t[2] == 92 {
        g.bg_top_y += 150f32;
    }
    if t[2] == 328 {
        g.bg_top_y -= 150f32;
    }
    if t[2] == 333 {
        g.bg_top_y -= 150f32;
    }
    if t[2] == 341 {
        g.bg_top_y -= 50f32;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    // Main.cs 62850-62856: the third (farthest) layer.
    if (env.screen_y as f64) < env.world_surface * 16.0 + 16.0 {
        for k in 0..g.bg_loops {
            let x = g.bg_start_x.wrapping_add(g.bg_width_scaled.wrapping_mul(k)) as f32;
            out.push(BgDraw::sprite_full(Sheet::Background(t[2]), [x, g.bg_top_y], background_rect(t[2], env), unpack(g.color_modified), g.bg_scale, 0));
        }
    }
}

/// The whole sheet as a source rectangle (`new Rectangle(0, 0, backgroundWidth[t], backgroundHeight[t])`).
fn full_rect(env: &SurfaceEnv, tex: i32) -> Option<[i32; 4]> {
    Some([0, 0, env.sizes.w(tex), env.sizes.h(tex)])
}

/// The draw loop of a layer (`for i < bgLoops: Draw(tex, (bgStartX + bgWidthScaled * i, bgTopY), rect, colour, bgScale)`),
/// gated by vanilla's `screenPosition.Y < worldSurface * 16 + 16`, with an explicit colour (the mushroom passes).
fn put_loop_color(out: &mut Vec<BgDraw>, env: &SurfaceEnv, g: &SurfaceGeo, tex: i32, src: Option<[i32; 4]>, fx: i32, color: [u8; 4]) {
    if (env.screen_y as f64) < env.world_surface * 16.0 + 16.0 {
        for i in 0..g.bg_loops {
            let x = g.bg_start_x.wrapping_add(g.bg_width_scaled.wrapping_mul(i)) as f32;
            out.push(BgDraw::sprite_full(Sheet::Background(tex), [x, g.bg_top_y], src, color, g.bg_scale, fx));
        }
    }
}

/// `put_loop_color` with `ColorOfSurfaceBackgroundsModified` (the field, which the front-layer loop sets per layer).
fn put_loop(out: &mut Vec<BgDraw>, env: &SurfaceEnv, g: &SurfaceGeo, tex: i32, src: Option<[i32; 4]>, fx: i32) {
    put_loop_color(out, env, g, tex, src, fx, unpack(g.color_modified));
}

/// The hallow block (Main.cs 60786-60817, in `DrawSurfaceBG` after the clouds' closer draw): two sprites per loop, 18 and
/// 19, in `ColorOfSurfaceBackgroundsBase` darkened by the hallow tile count (`HolyTileCount`, between 125 and 600, at
/// most half). The `DrawToDepth` sky call is not ported (7f5, 7f7a).
fn hallow_block(st: &BgState, g: &SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    let num11: f64 = 0.17;
    let mut num12: f32 = 1.1f32;
    let num13: i32 = 1400;
    let mut num14: i32 = 900;
    if ids.world_hallow_bg == 3 {
        num14 = 1100;
    }
    let mut num15: f32 = mag * (num13 as f32) + (num14 as f32) + g.sc_adj + (push as f32);
    num12 *= mult;
    let num16: i32 = ((2100f32 * num12) as f64 * 1.05) as i32;
    let mut num17: i32 = (0.0 - ieee_remainder(env.screen_x as f64 * num11, num16 as f64) - ((num16 / 2) as f64)) as i32;
    if env.game_menu {
        num15 = (230 + push) as f32;
        num17 -= 500;
    }
    let mut color = unpack(st.color_of_surface_backgrounds_base);
    let mut num18: f32 = (env.holy_tile_count - 125) as f32 / (600 - 125) as f32;
    if num18 > 0.5f32 {
        num18 = 0.5f32;
    } else if num18 < 0f32 {
        num18 = 0f32;
    }
    color[0] = ((color[0] as f32) * num18) as u8;
    color[1] = ((color[1] as f32) * num18) as u8;
    color[2] = ((color[2] as f32) * num18) as u8;
    color[3] = (((color[3] as f32) * num18) * 0.8f32) as u8;
    sky_to_depth(sky, 1f32 / (num11 as f32), out);
    if (env.screen_y as f64) < env.world_surface * 16.0 + 16.0 {
        for k in 0..g.bg_loops {
            let x = num17.wrapping_add(num16.wrapping_mul(k));
            out.push(BgDraw::sprite_full(Sheet::Background(18), [x as f32, num15], full_rect(env, 18), color, num12, 0));
            let x19 = num17.wrapping_add(num16.wrapping_mul(k)).wrapping_add(1900);
            out.push(BgDraw::sprite_full(Sheet::Background(19), [x19 as f32, num15 + 100f32], full_rect(env, 19), color, num12 * 0.9f32, 0));
        }
    }
}

/// `DrawSurfaceBG_Corrupt` (Main.cs 62454), the state part.
fn corrupt(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    g.bg_scale = 1.25f32;
    g.bg_parallax = 0.4;
    g.bg_top_y = mag * 1800f32 + 1500f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[0], mag, push);
    g.bg_scale *= mult;
    if env.sizes.w(t[0]) == 0 || env.sizes.h(t[0]) == 0 {
        return;
    }
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    if env.game_menu {
        g.bg_top_y = (320 + push) as f32;
    }
    if t[0] == 56 {
        g.bg_top_y -= 100f32;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[0], full_rect(env, t[0]), 0);

    g.bg_scale = 1.31f32;
    g.bg_parallax = 0.43;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_top_y = mag * 1950f32 + 1750f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[1], mag, push);
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[1]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    if env.game_menu {
        g.bg_top_y = (400 + push) as f32;
        g.bg_start_x -= 80;
    }
    if t[0] == 56 {
        g.bg_top_y -= 100f32;
    }
    if g.bg_width_scaled == 0 {
        g.bg_width_scaled = 1;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[1], full_rect(env, t[1]), 1);

    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_top_y = mag * 2100f32 + 2000f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[2], mag, push);
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[2]) as f32 * g.bg_scale) as i32;
    if g.bg_width_scaled == 0 {
        g.bg_width_scaled = 150;
    }
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    if t[0] == 56 {
        g.bg_top_y -= 100f32;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[2], full_rect(env, t[2]), 0);
}

/// `DrawSurfaceBG_Desert` (Main.cs 62364), the state part. Its first layer leaves `bgWidthScaled` alone (vanilla uses a
/// local width there).
fn desert(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    if t[0] > 0 {
        g.bg_scale = 1.25f32;
        g.bg_parallax = 0.37;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        g.bg_top_y = mag * 1800f32 + 1750f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[0], mag, push);
        g.bg_scale *= mult;
        let num = env.sizes.w(t[0]) as f32 * g.bg_scale;
        g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, num as f64) - (num / 2f32) as f64) as i32;
        if env.game_menu {
            g.bg_top_y = (320 + push) as f32;
        }
        g.bg_loops = env.screen_width / (num as i32) + 2;
        if (env.screen_y as f64) < env.world_surface * 16.0 + 16.0 {
            for i in 0..g.bg_loops {
                let x = g.bg_start_x as f32 + num * (i as f32);
                out.push(BgDraw::sprite_full(Sheet::Background(t[0]), [x, g.bg_top_y], background_rect(t[0], env), unpack(g.color_modified), g.bg_scale, 0));
            }
        }
    }
    if t[1] > 0 {
        g.bg_scale = 1.34f32;
        g.bg_parallax = 0.49;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        g.bg_top_y = mag * 2100f32 + 2150f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[1], mag, push);
        g.bg_scale *= mult;
        g.bg_width_scaled = (env.sizes.w(t[1]) as f32 * g.bg_scale) as i32;
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        if env.game_menu {
            g.bg_top_y = (480 + push) as f32;
            g.bg_start_x -= 120;
        }
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        put_loop(out, env, g, t[1], background_rect(t[1], env), 0);
    }
    if t[2] <= 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_top_y = mag * 2100f32 + 2150f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[2], mag, push);
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[2]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[2], background_rect(t[2], env), 0);
}

/// `DrawSurfaceBG_Jungle` (Main.cs 62273), the state part.
fn jungle(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    g.bg_scale = 1.25f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.4;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    set_background_offsets(g, t[0], mag, push);
    g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    g.bg_top_y = mag * 1800f32 + 1660f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[0], mag, push);
    if env.game_menu {
        g.bg_top_y = (320 + push) as f32;
    }
    if t[0] == 59 {
        g.bg_top_y -= 200f32;
    }
    g.bg_top_y += layer_y_offset(t[0]) as f32;
    if g.bg_width_scaled <= 0 {
        return;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[0], background_rect(t[0], env), 0);

    g.bg_scale = 1.31f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.43;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    set_background_offsets(g, t[1], mag, push);
    g.bg_width_scaled = (env.sizes.w(t[1]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    g.bg_top_y = mag * 1950f32 + 1840f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[1], mag, push);
    if env.game_menu {
        g.bg_top_y = (400 + push) as f32;
        g.bg_start_x -= 80;
    }
    if t[1] == 60 {
        g.bg_top_y -= 175f32;
    }
    g.bg_top_y += layer_y_offset(t[1]) as f32;
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[1], background_rect(t[1], env), 1);

    g.bg_scale = 1.34f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.49;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    set_background_offsets(g, t[2], mag, push);
    g.bg_width_scaled = (env.sizes.w(t[2]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    g.bg_top_y = mag * 2100f32 + 2060f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[2], mag, push);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    if t[2] == 61 {
        g.bg_top_y -= 150f32;
    }
    g.bg_top_y += layer_y_offset(t[2]) as f32;
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[2], background_rect(t[2], env), 0);
}

/// `DrawSurfaceBG_Hallow` (Main.cs 62122), the state part.
fn hallow(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    if t[0] > 0 {
        g.bg_scale = 1.25f32;
        g.bg_parallax = 0.4;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        g.bg_top_y = mag * 1800f32 + 1500f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[0], mag, push);
        g.bg_scale *= mult;
        g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        if env.game_menu {
            g.bg_top_y = (320 + push) as f32;
            if g.bg_width_scaled <= 0 {
                return;
            }
        }
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        put_loop(out, env, g, t[0], background_rect(t[0], env), 0);
    }
    if t[1] > 0 {
        g.bg_scale = 1.31f32;
        g.bg_parallax = 0.43;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        g.bg_top_y = mag * 1950f32 + 1750f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[1], mag, push);
        g.bg_scale *= mult;
        g.bg_width_scaled = (env.sizes.w(t[1]) as f32 * g.bg_scale) as i32;
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        if env.game_menu {
            g.bg_top_y = (400 + push) as f32;
            g.bg_start_x -= 80;
            if g.bg_width_scaled <= 0 {
                return;
            }
        }
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        put_loop(out, env, g, t[1], background_rect(t[1], env), 0);
    }
    if t[2] <= 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_top_y = mag * 2100f32 + 2000f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[2], mag, push);
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[2]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
        if g.bg_width_scaled <= 0 {
            return;
        }
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[2], background_rect(t[2], env), 0);
}

/// `DrawSurfaceBG_Snow` (Main.cs 61647), the state part.
fn snow(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    if t[0] >= 0 {
        g.bg_scale = 1.25f32;
        g.bg_parallax = 0.4;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        g.bg_top_y = mag * 1800f32 + 1500f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[0], mag, push);
        g.bg_scale *= mult;
        g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        if env.game_menu {
            g.bg_top_y = (320 + push) as f32;
        }
        g.bg_top_y += layer_y_offset(t[0]) as f32;
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        put_loop(out, env, g, t[0], full_rect(env, t[0]), 0);
    }
    if t[1] >= 0 {
        g.bg_scale = 1.31f32;
        g.bg_parallax = 0.43;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        g.bg_top_y = mag * 1950f32 + 1750f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[1], mag, push);
        g.bg_scale *= mult;
        g.bg_width_scaled = (env.sizes.w(t[1]) as f32 * g.bg_scale) as i32;
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        if env.game_menu {
            g.bg_top_y = (400 + push) as f32;
            g.bg_start_x -= 80;
        }
        g.bg_top_y += layer_y_offset(t[1]) as f32;
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        put_loop(out, env, g, t[1], full_rect(env, t[1]), 0);
    }
    if t[2] < 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_top_y = mag * 2100f32 + 2000f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[2], mag, push);
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[2]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    g.bg_top_y += layer_y_offset(t[2]) as f32;
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, t[2], full_rect(env, t[2]), 0);
}

/// `DrawSurfaceBG_Crimson` (Main.cs 61534), the state part.
fn crimson(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    if t[0] > -1 {
        g.bg_scale = 1.25f32;
        g.bg_parallax = 0.4;
        g.bg_top_y = mag * 1800f32 + 1500f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[0], mag, push);
        g.bg_scale *= mult;
        g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        if t[0] == 105 {
            g.bg_top_y += 50f32;
        }
        if t[0] == 174 {
            g.bg_top_y -= 350f32;
        }
        if env.game_menu {
            g.bg_top_y = (320 + push) as f32;
        }
        if g.bg_width_scaled <= 0 {
            return;
        }
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        put_loop(out, env, g, t[0], background_rect(t[0], env), 0);
    }
    if t[1] > -1 {
        g.bg_scale = 1.31f32;
        g.bg_parallax = 0.43;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
        g.bg_top_y = mag * 1950f32 + 1750f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[1], mag, push);
        g.bg_scale *= mult;
        g.bg_width_scaled = (env.sizes.w(t[1]) as f32 * g.bg_scale) as i32;
        g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
        if env.game_menu {
            g.bg_top_y = (400 + push) as f32;
            g.bg_start_x -= 80;
        }
        if g.bg_width_scaled <= 0 {
            return;
        }
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
        put_loop(out, env, g, t[1], background_rect(t[1], env), 0);
    }
    if t[2] < 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
        sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_top_y = mag * 2100f32 + 2000f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[2], mag, push);
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[2]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    if g.bg_width_scaled <= 0 {
        return;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    if t[2] == 175 {
        g.bg_start_x -= 1000;
        g.bg_top_y -= 400f32;
        g.bg_loops += 1;
    }
    put_loop(out, env, g, t[2], background_rect(t[2], env), 0);
}

/// `DrawSurfaceBG_GoodEvilDesert` (Main.cs 62213), the state part. Layers 5, 13 and 14 borrow the variant's desert ids.
fn good_evil_desert(g: &mut SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, mag: f32, mult: f32, push: i32, layer: i32, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>) {
    if layer == 5 && ids.desert_corrupt.has_any {
        desert(g, env, ids.desert_corrupt.backgrounds, mag, mult, push, sky, out);
        return;
    }
    if layer == 14 && ids.desert_crimson.has_any {
        desert(g, env, ids.desert_crimson.backgrounds, mag, mult, push, sky, out);
        return;
    }
    if layer == 13 && ids.desert_hallow.has_any {
        desert(g, env, ids.desert_hallow.backgrounds, mag, mult, push, sky, out);
        return;
    }
    g.bg_scale = 1.25f32;
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(26) as f32 * g.bg_scale) as i32;
    g.bg_parallax = 0.37;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    g.bg_top_y = mag * 1800f32 + 1750f32 + g.sc_adj + (push as f32);
    if env.game_menu {
        g.bg_top_y = (320 + push) as f32;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, 26, full_rect(env, 26), 0);

    g.bg_scale = 1.34f32;
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(27) as f32 * g.bg_scale) as i32;
    g.bg_parallax = 0.49;
    sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    g.bg_top_y = mag * 2100f32 + 2150f32 + g.sc_adj + (push as f32);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    put_loop(out, env, g, 27, full_rect(env, 27), 0);
}

/// Bit of `draw_surface_bg`'s result for a front layer whose biome draw is not ported (7f4b): bit `l` for layer `l`, and
/// bit 16 for the hallow block (`HolyTileCount > 0`, Main.cs 60786-60817), which is a draw only.
/// `DrawSurfaceBG` (Main.cs 60628): the geometry and the sprite draws of the cloud backgrounds, the back mountains, the
/// forest layers, the change overlays and the fog, in vanilla's order (the draws go to `out`). The biome layers (corruption,
/// desert, jungle, good/evil desert, hallow, snow, crimson, mushroom: 7f4b) write their geometry but emit no draws; their bits
/// in the result say so. Not here: the cloud sprites (`DrawClouds_*`, 7f5), the hallow block's draws, and the sky calls
/// (`SkyManager`, `HorizonRenderer`). `g` carries `scAdj` (set by `draw_bg_prelude`), `st` the layer alphas and the colours.
/// The clouds one pass pushed (plan 69, 7g1 e): drawn after the first `after` surface draws, with their draw colour.
fn tag_clouds(clouds: &mut [CloudDraw], after: usize, sky: u32, atmo: f32) {
    let sky = unpack(sky);
    for c in clouds {
        c.after = after;
        c.color = cloud_colour(sky, &c.cloud, c.pass, atmo, c.alpha);
    }
}

pub fn draw_surface_bg(st: &BgState, g: &mut SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, rand: &mut UnifiedRandom, sky: &mut Option<SkyCalls>, out: &mut Vec<BgDraw>, clouds: &[Cloud], cloud_out: &mut Vec<CloudDraw>) -> u32 {
    assert!(env.background_enabled, "the OldDrawBackground path is not ported");
    let flag = should_draw_surface_background(env);
    let base = st.color_of_surface_backgrounds_base;
    let mut num: i32 = 30;
    if env.game_menu {
        num = 0;
    }
    if env.drunk_world_gen {
        if env.only_shimmer_ocean_worlds_generation {
            num = -240;
        } else if env.vampire_seed {
            num = -100;
        } else if !env.not_the_bees_world {
            num = -180;
        }
    }
    let mut num2 = env.world_surface as f32;
    if num2 == 0f32 {
        num2 = 1f32;
    }
    let num3 = (0f32 - (env.screen_y - 300f32)) / (num2 * 16f32);
    g.bg_top_y = num3 * 1200f32 + 1190f32 + g.sc_adj;
    let num4 = 2f32;
    let num5 = env.process_cloud_alpha * env.atmo;
    let mut push: i32;
    // Main.cs 60675: SkyManager.ResetDepthTracker before the surface layers (the Martian activation is not ported: inactive).
    if let Some(s) = sky.as_mut() {
        s.reg.reset_depth_tracker();
    }
    g.bg_parallax = 0.15;
    let num7: i32 = -180;
    let flag2 = true;
    let mut num8: i32 = 0;
    if env.game_menu {
        num8 -= num7;
    }
    push = num8;
    push += num;
    // DrawClouds_Distant (Main.cs 60665), after DrawSurfaceLayer(0): its own record (`cloud_out`), not the sprite digest.
    // Main.cs 60661-60665: `pushBGTopHack` is 0 at this call (its `+=` comes after DrawClouds_Distant), not `push`.
    let from = cloud_out.len();
    draw_clouds_distant(clouds, flag, num3, 0, g.sc_adj, num5, env.screen_y, env.world_surface, cloud_out);
    tag_clouds(&mut cloud_out[from..], out.len(), st.color_of_the_skies, env.atmo);
    if !env.drunk_world_gen && flag && ((env.screen_y / 16f32) as f64) <= env.world_surface + 10.0 {
        if env.background_enabled {
            // The cloud background (cloudBGAlpha, cloudBGX).
            if env.cloud_bg_active > 0f32 {
                g.cloud_bg_alpha += 0.0005f32 * (env.day_rate as f32);
                if g.cloud_bg_alpha > 1f32 {
                    g.cloud_bg_alpha = 1f32;
                }
            } else {
                g.cloud_bg_alpha -= 0.0005f32 * (env.day_rate as f32);
                if g.cloud_bg_alpha < 0f32 {
                    g.cloud_bg_alpha = 0f32;
                }
            }
            if g.cloud_bg_alpha > 0f32 {
                let mut num9 = g.cloud_bg_alpha;
                if num9 > 1f32 {
                    num9 = 1f32;
                }
                g.bg_scale = 1.65f32;
                g.bg_parallax = 0.09000000357627869;
                let w0 = env.sizes.w(ids.cloud_bg[0]);
                if env.allow_sky_movement {
                    g.cloud_bg_x[0] += env.wind_speed_current * (g.bg_parallax as f32) * 9f32 * (env.day_rate as f32);
                }
                if g.cloud_bg_x[0] > (w0 as f32) * g.bg_scale {
                    g.cloud_bg_x[0] -= (w0 as f32) * g.bg_scale;
                }
                if g.cloud_bg_x[0] < ((-w0) as f32) * g.bg_scale {
                    g.cloud_bg_x[0] += (w0 as f32) * g.bg_scale;
                }
                let num10 = (w0 as f32) * g.bg_scale;
                g.bg_top_y = num3 * 900f32 + 600f32 + g.sc_adj + (push as f32);
                if env.game_menu {
                    g.bg_top_y = (-150 + push) as f32;
                }
                g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, num10 as f64) - ((num10 / 2f32) as f64) - (num10 as f64)) as i32;
                g.bg_start_x += g.cloud_bg_x[0] as i32;
                g.bg_loops = env.screen_width / (num10 as i32) + 2 + 2;
                g.color_modified = color_mul(base, num9);
                let h0 = env.sizes.h(ids.cloud_bg[0]);
                // Main.cs 60739: DrawToDepth(1 / bgParallax) before the cloud background 0 loop.
                sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
                for i in 0..g.bg_loops {
                    let x = g.bg_start_x as f32 + num10 * (i as f32);
                    let c = trs_world::draw::color_mul(unpack(g.color_modified), num5);
                    out.push(BgDraw::sprite_full(Sheet::Background(ids.cloud_bg[0]), [x, g.bg_top_y], Some([0, 0, w0, h0]), c, g.bg_scale, 0));
                }

                num9 = g.cloud_bg_alpha * 1.5f32;
                if num9 > 1f32 {
                    num9 = 1f32;
                }
                g.color_modified = color_mul(base, num9);
                g.bg_scale = 1.85f32;
                g.bg_parallax = 0.12;
                let w1 = env.sizes.w(ids.cloud_bg[1]);
                if env.allow_sky_movement {
                    g.cloud_bg_x[1] += env.wind_speed_current * (g.bg_parallax as f32) * 9f32 * (env.day_rate as f32);
                }
                if g.cloud_bg_x[1] > (w1 as f32) * g.bg_scale {
                    g.cloud_bg_x[1] -= (w1 as f32) * g.bg_scale;
                }
                if g.cloud_bg_x[1] < ((-w1) as f32) * g.bg_scale {
                    g.cloud_bg_x[1] += (w1 as f32) * g.bg_scale;
                }
                let num10b = (w1 as f32) * g.bg_scale;
                g.bg_top_y = num3 * 1100f32 + 750f32 + g.sc_adj + (push as f32);
                if env.game_menu {
                    g.bg_top_y = (-50 + push) as f32;
                }
                g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, num10b as f64) - ((num10b / 2f32) as f64) - (num10b as f64)) as i32;
                g.bg_start_x += g.cloud_bg_x[1] as i32;
                g.bg_loops = env.screen_width / (num10b as i32) + 2 + 2;
                let h1 = env.sizes.h(ids.cloud_bg[1]);
                // Main.cs 60773: DrawToDepth(1 / bgParallax) before the cloud background 1 loop.
                sky_to_depth(sky, 1f32 / (g.bg_parallax as f32), out);
                for j in 0..g.bg_loops {
                    let x = g.bg_start_x as f32 + num10b * (j as f32);
                    let c = trs_world::draw::color_mul(unpack(g.color_modified), num5);
                    out.push(BgDraw::sprite_full(Sheet::Background(ids.cloud_bg[1]), [x, g.bg_top_y], Some([0, 0, w1, h1]), c, g.bg_scale, 0));
                }
            }
            back_mountains_step1(st, g, env, ids, num3, num4, push, sky, out);
        }
        // DrawClouds_Closer (Main.cs 60781).
        let from = cloud_out.len();
        draw_clouds_closer(clouds, num5, g.bg_top_y, env.screen_y, env.world_surface, env.screen_height, cloud_out);
        tag_clouds(&mut cloud_out[from..], out.len(), st.color_of_the_skies, env.atmo);
        // DrawDrawClouds_Closer's place is before the hallow block (its draws are not here: see UNPORTED_HALLOW_BLOCK).
        // The hallow block (its draws are not here: see UNPORTED_HALLOW_BLOCK).
        if env.holy_tile_count > 0 && env.background_enabled {
            hallow_block(st, g, env, ids, num3, num4, push, sky, out);
        }
        let tm = st.tree_mnt_bg_set;
        if tm[0][1] > -1 {
            let w = env.sizes.w(tm[0][1]);
            let mut num19 = w;
            if num19 == 0 {
                num19 = 1;
            }
            g.bg_parallax = 0.2;
            g.bg_scale = 1.15f32;
            g.bg_scale *= num4;
            g.bg_width_scaled = (num19 as f32 * g.bg_scale) as i32;
            g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
            g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
            if tm[0][1] == 172 {
                g.bg_loops += 1;
            }
            g.bg_top_y = num3 * 1400f32 + 1260f32 + g.sc_adj + (push as f32);
        }
        if env.background_enabled {
            back_mountains_step2(st, g, env, ids, push, sky, out);
        }
        // DrawClouds_Closest (Main.cs 60852), after BackMountainsStep2.
        let from = cloud_out.len();
        draw_clouds_closest(clouds, num5, g.bg_top_y, env.screen_y, env.world_surface, env.screen_height, cloud_out);
        tag_clouds(&mut cloud_out[from..], out.len(), st.color_of_the_skies, env.atmo);
    }
    if flag2 {
        push += num7;
    }
    if flag {
        for l in 0..16usize {
            if env.background_enabled {
                let a = st.alpha_front_layer[l];
                g.color_modified = color_mul(base, a);
                let li = l as i32;
                if a > 0f32 && li == 0 {
                    forest(g, env, ids.tree_bg_set[0], num3, num4, push, sky, out);
                    change_overlay(env, 0, out);
                }
                if a > 0f32 && li == 10 {
                    forest(g, env, ids.tree_bg_set[1], num3, num4, push, sky, out);
                    change_overlay(env, 1, out);
                }
                if a > 0f32 && li == 11 {
                    forest(g, env, ids.tree_bg_set[2], num3, num4, push, sky, out);
                    change_overlay(env, 2, out);
                }
                if a > 0f32 && li == 12 {
                    forest(g, env, ids.tree_bg_set[3], num3, num4, push, sky, out);
                    change_overlay(env, 3, out);
                }
                if a > 0f32 && li == 1 {
                    corrupt(g, env, ids.corrupt_bg, num3, num4, push, sky, out);
                    change_overlay(env, 4, out);
                }
                if a > 0f32 && li == 2 {
                    desert(g, env, ids.desert_pure.backgrounds, num3, num4, push, sky, out);
                    change_overlay(env, 9, out);
                }
                if a > 0f32 && li == 3 {
                    jungle(g, env, ids.jungle_bg, num3, num4, push, sky, out);
                    change_overlay(env, 5, out);
                }
                if a > 0f32 && li == 4 {
                    // Only the overlay of area 10 (Main.cs 60905-60907); the layer has no biome draw.
                    change_overlay(env, 10, out);
                }
                if a > 0f32 && (li == 5 || li == 13 || li == 14) {
                    good_evil_desert(g, env, ids, num3, num4, push, li, sky, out);
                    change_overlay(env, 9, out);
                }
                if a > 0f32 && li == 6 {
                    hallow(g, env, ids.hallow_bg, num3, num4, push, sky, out);
                    change_overlay(env, 7, out);
                }
                if a > 0f32 && li == 7 {
                    snow(g, env, ids.snow_bg, num3, num4, push, sky, out);
                    change_overlay(env, 6, out);
                }
                if a > 0f32 && li == 8 {
                    crimson(g, env, ids.crimson_bg, num3, num4, push, sky, out);
                    change_overlay(env, 8, out);
                }
                if a > 0f32 && li == 9 {
                    mushroom(g, env, ids.mushroom_bg, num3, num4, push, rand, sky, out);
                    change_overlay(env, 11, out);
                }
            }
        }
    }
    crate::bg_horizon::draw_haze(&env.horizon, env, out);
    // The fog (DrawSurfaceBG_GetFogPower): max(cloudAlpha, GraveyardVisualIntensity * 0.92), drawn as the background 49 sheet.
    let num20 = env.cloud_alpha.max(env.graveyard_visual_intensity * 0.92f32);
    if flag && num20 > 0f32 && !env.game_menu && (env.screen_y as f64) < env.world_surface * 16.0 + 16.0 {
        g.bg_parallax = 0.1;
        let w = env.sizes.w(ids.background);
        g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, w as f64) - ((w / 2) as f64)) as i32;
        g.bg_loops = env.screen_width / w + 2;
        g.bg_start_y = 0;
        g.bg_loops_y = 0;
        g.bg_top_y = (0f32 - env.screen_y) / ((env.world_surface as f32) * 16f32 - 600f32) * 200f32;
        let color2 = trs_world::draw::color_mul(trs_world::draw::color_mul(unpack(st.color_of_the_skies), num20), env.atmo);
        let w49 = env.sizes.w(49);
        let height = (env.screen_height + 210).max(env.sizes.h(49));
        for m in 0..g.bg_loops.max(0) {
            g.bg_start_x = 0;
            out.push(BgDraw::rect(Sheet::Background(49), [w49.wrapping_mul(m), g.bg_top_y as i32, w49, height], color2));
        }
    }
    // Main.cs 60965: DrawRemainingDepth after the fog (the map is not fullscreen in the sweep and the client).
    sky_remaining(sky, out);
    0
}
