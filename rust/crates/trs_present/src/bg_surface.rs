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

use crate::bg_offsets_table::offset_case;
use crate::bg_state::BgState;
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
    fn w(&self, i: i32) -> i32 {
        self.width[i as usize]
    }
    fn h(&self, i: i32) -> i32 {
        self.height[i as usize]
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
}

/// The geometry the surface writes, with the cloud background's own state. The sweep carries it from state to state, as
/// vanilla's statics carry it.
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

/// `DrawSurfaceBG_DrawBackMountainsLayer` (Main.cs 61067), the state part: `bgTopY` moves by the layer's offset and back.
fn back_mountains_layer(g: &mut SurfaceGeo, env: &SurfaceEnv, tex: i32) {
    if tex >= 0 {
        let num = layer_y_offset(tex);
        g.bg_top_y += num as f32;
        let _ = env;
        g.bg_top_y -= num as f32;
    }
}

/// `DrawSurfaceBG_BackMountainsStep1` (Main.cs 61146).
fn back_mountains_step1(st: &BgState, g: &mut SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, mag: f32, mult: f32, push: i32) {
    let base = st.color_of_surface_backgrounds_base;
    g.bg_top_y = mag * 1300f32 + 1090f32 + g.sc_adj + (push as f32);
    g.bg_scale = 1f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.15;
    g.bg_width_scaled = (1024f32 * g.bg_scale) as i32;
    g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, g.bg_width_scaled as f64) - ((g.bg_width_scaled / 2) as f64)) as i32;
    if g.bg_width_scaled == 0 {
        g.bg_width_scaled = 1024;
    }
    if env.game_menu {
        g.bg_top_y = (100 + push) as f32;
    }
    if !((env.screen_y as f64) < env.world_surface * 16.0 + 16.0) {
        return;
    }
    let a = st.alpha_far_back_layer;
    let layer = |g: &mut SurfaceGeo, i: usize, tex: i32| {
        if a[i] > 0f32 {
            g.color_modified = color_mul(base, a[i]);
            back_mountains_layer(g, env, tex);
        }
    };
    layer(g, 0, st.tree_mnt_bg_set[0][0]);
    layer(g, 10, st.tree_mnt_bg_set[1][0]);
    layer(g, 11, st.tree_mnt_bg_set[2][0]);
    layer(g, 12, st.tree_mnt_bg_set[3][0]);
    if a[1] > 0f32 {
        g.color_modified = color_mul(base, a[1]);
        if ids.world_desert_bg != 4 {
            back_mountains_layer(g, env, 23);
        }
    }
    layer(g, 2, 24);
    layer(g, 4, ids.snow_mnt_bg[0]);
    if a[5] > 0f32 {
        g.color_modified = color_mul(base, a[5]);
        if ids.world_crimson_bg != 5 {
            back_mountains_layer(g, env, 24);
        }
    }
    if a[6] > 0f32 && ids.world_hallow_bg == 3 {
        g.color_modified = color_mul(base, a[6]);
        back_mountains_layer(g, env, 246);
    }
}

/// `DrawSurfaceBG_BackMountainsStep2` (Main.cs 61223).
fn back_mountains_step2(st: &BgState, g: &mut SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, push: i32) {
    if env.game_menu {
        g.bg_top_y = (230 + push) as f32;
        g.bg_start_x -= 500;
    }
    let base = st.color_of_surface_backgrounds_base;
    update_ocean_water_line_for_ambience(st, g, ids);
    if !((env.screen_y as f64) < env.world_surface * 16.0 + 16.0) {
        return;
    }
    let a = st.alpha_far_back_layer;
    let tm = st.tree_mnt_bg_set;
    if a[0] > 0f32 {
        g.color_modified = color_mul(base, a[0]);
        if tm[0][1] > -1 {
            back_mountains_layer(g, env, tm[0][1]);
        }
    }
    if a[1] > 0f32 {
        g.color_modified = color_mul(base, a[1]);
        if ids.world_desert_bg != 4 {
            back_mountains_layer(g, env, 22);
        }
    }
    if a[2] > 0f32 {
        g.color_modified = color_mul(base, a[2]);
        back_mountains_layer(g, env, 25);
    }
    if a[3] > 0f32 {
        g.color_modified = color_mul(base, a[3]);
        back_mountains_layer(g, env, ids.ocean_bg);
    }
    if a[4] > 0f32 {
        g.color_modified = color_mul(base, a[4]);
        back_mountains_layer(g, env, ids.snow_mnt_bg[1]);
    }
    if a[5] > 0f32 {
        g.color_modified = color_mul(base, a[5]);
        if ids.world_crimson_bg != 5 {
            back_mountains_layer(g, env, 42);
        }
    }
    if a[6] > 0f32 && ids.world_hallow_bg == 3 {
        g.color_modified = color_mul(base, a[6]);
        back_mountains_layer(g, env, 247);
    }
    if a[10] > 0f32 {
        g.color_modified = color_mul(base, a[10]);
        if tm[1][1] > -1 {
            back_mountains_layer(g, env, tm[1][1]);
        }
    }
    if a[11] > 0f32 {
        g.color_modified = color_mul(base, a[11]);
        if tm[2][1] > -1 {
            back_mountains_layer(g, env, tm[2][1]);
        }
    }
    if a[12] > 0f32 {
        g.color_modified = color_mul(base, a[12]);
        if tm[3][1] > -1 {
            back_mountains_layer(g, env, tm[3][1]);
        }
    }
}

/// `UpdateOceanWaterLineForAmbience` (Main.cs 61307): it writes the ambience cache only, not one of the recorded fields,
/// so the port reads what it reads and writes nothing (the cache belongs to the ambience step).
fn update_ocean_water_line_for_ambience(st: &BgState, g: &SurfaceGeo, ids: &SurfaceIds) {
    let _ = (st, g, ids);
}

/// `DrawSurfaceBG_Mushroom` (Main.cs 61328), the state part. Its three colour passes write only locals (the field is
/// not written) and draw `Main.rand.Next(28, 42)` once each; the port keeps the draws and their order. A pass runs only
/// when the earlier layers did not return (vanilla's early returns skip the later passes).
fn mushroom(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32, rand: &mut UnifiedRandom) {
    let pass = |rand: &mut UnifiedRandom| {
        let _ = rand.next_range(28, 42);
    };
    // Pass 1, then layer 0.
    pass(rand);
    g.bg_scale = 1.25f32;
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
    g.bg_parallax = 0.4;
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
    // Pass 2, then layer 1.
    pass(rand);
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
    // Pass 3, then layer 2.
    pass(rand);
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
}

/// Vanilla's `(int)(0.0 - Math.IEEERemainder(sx * parallax, width) - (double)(width / 2))` with the width as an int.
fn start_x_int(g: &SurfaceGeo, screen_x: f32, width: i32) -> i32 {
    (0.0 - ieee_remainder(screen_x as f64 * g.bg_parallax, width as f64) - ((width / 2) as f64)) as i32
}

/// `DrawSurfaceBG_Forest` (Main.cs 62618), the state part. `t` is the forest set (`treeBGSet1..4`).
fn forest(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32) {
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
    }
    if t[1] >= 0 {
        g.bg_scale = 1.31f32;
        g.bg_scale *= mult;
        g.bg_parallax = 0.43;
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
    }
    if t[2] < 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.49;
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
}

/// `DrawSurfaceBG_Corrupt` (Main.cs 62454), the state part.
fn corrupt(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32) {
    g.bg_scale = 1.25f32;
    g.bg_parallax = 0.4;
    g.bg_top_y = mag * 1800f32 + 1500f32 + g.sc_adj + (push as f32);
    set_background_offsets(g, t[0], mag, push);
    g.bg_scale *= mult;
    if env.sizes.w(t[0]) == 0 || env.sizes.h(t[0]) == 0 {
        return;
    }
    g.bg_width_scaled = (env.sizes.w(t[0]) as f32 * g.bg_scale) as i32;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    if env.game_menu {
        g.bg_top_y = (320 + push) as f32;
    }
    if t[0] == 56 {
        g.bg_top_y -= 100f32;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;

    g.bg_scale = 1.31f32;
    g.bg_parallax = 0.43;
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

    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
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
}

/// `DrawSurfaceBG_Desert` (Main.cs 62364), the state part. Its first layer leaves `bgWidthScaled` alone (vanilla uses a
/// local width there).
fn desert(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32) {
    if t[0] > 0 {
        g.bg_scale = 1.25f32;
        g.bg_parallax = 0.37;
        g.bg_top_y = mag * 1800f32 + 1750f32 + g.sc_adj + (push as f32);
        set_background_offsets(g, t[0], mag, push);
        g.bg_scale *= mult;
        let num = env.sizes.w(t[0]) as f32 * g.bg_scale;
        g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, num as f64) - (num / 2f32) as f64) as i32;
        if env.game_menu {
            g.bg_top_y = (320 + push) as f32;
        }
        g.bg_loops = env.screen_width / (num as i32) + 2;
    }
    if t[1] > 0 {
        g.bg_scale = 1.34f32;
        g.bg_parallax = 0.49;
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
    }
    if t[2] <= 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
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
}

/// `DrawSurfaceBG_Jungle` (Main.cs 62273), the state part.
fn jungle(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32) {
    g.bg_scale = 1.25f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.4;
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

    g.bg_scale = 1.31f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.43;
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

    g.bg_scale = 1.34f32;
    g.bg_scale *= mult;
    g.bg_parallax = 0.49;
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
}

/// `DrawSurfaceBG_Hallow` (Main.cs 62122), the state part.
fn hallow(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32) {
    if t[0] > 0 {
        g.bg_scale = 1.25f32;
        g.bg_parallax = 0.4;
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
    }
    if t[1] > 0 {
        g.bg_scale = 1.31f32;
        g.bg_parallax = 0.43;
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
    }
    if t[2] <= 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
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
}

/// `DrawSurfaceBG_Snow` (Main.cs 61647), the state part.
fn snow(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32) {
    if t[0] >= 0 {
        g.bg_scale = 1.25f32;
        g.bg_parallax = 0.4;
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
    }
    if t[1] >= 0 {
        g.bg_scale = 1.31f32;
        g.bg_parallax = 0.43;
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
    }
    if t[2] < 0 {
        return;
    }
    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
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
}

/// `DrawSurfaceBG_Crimson` (Main.cs 61534), the state part.
fn crimson(g: &mut SurfaceGeo, env: &SurfaceEnv, t: [i32; 3], mag: f32, mult: f32, push: i32) {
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
        g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
    }
    if t[1] > -1 {
        g.bg_scale = 1.31f32;
        g.bg_parallax = 0.43;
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
    }
    g.bg_scale = 1.34f32;
    g.bg_parallax = 0.49;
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
}

/// `DrawSurfaceBG_GoodEvilDesert` (Main.cs 62213), the state part. Layers 5, 13 and 14 borrow the variant's desert ids.
fn good_evil_desert(g: &mut SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, mag: f32, mult: f32, push: i32, layer: i32) {
    if layer == 5 && ids.desert_corrupt.has_any {
        desert(g, env, ids.desert_corrupt.backgrounds, mag, mult, push);
        return;
    }
    if layer == 14 && ids.desert_crimson.has_any {
        desert(g, env, ids.desert_crimson.backgrounds, mag, mult, push);
        return;
    }
    if layer == 13 && ids.desert_hallow.has_any {
        desert(g, env, ids.desert_hallow.backgrounds, mag, mult, push);
        return;
    }
    g.bg_scale = 1.25f32;
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(26) as f32 * g.bg_scale) as i32;
    g.bg_parallax = 0.37;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    g.bg_top_y = mag * 1800f32 + 1750f32 + g.sc_adj + (push as f32);
    if env.game_menu {
        g.bg_top_y = (320 + push) as f32;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;

    g.bg_scale = 1.34f32;
    g.bg_scale *= mult;
    g.bg_width_scaled = (env.sizes.w(27) as f32 * g.bg_scale) as i32;
    g.bg_parallax = 0.49;
    g.bg_start_x = start_x_int(g, env.screen_x, g.bg_width_scaled);
    g.bg_top_y = mag * 2100f32 + 2150f32 + g.sc_adj + (push as f32);
    if env.game_menu {
        g.bg_top_y = (480 + push) as f32;
        g.bg_start_x -= 120;
    }
    g.bg_loops = env.screen_width / g.bg_width_scaled + 2;
}

/// `DrawSurfaceBG` (Main.cs 60628), the geometry part, for the enabled background path. `g` carries `scAdj`
/// (set by `draw_bg_prelude`), `st` the layer alphas and the colour copy `ColorOfSurfaceBackgroundsBase`.
pub fn draw_surface_bg(st: &BgState, g: &mut SurfaceGeo, env: &SurfaceEnv, ids: &SurfaceIds, rand: &mut UnifiedRandom) {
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
    let mut push: i32;
    // (`num5` = ProcessCloudAlpha * atmo is the draws' alpha only.)
    g.bg_parallax = 0.15;
    let num7: i32 = -180;
    let flag2 = true;
    let mut num8: i32 = 0;
    if env.game_menu {
        num8 -= num7;
    }
    push = num8;
    push += num;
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
            }
            back_mountains_step1(st, g, env, ids, num3, num4, push);
        }
        // DrawClouds_Closer and the hallow block write no recorded field (the hallow colour is a draw-only local).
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
            back_mountains_step2(st, g, env, ids, push);
        }
    }
    if flag2 {
        push += num7;
    }
    if flag {
        for l in 0..16usize {
            if env.background_enabled {
                let a = st.alpha_front_layer[l];
                g.color_modified = color_mul(base, a);
                let l = l as i32;
                if a > 0f32 && l == 0 {
                    forest(g, env, ids.tree_bg_set[0], num3, num4, push);
                }
                if a > 0f32 && l == 10 {
                    forest(g, env, ids.tree_bg_set[1], num3, num4, push);
                }
                if a > 0f32 && l == 11 {
                    forest(g, env, ids.tree_bg_set[2], num3, num4, push);
                }
                if a > 0f32 && l == 12 {
                    forest(g, env, ids.tree_bg_set[3], num3, num4, push);
                }
                if a > 0f32 && l == 1 {
                    corrupt(g, env, ids.corrupt_bg, num3, num4, push);
                }
                if a > 0f32 && l == 2 {
                    desert(g, env, ids.desert_pure.backgrounds, num3, num4, push);
                }
                if a > 0f32 && l == 3 {
                    jungle(g, env, ids.jungle_bg, num3, num4, push);
                }
                if a > 0f32 && (l == 5 || l == 13 || l == 14) {
                    good_evil_desert(g, env, ids, num3, num4, push, l);
                }
                if a > 0f32 && l == 6 {
                    hallow(g, env, ids.hallow_bg, num3, num4, push);
                }
                if a > 0f32 && l == 7 {
                    snow(g, env, ids.snow_bg, num3, num4, push);
                }
                if a > 0f32 && l == 8 {
                    crimson(g, env, ids.crimson_bg, num3, num4, push);
                }
                if a > 0f32 && l == 9 {
                    mushroom(g, env, ids.mushroom_bg, num3, num4, push, rand);
                }
            }
        }
    }
    // The fog (DrawSurfaceBG_GetFogPower): max(cloudAlpha, GraveyardVisualIntensity * 0.92).
    let num20 = env.cloud_alpha.max(env.graveyard_visual_intensity * 0.92f32);
    if flag && num20 > 0f32 && !env.game_menu && (env.screen_y as f64) < env.world_surface * 16.0 + 16.0 {
        g.bg_parallax = 0.1;
        let w = env.sizes.w(ids.background);
        g.bg_start_x = (0.0 - ieee_remainder(env.screen_x as f64 * g.bg_parallax, w as f64) - ((w / 2) as f64)) as i32;
        g.bg_loops = env.screen_width / w + 2;
        g.bg_start_y = 0;
        g.bg_loops_y = 0;
        g.bg_top_y = (0f32 - env.screen_y) / ((env.world_surface as f32) * 16f32 - 600f32) * 200f32;
        for _ in 0..g.bg_loops.max(0) {
            g.bg_start_x = 0;
        }
    }
}
