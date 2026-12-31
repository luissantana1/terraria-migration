//! The client's background layer (plan 69, 7f1c). Behind `TRS_BG=1`.
//!
//! Each client tick it runs the ported background state machine in vanilla's per-tick order (`trs_present::bg_state`,
//! `bg_surface`, `bg_layers`): `DoUpdate_AnimateBackgrounds`, `DrawBG`'s prelude, its state part, `DrawSurfaceBG`,
//! `DrawBackground`'s state part, then its layers. The state (styles, alphas, offsets, the surface geometry) is held here
//! and exposed through [`Background::state`] and [`Background::geo`].
//!
//! With the flag on (7f3) each tick also builds the layer's sprite draws (`trs_present::bg_draw`, `bg_layers`): the
//! underworld layers, then the DrawBackground layers, read from the world's tiles and the light map. [`Background::draw`]
//! turns the last tick's draws into sprites before the world tiles. Sheets that are still loading are skipped. Stand-ins:
//! the underworld's background ids, the sweep's `gfxQuality` (1), `GlobalTimeWrappedHourly` (the client's tick clock) and
//! `WallLightAt`'s invisible-wall test (not modelled). With the flag off nothing here runs.
//!
//! Inputs. The world view supplies the world's surface and rock layers, the tile height, the camera, the sky's atmosphere
//! and cloud alpha, and the sheet sizes (read from the install's `Images/Background_<n>.xnb`). Everything else is a
//! stand-in in [`BgInputs`] with a default: the zone flags and tile counts, the world's background ids, the wind, the
//! cloud state, the moon and the events. The 7f2 step replaces each stand-in with the real value (plan 69, "7f1c status").

use std::time::Duration;

use trs_assets::{AssetRoot, Texture};
use trs_present::bg_draw::{self, BgDraw, BgLightEnv, Dst, Sheet, UnderworldEnv};
use trs_present::bg_layers::{black_fill, draw_background_layers, DrawCtx, LayerEnv};
use trs_present::bg_state::{self, BgState, BgWorld, DesertSets, Scene, Screen};
use trs_present::bg_cloud::CloudDraw;
use trs_present::bg_horizon::{self, Horizon};
use trs_present::bg_sky::{MenuMouse, SceneArea, SkyDraws, SkyIn, SkyRun, SkySizes};
use trs_present::bg_surface::{draw_bg_prelude, draw_surface_bg, underworld_flash_overlay, SkyCalls, SheetSizes, SurfaceEnv, SurfaceGeo, SurfaceIds};
use trs_present::bg_world::WorldBgIds;
use trs_present::bg_weather::{self, WxEnv, WxState, WxWorld};
use trs_present::sky_ambience::{AmbienceServer, AmbienceWorld};
use trs_present::sky_ambient::{spawn_on_registry, AmbientSky, Sizes, SkyEntityType};
use trs_present::sky_events::{AuroraSky, BlizzardSky, MoonLordSky, NebulaSky, SandstormSky, SolarSky, StardustSky, VortexSky};
use trs_present::sky_events_drift::{LanternSky, MartianSky, PartySky, SlimeSky};
use trs_present::sky_registry::{CustomSky, SkyPlayer, SkyRegistry, SkyWorld};
use trs_present::dust::Vec2 as DustVec2;
use crate::native_world::NativeWorld;
use terraria_rs::sim::snapshot::{
    Snapshot, SNAP_PLAYER, SNAP_STATUS_ZONE_CORRUPT, SNAP_STATUS_ZONE_CRIMSON, SNAP_STATUS_ZONE_DESERT, SNAP_STATUS_ZONE_HALLOW,
    SNAP_STATUS_ZONE_JUNGLE, SNAP_STATUS_ZONE_SNOW,
};
use trs_render::{Blend, Renderer, Sprite, TextureId};
use trs_world::light::LightView;
use trs_world::rng::UnifiedRandom;
use trs_world::tables::main::WALL_LIGHT;
use trs_world::World;

use crate::content::Content;
use crate::effects::zoomed;
use crate::world_view::WorldView;

const TICKS_PER_SECOND: f64 = 60.0;
const MAX_TICKS_PER_FRAME: u32 = 8;
/// The client's own stream for the surface draw's `Main.rand` reads (the vanilla stream is not reproduced; 7f2).
const RAND_SEED: i32 = 20261208;
/// The stars' spawn seed and the cloud stream's seed (plan 69, 7f5): the client's own streams (VALIDATION_RULES.md, the
/// 2026-12-08 row). The sweep's seeds are the probe's (`SkyRun::for_sweep_state`).
const STAR_SEED: u64 = 0x7F5_0000_0001;
const CLOUD_SEED: i32 = 20261208;
/// `Main.MaxWorldViewSize` (1920 x 1200 in vanilla; the sweep logs the same).
const MAX_WORLD_VIEW: [i32; 2] = [1920, 1200];
/// The weather's random stream seed (`Main.rand` of the client's own weather; plan 69, 7f6). Not vanilla's per-session seed.
const WX_SEED: i32 = 20262209;
/// `Images/Background_<n>` runs to n = 343 in the install; the scan stops one past it.
const SHEET_SCAN: usize = 400;
/// The underworld sheets the layers read (`TextureAssets.Underworld`), n up to 13.
const UNDERWORLD_FILES: &str = "Images/Backgrounds/Underworld ";
const UNDERWORLD_SHEETS: usize = 14;
/// `underworldBG[0..5]` of the sweep (the probe's `[bg-uw]` line): the world's underworld background ids (a stand-in).
const UNDERWORLD_BG: [i32; 5] = [10, 11, 12, 13, 9];

/// The inputs of the layer. From the world file (7f2, [`BgInputs::from_world`]): the header's columns and styles, the
/// world id and the `setBG` ids. Still stand-ins (each has a default): the zone flags and tile counts, the clock's day
/// rate, the wind, the cloud and fog state, the shimmer and the menu flags. See plan 69, "7f2 status".
#[derive(Clone, Debug, PartialEq)]
pub struct BgInputs {
    /// Zone flags and tile counts (`Main.PlayerSceneMetrics`): all false and 0. (Stand-in: 7f2 left the local player's
    /// zones and the tile counts open.)
    pub scene: Scene,
    /// The world's background ids and cave/tree columns (`WorldGen.treeBG1..4`, the header rows). (7f2: from the world.)
    pub cave_back_x: [i32; 4],
    pub cave_back_style: [i32; 4],
    pub tree_x: [i32; 4],
    pub ice_back_style: i32,
    pub jungle_back_style: i32,
    pub hell_back_style: i32,
    pub world_id: i32,
    pub jungle_bg: i32,
    pub hallow_bg: i32,
    pub tree_bg: [i32; 4],
    pub desert: DesertSets,
    /// `SurfaceIds` (the surface draw's background ids). (7f2: from the world's `setBG` ids; `cloudBG` is the constant.)
    pub ids: SurfaceIds,
    /// `Main.dayRate`, `Main.windSpeedCurrent`, `Main.cloudBGActive`, `SkyManager.ProcessCloudAlpha()`,
    /// `Main.GraveyardVisualIntensity`, `Main.mouseTextColor`. Stand-ins (see the module note): the day rate defaults to
    /// vanilla's 1 (`Main.dayRate = 1`, Main.cs 750).
    pub day_rate: i32,
    pub wind_speed_current: f32,
    pub cloud_bg_active: f32,
    pub process_cloud_alpha: f32,
    pub graveyard_visual_intensity: f32,
    pub mouse_text_color: i32,
    /// `Main.shimmerAlpha`. (7f2: the shimmer state.)
    pub shimmer_alpha: f32,
    /// `FocusHelper.AllowSkyMovement`, `gameMenu`, `mapFullscreen`, the remix flags. (7f2: the menu and the world flags.)
    pub allow_sky_movement: bool,
    pub game_menu: bool,
    /// The mouse over the title screen (`crate::menu_scene`).
    pub menu_mouse: Option<MenuMouse>,
    pub map_fullscreen: bool,
    pub remix_world: bool,
    pub remix_world_gen: bool,
    pub drunk_world_gen: bool,
    /// `caveParallax`, `drawToScreen` and `offScreenRange` (the sweep's values; the client's live values come with 7f2).
    pub cave_parallax: f32,
    pub draw_to_screen: bool,
    pub off_screen_range: i32,
    // Plan 69 (7f5): the sky's stand-ins (the view does not carry them yet; the sweep's values are the defaults).
    /// `Main.moonType`, `pumpkinMoon`, `snowMoon`, `head12` (the sweep: type 0, no event moons, no helmet).
    pub moon_type: i32,
    pub pumpkin_moon: bool,
    pub snow_moon: bool,
    pub head12: bool,
    /// `Main.numClouds` (the sweep's 60), `NPC.downedBoss1..3`, `Main.hardMode`, `WorldGen.crimson`, `dontStarveWorld`,
    /// `tenthAnniversaryWorld`, and the local player's `velocity.X` (all at the sweep's values).
    pub num_clouds: i32,
    pub downed: [bool; 3],
    pub hard_mode: bool,
    pub crimson: bool,
    pub dont_starve_world: bool,
    pub tenth_anniversary_world: bool,
    pub player_velocity_x: f32,
    /// `Main.raining` (7f6). From the snapshot's `raining` byte when a dump is held ([`BgInputs::feed_snapshot`]).
    pub raining: bool,
}

impl BgInputs {
    /// The inputs the world gives (plan 69, 7f2): the header's cave and tree columns and styles, the ice, jungle and
    /// hell styles, `Main.worldID`, and the `setBG` ids (`ids`, from [`world_ids`]). Everything else is the default.
    /// `Main.treeX[3]` and `Main.caveBackX[3]` are not in the file; the state never reads them.
    pub fn from_world(w: &World, ids: &WorldBgIds) -> Self {
        let h = &w.header_bg;
        BgInputs {
            cave_back_x: [h.cave_back_x[0], h.cave_back_x[1], h.cave_back_x[2], 0],
            cave_back_style: h.cave_back_style,
            tree_x: [h.tree_x[0], h.tree_x[1], h.tree_x[2], 0],
            ice_back_style: h.ice_back_style,
            jungle_back_style: h.jungle_back_style,
            hell_back_style: h.hell_back_style,
            world_id: h.world_id,
            moon_type: i32::from(h.moon_type),
            tenth_anniversary_world: w.tenth_anniversary_world,
            jungle_bg: ids.jungle_style,
            hallow_bg: ids.hallow_style,
            tree_bg: ids.tree_bg,
            desert: ids.desert_sets(),
            ids: ids.surface_ids(),
            ..BgInputs::default()
        }
    }
}

impl BgInputs {
    /// Feeds the held snapshot into the inputs (plan 69, 7f2; the held dump of `TRS_SNAPSHOT_DUMP`, as the NPC and projectile
    /// layers read it): `Main.dayRate` (version 12), `Main.windSpeedCurrent` and `Main.cloudBGActive` (the world part),
    /// and the six zone bits of the local player's row (slot `local`, the client's `my_player`). The player's zones are
    /// taken as the scene's zone flags; the scene scan (beach, glowshroom, tile counts) is still the stand-in.
    /// The sky's `cloud_alpha` and `SkyManager.ProcessCloudAlpha` are not set here (the view and 7f7a).
    pub fn feed_snapshot(&mut self, snap: &Snapshot, local: u8) {
        let w = &snap.world;
        self.day_rate = w.day_rate;
        self.wind_speed_current = w.wind_speed;
        self.cloud_bg_active = w.cloud_bg_active;
        // `Main.numClouds` is the world's (the file's value, version 43); the 60 stand-in kept about a third of vanilla's clouds.
        self.num_clouds = w.num_clouds;
        self.raining = w.raining != 0;
        // What the rare clouds and the moon of an event go by; the sun wears glasses with its player (`head == 12`).
        use terraria_rs::sim::snapshot as sn;
        let flag = |bit: u64| w.event_flags & bit != 0;
        (self.pumpkin_moon, self.snow_moon) = (flag(sn::SNAP_EVENT_PUMPKIN_MOON), flag(sn::SNAP_EVENT_SNOW_MOON));
        (self.hard_mode, self.crimson) = (flag(sn::SNAP_EVENT_HARD_MODE), flag(sn::SNAP_EVENT_CRIMSON));
        self.downed = [11, 12, 13].map(|bit| flag(1 << bit));
        if let Some(p) = snap.players.iter().find(|p| p.index as i32 == i32::from(local)) {
            self.head12 = p.head == 12;
        }
        if let Some(row) = snap.entities.iter().find(|e| e.kind == SNAP_PLAYER && e.index == local as i32) {
            let s = row.status;
            let scene = &mut self.scene;
            scene.zone_snow = s & SNAP_STATUS_ZONE_SNOW != 0;
            scene.zone_hallow = s & SNAP_STATUS_ZONE_HALLOW != 0;
            scene.zone_corrupt = s & SNAP_STATUS_ZONE_CORRUPT != 0;
            scene.zone_crimson = s & SNAP_STATUS_ZONE_CRIMSON != 0;
            scene.zone_jungle = s & SNAP_STATUS_ZONE_JUNGLE != 0;
            scene.zone_desert = s & SNAP_STATUS_ZONE_DESERT != 0;
        }
    }
}

/// The weather's inputs of this tick (7f6): the view's camera, the cloud alpha, wind and atmosphere, the snapshot's `raining`.
/// Stand-ins: `FocusHelper.AllowRain` is always on; the surface test is the view's centre above the world surface;
/// `Main.gfxQuality` is 1; the sand and snow tile counts come from the scene (0 until the scene scan is fed); the sandstorm
/// (`Happening`, severity, desert sand) and the NPC danger, the deerclops and the drop's `Main.gfxQuality` are the sweep's
/// values or off; the local player's vertical velocity is 0 and the camera's scaled size is the view's size (zoom 1).
fn weather_env(i: &BgInputs, v: &WorldView, tl: [f32; 2], px: (u32, u32)) -> WxEnv {
    let centre_tile_y = (tl[1] + px.1 as f32 / 2.0) / 16.0;
    let surface = f64::from(centre_tile_y) < v.world.world_surface;
    WxEnv {
        allow_rain: true,
        game_paused: false,
        game_menu: i.game_menu,
        remix_world: i.remix_world,
        server: false,
        screen_position: DustVec2::new(tl[0], tl[1]),
        screen_width: px.0 as i32,
        screen_height: px.1 as i32,
        max_world_view_x: MAX_WORLD_VIEW[0],
        max_scr_w: MAX_WORLD_VIEW[0],
        max_tiles_x: v.world.width as i32,
        max_tiles_y: v.world.height as i32,
        cloud_alpha: v.sky.cloud_alpha,
        wind: i.wind_speed_current,
        raining: i.raining,
        gfx_quality: crate::look_settings::now().quality,
        atmo: v.sky.atmo,
        water_style: v.water_style,
        snow_tiles: i.scene.snow_tile_count,
        snow_tile_max: 6000,
        snow_threshold: i.scene.snow_tile_threshold,
        desert_sand_tiles: 0,
        surface_atmospherics: surface,
        zone_rain: i.raining && surface,
        shimmer_alpha: i.shimmer_alpha,
        any_danger: false,
        deerclops: false,
        player_velocity: DustVec2::new(i.player_velocity_x, 0.0),
        camera_scaled_size: DustVec2::new(px.0 as f32, px.1 as f32),
        camera_scaled_pos: DustVec2::new(tl[0], tl[1]),
        sandstorm_visuals: false,
        severity: 0.0,
        sand_weights: [0.0; 4],
        max_dust_to_draw: crate::look_settings::now().dust(),
    }
}

impl WxWorld for NativeWorld<'_> {
    fn wall(&self, x: i32, y: i32) -> Option<u16> {
        self.world.in_bounds(x, y).then(|| self.world.tile(x, y).wall)
    }
}

/// The sprites of a draw list (the sheets by name, the white texture under the two fills), before the zoom.
/// The sky gradient of `DoDraw` (Main.cs 63395-63446): `Background_0` (`Main.background` = 0) tiled across the screen at
/// `bgParallax` 0.1, coloured by `ColorOfTheSkies`, from `bgTopY` down; only while the camera is above the surface.
/// The port had no draw for it, so the sky was the clear colour alone (flat white by day).
pub fn sky_gradient(sizes: &SheetSizes, screen_x: f32, screen_y: f32, px: (u32, u32), world_surface: f64, game_menu: bool, color: [u8; 4]) -> Vec<BgDraw> {
    let mut out = Vec::new();
    if !((screen_y as f64) < world_surface * 16.0 + 16.0) {
        return out;
    }
    let (tw, th) = (sizes.w(0), sizes.h(0));
    if tw <= 0 || th <= 0 {
        return out;
    }
    let start_x = (0.0 - trs_present::bg_surface::ieee_remainder(screen_x as f64 * 0.1, tw as f64) - (tw / 2) as f64) as i32;
    let loops = px.0 as i32 / tw + 2;
    let top_y = if game_menu { 0.0 } else { (0.0 - screen_y) / (world_surface as f32 * 16.0 - 600.0) * 200.0 };
    let top = top_y as i32;
    let mut height = (px.1 as i32).max(th);
    if top + height < th {
        height += th - (top + height);
    }
    for k in 0..loops {
        out.push(BgDraw::rect(Sheet::Background(0), [start_x + tw * k, top, tw, height], color));
    }
    out
}

/// The pictures a sheet of an animated layer takes in turn: they are asked for together, else the layer is gone for some frames when the
/// next one is first shown.
pub fn turns(sheet: i32) -> &'static [i32] {
    const ALL: [&[i32]; 3] = [&[93, 168, 169, 170], &[180, 181, 182, 183], &[251, 252, 253, 254]];
    ALL.into_iter().find(|a| a.contains(&sheet)).unwrap_or_default()
}

fn to_sprites<'a>(draws: impl Iterator<Item = &'a BgDraw>, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) -> Vec<Sprite> {
    let mut sprites = Vec::new();
    let mut last = None;
    for d in draws {
        push_sprite(d, &mut last, content, renderer, size_of, &mut sprites);
    }
    sprites
}

/// The texture of a sheet and its size, `None` while it loads.
fn sheet_texture(sheet: Sheet, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) -> Option<(TextureId, (u32, u32))> {
    let key = match sheet {
        Sheet::Background(i) => format!("Images/Background_{i}"),
        Sheet::Underworld(i) => format!("{UNDERWORLD_FILES}{i}"),
        Sheet::BlackTile => "Images/Black_Tile".to_string(),
        Sheet::MagicPixel => "Images/MagicPixel".to_string(),
        Sheet::Sky(k) => k.name(),
        Sheet::Rain => "Images/Rain".to_string(),
        Sheet::Ambient(p) => p.to_string(),
        Sheet::Event(p) => p.to_string(),
    };
    if let Sheet::Background(i) = sheet {
        turns(i).iter().filter(|t| **t != i).for_each(|t| drop(content.texture(&format!("Images/Background_{t}"), renderer)));
    }
    // `Images/BlackTile` is vanilla's plain tile, not an install asset: the white texture under its tint stands in.
    let texture = match sheet {
        // The magic pixel is vanilla's 1x1 white texture (the fill's colour is the tint).
        Sheet::BlackTile | Sheet::MagicPixel => TextureId::WHITE,
        _ => content.texture(&key, renderer)?,
    };
    size_of(texture).map(|size| (texture, size))
}

/// The sheet of the draw before, with what [`sheet_texture`] said of it: a cave has thousands of pieces of one sheet.
type LastSheet = Option<(Sheet, Option<(TextureId, (u32, u32))>)>;

fn push_sprite(d: &BgDraw, last: &mut LastSheet, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, sprites: &mut Vec<Sprite>) {
    let found = match last {
        Some((sheet, found)) if *sheet == d.sheet => *found,
        _ => last.insert((d.sheet, sheet_texture(d.sheet, content, renderer, size_of))).1,
    };
    let Some((texture, (tw, th))) = found else { return };
    let src = match d.src {
        Some([x, y, w, h]) => [x as f32, y as f32, w as f32, h as f32],
        None => [0.0, 0.0, tw as f32, th as f32],
    };
    let dst = match d.dst {
        Dst::Pos([x, y]) => [x, y, src[2] * d.scale[0], src[3] * d.scale[1]],
        Dst::Rect([x, y, w, h]) => [x as f32, y as f32, w as f32, h as f32],
    };
    let norm = |c: [u8; 4]| c.map(|v| f32::from(v) / 255.0);
    sprites.push(Sprite {
        texture,
        src,
        dst,
        color: norm(d.color),
        corners: d.corners.map(|cs| cs.map(norm)),
        rot: d.rot,
        origin: d.origin,
        flip_x: d.fx & 1 != 0,
        flip_y: false,
        blend: Blend::Alpha,
        shader: trs_render::ShaderId::NONE,
        params: [0.0; 8],
        dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point,
    });
}

/// The cloud pass's uniforms (`NextHorizonRenderer.CloudsEnd`, plan 69 L3 part 5): the colour (`uColor`), the celestial body's
/// pixel position (`LastCelestialBodyPosition * ScreenSize`) and the visibility (`uShaderSpecificData`). `None` when the
/// aurora's colour input would be needed (not ported; see `bg_cloud::cloud_tile_colour`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudUniform {
    pub tile: [u8; 3],
    pub celestial: [f32; 2],
    pub visibility: f32,
}

fn cloud_uniform(i: &BgInputs, v: &WorldView, sky: &trs_present::bg_sky::SkyState, cloud_bg_alpha: f32, screen: [f32; 2]) -> Option<CloudUniform> {
    let (sunset, sunrise, celestial) = trs_world::light::sky::horizon_visibilities3(&v.sky);
    let (sun, moon) = trs_present::bg_cloud::celestial_body_colours(i.moon_type, v.sky.moon_phase, i.pumpkin_moon, i.snow_moon, i.drunk_world_gen);
    let tile = trs_present::bg_cloud::cloud_tile_colour(v.sky.day_time, sun, moon, 0.0).ok()?;
    let p = trs_present::bg_sky::last_celestial_body_position(sky, screen);
    let visibility = trs_present::bg_cloud::cloud_visibility(sunset, sunrise, celestial, v.sky.day_time, cloud_bg_alpha);
    Some(CloudUniform { tile, celestial: [p[0] * screen[0], p[1] * screen[1]], visibility })
}

/// One cloud as a misc draw of the real `HorizonClouds` pass (plan 69, L3 part 5; the 7g1 e stand-in was the LensFlare pass).
/// The vertices are the SpriteBatch quad in unzoomed pixels, the matrix maps them through the zoom to the drawable.
pub struct BgMisc {
    pub(crate) pass: trs_render::ShaderId,
    pub(crate) vertices: Vec<trs_render::MiscVertex>,
    pub(crate) indices: [u16; 6],
    pub(crate) registers: [[f32; 4]; 16],
    pub(crate) matrix: [[f32; 4]; 4],
    pub(crate) s0: trs_render::MiscS0,
    pub(crate) after_sprites: usize,
}

impl BgMisc {
    /// The draw: alpha blend, `CounterClockwise` (the upright view's `Main.Rasterizer`), the atlas sampler of the sprite path.
    pub fn draw(&self) -> trs_render::MiscDraw<'_> {
        trs_render::MiscDraw {
            pass: self.pass,
            vertices: &self.vertices,
            indices: &self.indices,
            registers: self.registers,
            matrix: self.matrix,
            s0: self.s0,
            s1: None,
            s2: None,
            sampler: trs_render::MiscSampler::LinearWrap,
            blend: trs_render::Blend::Alpha,
            cull: trs_render::MiscCull::CounterClockwise,
            after_sprites: self.after_sprites,
        }
    }
}

fn cloud_misc(c: &CloudDraw, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, u: &CloudUniform, view: (f32, f32), zoom: f32, after: usize) -> Option<BgMisc> {
    let texture = content.texture(&format!("Images/Cloud_{}", c.cloud.type_), renderer)?;
    let (tw, th) = size_of(texture)?;
    let q = trs_present::bg_cloud::cloud_quad(c, (tw, th));
    let idx = trs_present::misc_draw::misc_pass_index("HorizonClouds")?;
    let params = trs_present::misc_draw::MiscParams {
        color: u.tile.map(|v| f32::from(v) / 255.0),
        shader_specific_data: [u.celestial[0], u.celestial[1], u.visibility, 0.0],
        draw_position: q.draw_position,
        image_size0: [tw as f32, th as f32],
        ..Default::default()
    };
    let registers = trs_present::misc_draw::misc_registers(idx, &params).ok()?;
    let vertices = (0..4).map(|k| trs_render::MiscVertex { position: q.positions[k], color: q.color, uv: q.uv[k] }).collect();
    Some(BgMisc {
        pass: trs_render::ShaderId::misc(idx as u16),
        vertices,
        indices: [0, 1, 2, 2, 1, 3],
        registers,
        matrix: trs_present::misc_draw::matrix_columns(trs_present::strip_drawers::normalized_view_matrix(view.0, view.1, zoom)),
        s0: trs_render::MiscS0::Texture(texture),
        after_sprites: after,
    })
}

/// The world's background ids from its header's `setBG` bytes (`WorldGen.setBG`, plan 69 7f2). `None` for a file that
/// has no `setBG` bytes (before file version 323): the layer keeps its stand-in inputs then.
pub fn world_ids(w: &World) -> Option<WorldBgIds> {
    w.header_bg.set_bg.as_ref().map(WorldBgIds::from_set_bg)
}

impl Default for BgInputs {
    fn default() -> Self {
        BgInputs {
            scene: Scene { snow_tile_threshold: 1500, jungle_tile_threshold: 140, ..Scene::default() },
            cave_back_x: [0; 4],
            cave_back_style: [0; 4],
            tree_x: [0; 4],
            ice_back_style: 0,
            jungle_back_style: 0,
            hell_back_style: 0,
            world_id: 0,
            jungle_bg: 0,
            hallow_bg: 0,
            tree_bg: [0; 4],
            desert: DesertSets::default(),
            ids: WorldBgIds::default().surface_ids(),
            day_rate: 1,
            wind_speed_current: 0.0,
            cloud_bg_active: 0.0,
            process_cloud_alpha: 1.0, // SkyManager.ProcessCloudAlpha() with no custom sky active (the product over the empty set)
            graveyard_visual_intensity: 0.0,
            mouse_text_color: 0,
            shimmer_alpha: 0.0,
            allow_sky_movement: true,
            game_menu: false,
            menu_mouse: None,
            map_fullscreen: false,
            remix_world: false,
            remix_world_gen: false,
            drunk_world_gen: false,
            cave_parallax: 0.88,
            draw_to_screen: false,
            off_screen_range: 200,
            moon_type: 0,
            pumpkin_moon: false,
            snow_moon: false,
            head12: false,
            num_clouds: 60,
            downed: [false; 3],
            hard_mode: false,
            crimson: false,
            dont_starve_world: false,
            tenth_anniversary_world: false,
            player_velocity_x: 0.0,
            raining: false,
        }
    }
}

/// Whether `TRS_BG` turns the layer on (only `1`).
pub fn enabled(value: Option<&str>) -> bool {
    value == Some("1")
}

/// The sheet sizes of `Images/Background_<n>.xnb` in the install, indexed by n. A missing sheet counts as 1 by 1 (so the
/// state code never divides by zero); the count of missing sheets is returned.
/// Of a sheet with four frames it is the size of one, as in `LoadBackground`.
pub fn load_sheet_sizes() -> (SheetSizes, usize) {
    let (mut sizes, missing) = load_sizes("Images/Background_", SHEET_SCAN);
    for i in (0..SHEET_SCAN).filter(|i| trs_present::bg_surface::frame_ticks(*i as i32).is_some()) {
        sizes.width[i] = (sizes.width[i] / 2).max(1);
        sizes.height[i] = (sizes.height[i] / 2).max(1);
    }
    (sizes, missing)
}

/// The sheet sizes of `<prefix><n>.xnb` for n in 0..count (the same rule as [`load_sheet_sizes`]).
pub fn load_sizes(prefix: &str, count: usize) -> (SheetSizes, usize) {
    let root = match AssetRoot::find() {
        Ok(r) => Some(r),
        Err(e) => {
            eprintln!("[client] background: no install for the sheet sizes ({e}); every sheet counts as 1x1");
            None
        }
    };
    let mut sizes = SheetSizes::default();
    let mut missing = 0;
    for i in 0..count {
        let size = root
            .as_ref()
            .and_then(|r| r.resolve(&format!("{prefix}{i}")).ok())
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| Texture::from_xnb(&b).ok())
            .map(|t| (t.width as i32, t.height as i32));
        let (w, h) = size.unwrap_or_else(|| {
            missing += 1;
            (1, 1)
        });
        sizes.width.push(w);
        sizes.height.push(h);
    }
    (sizes, missing)
}

/// The sizes of these pictures (1x1 for one that is missing).
fn texture_sizes<'a>(names: impl Iterator<Item = &'a &'static str>) -> Vec<(i32, i32)> {
    let root = AssetRoot::find().ok();
    let size = |name: &str| Texture::from_xnb(&std::fs::read(root.as_ref()?.resolve(name).ok()?).ok()?).ok().map(|t| (t.width as i32, t.height as i32));
    names.map(|n| size(n).unwrap_or((1, 1))).collect()
}

/// The sky's texture sizes (plan 69, 7f5): the sun, the moons, the stars and the clouds, from the install (1x1 when a
/// file is missing; the count of missing files is not reported here).
pub fn load_sky_sizes() -> SkySizes {
    let root = AssetRoot::find().ok();
    let size = |name: &str| -> (i32, i32) {
        root.as_ref()
            .and_then(|r| r.resolve(name).ok())
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| Texture::from_xnb(&b).ok())
            .map(|t| (t.width as i32, t.height as i32))
            .unwrap_or((1, 1))
    };
    SkySizes {
        sun: size("Images/Sun"),
        sun2: size("Images/Sun2"),
        sun3: size("Images/Sun3"),
        extra280: size("Images/Extra_280"),
        moon: std::array::from_fn(|i| size(&format!("Images/Moon_{i}"))),
        smiley: size("Images/Moon_Smiley"),
        pumpkin: size("Images/Moon_Pumpkin"),
        snow: size("Images/Moon_Snow"),
        star: std::array::from_fn(|i| size(&format!("Images/Star_{i}"))),
        cloud: (0..42).map(|i| size(&format!("Images/Cloud_{i}"))).collect(),
        flares: [size(bg_horizon::FLARE_1), size(bg_horizon::FLARE_2)],
    }
}

/// The sky's inputs of this tick (plan 69, 7f5): the view's time, day, atmosphere and colours (SetBackColor), the
/// surface gates of DoUpdate and DrawSunAndMoon, and the stand-ins of [`BgInputs`].
fn sky_in(i: &BgInputs, v: &WorldView, tl: [f32; 2], px: (u32, u32)) -> SkyIn {
    let ws = v.world.world_surface as f64;
    let colors = trs_world::light::sky::set_back_color(&v.sky);
    // The probe's scene top: `(0 - screenPosition.Y) / (worldSurface * 16 - 600) * 200`, in float.
    let bg_top_y = if i.game_menu { 0 } else { ((0f32 - tl[1] as f32) / ((ws as f32) * 16f32 - 600f32) * 200f32) as i32 };
    SkyIn {
        shimmer_alpha: i.shimmer_alpha,
        gate_sky: (tl[1] as f64) < ws * 16.0 + 16.0,
        gate_sun: (((tl[1] as f32) / 16f32) as f64) < ws + 2.0,
        day_time: v.sky.day_time,
        time: v.sky.time,
        moon_type: i.moon_type,
        moon_phase: v.sky.moon_phase,
        pumpkin_moon: i.pumpkin_moon,
        snow_moon: i.snow_moon,
        eclipse: v.sky.eclipse,
        head12: i.head12,
        cloud_alpha: v.sky.cloud_alpha,
        atmo: v.sky.atmo,
        wind: i.wind_speed_current,
        player_velocity_x: i.player_velocity_x,
        cloud_bg_active: i.cloud_bg_active,
        num_clouds: i.num_clouds,
        downed: i.downed,
        hard_mode: i.hard_mode,
        crimson: i.crimson,
        dont_starve_world: i.dont_starve_world,
        tenth_anniversary_world: i.tenth_anniversary_world,
        graveyard: i.graveyard_visual_intensity,
        world_surface: ws,
        max_world_view: MAX_WORLD_VIEW,
        sky_color: colors.sky,
        sun_color: colors.sun,
        moon_color: colors.moon,
        remix_world: i.remix_world,
        day_rate: i.day_rate,
        scene: SceneArea { bg_top_y, total_width: px.0 as i32, total_height: px.1 as i32 },
        temp_mushroom_influence: v.sky.smoothed_mushroom_light_influence,
        game_menu: i.game_menu,
        horizon: horizon(v),
        mouse: i.menu_mouse,
    }
}

fn horizon(v: &WorldView) -> Horizon {
    let (sunset, sunrise, celestial) = trs_world::light::sky::horizon_visibilities3(&v.sky);
    Horizon { phase: trs_world::light::sky::horizon_phase(&v.sky), sunset, sunrise, celestial }
}

/// The client's `BgLightEnv`: the presented light map (`Lighting.GetColor`'s engine light, 0..1), the world's tiles and
/// `WallLightAt` (the light-wall table; the invisible-wall test is not modelled).
struct WorldLight<'a> {
    light: Option<&'a LightView>,
    world: &'a World,
    game_menu: bool,
}

impl WorldLight<'_> {
    fn tile_at(&self, x: i32, y: i32) -> Option<&trs_world::tile::Tile> {
        let (w, h) = (self.world.width as i32, self.world.height as i32);
        (0..w).contains(&x).then_some(())?;
        (0..h).contains(&y).then_some(())?;
        Some(self.world.tile(x, y))
    }
}

impl BgLightEnv for WorldLight<'_> {
    fn engine_light(&self, x: i32, y: i32) -> [f32; 3] {
        self.light.map_or([0.0; 3], |l| l.light(x, y))
    }
    fn game_menu(&self) -> bool {
        self.game_menu
    }
    fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool {
        let (w, h) = (self.world.width as i32, self.world.height as i32);
        x >= fluff && y >= fluff && x < w - fluff && y < h - fluff
    }
    fn tile_active(&self, x: i32, y: i32) -> bool {
        self.tile_at(x, y).is_some_and(|t| t.active())
    }
    fn not_retro(&self) -> bool {
        !crate::look_settings::now().light.retro()
    }
    fn wall_light_at(&self, x: i32, y: i32) -> bool {
        let wall = self.tile_at(x, y).map_or(0, |t| u32::from(t.wall));
        WALL_LIGHT.has(wall)
    }
}

/// The background layer: the state machine, its geometry and its clock. Held by the client, ticked per client tick.
/// Plan 69 (7f7a, D2): the client's ambient sky (`TRS_BG=1`): the registry with the `AmbientSky` bound as "Ambience", and the
/// server's `AmbienceServer` that decides the spawns. Stand-ins until the view carries them: the local player stands at the
/// screen centre, the wind, hard mode and the moon flags read as off, as long as nobody
/// else decides (`told`).
struct AmbClient {
    /// What switches the event skies on, and which are on because of it.
    events: SkyEvents,
    reg: SkyRegistry,
    rand: UnifiedRandom,
    server: Option<AmbienceServer>,
    /// In a game with others its server decides what comes: who for (the middle of that player), what, the seed.
    told: Option<Vec<([f32; 2], SkyEntityType, i32)>>,
    /// `TRS_TEST_SKY=1`: one of each kind in turn, for pictures.
    test: bool,
}

/// The pictures of what crosses the sky (`Images/Backgrounds/Ambience/`).
const IN_THE_SKY: [&str; 27] = [
    "Images/Backgrounds/Ambience/AirBalloons_Large",
    "Images/Backgrounds/Ambience/AirBalloons_Small",
    "Images/Backgrounds/Ambience/Bat1",
    "Images/Backgrounds/Ambience/Bat2",
    "Images/Backgrounds/Ambience/Bat3",
    "Images/Backgrounds/Ambience/BirdsVShape",
    "Images/Backgrounds/Ambience/ButterflySwarm1",
    "Images/Backgrounds/Ambience/ButterflySwarm2",
    "Images/Backgrounds/Ambience/Crimera1",
    "Images/Backgrounds/Ambience/Crimera2",
    "Images/Backgrounds/Ambience/Crimera3",
    "Images/Backgrounds/Ambience/EOC",
    "Images/Backgrounds/Ambience/EOS1",
    "Images/Backgrounds/Ambience/EOS2",
    "Images/Backgrounds/Ambience/EOS3",
    "Images/Backgrounds/Ambience/FlyingShip",
    "Images/Backgrounds/Ambience/Gastropod",
    "Images/Backgrounds/Ambience/HellBat1",
    "Images/Backgrounds/Ambience/HellBat2",
    "Images/Backgrounds/Ambience/LostKite",
    "Images/Backgrounds/Ambience/Meteor",
    "Images/Backgrounds/Ambience/Pegasus",
    "Images/Backgrounds/Ambience/PixiePosse1",
    "Images/Backgrounds/Ambience/PixiePosse2",
    "Images/Backgrounds/Ambience/Seagull",
    "Images/Backgrounds/Ambience/SlimeBalloons",
    "Images/Backgrounds/Ambience/Vulture",
];
const WYVERN: &str = "Images/Backgrounds/Ambience/Wyvern";
/// `SkyEntityType` by its number.
const KINDS: [SkyEntityType; 19] = {
    use SkyEntityType::*;
    [BirdsV, Wyvern, Airship, AirBalloon, Eyeball, Meteor, BoneSerpent, Bats, Butterflies, LostKite, Vulture, PixiePosse, Seagulls, SlimeBalloons, Gastropods, Pegasus, EaterOfSouls, Crimera, Hellbats]
};

/// The ambience stream's seed (the probe's BG_AMB seed base, DrawRecordProbe.cs ProbeBgSweepAll).
const AMB_SEED: i32 = 20263009;

impl AmbClient {
    fn new() -> Self {
        let mut reg = SkyRegistry::new();
        let mut sky = AmbientSky::new();
        sky.sizes = Sizes(IN_THE_SKY.into_iter().chain([WYVERN]).zip(texture_sizes(IN_THE_SKY.iter().chain([&WYVERN]))).collect());
        reg.bind("Ambience", Box::new(sky));
        // Plan 69 (7f7b): the event and boss skies bound under vanilla's ScreenEffectInitializer names; `SkyEvents` switches them on.
        for name in EVENT_SKY_NAMES {
            reg.bind(name, event_sky(name));
        }
        reg.reset();
        AmbClient { events: SkyEvents::default(), reg, rand: UnifiedRandom::new(AMB_SEED), server: None, told: None, test: std::env::var("TRS_TEST_SKY").is_ok_and(|v| v == "1") }
    }
}

/// What decides which event sky is on (`SceneState.ApplyVisuals`, `BirthdayParty`, `LanternNight`, `Main.UpdateInvasion`, `StartSlimeRain`; plan 80, V-2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyEvents {
    /// The pillars close enough: Stardust, Nebula, Vortex, Solar.
    pub pillars: [Option<[f32; 2]>; 4],
    /// The type of the active monolith, or -1.
    pub monolith: i32,
    /// Those the player carries, by bit in the order of the skies.
    pub carried: u16,
    /// How far the Moon Lord is.
    pub moon_lord: Option<f32>,
    pub rain: bool,
    pub snow: bool,
    pub party: bool,
    /// Townsfolk or party monoliths near: the balloons show.
    pub festive: bool,
    pub martians: bool,
    pub slime_rain: bool,
    pub lanterns: bool,
    pub sandstorm: bool,
    pub severity: f32,
    /// The sand near: all of it, and the tiles of the four kinds.
    pub sand: i32,
    pub sand_weights: [f64; 4],
}

impl SkyEvents {
    /// Each sky, whether it is on, and from where.
    fn wanted(&self, day: bool, graveyard: f32) -> Vec<(&'static str, bool, [f32; 2])> {
        let mut all: Vec<_> = ["Stardust", "Nebula", "Vortex", "Solar"].into_iter().zip(self.pillars).map(|(n, p)| (n, p.is_some(), p.unwrap_or_default())).collect();
        let alone = self.pillars.iter().all(|p| p.is_none());
        let mut put = |name, on| all.push((name, on, [0.0; 2]));
        put("MoonLord", self.moon_lord.is_some());
        for (i, name) in ["MonolithVortex", "MonolithNebula", "MonolithStardust", "MonolithSolar", "MonolithMoonLord"].into_iter().enumerate() {
            put(name, alone && self.monolith == i as i32 || self.carried & (1 << i) != 0);
        }
        let storm = self.rain && self.snow;
        put("Aurora", self.snow && !day && !storm && graveyard < 0.5);
        put("Blizzard", storm);
        put("Sandstorm", self.sandstorm);
        put("Party", self.party);
        put("Martian", self.martians);
        put("Slime", self.slime_rain);
        put("Lantern", self.lanterns);
        all
    }
}

/// The event and boss sky names the client binds (plan 69, 7f7b): vanilla's `ScreenEffectInitializer` names.
const EVENT_SKY_NAMES: [&str; 17] = [
    "Aurora", "Blizzard", "Lantern", "Martian", "MoonLord", "MonolithMoonLord", "Nebula", "Party", "Sandstorm", "Slime", "Solar",
    "Stardust", "Vortex", "MonolithNebula", "MonolithSolar", "MonolithStardust", "MonolithVortex",
];

/// The port's sky for an event name (the Monolith names are the same classes).
fn event_sky(name: &str) -> Box<dyn CustomSky> {
    use trs_present::{sky_events as ev, sky_events_drift as drift};
    let sizes = |names: &[&'static str]| Sizes(names.iter().copied().zip(texture_sizes(names.iter())).collect());
    macro_rules! sized {
        ($sky:ty, $names:expr) => {{
            let mut s = <$sky>::new();
            s.sizes = sizes($names);
            Box::new(s)
        }};
    }
    match name {
        "Aurora" => Box::new(AuroraSky::new()),
        "Blizzard" => Box::new(BlizzardSky::new()),
        "Lantern" => sized!(LanternSky, &[drift::LANTERN_TEX]),
        "Martian" => sized!(MartianSky, &[drift::UFO_TEX[0], drift::UFO_TEX[1], drift::UFO_GLOW[0], drift::UFO_GLOW[1]]),
        "MoonLord" => Box::new(MoonLordSky::new(false)),
        "MonolithMoonLord" => Box::new(MoonLordSky::new(true)),
        "Nebula" | "MonolithNebula" => sized!(NebulaSky, &[ev::NEBULA_PLANET, ev::NEBULA_BG, ev::NEBULA_BEAM, ev::NEBULA_ROCK[0], ev::NEBULA_ROCK[1], ev::NEBULA_ROCK[2]]),
        "Party" => sized!(PartySky, &drift::PARTY_TEX),
        "Sandstorm" => Box::new(SandstormSky::new()),
        "Slime" => sized!(SlimeSky, &drift::SLIME_TEX),
        "Solar" | "MonolithSolar" => sized!(SolarSky, &[ev::SOLAR_PLANET, ev::SOLAR_BG, ev::SOLAR_METEOR]),
        "Stardust" | "MonolithStardust" => sized!(StardustSky, &[ev::STAR_PLANET, ev::STAR_BG, ev::STAR_TEX[0], ev::STAR_TEX[1]]),
        "Vortex" | "MonolithVortex" => sized!(VortexSky, &[ev::VORTEX_PLANET, ev::VORTEX_BG, ev::VORTEX_BOLT, ev::VORTEX_FLASH]),
        other => panic!("no event sky {other}"),
    }
}

/// The local player stand-in: at the screen centre (the view carries no player list yet).
fn centre_player(tl: [f32; 2], px: (u32, u32)) -> (SkyPlayer, [f32; 2]) {
    let c = [tl[0] + px.0 as f32 / 2.0, tl[1] + px.1 as f32 / 2.0];
    (SkyPlayer { active: true, position: [c[0] - 10.0, c[1] - 21.0], center: c, ..Default::default() }, c)
}

/// The server's ambience inputs of this tick (`AmbienceWorld`), from the view and the layer's world.
fn ambient_world(v: &WorldView, world_surface: f64, max_tiles_y: i32, tl: [f32; 2], px: (u32, u32)) -> AmbienceWorld {
    AmbienceWorld {
        day_time: v.sky.day_time,
        time: v.sky.time,
        raining: v.sky.cloud_alpha > 0.0,
        eclipse: v.sky.eclipse,
        blood_moon: v.sky.blood_moon,
        pumpkin_moon: false,
        snow_moon: false,
        hard_mode: false,
        happy_windy_day: false,
        too_windy_for_butterflies: false,
        butterfly_chance: 0,
        tenth_anniversary_world: false,
        underworld_layer: max_tiles_y - 200,
        world_surface,
        day_rate: 1,
        players: vec![centre_player(tl, px).0],
    }
}

pub struct Background {
    /// The state the sweep records (styles, alphas, offsets, the forest animation counters).
    pub state: BgState,
    /// The surface geometry the draws carry (`bgTopY`, `bgStartX`, `bgStartY`, the cloud background, `scAdj`, ...).
    pub geo: SurfaceGeo,
    pub inputs: BgInputs,
    pub sizes: SheetSizes,
    /// Sheets the install did not provide (counted at load; 0 when the install is present).
    pub missing_sheets: usize,
    /// The client's own stream for the surface draw's random reads.
    rand: UnifiedRandom,
    /// The sky (7f5): the stars, the clouds and the sun and moon, the sky's texture sizes, this tick's sky draws and the
    /// cloud draws of the surface (no cloud sprite yet: the horizon's cloud shader is 7g1).
    sky: SkyRun,
    sky_sizes: SkySizes,
    sky_draws: SkyDraws,
    /// Vanilla's sky gradient (`TextureAssets.Background[background]` at `ColorOfTheSkies`, Main.cs 63426-63446): built each tick.
    sky_gradient: Vec<BgDraw>,
    /// Plan 69 (7f7a, D2): the ambient sky (`TRS_BG=1`); `None` when the layer is off.
    amb: Option<AmbClient>,
    cloud_draws: Vec<CloudDraw>,
    /// The cloud pass's uniforms of this tick (`None`: no clouds), the drawable size, and the cloud misc draws of the last draw.
    cloud_uniform: Option<CloudUniform>,
    view: (f32, f32),
    misc: Vec<BgMisc>,
    accumulator: f64,
    /// A linked client runs exactly one background tick per drawn frame (a frame is a host tick, as vanilla's `Main.Draw` follows
    /// `DoUpdate`): the wall-clock accumulator gave 0, 1 or 2 ticks on a jittering frame, so on a 0 the layers were drawn at the
    /// camera of the frame before while the tiles used this frame's (the layers flickered against the world; visual follow-up item 12).
    pub lock_step: bool,
    /// Ticks run so far.
    pub ticks: u64,
    /// `GetPreferredBGStyleForPlayer` at the end of the last tick: the style the background is heading to.
    pub preferred_style: i32,
    /// The last tick's sprite draws (7f4a): the surface draws, then the underworld layers, then the DrawBackground layers.
    pub draws: Vec<BgDraw>,
    /// The last tick's `draw_surface_bg` mask of biome layers not ported yet. Since 7f4b every surface style draws, so
    /// this is 0 (the sky calls and the cloud sprites, 7f5 and 7f7, are not in the surface draw).
    pub surface_unported: u32,
    /// The underworld sheets' sizes, by n (`SheetSizes` of the underworld sheets).
    uw_sizes: Vec<(i32, i32)>,
    /// `magmaBGFrame` and its counter: advanced once per drawn frame (vanilla's `Draw`, 8 frames a step, 3 steps).
    magma_frame: i32,
    /// So many sprites are there when the sky is drawn, before the hills.
    pub sky_end: usize,
    /// The sprites of the last draw that the ground may hide, and from where to where (unscaled) the black under the surface lies over them.
    pub hideable: (std::ops::Range<usize>, Option<[f32; 2]>),
    /// Which of `draws` that black is.
    black: Option<usize>,
    magma_counter: i32,
    /// The weather (plan 69, 7f6): the drops, `Main.rand`'s stream and the spawned dust (rain, snow, sand).
    wx: WxState,
    /// The rain's draws of the last tick (`DrawRain`): drawn after the projectiles (`draw_weather`).
    wx_draws: Vec<BgDraw>,
    /// How free of hills and clouds the points about the sun were in the last draw ([`crate::sun::points`]).
    pub sun_free: [f32; 64],
}

impl Background {
    /// The layer when `TRS_BG=1`, else `None`.
    pub fn from_env() -> Option<Self> {
        if !crate::switches::layer_on("TRS_BG", &["1"]) {
            return None;
        }
        let (sizes, missing) = load_sheet_sizes();
        let (uw, _) = load_sizes(UNDERWORLD_FILES, UNDERWORLD_SHEETS);
        eprintln!("[client] background on (TRS_BG=1): {} sheet sizes, {missing} missing; the sprite draws are on (7f3, 7f4a)", sizes.width.len());
        let mut bg = Self::new(sizes, BgInputs::default()).with_missing(missing).with_underworld(uw);
        bg.sky_sizes = load_sky_sizes();
        bg.amb = Some(AmbClient::new());
        Some(bg)
    }

    fn with_underworld(mut self, uw: SheetSizes) -> Self {
        self.uw_sizes = uw.width.iter().zip(uw.height.iter()).map(|(w, h)| (*w, *h)).collect();
        self
    }

    pub fn new(sizes: SheetSizes, inputs: BgInputs) -> Self {
        Self {
            state: BgState::default(),
            geo: SurfaceGeo::default(),
            inputs,
            sizes,
            missing_sheets: 0,
            rand: UnifiedRandom::new(RAND_SEED),
            sky: SkyRun::for_world(STAR_SEED, CLOUD_SEED),
            amb: None,
            sky_sizes: SkySizes::default(),
            sky_draws: SkyDraws::default(),
            sky_gradient: Vec::new(),
            cloud_draws: Vec::new(),
            cloud_uniform: None,
            view: (0.0, 0.0),
            misc: Vec::new(),
            accumulator: 0.0,
            lock_step: false,
            ticks: 0,
            preferred_style: 0,
            draws: Vec::new(),
            surface_unported: 0,
            uw_sizes: vec![(1, 1); UNDERWORLD_SHEETS],
            magma_frame: 0,
            sky_end: 0,
            hideable: (0..0, None),
            black: None,
            magma_counter: 0,
            wx: WxState::new(WX_SEED),
            wx_draws: Vec::new(),
            sun_free: [1.0; 64],
        }
    }

    /// Takes the world's background rows (7f2, [`BgInputs::from_world`]) and starts the forest animation from the world's
    /// sheets (vanilla's `setBG` sets `treeMntBGSet1..4` when the world loads). Returns false, and keeps the stand-ins,
    /// when the file has no `setBG` bytes.
    pub fn set_world(&mut self, w: &World) -> bool {
        let Some(ids) = world_ids(w) else {
            return false;
        };
        self.inputs = BgInputs::from_world(w, &ids);
        self.state.tree_mnt_bg_set = ids.tree_mnt_bg_set;
        true
    }

    /// The layer behind the title screen, with the pictures' sizes of this one and clouds and stars of its own.
    pub fn for_menu(&self, rng: &mut UnifiedRandom) -> Self {
        let mut b = Self::new(self.sizes.clone(), BgInputs { game_menu: true, ..BgInputs::default() });
        (b.uw_sizes, b.sky_sizes) = (self.uw_sizes.clone(), self.sky_sizes.clone());
        b.sky = SkyRun::for_world(rng.next() as u64, rng.next());
        (b.state.alpha_front_layer[0], b.state.alpha_far_back_layer[0]) = (1.0, 1.0);
        b
    }

    /// The world is left: its sky and hills stay behind the title screen.
    pub fn leave_world(&mut self) {
        let i = &mut self.inputs;
        (i.scene, i.game_menu, i.map_fullscreen) = (BgInputs::default().scene, true, false);
        (i.shimmer_alpha, i.graveyard_visual_intensity, i.player_velocity_x) = (0.0, 0.0, 0.0);
        self.amb = None;
    }

    /// `WorldGen.setBG`'s results.
    pub fn set_ids(&mut self, ids: &WorldBgIds) {
        let i = &mut self.inputs;
        (i.jungle_bg, i.hallow_bg, i.tree_bg) = (ids.jungle_style, ids.hallow_style, ids.tree_bg);
        (i.desert, i.ids) = (ids.desert_sets(), ids.surface_ids());
        self.state.tree_mnt_bg_set = ids.tree_mnt_bg_set;
    }

    #[cfg(test)]
    pub fn for_test_sun(&mut self, size: i32) {
        self.sky_sizes.sun = (size, size);
    }

    pub fn sky(&mut self) -> &mut SkyRun {
        &mut self.sky
    }

    /// A game with others: what its server has let into the sky since the last call. `who` gives the middle of a player.
    pub fn sky_of_server(&mut self, new: impl Iterator<Item = crate::online::InSky>, who: impl Fn(u8) -> Option<[f32; 2]>) {
        let Some(a) = &mut self.amb else { return };
        let come = new.filter_map(|s| Some((who(s.player)?, *KINDS.get(s.what as usize)?, s.seed)));
        a.told.get_or_insert_default().extend(come);
    }
    pub fn set_events(&mut self, e: SkyEvents) {
        if let Some(a) = &mut self.amb {
            a.events = e;
        }
    }

    /// `SkyManager.ProcessTileColor` for black and for white: every sky mixes the colour with one of its own, so these two give all.
    pub fn tile_tint(&self) -> Option<[[u8; 4]; 2]> {
        self.amb.as_ref().map(|a| [[0, 0, 0, 255], [255; 4]].map(|c| a.reg.process_tile_color(c)))
    }

    /// A world of one's own again.
    pub fn own_sky(&mut self) {
        if let Some(a) = &mut self.amb {
            a.told = None;
        }
    }

    /// Feeds the held snapshot into the inputs (plan 69, 7f2; the held dump of `TRS_SNAPSHOT_DUMP`, see [`BgInputs::feed_snapshot`]).
    pub fn feed_snapshot(&mut self, snap: &Snapshot, local: u8) {
        self.inputs.feed_snapshot(snap, local);
    }

    /// The cloud misc draws of the last [`Self::draw`] (taken: each draw is handed to the renderer once).
    pub fn take_misc(&mut self) -> Vec<BgMisc> {
        std::mem::take(&mut self.misc)
    }

    fn with_missing(mut self, missing: usize) -> Self {
        self.missing_sheets = missing;
        self
    }

    /// Runs the ticks due for `elapsed` at 60 a second, as [`Self::tick`] does one at a time. Returns the ticks run.
    pub fn advance(&mut self, v: &WorldView, px: (u32, u32), elapsed: Duration) -> u32 {
        if self.lock_step {
            self.tick(v, px);
            return 1;
        }
        self.accumulator += elapsed.as_secs_f64();
        let due = ((self.accumulator * TICKS_PER_SECOND).floor() as u32).min(MAX_TICKS_PER_FRAME);
        self.accumulator -= f64::from(due) / TICKS_PER_SECOND;
        if self.accumulator > 1.0 {
            self.accumulator = 0.0;
        }
        for _ in 0..due {
            self.tick(v, px);
        }
        due
    }

    /// One client tick in vanilla's order, with the inputs read from the view now.
    pub fn tick(&mut self, v: &WorldView, px: (u32, u32)) -> i32 {
        // Lighting.GlobalBrightness at DrawBackground's start: the previous tick's final value (vanilla's static).
        let gb_prev = self.state.global_brightness;
        let tl = v.top_left(px);
        let screen = Screen { x: tl[0], y: tl[1], width: px.0 as i32, height: px.1 as i32 };
        let i = &self.inputs;
        let w = BgWorld {
            menu_day: i.game_menu.then_some(v.sky.day_time),
            world_surface: v.world.world_surface,
            rock_layer: v.world.rock_layer,
            max_tiles_y: v.world.height as i32,
            cave_back_x: i.cave_back_x,
            cave_back_style: i.cave_back_style,
            tree_x: i.tree_x,
            ice_back_style: i.ice_back_style,
            jungle_back_style: i.jungle_back_style,
            hell_back_style: i.hell_back_style,
            world_id: i.world_id,
            jungle_bg: i.jungle_bg,
            hallow_bg: i.hallow_bg,
            tree_bg: i.tree_bg,
            desert: i.desert,
            background_enabled: crate::look_settings::now().backgrounds,
        };
        let env = SurfaceEnv {
            horizon: horizon(v),
            screen_x: screen.x,
            screen_y: screen.y,
            screen_width: screen.width,
            screen_height: screen.height,
            world_surface: w.world_surface,
            max_tiles_y: w.max_tiles_y,
            atmo: v.sky.atmo,
            day_rate: i.day_rate,
            wind_speed_current: i.wind_speed_current,
            cloud_bg_active: i.cloud_bg_active,
            process_cloud_alpha: self.amb.as_ref().map_or(i.process_cloud_alpha, |a| a.reg.process_cloud_alpha()),
            cloud_alpha: v.sky.cloud_alpha,
            graveyard_visual_intensity: i.graveyard_visual_intensity,
            mouse_text_color: i.mouse_text_color,
            allow_sky_movement: i.allow_sky_movement,
            game_menu: i.game_menu,
            map_fullscreen: i.map_fullscreen,
            remix_world: i.remix_world,
            remix_world_gen: i.remix_world_gen,
            drunk_world_gen: i.drunk_world_gen,
            only_shimmer_ocean_worlds_generation: false,
            vampire_seed: false,
            not_the_bees_world: false,
            background_enabled: crate::look_settings::now().backgrounds,
            sizes: self.sizes.clone(),
            // Stand-ins (7f4a, see plan 69 "7f4a status"): GetBackgroundCounter is the client's tick count (vanilla's
            // GameUpdateCount); the change overlay's flash power is 0 (no BackgroundsCache in the client yet).
            background_counter: self.ticks as u32,
            holy_tile_count: i.scene.holy_tile_count,
            flash_power: [0.0; 13],
        };
        let layer_env = LayerEnv { cave_parallax: crate::look_settings::now().cave_parallax, draw_to_screen: i.draw_to_screen, off_screen_range: i.off_screen_range, camera_scaled_y: tl[1] };
        let scene = i.scene;
        let shimmer = i.shimmer_alpha;

        // ColorOfTheSkies: SetBackColor's colour from the view (7f4a; the atmosphere fade is not fed yet, see plan 69).
        self.state.color_of_the_skies = u32::from_le_bytes(v.sky_color);
        self.sky_gradient = sky_gradient(&self.sizes, screen.x, screen.y, px, v.world.world_surface, i.game_menu, v.sky_color);
        if f64::from(screen.y) < w.world_surface * 16.0 + 16.0 {
            let base = self.state.color_of_surface_backgrounds_base.to_le_bytes();
            bg_horizon::draw_horizon(&env.horizon, &env, &i.ids, &self.state.alpha_front_layer, base, &mut self.sky_gradient);
        }
        // Plan 69 (7f5): DoUpdate's stars and clouds (the surface gate), DrawBG's cloud reset, and the sky's draws (the
        // stars, then the sun and moon) for this tick.
        let alpha4 = self.state.alpha_front_layer[4];
        let sky_in = sky_in(&self.inputs, v, tl, px);
        self.sky.update(&sky_in, alpha4, &self.sky_sizes);
        self.sky.begin_draw_bg(&sky_in, alpha4, &self.sky_sizes);
        self.sky_draws = self.sky.draw(&sky_in, &self.sky_sizes);
        // L3 part 5: the cloud pass's uniforms of this tick (the sun or moon position of the draw above, the visibilities of the
        // sky inputs, the cloud background's alpha).
        self.view = (px.0 as f32, px.1 as f32);
        self.cloud_uniform = cloud_uniform(&self.inputs, v, &self.sky.sky, self.geo.cloud_bg_alpha, [self.view.0, self.view.1]);
        bg_state::animate_backgrounds(&mut self.state);
        draw_bg_prelude(&self.state, &mut self.geo, &env);
        bg_state::draw_bg_state(&mut self.state, &w, &scene, &screen);
        self.draws.clear();
        // DrawBG: the surface draws first (DrawSurfaceBG), then DrawUnderworldBackground (its screen test is inside).
        self.cloud_draws.clear();
        // Plan 69 (7f7a, D2): the ambient sky (TRS_BG=1). The server's spawns (AmbienceServer), then this tick's sky update, then the
        // sky calls of the surface and the underworld: their markers draw into the list in vanilla's order.
        let (_, centre) = centre_player(tl, px);
        let amb_world = ambient_world(v, w.world_surface as f64, w.max_tiles_y, tl, px);
        let amb_sky = SkyWorld {
            players: amb_world.players.clone(),
            max_screen: [px.0 as f32, px.1 as f32],
            screen_width: px.0 as i32,
            screen_height: px.1 as i32,
            camera_center: centre,
            camera_unscaled: tl,
            day_time: amb_world.day_time,
            eclipse: amb_world.eclipse,
            raining: amb_world.raining,
            blood_moon: amb_world.blood_moon,
            world_surface: amb_world.world_surface,
            underworld_layer: amb_world.underworld_layer,
            game_menu: i.game_menu,
            background_enabled: env.background_enabled,
            remix_world: i.remix_world,
            day_rate: 1,
            atmo: v.sky.atmo,
            color_of_the_skies: v.sky_color,
            bg_alpha_front_layer: self.state.alpha_front_layer,
            max_tiles_x: v.world.width as i32,
            max_tiles_y: w.max_tiles_y,
            wind_speed_current: i.wind_speed_current,
            wind_for_visuals: v.env.wind_for_visuals,
            cloud_alpha: v.sky.cloud_alpha,
            global_time_wrapped_hourly: ((self.ticks as f64 / TICKS_PER_SECOND) % 3600.0) as f32,
            elapsed_seconds: 1.0 / TICKS_PER_SECOND,
            sandstorm_severity: self.amb.as_ref().map_or(0.0, |a| a.events.severity),
            lanterns_up: self.amb.as_ref().is_some_and(|a| a.events.lanterns),
            moon_lord_sky_intensity: self.amb.as_ref().and_then(|a| a.events.moon_lord).map(|d| {
                let k = ((d - 3000.0) / 3000.0).clamp(0.0, 1.0);
                1.0 - k * k * (3.0 - 2.0 * k)
            }),
            ..Default::default()
        };
        if let Some(a) = self.amb.as_mut() {
            for (name, on, from) in a.events.wanted(v.sky.day_time, i.graveyard_visual_intensity) {
                if on != a.reg.is_active(name) {
                    let _ = if on { a.reg.activate_with(name, &amb_sky, from) } else { a.reg.deactivate(name) };
                }
            }
            if let Some(p) = a.reg.get_as_mut::<PartySky>("Party") {
                p.opacity = (p.opacity + if a.events.festive { 0.01 } else { -0.01 }).clamp(0.0, 1.0);
            }
            if a.test && self.ticks % 90 == 0 {
                let kind = KINDS[(self.ticks / 90) as usize % KINDS.len()];
                let _ = spawn_on_registry(&mut a.reg, "Ambience", &amb_sky, 0, kind, self.ticks as i32);
            }
            for (center, kind, seed) in a.told.iter_mut().flat_map(std::mem::take) {
                let mut w = amb_sky.clone();
                w.players[0].center = center;
                let _ = spawn_on_registry(&mut a.reg, "Ambience", &w, 0, kind, seed);
            }
            let decided = match a.told {
                Some(_) => vec![],
                None => a.server.get_or_insert_with(|| AmbienceServer::new(&amb_world, &mut a.rand)).update(&amb_world, &mut a.rand),
            };
            for sp in decided {
                // A spawn the registry cannot run (its effects missing) is dropped, as the sky's own check drops it.
                let _ = spawn_on_registry(&mut a.reg, "Ambience", &amb_sky, sp.player, sp.ty, sp.seed);
            }
            a.reg.update(&amb_sky);
        }
        let mut amb_calls: Option<SkyCalls> = self.amb.as_mut().map(|a| SkyCalls { reg: &mut a.reg, w: &amb_sky });
        self.surface_unported = draw_surface_bg(&self.state, &mut self.geo, &env, &i.ids, &mut self.rand, &mut amb_calls, &mut self.draws, &self.sky.clouds, &mut self.cloud_draws);
        bg_state::draw_background_state(&mut self.state, &w, &scene, &screen, shimmer);
        // DrawBG calls DrawUnderworldBackground (its screen test is inside), before DrawBackground.
        let uw = UnderworldEnv {
            map_fullscreen: env.map_fullscreen,
            underworld_bg: UNDERWORLD_BG,
            sheets: self.uw_sizes.clone(),
            max_tiles_y: w.max_tiles_y,
            screen_x: tl[0],
            screen_y: tl[1],
            screen_width: px.0 as i32,
            screen_height: px.1 as i32,
            global_time_hourly: ((self.ticks as f64 / TICKS_PER_SECOND) % 3600.0) as f32,
            zoom: 1.0,
        };
        if env.background_enabled {
            bg_draw::draw_underworld_background(&uw, &mut amb_calls, &mut self.draws);
            // DrawSurfaceBG_DrawChangeOverlay(12) closes DrawUnderworldBackground (7f4b; flash 0 on the client until its flash exists).
            underworld_flash_overlay(&env, &mut self.draws);
        }
        self.black = Some(self.draws.len());
        self.draws.extend(black_fill(w.world_surface, w.max_tiles_y, &screen));
        // Lighting.GlobalBrightness during the layers: the first-line value (DrawBackground 53935-53936).
        let num4 = ((tl[1] - (w.world_surface as f32) * 16.0) / 300.0).clamp(0.0, 1.0);
        let gb = gb_prev * (1.0 - num4) + num4;
        let light = WorldLight { light: v.env.light.as_ref(), world: &v.world, game_menu: i.game_menu };
        let mut dc = Some(DrawCtx {
            out: &mut self.draws,
            light: &light,
            gb,
            gfx_quality: crate::look_settings::now().quality,
            magma_frame: self.magma_frame,
            shimmer,
            max_tiles_x: v.world.width as i32,
            remix_world: i.remix_world,
        });
        let layers_from = dc.as_ref().map_or(0, |d| d.out.len());
        // The title screen has no underground (`DrawBackground` is not reached there).
        if !i.game_menu {
            draw_background_layers(&self.state, &mut self.geo, &w, &screen, &layer_env, &self.sizes, shimmer, &mut dc);
        }
        // Without drawToScreen vanilla renders these layers into `backgroundTarget` at `screenPosition - offScreenRange`
        // (WorldSceneLayerTarget.UpdateContent), so every position above carries `+offScreenRange`, and DoDraw draws the target
        // back at `Position - screenPosition` (Main.cs 63580-63582; the parallax term is 0 for a target rendered this frame).
        // The client draws the layers straight to the screen: take the offset back off (2026-12-20: without this the
        // underground backgrounds sat 200 px right and down, and a torch-lit cave showed the unlit cells' black).
        if !layer_env.draw_to_screen {
            let o = layer_env.off_screen_range;
            for d in &mut self.draws[layers_from..] {
                d.dst = match d.dst {
                    Dst::Pos([x, y]) => Dst::Pos([x - o as f32, y - o as f32]),
                    Dst::Rect([x, y, w, h]) => Dst::Rect([x - o, y - o, w, h]),
                };
            }
        }
        // The weather of this tick (7f6): vanilla's DoUpdate spawns, then DrawRain's draws (its drops fall at draw time here).
        self.weather_tick(v, tl, px, &light, gb);
        self.ticks += 1;
        self.preferred_style = bg_state::get_preferred_bg_style(&self.state, &scene, &w, &screen);
        self.preferred_style
    }

    /// Where the sun or moon stood in the last sky, in pixels of the unscaled view, and the view's size.
    pub fn celestial(&self) -> ([f32; 2], [f32; 2]) {
        let view = [self.view.0.max(1.0), self.view.1.max(1.0)];
        (self.sky.sky.celestial_px, view)
    }

    /// `ShouldDrawSurfaceBackground`.
    pub fn surface_shown(&self) -> bool {
        !self.inputs.remix_world && !self.inputs.map_fullscreen
    }

    /// The style the background is on now (`BgStyle`, vanilla's `Main.bgStyle`).
    /// The frame's sprites (7f3): the last tick's draws, zoomed like the world's, appended to `out` before the world tiles.
    /// A sheet still loading is skipped. Advances the magma frame (vanilla's `magmaBGFrameCounter`).
    pub fn draw(&mut self, zoom: f32, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, out: &mut Vec<Sprite>) {
        // The sky's sprites first (vanilla's DoDraw draws the sky before DrawBG), then the surface and the layers. The
        // clouds (plan 69, 7g1 e) go in where the surface had drawn `after` draws: each pass is flushed between the layers.
        let base = out.len();
        let mut sprites = to_sprites(self.sky_gradient.iter().chain(self.sky_draws.stars.iter()).chain(self.sky_draws.sun.iter()), content, renderer, size_of);
        let behind = sprites.len();
        self.sky_end = base + behind;
        // The clouds are misc draws of the HorizonClouds pass (L3 part 5), placed after the sprites drawn before them.
        let uni = self.cloud_uniform;
        let view = self.view;
        let mut misc: Vec<BgMisc> = Vec::new();
        let sun = crate::sun::points(self.celestial().0);
        let (mut next, mut last) = (0, None);
        sprites.reserve(self.draws.len());
        let mut under = None;
        for (i, d) in self.draws.iter().enumerate() {
            if self.black == Some(i) && d.sheet == Sheet::BlackTile {
                if let Dst::Rect([_, y, _, h]) = d.dst {
                    under = Some((sprites.len(), [y as f32, (y + h) as f32]));
                }
            }
            while next < self.cloud_draws.len() && self.cloud_draws[next].after <= i {
                if let Some(u) = uni {
                    misc.extend(cloud_misc(&self.cloud_draws[next], content, renderer, size_of, &u, view, zoom, base + sprites.len()));
                }
                next += 1;
            }
            push_sprite(d, &mut last, content, renderer, size_of, &mut sprites);
            // The layers under the ground reach 200 pixels beyond the view: what is not seen is not drawn, but what may hide the sun is kept.
            let seen = |s: &Sprite| s.rot != 0.0 || s.origin != [0.0; 2] || crate::sun::touches(s, [0.0; 2], [view.0, view.1]) || crate::sun::touches(s, sun[0], sun[63]);
            if sprites.len() > behind && !sprites.last().is_some_and(seen) {
                sprites.pop();
            }
        }
        for c in &self.cloud_draws[next..] {
            if let Some(u) = uni {
                misc.extend(cloud_misc(c, content, renderer, size_of, &u, view, zoom, base + sprites.len()));
            }
        }
        self.misc = misc;
        self.hideable = (base..base + under.map_or(sprites.len(), |u| u.0), under.map(|u| u.1));
        // What hides the sun: the original counts the pixels drawn over the sky.
        self.sun_free = crate::sun::free(self.celestial().0, &sprites[behind..], &self.misc, content).map(|free| free * (1.0 - self.inputs.shimmer_alpha.clamp(0.0, 1.0)));
        // The shimmer's black over the background, with stars of its own (Main.cs 63552-63573; the original draws the water behind the walls
        // between the two).
        if self.inputs.shimmer_alpha > 0.0 {
            sprites.push(Sprite::solid(0.0, 0.0, self.view.0, self.view.1, [0.0, 0.0, 0.0, self.inputs.shimmer_alpha]));
            sprites.extend(to_sprites(self.sky_draws.shimmer.iter(), content, renderer, size_of));
        }
        out.extend(zoomed(sprites, zoom));
        self.magma_counter += 1;
        if self.magma_counter >= 8 {
            self.magma_counter = 0;
            self.magma_frame = (self.magma_frame + 1) % 3;
        }
    }

    /// The rain's sprites (7f6, `DrawRain`): drawn after the projectiles, before the gore and the dust (Main.cs 63647 and
    /// 58278 put `DrawRain` after the items). Zoomed like the world's.
    pub fn draw_weather(&mut self, zoom: f32, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, out: &mut Vec<Sprite>) {
        let sprites = to_sprites(self.wx_draws.iter(), content, renderer, size_of);
        out.extend(zoomed(sprites, zoom));
    }

    /// The weather of one client tick (7f6): `Rain.MakeRain` (when rain is allowed and the cloud alpha is positive),
    /// `Main.snowing`, `Sandstorm.EmitDust`, then `DrawRain`'s draws (the drops' update runs inside, as in vanilla).
    /// Stand-ins (see [`weather_env`]): the focus is always allowed, the sand and snow tile counts and the sandstorm are
    /// off until the scene scan and the sandstorm state are fed.
    fn weather_tick(&mut self, v: &WorldView, tl: [f32; 2], px: (u32, u32), light: &WorldLight, gb: f32) {
        self.wx_draws.clear();
        let Some(engine) = v.env.light.clone() else {
            return;
        };
        let mut env = weather_env(&self.inputs, v, tl, px);
        if let Some(e) = self.amb.as_ref().map(|a| &a.events) {
            (env.sandstorm_visuals, env.severity, env.desert_sand_tiles, env.sand_weights) = (e.sandstorm, e.severity, e.sand, e.sand_weights);
        }
        let mut nw = NativeWorld::new(&v.world, engine);
        if env.allow_rain && env.cloud_alpha > 0.0 {
            bg_weather::make_rain(&mut self.wx, &env, &nw);
        }
        bg_weather::snowing(&mut self.wx, &env, &mut nw);
        bg_weather::emit_dust(&mut self.wx, &env, &mut nw);
        bg_weather::draw_rain(&mut self.wx, &env, &mut nw, light, gb, &mut self.wx_draws);
    }

    pub fn style(&self) -> i32 {
        self.state.bg_style
    }

    pub fn report(&self) -> String {
        format!(
            "background: {} ticks, style {} (heading to {}), underground {}, sheets missing {} (stand-in 1x1)",
            self.ticks, self.state.bg_style, self.preferred_style, self.state.underground_background, self.missing_sheets
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_held_snapshot_feeds_the_day_rate_wind_clouds_and_the_local_zones() {
        use terraria_rs::sim::snapshot::{EntitySnap, Snapshot, WorldSnap, SNAP_PLAYER, SNAP_STATUS_ZONE_DESERT, SNAP_STATUS_ZONE_SNOW};
        let snap = Snapshot {
            world: WorldSnap { day_rate: 3, wind_speed: 0.25, cloud_bg_active: 1.5, ..WorldSnap::default() },
            entities: vec![
                EntitySnap { kind: SNAP_PLAYER, index: 1, status: SNAP_STATUS_ZONE_SNOW, ..EntitySnap::default() },
                EntitySnap { kind: SNAP_PLAYER, index: 0, status: SNAP_STATUS_ZONE_SNOW | SNAP_STATUS_ZONE_DESERT, ..EntitySnap::default() },
            ],
            ..Snapshot::default()
        };
        let mut i = BgInputs::default();
        assert_eq!(i.day_rate, 1, "no snapshot: vanilla's default day rate stays");
        i.feed_snapshot(&snap, 0);
        assert_eq!((i.day_rate, i.wind_speed_current, i.cloud_bg_active), (3, 0.25, 1.5));
        assert!(i.scene.zone_snow && i.scene.zone_desert && !i.scene.zone_jungle && !i.scene.zone_corrupt);
        assert!(!i.scene.zone_beach && !i.scene.zone_glowshroom, "the scene scan is still a stand-in");
    }

    use super::*;
    use trs_world::World;

    fn view() -> WorldView {
        WorldView::new(World::new(400, 300), 1)
    }

    fn layer() -> Background {
        Background::new(SheetSizes { width: vec![1; SHEET_SCAN], height: vec![1; SHEET_SCAN] }, BgInputs::default())
    }

    #[test]
    fn a_locked_layer_ticks_once_per_frame_whatever_the_frame_time() {
        let v = view();
        let mut b = layer();
        b.lock_step = true;
        for ms in [0u64, 3, 16, 17, 40, 1, 16] {
            assert_eq!(b.advance(&v, (800, 600), Duration::from_millis(ms)), 1);
        }
        assert_eq!(b.ticks, 7);
        // Unlocked, the wall clock decides: a 3 ms frame owes no tick yet.
        let mut u = layer();
        assert_eq!(u.advance(&v, (800, 600), Duration::from_millis(3)), 0);
    }

    #[test]
    fn the_sky_colour_is_the_same_on_every_frame_of_a_held_snapshot() {
        let mut v = view();
        let mut seen = Vec::new();
        for _ in 0..30 {
            // A frame between host ticks sees the same snapshot again: the feed is idempotent.
            v.set_sky_from_snapshot(53_857.0, true, 3, 0.0, false, false);
            seen.push(trs_world::light::sky::set_back_color(&v.sky));
        }
        assert!(seen.windows(2).all(|w| w[0].sky == w[1].sky && w[0].tile == w[1].tile));
    }

    #[test]
    fn the_flag_is_on_only_for_one() {
        assert!(enabled(Some("1")));
        assert!(!enabled(Some("0")));
        assert!(!enabled(Some("true")));
        assert!(!enabled(None));
    }

    #[test]
    fn flag_off_gives_no_layer() {
        // The test binary does not set TRS_BG, so the layer is off and nothing is read from the install.
        if std::env::var("TRS_BG").is_err() {
            assert!(Background::from_env().is_none());
        }
    }

    #[test]
    fn no_elapsed_time_runs_no_tick() {
        let v = view();
        let mut bg = layer();
        assert_eq!(bg.advance(&v, (800, 600), Duration::ZERO), 0);
        assert_eq!((bg.ticks, bg.state.clone(), bg.geo), (0, BgState::default(), SurfaceGeo::default()));
    }

    #[test]
    fn the_state_advances_with_the_ticks() {
        let v = view();
        let mut bg = layer();
        let frame = Duration::from_secs_f64(1.0 / 60.0);
        let mut ran = 0;
        for _ in 0..60 {
            ran += bg.advance(&v, (800, 600), frame);
        }
        assert!(ran >= 59, "a second of frames runs about 60 ticks, ran {ran}");
        assert_eq!(bg.ticks, u64::from(ran));
        // The state machine wrote its fields: the brightness and the surface geometry are no longer the defaults.
        assert_ne!(bg.state, BgState::default());
        assert_ne!(bg.geo, SurfaceGeo::default());
        assert!(bg.report().contains("ticks"));
    }

    #[test]
    fn the_same_input_gives_the_same_state() {
        let v = view();
        let (mut a, mut b) = (layer(), layer());
        for _ in 0..120 {
            a.tick(&v, (800, 600));
            b.tick(&v, (800, 600));
        }
        assert_eq!((a.state, a.geo, a.preferred_style), (b.state, b.geo, b.preferred_style));
    }
}

#[cfg(test)]
mod sky_gradient_tests {
    use super::*;

    #[test]
    fn the_events_choose_their_skies() {
        let on = |e: SkyEvents, day| e.wanted(day, 0.0).into_iter().filter(|w| w.1).map(|w| w.0).collect::<Vec<_>>();
        let none = SkyEvents { monolith: -1, ..Default::default() };
        assert!(on(none.clone(), false).is_empty());
        assert_eq!(on(SkyEvents { snow: true, ..none.clone() }, false), ["Aurora"]);
        assert_eq!(on(SkyEvents { snow: true, rain: true, ..none.clone() }, false), ["Blizzard"]);
        assert_eq!(on(SkyEvents { monolith: 3, moon_lord: Some(1.0), ..none.clone() }, true), ["MoonLord", "MonolithSolar"]);
        assert_eq!(on(SkyEvents { monolith: 3, pillars: [None, Some([1.0; 2]), None, None], ..none }, true), ["Nebula"]);
    }

    /// Visual follow-up, item 10, `DoDraw` (Main.cs 63412-63446) by hand for `Background_0` (48 x 1400): camera top at y 3262, world surface
    /// 300: `bgTopY = -3262 / (300 * 16 - 600) * 200 = -155.33`, cast to -155; the rectangle is `max(1018, 1400) = 1400` high, and as
    /// -155 + 1400 = 1245 is under the texture's 1400 the height grows by 155 to 1555 (vanilla stretches the gradient the same way).
    /// The tint is `ColorOfTheSkies` as given (white at noon): the pixel is texture times tint, so white leaves the texture's own colours.
    #[test]
    fn the_gradient_is_one_stretched_column_per_loop_in_the_skys_colour() {
        let sizes = SheetSizes { width: { let mut v = vec![1; 8]; v[0] = 48; v }, height: { let mut v = vec![1; 8]; v[0] = 1400; v } };
        let draws = sky_gradient(&sizes, 0.0, 3262.0, (1920, 1018), 300.0, false, [255; 4]);
        assert_eq!(draws.len() as i32, 1920 / 48 + 2);
        match draws[0].dst {
            Dst::Rect([_, y, w, h]) => assert_eq!((y, w, h), (-155, 48, 1555)),
            _ => panic!("the gradient is a destination rectangle"),
        }
        assert!(draws.iter().all(|d| d.color == [255; 4]));
        // Dusk colour: the draw carries the tint it was given.
        let dusk = sky_gradient(&sizes, 0.0, 3262.0, (1920, 1018), 300.0, false, [38, 36, 37, 255]);
        assert_eq!(dusk[0].color, [38, 36, 37, 255]);
        // Below the surface line (camera top at or under world_surface * 16 + 16) nothing is drawn.
        assert!(sky_gradient(&sizes, 0.0, 4817.0, (1920, 1018), 300.0, false, [255; 4]).is_empty());
    }
}
