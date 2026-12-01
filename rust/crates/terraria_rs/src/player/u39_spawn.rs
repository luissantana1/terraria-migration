//! ABI 35 unit 39 `spawn`: `Spawn` (624), `Spawn_SetPositionAtWorldSpawn` (625), `Spawn_SetPosition` (626),
//! `Spawn_SetPositionAtTeamSpawn` (627), `FindSpawn` (631), `RemoveSpawn` (632) and `ChangeSpawn` (633).
//!
//! Brief: plans/player-abi35-brief.md. Pristine: Spawn 37893-38069, Spawn_SetPositionAtWorldSpawn 38165-38175, Spawn_SetPosition
//! 38346-38350, Spawn_SetPositionAtTeamSpawn 38352-38370, FindSpawn 55380-55397, RemoveSpawn 55399-55421, ChangeSpawn 55423-55459.
//! The static helpers Spawn_ForceClearArea (38273), CheckSpawn (55321) and CheckSpawn_Internal (55330) have no entry and no hook:
//! they are CALLs inline from these ports (794 world writes, 787 the room check with its messages), as the coordinator directed.
//! Pristine's Spawn_GetPositionAtWorldSpawn / Spawn_GetPositionAtSpawn / Spawn_IsAreaValidSpawn are managed helpers read in the
//! CALLs 792 and 793.
//!
//! The spawn list (spN, spI, spX, spY: 200 entries) is managed statics: CALLs 786 (find), 803 (remove), 804 (change) only.
//! Native: the record fields SpawnX/SpawnY, the positions, the timers and the flags.
//!
//! Args (Spawn): ints[0] context (PlayerSpawnContext: 0 ReviveFromDeath, 1 SpawningIntoWorld, 2 RecallFromItem, 3 TeamSwap).
//! Locals (Spawn): locals[0] flag (dead when spawning into the world), locals[1] flag2 (active before), locals[2..=3] floorX and
//! floorY, locals[4] team found, locals_f[0..=1] the spectating camera position.

use super::u12_tiles::{in_world, kill_tile};
use super::*;

/// Admitted: every entry of the unit is ported (the seven hooked entries).
pub const ADMITTED: bool = true;

/// Per-entry admission. The static helpers (628..630) are not entries.
pub fn admits(entry: i32) -> bool {
    ADMITTED && matches!(entry, PLAYER_ENTRY_SPAWN | PLAYER_ENTRY_SPAWN_SET_POSITION_AT_WORLD_SPAWN | PLAYER_ENTRY_SPAWN_SET_POSITION | PLAYER_ENTRY_SPAWN_SET_POSITION_AT_TEAM_SPAWN | PLAYER_ENTRY_FIND_SPAWN | PLAYER_ENTRY_REMOVE_SPAWN | PLAYER_ENTRY_CHANGE_SPAWN)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        PLAYER_ENTRY_SPAWN => spawn(state, host, ctx),
        PLAYER_ENTRY_SPAWN_SET_POSITION_AT_WORLD_SPAWN => set_position_at_world_spawn(state, host, ctx.input),
        PLAYER_ENTRY_SPAWN_SET_POSITION => {
            let [floor_x, floor_y, ..] = { state.args.ints };
            set_position(&mut state.record, floor_x, floor_y);
            finish(state, done())
        }
        PLAYER_ENTRY_SPAWN_SET_POSITION_AT_TEAM_SPAWN => set_position_at_team_spawn(state, host, ctx.input),
        PLAYER_ENTRY_FIND_SPAWN => find_spawn(state, host),
        PLAYER_ENTRY_REMOVE_SPAWN => remove_spawn(state, host),
        PLAYER_ENTRY_CHANGE_SPAWN => change_spawn(state, host),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

fn owner(state: &PlayerState) -> bool {
    state.record.who_am_i == state.input.my_player
}

fn ans(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

/// `Spawn_SetPosition(floorX, floorY)` (pristine 38346): `position.X = floorX * 16 + 8 - width / 2; position.Y = floorY * 16 - height`.
fn set_position(r: &mut PlayerRecord, floor_x: i32, floor_y: i32) {
    r.position_x = (floor_x * 16 + 8 - r.width / 2) as f32;
    r.position_y = (floor_y * 16 - r.height) as f32;
}

fn call_ints(id: i32, ints: &[i32]) -> PlayerCommand {
    let mut c = call(id);
    for (k, v) in ints.iter().enumerate() {
        c.ints[k + 1] = *v;
    }
    c
}

/// The entry's own finish (`finish` plus the DONE).
fn done_finish(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

// ---- FindSpawn (631) ------------------------------------------------------------------------------------------

/// `FindSpawn()` (pristine 55380): the list lookup (CALL 786) sets SpawnX/SpawnY when it finds the world's entry, or -1 at the
/// first empty slot. Reports the result of the lookup through `apply_find`.
fn find_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            state.phase = 1;
            yield_at(state, 1, call_ints(PLAYER_CALL_SPAWN_FIND, &[]))
        }
        1 => {
            apply_find(&mut state.record, ans(host)?);
            done_finish(state)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The FindSpawn answer: ints[0] 1 when the lookup sets the spawn, ints[1] the spawn X, ints[2] the spawn Y; the empty-slot case
/// reports ints[0] 2 (both -1).
fn apply_find(r: &mut PlayerRecord, h: &PlayerHostResult) {
    match h.ints[0] {
        1 => {
            r.spawn_x = h.ints[1];
            r.spawn_y = h.ints[2];
        }
        2 => {
            r.spawn_x = -1;
            r.spawn_y = -1;
        }
        _ => {}
    }
}

// ---- RemoveSpawn (632) and ChangeSpawn (633) --------------------------------------------------------------------------

/// `RemoveSpawn()` (pristine 55399): SpawnX and SpawnY become -1 and the world's entry leaves the list (CALL 803).
fn remove_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let _ = host;
    match state.phase {
        0 => {
            state.record.spawn_x = -1;
            state.record.spawn_y = -1;
            state.phase = 1;
            yield_at(state, 1, call_ints(PLAYER_CALL_SPAWN_REMOVE_LIST, &[]))
        }
        1 => done_finish(state),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `ChangeSpawn(x, y)` (pristine 55423): the list update (CALL 804 with x and y), then `FindSpawn()`.
fn change_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let [x, y, ..] = { state.args.ints };
    match state.phase {
        0 => {
            state.phase = 1;
            yield_at(state, 1, call_ints(PLAYER_CALL_SPAWN_CHANGE_LIST, &[x, y]))
        }
        1 => {
            state.phase = 2;
            yield_at(state, 2, call_ints(PLAYER_CALL_SPAWN_FIND, &[]))
        }
        2 => {
            apply_find(&mut state.record, ans(host)?);
            done_finish(state)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- Spawn_SetPositionAtWorldSpawn (625) and Spawn_SetPositionAtTeamSpawn (627) -------------------------------------

/// The floor and the two flags of a spawn tile resolution (CALL 792 world, 793 team): `flag` the managed `ref` helper's answer and
/// `valid` `Spawn_IsAreaValidSpawn` (only read when `flag`).
fn place_from_tile(state: &mut PlayerState, input: &PlayerWorldInput, floor_x: i32, floor_y: i32, flag: bool, valid: bool) -> Result<PlayerCommand, i32> {
    set_position(&mut state.record, floor_x, floor_y);
    if flag && !valid {
        // Spawn_ForceClearArea(floorX, floorY), then the entry finishes (phase 9).
        force_clear_begin(state, floor_x, floor_y, 9);
        return match force_clear_drive(state, input)? {
            Some(c) => Ok(c),
            None => finish(state, done()),
        };
    }
    finish(state, done())
}

/// `Spawn_SetPositionAtWorldSpawn()` (pristine 38165): floor = Main.spawnTile, the managed resolution (CALL 792).
fn set_position_at_world_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>, input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            state.phase = 1;
            yield_at(state, 1, call_ints(PLAYER_CALL_SPAWN_WORLD_TILE, &[]))
        }
        1 => {
            let h = ans(host)?;
            let (fx, fy, flag, valid) = (h.ints[0], h.ints[1], h.ints[2] != 0, h.ints[3] != 0);
            place_from_tile(state, input, fx, fy, flag, valid)
        }
        FORCE_CLEAR_FIRST..=FORCE_CLEAR_LAST => match force_clear_drive(state, input)? {
            Some(c) => Ok(c),
            None => finish(state, done()),
        },
        9 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `Spawn_SetPositionAtTeamSpawn(context)` (pristine 38352): nothing unless the team seed is on and the team has a spawn point.
fn set_position_at_team_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>, input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            state.phase = 1;
            yield_at(state, 1, call_ints(PLAYER_CALL_SPAWN_TEAM_TILE, &[]))
        }
        1 => {
            let h = ans(host)?;
            if h.ints[0] == 0 {
                return finish(state, done());
            }
            let (fx, fy, flag, valid) = (h.ints[1], h.ints[2], h.ints[3] != 0, h.ints[4] != 0);
            place_from_tile(state, input, fx, fy, flag, valid)
        }
        FORCE_CLEAR_FIRST..=FORCE_CLEAR_LAST => match force_clear_drive(state, input)? {
            Some(c) => Ok(c),
            None => finish(state, done()),
        },
        9 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- CheckSpawn (static helper, pristine 55321-55378), native ----------------------------------------------------

/// The phases of CheckSpawn (Spawn's owner branch): CHECK_FIRST is the native tile checks; CHECK_FIRST + 1 the obstructed
/// message (CALL 815, result false); + 2 the room check (CALL 816, then + 3); + 3 the room message (CALL 817, result false).
const CHECK_FIRST: u16 = 40;
const CHECK_LAST: u16 = 43;
/// The force clear phases (Spawn_ForceClearArea): 60..=63 (the tile loop, its KillTile, its liquid CALL).
pub(super) const FORCE_CLEAR_FIRST: u16 = 60;
const FORCE_CLEAR_LAST: u16 = 63;

/// One tile of the grid as CheckSpawn and Spawn_ForceClearArea read it: `Main.tile[x, y]` (None for a null entry).
#[derive(Clone, Copy)]
struct TileRead {
    active: bool,
    nactive: bool,
    tile_type: i32,
    liquid: u8,
}

/// `Main.tile[x, y]` from the native grid, `Main.tileSolid[type]` (with the override of CheckSpawn: type 379 is solid
/// while CheckSpawn runs) and `Main.tileSolidTop[type]`.
fn tile_read(x: i32, y: i32) -> Result<Option<TileRead>, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Err(PLAYER_ERR_GRID);
    }
    let t = g.records[x as usize * g.height + y as usize];
    if t.present == 0 {
        return Ok(None);
    }
    let s = t.s_header;
    Ok(Some(TileRead { active: s & 0x20 != 0, nactive: s & 0x60 == 0x20, tile_type: t.tile_type as i32, liquid: t.liquid }))
}

/// `Main.tileSolid[type]` and `Main.tileSolidTop[type]` from the grid's tables.
fn tile_solid(ty: i32, check_override_379: bool) -> Result<(bool, bool), i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    let solid = (check_override_379 && ty == 379) || *g.solid.get(ty as usize).ok_or(PLAYER_ERR_BAD_STATE)? != 0;
    let top = *g.solid_top.get(ty as usize).ok_or(PLAYER_ERR_BAD_STATE)? != 0;
    Ok((solid, top))
}

/// The outcome of CheckSpawn's native part: false at once, false after the obstructed message, or the room check to run.
enum CheckEval {
    Fail,
    Obstructed,
    Room,
}

/// `CheckSpawn_Internal(x, y)` up to the room check (pristine 55330-55355), with `tileSolid[379]` set as CheckSpawn does.
/// Pristine's bound `y > Main.maxTilesX - 10` is kept as written.
fn check_spawn_eval(input: &PlayerWorldInput, x: i32, y: i32) -> Result<CheckEval, i32> {
    if x < 10 || x > input.max_tiles_x - 10 || y < 10 || y > input.max_tiles_x - 10 {
        return Ok(CheckEval::Fail);
    }
    let Some(above) = tile_read(x, y - 1)? else { return Ok(CheckEval::Fail) };
    if !above.active || above.tile_type != 79 {
        return Ok(CheckEval::Fail);
    }
    for i in (x - 1)..=(x + 1) {
        for j in (y - 3)..y {
            let Some(t) = tile_read(i, j)? else { return Ok(CheckEval::Fail) };
            let (solid, top) = tile_solid(t.tile_type, true)?;
            if t.nactive && solid && !top {
                return Ok(CheckEval::Obstructed);
            }
        }
    }
    Ok(CheckEval::Room)
}

/// CheckSpawn for Spawn's owner branch: `locals[8..=9]` the spawn point, `locals[10]` the result (1 valid). The native checks
/// run here; the messages and the room check are CALLs (815, 816, 817). Returns the command to yield, or None when the check
/// is over (the phase is then 6, Spawn's continuation).
fn check_spawn_drive(state: &mut PlayerState, host: Option<&PlayerHostResult>, input: &PlayerWorldInput) -> Result<Option<PlayerCommand>, i32> {
    let (x, y) = (state.locals[8], state.locals[9]);
    match state.phase {
        CHECK_FIRST => match check_spawn_eval(input, x, y)? {
            CheckEval::Fail => {
                state.locals[10] = 0;
                state.phase = 6;
                Ok(None)
            }
            CheckEval::Obstructed => {
                state.locals[10] = 0;
                state.phase = 6;
                Ok(Some(yield_at(state, 6, call_ints(PLAYER_CALL_SPAWN_CHECK_OBSTRUCTED, &[]))?))
            }
            CheckEval::Room => {
                state.phase = CHECK_FIRST + 2;
                Ok(Some(yield_at(state, CHECK_FIRST + 3, call_ints(PLAYER_CALL_SPAWN_CHECK_ROOM, &[x, y - 1]))?))
            }
        },
        // The room check answered: ints[0] StartRoomCheck, ints[1] roomCheckFailureReason.
        43 => {
            let h = ans(host)?;
            if h.int_value != 0 {
                state.locals[10] = 1;
                state.phase = 6;
                Ok(None)
            } else {
                state.locals[10] = 0;
                let reason = h.ints[1];
                state.phase = 6;
                Ok(Some(yield_at(state, 6, call_ints(PLAYER_CALL_SPAWN_CHECK_ROOM_MESSAGE, &[reason]))?))
            }
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- Spawn_ForceClearArea (static helper, pristine 38273-38294), native loop ----------------------------------------

/// Starts the force clear of the 3 x 3 area above the floor (x -1..=+1, y -3..-1), resuming at `resume`.
pub(super) fn force_clear_begin(state: &mut PlayerState, floor_x: i32, floor_y: i32, resume: u16) {
    state.locals[12] = floor_x;
    state.locals[13] = floor_y;
    state.locals[14] = floor_x - 1;
    state.locals[15] = floor_y - 3;
    state.locals[16] = resume as i32;
    state.phase = FORCE_CLEAR_FIRST;
}

/// Runs the force clear until it yields (a KillTile, a liquid CALL) or finishes (the phase is then `resume`, returns None).
pub(super) fn force_clear_drive(state: &mut PlayerState, input: &PlayerWorldInput) -> Result<Option<PlayerCommand>, i32> {
    let (fx, fy) = (state.locals[12], state.locals[13]);
    loop {
        match state.phase {
            FORCE_CLEAR_FIRST => {
                // for (i = fx - 1; i < fx + 2; i++) for (j = fy - 3; j < fy; j++)
                if state.locals[14] >= fx + 2 {
                    state.phase = state.locals[16] as u16;
                    return Ok(None);
                }
                if state.locals[15] >= fy {
                    state.locals[14] += 1;
                    state.locals[15] = fy - 3;
                    continue;
                }
                state.phase = FORCE_CLEAR_FIRST + 1;
            }
            61 => {
                // if (InWorld && tile != null && nactive && tileSolid && !tileSolidTop): WorldGen.KillTile (a tile command)
                let (i, j) = (state.locals[14], state.locals[15]);
                state.phase = FORCE_CLEAR_FIRST + 2;
                if in_world(input, i, j, 0) {
                    if let Some(t) = tile_read(i, j)? {
                        let (solid, top) = tile_solid(t.tile_type, false)?;
                        if t.nactive && solid && !top {
                            return Ok(Some(yield_at(state, FORCE_CLEAR_FIRST + 2, kill_tile(i, j))?));
                        }
                    }
                }
            }
            62 => {
                // if (liquid > 0): lava(false), liquid = 0, SquareTileFrame (one CALL)
                let (i, j) = (state.locals[14], state.locals[15]);
                state.phase = FORCE_CLEAR_FIRST + 3;
                if in_world(input, i, j, 0) {
                    if let Some(t) = tile_read(i, j)? {
                        if t.liquid > 0 {
                            return Ok(Some(yield_at(state, FORCE_CLEAR_FIRST + 3, call_ints(PLAYER_CALL_SPAWN_CLEAR_LIQUID, &[i, j]))?));
                        }
                    }
                }
            }
            63 => {
                state.locals[15] += 1;
                state.phase = FORCE_CLEAR_FIRST;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---- Spawn (624) ----------------------------------------------------------------------------------------------------

// Phase map (pristine 37893-38069):
//  0 CALL 784 (the bestiary and the dead check of SpawningIntoWorld, the creative interface, the funkytown cooldown);
//  1 StopVanityActions (CALL 742), then the notify (owner, CALL 746);
//  3 owner: the camera and map time (CALL 785), FindSpawn (CALL 786), the spawn check (CALL 787), the net message (CALL 788);
//  7 the resets: positions and rotations native, CALL 789 (rabbit order, damage tracker), CALL 790 (unbreakable walls);
//  9 the life, the breath, the immunity and the flags (native); 10 the spectating position (CALL 791: team seed, camera);
// 11 the position (native or CALL 792/793 and 794); 15 the wet and lava flags, CALL 795 (fall damage), velocity, CALL 796 (shadows);
// 17 oldPosition, SetTalkNPC (CALL 773), owner's npcChatCornerItem (CALL 797); 19 the immunity time (native); 20 the camera
// transition (CALL 798); 21 the alpha; 22 AutoFinchStaff (CALL 799); 23 the into-world block (CALL 800); 24 the minions (CALL
// 801); 25 PlayerConnect (CALL 802); 26 DONE.
fn spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let context = state.args.ints[0];
    let _ = ctx;
    let owner_now = owner(state);
    loop {
        match state.phase {
            0 => {
                state.phase = 1;
                return yield_at(state, 1, call_ints(PLAYER_CALL_SPAWN_PRE, &[context]));
            }
            1 => {
                // flag: spawning into the world on a dead player (dead after the bestiary and the respawn timer adjustment).
                state.locals[0] = (context == 1 && state.record.dead != 0) as i32;
                state.phase = 2;
                return yield_at(state, 2, call(PLAYER_CALL_HURT_STOP_VANITY));
            }
            2 => {
                state.phase = 3;
                if owner_now {
                    return yield_at(state, 3, call(PLAYER_CALL_KILL_ME_NOTIFY_DEATH));
                }
            }
            3 => {
                state.phase = 4;
                if owner_now {
                    return yield_at(state, 4, call_ints(PLAYER_CALL_SPAWN_OWNER_CAMERA, &[]));
                }
            }
            4 => {
                state.phase = 5;
                if owner_now {
                    return yield_at(state, 5, call_ints(PLAYER_CALL_SPAWN_FIND, &[]));
                }
            }
            5 => {
                // if (owner) { FindSpawn(); if (!CheckSpawn(SpawnX, SpawnY)) SpawnX = SpawnY = -1; }
                if owner_now {
                    state.locals[8] = state.record.spawn_x;
                    state.locals[9] = state.record.spawn_y;
                    state.phase = CHECK_FIRST;
                } else {
                    state.phase = 7;
                }
            }
            CHECK_FIRST..=CHECK_LAST => {
                // CheckSpawn's steps (check_spawn_drive); a false answer clears the spawn point (phase 6).
                if let Some(c) = check_spawn_drive(state, host, ctx.input)? {
                    return Ok(c);
                }
            }
            6 => {
                // SpawnX = SpawnY = -1 when the check failed; then the owner's net message (netMode 1).
                if state.locals[10] == 0 {
                    state.record.spawn_x = -1;
                    state.record.spawn_y = -1;
                }
                state.phase = 7;
                if owner_now && state.input.net_mode == 1 {
                    return yield_at(state, 7, call_ints(PLAYER_CALL_SPAWN_NET_12, &[context]));
                }
            }
            7 => {
                // Positions, rotations, the lava and the unbreakable walls, the rabbit order and the damage tracker.
                let r = &mut state.record;
                r.head_position_x = 0f32;
                r.head_position_y = 0f32;
                r.body_position_x = 0f32;
                r.body_position_y = 0f32;
                r.leg_position_x = 0f32;
                r.leg_position_y = 0f32;
                r.head_rotation = 0f32;
                r.body_rotation = 0f32;
                r.leg_rotation = 0f32;
                r.lava_time = r.lava_max;
                r.lava_opacity = 1f32;
                r.inside_unbreakable_walls = 0;
                state.phase = 8;
                return yield_at(state, 8, call_ints(PLAYER_CALL_SPAWN_RESETS, &[]));
            }
            8 => {
                // DoUnbreakableWallScan() (native, shared with unit 40): the world flags (getter 826) first.
                state.phase = 70;
                return yield_at(state, 70, call_ints(PLAYER_CALL_TELE_WORLD_FLAGS, &[]));
            }
            70 => {
                let flags = ans(host)?.int_value;
                let input = state.input;
                state.phase = 9;
                if super::u40_teleport::unbreakable_wall_scan(&mut state.record, &input, flags)? {
                    return yield_at(state, 9, call(PLAYER_CALL_UNBREAKABLE_BROADCAST));
                }
            }
            9 => {
                // if (!flag) { statLife, breath, spawnMax; immune = true; dead = false; deadTime = 0; immuneTime = 0 }
                if state.locals[0] == 0 {
                    let r = &mut state.record;
                    if r.stat_life <= 0 {
                        let num = if r.stat_life_max > r.stat_life_max2 { r.stat_life_max } else { r.stat_life_max2 };
                        let num2 = num / 2;
                        r.stat_life = 100;
                        if num2 > r.stat_life {
                            r.stat_life = num2;
                        }
                        r.breath = r.breath_max;
                        if r.spawn_max != 0 {
                            r.stat_life = num;
                            r.stat_mana = r.stat_mana_max2;
                        }
                    }
                    r.immune = 1;
                    r.dead = 0;
                    r.dead_time = 0;
                    r.immune_time = 0;
                }
                state.locals[1] = state.record.active as i32;
                state.record.active = 1;
                state.phase = 10;
                return yield_at(state, 10, call_ints(PLAYER_CALL_SPAWN_SPECTATE_POS, &[]));
            }
            10 => {
                // spectatingCameraPosition, the team seed (ints[0]) and spectating = -1.
                let h = ans(host)?;
                state.locals_f[0] = h.floats[0];
                state.locals_f[1] = h.floats[1];
                let team_seed = h.ints[0] != 0;
                state.record.spectating = -1;
                if state.record.spawn_x >= 0 && state.record.spawn_y >= 0 {
                    let (x, y) = (state.record.spawn_x, state.record.spawn_y);
                    set_position(&mut state.record, x, y);
                    state.phase = 15;
                } else if team_seed {
                    state.phase = 11;
                    return yield_at(state, 11, call_ints(PLAYER_CALL_SPAWN_TEAM_TILE, &[]));
                } else {
                    state.phase = 12;
                    return yield_at(state, 12, call_ints(PLAYER_CALL_SPAWN_WORLD_TILE, &[]));
                }
            }
            11 => {
                let h = ans(host)?;
                if h.ints[0] != 0 {
                    let (fx, fy, flag, valid) = (h.ints[1], h.ints[2], h.ints[3] != 0, h.ints[4] != 0);
                    set_position(&mut state.record, fx, fy);
                    state.phase = 15;
                    if flag && !valid {
                        force_clear_begin(state, fx, fy, 15);
                        if let Some(c) = force_clear_drive(state, ctx.input)? {
                            return Ok(c);
                        }
                    }
                } else {
                    state.phase = 15;
                }
            }
            12 => {
                let h = ans(host)?;
                let (fx, fy, flag, valid) = (h.ints[0], h.ints[1], h.ints[2] != 0, h.ints[3] != 0);
                set_position(&mut state.record, fx, fy);
                state.phase = 15;
                if flag && !valid {
                    force_clear_begin(state, fx, fy, 15);
                    if let Some(c) = force_clear_drive(state, ctx.input)? {
                        return Ok(c);
                    }
                }
            }
            13 => state.phase = 15,
            FORCE_CLEAR_FIRST..=FORCE_CLEAR_LAST => {
                // The force clear of a team or world spawn (resumes at phase 15).
                if let Some(c) = force_clear_drive(state, ctx.input)? {
                    return Ok(c);
                }
            }
            15 => {
                let r = &mut state.record;
                r.wet = 0;
                r.wet_count = 0;
                r.lava_wet = 0;
                r.net_offset_x = 0f32;
                r.net_offset_y = 0f32;
                // ResetFallDamage() (native, pristine 38071): fallStart = (int)(position.Y / 16f), fallStart2 = fallStart.
                r.fall_start = (r.position_y / 16f32) as i32;
                r.fall_start2 = r.fall_start;
                state.phase = 16;
            }
            16 => {
                let r = &mut state.record;
                r.velocity_x = 0f32;
                r.velocity_y = 0f32;
                // ResetAdvancedShadows() (native); CALL 796 is the UpdateSocialShadow x3 that follows it.
                r.available_advanced_shadows_count = 0;
                state.phase = 17;
                return yield_at(state, 17, call_ints(PLAYER_CALL_SPAWN_SHADOWS, &[]));
            }
            17 => {
                // oldPosition = position + BlehOldPositionFixer (-UnitY); SetTalkNPC(-1); the owner's corner item.
                let r = &mut state.record;
                r.old_position_x = r.position_x;
                r.old_position_y = r.position_y - 1f32;
                state.phase = 18;
                return yield_at(state, 18, call(PLAYER_CALL_DEAD_SET_TALK_NPC));
            }
            18 => {
                state.phase = 19;
                if owner_now {
                    return yield_at(state, 19, call_ints(PLAYER_CALL_SPAWN_NPC_CHAT_CORNER, &[]));
                }
            }
            19 => {
                // if (!flag) { pvpDeath: immuneTime 300, statLife = statLifeMax; or revive 180; else 60; immuneNoBlink if !hostile }
                if state.locals[0] == 0 {
                    let r = &mut state.record;
                    if r.pvp_death != 0 {
                        r.pvp_death = 0;
                        r.immune_time = 300;
                        r.stat_life = r.stat_life_max;
                    } else if context == 0 {
                        r.immune_time = 180;
                    } else {
                        r.immune_time = 60;
                    }
                    if r.immune_time > 0 && r.hostile == 0 {
                        r.immune_no_blink = 1;
                    }
                }
                state.phase = 20;
                if owner_now {
                    let mut c = call_ints(PLAYER_CALL_SPAWN_CAMERA_TRANSITION, &[context]);
                    c.floats[0] = state.locals_f[0];
                    c.floats[1] = state.locals_f[1];
                    return yield_at(state, 20, c);
                }
            }
            20 => {
                if state.locals[0] != 0 {
                    state.record.immune_alpha = 255;
                }
                state.phase = 22;
                if owner_now && context == 0 && state.record.difficulty == 3 {
                    // AutoFinchStaff (pristine 37883): the finch staff's buff type (getter 843), then AddBuff(type, 3600) natively.
                    state.phase = 21;
                    return yield_at(state, 21, call_ints(PLAYER_CALL_SPAWN_FINCH_BUFF, &[]));
                }
            }
            21 => {
                let t = ans(host)?.int_value;
                state.phase = 22;
                if t >= 0 && super::buffs::add_buff(&mut state.record, ctx.input, t, 3600, false)?.is_some() {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
            }
            22 => {
                state.phase = 23;
                if owner_now && context == 1 {
                    return yield_at(state, 23, call_ints(PLAYER_CALL_SPAWN_INTO_WORLD, &[]));
                }
            }
            23 => {
                state.phase = 24;
                if owner_now {
                    return yield_at(state, 24, call_ints(PLAYER_CALL_SPAWN_MINIONS_RESTORE, &[]));
                }
            }
            24 => {
                state.phase = 25;
                if state.locals[1] == 0 {
                    return yield_at(state, 25, call_ints(PLAYER_CALL_SPAWN_PLAYER_CONNECT, &[]));
                }
            }
            25 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_39_admits_its_seven_entries_only() {
        for entry in [PLAYER_ENTRY_SPAWN, PLAYER_ENTRY_SPAWN_SET_POSITION_AT_WORLD_SPAWN, PLAYER_ENTRY_SPAWN_SET_POSITION, PLAYER_ENTRY_SPAWN_SET_POSITION_AT_TEAM_SPAWN, PLAYER_ENTRY_FIND_SPAWN, PLAYER_ENTRY_REMOVE_SPAWN, PLAYER_ENTRY_CHANGE_SPAWN] {
            assert!(admits(entry), "entry {entry} is ported");
        }
        assert!(!admits(PLAYER_ENTRY_TELEPORT), "unit 40 is not this unit");
    }

    #[test]
    fn spawn_position_is_the_floor_tile_centre_above_the_floor() {
        let mut r = PlayerRecord::default();
        r.width = 20;
        r.height = 42;
        set_position(&mut r, 100, 200);
        assert_eq!({ r.position_x }, (100 * 16 + 8 - 10) as f32);
        assert_eq!({ r.position_y }, (200 * 16 - 42) as f32);
    }

    #[test]
    fn the_spawn_call_ids_are_the_block_784_to_804() {
        assert_eq!(PLAYER_CALL_SPAWN_PRE, 784);
        assert_eq!(PLAYER_CALL_SPAWN_CHANGE_LIST, 804);
    }
}
