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

use terraria_rs::sim::snapshot::UiSection;
use trs_ui::map_icons::{BossIcon, NpcIcon, TownHead};
use trs_ui::map_layers::PingState;
use trs_ui::map_revenge::RevengeIcon;
use trs_ui::map_view::MapViewState;
use trs_ui::map_full::FullMapState;
use trs_ui::minimap_frame::MinimapButtonState;
use trs_render::ui::{UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::layer_driver::ui_matrix;
use trs_ui::map_icons::{HeadContext, MapHeadTex, MapHeads, MiscIcons, PlayerIcon};
use trs_ui::minimap::{draw_map_layer, MinimapLayerIn, MinimapLayerOut};
use trs_world::map_colour::{capture_scene_state, BiomeInfluence, Cactus, MapEnv, MapTables, SceneCapture, SceneZones, WorldLayers};
use trs_world::map_render::MapRenderer;
use trs_world::map_world::WorldMap;
use trs_world::World;

/// `Main.mapMinimapDefaultScale` (Main.cs 906).
pub const MAP_MINIMAP_DEFAULT_SCALE: f32 = 1.05;
/// `Main.mapMinimapAlpha` at its start (Main.cs 910).
pub const MAP_MINIMAP_DEFAULT_ALPHA: f32 = 1.0;
/// `Main.mapStyle` at its start (Main.cs 892): 1, the minimap.
pub const MAP_STYLE_START: i32 = 1;
/// `SpriteEffects.FlipHorizontally` (XNA: 1, the bit of the raw value that `GetBossHeadSpriteEffects` returns).
pub const SPRITE_EFFECT_FLIP_HORIZONTALLY: u8 = 1;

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

/// The client's discovered map: the copy, its render cache and the colour tables (`Main.Map`, `Main.mapTexture`).
pub struct MapStore {
    pub copy: WorldMap,
    pub renderer: MapRenderer,
    pub tables: MapTables,
    /// Set once the render cache holds a texture the layer can draw (the texture upload is owed, so this stays false).
    pub texture_ready: bool,
}

impl MapStore {
    /// `new WorldMap(maxTilesX, maxTilesY)` and the render cache of the same size; every tile empty.
    pub fn new(max_tiles_x: usize, max_tiles_y: usize) -> Self {
        Self {
            copy: WorldMap::new(max_tiles_x, max_tiles_y),
            renderer: MapRenderer::new(max_tiles_x, max_tiles_y),
            tables: MapTables::vanilla(),
            texture_ready: false,
        }
    }

    /// The env the copy's rules read, for one world and one tile centre.
    pub fn env<'a>(&'a self, world: &'a World, tile_center: (i32, i32)) -> ClientMapEnv<'a> {
        ClientMapEnv { tables: &self.tables, world, tile_center, snow_tile_count: 0 }
    }
}

/// The client-kept state of the map layers (the minimap, the pings, the fullscreen map).
pub struct MapClient {
    pub store: MapStore,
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
    /// `Main.mapFullscreen`: the full map is open. Opening it is owed (the map key and the map button's click are not wired).
    pub fullscreen: bool,
}

impl MapClient {
    pub fn new(max_tiles_x: usize, max_tiles_y: usize) -> Self {
        Self {
            store: MapStore::new(max_tiles_x, max_tiles_y),
            minimap_button: MinimapButtonState::default(),
            ping: PingState::new(),
            view: MapViewState::default(),
            full: FullMapState::default(),
            minimap_scale: MAP_MINIMAP_DEFAULT_SCALE,
            minimap_alpha: MAP_MINIMAP_DEFAULT_ALPHA,
            map_style: MAP_STYLE_START,
            map_enabled: true,
            fullscreen: false,
        }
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

/// `Main.teamColor` for the player icons' team borders. Placeholder: no player icon is fed yet, so it is never read (owed).
const TEAM_COLOURS_UNFED: [[u8; 4]; 6] = [[255, 255, 255, 255]; 6];

/// The caller's per-frame values for layer 16 (the screen, the mouse, the world's view and the rows the icons read).
pub struct MinimapFrameIn<'a> {
    pub screen: [i32; 2],
    /// `Main.screenPosition` (the view's top-left in world pixels).
    pub screen_position: [f32; 2],
    pub mouse: [f32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ui_scale: f32,
    pub max_tiles: [i32; 2],
    pub npcs: &'a [NpcIcon],
    pub revenge: &'a [RevengeIcon],
    pub home: Option<[f32; 2]>,
    pub after_use: Option<[f32; 2]>,
}

/// Layer 16 (`DrawInterface_16_MapOrMinimap`) on the native client: builds the layer's inputs from the client-kept state and
/// the frame, opens and closes the batch, and stores the layer's out values (the clamped scale and alpha). The pylon click is
/// the caller's to send (kind 19). Draws nothing while the texture is not ready (`map_ready` false).
pub fn draw_minimap_layer(mc: &mut MapClient, batch: &mut UiBatch, assets: &Assets, f: &MinimapFrameIn) -> Result<MinimapLayerOut, UiError> {
    let players: [PlayerIcon; 0] = [];
    let input = MinimapLayerIn {
        map_enabled: mc.map_enabled,
        map_ready: mc.store.texture_ready,
        map_style: mc.map_style,
        fullscreen: mc.fullscreen,
        // `Main.MapScale` at its start (`InitialMapScale`, Main.cs 68233).
        map_scale: 1.0,
        screen: f.screen,
        real_screen: f.screen,
        screen_position: f.screen_position,
        max_tiles: f.max_tiles,
        mouse: [f.mouse[0] as i32, f.mouse[1] as i32],
        mouse_screen: f.mouse,
        map_minimap_scale: mc.minimap_scale,
        map_minimap_alpha: mc.minimap_alpha,
        // `RecommendedEquipmentAreaPushUp` without accessories (600; owed: the 610 + 30 case).
        push_up: 600,
        map: None,
        // The frame name is the client's setting (owed: the default is not read yet).
        frame: "Default",
        control_torch: false,
        mouse_left: f.mouse_left,
        mouse_left_release: f.mouse_left_release,
        ignore_mouse_interface: false,
        now: 0.0,
        misc: MiscIcons { home: f.home, after_use: f.after_use, golf: None, local_height: 42, home_text: "", exit_text: "" },
        revenge: f.revenge,
    };
    let ctx = HeadContext { local: 0, net_mode: 2, team_colors: &TEAM_COLOURS_UNFED };
    batch.begin(Blend::Alpha, SpriteSampler::Point, Some(ui_matrix(f.ui_scale)))?;
    let out = draw_map_layer(batch, assets, &input, &NoHeads, &ctx, &players, f.npcs, None, &mut mc.minimap_button, &|_| String::new());
    batch.end()?;
    let out = out?;
    mc.minimap_scale = out.map_minimap_scale;
    mc.minimap_alpha = out.map_minimap_alpha;
    Ok(out)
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
        assert!(c.map_enabled && !c.fullscreen);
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
}
