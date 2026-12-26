//! Plan 72, 10a.10: the in-game inputs of the audio driver. The title harness feeds defaults (`game_menu` on, no scan); in the
//! world the client runs vanilla's `Main.UpdateSceneMetrics` (the biome and zone scan of the world, `trs_world::scene_metrics`)
//! and the waterfall part of `Main.Ambience` (`trs_world::ambient_scan`, the strengths and positions), and passes the results
//! to the harness (`AudioHarness::set_frame`).
//!
//! **Inputs.** The world tiles (`World`, a `TileView`), the host's scene scalars (`HostSide::scene_world`: the surface, the rock
//! layer, the dungeon line, the world flags), the snapshot's rain and sandstorm bytes, the local player's centre and the camera.
//!
//! **Owed (named, defaults until wired).** The area to light (the visible tiles, not
//! vanilla's `GetAreaToLight`), the tracked camera (none), and the lava pass of `Main.Ambience` (the lava strengths stay zero).
//! The held item, the music box, the torch time and the detector come from the host's scene extras (`perspective_from`).
//! Each is a value the scan reads; none is in the client's snapshot as the scan needs it.

use trs_audio::ambience::AmbienceEnv;
use terraria_rs::sim::snapshot::{
    EntitySnap, WorldSnap, SNAP_EVENT_BLOOD_MOON, SNAP_EVENT_ECLIPSE, SNAP_EVENT_GET_GOOD_WORLD, SNAP_EVENT_PUMPKIN_MOON, SNAP_EVENT_SNOW_MOON, SNAP_STATUS_BOSS,
};
use trs_audio::env::{Listener, Vec2};
use trs_audio::legacy_player::LegacyEnv;
use trs_audio::music_scene::{MusicScene, SceneNpc};
use trs_audio::update_audio::MusicEnv;
use trs_world::ambient_scan::AmbientStrengths;
use trs_world::scene_metrics::{MainUpdateInputs, PerspectivePlayer, PlayerMusicBox, Rect, ScanNpc, SceneMetricsHost, SceneWorld, Vec2f};
use trs_world::World;

use crate::audio::apply_scene_metrics;
use crate::npcs::type_of_net_id;
use crate::scene_extras::HostExtras;

/// The local player's perspective fields from the host's scene extras (`scene_extras.rs`): the selected item, the music box it
/// gives (`ApplyMusicBox`, on the client from the item type), and the torch and detector flags. The defaults when the host sent
/// no extras this tick (no item, music box -1).
pub fn perspective_from(extras: Option<&HostExtras>) -> PerspectivePlayer {
    let Some(e) = extras else { return PerspectivePlayer::default() };
    let mut mb = PlayerMusicBox::default();
    mb.apply_music_box(e.selected_item_type);
    PerspectivePlayer {
        selected_item_type: e.selected_item_type,
        music_box: mb.music_box,
        music_box_silence: mb.music_box_silence,
        happy_fun_torch_time: e.happy_fun_torch_time,
        detect_creature: e.detect_creature,
    }
}

/// The visible tiles inflated by 28 pixels (the stand-in for `GetAreaToLight()` inflated by (28, 28)): the left and top floored and
/// the right and bottom ceiled, in tile units (`Rect` is integer).
pub fn visible_area(camera: [f32; 2], screen: [i32; 2], zoom: f32) -> Rect {
    let (w, h) = (screen[0] as f32 / zoom, screen[1] as f32 / zoom);
    let x0 = ((camera[0] - 28.0) / 16.0).floor();
    let y0 = ((camera[1] - 28.0) / 16.0).floor();
    let x1 = ((camera[0] + w + 28.0) / 16.0).ceil();
    let y1 = ((camera[1] + h + 28.0) / 16.0).ceil();
    Rect { x: x0 as i32, y: y0 as i32, width: (x1 - x0) as i32, height: (y1 - y0) as i32 }
}

/// One frame's inputs (the caller reads them from the snapshot, the host side and the view).
pub struct SceneFrame<'a> {
    pub world: &'a World,
    /// `HostSide::scene_world` for this frame (the surface, the rock layer, the dungeon line and the rain, sandstorm and tick).
    pub scene_world: SceneWorld,
    /// `LocalPlayer.Center` in world pixels.
    pub local_center: [f32; 2],
    /// The local player's perspective fields (`perspective_from`).
    pub perspective: PerspectivePlayer,
    /// The camera's top-left in world pixels and the screen size in pixels, and the zoom.
    pub camera: [f32; 2],
    pub screen: [i32; 2],
    pub zoom: f32,
    /// `WorldView::falls`.
    pub falls: AmbientStrengths,
    /// The world of the snapshot, and its NPCs with whether each lives in a town.
    pub snap: WorldSnap,
    pub npcs: Vec<(EntitySnap, bool)>,
    /// `Main.ShouldPlayRainbowBoulderMusic`: one is in sight.
    pub rainbow_boulder: bool,
    pub slime_rain: bool,
    pub wind_speed_target: f32,
    pub moon_lord_countdown: i32,
    /// `Main.bgStyle`, `Main.undergroundBackground`.
    pub backgrounds: [i32; 2],
    pub atmo: f32,
    pub shimmer_alpha: f32,
}

/// What the harness plays from for the frame.
#[derive(Clone, Debug)]
pub struct SceneOut {
    pub scene: MusicScene,
    pub env: MusicEnv,
    pub ambience: AmbienceEnv,
    /// Where the listener is.
    pub legacy: LegacyEnv,
}

/// The client-kept scan state (none of it is saved or sent): the scan's metrics and the waterfall manager.
pub struct SceneDriver {
    metrics: SceneMetricsHost,
}

impl Default for SceneDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneDriver {
    pub fn new() -> SceneDriver {
        SceneDriver { metrics: SceneMetricsHost::default() }
    }

    /// `Main.SceneMetrics` after the last [`Self::update`] (the zones and tile counts the visual layers read).
    pub fn metrics(&self) -> &trs_world::scene_metrics::SceneMetrics {
        self.metrics.current()
    }

    /// One frame: `Main.UpdateSceneMetrics` over the world, the music inputs from its result, and the waterfall strengths.
    pub fn update(&mut self, f: &SceneFrame) -> SceneOut {
        // The visible tiles stand in for `GetAreaToLight()` (owed, see the module note), inflated by 28 pixels as vanilla does.
        let area = visible_area(f.camera, f.screen, f.zoom);
        let center = Vec2f::new(f.local_center[0], f.local_center[1]);
        let inputs = MainUpdateInputs {
            is_capturing: false,
            object_tracking_camera: None,
            local_center: center,
            local_player: f.perspective,
            spectated_player: None,
            area_to_light_inflated: area,
        };
        let scan = |(n, town_npc): &(EntitySnap, bool)| ScanNpc { active: true, kind: type_of_net_id(n.type_), town_npc: *town_npc, x: n.x, y: n.y, width: n.width, height: n.height };
        let npcs: Vec<ScanNpc> = f.npcs.iter().map(scan).collect();
        self.metrics.main_update_scene_metrics(f.world, &f.scene_world, &npcs, &inputs);

        // `Main.screenPosition` is that of the screen without its zoom, `Camera.Center` the middle of both.
        let half = |k: usize| f.screen[k] as f32 / 2.0;
        let middle = [0, 1].map(|k| f.camera[k] + half(k) / f.zoom);
        let camera_center = Vec2::new(middle[0], middle[1]);
        let screen_position = Vec2::new(middle[0] - half(0), middle[1] - half(1));
        let s = &f.snap;
        let on = |bit: u64| s.event_flags & bit != 0;
        let seen = |(n, _): &(EntitySnap, bool)| SceneNpc { active: true, kind: type_of_net_id(n.type_), x: n.x, y: n.y, width: n.width, height: n.height, boss: n.status & SNAP_STATUS_BOSS != 0, ai: n.ai };
        let mut scene = MusicScene {
            screen_position,
            screen_width: f.screen[0],
            screen_height: f.screen[1],
            is_async_load_complete: true,
            vampire_seed: s.vampire_seed != 0,
            max_tiles_x: f.world.width as i32,
            max_tiles_y: f.world.height as i32,
            world_surface: f.scene_world.world_surface,
            rock_layer: f.scene_world.rock_layer,
            day_time: s.day_time != 0,
            time: s.time,
            eclipse: on(SNAP_EVENT_ECLIPSE),
            blood_moon: on(SNAP_EVENT_BLOOD_MOON),
            pumpkin_moon: on(SNAP_EVENT_PUMPKIN_MOON),
            snow_moon: on(SNAP_EVENT_SNOW_MOON),
            slime_rain: f.slime_rain,
            cloud_alpha: s.cloud_alpha,
            wind_speed_target: f.wind_speed_target,
            remix_world: f.scene_world.remix_world,
            get_good_world: on(SNAP_EVENT_GET_GOOD_WORLD),
            bg_style: f.backgrounds[0],
            underground_background: f.backgrounds[1],
            should_play_rainbow_boulder_music: f.rainbow_boulder,
            npcs: f.npcs.iter().map(seen).collect(),
            ..MusicScene::default()
        };
        let mut env = MusicEnv {
            drunk_world: f.scene_world.drunk_world,
            remix_world: f.scene_world.remix_world,
            get_good_world: scene.get_good_world,
            moon_lord_countdown: f.moon_lord_countdown,
            shimmer_alpha: f.shimmer_alpha,
            cloud_alpha: s.cloud_alpha,
            wind_speed_current: s.wind_speed,
            atmo: f.atmo,
            ..MusicEnv::default()
        };
        let legacy = LegacyEnv {
            listener: Listener { camera_center, max_world_view_x: 1920, screen_position, screen_width: f.screen[0], screen_height: f.screen[1] },
            shimmer_alpha: f.shimmer_alpha,
            my_player_position: Vec2::new(f.local_center[0] - 10.0, f.local_center[1] - 21.0),
            ..LegacyEnv::default()
        };
        apply_scene_metrics(&mut scene, &mut env, self.metrics.current(), f.world);

        // The waterfall part of `Main.Ambience`: how strong the falls of the last drawn frame sound.
        let s = f.falls;
        let ambience = AmbienceEnv {
            waterfall_x: s.waterfall_x,
            waterfall_y: s.waterfall_y,
            waterfall_strength: s.waterfall_strength,
            lavafall_x: s.lavafall_x,
            lavafall_y: s.lavafall_y,
            lavafall_strength: s.lavafall_strength,
            lava_x: s.lava_x,
            lava_y: s.lava_y,
            lava_strength: s.lava_strength,
            screen_width: f.screen[0],
            screen_height: f.screen[1],
            screen_position,
            camera_center,
            ..AmbienceEnv::default()
        };
        SceneOut { scene, env, ambience, legacy }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand-computed: camera (0, 0), an 800 by 600 screen at zoom 1. Left: floor((0 - 28) / 16) = floor(-1.75) = -2. Right:
    /// ceil((0 + 800 + 28) / 16) = ceil(51.75) = 52, so the width is 54. Top: -2; bottom: ceil((600 + 28) / 16) = ceil(39.25) = 40,
    /// so the height is 42.
    /// Hand-computed from `music_box_for_item`: item 562 is music box 0 (`562 - 562`), item 6146 silences the box (-1), and an
    /// absent extras frame is the default perspective (no item, box -1).
    #[test]
    fn the_perspective_player_follows_the_held_item_through_the_music_box_rule() {
        let music = perspective_from(Some(&HostExtras { world_id: 0, selected_item_type: 562, happy_fun_torch_time: true, detect_creature: false, chests: vec![] }));
        assert_eq!((music.selected_item_type, music.music_box, music.music_box_silence), (562, 0, false));
        assert!(music.happy_fun_torch_time && !music.detect_creature);
        let silent = perspective_from(Some(&HostExtras { selected_item_type: 6146, ..HostExtras::default() }));
        assert_eq!((silent.music_box, silent.music_box_silence), (-1, true));
        assert_eq!(perspective_from(None), PerspectivePlayer::default());
    }

    #[test]
    fn the_visible_area_is_the_screen_in_tiles_inflated_by_28_pixels() {
        assert_eq!(visible_area([0.0, 0.0], [800, 600], 1.0), Rect { x: -2, y: -2, width: 54, height: 42 });
    }

    /// Hand-computed: zoom 2 halves the screen in world pixels: 400 by 300 world pixels from camera (320, 160). Left:
    /// floor((320 - 28) / 16) = floor(18.25) = 18. Right: ceil((320 + 400 + 28) / 16) = ceil(46.75) = 47, width 29. Top:
    /// floor((160 - 28) / 16) = floor(8.25) = 8; bottom: ceil((160 + 300 + 28) / 16) = ceil(30.75) = 31, height 23.
    #[test]
    fn the_visible_area_follows_the_zoom() {
        assert_eq!(visible_area([320.0, 160.0], [800, 600], 2.0), Rect { x: 18, y: 8, width: 29, height: 23 });
    }

    /// An empty world with no liquid: the scan finds no waterfall or lava, so the ambience strengths are zero and the screen
    /// size passes through; the music scene carries no zones from an empty surface-less scan (zeros, not a fault).
    fn frame(world: &World, scene_world: SceneWorld) -> SceneFrame<'_> {
        SceneFrame {
            world,
            scene_world,
            local_center: [1600.0, 800.0],
            perspective: PerspectivePlayer::default(),
            camera: [1400.0, 700.0],
            screen: [800, 600],
            zoom: 1.0,
            falls: Default::default(),
            snap: WorldSnap::default(),
            npcs: Vec::new(),
            rainbow_boulder: false,
            slime_rain: false,
            wind_speed_target: 0.0,
            moon_lord_countdown: 0,
            backgrounds: [0; 2],
            atmo: 1.0,
            shimmer_alpha: 0.0,
        }
    }

    /// Reported by the user 2026-12-26: the Underworld's track (36) played in the forest, for the world had no size and no depths here.
    #[test]
    fn the_surface_by_day_has_its_own_music_and_a_listener() {
        let world = World::new(4200, 1200);
        let snap = WorldSnap { day_time: 1, time: 27000.0, ..WorldSnap::default() };
        let out = SceneDriver::new().update(&SceneFrame { snap, camera: [33200.0, 4700.0], local_center: [33600.0, 5000.0], zoom: 2.0, ..frame(&world, SceneWorld::new(350.0, 500.0)) });
        assert_eq!((out.scene.max_tiles_x, out.scene.max_tiles_y, out.scene.world_surface), (4200, 1200, 350.0));
        assert_eq!((out.legacy.listener.camera_center, out.legacy.listener.screen_position), (Vec2::new(33400.0, 4850.0), Vec2::new(33000.0, 4550.0)));
        // The volume is the driver's.
        let scene = MusicScene { music_volume: 1.0, ..out.scene };
        let mut state = trs_audio::music_state::MusicState::new(120);
        let mut decided = trs_audio::decide_music::MusicDecideState::default();
        let mut rng = crate::audio::AudioRng::new(1);
        trs_audio::decide_music::decide(trs_audio::update_audio::Decider::New, &scene, &mut decided, &mut state, &|_| false, &mut rng);
        assert!(matches!(state.new_music, 1 | 18), "{}", state.new_music);
    }

    #[test]
    fn an_empty_world_gives_silent_waterfall_ambience_and_the_screen_size() {
        let world = trs_world::World::new(200, 200);
        let mut d = SceneDriver::new();
        let sw = SceneWorld::new(50.0, 100.0);
        let out = d.update(&frame(&world, sw));
        assert_eq!(out.ambience.waterfall_strength, 0.0);
        assert_eq!(out.ambience.lava_strength, 0.0);
        assert_eq!(out.ambience.lavafall_strength, 0.0);
        assert_eq!((out.ambience.screen_width, out.ambience.screen_height), (800, 600));
    }
}
