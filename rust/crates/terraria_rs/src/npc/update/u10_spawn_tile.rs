//! ABI 31 unit 10 `spawn_tile` (plans/npc-spawn-brief.md): the spawn tile search and the boss spawns. **Ported and
//! admitted** (entries 160..=166).
//!
//! Entries (npc/update.rs):
//! * entry 160 `Spawner.FindSpawnTile(player, out x, out y, out xRange)` -> bool (DONE: i0 bool, i1 x, i2 y, i3 xRange)
//! * entry 161 `Spawner.PostCheckChosenSpawnTile(x, y, tileType, wallType)` -> bool
//! * entry 162 `Spawner.SetSpawnFlagsForChosenTile(x, y, groundTileY, tileType, wallType)`
//! * entry 163 `NPC.SpawnOnPlayer(plr, npcType, ai0..ai3)` (static)
//! * entry 164 `NPC.SpawnBoss(x, y, Type, targetPlayerIndex, ai0..ai3)` (static)
//! * entry 165 `NPC.SpawnWOF(pos)` (static)
//! * entry 166 `NPC.SpawnSkeletron(onWho, redHatMode)` (static)
//!
//! Source (pristine NPC.cs): 970-1011 FindSpawnTile (GetSpawnArea and HasTileSpawnSpace = kit); 1023-1049
//! PostCheckChosenSpawnTile; 1051-1282 SetSpawnFlagsForChosenTile (+ 428-441 the dual-dungeon zone scan, service
//! 160009); 81461-81623 SpawnOnPlayer (SpawnBoss = CALL 68); 81650-81704 SpawnBoss; 81300-81407 SpawnWOF;
//! 81408-81460 SpawnSkeletron.
//!
//! Ids: presentation and service `npc_unit_id(10, 0..=999)` = 160000..=160999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit10SpawnTile.cs` (`ServiceUnit10`).
//!
//! | id     | kind    | what |
//! |--------|---------|------|
//! | 160000 | service | `AchievementsHelper.MechaMayhem_Clear()` |
//! | 160001 | service | `AchievementsHelper.MechaMayhem_Start()` |
//! | 160002 | service | `Main.npc[i1].ai[3] = f0` (i1 in 0..=200: pristine also writes the dummy slot 200) |
//! | 160003 | service | `Main.npc[i1].timeLeft *= 20` |
//! | 160004 | service | chat (`ChatColors.BossOrEvent`): i1 = 0 "HasAwoken" with `Main.npc[i2].GetTypeNetName()` (any slot 0..=200; slots < 200 use kit 165004 instead), 1 `Lang.misc[107]`, 2 `Lang.misc[48]`, 3 "HasAwoken" with `Enemies.MoonLord`, 4 "HasAwoken" with `Lang.GetNPCName(35)` |
//! | 160005 | service | `Main.npc[i1].target = i2; targetSetFrame = Main.EverLastingTicker` |
//! | 160006 | service | the first active bobber of player i1 (`Main.projectile` order): bool_value = found, int_value = `(int)Center.X`, float_value = `Center.Y` |
//! | 160007 | service | `Main.npc[i1].netUpdate = true` |
//! | 160008 | service | bool_value = `WorldGen.oceanDepths(i1, i2)` (reads `WorldGen.oceanLevel`) |
//! | 160009 | service | `SetSpawnFlagsForChosenTile_ForDualDungeon(i1, i2)` on the managed Spawner (the zone scan) |
//!
//! Phases (state.phase):
//! * 160, 161: one phase, no yields (draws natively), DONE.
//! * 162: 0 start (yields 160008 only when `isOcean` needs `oceanDepths`); 1 after 160008; 2 after 160009; DONE.
//! * 163: 0 start; 245: 10 after the spawn (yield 160005), 11 after 160005 (has-awoken), 12 after the chat (DONE);
//!   370: 20 after 160006 (spawn), 21 after the spawn (has-awoken) then 12; 398: 30 after the spawn (chat 3) then
//!   12; any other type: the tile search natively (King Slime's CanHit on the native grid), then CALL 68 and 40
//!   (DONE).
//! * 164: 0 start (yields 160000 for the mech bosses); 1 after 160000; 2 after the queen's spawn (160002 next);
//!   3 after a plain spawn; 4 after 160002; 5 after 160001; 6 after 160003; 7 after NET_SEND 23; 8 after the chat.
//!   extra[0] = the new index.
//! * 165: 0 start; 1 after the spawn (has-awoken); 2 after the chat (DONE).
//! * 166: 0 scan; 1 after a type-37 `ai[3] = 1` (NET_SEND 23 next on a server); 2 after that NET_SEND; 3 after the
//!   spawn; 4 after the red-hat `ai[3]`; 5 after `netUpdate`; 6 after the chat (DONE). extra[0] = the type-37 slot
//!   being visited, extra[1] = flag, extra[2] = flag2, extra[3]/[4] = width/height, extra[5] = the new index,
//!   scratch_f[0]/[1] = position.
//!
//! Notes: `Player.FindClosest` in SpawnWOF has no side effect and its result is unused: skipped. Tile reads outside
//! the grid read as an empty tile (pristine would throw), except in SpawnOnPlayer's 245 search where pristine's
//! `catch` returns: there a missing cell returns too.

use super::spawn_kit::{self, cell, cell_or_empty, nactive_solid, next, next_range, wall_is, Rect};
use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

pub const S_MECHA_CLEAR: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 0);
pub const S_MECHA_START: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 1);
pub const S_SET_AI3: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 2);
pub const S_TIME_LEFT_X20: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 3);
pub const S_CHAT: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 4);
pub const S_SET_TARGET: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 5);
pub const S_FIND_BOBBER: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 6);
pub const S_NET_UPDATE: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 7);
pub const S_OCEAN_DEPTHS: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 8);
pub const S_DUAL_DUNGEON_ZONES: i32 = npc_unit_id(NPC_UNIT_SPAWN_TILE, 9);

pub const CHAT_HAS_AWOKEN_NPC: i32 = 0;
pub const CHAT_MISC_107: i32 = 1;
pub const CHAT_MISC_48: i32 = 2;
pub const CHAT_MOON_LORD: i32 = 3;
pub const CHAT_SKELETRON: i32 = 4;

const MAX_NPCS: i32 = NPC_SLOTS as i32;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED
        && matches!(
            entry,
            NPC_ENTRY_FIND_SPAWN_TILE
                | NPC_ENTRY_POST_CHECK_SPAWN_TILE
                | NPC_ENTRY_SET_SPAWN_FLAGS_FOR_TILE
                | NPC_ENTRY_SPAWN_ON_PLAYER
                | NPC_ENTRY_SPAWN_BOSS
                | NPC_ENTRY_SPAWN_WOF
                | NPC_ENTRY_SPAWN_SKELETRON
        )
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match state.args.kind as i32 {
        NPC_ENTRY_FIND_SPAWN_TILE => find_spawn_tile(state, host, rng),
        NPC_ENTRY_POST_CHECK_SPAWN_TILE => post_check(state, host, rng),
        NPC_ENTRY_SET_SPAWN_FLAGS_FOR_TILE => set_flags_for_tile(state, host, rng),
        NPC_ENTRY_SPAWN_ON_PLAYER => spawn_on_player(state, host, ctx, rng),
        NPC_ENTRY_SPAWN_BOSS => spawn_boss(state, host),
        NPC_ENTRY_SPAWN_WOF => spawn_wof(state, host, ctx),
        NPC_ENTRY_SPAWN_SKELETRON => spawn_skeletron(state, host, ctx),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Command helpers.

fn yield_cmd(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn finish(state: &mut NpcAiState, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.waiting = NPC_CMD_DONE;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    finish(state, done_with(0, 0.0))
}

fn service(id: i32, i1: i32, i2: i32, f0: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    c.ints[2] = i2;
    c.floats[0] = f0;
    c
}

/// `NPC.NewNPC(GetBossSpawnSource(player), x, y, type, start, ai0..ai3, target)` (SPAWN_NPC source 3).
#[allow(clippy::too_many_arguments)]
fn boss_spawn(x: i32, y: i32, npc_type: i32, start: i32, ai: [f32; 4], target: i32, player: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
    c.ints[0] = x;
    c.ints[1] = y;
    c.ints[2] = npc_type;
    c.ints[3] = start;
    c.ints[4] = target;
    c.ints[5] = 3;
    c.ints[6] = player;
    let mut f = c.floats;
    f[..4].copy_from_slice(&ai);
    c.floats = f;
    c
}

/// `NetMessage.SendData(23, -1, -1, null, index)`.
fn send_npc(index: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
    c.ints[0] = 23;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = index;
    c
}

/// "Announcement.HasAwoken" with `Main.npc[index].GetTypeNetName()`: the kit service for a real slot, this unit's chat
/// service for the dummy slot 200 (NewNPC found no slot; pristine still announces it).
fn has_awoken(index: i32) -> NpcCommand {
    if (0..MAX_NPCS).contains(&index) {
        let mut c = spawn_kit::kit_service(spawn_kit::KIT_S_HAS_AWOKEN);
        c.ints[1] = index;
        c
    } else {
        service(S_CHAT, CHAT_HAS_AWOKEN_NPC, index, 0.0)
    }
}

/// The packed player must be `index` (the hook packs it for the static entries).
fn require_player(state: &NpcAiState, index: i32) -> Result<NpcSpawnPlayer, i32> {
    let p = state.spawner.player;
    if !(0..PLAYER_SLOTS as i32).contains(&index) || p.index != index {
        return Err(NPC_ERR_BAD_ARGUMENT);
    }
    Ok(p)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 160: Spawner.FindSpawnTile (pristine 970-1011).

fn find_spawn_tile(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_some() || state.phase != 0 {
        return Err(NPC_ERR_BAD_STATE);
    }
    let input = state.input;
    let (area, safe) = spawn_kit::get_spawn_area(&mut state.spawner, &input);
    let sp = state.spawner;
    let invaders = sp.invaders != 0;
    let friendly = sp.spawn_friendly != 0;
    let hard = input.hard_mode != 0;
    for _ in 0..50 {
        let num = next_range(rng, area.left(), area.right())?;
        let mut j = next_range(rng, area.top(), area.bottom())?;
        let c = cell_or_empty(num, j)?;
        if nactive_solid(&c) || (sp.ignore_safe_walls == 0 && wall_is(c.wall as i32, spawn_kit::WALL_HOUSE)?) {
            continue;
        }
        if !invaders
            && (j as f64) < input.world_surface * 0.3499999940395355
            && !friendly
            && ((num as f64) < input.max_tiles_x as f64 * 0.45 || (num as f64) > input.max_tiles_x as f64 * 0.55 || hard)
        {
            state.spawner.sky_mob = 1;
        } else if !invaders && (j as f64) < input.world_surface * 0.44999998807907104 && !friendly && hard && next(rng, 10)? == 0 {
            state.spawner.sky_mob = 1;
        } else {
            while j < input.max_tiles_y && j < area.bottom() && !nactive_solid(&cell_or_empty(num, j)?) {
                j += 1;
            }
            if j >= area.bottom() {
                continue;
            }
        }
        if !safe.contains(num, j) && spawn_kit::has_tile_spawn_space(&input, &state.spawner.world, num, j)? {
            let x_range = num >= safe.left() && num < safe.right();
            let mut d = done_with(1, 0.0);
            d.ints[1] = num;
            d.ints[2] = j;
            d.ints[3] = x_range as i32;
            return finish(state, d);
        }
    }
    done(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 161: Spawner.PostCheckChosenSpawnTile (pristine 1023-1049).

fn post_check(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_some() || state.phase != 0 {
        return Err(NPC_ERR_BAD_STATE);
    }
    let a = state.args.ints;
    let (x, y, tile_type, wall_type) = (a[0], a[1], a[2], a[3]);
    let sp = state.spawner;
    let input = state.input;
    let w = sp.world;
    if sp.zone_dungeon != 0 && (!spawn_kit::tile_is(tile_type, spawn_kit::TILE_DUNGEON)? || wall_type == 0) {
        return finish(state, done_with(0, 0.0));
    }
    if w.has(SPAWN_WORLD_DUAL_DUNGEONS) && cell_or_empty(x, y)?.tile_type == 48 {
        return finish(state, done_with(0, 0.0));
    }
    let up1 = cell_or_empty(x, y - 1)?;
    if up1.liquid > 0 && cell_or_empty(x, y - 2)?.liquid > 0 && up1.liquid_type != 1 && (up1.liquid_type == 3 || up1.liquid_type == 2) {
        return finish(state, done_with(0, 0.0));
    }
    if (tile_type == 477 || tile_type == 492)
        && input.blood_moon == 0
        && input.eclipse == 0
        && w.invasion_type <= 0
        && !w.has(SPAWN_WORLD_PUMPKIN_MOON)
        && !w.has(SPAWN_WORLD_SNOW_MOON)
        && !w.has(SPAWN_WORLD_SLIME_RAIN)
        && next(rng, 100)? < 10
    {
        return finish(state, done_with(0, 0.0));
    }
    finish(state, done_with(1, 0.0))
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 162: Spawner.SetSpawnFlagsForChosenTile (pristine 1051-1282).

fn set_flags_for_tile(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = state.args.ints;
    let (x, y, ground_y, tile_type) = (a[0], a[1], a[2], a[3]);
    match (state.phase, host) {
        (0, None) => {
            if let Some(c) = set_flags_part_a(state, rng, x, y, tile_type)? {
                return yield_cmd(state, 1, c);
            }
            set_flags_part_b(state, rng, x, y, ground_y)
        }
        (1, Some(h)) => {
            state.spawner.is_ocean = (h.bool_value != 0) as u8;
            set_flags_part_b(state, rng, x, y, ground_y)
        }
        (2, Some(_)) => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// Pristine 1053-1243 up to `isOcean`. Returns the `oceanDepths` service when `isOcean` needs it.
fn set_flags_part_a(state: &mut NpcAiState, rng: &mut UnifiedRandom, x: i32, y: i32, tile_type: i32) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let (max_x, max_y) = (input.max_tiles_x, input.max_tiles_y);
    let sp = &mut state.spawner;
    if sp.sky_mob == 0 && sp.no_ground_worms != 0 {
        sp.no_worms = 1;
    }
    let tile = cell_or_empty(x, y)?;
    let up1 = cell_or_empty(x, y - 1)?;
    sp.water_tile = (up1.liquid > 0 && cell_or_empty(x, y - 2)?.liquid > 0 && up1.liquid_type == 0) as u8;
    let (px, py) = (sp.p_x, sp.p_y);
    let ptile = cell_or_empty(px, py)?;
    if tile.tile_type == 367 {
        sp.near_marble = 1;
    } else if tile.tile_type == 368 {
        sp.near_granite = 1;
    } else if ptile.tile_type == 367 {
        sp.near_marble = 1;
    } else if ptile.tile_type == 368 {
        sp.near_granite = 1;
    } else {
        let mut num = next_range(rng, 20, 31)?;
        let num2 = next_range(rng, 1, 4)?;
        if x - num < 0 {
            num = x;
        }
        if y - num < 0 {
            num = y;
        }
        if x + num >= max_x {
            num = max_x - x - 1;
        }
        if y + num >= max_y {
            num = max_y - y - 1;
        }
        let mut i = x - num;
        while i <= x + num {
            let num3 = next_range(rng, 1, 4)?;
            let mut j = y - num;
            while j <= y + num {
                let t = cell_or_empty(i, j)?.tile_type;
                if t == 367 {
                    sp.near_marble = 1;
                }
                if t == 368 {
                    sp.near_granite = 1;
                }
                j += num3;
            }
            i += num2;
        }
        let mut num = next_range(rng, 30, 61)?;
        let num2 = next_range(rng, 3, 7)?;
        if px - num < 0 {
            num = px;
        }
        if py - num < 0 {
            num = py;
        }
        if px + num >= max_x {
            num = max_x - px - 2;
        }
        if py + num >= max_y {
            num = max_y - py - 2;
        }
        let mut k = px - num;
        while k <= px + num {
            let num4 = next_range(rng, 3, 7)?;
            let mut l = py - num;
            while l <= py + num {
                let t = cell_or_empty(k, l)?.tile_type;
                if t == 367 {
                    sp.near_marble = 1;
                }
                if t == 368 {
                    sp.near_granite = 1;
                }
                l += num4;
            }
            k += num2;
        }
    }
    let rock = input.rock_layer;
    let underworld = sp.world.underworld_layer;
    sp.under_ground = ((y as f64) <= rock) as u8;
    if input.remix_world != 0 {
        sp.under_ground = ((y as f64) > rock && y <= max_y - 190) as u8;
    }
    let mut flag = (y as f64) > rock && y < underworld;
    if sp.world.has(SPAWN_WORLD_DONT_STARVE) {
        flag = y < underworld;
    }
    let invaders = sp.invaders != 0;
    if flag && sp.zone_dungeon == 0 && !invaders {
        if next(rng, 3)? == 0 {
            let num5 = next_range(rng, 5, 15)?;
            if x - num5 >= 0 && x + num5 < max_x {
                for m in x - num5..x + num5 {
                    for n in y - num5..y + num5 {
                        if cell_or_empty(m, n)?.wall == 62 {
                            sp.spawn_spider = 1;
                        }
                    }
                }
            }
        } else if ptile.wall == 62 {
            sp.spawn_spider = 1;
        }
    }
    if (y as f64) < rock && y > 200 && sp.zone_dungeon == 0 && !invaders {
        if next(rng, 3)? == 0 {
            let num6 = next_range(rng, 5, 15)?;
            if x - num6 >= 0 && x + num6 < max_x {
                for m in x - num6..x + num6 {
                    for n in y - num6..y + num6 {
                        if wall_is(cell_or_empty(m, n)?.wall as i32, spawn_kit::WALL_UNDERGROUND_DESERT)? {
                            sp.spawn_underground_desert = 1;
                        }
                    }
                }
            }
        } else if wall_is(ptile.wall as i32, spawn_kit::WALL_UNDERGROUND_DESERT)? {
            sp.spawn_underground_desert = 1;
        }
    }
    sp.is_spawning_in_wind_direction = ((px - x) as f32 * sp.world.wind_speed_target > 0.0) as u8;
    sp.surface_spawn = ((y as f64) <= input.world_surface) as u8;
    sp.deeper_than_rock_layer = ((y as f64) >= rock) as u8;
    let ocean_distance = sp.world.ocean_distance;
    let first = (x < ocean_distance || x > max_x - ocean_distance) && spawn_kit::tile_is(tile_type, spawn_kit::TILE_SAND)? && (y as f64) < rock;
    if first {
        sp.is_ocean = 1;
        return Ok(None);
    }
    if tile_type == 53 {
        return Ok(Some(service(S_OCEAN_DEPTHS, x, y, 0.0)));
    }
    sp.is_ocean = 0;
    Ok(None)
}

/// Pristine 1244-1281 from `isBeach`: the remix overrides and the dual-dungeon layer roll (then service 160009).
fn set_flags_part_b(state: &mut NpcAiState, rng: &mut UnifiedRandom, x: i32, y: i32, ground_y: i32) -> Result<NpcCommand, i32> {
    let input = state.input;
    let (max_x, max_y) = (input.max_tiles_x, input.max_tiles_y);
    let rock = input.rock_layer;
    let surface = input.world_surface;
    let sp = &mut state.spawner;
    let underworld = sp.world.underworld_layer;
    let beach = sp.world.beach_distance;
    sp.is_beach = ((y as f64) <= surface && (x < beach || x > max_x - beach)) as u8;
    if input.remix_world != 0 {
        sp.deeper_than_rock_layer = ((y as f64) > surface && (y as f64) < rock) as u8;
        let flag2 = (y as f64) < surface + 5.0;
        let flag3 = y > underworld;
        if flag2 | flag3 {
            sp.raining = 0;
        }
        if flag2 {
            sp.day_time = 0;
        }
        if sp.zone_corrupt != 0 || sp.zone_crimson != 0 {
            sp.is_ocean = 0;
            sp.is_beach = 0;
        }
        if (x as f64) < max_x as f64 * 0.43 || (x as f64) > max_x as f64 * 0.57 {
            if (y as f64) > rock - 200.0 && y < max_y - 200 && next(rng, 2)? == 0 {
                sp.is_ocean = 1;
            }
            if (y as f64) > rock - 200.0 && y < max_y - 200 && next(rng, 2)? == 0 {
                sp.is_beach = 1;
            }
        }
        if (y as f64) > rock - 20.0 {
            if y <= max_y - 190 && next(rng, 3)? != 0 {
                sp.surface_spawn = 1;
                sp.day_time = (next(rng, 2)? == 0) as u8;
            } else if (input.blood_moon != 0 || (input.eclipse != 0 && input.day_time != 0))
                && (x as f64) > max_x as f64 * 0.38 + 50.0
                && (x as f64) < max_x as f64 * 0.62
            {
                sp.surface_spawn = 1;
            }
        }
    }
    if sp.dual_dungeons_spawn_rules != 0 && (y as f64) > surface && y < underworld {
        match next(rng, 7)? {
            0 | 1 => {
                sp.surface_spawn = 1;
                sp.under_ground = 0;
                sp.deeper_than_rock_layer = 0;
            }
            2 => {
                sp.surface_spawn = 0;
                sp.under_ground = 1;
                sp.deeper_than_rock_layer = 0;
            }
            _ => {
                sp.surface_spawn = 0;
                sp.under_ground = 0;
                sp.deeper_than_rock_layer = 1;
            }
        }
        return yield_cmd(state, 2, service(S_DUAL_DUNGEON_ZONES, x, ground_y, 0.0));
    }
    done(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 163: NPC.SpawnOnPlayer (pristine 81461-81623).

fn spawn_on_player(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = state.args.ints;
    let f = state.args.floats;
    let (plr, npc_type) = (a[0], a[1]);
    match (state.phase, host) {
        (0, None) => {}
        // 245: the spawn, then target and the announcement.
        (10, Some(h)) => {
            state.extra[0] = h.int_value;
            return yield_cmd(state, 11, service(S_SET_TARGET, h.int_value, plr, 0.0));
        }
        (11, Some(_)) => {
            let idx = state.extra[0];
            return yield_cmd(state, 12, has_awoken(idx));
        }
        (12, Some(_)) | (40, Some(_)) => return done(state),
        // 370: the bobber, then the spawn and the announcement.
        (20, Some(h)) => {
            if h.bool_value == 0 {
                return done(state);
            }
            let y = (h.float_value as i32).wrapping_add(100);
            return yield_cmd(state, 21, boss_spawn(h.int_value, y, 370, 0, [0.0; 4], 255, plr));
        }
        (21, Some(h)) => return yield_cmd(state, 12, has_awoken(h.int_value)),
        // 398: the announcement after the spawn.
        (30, Some(_)) => return yield_cmd(state, 12, service(S_CHAT, CHAT_MOON_LORD, 0, 0.0)),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    if state.input.net_mode == 1 || (npc_type == 262 && spawn_kit::any_npcs(ctx, 262)) {
        return done(state);
    }
    match npc_type {
        245 => {
            if spawn_kit::any_npcs(ctx, 245) {
                return done(state);
            }
            let p = require_player(state, plr)?;
            let (cx, cy) = p.center();
            let num2 = (cx as i32) / 16;
            let num3 = (cy as i32) / 16;
            let (mut num4, mut num5) = (0, 0);
            for j in num2 - 20..num2 + 20 {
                for k in num3 - 20..num3 + 20 {
                    // pristine's catch: a read outside Main.tile ends the method.
                    let Some(t) = cell(j, k)? else { return done(state) };
                    if t.active && t.tile_type == 237 && t.frame_x == 18 && t.frame_y == 0 {
                        num4 = j;
                        num5 = k;
                    }
                }
            }
            if num4 <= 0 || num5 <= 0 {
                return done(state);
            }
            let mut num6 = num5 - 15;
            let mut num7 = num5 - 15;
            let mut n = num5;
            while n > num5 - 50 {
                if spawn_kit::solid_tile(num4, n)? {
                    num6 = n;
                    break;
                }
                n -= 1;
            }
            for l in num5..num5 + 50 {
                if spawn_kit::solid_tile(num4, l)? {
                    num7 = l;
                    break;
                }
            }
            num5 = (num6 + num6 + num7) / 3;
            yield_cmd(state, 10, boss_spawn(num4 * 16 + 8, num5 * 16, npc_type, 0, [0.0; 4], 255, plr))
        }
        370 => {
            let p = require_player(state, plr)?;
            if !p.flag(SPAWN_PLAYER_ACTIVE) || p.flag(SPAWN_PLAYER_DEAD) {
                return done(state);
            }
            yield_cmd(state, 20, service(S_FIND_BOBBER, plr, 0, 0.0))
        }
        398 => {
            if spawn_kit::any_npcs(ctx, npc_type) {
                return done(state);
            }
            let p = require_player(state, plr)?;
            let (cx, cy) = p.center();
            yield_cmd(state, 30, boss_spawn(cx as i32, (cy as i32).wrapping_sub(150), npc_type, 0, [0.0; 4], 255, plr))
        }
        _ => {
            let p = require_player(state, plr)?;
            match search_spawn_on_player(state, ctx, rng, &p, npc_type)? {
                Some((x, y)) => {
                    let mut c = call(NPC_CALL_SPAWN_BOSS);
                    c.ints[1] = x * 16 + 8;
                    c.ints[2] = y * 16;
                    c.ints[3] = npc_type;
                    c.ints[4] = plr;
                    let mut fl = c.floats;
                    fl[..4].copy_from_slice(&f[..4]);
                    c.floats = fl;
                    yield_cmd(state, 40, c)
                }
                None => done(state),
            }
        }
    }
}

/// The generic tile search of SpawnOnPlayer (pristine 81563-81617): the chosen tile, or None.
fn search_spawn_on_player(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, p: &NpcSpawnPlayer, npc_type: i32) -> Result<Option<(i32, i32)>, i32> {
    let input = state.input;
    let mut flag = false;
    let (mut num10, mut num11) = (0i32, 0i32);
    let (num12, num13) = if npc_type == 316 || npc_type == 82 { (200, 30) } else { (500, 50) };
    let num14 = num12 / 2;
    let (area, safe): (Rect, Rect) = spawn_kit::get_spawn_area(&mut state.spawner, &input);
    let world = state.spawner.world;
    let (pcx, pcy) = p.center();
    for m in 0..num12 {
        let flag2 = m == num12 - 1;
        let flag3 = m >= num14 && world.has(SPAWN_WORLD_SKYBLOCK_LOW_TILES) && npc_type >= 0 && spawn_kit::npc_bits(npc_type)? & spawn_kit::NPC_SET_MIDAIR_ON_SKYBLOCK != 0;
        for _n in 0..num13 {
            let num15 = next_range(rng, area.left(), area.right())?;
            let num16 = next_range(rng, area.top(), area.bottom())?;
            let c = cell_or_empty(num15, num16)?;
            if nactive_solid(&c)
                || (wall_is(c.wall as i32, spawn_kit::WALL_HOUSE)? && m < num12 - 1)
                || (npc_type == 50 && m < num14 && cell_or_empty(num16, num16)?.wall > 0)
            {
                continue;
            }
            for num17 in num16..area.bottom() {
                if (flag3 || nactive_solid(&cell_or_empty(num15, num17)?)) && (flag2 || !safe.contains(num15, num16)) {
                    num10 = num15;
                    num11 = num17;
                    flag = true;
                    break;
                }
            }
            if flag && npc_type == 50 && m < num12 - 100 {
                let num18 = 20;
                let (ax, ay) = (num10 as f32 * 16.0, (num11 - 1) as f32 * 16.0);
                let (bx, by) = (num10 as f32 * 16.0, (num11 - 1 - num18) as f32 * 16.0);
                if !can_hit_points(ax, ay, 16, 16, bx, by, 16, 16)? || !can_hit_points(bx, by, 16, 16, pcx, pcy, 0, 0)? {
                    num10 = 0;
                    num11 = 0;
                    flag = false;
                    continue;
                }
            }
            if flag && !flag2 && !spawn_kit::has_tile_spawn_space(&input, &world, num10, num11)? {
                flag = false;
            }
            if flag {
                break;
            }
        }
        if (!flag || flag2 || spawn_kit::check_not_spawning_on_screen(ctx, &state.spawner.world, num10, num11)) && flag {
            break;
        }
    }
    Ok(if flag { Some((num10, num11)) } else { None })
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 164: NPC.SpawnBoss (pristine 81650-81704).

fn is_mech(t: i32) -> bool {
    matches!(t, 134 | 127 | 126 | 125)
}

fn spawn_boss(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    let a = state.args.ints;
    let f = state.args.floats;
    let (x, y, t, target) = (a[0], a[1], a[2], a[3]);
    let ai = [f[0], f[1], f[2], f[3]];
    let mech = is_mech(t);
    match (state.phase, host) {
        (0, None) => {
            if !(0..=PLAYER_SLOTS as i32).contains(&target) {
                // GetBossSpawnSource(Main.player[target]) would throw: leave it to the managed body. 255 is valid: `Main.player`
                // has 256 entries, and an NPC that never had a target carries it (the pirate captain's ship, DoDeathEvents 216).
                return Err(NPC_ERR_BAD_ARGUMENT);
            }
            if mech {
                return yield_cmd(state, 1, service(S_MECHA_CLEAR, 0, 0, 0.0));
            }
            boss_new_npc(state, x, y, t, target, ai)
        }
        (1, Some(_)) => boss_new_npc(state, x, y, t, target, ai),
        (2, Some(h)) => {
            let idx = h.int_value;
            state.spawner.world.mech_queen = idx;
            state.extra[0] = idx;
            yield_cmd(state, 4, service(S_SET_AI3, idx, 0, idx as f32))
        }
        (3, Some(h)) => {
            state.extra[0] = h.int_value;
            boss_after_spawn(state, mech)
        }
        (4, Some(_)) => boss_after_spawn(state, mech),
        (5, Some(_)) => {
            let idx = state.extra[0];
            yield_cmd(state, 6, service(S_TIME_LEFT_X20, idx, 0, 0.0))
        }
        (6, Some(_)) => {
            let idx = state.extra[0];
            if state.input.net_mode == 2 && idx < MAX_NPCS {
                return yield_cmd(state, 7, send_npc(idx));
            }
            boss_chat(state, t)
        }
        (7, Some(_)) => boss_chat(state, t),
        (8, Some(_)) => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn boss_new_npc(state: &mut NpcAiState, x: i32, y: i32, t: i32, target: i32, ai: [f32; 4]) -> Result<NpcCommand, i32> {
    if t == 127 && state.spawner.world.mech_queen != -1 {
        return yield_cmd(state, 2, boss_spawn(x, y, t, 100, ai, target, target));
    }
    yield_cmd(state, 3, boss_spawn(x, y, t, 1, ai, target, target))
}

fn boss_after_spawn(state: &mut NpcAiState, mech: bool) -> Result<NpcCommand, i32> {
    let idx = state.extra[0];
    if idx == MAX_NPCS {
        return done(state);
    }
    if !(0..MAX_NPCS).contains(&idx) {
        return Err(NPC_ERR_BAD_HOST);
    }
    if mech {
        return yield_cmd(state, 5, service(S_MECHA_START, 0, 0, 0.0));
    }
    yield_cmd(state, 6, service(S_TIME_LEFT_X20, idx, 0, 0.0))
}

fn boss_chat(state: &mut NpcAiState, t: i32) -> Result<NpcCommand, i32> {
    let idx = state.extra[0];
    if t == 127 && state.spawner.world.mech_queen == idx {
        return yield_cmd(state, 8, service(S_CHAT, CHAT_MISC_107, 0, 0.0));
    }
    match t {
        125 => yield_cmd(state, 8, service(S_CHAT, CHAT_MISC_48, 0, 0.0)),
        50 | 82 | 126 | 316 | 398 | 551 | 662 => done(state),
        _ => yield_cmd(state, 8, has_awoken(idx)),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 165: NPC.SpawnWOF (pristine 81300-81375).

fn spawn_wof(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {}
        (1, Some(h)) => return yield_cmd(state, 2, has_awoken(h.int_value)),
        (2, Some(_)) => return done(state),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let input = state.input;
    let world = state.spawner.world;
    let f = state.args.floats;
    let (pos_x, pos_y) = (f[0], f[1]);
    let (max_x, max_y) = (input.max_tiles_x, input.max_tiles_y);
    if pos_y / 16.0 < (max_y - 205) as f32 || world.wof_npc_index >= 0 || input.net_mode == 1 || spawn_kit::any_npcs(ctx, 113) {
        return done(state);
    }
    // Player.FindClosest(pos, 16, 16): no side effect, result unused.
    let num: i32 = if pos_x / 16.0 > (max_x / 2) as f32 { -1 } else { 1 };
    let mut flag = false;
    let mut num2 = pos_x as i32;
    let mut target = 0;
    let mut guard = 0u32;
    while !flag {
        guard += 1;
        if guard > 1_000_000 {
            return Err(NPC_ERR_BAD_STATE);
        }
        flag = true;
        for (i, p) in ctx.players.iter().enumerate().take(PLAYER_SLOTS) {
            if p.active != 0 && p.position_x > num2.wrapping_sub(1200) as f32 && p.position_x < num2.wrapping_add(1200) as f32 {
                num2 = num2.wrapping_sub(num * 16);
                flag = false;
                target = i as i32;
            }
        }
        if num2 / 16 < 20 || num2 / 16 > max_x - 20 {
            flag = true;
        }
    }
    let num4 = num2 / 16;
    let mut num5 = (pos_y as i32) / 16;
    let mut num6 = 0;
    let mut num7 = 1000;
    let liquid = |x: i32, y: i32| -> Result<u8, i32> { Ok(cell_or_empty(x, y)?.liquid) };
    if !spawn_kit::in_world(&input, num4, num5, 2) || spawn_kit::solid_tile(num4, num5)? || liquid(num4, num5 - num6)? >= 100 {
        loop {
            num7 -= 1;
            if num7 <= 0 {
                break;
            }
            if spawn_kit::in_world(&input, num4, num5 - num6, 2) && !spawn_kit::solid_tile(num4, num5 - num6)? && liquid(num4, num5 - num6)? < 100 {
                num5 -= num6;
                break;
            }
            if spawn_kit::in_world(&input, num4, num5 + num6, 2) && !spawn_kit::solid_tile(num4, num5 + num6)? && liquid(num4, num5 + num6)? < 100 {
                num5 += num6;
                break;
            }
            num6 += 1;
        }
    }
    let num8 = world.underworld_layer + 10;
    let num9 = num8 + 70;
    if num5 < num8 {
        num5 = num8;
    }
    if num5 > num9 {
        num5 = num9;
    }
    let num3 = num5 * 16;
    yield_cmd(state, 1, boss_spawn(num2, num3, 113, 0, [0.0; 4], 255, target))
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 166: NPC.SpawnSkeletron (pristine 81408-81460).

fn spawn_skeletron(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let a = state.args.ints;
    let (on_who, red_hat) = (a[0], a[1] != 0);
    match (state.phase, host) {
        (0, None) => {
            let flag = !ctx.npcs.iter().any(|n| n.active != 0 && n.npc_type == 35);
            let mut flag2 = false;
            let (mut zx, mut zy, mut w, mut h) = (0.0f32, 0.0f32, 0, 0);
            for n in ctx.npcs.iter() {
                if n.active == 0 {
                    continue;
                }
                if n.npc_type == 37 || n.npc_type == 54 {
                    flag2 = true;
                    zx = n.position_x;
                    zy = n.position_y;
                    w = n.width;
                    h = n.height;
                }
            }
            state.extra[1] = flag as i32;
            state.extra[2] = flag2 as i32;
            state.extra[3] = w;
            state.extra[4] = h;
            state.scratch_f[0] = zx;
            state.scratch_f[1] = zy;
            skeletron_next_37(state, ctx, 0, on_who)
        }
        (1, Some(_)) => {
            let j = state.extra[0];
            if state.input.net_mode == 2 {
                return yield_cmd(state, 2, send_npc(j));
            }
            skeletron_next_37(state, ctx, j + 1, on_who)
        }
        (2, Some(_)) => {
            let j = state.extra[0];
            skeletron_next_37(state, ctx, j + 1, on_who)
        }
        (3, Some(hr)) => {
            let idx = hr.int_value;
            state.extra[5] = idx;
            if red_hat {
                return yield_cmd(state, 4, service(S_SET_AI3, idx, 0, 1.0));
            }
            yield_cmd(state, 5, service(S_NET_UPDATE, idx, 0, 0.0))
        }
        (4, Some(_)) => {
            let idx = state.extra[5];
            yield_cmd(state, 5, service(S_NET_UPDATE, idx, 0, 0.0))
        }
        (5, Some(_)) => yield_cmd(state, 6, service(S_CHAT, CHAT_SKELETRON, 0, 0.0)),
        (6, Some(_)) => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// Visit the next active type-37 NPC at or after `from` (`ai[3] = 1`), or spawn Skeletron when the scan allows it.
fn skeletron_next_37(state: &mut NpcAiState, ctx: &NpcContext, from: i32, on_who: i32) -> Result<NpcCommand, i32> {
    let start = from.max(0) as usize;
    if let Some((j, _)) = ctx.npcs.iter().enumerate().skip(start).find(|(_, n)| n.active != 0 && n.npc_type == 37) {
        state.extra[0] = j as i32;
        return yield_cmd(state, 1, service(S_SET_AI3, j as i32, 0, 1.0));
    }
    if state.extra[1] != 0 && state.extra[2] != 0 {
        if !(0..=PLAYER_SLOTS as i32).contains(&on_who) {
            return Err(NPC_ERR_BAD_ARGUMENT);
        }
        let x = (state.scratch_f[0] as i32).wrapping_add(state.extra[3] / 2);
        let y = (state.scratch_f[1] as i32).wrapping_add(state.extra[4] / 2);
        return yield_cmd(state, 3, boss_spawn(x, y, 35, 0, [0.0; 4], 255, on_who));
    }
    done(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zero_tables() {
        let z = vec![0u32; 1024];
        let n = vec![0i32; 70];
        assert_eq!(spawn_kit::trs_npc_spawn_set_tables(z.as_ptr(), 1024, z.as_ptr(), 1024, z.as_ptr(), 1024, n.as_ptr(), 70), 0);
    }

    fn input() -> NpcAiInput {
        NpcAiInput { max_tiles_x: 200, max_tiles_y: 200, world_surface: 60.0, rock_layer: 100.0, ..NpcAiInput::default() }
    }

    fn spawner(player: i32) -> NpcSpawner {
        let mut sp = NpcSpawner { player_index: player, ..NpcSpawner::default() };
        sp.world.s_width = 640;
        sp.world.s_height = 480;
        sp.world.spawn_space_x = 2;
        sp.world.spawn_space_y = 3;
        sp.world.mech_queen = -1;
        sp.world.wof_npc_index = -1;
        sp.world.underworld_layer = 180;
        sp.player.index = player;
        sp.player.position_x = 1600.0;
        sp.player.position_y = 1200.0;
        sp.player.width = 20;
        sp.player.height = 42;
        sp.player.flags = SPAWN_PLAYER_ACTIVE;
        sp
    }

    /// Run an entry to DONE, answering every command with `answer(command)` -> (int_value, bool_value, float_value).
    /// Returns the commands seen (DONE last) and the final state.
    fn drive(entry: i32, args: NpcCommand, sp: NpcSpawner, input: NpcAiInput, ns: &[NpcPeer], mut answer: impl FnMut(&NpcCommand) -> (i32, u8, f32)) -> (Vec<NpcCommand>, NpcAiState) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0].active = 1;
        ps[0].position_x = 1600.0;
        ps[0].position_y = 1200.0;
        ps[0].width = 20;
        ps[0].height = 42;
        let rng = NpcRng::from_rng(&UnifiedRandom::new(1234));
        let args = NpcCommand { kind: entry as u16, ..args };
        let (mut state, mut command) = (NpcAiState::default(), NpcCommand::default());
        assert_eq!(trs_npc_spawn_start(&args, &sp, &input, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut command), 0, "start {entry}");
        let mut seen = vec![command];
        for _ in 0..64 {
            if { command.kind } == NPC_CMD_DONE {
                return (seen, state);
            }
            let (iv, bv, fv) = answer(&command);
            let host = NpcHostResult { int_value: iv, bool_value: bv, float_value: fv, rng: state.rng, ..NpcHostResult::default() };
            let mut next = NpcAiState::default();
            assert_eq!(trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut command), 0, "resume {entry}");
            state = next;
            seen.push(command);
        }
        panic!("entry {entry} did not finish");
    }

    fn peers() -> Vec<NpcPeer> {
        vec![NpcPeer::default(); NPC_SLOTS]
    }

    #[test]
    fn find_spawn_tile_finds_ground_or_gives_up() {
        zero_tables();
        // Solid floor from y = 90 (tile type 1 solid).
        let _g = crate::npc::ai_118::tests::grid_tiles(200, 200, |_, y| crate::tile_grid::TileRecord {
            present: 1,
            tile_type: if y >= 90 { 1 } else { 0 },
            s_header: if y >= 90 { 0x20 } else { 0 },
            ..crate::tile_grid::TileRecord::default()
        });
        let mut solid = [0u8; 1024];
        solid[1] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        let mut args = NpcCommand::default();
        args.ints[0] = 0;
        let (seen, _) = drive(NPC_ENTRY_FIND_SPAWN_TILE, args, spawner(0), input(), &peers(), |_| (0, 0, 0.0));
        let d = *seen.last().unwrap();
        assert_eq!(seen.len(), 1, "no host commands");
        let ints = d.ints;
        if ints[0] != 0 {
            assert_eq!(ints[2], 90, "lands on the floor");
        }
    }

    #[test]
    fn post_check_and_flags_run_to_done() {
        zero_tables();
        let _g = crate::npc::ai_118::tests::grid_tiles(200, 200, |_, _| crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() });
        let mut args = NpcCommand::default();
        args.ints = [100, 80, 477, 0, 0, 0, 0, 0];
        let (seen, _) = drive(NPC_ENTRY_POST_CHECK_SPAWN_TILE, args, spawner(0), input(), &peers(), |_| (0, 0, 0.0));
        assert_eq!(seen.len(), 1);
        // Flags: tile 53 near the edge in the ocean range asks oceanDepths.
        let mut sp = spawner(0);
        sp.p_x = 100;
        sp.p_y = 75;
        sp.world.ocean_distance = 10;
        sp.world.wind_speed_target = 0.5;
        args.ints = [150, 80, 53, 0, 0, 0, 0, 0];
        args.ints[2] = 80;
        args.ints[3] = 53;
        let (seen, state) = drive(NPC_ENTRY_SET_SPAWN_FLAGS_FOR_TILE, args, sp, input(), &peers(), |c| {
            assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, S_OCEAN_DEPTHS));
            (0, 1, 0.0)
        });
        assert_eq!(seen.len(), 2);
        assert_eq!(({ state.spawner.is_ocean }, { state.spawner.surface_spawn }, { state.spawner.under_ground }), (1, 0, 1));
        assert_eq!({ state.spawner.is_spawning_in_wind_direction }, 0);
        // Dual dungeons: the zone scan service after the layer roll.
        let mut sp = spawner(0);
        sp.dual_dungeons_spawn_rules = 1;
        args.ints = [100, 120, 120, 1, 0, 0, 0, 0];
        let (seen, _) = drive(NPC_ENTRY_SET_SPAWN_FLAGS_FOR_TILE, args, sp, input(), &peers(), |_| (0, 0, 0.0));
        assert_eq!({ seen[0].ints }[0], S_DUAL_DUNGEON_ZONES);
    }

    #[test]
    fn spawn_boss_mech_and_plain() {
        zero_tables();
        let mut args = NpcCommand::default();
        args.ints = [800, 900, 125, 0, 0, 0, 0, 0];
        let (seen, _) = drive(NPC_ENTRY_SPAWN_BOSS, args, spawner(0), input(), &peers(), |c| if { c.kind } == NPC_CMD_SPAWN_NPC { (7, 0, 0.0) } else { (0, 0, 0.0) });
        let ids: Vec<(u16, i32)> = seen.iter().map(|c| ({ c.kind }, { c.ints }[0])).collect();
        assert_eq!(ids, vec![(NPC_CMD_SERVICE, S_MECHA_CLEAR), (NPC_CMD_SPAWN_NPC, 800), (NPC_CMD_SERVICE, S_MECHA_START), (NPC_CMD_SERVICE, S_TIME_LEFT_X20), (NPC_CMD_SERVICE, S_CHAT), (NPC_CMD_DONE, 0)]);
        assert_eq!(({ seen[1].ints }[3], { seen[1].ints }[5], { seen[1].ints }[6]), (1, 3, 0));
        // The queen: start 100, mechQueen written, ai[3] set, misc[107].
        let mut sp = spawner(0);
        sp.world.mech_queen = 0;
        args.ints = [800, 900, 127, 0, 0, 0, 0, 0];
        let (seen, state) = drive(NPC_ENTRY_SPAWN_BOSS, args, sp, input(), &peers(), |c| if { c.kind } == NPC_CMD_SPAWN_NPC { (9, 0, 0.0) } else { (0, 0, 0.0) });
        assert_eq!({ state.spawner.world.mech_queen }, 9);
        assert_eq!(({ seen[1].ints }[3], { seen[2].ints }[0], { seen[2].floats }[0]), (100, S_SET_AI3, 9.0));
        assert_eq!(({ seen[5].ints }[0], { seen[5].ints }[1]), (S_CHAT, CHAT_MISC_107));
        // No slot: stops after the spawn.
        args.ints = [800, 900, 4, 0, 0, 0, 0, 0];
        let (seen, _) = drive(NPC_ENTRY_SPAWN_BOSS, args, spawner(0), input(), &peers(), |_| (200, 0, 0.0));
        assert_eq!(seen.len(), 2);
    }

    #[test]
    fn spawn_on_player_moon_lord_and_search() {
        zero_tables();
        let _g = crate::npc::ai_118::tests::grid_tiles(200, 200, |_, _| crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() });
        let mut args = NpcCommand::default();
        args.ints = [0, 398, 0, 0, 0, 0, 0, 0];
        let (seen, _) = drive(NPC_ENTRY_SPAWN_ON_PLAYER, args, spawner(0), input(), &peers(), |_| (3, 0, 0.0));
        assert_eq!(({ seen[0].kind }, { seen[0].ints }[0], { seen[0].ints }[1]), (NPC_CMD_SPAWN_NPC, 1610, 1221 - 150));
        assert_eq!({ seen[1].ints }[1], CHAT_MOON_LORD);
        // An open sky with no ground: the search gives up without spawning.
        args.ints = [0, 4, 0, 0, 0, 0, 0, 0];
        let (seen, _) = drive(NPC_ENTRY_SPAWN_ON_PLAYER, args, spawner(0), input(), &peers(), |_| (0, 0, 0.0));
        assert_eq!(seen.len(), 1);
        // Client: nothing.
        let inp = NpcAiInput { net_mode: 1, ..input() };
        let (seen, _) = drive(NPC_ENTRY_SPAWN_ON_PLAYER, args, spawner(0), inp, &peers(), |_| (0, 0, 0.0));
        assert_eq!(seen.len(), 1);
    }

    #[test]
    fn wof_and_skeletron() {
        zero_tables();
        let _g = crate::npc::ai_118::tests::grid_tiles(200, 200, |_, _| crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() });
        let mut args = NpcCommand::default();
        args.floats[0] = 1000.0;
        args.floats[1] = 190.0 * 16.0;
        let (seen, _) = drive(NPC_ENTRY_SPAWN_WOF, args, spawner(-1), input(), &peers(), |_| (5, 0, 0.0));
        assert_eq!({ seen[0].kind }, NPC_CMD_SPAWN_NPC);
        assert_eq!(({ seen[0].ints }[2], { seen[0].ints }[1], { seen[0].ints }[6]), (113, 190 * 16, 0));
        assert_eq!(({ seen[1].ints }[0], { seen[1].ints }[1]), (spawn_kit::KIT_S_HAS_AWOKEN, 5));
        // Skeletron: the old man (37) gets ai[3] = 1 and a sync on a server, then the spawn at his center.
        let mut ns = peers();
        ns[4] = NpcPeer { active: 1, npc_type: 37, position_x: 320.0, position_y: 640.0, width: 18, height: 40, ..NpcPeer::default() };
        let mut args = NpcCommand::default();
        args.ints = [0, 1, 0, 0, 0, 0, 0, 0];
        let inp = NpcAiInput { net_mode: 2, ..input() };
        let (seen, _) = drive(NPC_ENTRY_SPAWN_SKELETRON, args, spawner(0), inp, &ns, |c| if { c.kind } == NPC_CMD_SPAWN_NPC { (11, 0, 0.0) } else { (0, 0, 0.0) });
        let ids: Vec<(u16, i32)> = seen.iter().map(|c| ({ c.kind }, { c.ints }[0])).collect();
        assert_eq!(ids, vec![(NPC_CMD_SERVICE, S_SET_AI3), (NPC_CMD_NET_SEND, 23), (NPC_CMD_SPAWN_NPC, 329), (NPC_CMD_SERVICE, S_SET_AI3), (NPC_CMD_SERVICE, S_NET_UPDATE), (NPC_CMD_SERVICE, S_CHAT), (NPC_CMD_DONE, 0)]);
        assert_eq!({ seen[2].ints }[1], 660);
    }
}
