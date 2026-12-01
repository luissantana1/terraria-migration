//! The teleport search utilities (ABI 35 step 40b): `Utils.CheckForGoodTeleportationSpot` (pristine Utils.cs 518-649, with
//! CheckForGoodTeleportationSpot_CheckNoInvalidTiles 484-507) and `TeleportHelpers.RequestMagicConchTeleportPosition` (pristine
//! GameContent/TeleportHelpers.cs 49-239, with TileIsDangerous 241-261 and IsInSolidTilesExtended 263-299), plus the missing
//! primitives: `WorldGen.SolidOrSlopedTile`, `Collision.AnyHurtingTiles`, `UnbreakableWallScan.InsideUnbreakableWalls`,
//! `Framing.GetTileSafely`, `Collision.CanTileHurt`, and the wall-dungeon table.
//!
//! The collision primitives are the tile grid's (tile_grid.rs `tile_collision`, `slope_collision`, `solid_collision`,
//! `wet_collision`, `lava_collision`; collision_remaining.rs `hurt_tiles`; the grid's `worldgen_solid_tile` for the bottom-slope rule; it does not re-lock the grid).
//!
//! World flags that are not in the input (`NPC.downedPlantBoss`, `NPC.downedBoss3`, `Main.dualDungeonsSeed`,
//! `WorldGen.Skyblock.lowTiles`) come from one getter CALL (TELE_WORLD_FLAGS, 826) read by the caller first (see [`WorldFlags`]).
//! `Main.getGoodWorld`, `Main.dontStarveWorld`, `Main.worldSurface` and the map size are in the input.
//!
//! Documented differences: (1) pristine writes `Main.tile[x, y] = new Tile()` for a null entry it reads (CheckForGood, GetTileSafely,
//! the fall loop); the native read treats a null entry as an empty tile and does not write it. (2) `Collision.SlopeCollision` (the
//! discarded result in the fall loop) and `Collision.WetCollision` (honey, shimmer) write Collision statics (stair, stairFall,
//! sloping; honey, shimmer). Each is reset by the next call of the same function before any read, so the native search skips
//! those writes.

use super::super::tile_grid::{self, Grid};
use super::u12_tiles::in_world;
use super::*;

/// World flags read from the managed world (the getter CALL 826): bit 0 NPC.downedPlantBoss, bit 1 NPC.downedBoss3,
/// bit 2 Main.dualDungeonsSeed, bit 3 WorldGen.Skyblock.lowTiles.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct WorldFlags {
    pub down_plant_boss: bool,
    pub down_boss3: bool,
    pub dual_dungeons: bool,
    pub low_tiles: bool,
}

impl WorldFlags {
    pub fn from_bits(bits: i32) -> WorldFlags {
        WorldFlags {
            down_plant_boss: bits & 1 != 0,
            down_boss3: bits & 2 != 0,
            dual_dungeons: bits & 4 != 0,
            low_tiles: bits & 8 != 0,
        }
    }
}

/// `Main.wallDungeon[wall]`: set at Main.cs 10742-10752 and never changed elsewhere.
pub fn wall_dungeon(wall: u16) -> bool {
    matches!(wall, 7 | 8 | 9 | 94 | 95 | 96 | 97 | 98 | 99)
}

/// One tile's fields as the search reads them (`Tile` accessors: active 0x20 of sTileHeader, inActive 0x40, lava = liquid type 1 of
/// bTileHeader's 0x60 field, wallColor = bTileHeader & 0x1F).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub active: bool,
    pub in_active: bool,
    pub tile_type: usize,
    pub wall: u16,
    pub liquid: u8,
    pub b: u8,
}

impl Tile {
    pub fn lava(&self) -> bool {
        self.b & 0x60 == 0x20
    }

    pub fn wall_color(&self) -> u8 {
        self.b & 0x1F
    }
}

/// `Main.tile[x, y]`: None for a null entry; an index outside the grid is an error (C# throws).
pub fn tile_at(g: &Grid, x: i32, y: i32) -> Result<Option<Tile>, i32> {
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Err(PLAYER_ERR_GRID);
    }
    let t = g.records[x as usize * g.height + y as usize];
    if t.present == 0 {
        return Ok(None);
    }
    let s = t.s_header;
    Ok(Some(Tile {
        active: s & 0x20 != 0,
        in_active: s & 0x40 != 0,
        tile_type: t.tile_type as usize,
        wall: t.wall,
        liquid: t.liquid,
        b: t.b_header,
    }))
}

/// `Main.tile[x, y]` where pristine dereferences it (a null entry throws there, so it is an error here).
pub fn tile_required(g: &Grid, x: i32, y: i32) -> Result<Tile, i32> {
    tile_at(g, x, y)?.ok_or(PLAYER_ERR_GRID)
}

/// `Framing.GetTileSafely(i, j)`: an empty tile outside the world, or the (null -> empty) entry.
pub fn tile_safely(g: &Grid, input: &PlayerWorldInput, x: i32, y: i32) -> Result<Tile, i32> {
    if !in_world(input, x, y, 0) {
        return Ok(Tile::default());
    }
    Ok(tile_at(g, x, y)?.unwrap_or_default())
}

fn solid(g: &Grid, ty: usize) -> Result<bool, i32> {
    Ok(*g.solid.get(ty).ok_or(PLAYER_ERR_GRID)? != 0)
}

fn solid_top(g: &Grid, ty: usize) -> Result<bool, i32> {
    Ok(*g.solid_top.get(ty).ok_or(PLAYER_ERR_GRID)? != 0)
}

fn platform(g: &Grid, ty: usize) -> Result<bool, i32> {
    Ok(*g.platforms.get(ty).ok_or(PLAYER_ERR_GRID)? != 0)
}

/// `WorldGen.SolidTileAllowBottomSlope(i, j)` on the grid the caller already holds (the locking projectile wrapper would re-enter
/// the grid's mutex and deadlock).
fn bottom_slope_solid(g: &Grid, x: i32, y: i32) -> Result<bool, i32> {
    tile_grid::worldgen_solid_tile(g, tile_grid::WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE, x, y, false, g.width as i32, g.height as i32)
}

/// `WorldGen.SolidOrSlopedTile(tile, includePlatforms)` (pristine WorldGen.cs 70760-70790): a null tile is false.
pub fn solid_or_sloped(g: &Grid, tile: Option<Tile>, include_platforms: bool) -> Result<bool, i32> {
    let Some(t) = tile else { return Ok(false) };
    if !t.active || !solid(g, t.tile_type)? {
        return Ok(false);
    }
    let cond = if include_platforms { !solid_top(g, t.tile_type)? || platform(g, t.tile_type)? } else { !solid_top(g, t.tile_type)? };
    Ok(cond && !t.in_active)
}

/// `Collision.CanTileHurt(type, x, y, player)` (pristine Collision.cs): the touch-damage tables, the world flags, and the
/// player's fireWalk (`player` is null in the callers that pass none).
pub fn can_tile_hurt(g: &Grid, input: &PlayerWorldInput, ty: usize, fire_walk: Option<bool>) -> Result<bool, i32> {
    if ty == 230 && !input.has(PLAYER_WORLD_GET_GOOD) {
        return Ok(false);
    }
    if ty == 80 && !input.has(PLAYER_WORLD_DONT_STARVE) {
        return Ok(false);
    }
    let bleeding = *g.touch_damage_bleeding.get(ty).ok_or(PLAYER_ERR_GRID)? != 0;
    let suffocate = *g.suffocate.get(ty).ok_or(PLAYER_ERR_GRID)? != 0;
    let immediate = *g.touch_damage_immediate.get(ty).ok_or(PLAYER_ERR_GRID)? > 0;
    if bleeding || suffocate || immediate {
        return Ok(true);
    }
    let hot = *g.touch_damage_hot.get(ty).ok_or(PLAYER_ERR_GRID)? != 0;
    if hot && fire_walk != Some(true) {
        return Ok(true);
    }
    Ok(false)
}

/// `Collision.AnyHurtingTiles(position, width, height)` = `HurtTiles(position, width, height, null).type >= 0`.
pub fn any_hurting_tiles(g: &Grid, input: &PlayerWorldInput, x: f32, y: f32, w: i32, h: i32) -> Result<bool, i32> {
    let hit = crate::collision_remaining::hurt_tiles(g, x, y, w, h, input.has(PLAYER_WORLD_GET_GOOD), input.has(PLAYER_WORLD_DONT_STARVE), false, false, input.max_tiles_x, input.max_tiles_y)?;
    Ok(hit.tile_type >= 0)
}

/// `UnbreakableWallScan.InsideUnbreakableWalls(pt)` (pristine GameContent/UnbreakableWallScan.cs 50-62): a wall-350 scan in
/// eight directions (250 tiles each, colour >= 16 at the wall), then a run of three set bits in the rotation.
pub fn inside_unbreakable_walls(g: &Grid, input: &PlayerWorldInput, px: i32, py: i32) -> Result<bool, i32> {
    const DIRECTIONS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    let mut num = 0u32;
    for (i, (dx, dy)) in DIRECTIONS.iter().enumerate() {
        if line_scan(g, input, px, py, *dx, *dy)? {
            num |= 1 << i;
        }
    }
    for _ in 0..8 {
        if num & 0x1F == 0 {
            return Ok(false);
        }
        num = ((num << 1) & 0xFF) | (num >> 7);
    }
    Ok(true)
}

/// `UnbreakableWallScan.LineScan(pt, dir)`: 250 steps; a null tile or an outside point ends it false; wall 350 decides by colour.
fn line_scan(g: &Grid, input: &PlayerWorldInput, px: i32, py: i32, dx: i32, dy: i32) -> Result<bool, i32> {
    let (mut x, mut y) = (px, py);
    for _ in 0..250 {
        if !in_world(input, x, y, 0) {
            return Ok(false);
        }
        let Some(t) = tile_at(g, x, y)? else { return Ok(false) };
        if t.wall == 350 {
            return Ok(t.wall_color() >= 16);
        }
        x += dx;
        y += dy;
    }
    Ok(false)
}

// ---- Utils.CheckForGoodTeleportationSpot ----------------------------------------------------------------------------

/// `RandomTeleportationAttemptSettings` as the callers of this search set it (no tilesToAvoid, no specialized conditions).
#[derive(Clone, Copy, Debug, Default)]
pub struct SpotSettings {
    pub size_w: i32,
    pub size_h: i32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub grav: f32,
    pub avoid_walls: bool,
    pub avoid_lava: bool,
    pub avoid_any_liquid: bool,
    pub avoid_hurt_tiles: bool,
    pub most_solid_floor: bool,
    pub allow_solid_top_floor: bool,
    pub strict_range: bool,
    pub attempts: i32,
    pub max_fall: i32,
}

/// `Collision.TileCollision(position, velocity, w, h, fallThrough, fall2, gravDir)` (mode 0, the other overloads' defaults):
/// the resulting velocity.
fn tile_collision_v(g: &Grid, input: &PlayerWorldInput, px: f32, py: f32, vx: f32, vy: f32, w: i32, h: i32, fall_through: bool, fall2: bool, grav: i32) -> Result<(f32, f32), i32> {
    let (x, y, _, _) = tile_grid::tile_collision(g, 0, px, py, vx, vy, w, h, fall_through, fall2, grav, false, false, false, input.max_tiles_x, input.max_tiles_y)?;
    Ok((x, y))
}

/// `Collision.SolidCollision(position, w, h, acceptTopSurfaces)`.
pub fn solid_collision_v(g: &Grid, input: &PlayerWorldInput, px: f32, py: f32, w: i32, h: i32, accept_top: bool) -> Result<bool, i32> {
    tile_grid::solid_collision(g, px, py, w, h, input.max_tiles_x, input.max_tiles_y, accept_top)
}

/// `Collision.WetCollision(position, w, h)` (the bool: any liquid).
pub fn wet_collision_v(g: &Grid, input: &PlayerWorldInput, px: f32, py: f32, w: i32, h: i32) -> Result<bool, i32> {
    let (wet, _, _) = tile_grid::wet_collision(g, px, py, w, h, input.max_tiles_x, input.max_tiles_y)?;
    Ok(wet)
}

/// `Collision.LavaCollision(position, w, h)`.
pub fn lava_collision_v(g: &Grid, input: &PlayerWorldInput, px: f32, py: f32, w: i32, h: i32) -> Result<bool, i32> {
    tile_grid::lava_collision(g, px, py, w, h, input.max_tiles_x, input.max_tiles_y)
}

/// `CheckForGoodTeleportationSpot_CheckNoInvalidTiles` with no tilesToAvoid (the callers): always true.
fn no_invalid_tiles() -> bool {
    true
}

/// `Utils.CheckForGoodTeleportationSpot(ref canSpawn, startX, rangeX, startY, rangeY, settings)` (pristine Utils.cs 518-649).
/// Returns `(canSpawn, vector)`: the vector is the last position the search computed (the default spot when no attempt ran).
pub fn check_for_good_spot(
    g: &Grid,
    input: &PlayerWorldInput,
    flags: WorldFlags,
    rng: &mut UnifiedRandom,
    s: &SpotSettings,
    can_spawn_in: bool,
    start_x: i32,
    range_x: i32,
    start_y: i32,
    range_y: i32,
) -> Result<(bool, f32, f32), i32> {
    let num = s.size_w;
    let num2 = s.size_h;
    let mut can_spawn = can_spawn_in;
    // Rectangle(startX, startY, rangeX + 1, rangeY + 1)
    let (left, top) = (start_x, start_y);
    let (right, bottom) = (start_x + range_x + 1, start_y + range_y + 1);
    let contains = |x: i32, y: i32| x >= left && x < right && y >= top && y < bottom;
    let mut num3 = 0;
    let mut num4 = 0i32;
    let mut num5 = 0i32;
    let num6 = num;
    let mut vector = (num4 as f32 * 16f32 + ((-num6 / 2 + 8) as f32), num5 as f32 * 16f32 + ((-num2) as f32));
    while !can_spawn && num3 < s.attempts {
        num3 += 1;
        num4 = rng.next_range(left, right + 1).map_err(|_| PLAYER_ERR_RNG)?;
        num5 = rng.next_range(top, bottom + 1).map_err(|_| PLAYER_ERR_RNG)?;
        let num7 = 45;
        num4 = num4.clamp(num7, input.max_tiles_x - num7);
        num5 = num5.clamp(num7, input.max_tiles_y - num7);
        if s.strict_range && !contains(num4, num5) {
            continue;
        }
        vector = (num4 as f32 * 16f32 + ((-num6 / 2 + 8) as f32), num5 as f32 * 16f32 + ((-num2) as f32));
        if solid_collision_v(g, input, vector.0, vector.1, num6, num2, false)? {
            continue;
        }
        let tile = tile_at(g, num4, num5)?.unwrap_or_default();
        let dungeon_bad = wall_dungeon(tile.wall) && (num5 as f64) > input.world_surface && !flags.down_boss3;
        if (s.avoid_walls && tile.wall > 0) || (tile.wall == 87 && !flags.down_plant_boss) || dungeon_bad || !no_invalid_tiles() {
            continue;
        }
        let mut flag = false;
        let mut num8 = 0;
        while num8 < s.max_fall {
            if s.strict_range && !contains(num4, num5 + num8) {
                flag = true;
                break;
            }
            let tile2 = tile_at(g, num4, num5 + num8)?.unwrap_or_default();
            vector = (num4 as f32 * 16f32 + ((-num6 / 2 + 8) as f32), (num5 + num8) as f32 * 16f32 + ((-num2) as f32));
            // Collision.SlopeCollision(vector, velocity, ...): its result is discarded; its statics are reset before any read.
            if !solid_collision_v(g, input, vector.0, vector.1, num6, num2 + 1, s.allow_solid_top_floor)? {
                num8 += 1;
                continue;
            }
            if tile2.active && !tile2.in_active && solid(g, tile2.tile_type)? {
                break;
            }
            num8 += 1;
        }
        if flag {
            continue;
        }
        let num9 = (vector.0 as i32) / 16;
        let num10 = (vector.1 as i32) / 16;
        if !no_invalid_tiles() {
            continue;
        }
        let num11 = ((vector.0 + num6 as f32 * 0.5f32) as i32) / 16;
        let num12 = ((vector.1 + num2 as f32) as i32) / 16;
        let t_safe = tile_safely(g, input, num9, num10)?;
        let t2 = tile_safely(g, input, num11, num12)?;
        let t3 = tile_safely(g, input, num11 - 1, num12)?;
        let t4 = tile_safely(g, input, num11 + 1, num12)?;
        if s.avoid_any_liquid && t2.liquid > 0 {
            continue;
        }
        if s.most_solid_floor {
            let (flag2, flag3);
            if s.allow_solid_top_floor {
                flag2 = !t3.in_active && bottom_slope_solid(g, num11 - 1, num12)?;
                flag3 = !t4.in_active && bottom_slope_solid(g, num11 + 1, num12)?;
            } else {
                flag2 = t3.active && !t3.in_active && solid(g, t3.tile_type)? && !solid_top(g, t3.tile_type)?;
                flag3 = t4.active && !t4.in_active && solid(g, t4.tile_type)? && !solid_top(g, t4.tile_type)?;
            }
            if !flag2 && !flag3 {
                continue;
            }
        }
        if (s.avoid_walls && t_safe.wall > 0)
            || (s.avoid_any_liquid && wet_collision_v(g, input, vector.0, vector.1, num6, num2)?)
            || (s.avoid_lava && lava_collision_v(g, input, vector.0, vector.1, num6, num2)?)
            || (s.avoid_hurt_tiles && any_hurting_tiles(g, input, vector.0, vector.1, num6, num2)?)
            || solid_collision_v(g, input, vector.0, vector.1, num6, num2, s.allow_solid_top_floor)?
            || num8 >= s.max_fall - 1
        {
            continue;
        }
        let grav = s.grav as i32;
        // Probes: right, left (the side walls), then up (must hit) and down (must hit), as pristine does.
        let probe = |px: f32, py: f32, vx: f32, vy: f32| tile_collision_v(g, input, px - vx, py - vy, vx, vy, num, num2, false, false, grav);
        if probe(vector.0, vector.1, 16f32, 0f32)? != (16f32, 0f32) {
            continue;
        }
        if probe(vector.0, vector.1, -16f32, 0f32)? != (-16f32, 0f32) {
            continue;
        }
        if probe(vector.0, vector.1, 0f32, 16f32)? == (0f32, 16f32)
            && probe(vector.0, vector.1, 0f32, -16f32)? == (0f32, -16f32)
            && (!flags.dual_dungeons || !inside_unbreakable_walls(g, input, num9, num10)?)
        {
            can_spawn = true;
            break;
        }
    }
    Ok((can_spawn, vector.0, vector.1))
}

// ---- TileIsDangerous, IsInSolidTilesExtended, RequestMagicConchTeleportPosition -------------------------------------

/// `TeleportHelpers.TileIsDangerous(x, y, player)` (pristine TeleportHelpers.cs 241-261).
fn tile_is_dangerous(g: &Grid, input: &PlayerWorldInput, flags: WorldFlags, x: i32, y: i32, fire_walk: bool) -> Result<bool, i32> {
    let tile = tile_required(g, x, y)?;
    if tile.liquid > 0 && tile.lava() {
        return Ok(true);
    }
    if tile.wall == 87 && (y as f64) > input.world_surface && !flags.down_plant_boss {
        return Ok(true);
    }
    if wall_dungeon(tile.wall) && (y as f64) > input.world_surface && !flags.down_boss3 {
        return Ok(true);
    }
    if tile.active && can_tile_hurt(g, input, tile.tile_type, Some(fire_walk))? {
        return Ok(true);
    }
    Ok(false)
}

/// `TeleportHelpers.IsInSolidTilesExtended(testPosition, playerVelocity, width, height, gravDir)` (pristine 263-299).
fn in_solid_tiles_extended(g: &Grid, input: &PlayerWorldInput, x: f32, y: f32, w: i32, h: i32, grav: i32) -> Result<bool, i32> {
    if lava_collision_v(g, input, x, y, w, h)? {
        return Ok(true);
    }
    if any_hurting_tiles(g, input, x, y, w, h)? {
        return Ok(true);
    }
    if solid_collision_v(g, input, x, y, w, h, false)? {
        return Ok(true);
    }
    for (vx, vy) in [(16f32, 0f32), (-16f32, 0f32), (0f32, 16f32), (0f32, -16f32)] {
        if tile_collision_v(g, input, x - vx, y - vy, vx, vy, w, h, true, true, grav)? != (vx, vy) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The magic conch's player inputs (`player.velocity`, `width`, `height`, `gravDir`, and `fireWalk`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ConchPlayer {
    pub width: i32,
    pub height: i32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub grav_dir: f32,
    pub fire_walk: bool,
}

/// `TeleportHelpers.RequestMagicConchTeleportPosition(player, crawlOffsetX, rightOcean, out landingPoint)` (pristine 49-239).
/// Returns `Some((x, y))` for the landing point, None when the search gives up.
pub fn request_magic_conch(g: &Grid, input: &PlayerWorldInput, flags: WorldFlags, player: ConchPlayer, crawl_offset_x: i32, right_ocean: bool) -> Result<Option<(i32, i32)>, i32> {
    let num = 40;
    let num2 = 0;
    let x0 = if right_ocean { input.max_tiles_x - num } else { num };
    let y0 = 50;
    let num3 = input.world_surface as i32 - num2;
    let (mut px, mut py) = (x0, y0);
    let num4 = 1;
    let num5 = -1;
    let num6 = 1;
    let mut num7 = 0;
    let mut num8 = 5000;
    let vx = player.width as f32 * 0.5f32;
    let vy = player.height as f32;
    let num9 = 40;
    let mut flag = solid_or_sloped(g, tile_at(g, px, py)?, true)?;
    let mut num10 = 0;
    let num11 = 400;
    if flags.low_tiles {
        num8 = num11 * ((input.world_surface as i32) - 10);
    }
    while num7 < num8 && num10 < num11 {
        num7 += 1;
        let tile = tile_required(g, px, py)?;
        let tile2 = tile_required(g, px, py + num6)?;
        let flag2 = solid_or_sloped(g, Some(tile), true)? || tile.liquid > 0;
        let flag3 = solid_or_sloped(g, Some(tile2), true)? || tile2.liquid > 0;
        if !flag2 && !flag3 {
            let tile3 = tile_required(g, px - 1, py)?;
            let tile4 = tile_required(g, px + 1, py)?;
            let tile5 = tile_required(g, px - 1, py + num6)?;
            let tile6 = tile_required(g, px + 1, py + num6)?;
            let num12 = solid_or_sloped(g, Some(tile3), true)? || tile3.liquid > 0;
            let flag4 = solid_or_sloped(g, Some(tile4), true)? || tile4.liquid > 0;
            let flag5 = solid_or_sloped(g, Some(tile5), true)? || tile5.liquid > 0;
            let flag6 = solid_or_sloped(g, Some(tile6), true)? || tile6.liquid > 0;
            if !num12 && !flag4 && !flag5 && !flag6 {
                py += num4;
                if flags.low_tiles && py >= num3 {
                    py = y0;
                    px += crawl_offset_x;
                    num10 += 1;
                }
                continue;
            }
        }
        if in_solid_tiles_extended(g, input, (px * 16 + 8) as f32 - vx, (py * 16 + 15) as f32 - vy, player.width, player.height, player.grav_dir as i32)? {
            py += if flag { num4 } else { num5 };
            continue;
        }
        if flag2 {
            py += if flag { num4 } else { num5 };
            continue;
        }
        flag = false;
        let below_solid = in_solid_tiles_extended(g, input, (px * 16 + 8) as f32 - vx, (py * 16 + 15 + 16) as f32 - vy, player.width, player.height, player.grav_dir as i32)?;
        if !below_solid && !flag3 && (py as f64) < input.world_surface {
            py += num4;
            if flags.low_tiles && py >= num3 {
                py = y0;
                px += crawl_offset_x;
                num10 += 1;
            }
            continue;
        }
        if tile2.liquid > 0 && !solid_or_sloped(g, tile_at(g, px, py + num6)?, true)? {
            px += crawl_offset_x;
            num10 += 1;
            continue;
        }
        if tile_is_dangerous(g, input, flags, px - crawl_offset_x, py, player.fire_walk)? || tile_is_dangerous(g, input, flags, px, py, player.fire_walk)? {
            px += crawl_offset_x;
            num10 += 1;
            continue;
        }
        if tile_is_dangerous(g, input, flags, px - crawl_offset_x, py + num6, player.fire_walk)? || tile_is_dangerous(g, input, flags, px, py + num6, player.fire_walk)? {
            px += crawl_offset_x;
            num10 += 1;
            continue;
        }
        if py < num9 {
            py += num4;
            continue;
        }
        if !flags.low_tiles && !solid_or_sloped(g, tile_at(g, px, py + num6)?, true)? {
            px += crawl_offset_x;
            num10 += 1;
        }
        break;
    }
    if num7 == num8 || num10 >= num11 {
        return Ok(None);
    }
    if !in_world(input, px, py, 40) {
        return Ok(None);
    }
    let mut num13 = 20;
    if flags.low_tiles {
        num13 = 10;
    }
    let mut flag7 = false;
    let tile7 = tile_required(g, px, py)?;
    if solid_or_sloped(g, Some(tile7), true)? || tile7.liquid > 0 {
        flag7 = true;
    }
    if !flag7 {
        for i in 0..num13 {
            let num14 = py + i;
            let tile8 = tile_required(g, px, num14)?;
            if solid_or_sloped(g, Some(tile8), true)? || tile8.liquid > 0 {
                flag7 = true;
                py += (i - 1).max(0);
                break;
            }
        }
    }
    if flags.low_tiles {
        if !flag7 {
            for j in 0..num13 {
                let num15 = py + j;
                let tile9 = tile_required(g, px - 1, num15)?;
                if solid_or_sloped(g, Some(tile9), true)? || tile9.liquid > 0 {
                    flag7 = true;
                    px -= 1;
                    py += (j - 1).max(0);
                    break;
                }
            }
        }
        if !flag7 {
            for k in 0..num13 {
                let num16 = py + k;
                let tile10 = tile_required(g, px + 1, num16)?;
                if solid_or_sloped(g, Some(tile10), true)? || tile10.liquid > 0 {
                    flag7 = true;
                    px += 1;
                    py += (k - 1).max(0);
                    break;
                }
            }
        }
    }
    if !flag7 {
        return Ok(None);
    }
    Ok(Some((px, py)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile_grid::TileRecord;

    /// Installs a `w` x `h` native grid: type 0 is solid, nothing else is; `f(x, y)` gives each record. The shared test lock is
    /// held by the returned guard.
    fn install(w: i32, h: i32, f: impl Fn(usize, usize) -> TileRecord) -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(w, h, std::mem::size_of::<TileRecord>() as i32, &mut tiles), 0);
        let mut solid = [0u8; 1024];
        solid[0] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(zero.as_ptr(), 1024, 18), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_closed_door_rules(zero.as_ptr(), 1024), 0);
        let zero_i8 = [0i8; 1024];
        let zero_i32 = [0i32; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_collision_completion_rules(zero_i8.as_ptr(), zero.as_ptr(), zero.as_ptr(), zero.as_ptr(), zero_i32.as_ptr(), zero.as_ptr(), 1024), 0);
        for x in 0..w as usize {
            for y in 0..h as usize {
                unsafe { *tiles.add(x * h as usize + y) = f(x, y) }
            }
        }
        guard
    }

    fn air() -> TileRecord {
        TileRecord { present: 1, ..Default::default() }
    }

    fn dirt() -> TileRecord {
        TileRecord { present: 1, s_header: 0x20, ..Default::default() }
    }

    /// The fall stays inside a 200-row grid from starts at rows 50..=60 (the fall reads up to max_fall rows below).
    fn search_layout() -> SpotSettings {
        SpotSettings { max_fall: 40, ..settings() }
    }

    fn input(w: i32, h: i32) -> PlayerWorldInput {
        PlayerWorldInput { max_tiles_x: w, max_tiles_y: h, world_surface: 30.0, ..Default::default() }
    }

    fn settings() -> SpotSettings {
        SpotSettings {
            size_w: 20,
            size_h: 42,
            vel_x: 0.0,
            vel_y: 0.0,
            grav: 1.0,
            avoid_walls: true,
            avoid_lava: true,
            avoid_any_liquid: true,
            avoid_hurt_tiles: true,
            most_solid_floor: true,
            allow_solid_top_floor: false,
            strict_range: false,
            attempts: 1000,
            max_fall: 100,
        }
    }

    #[test]
    fn the_wall_dungeon_table_and_the_world_flags_decode() {
        assert!(wall_dungeon(7) && wall_dungeon(99) && !wall_dungeon(10));
        let f = WorldFlags::from_bits(1 | 8);
        assert!(f.down_plant_boss && f.low_tiles && !f.down_boss3 && !f.dual_dungeons);
    }

    #[test]
    fn a_tile_decodes_its_lava_colour_and_active_bits() {
        let t = Tile { b: 0x20 | 0x07, ..Default::default() };
        assert!(t.lava());
        assert_eq!(t.wall_color(), 7);
        assert!(!Tile { b: 0x40, ..Default::default() }.lava());
    }

    #[test]
    fn a_null_entry_is_none_and_outside_the_grid_is_an_error() {
        let _g = install(4, 4, |x, _| if x == 0 { TileRecord::default() } else { air() });
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        assert_eq!(tile_at(g, 0, 0).unwrap(), None);
        assert!(tile_at(g, 1, 1).unwrap().is_some());
        assert!(tile_at(g, 9, 9).is_err());
    }

    #[test]
    fn a_solid_or_sloped_tile_needs_an_active_solid_and_no_inactive_bit() {
        let _g = install(4, 4, |_, _| dirt());
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        let t = tile_at(g, 1, 1).unwrap();
        assert!(solid_or_sloped(g, t, true).unwrap());
        assert!(!solid_or_sloped(g, None, true).unwrap(), "a null tile is not solid");
        let inactive = Tile { in_active: true, ..t.unwrap() };
        assert!(!solid_or_sloped(g, Some(inactive), true).unwrap());
    }

    #[test]
    fn an_all_air_world_has_no_good_spot_and_the_search_gives_up() {
        let _g = install(200, 200, |_, _| air());
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        let mut rng = UnifiedRandom::new(7);
        let (can, _, _) = check_for_good_spot(g, &input(200, 200), WorldFlags::default(), &mut rng, &search_layout(), false, 80, 20, 50, 10).unwrap();
        assert!(!can, "no floor, no spot");
    }

    #[test]
    fn an_all_solid_world_has_no_good_spot() {
        let _g = install(200, 200, |_, _| dirt());
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        let mut rng = UnifiedRandom::new(7);
        let (can, _, _) = check_for_good_spot(g, &input(200, 200), WorldFlags::default(), &mut rng, &search_layout(), false, 80, 20, 50, 10).unwrap();
        assert!(!can, "the search never stands inside solid tiles");
    }

    #[test]
    fn the_same_seed_gives_the_same_search_on_a_fixed_layout() {
        let _g = install(200, 200, |_, y| if y >= 80 { dirt() } else { air() });
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        let run = |seed| {
            let mut rng = UnifiedRandom::new(seed);
            check_for_good_spot(g, &input(200, 200), WorldFlags::default(), &mut rng, &search_layout(), false, 80, 20, 50, 10).unwrap()
        };
        assert_eq!(run(11), run(11));
    }

    #[test]
    fn the_solid_top_floor_rule_runs_without_relocking_the_grid() {
        // allow_solid_top_floor takes the bottom-slope rule: it must read the held grid (a relock would deadlock this test).
        let _g = install(200, 200, |_, y| if y >= 80 { dirt() } else { air() });
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        let s = SpotSettings { allow_solid_top_floor: true, most_solid_floor: true, ..search_layout() };
        let mut rng = UnifiedRandom::new(5);
        let _ = check_for_good_spot(g, &input(200, 200), WorldFlags::default(), &mut rng, &s, false, 80, 20, 50, 10).unwrap();
    }

    #[test]
    fn the_magic_conch_walks_off_an_all_air_world_like_pristine_throws() {
        let _g = install(200, 200, |_, _| air());
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        let player = ConchPlayer { width: 20, height: 42, grav_dir: 1.0, ..Default::default() };
        // The walk runs down an all-air world off the grid: pristine indexes Main.tile out of range there and throws.
        assert_eq!(request_magic_conch(g, &input(200, 200), WorldFlags::default(), player, 1, true), Err(PLAYER_ERR_GRID));
    }

    #[test]
    fn an_unbreakable_wall_box_needs_wall_350_colour_in_every_direction() {
        let walled = |_: usize, _: usize| TileRecord { present: 1, wall: 350, b_header: 16, ..Default::default() };
        let _g = install(200, 200, walled);
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        assert!(inside_unbreakable_walls(g, &input(200, 200), 100, 100).unwrap());
        drop(lock);
        drop(_g);
        let _g = install(200, 200, |_, _| TileRecord { present: 1, wall: 350, b_header: 3, ..Default::default() });
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let g = lock.as_ref().expect("grid");
        assert!(!inside_unbreakable_walls(g, &input(200, 200), 100, 100).unwrap(), "colour below 16 is no wall");
    }
}

