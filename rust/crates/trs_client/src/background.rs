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
use trs_present::bg_layers::{draw_background_layers, DrawCtx, LayerEnv};
use trs_present::bg_state::{self, BgState, BgWorld, DesertSets, Scene, Screen};
use trs_present::bg_surface::{draw_bg_prelude, draw_surface_bg, underworld_flash_overlay, SheetSizes, SurfaceEnv, SurfaceGeo, SurfaceIds};
use trs_present::bg_world::WorldBgIds;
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
/// `Images/Background_<n>` runs to n = 343 in the install; the scan stops one past it.
const SHEET_SCAN: usize = 400;
/// The underworld sheets the layers read: `Images/Underworld_<n>.xnb`, n up to 13.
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
    pub map_fullscreen: bool,
    pub remix_world: bool,
    pub remix_world_gen: bool,
    pub drunk_world_gen: bool,
    /// `caveParallax`, `drawToScreen` and `offScreenRange` (the sweep's values; the client's live values come with 7f2).
    pub cave_parallax: f32,
    pub draw_to_screen: bool,
    pub off_screen_range: i32,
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
            process_cloud_alpha: 0.0,
            graveyard_visual_intensity: 0.0,
            mouse_text_color: 0,
            shimmer_alpha: 0.0,
            allow_sky_movement: true,
            game_menu: false,
            map_fullscreen: false,
            remix_world: false,
            remix_world_gen: false,
            drunk_world_gen: false,
            cave_parallax: 0.88,
            draw_to_screen: false,
            off_screen_range: 200,
        }
    }
}

/// Whether `TRS_BG` turns the layer on (only `1`).
pub fn enabled(value: Option<&str>) -> bool {
    value == Some("1")
}

/// The sheet sizes of `Images/Background_<n>.xnb` in the install, indexed by n. A missing sheet counts as 1 by 1 (so the
/// state code never divides by zero); the count of missing sheets is returned.
pub fn load_sheet_sizes() -> (SheetSizes, usize) {
    load_sizes("Images/Background_", SHEET_SCAN)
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
    fn wall_light_at(&self, x: i32, y: i32) -> bool {
        let wall = self.tile_at(x, y).map_or(0, |t| u32::from(t.wall));
        WALL_LIGHT.has(wall)
    }
}

/// The background layer: the state machine, its geometry and its clock. Held by the client, ticked per client tick.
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
    accumulator: f64,
    /// Ticks run so far.
    pub ticks: u64,
    /// `GetPreferredBGStyleForPlayer` at the end of the last tick: the style the background is heading to.
    pub preferred_style: i32,
    /// The last tick's sprite draws (7f4a): the surface draws, then the underworld layers, then the DrawBackground layers.
    pub draws: Vec<BgDraw>,
    /// The last tick's `draw_surface_bg` mask of biome layers not ported yet. Since 7f4b every surface style draws, so
    /// this is 0 (the sky calls and the cloud sprites, 7f5 and 7f7, are not in the surface draw).
    pub surface_unported: u32,
    /// `Images/Underworld_<n>` sizes, by n (`SheetSizes` of the underworld sheets).
    uw_sizes: Vec<(i32, i32)>,
    /// `magmaBGFrame` and its counter: advanced once per drawn frame (vanilla's `Draw`, 8 frames a step, 3 steps).
    magma_frame: i32,
    magma_counter: i32,
}

impl Background {
    /// The layer when `TRS_BG=1`, else `None`.
    pub fn from_env() -> Option<Self> {
        if !enabled(std::env::var("TRS_BG").ok().as_deref()) {
            return None;
        }
        let (sizes, missing) = load_sheet_sizes();
        let (uw, _) = load_sizes("Images/Underworld_", UNDERWORLD_SHEETS);
        eprintln!("[client] background on (TRS_BG=1): {} sheet sizes, {missing} missing; the sprite draws are on (7f3, 7f4a)", sizes.width.len());
        Some(Self::new(sizes, BgInputs::default()).with_missing(missing).with_underworld(uw))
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
            accumulator: 0.0,
            ticks: 0,
            preferred_style: 0,
            draws: Vec::new(),
            surface_unported: 0,
            uw_sizes: vec![(1, 1); UNDERWORLD_SHEETS],
            magma_frame: 0,
            magma_counter: 0,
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

    /// Feeds the held snapshot into the inputs (plan 69, 7f2; the held dump of `TRS_SNAPSHOT_DUMP`, see [`BgInputs::feed_snapshot`]).
    pub fn feed_snapshot(&mut self, snap: &Snapshot, local: u8) {
        self.inputs.feed_snapshot(snap, local);
    }

    fn with_missing(mut self, missing: usize) -> Self {
        self.missing_sheets = missing;
        self
    }

    /// Runs the ticks due for `elapsed` at 60 a second, as [`Self::tick`] does one at a time. Returns the ticks run.
    pub fn advance(&mut self, v: &WorldView, px: (u32, u32), elapsed: Duration) -> u32 {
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
            background_enabled: true,
        };
        let env = SurfaceEnv {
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
            process_cloud_alpha: i.process_cloud_alpha,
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
            background_enabled: true,
            sizes: self.sizes.clone(),
            // Stand-ins (7f4a, see plan 69 "7f4a status"): GetBackgroundCounter is the client's tick count (vanilla's
            // GameUpdateCount); the change overlay's flash power is 0 (no BackgroundsCache in the client yet).
            background_counter: self.ticks as u32,
            holy_tile_count: i.scene.holy_tile_count,
            flash_power: [0.0; 13],
        };
        let layer_env = LayerEnv { cave_parallax: i.cave_parallax, draw_to_screen: i.draw_to_screen, off_screen_range: i.off_screen_range, camera_scaled_y: tl[1] };
        let scene = i.scene;
        let shimmer = i.shimmer_alpha;

        // ColorOfTheSkies: SetBackColor's colour from the view (7f4a; the atmosphere fade is not fed yet, see plan 69).
        self.state.color_of_the_skies = u32::from_le_bytes(v.sky_color);
        bg_state::animate_backgrounds(&mut self.state);
        draw_bg_prelude(&self.state, &mut self.geo, &env);
        bg_state::draw_bg_state(&mut self.state, &w, &scene, &screen);
        self.draws.clear();
        // DrawBG: the surface draws first (DrawSurfaceBG), then DrawUnderworldBackground (its screen test is inside).
        self.surface_unported = draw_surface_bg(&self.state, &mut self.geo, &env, &i.ids, &mut self.rand, &mut self.draws);
        bg_state::draw_background_state(&mut self.state, &w, &scene, &screen, shimmer);
        // DrawBG calls DrawUnderworldBackground (its screen test is inside), before DrawBackground.
        let uw = UnderworldEnv {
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
        bg_draw::draw_underworld_background(&uw, &mut self.draws);
        // DrawSurfaceBG_DrawChangeOverlay(12) closes DrawUnderworldBackground (7f4b; flash 0 on the client until its flash exists).
        underworld_flash_overlay(&env, &mut self.draws);
        // Lighting.GlobalBrightness during the layers: the first-line value (DrawBackground 53935-53936).
        let num4 = ((tl[1] - (w.world_surface as f32) * 16.0) / 300.0).clamp(0.0, 1.0);
        let gb = gb_prev * (1.0 - num4) + num4;
        let light = WorldLight { light: v.env.light.as_ref(), world: &v.world, game_menu: i.game_menu };
        let mut dc = Some(DrawCtx {
            out: &mut self.draws,
            light: &light,
            gb,
            gfx_quality: 1.0,
            magma_frame: self.magma_frame,
            shimmer,
            max_tiles_x: v.world.width as i32,
            remix_world: i.remix_world,
        });
        draw_background_layers(&self.state, &mut self.geo, &w, &screen, &layer_env, &self.sizes, shimmer, &mut dc);
        self.ticks += 1;
        self.preferred_style = bg_state::get_preferred_bg_style(&self.state, &scene, &w, &screen);
        self.preferred_style
    }

    /// The style the background is on now (`BgStyle`, vanilla's `Main.bgStyle`).
    /// The frame's sprites (7f3): the last tick's draws, zoomed like the world's, appended to `out` before the world tiles.
    /// A sheet still loading is skipped. Advances the magma frame (vanilla's `magmaBGFrameCounter`).
    pub fn draw(&mut self, zoom: f32, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, out: &mut Vec<Sprite>) {
        let mut sprites = Vec::with_capacity(self.draws.len());
        for d in &self.draws {
            let key = match d.sheet {
                Sheet::Background(i) => format!("Images/Background_{i}"),
                Sheet::Underworld(i) => format!("Images/Underworld_{i}"),
                Sheet::BlackTile => "Images/BlackTile".to_string(),
                Sheet::MagicPixel => "Images/MagicPixel".to_string(),
            };
            // `Images/BlackTile` is vanilla's plain tile, not an install asset: the white texture under its tint stands in.
            let texture = match d.sheet {
                // The magic pixel is vanilla's 1x1 white texture (the fill's colour is the tint).
                Sheet::BlackTile | Sheet::MagicPixel => TextureId::WHITE,
                _ => match content.texture(&key, renderer) {
                    Some(t) => t,
                    None => continue,
                },
            };
            let Some((tw, th)) = size_of(texture) else { continue };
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
                flip_x: false,
                flip_y: false,
                blend: Blend::Alpha,
            });
        }
        out.extend(zoomed(sprites, zoom));
        self.magma_counter += 1;
        if self.magma_counter >= 8 {
            self.magma_counter = 0;
            self.magma_frame = (self.magma_frame + 1) % 3;
        }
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
