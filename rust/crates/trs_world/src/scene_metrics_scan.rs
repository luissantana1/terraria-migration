//! The scan of `SceneMetrics` (plan 70, 8h6c): `Scan`, `ScanTiles`, `ScanOnScreenTiles`, `AggregateTileCounts`,
//! `CalculateZones` (with `NPCSpawningFlagsForDualDungeons`), `ScanNPCPositions`, `AddPlayerEffects` and
//! `UpdateOreFinder` (`SceneMetrics.cs` 313-900). The data and the call site are `scene_metrics.rs`.
//!
//! Differences from vanilla: none in the arithmetic. A tile type or NPC type past the vanilla content count grows the
//! count table instead of throwing (PLATFORM_ARCHITECTURE.md section 10 rule 1); a banner index outside
//! `NPCBannerBuff` is skipped (vanilla would throw).

use crate::scene_metrics::*;
use crate::tables::{main as tbl_main, tile_sets, wall_sets};
use crate::Tile;

/// `WorldGen.oceanDepths(x, y)` (WorldGen.cs 11002), with `oceanLevel` (4364).
pub fn ocean_depths(world: &SceneWorld, max_tiles_x: i32, x: i32, y: i32) -> bool {
    let ocean_level = (world.world_surface + world.rock_layer) / 2.0 + 40.0;
    if y as f64 > ocean_level {
        return false;
    }
    x < BEACH_DISTANCE || x > max_tiles_x - BEACH_DISTANCE
}

/// `WorldGen.IsSurfaceForAtmospherics(Point)` (WorldGen.cs 11015).
pub fn is_surface_for_atmospherics(world: &SceneWorld, max_tiles_y: i32, tile_y: i32) -> bool {
    if world.remix_world {
        if tile_y as f64 > world.rock_layer {
            return tile_y < max_tiles_y - 350;
        }
        return false;
    }
    tile_y as f64 <= world.world_surface
}

/// `WorldGen.SolidTile3(int, int)` (WorldGen.cs 71241): in the world with a one-tile border, active, solid, not solid-top.
fn solid_tile3(tiles: &dyn TileView, x: i32, y: i32) -> bool {
    if !in_world(tiles, x, y, 1) {
        return false;
    }
    match tiles.tile(x, y) {
        None => false,
        Some(t) => t.nactive() && tbl_main::TILE_SOLID.has(t.tile_type as u32) && !tbl_main::TILE_SOLID_TOP.has(t.tile_type as u32),
    }
}

/// `NPCSpawningFlagsForDualDungeons` (NPCSpawningFlagsForDualDungeons.cs).
#[derive(Clone, Copy, Debug, Default)]
struct DualDungeonFlags {
    zone_dungeon: bool,
    zone_snow: bool,
    zone_glowshroom: bool,
    zone_corrupt: bool,
    zone_crimson: bool,
    zone_jungle: bool,
    zone_hallow: bool,
    zone_lihzhard_temple: bool,
    zone_underground_desert: bool,
}

impl DualDungeonFlags {
    /// `CanScan(x, y)` (22).
    fn can_scan(tiles: &dyn TileView, x: i32, y: i32) -> bool {
        if !solid_tile3(tiles, x, y) {
            return false;
        }
        let t = tiles.tile(x, y).map(|t| t.tile_type).unwrap_or(0);
        if tile_sets::BOULDERS.has(t as u32) {
            return false;
        }
        if t == 48 || t == 137 || t == 232 {
            return false;
        }
        true
    }

    /// `ScanZonesFor(x, y)` (38). `DungeonGenerationStyles.Cavern.BrickWallType` is 349 and `Temple.BrickWallType` is 87
    /// (`DungeonGenerationStyles.cs` 192 and 646); `WallIsInStyle(w)` with its defaults is `w == BrickWallType`.
    fn scan_zones_for(&mut self, rock_layer: f64, tiles: &dyn TileView, x: i32, y: i32) -> bool {
        let t = tiles.tile(x, y).map(|t| t.tile_type).unwrap_or(0);
        let wall = get_tile_safely(tiles, x, y - 1).wall;
        let mut result = false;
        match t {
            109 | 110 | 113 | 116 | 117 | 118 | 164 | 385 | 402 | 403 | 492 => {
                self.zone_hallow = true;
                result = true;
            }
            147 | 148 | 161 | 162 | 206 | 224 => {
                self.zone_snow = true;
                result = true;
            }
            60 | 61 | 62 | 74 | 225 | 383 | 384 => {
                self.zone_jungle = true;
                result = true;
            }
            59 | 120 => {
                if wall > 0 && wall_sets::DUAL_DUNGEONS_JUNGLE_BIOME_WALLS.has(wall as u32) {
                    self.zone_jungle = true;
                    result = true;
                }
            }
            1 | 38 => {
                if wall > 0 && wall == 349 {
                    result = true;
                }
            }
            191 => result = true,
            23 | 24 | 25 | 32 | 112 | 398 | 400 | 474 | 661 => {
                self.zone_corrupt = true;
                result = true;
            }
            163 => {
                self.zone_snow = true;
                self.zone_corrupt = true;
                result = true;
            }
            200 => {
                self.zone_snow = true;
                self.zone_crimson = true;
                result = true;
            }
            195 | 199 | 201 | 203 | 234 | 352 | 399 | 401 | 662 => {
                self.zone_crimson = true;
                result = true;
            }
            41 | 43 | 44 | 481 | 482 | 483 => {
                if y as f64 > rock_layer {
                    self.zone_dungeon = true;
                }
                result = true;
            }
            226 => {
                self.zone_lihzhard_temple = true;
                result = true;
            }
            70 | 71 | 72 | 528 => {
                self.zone_glowshroom = true;
                result = true;
            }
            _ => {}
        }
        if t == 123 && wall > 0 {
            if wall > 0 && wall == 349 {
                result = true;
            } else if wall_sets::DUAL_DUNGEONS_JUNGLE_BIOME_WALLS.has(wall as u32) {
                self.zone_jungle = true;
                result = true;
            } else if wall == 87 {
                self.zone_lihzhard_temple = true;
                result = true;
            }
        }
        match t {
            22 | 140 => {
                if wall == 69 || wall == 217 || wall == 220 || wall == 3 || wall == 233 {
                    self.zone_corrupt = true;
                    result = true;
                }
            }
            204 | 347 => {
                if wall == 81 || wall == 218 || wall == 221 || wall == 83 || wall == 77 {
                    self.zone_crimson = true;
                    result = true;
                }
            }
            53 | 112 | 116 | 234 | 396 | 397 | 398 | 399 | 400 | 401 | 402 | 403 => {
                if wall_sets::conversion::HARDENED_SAND.has(wall as u32) || wall_sets::conversion::SANDSTONE.has(wall as u32) || wall == 223 {
                    self.zone_underground_desert = true;
                    result = true;
                }
            }
            _ => {}
        }
        result
    }
}

/// `BannerSystem.BannerToItem(int)` (BannerSystem.cs 341).
pub fn banner_to_item(banner: i32) -> i32 {
    match banner {
        292 => 5673,
        291 => 5672,
        290 => 5651,
        289 => 5352,
        b if b >= 276 => 4965 + b - 276,
        b if b >= 274 => 4687 + b - 274,
        273 => 4602,
        b if b >= 267 => 4541 + b - 267,
        b if b >= 257 => 3837 + b - 257,
        b if b >= 252 => 3789 + b - 252,
        251 => 3780,
        b if b >= 249 => 3593 + b - 249,
        b if b >= 186 => 3390 + b - 186,
        b if b >= 88 => 2897 + b - 88,
        b => 1615 + b - 1,
    }
}

/// `ItemID.Sets.BannerStrength[item].Enabled`: the set's default is `new BannerEffect(1f)` and its ten overrides are
/// `BannerEffect.Reduced` (0.2f); `Enabled` is `strength != 0f`, so it is true for every item (nothing sets `None`).
fn banner_strength_enabled(_item: i32) -> bool {
    true
}

impl SceneMetrics {
    /// `Scan(settings)` (SceneMetrics.cs 332). `world.game_update_count` is `Main.GameUpdateCount`. Returns whether a scan ran
    /// (vanilla skips a second scan in the same tick at the same centre).
    pub fn scan(&mut self, tiles: &dyn TileView, world: &SceneWorld, npcs: &[ScanNpc], settings: &ScanSettings) -> bool {
        if self.last_scan_time == world.game_update_count && self.center == settings.biome_scan_center_position_in_world {
            return false;
        }
        self.reset();
        self.last_scan_time = world.game_update_count;
        self.center = settings.biome_scan_center_position_in_world;
        // `Center.ToTileCoordinates().ClampedInWorld()`: `(int)v >> 4`, then Clamp(x, 0, maxTilesX - 1) and Clamp(y, 0,
        // maxTilesX - 1) (Utils.cs 1959 clamps Y against maxTilesX too; ported as written).
        let max_x = tiles.max_tiles_x();
        self.tile_center = Point {
            x: clamp_i32((self.center.x as i32) >> 4, 0, max_x - 1),
            y: clamp_i32((self.center.y as i32) >> 4, 0, max_x - 1),
        };
        self.scan_tiles(tiles, world);
        if let Some(area) = settings.visual_scan_area {
            self.scan_on_screen_tiles(tiles, area);
        }
        if settings.scan_npc_positions {
            self.scan_npc_positions(npcs);
        }
        self.aggregate_tile_counts(world);
        self.calculate_zones(tiles, world);
        if let Some(p) = settings.perspective_player {
            self.add_player_effects(&p);
        }
        self.can_play_credits_roll = self.active_music_box == 85;
        true
    }

    fn bump_tile_count(&mut self, t: u16) {
        let i = t as usize;
        if i >= self.tile_counts.len() {
            self.tile_counts.resize(i + 1, 0);
        }
        self.tile_counts[i] += 1;
    }

    fn count(&self, t: usize) -> i32 {
        self.tile_counts.get(t).copied().unwrap_or(0)
    }

    /// `ScanTiles` (SceneMetrics.cs 359).
    fn scan_tiles(&mut self, tiles: &dyn TileView, world: &SceneWorld) {
        let rect = clamp_to_world(centered_rectangle_point(self.tile_center, ZONE_SCAN_SIZE), tiles.max_tiles_x(), tiles.max_tiles_y());
        for i in rect.left()..rect.right() {
            for j in rect.top()..rect.bottom() {
                let Some(&tile) = tiles.tile(i, j) else { continue };
                if !tile.active() {
                    if tile.liquid > 0 {
                        self.liquid_counts[tile.liquid_type() as usize] += 1;
                    }
                    continue;
                }
                let ty = tile.tile_type;
                self.bump_tile_count(ty);
                if SceneMetrics::is_desert_biome_sand(ty) && ocean_depths(world, tiles.max_tiles_x(), i, j) {
                    self.ocean_sand_tile_count += 1;
                }
                if tile_sets::CAMPFIRES.has(ty as u32) && tile.frame_y < 36 {
                    self.has_campfire = true;
                }
                if ty == 49 && tile.frame_x < 18 {
                    self.water_candle_count += 1;
                }
                if ty == 372 && tile.frame_x < 18 {
                    self.peace_candle_count += 1;
                }
                if ty == 646 && tile.frame_x < 18 {
                    self.shadow_candle_count += 1;
                }
                if ty == 405 && tile.frame_x < 54 {
                    self.has_campfire = true;
                }
                if ty == 506 && tile.frame_x < 72 {
                    self.has_cat_bast = true;
                }
                if ty == 42 && tile.frame_y >= 324 && tile.frame_y <= 358 {
                    self.has_heart_lantern = true;
                }
                if ty == 42 && tile.frame_y >= 252 && tile.frame_y <= 286 {
                    self.has_star_in_bottle = true;
                }
                if ty == 91 {
                    self.scan_banner(&tile);
                }
                self.update_ore_finder(Point { x: i, y: j }, &tile);
            }
        }
    }

    /// The `tile.type == 91` block of `ScanTiles` (SceneMetrics.cs 417-456).
    fn scan_banner(&mut self, tile: &Tile) {
        let fx = tile.frame_x as i32;
        let mut num = fx / 18;
        let mut num2 = tile.frame_y as i32;
        while num2 >= 54 {
            num += 111;
            num2 -= 54;
        }
        let mut flag = false;
        if (tile.frame_x < 396 && tile.frame_y < 54) || num == 311 || num == 312 {
            flag = true;
        }
        if !flag {
            let mut num3 = fx / 18 - 21;
            let mut num4 = tile.frame_y as i32;
            while num4 >= 54 {
                num3 += 90;
                num3 += 21;
                num4 -= 54;
            }
            if num >= 311 {
                num3 -= 1;
            }
            if num >= 312 {
                num3 -= 1;
            }
            let num5 = banner_to_item(num3);
            if num5 >= 0 && num5 < ITEM_COUNT && banner_strength_enabled(num5) {
                if let Some(slot) = usize::try_from(num3).ok().and_then(|i| self.npc_banner_buff.get_mut(i)) {
                    *slot = true;
                    self.has_banner = true;
                }
            }
        }
    }

    /// `ScanOnScreenTiles` (SceneMetrics.cs 458).
    fn scan_on_screen_tiles(&mut self, tiles: &dyn TileView, area: Rect) {
        let area = clamp_to_world(area, tiles.max_tiles_x(), tiles.max_tiles_y());
        for i in area.left()..area.right() {
            for j in area.top()..area.bottom() {
                let Some(&tile) = tiles.tile(i, j) else { continue };
                if !tile.active() {
                    continue;
                }
                if tile.tile_type == 104 {
                    self.has_clock = true;
                }
                let (fx, fy) = (tile.frame_x as i32, tile.frame_y as i32);
                match tile.tile_type {
                    139 => {
                        if fx >= 36 {
                            let num = fy / 36;
                            if num == 100 {
                                self.music_box_silence = true;
                            } else {
                                self.active_music_box = num;
                            }
                        }
                    }
                    207 => {
                        if fy >= 72 {
                            self.active_fountain_color = match fx / 36 {
                                0 => 0,
                                1 => 12,
                                2 => 3,
                                3 => 5,
                                4 => 2,
                                5 => 10,
                                6 => 4,
                                7 => 9,
                                8 => 8,
                                9 => 6,
                                _ => -1,
                            };
                        }
                    }
                    410 => {
                        if fy >= 56 {
                            self.active_monolith_type = fx / 36;
                        }
                    }
                    509 => {
                        if fy >= 56 {
                            self.active_monolith_type = 4;
                        }
                    }
                    480 => {
                        if fy >= 54 {
                            self.blood_moon_monolith = true;
                        }
                    }
                    657 => {
                        if fy >= 54 {
                            self.echo_monolith = true;
                        }
                    }
                    658 => self.shimmer_monolith_state = fy / 54,
                    720 => {
                        if fy >= 54 {
                            self.crt_monolith = true;
                        }
                    }
                    721 => {
                        if fy >= 54 {
                            self.retro_monolith = true;
                        }
                    }
                    725 => {
                        if fy >= 54 {
                            self.noir_monolith = true;
                        }
                    }
                    733 => {
                        if fy >= 54 {
                            self.radio_thing_monolith = true;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// `AggregateTileCounts` (SceneMetrics.cs 591).
    fn aggregate_tile_counts(&mut self, world: &SceneWorld) {
        let mut num = -10;
        if world.infected_seed {
            num *= 3;
        }
        let c = |m: &SceneMetrics, t: usize| m.count(t);
        if c(self, 27) > 0 {
            self.has_sunflower = true;
        }
        if c(self, 567) > 0 {
            self.has_garden_gnome = true;
        }
        self.shimmer_tile_count = self.liquid_counts[3];
        self.honey_block_count = c(self, 229);
        self.holy_tile_count = c(self, 109) + c(self, 492) + c(self, 110) + c(self, 113) + c(self, 117) + c(self, 116) + c(self, 164) + c(self, 403) + c(self, 402);
        self.snow_tile_count = c(self, 147) + c(self, 148) + c(self, 161) + c(self, 162) + c(self, 164) + c(self, 163) + c(self, 200);
        if world.remix_world {
            self.jungle_tile_count = c(self, 60) + c(self, 61) + c(self, 62) + c(self, 74) + c(self, 225);
            self.evil_tile_count = c(self, 23) + c(self, 661) + c(self, 24) + c(self, 25) + c(self, 32) + c(self, 112) + c(self, 163) + c(self, 400) + c(self, 398) + c(self, 27) * num + c(self, 474);
            self.blood_tile_count = c(self, 199) + c(self, 662) + c(self, 201) + c(self, 203) + c(self, 200) + c(self, 401) + c(self, 399) + c(self, 234) + c(self, 352) + c(self, 27) * num + c(self, 195);
        } else {
            self.jungle_tile_count = c(self, 60) + c(self, 61) + c(self, 62) + c(self, 74) + c(self, 226) + c(self, 225);
            self.evil_tile_count = c(self, 23) + c(self, 661) + c(self, 24) + c(self, 25) + c(self, 32) + c(self, 112) + c(self, 163) + c(self, 400) + c(self, 398) + c(self, 27) * num;
            self.blood_tile_count = c(self, 199) + c(self, 662) + c(self, 201) + c(self, 203) + c(self, 200) + c(self, 401) + c(self, 399) + c(self, 234) + c(self, 352) + c(self, 27) * num;
        }
        self.mushroom_tile_count = c(self, 70) + c(self, 71) + c(self, 72) + c(self, 528);
        self.meteor_tile_count = c(self, 37);
        self.dungeon_tile_count = c(self, 41) + c(self, 43) + c(self, 44) + c(self, 481) + c(self, 482) + c(self, 483);
        self.sand_tile_count = c(self, 53) + c(self, 112) + c(self, 116) + c(self, 234) + c(self, 397) + c(self, 398) + c(self, 402) + c(self, 399) + c(self, 396) + c(self, 400) + c(self, 403) + c(self, 401);
        self.party_monolith_count = c(self, 455);
        self.graveyard_tile_count = c(self, 85);
        self.graveyard_tile_count -= c(self, 27) / 2;
        if c(self, 27) > 0 {
            self.has_sunflower = true;
        }
        if self.graveyard_tile_count > GRAVEYARD_TILE_MIN {
            self.has_sunflower = false;
        }
        if self.graveyard_tile_count < 0 {
            self.graveyard_tile_count = 0;
        }
        if self.holy_tile_count < 0 {
            self.holy_tile_count = 0;
        }
        if self.evil_tile_count < 0 {
            self.evil_tile_count = 0;
        }
        if self.blood_tile_count < 0 {
            self.blood_tile_count = 0;
        }
        let holy = self.holy_tile_count;
        self.holy_tile_count -= self.evil_tile_count;
        self.holy_tile_count -= self.blood_tile_count;
        self.evil_tile_count -= holy;
        self.blood_tile_count -= holy;
        if self.holy_tile_count < 0 {
            self.holy_tile_count = 0;
        }
        if self.evil_tile_count < 0 {
            self.evil_tile_count = 0;
        }
        if self.blood_tile_count < 0 {
            self.blood_tile_count = 0;
        }
        self.desert_sand_tile_count = 0.max(self.sand_tile_count - self.ocean_sand_tile_count);
    }

    /// `CalculateZones` (SceneMetrics.cs 673).
    fn calculate_zones(&mut self, tiles: &dyn TileView, world: &SceneWorld) {
        let (max_x, max_y) = (tiles.max_tiles_x(), tiles.max_tiles_y());
        let tc = self.tile_center;
        let tile_safely = get_tile_safely(tiles, tc.x, tc.y);
        let wall = tile_safely.wall;
        let ty = tc.y as f64;
        self.behind_backwall = wall > 0;
        self.zone_sky_height = ty <= world.world_surface * 0.3499999940395355;
        self.zone_overworld_height = ty <= world.world_surface && ty > world.world_surface * 0.3499999940395355;
        self.below_surface = ty > world.world_surface;
        self.zone_dirt_layer_height = ty <= world.rock_layer && ty > world.world_surface;
        self.zone_rock_layer_height = tc.y <= world.underworld_layer(max_y) && ty > world.rock_layer;
        self.zone_underworld_height = tc.y > world.underworld_layer(max_y);
        self.zone_corrupt = self.enough_tiles_for_corruption();
        self.zone_crimson = self.enough_tiles_for_crimson();
        self.zone_hallow = self.enough_tiles_for_hallow();
        self.zone_jungle = self.enough_tiles_for_jungle() && !self.zone_underworld_height;
        self.zone_snow = self.enough_tiles_for_snow(world);
        self.zone_desert = self.enough_tiles_for_desert(world);
        self.zone_glowshroom = self.enough_tiles_for_glowing_mushroom();
        self.zone_meteor = self.enough_tiles_for_meteor();
        self.zone_graveyard = self.enough_tiles_for_graveyard();
        let mut num = world.world_surface;
        if world.drunk_world || !world.is_there_a_world_surface {
            num = num.max((world.dungeon_y + 40) as f64);
        }
        self.zone_dungeon = self.enough_tiles_for_dungeon() && ty > num && tbl_main::WALL_DUNGEON.has(wall as u32);
        self.zone_lihzhard_temple = wall == 87;
        self.zone_granite = wall == 184 || wall == 180;
        self.zone_marble = wall == 183 || wall == 178;
        self.zone_hive = wall == 108 || wall == 86;
        self.zone_gem_cave = (48..=53).contains(&wall);
        self.zone_beach = ocean_depths(world, max_x, tc.x, tc.y);
        self.zone_underground_desert = self.zone_desert && self.below_surface && SceneMetrics::is_desert_wall(wall) && !tbl_main::WALL_HOUSE.has(wall as u32);
        self.surface_atmospherics = is_surface_for_atmospherics(world, max_y, tc.y);
        if world.remix_world && self.zone_dungeon {
            self.surface_atmospherics = false;
        }
        self.zone_rain = world.raining && self.surface_atmospherics;
        self.zone_sandstorm = self.zone_desert && self.surface_atmospherics && world.sandstorm_happening;
        if self.zone_sandstorm {
            self.zone_rain = false;
        }
        self.underground_for_shimmering = ty > world.world_surface + 84.0 && tc.y < max_y - 396;
        self.zone_shimmer = self.enough_tiles_for_shimmer() && self.underground_for_shimmering && !self.zone_dungeon;
        self.zone_water_candle = self.water_candle_count > 0;
        self.zone_peace_candle = self.peace_candle_count > 0;
        self.zone_shadow_candle = self.shadow_candle_count > 0;
        if world.dual_dungeons_seed && self.below_surface && !self.zone_underworld_height {
            let mut f = DualDungeonFlags::default();
            let mut i = 0;
            while i < 300 && (!DualDungeonFlags::can_scan(tiles, tc.x, tc.y + i) || !f.scan_zones_for(world.rock_layer, tiles, tc.x, tc.y + i)) {
                i += 1;
            }
            self.zone_dungeon = f.zone_dungeon && tbl_main::WALL_DUNGEON.has(wall as u32);
            self.zone_snow = f.zone_snow;
            self.zone_glowshroom = f.zone_glowshroom;
            self.zone_corrupt = f.zone_corrupt;
            self.zone_crimson = f.zone_crimson;
            self.zone_jungle = f.zone_jungle;
            self.zone_hallow = f.zone_hallow;
            self.zone_lihzhard_temple = f.zone_lihzhard_temple;
            self.zone_underground_desert = f.zone_underground_desert && SceneMetrics::is_desert_wall(wall) && !tbl_main::WALL_HOUSE.has(wall as u32);
        }
    }

    /// `ScanNPCPositions` (SceneMetrics.cs 739). `Main.maxNPCs` is the slice length.
    fn scan_npc_positions(&mut self, npcs: &[ScanNpc]) {
        for n in npcs {
            if !n.active {
                continue;
            }
            let ni = n.kind.max(0) as usize;
            if ni >= self.closest_npc_position.len() {
                self.closest_npc_position.resize(ni + 1, Vec2f::ZERO);
            }
            let v = self.closest_npc_position[ni];
            let c = n.center();
            if v == Vec2f::ZERO || Vec2f::distance_squared(self.center, c) < Vec2f::distance_squared(self.center, v) {
                self.closest_npc_position[ni] = c;
            }
            if n.town_npc && centered_rectangle_vec(self.center, TOWN_NPC_RECT_SIZE).contains(Point { x: c.x as i32, y: c.y as i32 }) {
                self.town_npc_count += 1;
            }
        }
    }

    /// `AddPlayerEffects` (SceneMetrics.cs 759).
    fn add_player_effects(&mut self, player: &PerspectivePlayer) {
        self.perspective_player = Some(*player);
        if player.selected_item_type == 148 {
            self.zone_water_candle = true;
        }
        if player.selected_item_type == 3117 {
            self.zone_peace_candle = true;
        }
        if player.selected_item_type == 5322 {
            self.zone_shadow_candle = true;
        }
        if player.music_box >= 0 {
            self.active_music_box = player.music_box;
        }
        if player.music_box_silence {
            self.music_box_silence = true;
        }
        if player.happy_fun_torch_time {
            self.in_torch_god_minigame = true;
        }
    }

    /// `UpdateOreFinder` (SceneMetrics.cs 879).
    fn update_ore_finder(&mut self, pos: Point, tile: &Tile) {
        let num = SceneMetrics::ore_priority(tile.tile_type);
        if num <= 0 {
            return;
        }
        let num2 = if self.best_ore_type < 0 { -1 } else { SceneMetrics::ore_priority(self.best_ore_type as u16) };
        if num >= num2 && SceneMetrics::is_valid_for_ore_finder(tile) {
            let (dx, dy) = (pos.x - self.tile_center.x, pos.y - self.tile_center.y);
            let num3 = dx * dx + dy * dy;
            if num != num2 || num3 < self.best_ore_dist_sq {
                self.best_ore_type = tile.tile_type as i32;
                self.best_ore_position = pos;
                self.best_ore_dist_sq = num3;
            }
        }
    }
}
