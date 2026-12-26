//! `SceneMetrics` (plan 70, 8h6c; `Terraria/SceneMetrics.cs`, `SceneMetricsScanSettings.cs`): the zone scan around a point,
//! its tile counts and flags, the music box the scan finds, and the call site of `Main.UpdateSceneMetrics`
//! (`Main.cs` 63890-63925). One port serves the music rules (`scene_metrics_music`) and the presentation stand-ins
//! (plan 70 decision g4; the list is in plan 70 "8h6c status").
//!
//! The scan itself is `scene_metrics_scan.rs`. It reads the client's tile grid through [`TileView`] (read-only; [`World`]
//! implements it) and takes what is not in the grid as caller structs: [`SceneWorld`] (`Main` and `WorldGen` statics),
//! [`ScanNpc`] (the `Main.npc` rows the scan reads) and [`PerspectivePlayer`] (the player fields `AddPlayerEffects`
//! reads). Nothing here is sim state and nothing is sent: the client keeps one [`SceneMetricsHost`] (the two
//! `SceneMetrics` objects of `Main`).
//!
//! Integer and float semantics are C#'s: the tile centre is `(int)v >> 4`, the scan rectangle is
//! `CenteredRectangle(Point, Point)` with integer halving, NPC distances are `f32` sums of squares in vanilla's order.

use crate::tables::{main as tbl_main, tile_sets, wall_sets};
use crate::{Tile, World};

/// `SceneMetrics.AssumedConstantScreenSize` (SceneMetrics.cs 12).
pub const ASSUMED_CONSTANT_SCREEN_SIZE: (i32, i32) = (1920, 1200);
/// `SceneMetrics.ZoneScanPadding` (14).
pub const ZONE_SCAN_PADDING: i32 = 25;
/// `SceneMetrics.ZoneScanSize` (16): `(1920 / 16 + 25 * 2 - 1, 1200 / 16 + 25 * 2 - 1)` = (169, 124).
pub const ZONE_SCAN_SIZE: (i32, i32) = (
    ASSUMED_CONSTANT_SCREEN_SIZE.0 / 16 + ZONE_SCAN_PADDING * 2 - 1,
    ASSUMED_CONSTANT_SCREEN_SIZE.1 / 16 + ZONE_SCAN_PADDING * 2 - 1,
);
/// `SceneMetrics.TownNPCRectSize` (18): `AssumedConstantScreenSize.ToVector2() * 2f`.
pub const TOWN_NPC_RECT_SIZE: Vec2f = Vec2f { x: 3840.0, y: 2400.0 };
/// `SceneMetrics.NPCEventZoneRadius` (SceneMetrics.cs 130).
pub const NPC_EVENT_ZONE_RADIUS: i32 = 4000;
/// `BannerSystem.MaxBannerTypes` (BannerSystem.cs 124); the length of `NPCBannerBuff`.
pub const MAX_BANNER_TYPES: usize = 293;
/// `ItemID.Count` (ItemID.cs 13938); the length of `ItemID.Sets.BannerStrength`.
pub const ITEM_COUNT: i32 = 6196;
/// `WorldGen.beachDistance` (WorldGen.cs 4071), read by `WorldGen.oceanDepths`.
pub const BEACH_DISTANCE: i32 = 380;

// The thresholds (SceneMetrics.cs 24-64). They are `static int` fields in C# and nothing assigns them.
pub const SHIMMER_TILE_THRESHOLD: i32 = 300;
pub const CORRUPTION_TILE_THRESHOLD: i32 = 300;
pub const CORRUPTION_TILE_MAX: i32 = 1000;
pub const CRIMSON_TILE_THRESHOLD: i32 = 300;
pub const CRIMSON_TILE_MAX: i32 = 1000;
pub const HALLOW_TILE_THRESHOLD: i32 = 125;
pub const HALLOW_TILE_MAX: i32 = 600;
pub const JUNGLE_TILE_THRESHOLD: i32 = 140;
pub const JUNGLE_TILE_MAX: i32 = 700;
pub const SNOW_TILE_NORMAL_THRESHOLD: i32 = 1500;
pub const SNOW_TILE_SKYBLOCK_THRESHOLD: i32 = 300;
pub const SNOW_TILE_MAX: i32 = 6000;
pub const DESERT_TILE_NORMAL_THRESHOLD: i32 = 1500;
pub const DESERT_TILE_SKYBLOCK_THRESHOLD: i32 = 300;
pub const MUSHROOM_TILE_THRESHOLD: i32 = 100;
pub const MUSHROOM_TILE_MAX: i32 = 160;
pub const METEOR_TILE_THRESHOLD: i32 = 75;
pub const DUNGEON_TILE_THRESHOLD: i32 = 250;
pub const GRAVEYARD_TILE_MAX: i32 = 36;
pub const GRAVEYARD_TILE_MIN: i32 = 16;
pub const GRAVEYARD_TILE_THRESHOLD: i32 = 28;

/// XNA `Vector2` as the scan uses it (float components).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2f {
    pub x: f32,
    pub y: f32,
}

impl Vec2f {
    pub const ZERO: Vec2f = Vec2f { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Vec2f {
        Vec2f { x, y }
    }

    /// `Vector2.DistanceSquared` (FNA: `dx * dx + dy * dy` in float).
    pub fn distance_squared(a: Vec2f, b: Vec2f) -> f32 {
        let (dx, dy) = (a.x - b.x, a.y - b.y);
        dx * dx + dy * dy
    }

    /// `Vector2.Distance` (`(float)Math.Sqrt(DistanceSquared)`).
    pub fn distance(a: Vec2f, b: Vec2f) -> f32 {
        (Vec2f::distance_squared(a, b) as f64).sqrt() as f32
    }
}

/// XNA `Point`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// XNA `Rectangle` (integers; `Right` is `X + Width`, `Bottom` is `Y + Height`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect { x, y, width, height }
    }
    pub fn left(&self) -> i32 {
        self.x
    }
    pub fn right(&self) -> i32 {
        self.x + self.width
    }
    pub fn top(&self) -> i32 {
        self.y
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }
    /// `Rectangle.Contains(Point)`.
    pub fn contains(&self, p: Point) -> bool {
        self.x <= p.x && p.x < self.x + self.width && self.y <= p.y && p.y < self.y + self.height
    }
    /// `Rectangle.Inflate(h, v)`.
    pub fn inflate(&mut self, h: i32, v: i32) {
        self.x -= h;
        self.y -= v;
        self.width += h * 2;
        self.height += v * 2;
    }
}

/// `Utils.Clamp<T>` (Utils.cs 223): the max test comes first.
pub fn clamp_i32(value: i32, min: i32, max: i32) -> i32 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

/// `Utils.CenteredRectangle(Point center, Point size)` (Utils.cs 966): integer halving.
pub fn centered_rectangle_point(center: Point, size: (i32, i32)) -> Rect {
    Rect::new(center.x - size.0 / 2, center.y - size.1 / 2, size.0, size.1)
}

/// `Utils.CenteredRectangle(Vector2 center, Vector2 size)` (Utils.cs 961): float halving, then `(int)` casts.
pub fn centered_rectangle_vec(center: Vec2f, size: Vec2f) -> Rect {
    Rect::new((center.x - size.x / 2.0) as i32, (center.y - size.y / 2.0) as i32, size.x as i32, size.y as i32)
}

/// `Main.GetAreaToLight()` (Main.cs 65308) for the camera the caller has: `Camera.ScaledPosition` and `ScaledSize`
/// (or the unscaled pair when `Lighting.UsingNewLighting` is off; the caller passes the right pair).
pub fn area_to_light(position: Vec2f, size: Vec2f) -> Rect {
    let num = (position.x / 16.0).floor() as i32 - 1;
    let num2 = ((position.x + size.x) / 16.0).floor() as i32 + 2;
    let num3 = (position.y / 16.0).floor() as i32 - 1;
    let num4 = ((position.y + size.y) / 16.0).floor() as i32 + 2;
    Rect::new(num, num3, num2 - num, num4 - num3)
}

/// `WorldUtils.ClampToWorld(rect, 0)` (WorldUtils.cs 9).
pub fn clamp_to_world(r: Rect, max_tiles_x: i32, max_tiles_y: i32) -> Rect {
    let num = 0.max(r.left().min(max_tiles_x));
    let num2 = 0.max(r.top().min(max_tiles_y));
    let num3 = 0.max(r.right().min(max_tiles_x));
    let num4 = 0.max(r.bottom().min(max_tiles_y));
    Rect::new(num, num2, num3 - num, num4 - num2)
}

/// Read-only access to the client's tile grid (`Main.tile[x, y]`, `Main.maxTilesX`, `Main.maxTilesY`).
pub trait TileView {
    fn max_tiles_x(&self) -> i32;
    fn max_tiles_y(&self) -> i32;
    /// `Main.tile[x, y]`; `None` is vanilla's null tile (and any index outside the grid, which vanilla would throw on).
    fn tile(&self, x: i32, y: i32) -> Option<&Tile>;
}

impl TileView for World {
    fn max_tiles_x(&self) -> i32 {
        self.width as i32
    }
    fn max_tiles_y(&self) -> i32 {
        self.height as i32
    }
    fn tile(&self, x: i32, y: i32) -> Option<&Tile> {
        if self.in_bounds(x, y) {
            Some(World::tile(self, x, y))
        } else {
            None
        }
    }
}

/// `WorldGen.InWorld(x, y, fluff)` (WorldGen.cs 9653).
pub fn in_world(tiles: &dyn TileView, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= tiles.max_tiles_x() - fluff || y < fluff || y >= tiles.max_tiles_y() - fluff)
}

/// `Framing.GetTileSafely(x, y)` (Framing.cs 426): a default tile outside the world and for a null tile.
pub fn get_tile_safely(tiles: &dyn TileView, x: i32, y: i32) -> Tile {
    if !in_world(tiles, x, y, 0) {
        return Tile::default();
    }
    tiles.tile(x, y).copied().unwrap_or_default()
}

/// The `Main` and `WorldGen` statics the scan reads that are not in the tile grid (caller inputs; each with its C# line).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneWorld {
    /// `Main.worldSurface`, `Main.rockLayer` (CalculateZones 673-679; `oceanDepths`, `IsSurfaceForAtmospherics`).
    pub world_surface: f64,
    pub rock_layer: f64,
    /// `Main.dungeonY` (CalculateZones, the `num` line), `Main.drunkWorld`, `Main.isThereAWorldSurface`.
    pub dungeon_y: i32,
    pub drunk_world: bool,
    pub is_there_a_world_surface: bool,
    /// `Main.remixWorld`, `Main.infectedSeed` (AggregateTileCounts), `Main.dualDungeonsSeed` (CalculateZones).
    pub remix_world: bool,
    pub infected_seed: bool,
    pub dual_dungeons_seed: bool,
    /// `Main.raining` (`ZoneRain`), `Sandstorm.Happening` (`ZoneSandstorm`).
    pub raining: bool,
    pub sandstorm_happening: bool,
    /// `WorldGen.Skyblock.lowTiles` (the snow and desert thresholds).
    pub skyblock_low_tiles: bool,
    /// `Main.GameUpdateCount` (the re-scan guard of `Scan`).
    pub game_update_count: u32,
}

impl SceneWorld {
    /// A normal world: `isThereAWorldSurface` true, every flag off, update count 0.
    pub fn new(world_surface: f64, rock_layer: f64) -> SceneWorld {
        SceneWorld {
            world_surface,
            rock_layer,
            dungeon_y: 0,
            drunk_world: false,
            is_there_a_world_surface: true,
            remix_world: false,
            infected_seed: false,
            dual_dungeons_seed: false,
            raining: false,
            sandstorm_happening: false,
            skyblock_low_tiles: false,
            game_update_count: 0,
        }
    }

    /// `Main.UnderworldLayer` (Main.cs 2886): `maxTilesY - 200`.
    pub fn underworld_layer(&self, max_tiles_y: i32) -> i32 {
        max_tiles_y - 200
    }
}

/// What the scan reads of `Main.npc[i]` (ScanNPCPositions): `active`, `type`, `townNPC`, and the centre
/// (`Entity.Center`: `position + (width / 2f, height / 2f)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScanNpc {
    pub active: bool,
    pub kind: i32,
    pub town_npc: bool,
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
}

impl ScanNpc {
    /// `Entity.Center` (Entity.cs 54).
    pub fn center(&self) -> Vec2f {
        Vec2f::new(self.x + self.width as f32 / 2.0, self.y + self.height as f32 / 2.0)
    }
}

/// The player fields `AddPlayerEffects` reads (and the one the NPC hover reads): `inventory[selectedItem].type`, `musicBox`,
/// `musicBoxSilence`, `happyFunTorchTime`, `detectCreature`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerspectivePlayer {
    pub selected_item_type: i32,
    pub music_box: i32,
    pub music_box_silence: bool,
    pub happy_fun_torch_time: bool,
    pub detect_creature: bool,
}

impl Default for PerspectivePlayer {
    /// A fresh `Player` as `ResetEffects` leaves it: no item, `musicBox` -1 (Player.cs 17102).
    fn default() -> Self {
        PerspectivePlayer { selected_item_type: 0, music_box: -1, music_box_silence: false, happy_fun_torch_time: false, detect_creature: false }
    }
}

/// `SceneMetricsScanSettings` (SceneMetricsScanSettings.cs).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScanSettings {
    pub visual_scan_area: Option<Rect>,
    pub biome_scan_center_position_in_world: Vec2f,
    pub scan_npc_positions: bool,
    pub perspective_player: Option<PerspectivePlayer>,
}

/// What `Player.ApplyMusicBox(Item)` (Player.cs 16109-16417) does for one item type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicBoxEffect {
    /// The item is not a music box: no change.
    None,
    /// `musicBox = n` (0..=99).
    Box(i32),
    /// `musicBoxSilence = true` (item 6146).
    Silence,
}

/// The single-item rows of `ApplyMusicBox` (Player.cs 16120-16411), `(item type, musicBox)`. The two ranges (562-574 to
/// 0-12 and 1596-1609 to 13-26) are in [`music_box_for_item`].
pub static MUSIC_BOX_ITEMS: &[(i32, i32)] = &[
    (1610, 27), (1963, 28), (1964, 29), (1965, 30), (2742, 31), (3044, 32), (3235, 33), (3236, 34), (3237, 35), 
    (3370, 36), (3371, 37), (3796, 38), (3869, 39), (4082, 40), (4078, 41), (4079, 42), (4077, 43), (4080, 44), 
    (4081, 45), (4237, 46), (4356, 47), (4357, 48), (4358, 49), (4421, 50), (4606, 51), (4979, 52), (4985, 53), 
    (4990, 54), (4991, 55), (4992, 56), (5006, 57), (5014, 58), (5015, 59), (5016, 60), (5017, 61), (5018, 62), 
    (5019, 63), (5020, 64), (5021, 65), (5022, 66), (5023, 67), (5024, 68), (5025, 69), (5026, 70), (5027, 71), 
    (5028, 72), (5029, 73), (5030, 74), (5031, 75), (5032, 76), (5033, 77), (5034, 78), (5035, 79), (5036, 80), 
    (5037, 81), (5038, 82), (5039, 83), (5040, 84), (5044, 85), (5112, 86), (5362, 87), (5578, 88), (5538, 89), 
    (5579, 90), (5580, 91), (5539, 92), (5581, 93), (5582, 94), (5637, 95), (5638, 96), (5639, 97), (6144, 98), 
    (6145, 99)
];

/// `Player.ApplyMusicBox` (Player.cs 16109): the box an item type selects. The C# runs every `if` in order and the later
/// one wins, but no two rows share an item type, so the result is the single match.
pub fn music_box_for_item(item_type: i32) -> MusicBoxEffect {
    if (562..=574).contains(&item_type) {
        return MusicBoxEffect::Box(item_type - 562);
    }
    if (1596..=1609).contains(&item_type) {
        return MusicBoxEffect::Box(item_type - 1596 + 13);
    }
    if item_type == 6146 {
        return MusicBoxEffect::Silence;
    }
    match MUSIC_BOX_ITEMS.iter().find(|r| r.0 == item_type) {
        Some(r) => MusicBoxEffect::Box(r.1),
        None => MusicBoxEffect::None,
    }
}

/// The player's two music-box fields, as `ApplyMusicBox` writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerMusicBox {
    pub music_box: i32,
    pub music_box_silence: bool,
}

impl Default for PlayerMusicBox {
    /// `ResetEffects` (Player.cs 17102-17103): `musicBox = -1`, `musicBoxSilence = false`.
    fn default() -> Self {
        PlayerMusicBox { music_box: -1, music_box_silence: false }
    }
}

impl PlayerMusicBox {
    /// `ApplyMusicBox(currentItem)`; CALL 561 of the sim (`PLAYER_CALL_APPLY_MUSIC_BOX`) asks the host for this.
    pub fn apply_music_box(&mut self, item_type: i32) {
        match music_box_for_item(item_type) {
            MusicBoxEffect::Box(n) => self.music_box = n,
            MusicBoxEffect::Silence => self.music_box_silence = true,
            MusicBoxEffect::None => {}
        }
    }
}

/// `SceneMetrics`: every field and property of the class (SceneMetrics.cs), as plain data. The scan is in
/// `scene_metrics_scan.rs`. Fields vanilla only sets inside the scan are public for reading.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneMetrics {
    pub(crate) best_ore_dist_sq: i32,
    pub best_ore_type: i32,
    pub below_surface: bool,
    pub zone_sky_height: bool,
    pub zone_overworld_height: bool,
    pub zone_dirt_layer_height: bool,
    pub zone_rock_layer_height: bool,
    pub zone_underworld_height: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_hallow: bool,
    pub zone_jungle: bool,
    pub zone_snow: bool,
    pub zone_desert: bool,
    pub zone_glowshroom: bool,
    pub zone_meteor: bool,
    pub zone_graveyard: bool,
    pub zone_dungeon: bool,
    pub zone_lihzhard_temple: bool,
    pub zone_granite: bool,
    pub zone_marble: bool,
    pub zone_hive: bool,
    pub zone_gem_cave: bool,
    pub zone_beach: bool,
    pub zone_underground_desert: bool,
    pub zone_rain: bool,
    pub zone_sandstorm: bool,
    pub surface_atmospherics: bool,
    pub underground_for_shimmering: bool,
    pub zone_shimmer: bool,
    pub zone_water_candle: bool,
    pub zone_peace_candle: bool,
    pub zone_shadow_candle: bool,
    pub in_torch_god_minigame: bool,
    pub can_play_credits_roll: bool,
    /// `NPCBannerBuff` (length [`MAX_BANNER_TYPES`]) and `hasBanner`.
    pub npc_banner_buff: Vec<bool>,
    pub has_banner: bool,
    /// `ClosestNPCPosition[type]`; grows with the largest NPC type seen (no table sized by a content count).
    pub(crate) closest_npc_position: Vec<Vec2f>,
    pub(crate) tile_counts: Vec<i32>,
    pub(crate) liquid_counts: [i32; 4],
    pub last_scan_time: u32,
    pub center: Vec2f,
    pub tile_center: Point,
    pub best_ore_position: Point,
    pub shimmer_tile_count: i32,
    pub evil_tile_count: i32,
    pub holy_tile_count: i32,
    pub honey_block_count: i32,
    pub active_music_box: i32,
    pub music_box_silence: bool,
    pub sand_tile_count: i32,
    pub mushroom_tile_count: i32,
    pub snow_tile_count: i32,
    pub water_candle_count: i32,
    pub peace_candle_count: i32,
    pub shadow_candle_count: i32,
    pub party_monolith_count: i32,
    pub meteor_tile_count: i32,
    pub blood_tile_count: i32,
    pub jungle_tile_count: i32,
    pub dungeon_tile_count: i32,
    pub has_sunflower: bool,
    pub has_garden_gnome: bool,
    pub has_clock: bool,
    pub has_campfire: bool,
    pub has_star_in_bottle: bool,
    pub has_heart_lantern: bool,
    pub active_fountain_color: i32,
    pub active_monolith_type: i32,
    pub blood_moon_monolith: bool,
    pub moon_lord_monolith: bool,
    pub echo_monolith: bool,
    pub shimmer_monolith_state: i32,
    pub crt_monolith: bool,
    pub retro_monolith: bool,
    pub noir_monolith: bool,
    pub radio_thing_monolith: bool,
    pub has_cat_bast: bool,
    pub graveyard_tile_count: i32,
    pub desert_sand_tile_count: i32,
    pub ocean_sand_tile_count: i32,
    pub behind_backwall: bool,
    pub town_npc_count: i32,
    /// `PerspectivePlayer`: `None` is vanilla's `_dummyPlayer` (set by `Reset`).
    pub perspective_player: Option<PerspectivePlayer>,
}

impl Default for SceneMetrics {
    /// `new SceneMetrics()`: the constructor calls `Reset()` (SceneMetrics.cs 327-330).
    fn default() -> Self {
        SceneMetrics::new()
    }
}

impl SceneMetrics {
    pub fn new() -> SceneMetrics {
        let mut m = SceneMetrics {
            best_ore_dist_sq: i32::MAX,
            best_ore_type: -1,
            below_surface: false,
            zone_sky_height: false,
            zone_overworld_height: false,
            zone_dirt_layer_height: false,
            zone_rock_layer_height: false,
            zone_underworld_height: false,
            zone_corrupt: false,
            zone_crimson: false,
            zone_hallow: false,
            zone_jungle: false,
            zone_snow: false,
            zone_desert: false,
            zone_glowshroom: false,
            zone_meteor: false,
            zone_graveyard: false,
            zone_dungeon: false,
            zone_lihzhard_temple: false,
            zone_granite: false,
            zone_marble: false,
            zone_hive: false,
            zone_gem_cave: false,
            zone_beach: false,
            zone_underground_desert: false,
            zone_rain: false,
            zone_sandstorm: false,
            surface_atmospherics: false,
            underground_for_shimmering: false,
            zone_shimmer: false,
            zone_water_candle: false,
            zone_peace_candle: false,
            zone_shadow_candle: false,
            in_torch_god_minigame: false,
            can_play_credits_roll: false,
            npc_banner_buff: vec![false; MAX_BANNER_TYPES],
            has_banner: false,
            closest_npc_position: Vec::new(),
            tile_counts: vec![0; crate::tables::VANILLA_TILE_COUNT as usize],
            liquid_counts: [0; 4],
            last_scan_time: 0,
            center: Vec2f::ZERO,
            tile_center: Point::default(),
            best_ore_position: Point::default(),
            shimmer_tile_count: 0,
            evil_tile_count: 0,
            holy_tile_count: 0,
            honey_block_count: 0,
            active_music_box: -1,
            music_box_silence: false,
            sand_tile_count: 0,
            mushroom_tile_count: 0,
            snow_tile_count: 0,
            water_candle_count: 0,
            peace_candle_count: 0,
            shadow_candle_count: 0,
            party_monolith_count: 0,
            meteor_tile_count: 0,
            blood_tile_count: 0,
            jungle_tile_count: 0,
            dungeon_tile_count: 0,
            has_sunflower: false,
            has_garden_gnome: false,
            has_clock: false,
            has_campfire: false,
            has_star_in_bottle: false,
            has_heart_lantern: false,
            active_fountain_color: -1,
            active_monolith_type: -1,
            blood_moon_monolith: false,
            moon_lord_monolith: false,
            echo_monolith: false,
            shimmer_monolith_state: 0,
            crt_monolith: false,
            retro_monolith: false,
            noir_monolith: false,
            radio_thing_monolith: false,
            has_cat_bast: false,
            graveyard_tile_count: 0,
            desert_sand_tile_count: 0,
            ocean_sand_tile_count: 0,
            behind_backwall: false,
            town_npc_count: 0,
            perspective_player: None,
        };
        m.reset();
        m
    }

    /// `Reset()` (SceneMetrics.cs 793-877). Like vanilla's it leaves `Center` and `TileCenter` alone (the scan sets them)
    /// and clears `BestOrePosition`.
    pub fn reset(&mut self) {
        self.last_scan_time = u32::MAX;
        self.tile_counts.iter_mut().for_each(|c| *c = 0);
        self.liquid_counts = [0; 4];
        self.closest_npc_position.iter_mut().for_each(|p| *p = Vec2f::ZERO);
        self.sand_tile_count = 0;
        self.evil_tile_count = 0;
        self.blood_tile_count = 0;
        self.graveyard_tile_count = 0;
        self.desert_sand_tile_count = 0;
        self.mushroom_tile_count = 0;
        self.snow_tile_count = 0;
        self.holy_tile_count = 0;
        self.honey_block_count = 0;
        self.shimmer_tile_count = 0;
        self.meteor_tile_count = 0;
        self.jungle_tile_count = 0;
        self.dungeon_tile_count = 0;
        self.ocean_sand_tile_count = 0;
        self.has_campfire = false;
        self.has_sunflower = false;
        self.has_garden_gnome = false;
        self.has_star_in_bottle = false;
        self.has_heart_lantern = false;
        self.has_clock = false;
        self.has_cat_bast = false;
        self.active_music_box = -1;
        self.music_box_silence = false;
        self.water_candle_count = 0;
        self.peace_candle_count = 0;
        self.shadow_candle_count = 0;
        self.active_fountain_color = -1;
        self.active_monolith_type = -1;
        self.party_monolith_count = 0;
        self.blood_moon_monolith = false;
        self.moon_lord_monolith = false;
        self.echo_monolith = false;
        self.shimmer_monolith_state = 0;
        self.crt_monolith = false;
        self.retro_monolith = false;
        self.noir_monolith = false;
        self.radio_thing_monolith = false;
        self.behind_backwall = false;
        self.below_surface = false;
        self.zone_sky_height = false;
        self.zone_overworld_height = false;
        self.zone_dirt_layer_height = false;
        self.zone_rock_layer_height = false;
        self.zone_underworld_height = false;
        self.zone_corrupt = false;
        self.zone_crimson = false;
        self.zone_hallow = false;
        self.zone_jungle = false;
        self.zone_snow = false;
        self.zone_desert = false;
        self.zone_glowshroom = false;
        self.zone_meteor = false;
        self.zone_graveyard = false;
        self.zone_dungeon = false;
        self.zone_lihzhard_temple = false;
        self.zone_granite = false;
        self.zone_marble = false;
        self.zone_hive = false;
        self.zone_gem_cave = false;
        self.zone_beach = false;
        self.zone_underground_desert = false;
        self.surface_atmospherics = false;
        self.zone_rain = false;
        self.zone_sandstorm = false;
        self.underground_for_shimmering = false;
        self.zone_shimmer = false;
        self.zone_water_candle = false;
        self.zone_peace_candle = false;
        self.zone_shadow_candle = false;
        self.in_torch_god_minigame = false;
        self.npc_banner_buff.iter_mut().for_each(|b| *b = false);
        self.has_banner = false;
        self.can_play_credits_roll = false;
        self.best_ore_type = -1;
        self.best_ore_position = Point::default();
        self.best_ore_dist_sq = i32::MAX;
        self.town_npc_count = 0;
        self.perspective_player = None;
    }

    /// `TileCountOf(int)` and `GetTileCount(ushort)`: the number of active tiles of a type in the last scan.
    pub fn tile_count_of(&self, tile_type: i32) -> i32 {
        usize::try_from(tile_type).ok().and_then(|i| self.tile_counts.get(i)).copied().unwrap_or(0)
    }

    /// `ClosestNPCPosition[type]` (zero when none).
    pub fn closest_npc_position(&self, npc_type: i32) -> Vec2f {
        usize::try_from(npc_type).ok().and_then(|i| self.closest_npc_position.get(i)).copied().unwrap_or(Vec2f::ZERO)
    }

    /// `AnyNPCs(int)` (SceneMetrics.cs 322).
    pub fn any_npcs(&self, npc_type: i32) -> bool {
        self.closest_npc_position(npc_type) != Vec2f::ZERO
    }

    /// `SnowTileThreshold` (SceneMetrics.cs 159).
    pub fn snow_tile_threshold(world: &SceneWorld) -> i32 {
        if world.skyblock_low_tiles {
            SNOW_TILE_SKYBLOCK_THRESHOLD
        } else {
            SNOW_TILE_NORMAL_THRESHOLD
        }
    }

    /// `DesertTileThreshold` (171).
    pub fn desert_tile_threshold(world: &SceneWorld) -> i32 {
        if world.skyblock_low_tiles {
            DESERT_TILE_SKYBLOCK_THRESHOLD
        } else {
            DESERT_TILE_NORMAL_THRESHOLD
        }
    }

    pub fn enough_tiles_for_shimmer(&self) -> bool {
        self.shimmer_tile_count >= SHIMMER_TILE_THRESHOLD
    }
    pub fn enough_tiles_for_jungle(&self) -> bool {
        self.jungle_tile_count >= JUNGLE_TILE_THRESHOLD
    }
    pub fn enough_tiles_for_hallow(&self) -> bool {
        self.holy_tile_count >= HALLOW_TILE_THRESHOLD
    }
    pub fn enough_tiles_for_snow(&self, world: &SceneWorld) -> bool {
        self.snow_tile_count >= Self::snow_tile_threshold(world)
    }
    pub fn enough_tiles_for_glowing_mushroom(&self) -> bool {
        self.mushroom_tile_count >= MUSHROOM_TILE_THRESHOLD
    }
    pub fn enough_tiles_for_desert(&self, world: &SceneWorld) -> bool {
        self.desert_sand_tile_count >= Self::desert_tile_threshold(world)
    }
    pub fn enough_tiles_for_corruption(&self) -> bool {
        self.evil_tile_count >= CORRUPTION_TILE_THRESHOLD
    }
    pub fn enough_tiles_for_crimson(&self) -> bool {
        self.blood_tile_count >= CRIMSON_TILE_THRESHOLD
    }
    pub fn enough_tiles_for_meteor(&self) -> bool {
        self.meteor_tile_count >= METEOR_TILE_THRESHOLD
    }
    pub fn enough_tiles_for_dungeon(&self) -> bool {
        self.dungeon_tile_count >= DUNGEON_TILE_THRESHOLD
    }
    pub fn enough_tiles_for_graveyard(&self) -> bool {
        self.graveyard_tile_count >= GRAVEYARD_TILE_THRESHOLD
    }

    /// `WithinRangeOfNPC(type, range)` (SceneMetrics.cs 917).
    pub fn within_range_of_npc(&self, npc_type: i32, range: f64) -> bool {
        let v = self.closest_npc_position(npc_type);
        if v != Vec2f::ZERO {
            return Vec2f::distance_squared(self.center, v) as f64 <= range * range;
        }
        false
    }
    pub fn close_enough_to_solar_tower(&self) -> bool {
        self.within_range_of_npc(517, NPC_EVENT_ZONE_RADIUS as f64)
    }
    pub fn close_enough_to_vortex_tower(&self) -> bool {
        self.within_range_of_npc(422, NPC_EVENT_ZONE_RADIUS as f64)
    }
    pub fn close_enough_to_nebula_tower(&self) -> bool {
        self.within_range_of_npc(507, NPC_EVENT_ZONE_RADIUS as f64)
    }
    pub fn close_enough_to_stardust_tower(&self) -> bool {
        self.within_range_of_npc(493, NPC_EVENT_ZONE_RADIUS as f64)
    }
    pub fn close_enough_to_dd2_lane_portal(&self) -> bool {
        self.within_range_of_npc(549, NPC_EVENT_ZONE_RADIUS as f64)
    }

    /// `DistanceToMoonLord` (SceneMetrics.cs 291): `ClosestNPCPosition[398]`; `None` when the Moon Lord is not found.
    pub fn distance_to_moon_lord(&self) -> Option<f32> {
        let v = self.closest_npc_position(398);
        if v == Vec2f::ZERO {
            None
        } else {
            Some(Vec2f::distance(self.center, v))
        }
    }

    /// `MoonLordSkyIntensity` (SceneMetrics.cs 304): `1f - Utils.SmoothStep(3000f, 6000f, distance)`, where vanilla reads
    /// `Main.SceneMetrics` (the current object; the caller calls this on [`SceneMetricsHost::current`]).
    pub fn moon_lord_sky_intensity(&self) -> Option<f32> {
        self.distance_to_moon_lord().map(|d| 1.0 - smooth_step(3000.0, 6000.0, d))
    }

    /// `IsValidForOreFinder(Tile)` (SceneMetrics.cs 900).
    pub fn is_valid_for_ore_finder(t: &Tile) -> bool {
        if t.tile_type == 227 {
            return t.frame_x >= 272 && t.frame_x <= 374;
        }
        if t.tile_type == 129 {
            return t.frame_x >= 324;
        }
        true
    }

    /// `Main.tileOreFinderPriority[type]`.
    pub(crate) fn ore_priority(tile_type: u16) -> i32 {
        tbl_main::TILE_ORE_FINDER_PRIORITY.get(tile_type as u32)
    }

    /// `WallID.Sets.Conversion.Sandstone[w] || HardenedSand[w] || w == 223` (the underground-desert wall test).
    pub(crate) fn is_desert_wall(wall: u16) -> bool {
        wall_sets::conversion::SANDSTONE.has(wall as u32) || wall_sets::conversion::HARDENED_SAND.has(wall as u32) || wall == 223
    }

    /// `GetTileCount`.
    pub fn tile_count(&self, t: usize) -> i32 {
        self.tile_counts[t]
    }

    pub(crate) fn is_desert_biome_sand(t: u16) -> bool {
        tile_sets::IS_DESERT_BIOME_SAND.has(t as u32)
    }
}

/// `Utils.SmoothStep(float min, float max, float x)` (Utils.cs 126): `MathHelper.Clamp((x - min) / (max - min), 0, 1)`.
pub fn smooth_step(min: f32, max: f32, x: f32) -> f32 {
    ((x - min) / (max - min)).clamp(0.0, 1.0)
}

/// `Terraria.Player.UpdateBiomes` (Player.cs 16804-16851): the zone flags the player copies from `SceneMetrics`
/// (the "export" of a scan). `townNPCs`, the 25 zone bools, the five tower and army flags and the five height bands.
/// Not here: `HasGardenGnomeNearby` and `luckNeedsSync` (client player state), `behindBackWall` (the player's own centre
/// tile) and the achievement checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerZones {
    pub town_npcs: i32,
    pub zone_dungeon: bool,
    pub zone_lihzhard_temple: bool,
    pub zone_granite: bool,
    pub zone_marble: bool,
    pub zone_hive: bool,
    pub zone_gem_cave: bool,
    pub zone_underground_desert: bool,
    pub zone_shimmer: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_hallow: bool,
    pub zone_jungle: bool,
    pub zone_snow: bool,
    pub zone_desert: bool,
    pub zone_glowshroom: bool,
    pub zone_meteor: bool,
    pub zone_graveyard: bool,
    pub zone_water_candle: bool,
    pub zone_peace_candle: bool,
    pub zone_shadow_candle: bool,
    pub zone_beach: bool,
    pub zone_rain: bool,
    pub zone_sandstorm: bool,
    pub zone_tower_solar: bool,
    pub zone_tower_vortex: bool,
    pub zone_tower_nebula: bool,
    pub zone_tower_stardust: bool,
    pub zone_old_one_army: bool,
    pub zone_underworld_height: bool,
    pub zone_rock_layer_height: bool,
    pub zone_dirt_layer_height: bool,
    pub zone_overworld_height: bool,
    pub zone_sky_height: bool,
}

impl PlayerZones {
    pub fn from_scene(m: &SceneMetrics) -> PlayerZones {
        PlayerZones {
            town_npcs: m.town_npc_count,
            zone_dungeon: m.zone_dungeon,
            zone_lihzhard_temple: m.zone_lihzhard_temple,
            zone_granite: m.zone_granite,
            zone_marble: m.zone_marble,
            zone_hive: m.zone_hive,
            zone_gem_cave: m.zone_gem_cave,
            zone_underground_desert: m.zone_underground_desert,
            zone_shimmer: m.zone_shimmer,
            zone_corrupt: m.zone_corrupt,
            zone_crimson: m.zone_crimson,
            zone_hallow: m.zone_hallow,
            zone_jungle: m.zone_jungle,
            zone_snow: m.zone_snow,
            zone_desert: m.zone_desert,
            zone_glowshroom: m.zone_glowshroom,
            zone_meteor: m.zone_meteor,
            zone_graveyard: m.zone_graveyard,
            zone_water_candle: m.zone_water_candle,
            zone_peace_candle: m.zone_peace_candle,
            zone_shadow_candle: m.zone_shadow_candle,
            zone_beach: m.zone_beach,
            zone_rain: m.zone_rain,
            zone_sandstorm: m.zone_sandstorm,
            zone_tower_solar: m.close_enough_to_solar_tower(),
            zone_tower_vortex: m.close_enough_to_vortex_tower(),
            zone_tower_nebula: m.close_enough_to_nebula_tower(),
            zone_tower_stardust: m.close_enough_to_stardust_tower(),
            zone_old_one_army: m.close_enough_to_dd2_lane_portal(),
            zone_underworld_height: m.zone_underworld_height,
            zone_rock_layer_height: m.zone_rock_layer_height,
            zone_dirt_layer_height: m.zone_dirt_layer_height,
            zone_overworld_height: m.zone_overworld_height,
            zone_sky_height: m.zone_sky_height,
        }
    }
}

/// The inputs of `Main.UpdateSceneMetrics` (Main.cs 63890-63925) that are not tiles or NPCs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainUpdateInputs {
    /// `CaptureManager.Instance.IsCapturing` (63892): the whole call is skipped.
    pub is_capturing: bool,
    /// `GetObjectTrackingCameraPan(out trackedPosition, ..)` (64097): `Some(position)` when it returned true (spectating,
    /// a drone, a golf cart), `None` when it returned false.
    pub object_tracking_camera: Option<Vec2f>,
    /// `LocalPlayer.Center`, and the local player as a perspective player.
    pub local_center: Vec2f,
    pub local_player: PerspectivePlayer,
    /// `LocalPlayer.spectating >= 0` and `player[spectating]` as a perspective player.
    pub spectated_player: Option<PerspectivePlayer>,
    /// `GetAreaToLight()` inflated by (28, 28) (63904-63905): see [`area_to_light`] and [`Rect::inflate`].
    pub area_to_light_inflated: Rect,
}

/// `Main._playerSceneMetrics`, `Main._cameraSceneMetrics` and `_usingSeparateCameraSceneMetrics` (Main.cs 1318-1322, 2905-2916).
#[derive(Clone, Debug, Default)]
pub struct SceneMetricsHost {
    pub player: SceneMetrics,
    pub camera: SceneMetrics,
    pub using_separate_camera: bool,
}

impl SceneMetricsHost {
    /// `Main.SceneMetrics` (2907): the camera's object while a separate camera is in use, else the player's.
    pub fn current(&self) -> &SceneMetrics {
        if self.using_separate_camera {
            &self.camera
        } else {
            &self.player
        }
    }

    /// `Player.UpdateSceneMetrics` (Player.cs 16795): a scan of `Main.PlayerSceneMetrics` at the player's centre, NPC
    /// positions on, no visual area, no perspective player.
    pub fn player_update_scene_metrics(&mut self, tiles: &dyn TileView, world: &SceneWorld, npcs: &[ScanNpc], center: Vec2f) {
        self.player.scan(
            tiles,
            world,
            npcs,
            &ScanSettings { visual_scan_area: None, biome_scan_center_position_in_world: center, scan_npc_positions: true, perspective_player: None },
        );
    }

    /// `Main.UpdateSceneMetrics` (Main.cs 63890).
    pub fn main_update_scene_metrics(&mut self, tiles: &dyn TileView, world: &SceneWorld, npcs: &[ScanNpc], inp: &MainUpdateInputs) {
        if inp.is_capturing {
            return;
        }
        let mut perspective = inp.local_player;
        let tracked;
        self.using_separate_camera = inp.object_tracking_camera.is_some();
        if let Some(pos) = inp.object_tracking_camera {
            tracked = pos;
            self.player_update_scene_metrics(tiles, world, npcs, inp.local_center);
            if let Some(p) = inp.spectated_player {
                perspective = p;
            }
        } else {
            tracked = inp.local_center;
        }
        let settings = ScanSettings {
            visual_scan_area: Some(inp.area_to_light_inflated),
            biome_scan_center_position_in_world: tracked,
            scan_npc_positions: true,
            perspective_player: Some(perspective),
        };
        // `SceneMetrics.Scan(..)` is a call on the `Main.SceneMetrics` property, read after `_using..` was set.
        if self.using_separate_camera {
            self.camera.scan(tiles, world, npcs, &settings);
        } else {
            self.player.scan(tiles, world, npcs, &settings);
        }
    }

    /// The reset the main menu does (`menu.rs` 625: `_playerSceneMetrics.Reset()`, `_cameraSceneMetrics.Reset()`,
    /// `_usingSeparateCameraSceneMetrics = false`).
    pub fn reset_all(&mut self) {
        self.player.reset();
        self.camera.reset();
        self.using_separate_camera = false;
    }
}
