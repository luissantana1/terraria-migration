//! ABI 31: the spawn kit, shared by the spawn units 9..=14 (plans/npc-spawn-brief.md). Owned by the scaffold, not by
//! a unit porter: a porter who needs a change here reports it instead of editing.
//!
//! What is here:
//! * the static lookup tables the spawn code reads (`Main.tileSolid`, `Main.wallHouse`, the tile/wall/NPC sets,
//!   `NPCID.NetIdMap`), uploaded once by the host through [`trs_npc_spawn_set_tables`];
//! * cell reads on the native tile grid ([`cell`], [`solid_tile`], [`solid_tile3`], [`solid_tiles`]);
//! * the small static helpers of `NPC.Spawner` and `NPC` that several units call, ported here once:
//!   `AnyNPCs`, `CountNPCS`, `Luck.Roll*`, `GetSpawnArea`, `CheckNotSpawningOnScreen`, `HasTileSpawnSpace`,
//!   `CanSpawnInTile(s)`, `FindGroundTile`, `GetSpawnWallType`, `SpawnTileOrAboveHasAnyWallInSet`,
//!   `GetGemBunnyToSpawn`, `GetGemSquirrelToSpawn`, `RollDragonflyType`, `GetBasicSlimeToSpawn`,
//!   `Spawning_SandstoneCheck`, `Spawning_FlyingAntlionCheck`, `FindCattailTop`, `GetGnomeChance`,
//!   `CanSpawnDevourer`, `NPCID.FromNetId`;
//! * the spawn commands: [`spawn_natural`] (`Spawner.SpawnNPC(X, Y, Type, ..)`: the luck draws natively, then the
//!   kit service that runs `NewNPC` with the natural-spawn source), [`spawn_frog`], [`spawn_hornet`] (one command
//!   each) and the [`lava_bait_critters`] sub-machine (up to five spawns, draws in between);
//! * the kit's service ids (165000..=165999).
//!
//! Tile reads outside the grid (or a null `Main.tile` entry) return `None` from [`cell`]; the helpers treat them as
//! an empty tile where pristine reads `Main.tile[x, y]` unguarded (pristine would throw). Recorded in
//! plans/npc-validation-notes.md.

use super::*;
use std::sync::RwLock;

/// Internal command kind a select segment returns to hand over to the next segment (update.rs `select_chain`). It
/// never reaches the host.
pub const SEGMENT_NEXT: u16 = 0xFFFF;

/// Phase bases of the four select segments (update.rs `select_chain`).
pub const SEGMENT_A: u16 = 0;
pub const SEGMENT_B: u16 = 1000;
pub const SEGMENT_C: u16 = 2000;
pub const SEGMENT_D: u16 = 3000;

/// `spawner.locals` slots shared by the select segments: the prologue of `SpawnAnNPC` (pristine 1286-1296, segment A)
/// writes them once, every later segment reads them. Slots 10..=15 and `locals_f` are free for a segment's own
/// locals that live across a yield (a segment may not rely on another segment's use of them).
pub const LOCAL_ZOMBIE_STYLE: usize = 0;
pub const LOCAL_SPAWN_ARMED_ZOMBIES: usize = 1; // bool as 0/1
pub const LOCAL_TORCH_ZOMBIE_CHANCE: usize = 2;
pub const LOCAL_MAGGOT_ZOMBIE_CHANCE: usize = 3;
pub const LOCAL_GNOME_CHANCE: usize = 4;
pub const LOCAL_MAX_VALUE: usize = 5; // `maxValue` (65, or 25 in a remix corruption/crimson surface)
pub const LOCAL_TOO_WINDY_FOR_BUTTERFLIES: usize = 6; // bool
pub const LOCAL_WINDY: usize = 7; // `flag`: |Main.windSpeedTarget| > 0.45 (as pristine's two double comparisons)
pub const LOCAL_CATTAIL_X: usize = 8; // `cattailX` / `cattailY` (out variables of FindCattailTop)
pub const LOCAL_CATTAIL_Y: usize = 9;

/// Hand over to the next segment of the select chain: set the phase to `next_base` and return the sentinel.
pub fn segment_next(state: &mut NpcAiState, next_base: u16) -> Result<NpcCommand, i32> {
    state.phase = next_base;
    state.waiting = 0;
    Ok(NpcCommand::new(SEGMENT_NEXT))
}

// ---------------------------------------------------------------------------------------------------------------------
// Kit services (165000..=165999). The C# side is in NpcSpawnBridge.cs (ServiceSpawnKit).

pub const fn kit_id(n: i32) -> i32 {
    165000 + n
}
/// `Spawner.SpawnNPC(X, Y, Type, Start, ai0..ai3, Target)` after its luck draws: `NewNPC(GetSpawnSourceForNaturalSpawn(),
/// i1 X, i2 Y, i3 Type, i4 Start, f0..f3, i5 Target)` plus the dual-dungeon particle. int_value = the new index
/// (200 when none).
pub const KIT_S_SPAWN_NATURAL: i32 = kit_id(0);
/// `Spawner.SyncNewlySpawnedNPCs()` (server only: SendData 23 for every active NPC with spawnNeedsSyncing).
pub const KIT_S_SYNC_NEWLY_SPAWNED: i32 = kit_id(1);
/// `NPC.RevengeManager.CheckRespawns()`.
pub const KIT_S_REVENGE_CHECK_RESPAWNS: i32 = kit_id(2);
/// No managed effect: the host repacks `spawner.player` for `spawner.player_index` (set it, then yield this).
pub const KIT_S_SELECT_PLAYER: i32 = kit_id(3);
/// `ChatHelper.BroadcastChatMessage(NetworkText.FromKey("Announcement.HasAwoken", Main.npc[i1].GetTypeNetName()),
/// ChatColors.BossOrEvent)`; i1 may be 0..=200 (200: NewNPC found no free slot, pristine still announces).
pub const KIT_S_HAS_AWOKEN: i32 = kit_id(4);
/// A SERVICE command of the kit.
pub fn kit_service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

// ---------------------------------------------------------------------------------------------------------------------
// Static tables.

pub const TILE_SOLID: u32 = 1 << 0; // Main.tileSolid at upload (tileSolid[379] flips every frame: prefer `cell().solid`)
pub const TILE_SAND: u32 = 1 << 1; // Main.tileSand
pub const TILE_DUNGEON: u32 = 1 << 2; // Main.tileDungeon
pub const TILE_CONVERSION_SAND: u32 = 1 << 3; // TileID.Sets.Conversion.Sand
pub const TILE_INHERIT_BELOW: u32 = 1 << 4; // TileID.Sets.InheritTypeOfTileBelowForNPCSpawning
pub const TILE_ICES_SNOW: u32 = 1 << 5; // TileID.Sets.IcesSnow
pub const TILE_HALLOW: u32 = 1 << 6; // TileID.Sets.Hallow
pub const TILE_CRIMSON: u32 = 1 << 7; // TileID.Sets.Crimson
pub const TILE_CORRUPT: u32 = 1 << 8; // TileID.Sets.Corrupt
pub const TILE_CONVERSION_MOSS: u32 = 1 << 9; // TileID.Sets.Conversion.Moss
pub const TILE_SOLID_TOP: u32 = 1 << 10; // Main.tileSolidTop

pub const WALL_HOUSE: u32 = 1 << 0; // Main.wallHouse
pub const WALL_LIGHT: u32 = 1 << 1; // Main.wallLight
pub const WALL_UNDERGROUND_DESERT: u32 = 1 << 2; // WallID.Sets.AllowsUndergroundDesertEnemiesToSpawn
pub const WALL_CONVERSION_SANDSTONE: u32 = 1 << 3; // WallID.Sets.Conversion.Sandstone
pub const WALL_CONVERSION_HARDENED_SAND: u32 = 1 << 4; // WallID.Sets.Conversion.HardenedSand
pub const WALL_DUNGEON: u32 = 1 << 5; // Main.wallDungeon

pub const NPC_SET_MIDAIR_ON_SKYBLOCK: u32 = 1 << 0; // NPCID.Sets.SpawnOnPlayerCanSpawnInMidairOnSkyblock
pub const NPC_SET_CANNOT_SPAWN_IN_SLOT0: u32 = 1 << 1; // NPCID.Sets.CannotSpawnInSlot0
pub const NPC_SET_DANGER: u32 = 1 << 2; // NPCID.Sets.DangerThatPreventsOtherDangers

#[derive(Default)]
struct Tables {
    tiles: Vec<u32>,
    walls: Vec<u32>,
    npcs: Vec<u32>,
    /// `NPCID.NetIdMap` (index `-id - 1`).
    net_ids: Vec<i32>,
}

static TABLES: RwLock<Option<Tables>> = RwLock::new(None);

/// Upload the spawn tables (once, at the first spawn entry). Bit layouts: `TILE_*`, `WALL_*`, `NPC_SET_*` above.
#[no_mangle]
pub extern "C" fn trs_npc_spawn_set_tables(tiles: *const u32, tile_count: i32, walls: *const u32, wall_count: i32, npcs: *const u32, npc_count: i32, net_ids: *const i32, net_id_count: i32) -> i32 {
    if crate::ffi_slice::is_bad(tiles, tile_count) || crate::ffi_slice::is_bad(walls, wall_count) || crate::ffi_slice::is_bad(npcs, npc_count) || crate::ffi_slice::is_bad(net_ids, net_id_count) {
        return NPC_ERR_BAD_ARGUMENT;
    }
    if tiles.is_null() || walls.is_null() || npcs.is_null() || net_ids.is_null() || tile_count <= 0 || wall_count <= 0 || npc_count <= 0 {
        return NPC_ERR_BAD_ARGUMENT;
    }
    let t = unsafe {
        Tables {
            tiles: crate::ffi_slice::slice(tiles, tile_count as usize).to_vec(),
            walls: crate::ffi_slice::slice(walls, wall_count as usize).to_vec(),
            npcs: crate::ffi_slice::slice(npcs, npc_count as usize).to_vec(),
            net_ids: crate::ffi_slice::slice(net_ids, net_id_count.max(0) as usize).to_vec(),
        }
    };
    *TABLES.write().unwrap_or_else(|e| e.into_inner()) = Some(t);
    0
}

fn table_bits(pick: impl Fn(&Tables) -> &Vec<u32>, index: i32) -> Result<u32, i32> {
    let lock = TABLES.read().unwrap_or_else(|e| e.into_inner());
    let Some(t) = lock.as_ref() else { return Err(NPC_ERR_TABLE) };
    Ok(usize::try_from(index).ok().and_then(|i| pick(t).get(i)).copied().unwrap_or(0))
}

/// The `TILE_*` bits of a tile type (0 past the table).
pub fn tile_bits(tile_type: i32) -> Result<u32, i32> {
    table_bits(|t| &t.tiles, tile_type)
}
/// The `WALL_*` bits of a wall type (0 past the table).
pub fn wall_bits(wall: i32) -> Result<u32, i32> {
    table_bits(|t| &t.walls, wall)
}
/// The `NPC_SET_*` bits of an NPC type (0 past the table).
pub fn npc_bits(npc_type: i32) -> Result<u32, i32> {
    table_bits(|t| &t.npcs, npc_type)
}
pub fn tile_is(tile_type: i32, bit: u32) -> Result<bool, i32> {
    Ok(tile_bits(tile_type)? & bit != 0)
}
pub fn wall_is(wall: i32, bit: u32) -> Result<bool, i32> {
    Ok(wall_bits(wall)? & bit != 0)
}

/// `NPCID.FromNetId(id)`.
pub fn from_net_id(id: i32) -> Result<i32, i32> {
    if id >= 0 {
        return Ok(id);
    }
    let lock = TABLES.read().unwrap_or_else(|e| e.into_inner());
    let Some(t) = lock.as_ref() else { return Err(NPC_ERR_TABLE) };
    t.net_ids.get((-id - 1) as usize).copied().ok_or(NPC_ERR_TABLE)
}

// ---------------------------------------------------------------------------------------------------------------------
// Tiles.

pub use crate::tile_grid::SpawnCell;

/// `Main.tile[x, y]`, or None outside the grid / for a null entry.
pub fn cell(x: i32, y: i32) -> Result<Option<SpawnCell>, i32> {
    crate::tile_grid::npc_spawn_cell(x, y)
}
/// `Main.tile[x, y]`, an empty tile outside the grid (where pristine would throw or read null).
pub fn cell_or_empty(x: i32, y: i32) -> Result<SpawnCell, i32> {
    Ok(cell(x, y)?.unwrap_or_default())
}
/// `WorldGen.SolidTile(x, y)`.
pub fn solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::npc_worldgen_solid_tile(x, y, false)
}
/// `WorldGen.SolidTile3(x, y)` (= `IsValidSpawningGroundTile`).
pub fn solid_tile3(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::npc_worldgen_solid_tile(x, y, true)
}
/// `Collision.SolidTiles(startX, endX, startY, endY)`.
pub fn solid_tiles(start_x: i32, end_x: i32, start_y: i32, end_y: i32) -> Result<bool, i32> {
    crate::tile_grid::npc_solid_tiles(start_x, end_x, start_y, end_y)
}
/// `WorldGen.InWorld(x, y, fluff)`.
pub fn in_world(input: &NpcAiInput, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= input.max_tiles_x - fluff || y < fluff || y >= input.max_tiles_y - fluff)
}
/// `tile.nactive() && Main.tileSolid[tile.type]`.
pub fn nactive_solid(c: &SpawnCell) -> bool {
    c.nactive && c.solid
}

/// XNA `Rectangle` (integer, Right/Bottom exclusive).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }
    pub fn left(&self) -> i32 {
        self.x
    }
    pub fn right(&self) -> i32 {
        self.x.wrapping_add(self.width)
    }
    pub fn top(&self) -> i32 {
        self.y
    }
    pub fn bottom(&self) -> i32 {
        self.y.wrapping_add(self.height)
    }
    /// `Rectangle.Contains(int x, int y)`.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.x <= x && x < self.right() && self.y <= y && y < self.bottom()
    }
    /// `Rectangle.Intersects(Rectangle)`.
    pub fn intersects(&self, o: &Rect) -> bool {
        o.left() < self.right() && self.left() < o.right() && o.top() < self.bottom() && self.top() < o.bottom()
    }
    /// `Utils.CenteredRectangle(Point center, Point size)`.
    pub fn centered(cx: i32, cy: i32, w: i32, h: i32) -> Self {
        Self::new(cx - w / 2, cy - h / 2, w, h)
    }
    /// `WorldUtils.ClampToWorld(rect, 0)`.
    pub fn clamp_to_world(&self, input: &NpcAiInput) -> Self {
        let l = 0.max(self.left().min(input.max_tiles_x));
        let t = 0.max(self.top().min(input.max_tiles_y));
        let r = 0.max(self.right().min(input.max_tiles_x));
        let b = 0.max(self.bottom().min(input.max_tiles_y));
        Self::new(l, t, r - l, b - t)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// NPC table helpers (the peer table; re-packed before a resume after a spawn).

/// `NPC.AnyNPCs(type)`.
pub fn any_npcs(ctx: &NpcContext, npc_type: i32) -> bool {
    ctx.npcs.iter().any(|n| n.active != 0 && n.npc_type == npc_type)
}
/// `NPC.CountNPCS(type)`.
pub fn count_npcs(ctx: &NpcContext, npc_type: i32) -> i32 {
    ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == npc_type).count() as i32
}

// ---------------------------------------------------------------------------------------------------------------------
// RNG and luck (GameContent/Luck.cs; `NextFloat` is `(float)NextDouble()`).

pub fn next(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
pub fn next_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
pub fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}
/// `Luck.RollLuck(luck, range)` (`Spawner.RollLuck`).
pub fn roll_luck(rng: &mut UnifiedRandom, luck: f32, range: i32) -> Result<i32, i32> {
    if luck > 0.0 && next_float(rng) < luck {
        let r = next_range(rng, range / 2, range)?;
        return next(rng, r);
    }
    if luck < 0.0 && next_float(rng) < -luck {
        let r = next_range(rng, range, range * 2)?;
        return next(rng, r);
    }
    next(rng, range)
}
/// `Luck.RollBadLuck(luck, range)`.
pub fn roll_bad_luck(rng: &mut UnifiedRandom, luck: f32, range: i32) -> Result<i32, i32> {
    if luck > 0.0 && next_float(rng) < luck {
        let r = next_range(rng, range, range * 2)?;
        return next(rng, r);
    }
    if luck < 0.0 && next_float(rng) < -luck {
        let r = next_range(rng, range / 2, range)?;
        return next(rng, r);
    }
    next(rng, range)
}
/// `Luck.RollOnlyBadLuck(luck, range)`.
pub fn roll_only_bad_luck(rng: &mut UnifiedRandom, luck: f32, range: i32) -> Result<i32, i32> {
    if luck < 0.0 && next_float(rng) < -luck {
        let r = next_range(rng, range / 2, range)?;
        return next(rng, r);
    }
    next(rng, range)
}
/// `Luck.RollBadLuckExtreme(luck, range)`.
pub fn roll_bad_luck_extreme(rng: &mut UnifiedRandom, luck: f32, range: i32) -> Result<i32, i32> {
    if luck > 0.0 && next_float(rng) < luck {
        return next(rng, range * 10);
    }
    if luck < 0.0 && next_float(rng) < -luck {
        return next(rng, range / 10);
    }
    next(rng, range)
}
/// `Luck.RollOnlyBadLuckExtreme(luck, range)`.
pub fn roll_only_bad_luck_extreme(rng: &mut UnifiedRandom, luck: f32, range: i32) -> Result<i32, i32> {
    if luck < 0.0 && next_float(rng) < -luck {
        return next(rng, range / 10);
    }
    Ok(-1)
}

// ---------------------------------------------------------------------------------------------------------------------
// Spawner statics.

/// `Spawner.GetSpawnArea(player, out spawnArea, out safeArea)` for the packed player. Writes `NPC.safeRangeX/Y`
/// (`world.safe_range_x/y`, written back by the host).
pub fn get_spawn_area(sp: &mut NpcSpawner, input: &NpcAiInput) -> (Rect, Rect) {
    let (sw, sh) = (sp.world.s_width / 16, sp.world.s_height / 16);
    let mut num = (sw as f64 * 0.7) as i32;
    let mut num2 = (sh as f64 * 0.7) as i32;
    let mut safe_x = (sw as f64 * 0.52) as i32;
    let mut safe_y = (sh as f64 * 0.52) as i32;
    let held = sp.player.selected_item_type;
    let scope = sp.player.flag(SPAWN_PLAYER_SCOPE);
    if held == 1254 || held == 1299 || scope {
        let mut num3 = 1.5f32;
        if held == 1254 && scope {
            num3 = 1.25;
        } else if held == 1254 || held == 1299 {
            num3 = 1.5;
        } else if scope {
            num3 = 2.0;
        }
        num += (sw as f64 * 0.5 / num3 as f64) as i32;
        num2 += (sh as f64 * 0.5 / num3 as f64) as i32;
        safe_x += (sw as f64 * 0.5 / num3 as f64) as i32;
        safe_y += (sh as f64 * 0.5 / num3 as f64) as i32;
    }
    sp.world.safe_range_x = safe_x;
    sp.world.safe_range_y = safe_y;
    let (tx, ty) = ((sp.player.position_x as i32) >> 4, (sp.player.position_y as i32) >> 4);
    let spawn = Rect::centered(tx, ty, num * 2, num2 * 2).clamp_to_world(input);
    let mut safe = Rect::centered(tx, ty, safe_x * 2, safe_y * 2);
    if sp.world.has(SPAWN_WORLD_DUAL_DUNGEONS) && !sp.player.zone(SPAWN_ZONE_OVERWORLD_HEIGHT) && !sp.player.zone(SPAWN_ZONE_SKY_HEIGHT) {
        safe = Rect::centered(tx, ty, safe_x, safe_y);
    }
    (spawn, safe)
}

/// `Spawner.CheckNotSpawningOnScreen(x, y)`: every active player of the table (`Main.player[0..255]`).
pub fn check_not_spawning_on_screen(ctx: &NpcContext, world: &NpcSpawnWorld, x: i32, y: i32) -> bool {
    let rect = Rect::new(x * 16, y * 16, 16, 16);
    let (num, num2) = (world.s_width / 2, world.s_height / 2);
    let dual = world.has(SPAWN_WORLD_DUAL_DUNGEONS);
    for p in ctx.players {
        if p.active != 0 && (!dual || p.inside_unbreakable_walls == 0) {
            let (cx, cy) = p.center();
            let value = Rect::new(
                (cx - num as f32 - world.safe_range_x as f32) as i32,
                (cy - num2 as f32 - world.safe_range_y as f32) as i32,
                world.s_width + world.safe_range_x * 2,
                world.s_height + world.safe_range_y * 2,
            );
            if rect.intersects(&value) {
                return false;
            }
        }
    }
    true
}

/// `Spawner.CanSpawnInTile(x, y)`.
pub fn can_spawn_in_tile(x: i32, y: i32) -> Result<bool, i32> {
    let c = cell_or_empty(x, y)?;
    if nactive_solid(&c) {
        return Ok(false);
    }
    Ok(!(c.liquid > 0 && c.liquid_type == 1))
}

/// `Spawner.HasTileSpawnSpace(x, y)`.
pub fn has_tile_spawn_space(input: &NpcAiInput, world: &NpcSpawnWorld, x: i32, y: i32) -> Result<bool, i32> {
    let r = Rect::new(x - world.spawn_space_x / 2, y - world.spawn_space_y, world.spawn_space_x, world.spawn_space_y);
    // WorldGen.InWorld(Rectangle, 0): x + width and y + height must also be inside.
    if r.x < 0 || r.right() >= input.max_tiles_x || r.y < 0 || r.bottom() >= input.max_tiles_y {
        return Ok(false);
    }
    for i in r.left()..r.right() {
        for j in r.top()..r.bottom() {
            if !can_spawn_in_tile(i, j)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// `Spawner.FindGroundTile(x, y, out groundTileY)`.
pub fn find_ground_tile(x: i32, y: i32) -> Result<i32, i32> {
    let mut ground = y;
    let t = cell_or_empty(x, y)?.tile_type as i32;
    if tile_is(t, TILE_INHERIT_BELOW)? && solid_tile3(x, y + 1)? {
        ground = y + 1;
    }
    if solid_tile3(x, y)? {
        return Ok(ground);
    }
    for i in y + 1..y + 30 {
        if solid_tile3(x, i)? {
            ground = i;
            break;
        }
    }
    Ok(ground)
}

/// `Spawner.GetSpawnWallType(x, y)`.
pub fn get_spawn_wall_type(x: i32, y: i32) -> Result<i32, i32> {
    let result = cell_or_empty(x, y - 1)?.wall as i32;
    if cell_or_empty(x, y - 2)?.wall == 244 || cell_or_empty(x, y)?.wall == 244 {
        return Ok(244);
    }
    Ok(result)
}

/// `Spawner.SpawnTileOrAboveHasAnyWallInSet(x, y, set)` for one `WALL_*` bit.
pub fn spawn_tile_or_above_has_wall(input: &NpcAiInput, x: i32, y: i32, bit: u32) -> Result<bool, i32> {
    if !in_world(input, x, y, 2) {
        return Ok(false);
    }
    let (Some(t), Some(t2)) = (cell(x, y)?, cell(x, y - 1)?) else { return Ok(false) };
    if wall_is(t.wall as i32, bit)? {
        return Ok(true);
    }
    wall_is(t2.wall as i32, bit)
}

/// `Spawner.GetGemBunnyToSpawn()`.
pub fn gem_bunny(rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let n = next(rng, 100)?;
    Ok(match n {
        _ if n < 5 => 651,
        _ if n < 13 => 652,
        _ if n < 23 => 650,
        _ if n < 35 => 649,
        _ if n < 51 => 648,
        _ if n < 72 => 647,
        _ => 646,
    })
}
/// `Spawner.GetGemSquirrelToSpawn()`.
pub fn gem_squirrel(rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let n = next(rng, 100)?;
    Ok(match n {
        _ if n < 5 => 644,
        _ if n < 13 => 645,
        _ if n < 23 => 643,
        _ if n < 35 => 642,
        _ if n < 51 => 641,
        _ if n < 72 => 640,
        _ => 639,
    })
}
/// `Spawner.RollDragonflyType(tileType)`.
pub fn dragonfly_type(rng: &mut UnifiedRandom, tile_type: i32) -> Result<i32, i32> {
    let list = if tile_type == 53 { [595, 598, 600] } else { [596, 597, 599] };
    Ok(list[next(rng, 3)? as usize])
}
/// `Spawner.GetBasicSlimeToSpawn_ChanceToBeHolidaySlime()`.
fn holiday_slime_chance(rng: &mut UnifiedRandom, world: &NpcSpawnWorld) -> Result<bool, i32> {
    if world.has(SPAWN_WORLD_SKYBLOCK_LOW_TILES) {
        return Ok(next(rng, 4)? == 0);
    }
    Ok(next(rng, 3)? != 0)
}
/// `Spawner.GetBasicSlimeToSpawn(surface, tileType, spawnDist)`.
pub fn basic_slime(rng: &mut UnifiedRandom, input: &NpcAiInput, world: &NpcSpawnWorld, surface: bool, tile_type: i32, spawn_dist: i32) -> Result<i32, i32> {
    if !surface {
        return Ok(if next(rng, 5)? == 0 { -9 } else if next(rng, 2)? == 0 { 1 } else { -8 });
    }
    Ok(match tile_type {
        60 => -10,
        147 | 161 => 147,
        _ => {
            if world.has(SPAWN_WORLD_HALLOWEEN) && holiday_slime_chance(rng, world)? {
                302
            } else if world.has(SPAWN_WORLD_XMAS) && holiday_slime_chance(rng, world)? {
                next_range(rng, 333, 337)?
            } else if next(rng, 3)? == 0 || (spawn_dist < 200 && input.expert_mode == 0) {
                -3
            } else if next(rng, 10)? == 0 && (spawn_dist > 400 || input.expert_mode != 0) {
                -7
            } else {
                1
            }
        }
    })
}

/// `Spawner.Spawning_SandstoneCheck(x, y)`.
pub fn sandstone_check(input: &NpcAiInput, x: i32, y: i32) -> Result<bool, i32> {
    if !in_world(input, x, y, 10) {
        return Ok(false);
    }
    let sand = |xx: i32, yy: i32| -> Result<bool, i32> {
        let c = cell_or_empty(xx, yy)?;
        Ok(c.active && tile_is(c.tile_type as i32, TILE_CONVERSION_SAND)?)
    };
    let mut num = 0;
    for i in 0..8 {
        if !sand(x, y + i)? {
            break;
        }
        num += 1;
        for j in 1..=4 {
            if !sand(x + j, y + i)? {
                break;
            }
            num += 1;
        }
        for k in 1..=4 {
            if !sand(x - k, y + i)? {
                break;
            }
            num += 1;
        }
    }
    Ok(if input.remix_world != 0 { num >= 10 } else { num >= 40 })
}

/// `Spawner.Spawning_FlyingAntlionCheck(x, y)`.
pub fn flying_antlion_check(input: &NpcAiInput, x: i32, y: i32) -> Result<bool, i32> {
    if !in_world(input, x, y, 10) {
        return Ok(false);
    }
    for i in 0..50 {
        if y - i < 10 {
            return Ok(true);
        }
        let w = cell_or_empty(x, y - i)?.wall as i32;
        if !wall_is(w, WALL_CONVERSION_HARDENED_SAND)? && !wall_is(w, WALL_CONVERSION_SANDSTONE)? && w != 223 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `NPC.FindCattailTop(landX, landY, out cattailX, out cattailY)`: (found, x, y). Draws once per candidate tile.
pub fn find_cattail_top(rng: &mut UnifiedRandom, input: &NpcAiInput, land_x: i32, land_y: i32) -> Result<(bool, i32, i32), i32> {
    let (mut cx, mut cy) = (land_x, land_y);
    if !in_world(input, land_x, land_y, 31) {
        return Ok((false, cx, cy));
    }
    let mut num = 1;
    for i in land_x - 30..=land_x + 30 {
        for j in land_y - 20..=land_y + 20 {
            if let Some(t) = cell(i, j)? {
                if t.active && t.tile_type == 519 && t.frame_x >= 180 && next(rng, num)? == 0 {
                    cx = i;
                    cy = j;
                    num += 1;
                }
            }
        }
    }
    Ok((cx != land_x || cy != land_y, cx, cy))
}

/// `Spawner.GetGnomeChance()`.
pub fn gnome_chance(ctx: &NpcContext, input: &NpcAiInput, world: &NpcSpawnWorld) -> i32 {
    let mut num = 10;
    if world.has(SPAWN_WORLD_SKYBLOCK_LOW_TILES) {
        if input.remix_world != 0 {
            num = 20;
        } else {
            num *= 20;
            if any_npcs(ctx, 624) {
                num *= 20;
            }
        }
    }
    if input.remix_world != 0 {
        num /= 2;
    }
    num
}

/// `Spawner.CanSpawnDevourer(X)`.
pub fn can_spawn_devourer(input: &NpcAiInput, world: &NpcSpawnWorld, x: i32) -> bool {
    if !world.has(SPAWN_WORLD_INFECTED) {
        return true;
    }
    if world.has(SPAWN_WORLD_TEAM_BASED_SPAWNS) && !world.done(SPAWN_DOWNED_BOSS2) {
        return false;
    }
    ((x - input.spawn_tile_x).abs() as f64) > input.max_tiles_x as f64 * 0.08
}

// ---------------------------------------------------------------------------------------------------------------------
// Spawn commands.

/// `Spawner.SpawnNPC(X, Y, Type, Start, ai0..ai3, Target)`: the luck draws for a blue slime, the default target,
/// then the kit service that runs `NewNPC` (natural source) and the dual-dungeon particle. The caller sets
/// `state.phase` / `state.waiting` (= SERVICE) and reads the new index from `host.int_value` on resume.
#[allow(clippy::too_many_arguments)]
pub fn spawn_natural(state: &NpcAiState, rng: &mut UnifiedRandom, x: i32, y: i32, npc_type: i32, start: i32, ai: [f32; 4], target: i32) -> Result<NpcCommand, i32> {
    let mut t = npc_type;
    let luck = state.spawner.luck;
    if from_net_id(t)? == 1 {
        if roll_luck(rng, luck, 180)? == 0 {
            t = -4;
        }
        if state.spawner.world.has(SPAWN_WORLD_TENTH_ANNIVERSARY) && roll_luck(rng, luck, 180)? == 0 {
            t = 667;
        }
    }
    let target = if target == 255 { state.spawner.default_target } else { target };
    let mut c = kit_service(KIT_S_SPAWN_NATURAL);
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = t;
    c.ints[4] = start;
    c.ints[5] = target;
    let mut floats = c.floats;
    floats[..4].copy_from_slice(&ai);
    c.floats = floats;
    Ok(c)
}

/// `spawn_natural` at the usual spot `(tileX * 16 + 8, tileY * 16)` with Start 0, no ai, target 255.
pub fn spawn_at_tile(state: &NpcAiState, rng: &mut UnifiedRandom, tile_x: i32, tile_y: i32, npc_type: i32) -> Result<NpcCommand, i32> {
    spawn_natural(state, rng, tile_x * 16 + 8, tile_y * 16, npc_type, 0, [0.0; 4], 255)
}

/// `Spawner.SpawnFrog(x, y)`: one spawn (the draws first).
pub fn spawn_frog(state: &NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, x: i32, y: i32) -> Result<NpcCommand, i32> {
    let luck = state.spawner.luck;
    let t = if !state.spawner.world.done(SPAWN_UNLOCKED_SLIME_YELLOW) && roll_luck(rng, luck, 30)? == 0 && !any_npcs(ctx, 687) {
        687
    } else if roll_luck(rng, luck, state.spawner.world.gold_critter_chance)? == 0 {
        445
    } else {
        361
    };
    spawn_at_tile(state, rng, x, y, t)
}

/// `Spawner.SpawnHornet(x, y)`: one spawn (the draws first).
pub fn spawn_hornet(state: &NpcAiState, rng: &mut UnifiedRandom, x: i32, y: i32) -> Result<NpcCommand, i32> {
    let (a, b, c) = match next(rng, 8)? {
        0 => (-56, -57, 231),
        1 => (-58, -59, 232),
        2 => (-60, -61, 233),
        3 => (-62, -63, 234),
        4 => (-64, -65, 235),
        _ => (-16, -17, 42),
    };
    let t = if next(rng, 4)? == 0 {
        a
    } else if next(rng, 4)? == 0 {
        b
    } else {
        c
    };
    spawn_at_tile(state, rng, x, y, t)
}

/// One step of a kit sub-machine.
pub enum Sub {
    /// Yield this command; call the sub-machine again with the host's answer.
    Yield(NpcCommand),
    /// Finished; the value is the helper's result (the last spawned index for the spawn helpers).
    Done(i32),
}

/// `Spawner.SpawnLavaBaitCritters(x, y)` as a sub-machine on `spawner.sub_phase` / `spawner.sub`. First call with
/// `host = None` (sub_phase must be 0); keep calling with each answer until `Done(index)`. The caller keeps its own
/// phase meanwhile (and sets `state.waiting` = SERVICE when it yields).
pub fn lava_bait_critters(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom, x: i32, y: i32) -> Result<Sub, i32> {
    let (bx, by) = (x * 16 + 8, y * 16);
    let multiple = state.spawner.world.fire_fly_multiple;
    // sub_phase: 0 start; 1..=4 after the k-th optional firefly (or its skip); 5 after the final spawn.
    let mut step = state.spawner.sub_phase;
    if step == 0 {
        if host.is_some() {
            return Err(NPC_ERR_BAD_STATE);
        }
        if next(rng, 3)? == 0 {
            state.spawner.sub_phase = 5;
            return Ok(Sub::Yield(spawn_natural(state, rng, bx, by, 655, 0, [0.0; 4], 255)?));
        }
        if state.input.day_time != 0 {
            state.spawner.sub_phase = 5;
            return Ok(Sub::Yield(spawn_natural(state, rng, bx, by, 653, 0, [0.0; 4], 255)?));
        }
        step = 1;
    } else if step == 5 {
        let h = host.ok_or(NPC_ERR_BAD_HOST)?;
        state.spawner.sub_phase = 0;
        return Ok(Sub::Done(h.int_value));
    } else if host.is_none() {
        return Err(NPC_ERR_BAD_STATE);
    } else {
        step += 1;
    }
    let offsets = [(-16, 0), (16, 0), (0, -16), (0, 16)];
    while step <= 4 {
        let (dx, dy) = offsets[(step - 1) as usize];
        if next(rng, multiple)? == 0 {
            state.spawner.sub_phase = step;
            return Ok(Sub::Yield(spawn_natural(state, rng, bx + dx, by + dy, 654, 0, [0.0; 4], 255)?));
        }
        step += 1;
    }
    state.spawner.sub_phase = 5;
    Ok(Sub::Yield(spawn_natural(state, rng, bx, by, 654, 0, [0.0; 4], 255)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_matches_xna() {
        let a = Rect::new(0, 0, 10, 10);
        assert!(a.contains(0, 0) && a.contains(9, 9) && !a.contains(10, 5));
        assert!(a.intersects(&Rect::new(9, 9, 5, 5)) && !a.intersects(&Rect::new(10, 0, 5, 5)));
        assert_eq!(Rect::centered(10, 10, 5, 4), Rect::new(8, 8, 5, 4));
        let input = NpcAiInput { max_tiles_x: 100, max_tiles_y: 50, ..NpcAiInput::default() };
        assert_eq!(Rect::new(-5, 40, 20, 20).clamp_to_world(&input), Rect::new(0, 40, 15, 10));
    }

    #[test]
    fn luck_rolls_draw_like_luck_cs() {
        // Zero luck: one plain draw.
        let (mut a, mut b) = (UnifiedRandom::new(3), UnifiedRandom::new(3));
        assert_eq!(roll_luck(&mut a, 0.0, 50).unwrap(), b.next_max(50).unwrap());
        // Positive luck that hits: NextFloat, Next(range/2, range), Next(that).
        let (mut a, mut b) = (UnifiedRandom::new(9), UnifiedRandom::new(9));
        let got = roll_luck(&mut a, 1.0, 40).unwrap();
        let _ = b.next_double();
        let r = b.next_range(20, 40).unwrap();
        assert_eq!(got, b.next_max(r).unwrap());
        assert_eq!(roll_only_bad_luck_extreme(&mut a, 0.5, 100).unwrap(), -1);
    }

    #[test]
    fn spawn_area_follows_get_spawn_area() {
        let input = NpcAiInput { max_tiles_x: 8400, max_tiles_y: 2400, ..NpcAiInput::default() };
        let mut sp = NpcSpawner::default();
        sp.world.s_width = 1920;
        sp.world.s_height = 1080;
        sp.player.position_x = 16000.0;
        sp.player.position_y = 4000.0;
        let (spawn, safe) = get_spawn_area(&mut sp, &input);
        // sWidth/16 = 120: num = 84, safeRangeX = 62; sHeight/16 = 67: num2 = 46, safeRangeY = 34.
        assert_eq!(({ sp.world.safe_range_x }, { sp.world.safe_range_y }), (62, 34));
        assert_eq!(spawn, Rect::centered(1000, 250, 168, 92));
        assert_eq!(safe, Rect::centered(1000, 250, 124, 68));
    }

    #[test]
    fn hornet_and_gems_draw_in_order() {
        let (mut a, mut b) = (UnifiedRandom::new(11), UnifiedRandom::new(11));
        let g = gem_bunny(&mut a).unwrap();
        let n = b.next_max(100).unwrap();
        assert_eq!(g == 651, n < 5);
        let state = NpcAiState::default();
        let (mut a, mut b) = (UnifiedRandom::new(5), UnifiedRandom::new(5));
        // NetIdMap with no entry mapping to the blue slime, so no luck draws.
        assert_eq!(trs_npc_spawn_set_tables([0u32].as_ptr(), 1, [0u32].as_ptr(), 1, [0u32].as_ptr(), 1, [0i32; 70].as_ptr(), 70), 0);
        let c = spawn_hornet(&state, &mut a, 10, 20).unwrap();
        let k = b.next_max(8).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (NPC_CMD_SERVICE, KIT_S_SPAWN_NATURAL, 168, 320));
        let t = { c.ints }[3];
        assert!(k > 5 || t != 42);
    }
}
