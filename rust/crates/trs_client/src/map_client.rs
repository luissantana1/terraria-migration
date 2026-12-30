//! Plan 72, 10a.9a: the minimap and the full map of the native client (vanilla `DrawMinimap`, Main.cs 56433-57260;
//! `DrawInterface_16_MapOrMinimap`, Main.cs 46767-46795; `MapHelper`; `MapRenderer`).
//!
//! Client-kept (plan 70 decisions 117-125, not in the snapshot): the discovered-map copy (`WorldMap`), its render cache
//! (`MapRenderer`), the minimap's scale and alpha, the fullscreen flag and the UI states of the map layers.
//!
//! Not wired yet (named in the plan, 10a.9a status): the texture upload of the render cache (`trs_render` has no in-place
//! texture update), the reveal feed (the lighting pass's `Map.Update`), the scene zones, snow, biome counts, cactus and
//! mushroom tests (`SceneMetrics` is not kept per frame), the player icons' hostile, team, dead, ghost and name fields (not
//! in the v60 player rows), the golf ball icon's name, the pylon overlay and the head textures. Until the texture exists the
//! layer draws nothing (`map_ready` is false), as vanilla draws nothing before `mapReady`.

use std::sync::atomic::{AtomicU32, Ordering};

use terraria_rs::sim::snapshot::{UiPylon, UiSection};
use trs_render::{Renderer, RenderError, TextureData, TextureId};
use trs_world::light::LightView;
use trs_world::map_colour::MapRect;
use trs_ui::draw::{Assets, Tex};
use trs_ui::map_full::{draw_full_map, FullData, FullMapIn};
use trs_ui::map_layers::{MapIconOverlay, MapLayer};
use trs_ui::map_pylons::{PylonIcon, PylonOut, PylonsIn};
use trs_ui::map_view::{draw_map_view, MapViewIn, MapViewOut};
use trs_ui::minimap::MAP_PIECE_SLOTS;
use trs_ui::minimap::MapPieces;
use trs_ui::map_icons::{BossIcon, NpcIcon, TownHead};
use trs_ui::map_layers::PingState;
use trs_ui::map_revenge::RevengeIcon;
use trs_ui::map_view::MapViewState;
use trs_ui::map_full::FullMapState;
use trs_ui::minimap_frame::MinimapButtonState;
use trs_render::ui::{UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};
use trs_ui::layer_driver::ui_matrix;
use trs_ui::map_icons::{HeadContext, MapHeadTex, MapHeads, MiscIcons, PlayerIcon};
use trs_ui::minimap::{draw_map_layer, MinimapLayerIn, MinimapLayerOut};
use trs_world::map_colour::{capture_scene_state, BiomeInfluence, Cactus, MapEnv, MapTables, SceneCapture, SceneZones, WorldLayers};
use trs_world::map_render::{MapRenderer, MAX_MAP_UPDATES};
use trs_world::map_world::WorldMap;
use trs_world::World;
use trs_lang::map_legend::{self, MapLegend};

/// `Main.mapMinimapDefaultScale` (Main.cs 906).
pub const MAP_MINIMAP_DEFAULT_SCALE: f32 = 1.05;
/// `Main.mapMinimapAlpha` at its start (Main.cs 910).
pub const MAP_MINIMAP_DEFAULT_ALPHA: f32 = 1.0;
/// `Main.mapStyle` at its start (Main.cs 892): 1, the minimap.
pub const MAP_STYLE_START: i32 = 1;
/// `Main.mapOverlayScale` at its start (Main.cs 912).
pub const MAP_OVERLAY_SCALE_START: f32 = 2.5;
/// `Main.mapOverlayAlpha` at its start (Main.cs 914).
pub const MAP_OVERLAY_ALPHA_START: f32 = 0.35;
/// `SpriteEffects.FlipHorizontally` (XNA: 1, the bit of the raw value that `GetBossHeadSpriteEffects` returns).
pub const SPRITE_EFFECT_FLIP_HORIZONTALLY: u8 = 1;

/// The reveal feed of one frame (plan 72, 10a.9 item 1; the visual follow-up's item 11): the view's lit area goes to the discovered
/// map. Run after `WorldView::update_light` in both light modes. Returns the tiles that changed (0 when the view has no light yet).
pub fn feed_reveal(mc: &mut MapClient, v: &crate::world_view::WorldView, tile_center: (i32, i32)) -> usize {
    match v.env.light.as_ref() {
        Some(view) => mc.store.reveal(&v.world, view, tile_center, mc.map_enabled, crate::look_settings::now().light),
        None => 0,
    }
}

/// `Main.UnderworldLayer` (Main.cs 2886): `maxTilesY - 200`.
pub fn underworld_layer(max_tiles_y: i32) -> i32 {
    max_tiles_y - 200
}

/// The `MapEnv` of the client's copy. The world layers come from the native world; the scene zones, snow, biome counts,
/// cactus and mushroom tests answer the empty value until `SceneMetrics` is kept per frame (owed, see the module doc).
pub struct ClientMapEnv<'a> {
    pub tables: &'a MapTables,
    pub world: &'a World,
    /// `Main.SceneMetrics.TileCenter` and the snow tile count (owed: zero until the scene scan is kept).
    pub tile_center: (i32, i32),
    pub snow_tile_count: i32,
}

impl MapEnv for ClientMapEnv<'_> {
    fn tables(&self) -> &MapTables {
        self.tables
    }

    fn layers(&self) -> WorldLayers {
        let max_y = self.world.height as i32;
        WorldLayers {
            max_tiles_x: self.world.width as i32,
            world_surface: self.world.world_surface,
            rock_layer: self.world.rock_layer,
            underworld_layer: underworld_layer(max_y),
            // Remix, generating and beach distance are not kept on the client yet (owed).
            remix_world: false,
            generating_world: false,
            beach_distance: 0,
            show_unbreakable_wall: false,
        }
    }

    fn zones(&self) -> SceneZones {
        SceneZones::default()
    }

    fn scene(&self) -> SceneCapture {
        capture_scene_state(self.tile_center, self.snow_tile_count)
    }

    fn map_type(&self, _x: i32, _y: i32) -> u16 {
        // The snow scan reads the copy's types; the answer is 0 (no snow) until the scene scan is kept (owed).
        0
    }

    fn is_mushroom_tree(&self, _x: i32, _y: i32) -> bool {
        false
    }

    fn cactus_type(&self, _x: i32, _y: i32, _frame_x: i32, _frame_y: i32) -> Cactus {
        Cactus::default()
    }

    fn biome_influence(&self, _start_x: i32, _end_x: i32, _start_y: i32, _end_y: i32) -> BiomeInfluence {
        BiomeInfluence::default()
    }
}

/// The generation of each store (a process counter): the asset names of a store's pieces carry it, so a new world's pieces are
/// new names in the UI set (the set keeps the first texture of a name).
static MAP_GENERATION: AtomicU32 = AtomicU32::new(0);

/// The client's discovered map: the copy, its render cache and the colour tables (`Main.Map`, `Main.mapTexture`).
pub struct MapStore {
    pub copy: WorldMap,
    pub renderer: MapRenderer,
    pub tables: MapTables,
    /// Set once every piece is on the renderer (plan 72, 10a.9 item 1): the minimap draws its tiles from then on.
    pub texture_ready: bool,
    /// The store's generation (part of the piece names).
    pub generation: u32,
    /// The renderer's texture of each piece, row-major by row then column (`j * columns + i`); `None` until the first upload.
    pub piece_ids: Vec<Option<TextureId>>,
}

impl MapStore {
    /// `new WorldMap(maxTilesX, maxTilesY)` and the render cache of the same size; every tile empty.
    pub fn new(max_tiles_x: usize, max_tiles_y: usize) -> Self {
        let renderer = MapRenderer::new(max_tiles_x, max_tiles_y);
        let (cols, rows) = renderer.texture.piece_count();
        Self {
            copy: WorldMap::new(max_tiles_x, max_tiles_y),
            renderer,
            tables: MapTables::vanilla(),
            texture_ready: false,
            generation: MAP_GENERATION.fetch_add(1, Ordering::Relaxed),
            piece_ids: vec![None; cols * rows],
        }
    }

    /// The UI set's name of piece `(i, j)` of a store of `generation`.
    pub fn piece_name(generation: u32, i: usize, j: usize) -> String {
        format!("Map/Piece{generation}_{i}_{j}")
    }

    /// The reveal feed (plan 70 8f, `Map.Update` by the lighting, `LightingEngine` 255-270): the light of the view's lit area
    /// goes to the copy (`light_pass`, the scene is the whole world here), then the changed tiles of the area are drawn into the
    /// render cache (`MapRenderer.DrawToMap`). `tile_center` is `SceneMetrics.TileCenter` (the player's tile). Returns the tiles
    /// that changed in the copy.
    pub fn reveal(&mut self, world: &World, view: &LightView, tile_center: (i32, i32), enabled: bool, mode: trs_world::light::LightMode) -> usize {
        // `ExportToMiniMap` (LightingEngine.cs 254-258): the processed area less the scan padding (28 tiles each side, so the screen's
        // own tiles), cut to the world inset by 40 and to `MapHelper.sceneArea` = `Utils.CenteredRectangle(TileCenter, ZoneScanSize)`
        // (169 x 124). The reveal used the padded area and the whole world as the scene, which uncovered about twice the view.
        let (zw, zh) = trs_world::scene_metrics::ZONE_SCAN_SIZE;
        let scene = MapRect { x: tile_center.0 - zw / 2, y: tile_center.1 - zh / 2, w: zw, h: zh };
        let pad = mode.pad();
        let area = MapRect { x: view.area.x + pad, y: view.area.y + pad, w: view.area.w - 2 * pad, h: view.area.h - 2 * pad };
        let env = ClientMapEnv { tables: &self.tables, world, tile_center, snow_tile_count: 0 };
        let changed = self.copy.light_pass(&env, world, &|i, j| view.light(i, j), area, scene, mode);
        self.renderer.draw_to_map(&mut self.copy, &self.tables, area, enabled, MAX_MAP_UPDATES);
        changed
    }

    /// `Main.loadMap`: the whole picture from the copy (a map that was read from its file).
    pub fn redraw(&mut self) {
        use trs_world::map_render::{SECTION_H, SECTION_W};
        for x in 0..self.copy.width() as i32 / SECTION_W {
            for y in 0..self.copy.height() as i32 / SECTION_H {
                self.renderer.fill_section(&self.copy, &self.tables, x, y);
            }
        }
    }

    /// The piece's texture on the renderer, once uploaded.
    pub fn piece_id(&self, i: usize, j: usize) -> Option<TextureId> {
        let (cols, _) = self.renderer.texture.piece_count();
        self.piece_ids.get(j * cols + i).copied().flatten()
    }

    /// Uploads the pieces to the renderer: every piece the first time (added, its size as the texture is cut), then the dirty
    /// pieces in place (`update_texture`). Returns the pieces added this call as `(name, size, id)` for the caller to register in
    /// the UI set. `texture_ready` is set when every piece is on the renderer.
    pub fn upload(&mut self, renderer: &mut dyn Renderer) -> Result<Vec<(String, [u32; 2], TextureId)>, RenderError> {
        let (cols, rows) = self.renderer.texture.piece_count();
        let mut added = Vec::new();
        for j in 0..rows {
            for i in 0..cols {
                let idx = j * cols + i;
                match self.piece_ids[idx] {
                    None => {
                        let [_, _, w, h] = self.renderer.texture.piece_rect(i, j);
                        let data = TextureData { width: w as u32, height: h as u32, pad: 0, rgba: self.renderer.texture.copy_piece(i, j) };
                        let id = renderer.add_texture(data)?;
                        self.piece_ids[idx] = Some(id);
                        self.renderer.texture.take_piece_dirty(i, j);
                        added.push((Self::piece_name(self.generation, i, j), [w as u32, h as u32], id));
                    }
                    Some(id) => {
                        // Plan 72, 10a.11 follow-up 7e: a piece that did not change costs nothing (it was copied whole every frame
                        // before), and a changed one uploads only the bounding box of its changed texels.
                        let Some(region) = self.renderer.texture.take_piece_dirty_rect(i, j) else { continue };
                        let [rx, ry, rw, rh] = region;
                        let data = TextureData { width: rw as u32, height: rh as u32, pad: 0, rgba: self.renderer.texture.copy_region(i, j, region) };
                        if renderer.update_texture_region(id, rx as u32, ry as u32, data).is_err() {
                            let [_, _, w, h] = self.renderer.texture.piece_rect(i, j);
                            let whole = TextureData { width: w as u32, height: h as u32, pad: 0, rgba: self.renderer.texture.copy_piece(i, j) };
                            renderer.update_texture(id, whole)?;
                        }
                    }
                }
            }
        }
        self.texture_ready = self.piece_ids.iter().all(|p| p.is_some());
        Ok(added)
    }

    /// The env the copy's rules read, for one world and one tile centre.
    pub fn env<'a>(&'a self, world: &'a World, tile_center: (i32, i32)) -> ClientMapEnv<'a> {
        ClientMapEnv { tables: &self.tables, world, tile_center, snow_tile_count: 0 }
    }
}

/// The client-kept state of the map layers (the minimap, the pings, the fullscreen map).
pub struct MapClient {
    pub store: MapStore,
    /// `Main.netMode`: 1 in a game with others (the heads' borders, the pings).
    pub net_mode: i32,
    pub minimap_button: MinimapButtonState,
    pub ping: PingState,
    pub view: MapViewState,
    pub full: FullMapState,
    /// `Main.mapMinimapScale` and `Main.mapMinimapAlpha` (stored after the layer's clamp).
    pub minimap_scale: f32,
    pub minimap_alpha: f32,
    /// `Main.mapStyle` and `Main.mapEnabled`.
    pub map_style: i32,
    pub map_enabled: bool,
    /// `MinimapFrameManager`'s choice.
    pub frame: String,
    pub portal_texts: [String; 2],
    /// `Game.PlayerDeathTime` (the name and how long ago).
    pub death_format: String,
    /// Where each player died last and when (`Player.lastDeathTime`).
    pub deaths: std::collections::HashMap<usize, ([f32; 2], std::time::Instant)>,
    style_key_held: bool,
    /// `Main.mapOverlayScale` and `mapOverlayAlpha` (style 2; the starts are Main.cs 912 and 914; the clamp is stored after a draw).
    pub overlay_scale: f32,
    pub overlay_alpha: f32,
    /// The hover text of the last map draw (`MapFullOut::text`, `MinimapLayerOut::text`). Drawn by the caller's mouse text, which
    /// the native client does not run yet (owed, plan 72, 10a.9 item 1).
    pub hover_text: Option<String>,
    /// The map's heads (plan 72, 10a.9 leftovers round 4, item 2): the players' and the outlined town and boss heads.
    pub heads: crate::map_heads::MapHeadRenderer,
    /// The heads read the content root once it exists (set by the frame loop).
    pub heads_attached: bool,
}

impl MapClient {
    pub fn new(max_tiles_x: usize, max_tiles_y: usize) -> Self {
        Self {
            store: MapStore::new(max_tiles_x, max_tiles_y),
            net_mode: 0,
            minimap_button: MinimapButtonState::default(),
            ping: PingState::new(),
            view: MapViewState::default(),
            full: FullMapState::default(),
            minimap_scale: MAP_MINIMAP_DEFAULT_SCALE,
            minimap_alpha: MAP_MINIMAP_DEFAULT_ALPHA,
            map_style: MAP_STYLE_START,
            map_enabled: true,
            frame: "Default".into(),
            portal_texts: Default::default(),
            death_format: String::new(),
            deaths: Default::default(),
            style_key_held: false,
            overlay_scale: MAP_OVERLAY_SCALE_START,
            overlay_alpha: MAP_OVERLAY_ALPHA_START,
            hover_text: None,
            heads: crate::map_heads::MapHeadRenderer::default(),
            heads_attached: false,
        }
    }
}

impl MapClient {
    /// The map's keys of one tick (Player.cs 25095-25160). Returns the sounds.
    pub fn keys(&mut self, held: u32) -> Option<u16> {
        use terraria_rs::sim::input as i;
        let on = |bit: u32| held & bit != 0;
        let by = |more: f32, less: f32| if on(i::IN_MAP_ZOOM_IN) { more } else { 1.0 } * if on(i::IN_MAP_ZOOM_OUT) { less } else { 1.0 };
        let alpha = 0.015 * (on(i::IN_MAP_ALPHA_UP) as i32 - on(i::IN_MAP_ALPHA_DOWN) as i32) as f32;
        if self.view.fullscreen {
            self.view.fullscreen_scale *= by(1.05, 0.95);
            return None;
        }
        if self.map_style == 1 {
            self.minimap_scale *= by(1.025, 0.975);
            self.minimap_alpha += alpha;
        } else if self.map_style == 2 {
            self.overlay_scale *= by(1.05, 0.95);
            self.overlay_alpha += alpha;
        }
        let pressed = on(i::IN_MAP_STYLE) && !self.style_key_held;
        self.style_key_held = on(i::IN_MAP_STYLE);
        if pressed {
            self.map_style = (self.map_style + 1) % 3;
        }
        pressed.then_some(12)
    }
}

/// The NPC icons of the v58 map rows, by slot (`Main.DrawNPCMapIcons` reads `Main.npc`). A row with no head of either kind keeps
/// its entry (the icon is not drawn). `name_of` gives the full name and the given-or-type name for a slot (the hover text).
pub fn npc_icons(ui: &UiSection, name_of: &dyn Fn(usize) -> String) -> Vec<NpcIcon> {
    ui.map_npcs
        .iter()
        .enumerate()
        .map(|(slot, row)| {
            let town = (row.active && row.town_head >= 0).then(|| TownHead { head: row.town_head, flip: row.town_flip, position: row.town_position });
            let boss = (row.active && row.boss_head >= 0).then(|| BossIcon {
                head: row.boss_head,
                rotation: row.boss_rotation,
                flip: row.boss_effects & SPRITE_EFFECT_FLIP_HORIZONTALLY != 0,
                position: row.boss_position,
            });
            let name = name_of(slot);
            NpcIcon { active: row.active, town, boss, full_name: name.clone(), given_or_type_name: name }
        })
        .collect()
}

/// The revenge markers of the v58 record, in list order (`NPC.RevengeManager`).
pub fn revenge_icons(ui: &UiSection) -> Vec<RevengeIcon> {
    ui.revenge_markers.iter().map(|m| RevengeIcon { location: m.position, coins: m.coins }).collect()
}

/// The potion of return's two positions (`LocalPlayer.PotionOfReturnHomePosition`, `...OriginalUsePosition`) as the misc icons
/// take them: `(home, after use)`. The golf ball and the names are owed (see the module doc).
pub fn misc_positions(ui: &UiSection) -> (Option<[f32; 2]>, Option<[f32; 2]>) {
    (ui.map.potion_home, ui.map.potion_use)
}

/// The head textures of the map icons: none until the head sprites are fed to the client (owed, see the module doc). With no
/// textures the town, boss and player icons draw nothing.
pub struct NoHeads;

impl MapHeads for NoHeads {
    fn town_head(&self, _head: i32) -> Option<MapHeadTex> {
        None
    }
    fn boss_head(&self, _head: i32) -> Option<MapHeadTex> {
        None
    }
    fn player_head(&self, _player: usize, _border: [u8; 4]) -> Option<trs_ui::draw::Tex> {
        None
    }
}

/// The caller's per-frame values for layer 16 (the screen, the mouse, the world's view and the rows the icons read).
pub struct MinimapFrameIn<'a> {
    /// `PlayerInput.RealScreenWidth`, `RealScreenHeight`.
    pub real_screen: [i32; 2],
    pub screen: [i32; 2],
    /// `Main.screenPosition` (the view's top-left in world pixels).
    pub screen_position: [f32; 2],
    pub mouse: [f32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// The ticks of this frame: a held zoom button works 60 times a second, whatever the frame rate.
    pub ticks: u32,
    /// The clock in seconds, for the pings.
    pub now: f64,
    pub ui_scale: f32,
    pub max_tiles: [i32; 2],
    pub npcs: &'a [NpcIcon],
    pub revenge: &'a [RevengeIcon],
    pub home: Option<[f32; 2]>,
    pub after_use: Option<[f32; 2]>,
    /// One row per slot (`Main.player`): [`crate::map_heads::player_icons`].
    pub players: &'a [PlayerIcon],
}

/// Layer 16 (`DrawInterface_16_MapOrMinimap`) on the native client: builds the layer's inputs from the client-kept state and
/// the frame, opens and closes the batch, and stores the layer's out values (the clamped scale and alpha). The pylon click is
/// the caller's to send (kind 19). Draws nothing while the texture is not ready (`map_ready` false).
pub fn draw_minimap_layer(mc: &mut MapClient, batch: &mut UiBatch, assets: &Assets, f: &MinimapFrameIn) -> Result<MinimapLayerOut, UiError> {
    let hints = death_hints(mc, f.players);
    // The piece of column `i` and row `j` is the set's texture of its name (registered after the upload).
    let generation = mc.store.generation;
    let piece = move |i: i32, j: i32| -> Option<Tex> {
        if i < 0 || j < 0 {
            return None;
        }
        assets.find(&MapStore::piece_name(generation, i as usize, j as usize))
    };
    let frame_key = mc.frame.clone();
    let input = MinimapLayerIn {
        map_enabled: mc.map_enabled,
        map_ready: mc.store.texture_ready,
        map_style: mc.map_style,
        fullscreen: mc.view.fullscreen,
        map_scale: crate::look_settings::now().map_scale,
        screen: f.screen,
        real_screen: f.real_screen,
        screen_position: f.screen_position,
        max_tiles: f.max_tiles,
        mouse: [f.mouse[0] as i32, f.mouse[1] as i32],
        mouse_screen: f.mouse,
        map_minimap_scale: mc.minimap_scale,
        map_minimap_alpha: mc.minimap_alpha,
        // `RecommendedEquipmentAreaPushUp` without accessories (600; owed: the 610 + 30 case).
        push_up: 600,
        map: Some(&piece),
        // The frame name is the client's setting (owed: the default is not read yet).
        frame: &frame_key,
        control_torch: false,
        mouse_left: f.mouse_left && (f.ticks > 0 || f.mouse_left_release),
        mouse_left_release: f.mouse_left_release,
        ignore_mouse_interface: false,
        now: f.now,
        misc: MiscIcons { home: f.home, after_use: f.after_use, golf: None, local_height: 42, home_text: &mc.portal_texts[0], exit_text: &mc.portal_texts[1] },
        revenge: f.revenge,
    };
    let ctx = HeadContext { local: 0, net_mode: mc.net_mode, team_colors: &crate::map_heads::TEAM_COLOURS };
    let mut icons = MapIconOverlay::new().add_layer(MapLayer::Ping(&mut mc.ping));
    // The minimap is laid out as if it were full size, then the map scale makes it smaller.
    let size = if input.map_style == 1 { input.map_scale } else { 1.0 };
    batch.begin(Blend::Alpha, SpriteSampler::Point, Some(ui_matrix(f.ui_scale * size)))?;
    let out = draw_map_layer(batch, assets, &input, &mc.heads, &ctx, f.players, f.npcs, Some(&mut icons), &mut mc.minimap_button, &|slot| hints.get(&slot).cloned().unwrap_or_default());
    batch.end()?;
    let out = out?;
    mc.minimap_scale = out.map_minimap_scale;
    mc.minimap_alpha = out.map_minimap_alpha;
    Ok(out)
}

/// The caller's values of one frame of the full-map layers (plan 72, 10a.9 item 2): the screen, the mouse, the view's zoom and the
/// rows the icons read (the NPC icons, the revenge markers, the misc positions and the v58 pylon list).
pub struct FullFrameIn<'a> {
    /// `Main.ColorOfTheSkies`, the background's tint.
    pub sky_colour: [u8; 4],
    pub screen: [i32; 2],
    /// `Main.screenPosition`.
    pub screen_position: [f32; 2],
    /// `Main.mouseX`, `mouseY` (raw) and `Main.MouseScreen`.
    pub mouse: [f32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ui_scale: f32,
    /// `GameViewMatrix.RenderZoom.X`.
    pub render_zoom_x: f32,
    pub now: f64,
    pub npcs: &'a [NpcIcon],
    pub revenge: &'a [RevengeIcon],
    pub home: Option<[f32; 2]>,
    pub after_use: Option<[f32; 2]>,
    pub pylons: &'a [UiPylon],
    /// `Main.worldSurface` of the snapshot (the background's surface line; plan 72, 10a.9 item 5).
    pub world_surface: f64,
    /// The name of each pylon of `pylons`, in its order (`Lang.GetItemNameValue` of the pylon item, [`pylon_item_type`]); an
    /// empty name when the localization is not loaded.
    pub pylon_names: &'a [String],
    /// `player_wall` of the background (the player's centre tile's wall, [`player_wall`]); `None` draws no wall.
    pub player_wall: Option<u16>,
    /// The chest or dresser name of a map tile (the default names of the tile; a custom name is owed), `None` for none.
    pub chest_text: &'a dyn Fn(i32, i32) -> Option<String>,
    /// One row per slot ([`crate::map_heads::player_icons`]) and each slot's `Player.position.Y` ([`crate::map_heads::player_raw_y`]).
    pub players: &'a [PlayerIcon],
    pub raw_y: &'a [f32],
}

use terraria_rs::item::modded::VANILLA_PYLONS;
/// `TeleportPylonsSystem.IsPlayerNearAPylon` for one pylon (3 by 4 tiles from `tile` on): 60 tiles around the player, who is 20 by 42 large.
fn near_pylon(centre: [f32; 2], tile: [i32; 2]) -> bool {
    [(10.0, 3), (21.0, 4)].iter().enumerate().all(|(n, &(half, size))| {
        let (from, to) = (((centre[n] - half) / 16.0) as i32 - 60, ((centre[n] + half) / 16.0).ceil() as i32 - 1 + 60);
        tile[n] <= to && tile[n] + size > from
    })
}

/// `TETeleportationPylon.GetPylonItemTypeFromTileStyle(kind)`: the item of a pylon kind (style 1 to 10; of a mod's, its own; the others, 4876).
pub fn pylon_item_type(kind: u8) -> i32 {
    match kind {
        1 => 4875,
        2 => 4916,
        3 => 4917,
        4 => 4918,
        5 => 4919,
        6 => 4920,
        7 => 4921,
        8 => 4951,
        9 => 5652,
        10 => 5653,
        VANILLA_PYLONS.. => terraria_rs::item::modded::all().1.tiles.iter().find(|t| t.pylon == kind && t.item > 0).map_or(4876, |t| t.item),
        _ => 4876,
    }
}

/// Plan 72, 10a.9 follow-up item 5: `Main.DrawMap`'s hover text of a revealed tile (Main.cs 56956-57096, the fullscreen block). The
/// copy's light must be above 40 (`Map[x, y].Light > 40`); a chest or dresser type names the world tile (`chest_text`, the caller's
/// names: the default names of `default_chest_name`; a custom chest name is owed); any other type is `Lang.GetMapObjectName` of its
/// (tile, option) in the legend. `None` keeps the text empty (vanilla leaves `text` unset).
pub fn tile_hover_text(copy: &WorldMap, tables: &MapTables, legend: Option<&MapLegend>, chest_text: &dyn Fn(i32, i32) -> Option<String>, x: i32, y: i32) -> Option<String> {
    if !copy.in_bounds(x, y) {
        return None;
    }
    let t = copy.tile(x, y);
    if t.light <= 40 {
        return None;
    }
    let ty = i32::from(t.tile_type);
    if map_chest_type(tables, ty) {
        return chest_text(x, y).filter(|s| !s.is_empty());
    }
    let (tile, option) = map_type_tile_option(tables, ty)?;
    legend?.name(tile, option).filter(|s| !s.is_empty()).map(str::to_string)
}

/// The chest and dresser ranges of `Main.DrawMap` (Main.cs 56978-57016): the chest (21), the locked chest (441 with 21's options),
/// 467, 468 (with 467's options) and the dresser (88), each from `tileLookup` and `tileOptionCounts`.
fn map_chest_type(t: &MapTables, ty: i32) -> bool {
    let range = |tile: usize, count_of: usize| -> (i32, i32) {
        let base = t.tile_lookup[tile] as i32;
        (base, base + t.tile_option_counts[count_of])
    };
    let inside = |(lo, hi): (i32, i32)| ty >= lo && ty < hi;
    inside(range(21, 21)) || inside(range(441, 21)) || inside(range(467, 467)) || inside(range(468, 467)) || inside(range(88, 88))
}

/// `MapHelper`'s inverse of `TileToLookup`: the (tile, option) whose lookup id is `ty`, or `None` for an id no tile owns.
pub fn map_type_tile_option(t: &MapTables, ty: i32) -> Option<(i32, i32)> {
    (0..t.tile_option_counts.len()).find_map(|tile| {
        let base = i32::from(*t.tile_lookup.get(tile)?);
        let n = t.tile_option_counts[tile];
        (n > 0 && ty >= base && ty < base + n).then_some((tile as i32, ty - base))
    })
}

/// `Main.tile` at the player's centre (`(int)(Center / 16)`): the wall the map background reads. `None` outside the world.
pub fn player_wall(world: &World, p: &terraria_rs::sim::snapshot::PlayerSnap) -> Option<u16> {
    let x = (p.center[0] / 16.0) as i32;
    let y = (p.center[1] / 16.0) as i32;
    if x < 0 || y < 0 || x as usize >= world.width || y as usize >= world.height {
        return None;
    }
    Some(world.tile(x, y).wall)
}

/// The head textures of the client's assets: a town head is `Images/NPC_Head_{n}` (`TextureAssets.NpcHead`), a boss head
/// `Images/NPC_Head_Boss_{n}` (`TextureAssets.NpcHeadBoss`). The outlined variants and the player heads (the `MapHeadRenderer`
/// target, which needs the player's appearance drawn to a target) are owed: `None`, so they are not drawn.
pub struct AssetHeads<'a> {
    pub assets: &'a Assets,
}

impl MapHeads for AssetHeads<'_> {
    fn town_head(&self, head: i32) -> Option<MapHeadTex> {
        self.assets.find(&format!("Images/NPC_Head_{head}")).map(head_tex)
    }
    fn boss_head(&self, head: i32) -> Option<MapHeadTex> {
        self.assets.find(&format!("Images/NPC_Head_Boss_{head}")).map(head_tex)
    }
    fn player_head(&self, _player: usize, _border: [u8; 4]) -> Option<Tex> {
        None
    }
}

fn head_tex(t: Tex) -> MapHeadTex {
    MapHeadTex { raw_size: t.size, outlined: None }
}

/// What the full-map layers produced for the caller: the sounds in order (the caller queues them), the pylon click (kind 19 through
/// `senders::pylon_from_out`) and the hover text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FullLayerOut {
    pub sounds: Vec<u16>,
    pub pylon: PylonOut,
    pub text: Option<String>,
    /// A ping to send to the others (`Main.TriggerPing`), in tiles.
    pub ping: Option<[f32; 2]>,
    /// The coins of the enemy with stolen money under the pointer.
    pub money: Option<trs_ui::map_revenge::MoneyHover>,
}

/// `Lang.LocalizedDuration(time, false, false)` in English: the largest unit, one more once past it.
fn duration(seconds: u64) -> String {
    let (n, unit) = match seconds {
        s if s >= 86400 => (s / 86400 + (s > 86400) as u64, "day"),
        s if s >= 3600 => (s / 3600 + (s > 3600) as u64, "hour"),
        s if s >= 60 => (s / 60 + (s > 60) as u64, "minute"),
        s => (s, "second"),
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// The hint over a death marker, for each player that has one.
fn death_hints(mc: &mut MapClient, players: &[PlayerIcon]) -> std::collections::HashMap<usize, String> {
    let mut out = std::collections::HashMap::new();
    for (slot, p) in players.iter().enumerate().filter(|(_, p)| p.show_last_death) {
        let d = mc.deaths.entry(slot).or_insert((p.last_death, std::time::Instant::now()));
        if d.0 != p.last_death {
            *d = (p.last_death, std::time::Instant::now());
        }
        out.insert(slot, mc.death_format.replace("{0}", &p.name).replace("{1}", &duration(d.1.elapsed().as_secs())));
    }
    out
}

/// The pieces of the map as the layers take them (`MapPieces`): the copy's grid, each piece's texture from the UI set.
pub fn map_pieces(mc: &MapClient, assets: &Assets) -> MapPieces {
    let (cols, rows) = mc.store.renderer.texture.piece_count();
    let mut out = MapPieces { cols: cols as i32, rows: rows as i32, tex: [None; MAP_PIECE_SLOTS] };
    for j in 0..rows {
        for i in 0..cols {
            if j * cols + i < MAP_PIECE_SLOTS {
                out.tex[j * cols + i] = assets.find(&MapStore::piece_name(mc.store.generation, i, j));
            }
        }
    }
    out
}

/// The full map's layers on the native client: the fullscreen block (`MapViewState`, `draw_map_view`, when the map is open) then
/// `draw_full_map` (the overlay for style 2, the fullscreen icons). Layer 16 runs this when the map is open or the style is 2, and
/// the minimap otherwise (vanilla `DrawMap`, Main.cs 56433-57260). The pylon overlay is built from the v58 list and the copy's
/// revealed tiles; the NPC heads, the player heads, the tile names, the chest names and the death and teleport texts are owed.
pub fn draw_full_layer(mc: &mut MapClient, batch: &mut UiBatch, assets: &Assets, f: &FullFrameIn) -> Result<FullLayerOut, UiError> {
    let hints = death_hints(mc, f.players);
    let pieces = map_pieces(mc, assets);
    let max = [mc.store.copy.width() as i32, mc.store.copy.height() as i32];
    let world_surface = f.world_surface;
    let bg = trs_ui::map_background::BgIn {
        player_wall: f.player_wall,
        zones: trs_ui::map_background::BgZones::default(),
        max_tiles_x: max[0],
        max_tiles_y: max[1],
        world_surface,
        blood_moon: false,
        sky_colour: f.sky_colour,
    };
    let mouse_i = [f.mouse[0] as i32, f.mouse[1] as i32];
    let view_in = MapViewIn {
        enabled: mc.map_enabled,
        ready: mc.store.texture_ready,
        map_style: mc.map_style,
        map_overlay_scale: mc.overlay_scale,
        map_minimap_scale: mc.minimap_scale,
        screen_position: f.screen_position,
        screen_width: f.screen[0],
        screen_height: f.screen[1],
        max_tiles_x: max[0],
        max_tiles_y: max[1],
        map: Some(pieces),
        mouse: mouse_i,
        mouse_screen: f.mouse,
        mouse_left: f.mouse_left,
        mouse_left_release: f.mouse_left_release,
        ignore_mouse_interface: false,
        capture_using_map: false,
        time: f.now,
        background: bg,
    };
    let mut sounds = Vec::new();
    let mut view_out = MapViewOut::default();
    // The map's batch: unscaled, clamped points (Main.cs 63520-63523); each part draws into it.
    batch.begin(Blend::Alpha, SpriteSampler::Point, None)?;
    draw_map_view(batch, assets, &view_in, &mut mc.view, &mut view_out)?;
    sounds.extend(view_out.sounds.iter().copied());
    let ping = view_out.ping.and_then(|pos| trs_ui::map_layers::trigger_ping(&mut mc.ping, pos, f.now, mc.net_mode));

    // The pylon list: the copy's revealed tiles decide which pylons show (`IsRevealed`), the names are owed.
    let icons: Vec<PylonIcon> = f
        .pylons
        .iter()
        .enumerate()
        .map(|(i, p)| PylonIcon {
            tile: [p.x as i32, p.y as i32],
            kind: p.kind,
            revealed: mc.store.copy.is_revealed(p.x as i32, p.y as i32),
            name: f.pylon_names.get(i).map_or("", String::as_str),
        })
        .collect();
    let pylon_tile = (mc.view.pylon_tile != [-1, -1]).then(|| [mc.view.pylon_tile[0] as i32, mc.view.pylon_tile[1] as i32]);
    let near = f.players.first().is_some_and(|me| f.pylons.iter().any(|p| near_pylon(me.map_centre, [p.x as i32, p.y as i32])));
    let pylon_in = PylonsIn { pylons: &icons, near, map_fullscreen: mc.view.fullscreen, map_pylon_tile: pylon_tile, mouse_left: f.mouse_left, mouse_left_release: f.mouse_left_release };
    let mut overlay = MapIconOverlay::new().add_layer(MapLayer::Pylons(pylon_in)).add_layer(MapLayer::Ping(&mut mc.ping));

    // The tile light of the copy (`Map[x, y].Light`, the caller's closure; outside the world it is 0).
    let copy = &mc.store.copy;
    let light = |x: i32, y: i32| -> u8 {
        if copy.in_bounds(x, y) {
            copy.tile(x, y).light
        } else {
            0
        }
    };
    let legend = map_legend::built_in();
    let tile_text = |x: i32, y: i32| -> Option<String> { tile_hover_text(copy, &mc.store.tables, legend, f.chest_text, x, y) };
    let death_text_of = |slot: usize| -> String { hints.get(&slot).cloned().unwrap_or_default() };
    let no_teleport = |_name: &str| -> String { String::new() };
    let data = FullData {
        heads: &mc.heads,
        ctx: HeadContext { local: 0, net_mode: mc.net_mode, team_colors: &crate::map_heads::TEAM_COLOURS },
        players: f.players,
        raw_y: f.raw_y,
        npcs: f.npcs,
        light: &light,
        tile_text: &tile_text,
        death_text: &death_text_of,
        teleport_text: &no_teleport,
        misc: MiscIcons { home: f.home, after_use: f.after_use, golf: None, local_height: 42, home_text: &mc.portal_texts[0], exit_text: &mc.portal_texts[1] },
        revenge: f.revenge,
    };
    let full_in = FullMapIn {
        enabled: mc.map_enabled,
        ready: mc.store.texture_ready,
        map_style: mc.map_style,
        overlay_scale: mc.overlay_scale,
        overlay_alpha: mc.overlay_alpha,
        render_zoom_x: f.render_zoom_x,
        screen_position: f.screen_position,
        screen: f.screen,
        max_tiles: max,
        map: Some(pieces),
        mouse: mouse_i,
        mouse_screen: f.mouse,
        mouse_left: f.mouse_left,
        mouse_left_release: f.mouse_left_release,
        ui_scale: f.ui_scale,
        now: f.now,
        unity_potion: false,
        cancel_worm_hole: false,
        show_frame_rate: crate::look_settings::now().show_fps,
        world_gen_debug: false,
        game_menu: false,
        in_game_ui_visible: false,
    };
    // The map itself is sharp, what lies on it is smoothed (Main.cs 56784).
    batch.set_sampler(SpriteSampler::Linear)?;
    let out = draw_full_map(batch, assets, &full_in, &data, &mut mc.view, &mut mc.full, Some(&mut overlay))?;
    batch.end()?;
    if let Some(v) = out.overlay_scale {
        mc.overlay_scale = v;
    }
    if let Some(v) = out.overlay_alpha {
        mc.overlay_alpha = v;
    }
    sounds.extend(out.sounds.iter().copied());
    mc.hover_text = out.text.clone();
    let pylon = if out.pylon.click.is_some() { out.pylon.clone() } else { overlay.pylons.clone() };
    Ok(FullLayerOut { sounds, pylon, text: out.text, ping, money: out.revenge_money })
}

#[cfg(test)]
mod piece_tests {
    use super::*;
    use trs_ui::draw::Assets;
    use trs_render::{DyeImageId, FrameStats, FrameStatus, MiscImageId, Scene};
    use trs_world::light::{LightView, Rect};

    /// A renderer that records the texture calls (the map upload's only interface; the rest is not used here).
    #[derive(Default)]
    struct Rec {
        added: Vec<(u32, u32, u32)>,
        updated: Vec<(u32, u32, u32)>,
        regions: Vec<(u32, u32, u32, u32, u32)>,
        update_bytes: u64,
        next: u32,
    }

    impl Renderer for Rec {
        fn resize(&mut self, _w: u32, _h: u32) {}
        fn render(&mut self, _scene: &Scene<'_>) -> Result<FrameStatus, RenderError> {
            Ok(FrameStatus::Skipped)
        }
        fn stats(&self) -> FrameStats {
            unimplemented!("not used by the map upload")
        }
        fn add_texture(&mut self, data: TextureData) -> Result<TextureId, RenderError> {
            self.next += 1;
            self.added.push((data.width, data.height, data.pad));
            Ok(TextureId(self.next))
        }
        fn texture_ready(&self, _id: TextureId) -> bool {
            true
        }
        fn update_texture(&mut self, id: TextureId, data: TextureData) -> Result<(), RenderError> {
            self.updated.push((id.0, data.width, data.height));
            self.update_bytes += data.rgba.len() as u64;
            Ok(())
        }
        fn update_texture_region(&mut self, id: TextureId, x: u32, y: u32, data: TextureData) -> Result<(), RenderError> {
            self.regions.push((id.0, x, y, data.width, data.height));
            self.update_bytes += data.rgba.len() as u64;
            Ok(())
        }
        fn add_dye_image(&mut self, _data: TextureData) -> Result<DyeImageId, RenderError> {
            unimplemented!("not used by the map upload")
        }
        fn add_misc_image(&mut self, _data: TextureData) -> Result<MiscImageId, RenderError> {
            unimplemented!("not used by the map upload")
        }
    }

    #[test]
    fn the_pieces_are_vanilla_sized_and_cut_at_the_edge() {
        // Vanilla MapRenderer.textureMaxWidth 2000 and textureMaxHeight 1800 (MapRenderer.cs 62-63); a 4200 by 1200 world is
        // three columns (2000, 2000, 200) and one row (1200).
        let mut s = MapStore::new(4200, 1200);
        let mut r = Rec::default();
        let added = s.upload(&mut r).unwrap();
        assert_eq!(added.len(), 3);
        assert_eq!(r.added, vec![(2000, 1200, 0), (2000, 1200, 0), (200, 1200, 0)]);
        assert!(s.texture_ready);
        assert_eq!(added[2].0, MapStore::piece_name(s.generation, 2, 0));
        assert!(s.piece_id(2, 0).is_some() && s.piece_id(3, 0).is_none());
    }

    /// Plan 72, 10a.11 follow-up 7e (the counter test): the user's windowed run uploaded 1,566 MB because a changed map piece went up whole
    /// (up to 14 MB) and every piece was copied each frame. Now an unchanged frame uploads 0 bytes and a change uploads its bounding box.
    #[test]
    fn only_the_changed_region_of_a_changed_piece_is_uploaded() {
        let mut s = MapStore::new(4200, 2400);
        let mut r = Rec::default();
        s.upload(&mut r).unwrap();
        assert!(r.updated.is_empty() && r.regions.is_empty(), "the first upload adds, it does not update");
        for _ in 0..5 {
            s.upload(&mut r).unwrap();
        }
        assert_eq!(r.update_bytes, 0, "unchanged frames upload nothing");
        // A texel in piece (1, 1): column 2000..4000, row 1800..2400, piece-local (100, 100).
        s.renderer.texture.blend(2100, 1900, [255, 0, 0, 255]);
        s.upload(&mut r).unwrap();
        assert_eq!(r.regions, vec![(s.piece_id(1, 1).unwrap().0, 100, 100, 1, 1)], "one texel, one 1 by 1 region");
        assert!(r.updated.is_empty());
        assert_eq!(r.update_bytes, 4);
        // Two texels far apart: their bounding box.
        s.renderer.texture.blend(2110, 1910, [0, 255, 0, 255]);
        s.renderer.texture.blend(2113, 1915, [0, 0, 255, 255]);
        s.upload(&mut r).unwrap();
        assert_eq!(r.regions[1], (s.piece_id(1, 1).unwrap().0, 110, 110, 4, 6));
        assert_eq!(r.update_bytes, 4 + 4 * 6 * 4);
        s.upload(&mut r).unwrap();
        assert_eq!(r.regions.len(), 2, "a change is uploaded once");
        // The region holds the texels.
        let px = s.renderer.texture.copy_region(1, 1, [110, 110, 4, 6]);
        assert_eq!(&px[0..4], &[0, 255, 0, 255]);
        assert_eq!(&px[(5 * 4 + 3) * 4..(5 * 4 + 3) * 4 + 4], &[0, 0, 255, 255]);
    }

    /// A renderer without region updates gets the whole piece (the fallback).
    #[test]
    fn a_renderer_without_region_updates_gets_the_whole_piece() {
        struct Whole(Rec);
        impl Renderer for Whole {
            fn resize(&mut self, w: u32, h: u32) { self.0.resize(w, h) }
            fn render(&mut self, s: &Scene<'_>) -> Result<FrameStatus, RenderError> { self.0.render(s) }
            fn stats(&self) -> FrameStats { unimplemented!() }
            fn add_texture(&mut self, d: TextureData) -> Result<TextureId, RenderError> { self.0.add_texture(d) }
            fn texture_ready(&self, id: TextureId) -> bool { self.0.texture_ready(id) }
            fn update_texture(&mut self, id: TextureId, d: TextureData) -> Result<(), RenderError> { self.0.update_texture(id, d) }
            fn add_dye_image(&mut self, _d: TextureData) -> Result<DyeImageId, RenderError> { unimplemented!() }
            fn add_misc_image(&mut self, _d: TextureData) -> Result<MiscImageId, RenderError> { unimplemented!() }
        }
        let mut s = MapStore::new(4200, 2400);
        let mut r = Whole(Rec::default());
        s.upload(&mut r).unwrap();
        s.renderer.texture.blend(2100, 1900, [255, 0, 0, 255]);
        s.upload(&mut r).unwrap();
        assert_eq!(r.0.updated, vec![(s.piece_id(1, 1).unwrap().0, 2000, 600)]);
    }

    #[test]
    fn the_piece_copy_holds_the_world_texels() {
        let mut s = MapStore::new(4200, 1200);
        s.renderer.texture.blend(2001, 3, [10, 20, 30, 255]);
        let p = s.renderer.texture.copy_piece(1, 0);
        // Row 3, column 1 of piece 1 (world column 2001): bytes (1 + 3 * 2000) * 4.
        let k = (3 * 2000 + 1) * 4;
        assert_eq!(&p[k..k + 4], &[10, 20, 30, 255]);
    }

    /// Item 11 of the visual follow-up (the black minimap): the CPU light path (the default) feeds the reveal. A view lit by `update_light`
    /// with no GPU blur reveals the tiles around the player in the discovered map, the render cache gets their colours (not black), and the
    /// upload sends the dirty region of the piece (not the whole piece, and not nothing).
    #[test]
    fn a_cpu_lit_view_reveals_the_map_and_uploads_the_dirty_region() {
        let mut w = World::new(400, 300);
        for x in 0..400 {
            for y in 150..300 {
                let t = w.tile_mut(x, y);
                t.set_active(true);
                t.tile_type = 0; // dirt
            }
        }
        w.world_surface = 150.0;
        w.rock_layer = 220.0;
        let mut v = crate::world_view::WorldView::new(w, 1);
        v.look_at_tile(200, 140);
        v.set_sky_from_snapshot(27000.0, true, 0, 0.0, false, false);
        v.update_light((960, 540), None);
        let mut mc = MapClient::new(400, 300);
        // Control: a view that was never lit (what the CPU path gave the reveal before the fix) reveals nothing.
        let unlit = crate::world_view::WorldView::new(World::new(400, 300), 1);
        assert_eq!(feed_reveal(&mut MapClient::new(400, 300), &unlit, (200, 140)), 0);
        let changed = feed_reveal(&mut mc, &v, (200, 140));
        assert!(changed > 0, "the lit view reached the reveal");
        // The render cache is filled a capped number of tiles a frame (`MAX_MAP_UPDATES`), as vanilla does: a few frames finish the area.
        for _ in 0..8 {
            feed_reveal(&mut mc, &v, (200, 140));
        }
        assert!(mc.store.copy.is_revealed(200, 145), "a tile next to the player is revealed");
        assert!(!mc.store.copy.is_revealed(5, 5), "a tile far outside the view is not");
        // The render cache holds a colour for the dirt tile (alpha 255, not black).
        let (cols, _) = mc.store.renderer.texture.piece_count();
        assert_eq!(cols, 1);
        let piece = mc.store.renderer.texture.copy_piece(0, 0);
        let k = (150 * 400 + 200) * 4;
        assert_eq!(piece[k + 3], 255, "the dirt tile's texel is opaque");
        assert!(piece[k] as u32 + piece[k + 1] as u32 + piece[k + 2] as u32 > 0, "and not black: {:?}", &piece[k..k + 4]);
        // First upload adds the piece (its dirt is then clean); a second reveal that changes tiles uploads a region smaller than the piece.
        let mut r = Rec::default();
        mc.store.upload(&mut r).unwrap();
        assert_eq!(r.added.len(), 1);
        // The light engine presents a new map every four frames (its cycle), so walk a few frames after the camera moves.
        v.look_at_tile(260, 140);
        for _ in 0..6 {
            v.update_light((960, 540), None);
            feed_reveal(&mut mc, &v, (260, 140));
        }
        mc.store.upload(&mut r).unwrap();
        assert_eq!(r.regions.len(), 1, "one changed piece, one region");
        assert!(r.update_bytes > 0 && r.update_bytes < 400 * 300 * 4, "the dirty region only: {} bytes", r.update_bytes);
    }

    #[test]
    fn a_lit_view_reveals_its_tiles() {
        // The reveal feed: light above 0 in the lit area goes to the copy (vanilla `Map.Update` by the lighting), and the
        // tiles outside the area stay unknown.
        let w = World::new(300, 300);
        let mut s = MapStore::new(300, 300);
        let view = LightView { area: Rect { x: 100, y: 100, w: 90, h: 90 }, colors: vec![[1.0, 1.0, 1.0]; 8100] };
        // ExportToMiniMap insets the processed area by 28 tiles, so a 90-tile area reveals its middle 34.
        let changed = s.reveal(&w, &view, (145, 145), true, trs_world::light::LightMode::Color);
        assert!(changed > 0, "lit tiles changed the copy");
        assert!(s.copy.is_revealed(145, 145), "a lit tile is revealed");
        assert!(!s.copy.is_revealed(10, 10), "an unlit tile outside the area is not");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::snapshot::{UiMapNpc, UiRevengeMarker};

    fn world(w: usize, h: usize) -> World {
        World::new(w, h)
    }

    #[test]
    fn underworld_layer_is_max_tiles_y_minus_200() {
        // pristine Main.cs 2886: `public static int UnderworldLayer => maxTilesY - 200;`
        assert_eq!(underworld_layer(2400), 2200);
        assert_eq!(underworld_layer(1800), 1600);
    }

    #[test]
    fn client_env_layers_come_from_the_world() {
        let w = world(4200, 1200);
        let tables = MapTables::vanilla();
        let env = ClientMapEnv { tables: &tables, world: &w, tile_center: (100, 50), snow_tile_count: 0 };
        let l = env.layers();
        assert_eq!(l.max_tiles_x, 4200);
        assert_eq!(l.underworld_layer, 1000);
        assert_eq!(l.world_surface, w.world_surface);
        assert_eq!(l.rock_layer, w.rock_layer);
        assert!(!env.zones().corrupt && !env.zones().crimson && !env.zones().hallow);
    }

    #[test]
    fn map_store_copy_and_cache_have_the_world_size() {
        let s = MapStore::new(300, 200);
        assert_eq!((s.copy.width(), s.copy.height()), (300, 200));
        assert!(!s.texture_ready);
        assert!(!s.copy.is_revealed(10, 10));
    }

    #[test]
    fn minimap_defaults_are_vanilla_starts() {
        let c = MapClient::new(10, 10);
        assert_eq!(c.minimap_scale, 1.05); // Main.cs 906
        assert_eq!(c.minimap_alpha, 1.0); // Main.cs 910
        assert_eq!(c.map_style, 1); // Main.cs 892
        assert!(c.map_enabled && !c.view.fullscreen);
    }

    #[test]
    fn npc_icons_follow_the_rows_and_the_flip_bit() {
        let mut ui = UiSection::none();
        ui.map_npcs = vec![UiMapNpc::default(); 3];
        ui.map_npcs[1] = UiMapNpc {
            active: true,
            town_head: 4,
            town_flip: true,
            town_position: [10.0, 20.0],
            boss_head: -1,
            boss_rotation: 0.0,
            boss_effects: 0,
            boss_position: [0.0, 0.0],
        };
        ui.map_npcs[2] = UiMapNpc { active: true, town_head: -1, boss_head: 7, boss_effects: 1, boss_rotation: 0.5, boss_position: [3.0, 4.0], ..Default::default() };
        let icons = npc_icons(&ui, &|slot| format!("npc{slot}"));
        assert_eq!(icons.len(), 3);
        assert!(icons[0].town.is_none() && icons[0].boss.is_none() && !icons[0].active);
        let t = icons[1].town.expect("town head");
        assert_eq!((t.head, t.flip, t.position), (4, true, [10.0, 20.0]));
        assert!(icons[1].boss.is_none());
        let b = icons[2].boss.expect("boss head");
        assert_eq!((b.head, b.flip, b.rotation, b.position), (7, true, 0.5, [3.0, 4.0]));
        assert!(icons[2].town.is_none());
        assert_eq!(icons[2].full_name, "npc2");
        assert_eq!(icons[2].given_or_type_name, "npc2");
    }

    #[test]
    fn revenge_markers_keep_list_order() {
        let mut ui = UiSection::none();
        ui.revenge_markers = vec![
            UiRevengeMarker { position: [1.0, 2.0], coins: 500 },
            UiRevengeMarker { position: [3.0, 4.0], coins: 0 },
        ];
        let r = revenge_icons(&ui);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].location, r[0].coins), ([1.0, 2.0], 500));
        assert_eq!((r[1].location, r[1].coins), ([3.0, 4.0], 0));
    }

    #[test]
    fn misc_positions_are_the_potion_of_return_values() {
        let mut ui = UiSection::none();
        assert_eq!(misc_positions(&ui), (None, None));
        ui.map.potion_home = Some([5.0, 6.0]);
        ui.map.potion_use = Some([7.0, 8.0]);
        assert_eq!(misc_positions(&ui), (Some([5.0, 6.0]), Some([7.0, 8.0])));
    }

    /// Plan 72, 10a.9 item 2: the layers' piece grid is the store's, each piece its set texture by name (a generation's names).
    #[test]
    fn the_layers_see_each_piece_by_its_name() {
        let mc = MapClient::new(4200, 1200);
        let mut assets = Assets::new();
        let g = mc.store.generation;
        assets.add(&MapStore::piece_name(g, 1, 0), 2000, 1200);
        let pieces = map_pieces(&mc, &assets);
        assert_eq!((pieces.cols, pieces.rows), (3, 1));
        assert_eq!(pieces.get(1, 0).map(|t| t.size), Some([2000, 1200]));
        assert_eq!(pieces.get(0, 0), None, "piece 0 is not in the set yet");
        // A store of another generation has other names: its pieces are not these.
        let other = MapClient::new(4200, 1200);
        assert_eq!(map_pieces(&other, &assets).get(1, 0), None);
    }
}

#[cfg(test)]
mod head_and_pylon_tests {
    use super::*;

    /// `GetPylonItemTypeFromTileStyle`: kinds 1 to 10 are their items, the rest (and 0) the default 4876.
    #[test]
    fn the_pylon_item_follows_the_vanilla_switch() {
        assert_eq!(pylon_item_type(0), 4876);
        assert_eq!(pylon_item_type(1), 4875);
        assert_eq!(pylon_item_type(7), 4921);
        assert_eq!(pylon_item_type(8), 4951);
        assert_eq!(pylon_item_type(10), 5653);
        assert_eq!(pylon_item_type(11), 4876);
    }

    /// The town and boss heads come from their own asset names; a missing texture is no head (not drawn).
    #[test]
    fn the_heads_are_the_asset_textures_by_index() {
        let mut a = Assets::new();
        a.add("Images/NPC_Head_4", 30, 28);
        a.add("Images/NPC_Head_Boss_7", 40, 36);
        let h = AssetHeads { assets: &a };
        let t = h.town_head(4).expect("the town head 4 is loaded");
        assert_eq!(t.raw_size, [30, 28]);
        assert!(t.outlined.is_none(), "the outlined variant is owed");
        assert!(h.town_head(5).is_none());
        assert_eq!(h.boss_head(7).expect("boss head 7").raw_size, [40, 36]);
        assert!(h.boss_head(4).is_none(), "a town head is not a boss head");
        assert!(h.player_head(0, [0; 4]).is_none(), "the player heads are owed");
    }
}

#[cfg(test)]
mod hover_text_tests {
    use super::*;
    use trs_world::map_colour::MapTile;

    /// The map type of (tile, option) in the vanilla tables.
    fn ty(tables: &MapTables, tile: usize, option: i32) -> i32 {
        i32::from(tables.tile_lookup[tile]) + option
    }

    #[test]
    fn a_pylon_is_near_within_sixty_tiles() {
        let me = [1000.0 * 16.0 + 10.0, 500.0 * 16.0 + 21.0]; // tiles 1000 to 1001, 500 to 502
        assert!(near_pylon(me, [1000, 500]) && near_pylon(me, [1061, 500]) && near_pylon(me, [938, 500]) && near_pylon(me, [1000, 562]));
        assert!(!near_pylon(me, [1062, 500]) && !near_pylon(me, [937, 500]) && !near_pylon(me, [1000, 563]) && !near_pylon(me, [1000, 436]));
    }

    #[test]
    fn the_inverse_lookup_round_trips_every_option_of_a_tile() {
        let t = MapTables::vanilla();
        for tile in [4usize, 5, 21, 88, 467] {
            for option in 0..t.tile_option_counts[tile] {
                let id = ty(&t, tile, option);
                assert_eq!(map_type_tile_option(&t, id), Some((tile as i32, option)), "tile {tile} option {option}");
            }
        }
        assert_eq!(map_type_tile_option(&t, -1), None);
    }

    #[test]
    fn a_revealed_bright_tile_takes_its_legend_name_and_a_dim_one_takes_none() {
        let Some(legend) = map_legend::built_in() else { return };
        let t = MapTables::vanilla();
        let mut copy = WorldMap::new(10, 10);
        // The legend's torch (tile 4, option 0, "Torch" in the generated table).
        copy.set_tile(2, 3, MapTile::create(ty(&t, 4, 0) as u16, 200, 0));
        assert_eq!(tile_hover_text(&copy, &t, Some(legend), &|_, _| None, 2, 3).as_deref(), Some("Torch"));
        copy.set_tile(4, 4, MapTile::create(ty(&t, 4, 0) as u16, 40, 0));
        assert_eq!(tile_hover_text(&copy, &t, Some(legend), &|_, _| None, 4, 4), None, "Map[x, y].Light must be above 40 (Main.cs 56997)");
        assert_eq!(tile_hover_text(&copy, &t, Some(legend), &|_, _| None, 99, 99), None, "outside the copy");
    }

    #[test]
    fn a_chest_cell_takes_the_chest_name_from_the_caller() {
        let t = MapTables::vanilla();
        let mut copy = WorldMap::new(10, 10);
        copy.set_tile(1, 1, MapTile::create(ty(&t, 21, 0) as u16, 255, 0));
        let named = |x: i32, y: i32| (x == 1 && y == 1).then(|| "Gold Chest".to_string());
        assert_eq!(tile_hover_text(&copy, &t, None, &named, 1, 1).as_deref(), Some("Gold Chest"), "the chest branch does not need the legend");
    }

    #[test]
    fn the_locked_chest_and_the_dresser_are_chest_types() {
        let t = MapTables::vanilla();
        assert!(map_chest_type(&t, ty(&t, 21, 0)));
        assert!(map_chest_type(&t, ty(&t, 88, 0)));
        assert!(!map_chest_type(&t, ty(&t, 4, 0)), "a torch is a legend name, not a chest");
    }
}
