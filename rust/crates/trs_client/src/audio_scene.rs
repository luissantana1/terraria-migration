//! Plan 72, 10a.10: the in-game inputs of the audio driver. The title harness feeds defaults (`game_menu` on, no scan); in the
//! world the client runs vanilla's `Main.UpdateSceneMetrics` (the biome and zone scan of the world, `trs_world::scene_metrics`)
//! and the waterfall part of `Main.Ambience` (`trs_world::ambient_scan`, the strengths and positions), and passes the results
//! to the harness (`AudioHarness::set_frame`).
//!
//! **Inputs.** The world tiles (`World`, a `TileView`), the host's scene scalars (`HostSide::scene_world`: the surface, the rock
//! layer, the dungeon line, the world flags), the snapshot's rain and sandstorm bytes, the local player's centre and the camera.
//!
//! **Owed (named, defaults until wired).** The held item and the music box (`PerspectivePlayer` defaults: no item, no box),
//! the torch time and the creature detector (off), the NPC positions (no NPC scan), the area to light (the visible tiles, not
//! vanilla's `GetAreaToLight`), the tracked camera (none), and the lava pass of `Main.Ambience` (the lava strengths stay zero).
//! Each is a value the scan reads; none is in the client's snapshot as the scan needs it.

use trs_audio::ambience::AmbienceEnv;
use trs_audio::music_scene::MusicScene;
use trs_audio::update_audio::MusicEnv;
use trs_world::ambient_scan::{AmbientScan, WaterfallEnv};
use trs_world::scene_metrics::{MainUpdateInputs, PerspectivePlayer, Rect, ScanNpc, SceneMetricsHost, SceneWorld, Vec2f};
use trs_world::World;

use crate::audio::apply_scene_metrics;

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
    /// The camera's top-left in world pixels and the screen size in pixels, and the zoom.
    pub camera: [f32; 2],
    pub screen: [i32; 2],
    pub zoom: f32,
}

/// What the harness plays from for the frame.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneOut {
    pub scene: MusicScene,
    pub env: MusicEnv,
    pub ambience: AmbienceEnv,
}

/// The client-kept scan state (none of it is saved or sent): the scan's metrics and the waterfall manager.
pub struct SceneDriver {
    metrics: SceneMetricsHost,
    ambient: AmbientScan,
}

impl Default for SceneDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneDriver {
    pub fn new() -> SceneDriver {
        SceneDriver { metrics: SceneMetricsHost::default(), ambient: AmbientScan::default() }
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
            // No held item, no music box, no torch time, no detector (owed; see the module note).
            local_player: PerspectivePlayer { selected_item_type: 0, music_box: -1, music_box_silence: false, happy_fun_torch_time: false, detect_creature: false },
            spectated_player: None,
            area_to_light_inflated: area,
        };
        let npcs: &[ScanNpc] = &[];
        self.metrics.main_update_scene_metrics(f.world, &f.scene_world, npcs, &inputs);

        let mut scene = MusicScene::default();
        let mut env = MusicEnv::default();
        apply_scene_metrics(&mut scene, &mut env, self.metrics.current(), f.world);

        // The waterfall part of `Main.Ambience`: the find pass and the draw pass set the strengths and positions.
        let wenv = WaterfallEnv::new(Vec2f::new(f.camera[0], f.camera[1]), f.screen[0], f.screen[1]);
        self.ambient.find_waterfalls(f.world, &wenv, false);
        let _lights = self.ambient.draw_waterfalls(f.world, &wenv);
        let s = self.ambient.strengths;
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
            ..AmbienceEnv::default()
        };
        SceneOut { scene, env, ambience }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand-computed: camera (0, 0), an 800 by 600 screen at zoom 1. Left: floor((0 - 28) / 16) = floor(-1.75) = -2. Right:
    /// ceil((0 + 800 + 28) / 16) = ceil(51.75) = 52, so the width is 54. Top: -2; bottom: ceil((600 + 28) / 16) = ceil(39.25) = 40,
    /// so the height is 42.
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
    #[test]
    fn an_empty_world_gives_silent_waterfall_ambience_and_the_screen_size() {
        let world = trs_world::World::new(200, 200);
        let mut d = SceneDriver::new();
        let sw = SceneWorld::new(50.0, 100.0);
        let out = d.update(&SceneFrame { world: &world, scene_world: sw, local_center: [1600.0, 800.0], camera: [1400.0, 700.0], screen: [800, 600], zoom: 1.0 });
        assert_eq!(out.ambience.waterfall_strength, 0.0);
        assert_eq!(out.ambience.lava_strength, 0.0);
        assert_eq!(out.ambience.lavafall_strength, 0.0);
        assert_eq!((out.ambience.screen_width, out.ambience.screen_height), (800, 600));
    }
}
