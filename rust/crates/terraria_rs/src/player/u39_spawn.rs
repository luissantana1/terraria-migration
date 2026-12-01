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
        PLAYER_ENTRY_SPAWN_SET_POSITION_AT_WORLD_SPAWN => set_position_at_world_spawn(state, host),
        PLAYER_ENTRY_SPAWN_SET_POSITION => {
            let [floor_x, floor_y, ..] = { state.args.ints };
            set_position(&mut state.record, floor_x, floor_y);
            finish(state, done())
        }
        PLAYER_ENTRY_SPAWN_SET_POSITION_AT_TEAM_SPAWN => set_position_at_team_spawn(state, host),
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
fn place_from_tile(state: &mut PlayerState, floor_x: i32, floor_y: i32, flag: bool, valid: bool) -> Result<PlayerCommand, i32> {
    set_position(&mut state.record, floor_x, floor_y);
    if flag && !valid {
        // Spawn_ForceClearArea(floorX, floorY): the world writes are a CALL (794).
        state.locals[2] = floor_x;
        state.locals[3] = floor_y;
        state.phase = 9;
        return yield_at(state, 9, call_ints(PLAYER_CALL_SPAWN_FORCE_CLEAR, &[floor_x, floor_y]));
    }
    finish(state, done())
}

/// `Spawn_SetPositionAtWorldSpawn()` (pristine 38165): floor = Main.spawnTile, the managed resolution (CALL 792).
fn set_position_at_world_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            state.phase = 1;
            yield_at(state, 1, call_ints(PLAYER_CALL_SPAWN_WORLD_TILE, &[]))
        }
        1 => {
            let h = ans(host)?;
            let (fx, fy, flag, valid) = (h.ints[0], h.ints[1], h.ints[2] != 0, h.ints[3] != 0);
            place_from_tile(state, fx, fy, flag, valid)
        }
        9 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `Spawn_SetPositionAtTeamSpawn(context)` (pristine 38352): nothing unless the team seed is on and the team has a spawn point.
fn set_position_at_team_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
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
            place_from_tile(state, fx, fy, flag, valid)
        }
        9 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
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
                if owner_now {
                    apply_find(&mut state.record, ans(host)?);
                    // if (!CheckSpawn(SpawnX, SpawnY)) SpawnX = SpawnY = -1; (CALL 787 also sets Main.maxQ)
                    let (x, y) = (state.record.spawn_x, state.record.spawn_y);
                    state.phase = 6;
                    return yield_at(state, 6, call_ints(PLAYER_CALL_SPAWN_CHECK, &[x, y]));
                }
                state.phase = 7;
            }
            6 => {
                if ans(host)?.int_value == 0 {
                    state.record.spawn_x = -1;
                    state.record.spawn_y = -1;
                }
                // if (Main.netMode == 1 && whoAmI == Main.myPlayer) SendData(12, ..., (byte)context)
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
                state.phase = 9;
                return yield_at(state, 9, call_ints(PLAYER_CALL_SPAWN_UNBREAKABLE_SCAN, &[]));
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
                        state.phase = 13;
                        return yield_at(state, 13, call_ints(PLAYER_CALL_SPAWN_FORCE_CLEAR, &[fx, fy]));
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
                    state.phase = 13;
                    return yield_at(state, 13, call_ints(PLAYER_CALL_SPAWN_FORCE_CLEAR, &[fx, fy]));
                }
            }
            13 => state.phase = 15,
            15 => {
                let r = &mut state.record;
                r.wet = 0;
                r.wet_count = 0;
                r.lava_wet = 0;
                r.net_offset_x = 0f32;
                r.net_offset_y = 0f32;
                state.phase = 16;
                return yield_at(state, 16, call_ints(PLAYER_CALL_SPAWN_FALL_RESET, &[]));
            }
            16 => {
                let r = &mut state.record;
                r.velocity_x = 0f32;
                r.velocity_y = 0f32;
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
                    return yield_at(state, 22, call_ints(PLAYER_CALL_SPAWN_AUTO_FINCH, &[]));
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
