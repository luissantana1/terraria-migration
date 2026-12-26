//! The scene the music decisions read (plan 70, 8h6): one caller struct, [`MusicScene`], holding every `Main`,
//! `SceneMetrics`, `WorldGen` and `NPC` value that `UpdateAudio_DecideOnNewMusic` and `..._DecideOnTOWMusic` read, plus
//! the two helpers both methods share (the NPC scan rectangle and `WorldGen.oceanDepths`). Nothing here is client-kept:
//! the caller fills it each tick from the snapshot, the client's tile grid and its own state (decision c: caller inputs now,
//! wiring in 8h9). The list of every field with its C# line and its snapshot status is in plan 70 "8h6a-b status".

use crate::env::Vec2;

/// The minimal fields of an `NPC` the scan reads (`Main.cs` 12394-12556 and 11819-12010).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneNpc {
    /// `npc[j].active` (12392).
    pub active: bool,
    /// `npc[j].type` (12399; the snapshot row carries `netID`, see the status).
    pub kind: i32,
    /// `npc[j].position` (12551), `width`, `height` (12551).
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
    /// `npc[j].boss` (12535).
    pub boss: bool,
    /// `npc[j].ai[0..4]` (`ai[1]` at 12484, `ai[3]` at 12491).
    pub ai: [f32; 4],
}

/// `SceneMetrics` as the music code reads it (`SceneMetrics.cs`; computed by 8h6c).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneZones {
    /// `SceneMetrics.Center` (the scan centre, a world position in pixels; `SceneMetrics.cs` 153).
    pub center: Vec2,
    /// `TownNPCCount` (318), `ZoneShadowCandle` (126), `InTorchGodMinigame` (128).
    pub town_npc_count: i32,
    pub zone_shadow_candle: bool,
    pub in_torch_god_minigame: bool,
    pub zone_graveyard: bool,
    pub zone_shimmer: bool,
    pub zone_sandstorm: bool,
    pub zone_dungeon: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub blood_tile_count: i32,
    pub evil_tile_count: i32,
    pub zone_meteor: bool,
    pub zone_underground_desert: bool,
    pub zone_desert: bool,
    pub zone_jungle: bool,
    pub zone_snow: bool,
    pub zone_hallow: bool,
}

/// Everything the two decide methods read that is not in [`crate::music_state::MusicState`], the decide state or the
/// track-playing query.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MusicScene {
    /// `Main.showSplash`.
    pub show_splash: bool,
    /// `Main.screenPosition`, `screenWidth`, `screenHeight`.
    pub screen_position: Vec2,
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.musicVolume`.
    pub music_volume: f32,
    /// `Main.gameMenu`, `Main.netMode`, `Main.menuMode`.
    pub game_menu: bool,
    pub net_mode: i32,
    pub menu_mode: i32,
    /// The menu branch: `WorldGen.drunkWorldGen`, `remixWorldGen`, `tenthAnniversaryWorldGen`,
    /// `Main.onlyShimmerOceanWorldsGeneration`, `vampireSeed`, `notTheBeesWorld`, `playOldTile`, `_isAsyncLoadComplete`.
    pub drunk_world_gen: bool,
    pub remix_world_gen: bool,
    pub tenth_anniversary_world_gen: bool,
    pub only_shimmer_ocean_worlds_generation: bool,
    pub vampire_seed: bool,
    pub not_the_bees_world: bool,
    pub play_old_tile: bool,
    pub is_async_load_complete: bool,
    /// `Main.maxTilesX`, `maxTilesY`, `worldSurface`, `rockLayer` (`UnderworldLayer` is `maxTilesY - 200`).
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub world_surface: f64,
    pub rock_layer: f64,
    /// `Main.dayTime`, `Main.time`.
    pub day_time: bool,
    pub time: f64,
    /// `Main.eclipse`, `bloodMoon`, `pumpkinMoon`, `snowMoon`, `slimeRain`.
    pub eclipse: bool,
    pub blood_moon: bool,
    pub pumpkin_moon: bool,
    pub snow_moon: bool,
    pub slime_rain: bool,
    /// `Main.cloudAlpha`.
    pub cloud_alpha: f32,
    /// `Main.windSpeedTarget`, for `UpdateWindyDayState`.
    pub wind_speed_target: f32,
    /// `Main.remixWorld`, `Main.getGoodWorld`.
    pub remix_world: bool,
    pub get_good_world: bool,
    /// `Main.bgStyle`, `Main.undergroundBackground`.
    pub bg_style: i32,
    pub underground_background: i32,
    /// `CreditsRollEvent.IsEventOngoing`; `Main.ShouldPlayRainbowBoulderMusic` (`_rainbowBoulderMusicFramesCounter > 0`).
    pub credits_event_ongoing: bool,
    pub should_play_rainbow_boulder_music: bool,
    pub zones: SceneZones,
    /// `Main.tile[Center / 16].wall` when the centre tile is in the world and not null, else `None`.
    pub wall_at_center: Option<u16>,
    /// `Main.npc[0..maxNPCs]`, in slot order.
    pub npcs: Vec<SceneNpc>,
}

impl MusicScene {
    /// `Main.UnderworldLayer` (2886).
    pub fn underworld_layer(&self) -> i32 {
        self.max_tiles_y - 200
    }

    /// `WorldGen.oceanDepths(x, y)` (WorldGen.cs 11002-11013; `oceanLevel` 4364, `beachDistance` 4071).
    pub fn ocean_depths(&self, x: i32, y: i32) -> bool {
        let ocean_level = (self.world_surface + self.rock_layer) / 2.0 + 40.0;
        if y as f64 > ocean_level {
            return false;
        }
        const BEACH_DISTANCE: i32 = 380;
        x < BEACH_DISTANCE || x > self.max_tiles_x - BEACH_DISTANCE
    }

    /// The call `WorldGen.oceanDepths((int)(sx + (float)(sw)/2...) / 16, (int)(sy + ...) / 16)` as `Main.cs` writes it
    /// (the cast is of the float sum, then an integer division by 16).
    pub fn ocean_depths_at_screen_centre(&self) -> bool {
        let x = (self.screen_position.x + (self.screen_width / 2) as f32) as i32 / 16;
        let y = (self.screen_position.y + (self.screen_height / 2) as f32) as i32 / 16;
        self.ocean_depths(x, y)
    }

    /// `(double)Center.Y < worldSurface * 16.0 + (double)(screenHeight / 2)`.
    pub(crate) fn above_surface_line(&self) -> bool {
        (self.zones.center.y as f64) < self.world_surface * 16.0 + (self.screen_height / 2) as f64
    }

    /// `(double)Center.Y > worldSurface * 16.0 + (double)(screenHeight / 2)`.
    pub(crate) fn below_surface_line(&self) -> bool {
        (self.zones.center.y as f64) > self.world_surface * 16.0 + (self.screen_height / 2) as f64
    }

    /// The `num5 < 1f` space test (12706-12707 and 12018-12019).
    pub(crate) fn in_space(&self) -> bool {
        let mut num4 = self.max_tiles_x as f32 / 4200.0;
        num4 *= num4;
        let inner = (self.screen_position.y + (self.screen_height / 2) as f32) / 16.0 - (65.0f32 + 10.0f32 * num4);
        let num5 = (inner as f64 / (self.world_surface / 5.0)) as f32;
        num5 < 1.0
    }
}

/// `NPCID.Sets.BelongsToInvasionOldOnesArmy` (NPCID.cs 4773).
pub fn belongs_to_old_ones_army(kind: i32) -> bool {
    matches!(
        kind,
        552 | 553 | 554 | 561 | 562 | 563 | 555 | 556 | 557 | 558 | 559 | 560 | 576 | 577 | 568 | 569 | 566 | 567 | 570 | 571 | 572 | 573
            | 548 | 549 | 564 | 565 | 574 | 575 | 551 | 578
    )
}

/// XNA `Rectangle.Intersects` for the scan: the screen rectangle against the NPC's square of half-size `radius` around its
/// centre (`new Rectangle((int)(x + (float)(w / 2)) - r, (int)(y + (float)(h / 2)) - r, r * 2, r * 2)`).
pub fn npc_intersects_screen(scene: &MusicScene, npc: &SceneNpc, radius: i32) -> bool {
    let (sx, sy) = (scene.screen_position.x as i32, scene.screen_position.y as i32);
    let (sw, sh) = (scene.screen_width, scene.screen_height);
    let vx = (npc.x + (npc.width / 2) as f32) as i32 - radius;
    let vy = (npc.y + (npc.height / 2) as f32) as i32 - radius;
    let vw = radius * 2;
    let vh = radius * 2;
    vx < sx + sw && sx < vx + vw && vy < sy + sh && sy < vy + vh
}
