//! `SceneMetrics` into the music rules (plan 70, 8h6c): the conversion of a scan's result into `trs_audio`'s caller
//! structs. `trs_audio` has no dependency on `trs_world`, so the conversion lives here (a workspace-internal edge,
//! `trs_world` -> `trs_audio`, no cycle: `trs_audio` has no dependencies).

use crate::scene_metrics::{in_world, SceneMetrics, TileView};
use trs_audio::env::Vec2;
use trs_audio::music_scene::{MusicScene, SceneZones};
use trs_audio::update_audio::MusicEnv;

/// The `SceneMetrics` fields `UpdateAudio_DecideOnNewMusic` and `..._DecideOnTOWMusic` read.
pub fn music_zones(m: &SceneMetrics) -> SceneZones {
    SceneZones {
        center: Vec2::new(m.center.x, m.center.y),
        town_npc_count: m.town_npc_count,
        zone_shadow_candle: m.zone_shadow_candle,
        in_torch_god_minigame: m.in_torch_god_minigame,
        zone_graveyard: m.zone_graveyard,
        zone_shimmer: m.zone_shimmer,
        zone_sandstorm: m.zone_sandstorm,
        zone_dungeon: m.zone_dungeon,
        zone_corrupt: m.zone_corrupt,
        zone_crimson: m.zone_crimson,
        blood_tile_count: m.blood_tile_count,
        evil_tile_count: m.evil_tile_count,
        zone_meteor: m.zone_meteor,
        zone_underground_desert: m.zone_underground_desert,
        zone_desert: m.zone_desert,
        zone_jungle: m.zone_jungle,
        zone_snow: m.zone_snow,
        zone_hallow: m.zone_hallow,
    }
}

/// `Main.tile[(int)(Center.X / 16f), (int)(Center.Y / 16f)].wall` when `WorldGen.InWorld` and the tile is not null
/// (`Main.cs` 12709-12711).
pub fn wall_at_center(m: &SceneMetrics, tiles: &dyn TileView) -> Option<u16> {
    let x = (m.center.x / 16.0) as i32;
    let y = (m.center.y / 16.0) as i32;
    if !in_world(tiles, x, y, 0) {
        return None;
    }
    tiles.tile(x, y).map(|t| t.wall)
}

/// Fills `scene.zones` and `scene.wall_at_center` from a scan. Everything else in `MusicScene` is the caller's.
pub fn apply_to_music_scene(scene: &mut MusicScene, m: &SceneMetrics, tiles: &dyn TileView) {
    scene.zones = music_zones(m);
    scene.wall_at_center = wall_at_center(m, tiles);
}

/// Fills the two music-box fields of `UpdateAudio`'s environment (`Main.cs` 11237 and 11642).
pub fn apply_to_music_env(env: &mut MusicEnv, m: &SceneMetrics) {
    env.active_music_box = m.active_music_box;
    env.music_box_silence = m.music_box_silence;
}
