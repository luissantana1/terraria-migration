//! ABI 31 unit 12 `select_b` (plans/npc-spawn-brief.md): segment B of the select chain (entry 176, see
//! u11_select_a.rs). Phases 1000..=1999. Ported; admitted together with units 11, 13 and 14.
//!
//! Source (pristine NPC.cs): 2636-3622: `else if (ZoneDungeon)`, `else if (ZoneMeteor)`, then the final `else`
//! block up to the eclipse branch: the Old One's Army check (2810), snow moon (2814-3233), pumpkin moon
//! (3234-3558), eclipse (3559-3622). No match hands over to segment C (`spawn_kit::segment_next(state, SEGMENT_C)`).
//! Helpers ported here: `NPC.NearSpikeBall` (91167) and `AI_FindNearbyBook` (63053) in its `closestBook` form (no
//! draws), both read the peer table / native grid.
//!
//! Phases:
//! * 1000 start (entered from segment A with no host answer);
//! * 1001 after service 162000 (NoDungeonGuardian), then the rest of the dungeon branch (`num40` in `locals[10]`);
//! * 1002 after a dungeon book spawn (693/694): pristine still draws `Next(5)` before returning;
//! * 1003 after the first, independent pumpkin moon spawn (327) of waves 14, 15, 17, 18: the second chain
//!   (wave in `locals[11]`);
//! * 1999 after the final spawn: DONE.
//!
//! Ids: presentation and service `npc_unit_id(12, 0..=999)` = 162000..=162999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit12SelectB.cs`:
//! * 162000 service: bool_value = `SpecialSeedFeatures.NoDungeonGuardian`.

use super::spawn_kit::{self, any_npcs, count_npcs, next, next_range, roll_luck, Rect};
use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = true;

/// This segment has no entry of its own: `select_chain` (update.rs) calls `advance` for phases in its range.
/// Per-entry admission.
#[allow(dead_code)]
pub fn admits(_entry: i32) -> bool {
    false
}

pub const U12_S_NO_DUNGEON_GUARDIAN: i32 = npc_unit_id(12, 0);

const PH_START: u16 = 1000;
const PH_DUNGEON_GUARDIAN: u16 = 1001;
const PH_DUNGEON_BOOK: u16 = 1002;
const PH_PUMPKIN_SECOND: u16 = 1003;
const PH_FINISH: u16 = 1999;

const L_NUM40: usize = 10;
const L_WAVE: usize = 11;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match state.phase {
        PH_START => {
            if host.is_some() {
                return Err(NPC_ERR_BAD_STATE);
            }
            start(state, ctx, rng)
        }
        PH_DUNGEON_GUARDIAN => {
            let h = host.ok_or(NPC_ERR_BAD_HOST)?;
            // flag12 = !downedBoss3 (true here), cleared by NoDungeonGuardian.
            if h.bool_value == 0 {
                return spawn_then(state, rng, 68, PH_FINISH);
            }
            dungeon_rest(state, ctx, rng)
        }
        PH_DUNGEON_BOOK => {
            host.ok_or(NPC_ERR_BAD_HOST)?;
            let _num43 = next(rng, 5)?;
            finish(state)
        }
        PH_PUMPKIN_SECOND => {
            host.ok_or(NPC_ERR_BAD_HOST)?;
            let wave = { state.spawner.locals }[L_WAVE];
            let pick = pumpkin_second(ctx, rng, wave)?;
            pick_then_finish(state, rng, pick)
        }
        PH_FINISH => {
            host.ok_or(NPC_ERR_BAD_HOST)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.waiting = 0;
    Ok(done_with(0, 0.0))
}

fn set_local(state: &mut NpcAiState, slot: usize, value: i32) {
    let mut l = state.spawner.locals;
    l[slot] = value;
    state.spawner.locals = l;
}

fn tile_xy(state: &NpcAiState) -> (i32, i32) {
    let a = state.args.ints;
    (a[0], a[1])
}

/// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, t)`, then resume at `next_phase`.
fn spawn_then(state: &mut NpcAiState, rng: &mut UnifiedRandom, t: i32, next_phase: u16) -> Result<NpcCommand, i32> {
    let (x, y) = tile_xy(state);
    let c = spawn_kit::spawn_at_tile(state, rng, x, y, t)?;
    state.phase = next_phase;
    state.waiting = NPC_CMD_SERVICE;
    Ok(c)
}

/// A branch matched: spawn `t` and finish, or finish without a spawn.
fn pick_then_finish(state: &mut NpcAiState, rng: &mut UnifiedRandom, pick: Option<i32>) -> Result<NpcCommand, i32> {
    match pick {
        Some(t) => spawn_then(state, rng, t, PH_FINISH),
        None => finish(state),
    }
}

/// `Main.rand.Next(n) == 0`.
fn one_in(rng: &mut UnifiedRandom, n: i32) -> Result<bool, i32> {
    Ok(next(rng, n)? == 0)
}

fn start(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    if sp.zone_dungeon != 0 {
        return dungeon_start(state, ctx, rng);
    }
    if sp.zone_meteor != 0 {
        return spawn_then(state, rng, 23, PH_FINISH);
    }
    // The final `else` block.
    if sp.world.has(SPAWN_WORLD_DD2_ONGOING) && sp.zone_old_one_army != 0 {
        return finish(state);
    }
    let input = state.input;
    let (_, y) = tile_xy(state);
    let remix = input.remix_world != 0;
    let day = input.day_time != 0;
    if (remix || y as f64 <= input.world_surface) && !day && sp.world.has(SPAWN_WORLD_SNOW_MOON) {
        let pick = snow_moon(&sp, ctx, rng, sp.world.wave_number)?;
        return pick_then_finish(state, rng, pick);
    }
    if (remix || y as f64 <= input.world_surface) && !day && sp.world.has(SPAWN_WORLD_PUMPKIN_MOON) {
        let wave = sp.world.wave_number;
        if matches!(wave, 14 | 15 | 17 | 18) {
            // The first `if` of these waves is independent of the chain after it.
            let first = if wave >= 17 { one_in(rng, 7)? && count_npcs(ctx, 327) < 2 } else { one_in(rng, 10)? && !any_npcs(ctx, 327) };
            if first {
                set_local(state, L_WAVE, wave);
                return spawn_then(state, rng, 327, PH_PUMPKIN_SECOND);
            }
            let pick = pumpkin_second(ctx, rng, wave)?;
            return pick_then_finish(state, rng, pick);
        }
        let pick = pumpkin_moon(&sp, ctx, rng, wave)?;
        return pick_then_finish(state, rng, pick);
    }
    if (y as f64 <= input.world_surface || (remix && y as f64 > input.rock_layer)) && day && input.eclipse != 0 {
        let pick = eclipse(&sp, ctx, rng)?;
        return pick_then_finish(state, rng, Some(pick));
    }
    spawn_kit::segment_next(state, spawn_kit::SEGMENT_C)
}

// ---------------------------------------------------------------------------------------------------------------------
// Dungeon (2636-2797).

fn dungeon_start(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let (x, y) = tile_xy(state);
    let wall = spawn_kit::cell_or_empty(x, y)?.wall;
    let wall2 = spawn_kit::cell_or_empty(x, y - 1)?.wall;
    let mut num40 = 0;
    if matches!(wall, 94 | 96 | 98) || matches!(wall2, 94 | 96 | 98) {
        num40 = 1;
    }
    if matches!(wall, 95 | 97 | 99) || matches!(wall2, 95 | 97 | 99) {
        num40 = 2;
    }
    if roll_luck(rng, state.spawner.luck, 7)? == 0 {
        num40 = next(rng, 3)?;
    }
    set_local(state, L_NUM40, num40);
    if !state.spawner.world.done(SPAWN_DOWNED_BOSS3) {
        // flag12 = !downedBoss3; SpecialSeedFeatures.NoDungeonGuardian clears it.
        state.phase = PH_DUNGEON_GUARDIAN;
        state.waiting = NPC_CMD_SERVICE;
        return Ok(spawn_kit::kit_service(U12_S_NO_DUNGEON_GUARDIAN));
    }
    dungeon_rest(state, ctx, rng)
}

fn dungeon_rest(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let (x, y) = tile_xy(state);
    let sp = state.spawner;
    let input = state.input;
    let num40 = { sp.locals }[L_NUM40];
    let hard = sp.hard_dungeon != 0;
    let luck = sp.luck;
    let downed3 = sp.world.done(SPAWN_DOWNED_BOSS3);
    if downed3 && !sp.world.done(SPAWN_SAVED_MECH) && one_in(rng, 5)? && sp.water_tile == 0 && !any_npcs(ctx, 123) && y as f64 > (input.world_surface * 4.0 + input.rock_layer) / 5.0 {
        return spawn_then(state, rng, 123, PH_FINISH);
    }
    if hard && one_in(rng, 30)? {
        return spawn_then(state, rng, 287, PH_FINISH);
    }
    if hard && num40 == 0 && one_in(rng, 15)? {
        return spawn_then(state, rng, 293, PH_FINISH);
    }
    if hard && num40 == 1 && one_in(rng, 15)? {
        return spawn_then(state, rng, 291, PH_FINISH);
    }
    if hard && num40 == 2 && one_in(rng, 15)? {
        return spawn_then(state, rng, 292, PH_FINISH);
    }
    if hard && !any_npcs(ctx, 290) && num40 == 0 && one_in(rng, 35)? {
        return spawn_then(state, rng, 290, PH_FINISH);
    }
    if hard && (num40 == 1 || num40 == 2) && one_in(rng, 30)? {
        return spawn_then(state, rng, 289, PH_FINISH);
    }
    if hard && one_in(rng, 20)? {
        let mut num41 = 281;
        if num40 == 0 {
            num41 += 2;
        }
        if num40 == 2 {
            num41 += 4;
        }
        num41 += next(rng, 2)?;
        if !any_npcs(ctx, num41) {
            return spawn_then(state, rng, num41, PH_FINISH);
        }
        return finish(state);
    }
    if hard && next(rng, 3)? != 0 {
        let mut num42 = 269;
        if num40 == 0 {
            num42 += 4;
        }
        if num40 == 2 {
            num42 += 8;
        }
        let t = num42 + next(rng, 4)?;
        return spawn_then(state, rng, t, PH_FINISH);
    }
    if roll_luck(rng, luck, 35)? == 0 {
        return spawn_then(state, rng, 71, PH_FINISH);
    }
    if num40 == 1 && one_in(rng, 3)? && !near_spike_ball(ctx, x, y) {
        return spawn_then(state, rng, 70, PH_FINISH);
    }
    if num40 == 2 && one_in(rng, 5)? {
        return spawn_then(state, rng, 72, PH_FINISH);
    }
    if num40 == 0 && one_in(rng, 7)? {
        return spawn_then(state, rng, 34, PH_FINISH);
    }
    if one_in(rng, 7)? {
        return spawn_then(state, rng, 32, PH_FINISH);
    }
    // Books: AI_FindNearbyBook(new Point(x - 16, y - 16), 32, 32, closestBook, checkPlayerScreenRanges).
    let book = if one_in(rng, 8)? {
        find_nearby_book(ctx, &sp.world, x - 16, y - 16, 32, 32)?.map(|(bx, by)| (bx, by, 694, [0.0, 0.0, 0.0, 3.0]))
    } else if one_in(rng, 10)? {
        find_nearby_book(ctx, &sp.world, x - 16, y - 16, 32, 32)?.map(|(bx, by)| (bx, by, 693, [0.0; 4]))
    } else {
        None
    };
    if let Some((bx, by, t, ai)) = book {
        let c = spawn_kit::spawn_natural(state, rng, bx * 16 + 8, by * 16, t, 0, ai, 255)?;
        state.phase = PH_DUNGEON_BOOK;
        state.waiting = NPC_CMD_SERVICE;
        return Ok(c);
    }
    let num43 = next(rng, 5)?;
    let t = match num43 {
        0 => 294,
        1 => 295,
        2 => 296,
        _ => {
            if one_in(rng, 4)? {
                -14
            } else if one_in(rng, 5)? {
                -13
            } else {
                31
            }
        }
    };
    spawn_then(state, rng, t, PH_FINISH)
}

/// `NPC.NearSpikeBall(x, y)`.
fn near_spike_ball(ctx: &NpcContext, x: i32, y: i32) -> bool {
    let rect = Rect::new(x * 16 - 300, y * 16 - 300, 600, 600);
    ctx.npcs.iter().any(|n| n.active != 0 && n.ai_style == 20 && {
        let ai = n.ai;
        rect.intersects(&Rect::new(ai[1] as i32, ai[2] as i32, 20, 20))
    })
}

/// `NPC.AI_FindNearbyBook(searchPosition, w, h, out bookPosition, closestBook: true, checkPlayerScreenRanges: true)`:
/// the closest active tile 50 not on any player's screen; None when there is none (or it is at the search
/// position). `_nearbyBooks` (20 entries) still caps the inner loop as in pristine.
fn find_nearby_book(ctx: &NpcContext, world: &NpcSpawnWorld, sx: i32, sy: i32, w: i32, h: i32) -> Result<Option<(i32, i32)>, i32> {
    const NEARBY_BOOKS: i32 = 20;
    let mut num2 = 0;
    let num3 = 0.max(sx);
    let num4 = (sx + w).min(ctx.input.max_tiles_x);
    let num5 = 0.max(sy);
    let num6 = (sy + h).min(ctx.input.max_tiles_y);
    let mut num7 = 9_999_999f32;
    let (ox, oy) = (sx as f32, sy as f32);
    let (mut vx, mut vy) = (ox, oy);
    for i in num5..num6 {
        for j in num3..num4 {
            let t = spawn_kit::cell_or_empty(j, i)?;
            if !t.active || t.tile_type != 50 {
                continue;
            }
            if !spawn_kit::check_not_spawning_on_screen(ctx, world, j, i) {
                continue;
            }
            let (dx, dy) = (j as f32 - ox, i as f32 - oy);
            let num8 = ((dx * dx + dy * dy) as f64).sqrt() as f32;
            if num8 < num7 {
                num7 = num8;
                vx = j as f32;
                vy = i as f32;
                continue;
            }
            num2 += 1;
            if num2 >= NEARBY_BOOKS {
                break;
            }
        }
    }
    if vx == ox && vy == oy {
        return Ok(None);
    }
    Ok(Some((vx as i32, vy as i32)))
}

// ---------------------------------------------------------------------------------------------------------------------
// Snow moon (2814-3233). Some(type) = spawn it; None = return without a spawn.

fn snow_moon(sp: &NpcSpawner, ctx: &NpcContext, rng: &mut UnifiedRandom, wave: i32) -> Result<Option<i32>, i32> {
    let c = |t: i32| count_npcs(ctx, t);
    let a = |t: i32| any_npcs(ctx, t);
    if one_in(rng, 30)? && c(341) < 4 {
        return Ok(Some(341));
    }
    if wave >= 20 {
        let num44 = next(rng, 3)?;
        if sp.reached_invasion_boss_cap != 0 {
            return Ok(None);
        }
        return Ok(Some(match num44 {
            0 => 345,
            1 => 346,
            _ => 344,
        }));
    }
    let t = if wave >= 19 {
        if one_in(rng, 10)? && c(345) < 4 {
            345
        } else if one_in(rng, 10)? && c(346) < 5 {
            346
        } else if one_in(rng, 10)? && c(344) < 7 {
            344
        } else {
            343
        }
    } else if wave >= 18 {
        if one_in(rng, 10)? && c(345) < 3 {
            345
        } else if one_in(rng, 10)? && c(346) < 4 {
            346
        } else if one_in(rng, 10)? && c(344) < 6 {
            344
        } else if one_in(rng, 3)? {
            348
        } else if one_in(rng, 3)? {
            351
        } else {
            343
        }
    } else if wave >= 17 {
        if one_in(rng, 10)? && c(345) < 2 {
            345
        } else if one_in(rng, 10)? && c(346) < 3 {
            346
        } else if one_in(rng, 10)? && c(344) < 5 {
            344
        } else if one_in(rng, 4)? {
            347
        } else if one_in(rng, 2)? {
            351
        } else {
            343
        }
    } else if wave >= 16 {
        if one_in(rng, 10)? && c(345) < 2 {
            345
        } else if one_in(rng, 10)? && c(346) < 2 {
            346
        } else if one_in(rng, 10)? && c(344) < 4 {
            344
        } else if one_in(rng, 2)? {
            352
        } else {
            343
        }
    } else if wave >= 15 {
        if one_in(rng, 10)? && !a(345) {
            345
        } else if one_in(rng, 10)? && c(346) < 2 {
            346
        } else if one_in(rng, 10)? && c(344) < 3 {
            344
        } else if one_in(rng, 3)? {
            347
        } else {
            343
        }
    } else {
        match wave {
            14 => {
                if one_in(rng, 10)? && !a(345) {
                    345
                } else if one_in(rng, 10)? && !a(346) {
                    346
                } else if one_in(rng, 10)? && !a(344) {
                    344
                } else if one_in(rng, 3)? {
                    343
                } else {
                    return Ok(None);
                }
            }
            13 => {
                if one_in(rng, 10)? && !a(345) {
                    345
                } else if one_in(rng, 10)? && !a(346) {
                    346
                } else if one_in(rng, 3)? {
                    352
                } else if one_in(rng, 6)? {
                    343
                } else if one_in(rng, 3)? {
                    342
                } else {
                    347
                }
            }
            12 => {
                if one_in(rng, 10)? && !a(345) {
                    345
                } else if one_in(rng, 10)? && !a(344) {
                    344
                } else if one_in(rng, 8)? {
                    343
                } else if one_in(rng, 3)? {
                    342
                } else {
                    next_range(rng, 338, 341)?
                }
            }
            11 => {
                if one_in(rng, 10)? && !a(345) {
                    345
                } else if one_in(rng, 6)? {
                    352
                } else if one_in(rng, 2)? {
                    342
                } else {
                    next_range(rng, 338, 341)?
                }
            }
            10 => {
                if one_in(rng, 10)? && !a(346) {
                    346
                } else if one_in(rng, 10)? && c(344) < 2 {
                    344
                } else if one_in(rng, 6)? {
                    351
                } else if one_in(rng, 3)? {
                    348
                } else if one_in(rng, 3)? {
                    347
                } else {
                    next_range(rng, 338, 341)?
                }
            }
            9 => {
                if one_in(rng, 10)? && !a(346) {
                    346
                } else if one_in(rng, 10)? && !a(344) {
                    344
                } else if one_in(rng, 2)? {
                    348
                } else if one_in(rng, 3)? {
                    347
                } else {
                    342
                }
            }
            8 => {
                if one_in(rng, 10)? && !a(346) {
                    346
                } else if one_in(rng, 8)? {
                    351
                } else if one_in(rng, 3)? {
                    348
                } else if one_in(rng, 3)? {
                    347
                } else {
                    350
                }
            }
            7 => {
                if one_in(rng, 10)? && !a(346) {
                    346
                } else if one_in(rng, 3)? {
                    342
                } else if one_in(rng, 4)? {
                    350
                } else {
                    next_range(rng, 338, 341)?
                }
            }
            6 => {
                if one_in(rng, 10)? && c(344) < 2 {
                    344
                } else if one_in(rng, 4)? {
                    347
                } else if one_in(rng, 2)? {
                    348
                } else {
                    350
                }
            }
            5 => {
                if one_in(rng, 10)? && !a(344) {
                    344
                } else if one_in(rng, 4)? {
                    350
                } else if one_in(rng, 8)? {
                    348
                } else {
                    next_range(rng, 338, 341)?
                }
            }
            4 => {
                if one_in(rng, 10)? && !a(344) {
                    344
                } else if one_in(rng, 4)? {
                    350
                } else if one_in(rng, 3)? {
                    342
                } else {
                    next_range(rng, 338, 341)?
                }
            }
            3 => {
                if one_in(rng, 8)? {
                    348
                } else if one_in(rng, 4)? {
                    350
                } else if one_in(rng, 3)? {
                    342
                } else {
                    next_range(rng, 338, 341)?
                }
            }
            2 => {
                if one_in(rng, 3)? {
                    350
                } else {
                    next_range(rng, 338, 341)?
                }
            }
            _ => {
                if one_in(rng, 3)? {
                    342
                } else {
                    next_range(rng, 338, 341)?
                }
            }
        }
    };
    Ok(Some(t))
}

// ---------------------------------------------------------------------------------------------------------------------
// Pumpkin moon (3234-3558). Waves 14, 15, 17 and 18 start with an independent `if` (327) handled by the caller; their
// following chain is `pumpkin_second`.

fn pumpkin_moon(sp: &NpcSpawner, ctx: &NpcContext, rng: &mut UnifiedRandom, wave: i32) -> Result<Option<i32>, i32> {
    let c = |t: i32| count_npcs(ctx, t);
    let a = |t: i32| any_npcs(ctx, t);
    if wave >= 20 {
        if sp.reached_invasion_boss_cap != 0 {
            return Ok(None);
        }
        return Ok(if one_in(rng, 2)? && c(327) < 2 {
            Some(327)
        } else if next(rng, 3)? != 0 && c(325) < 2 {
            Some(325)
        } else if c(315) < 3 {
            Some(315)
        } else {
            None
        });
    }
    let t = match wave {
        19 => {
            if one_in(rng, 5)? && c(327) < 2 {
                327
            } else if one_in(rng, 5)? && c(325) < 2 {
                325
            } else if sp.reached_invasion_boss_cap == 0 && c(315) < 5 {
                315
            } else {
                return Ok(None);
            }
        }
        // Handled by the caller (their first `if` is independent of the chain).
        14 | 15 | 17 | 18 => return Err(NPC_ERR_BAD_STATE),
        16 => {
            if one_in(rng, 10)? && c(327) < 2 {
                327
            } else if one_in(rng, 10)? && c(315) < 2 {
                315
            } else if one_in(rng, 6)? {
                330
            } else if one_in(rng, 3)? {
                329
            } else {
                326
            }
        }
        13 => {
            if one_in(rng, 7)? && c(325) < 2 {
                325
            } else if one_in(rng, 10)? && c(315) < 2 {
                315
            } else if one_in(rng, 6)? {
                330
            } else if one_in(rng, 3)? {
                329
            } else {
                326
            }
        }
        12 => {
            if one_in(rng, 5)? && !a(327) {
                327
            } else {
                330
            }
        }
        11 => {
            if one_in(rng, 7)? && c(325) < 2 {
                325
            } else if one_in(rng, 3)? {
                330
            } else {
                326
            }
        }
        10 => {
            if one_in(rng, 10)? && !a(327) {
                327
            } else if one_in(rng, 3)? {
                329
            } else {
                next_range(rng, 305, 315)?
            }
        }
        9 => {
            if one_in(rng, 10)? && c(325) < 2 {
                325
            } else if one_in(rng, 8)? {
                330
            } else if one_in(rng, 5)? {
                329
            } else if one_in(rng, 2)? {
                326
            } else {
                next_range(rng, 305, 315)?
            }
        }
        8 => {
            if one_in(rng, 8)? && c(315) < 2 {
                315
            } else if one_in(rng, 4)? {
                330
            } else {
                329
            }
        }
        7 => {
            if one_in(rng, 7)? && c(325) < 2 {
                325
            } else if one_in(rng, 4)? {
                330
            } else {
                329
            }
        }
        6 => {
            if one_in(rng, 7)? && c(325) < 2 {
                325
            } else if one_in(rng, 2)? {
                326
            } else {
                next_range(rng, 305, 315)?
            }
        }
        5 => {
            if one_in(rng, 10)? && !a(315) {
                315
            } else {
                329
            }
        }
        4 => {
            // Pristine checks AnyNPCs(325) and spawns 330.
            if one_in(rng, 8)? && !a(325) {
                330
            } else if one_in(rng, 2)? {
                326
            } else {
                next_range(rng, 305, 315)?
            }
        }
        3 => {
            if one_in(rng, 3)? {
                329
            } else {
                326
            }
        }
        2 => {
            if one_in(rng, 3)? {
                326
            } else {
                next_range(rng, 305, 315)?
            }
        }
        _ => next_range(rng, 305, 315)?,
    };
    Ok(Some(t))
}

/// The chain after the independent 327 `if` of pumpkin moon waves 18, 17, 15 and 14.
fn pumpkin_second(ctx: &NpcContext, rng: &mut UnifiedRandom, wave: i32) -> Result<Option<i32>, i32> {
    let c = |t: i32| count_npcs(ctx, t);
    let a = |t: i32| any_npcs(ctx, t);
    let t = match wave {
        18 => {
            if one_in(rng, 7)? && c(325) < 2 {
                325
            } else if one_in(rng, 7)? && c(315) < 3 {
                315
            } else {
                330
            }
        }
        17 => {
            if one_in(rng, 7)? && c(325) < 2 {
                325
            } else if one_in(rng, 7)? && c(315) < 2 {
                315
            } else if one_in(rng, 3)? {
                330
            } else {
                329
            }
        }
        15 => {
            if one_in(rng, 7)? && c(325) < 2 {
                325
            } else if one_in(rng, 5)? {
                330
            } else if one_in(rng, 3)? {
                326
            } else {
                next_range(rng, 305, 315)?
            }
        }
        14 => {
            if one_in(rng, 7)? && c(325) < 2 {
                325
            } else if one_in(rng, 10)? && !a(315) {
                315
            } else if one_in(rng, 10)? {
                330
            } else if one_in(rng, 7)? {
                329
            } else if one_in(rng, 3)? {
                326
            } else {
                next_range(rng, 305, 315)?
            }
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    };
    Ok(Some(t))
}

// ---------------------------------------------------------------------------------------------------------------------
// Solar eclipse (3559-3622).

fn eclipse(sp: &NpcSpawner, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let w = &sp.world;
    let flag14 = w.done(SPAWN_DOWNED_MECH_BOSS1) && w.done(SPAWN_DOWNED_MECH_BOSS2) && w.done(SPAWN_DOWNED_MECH_BOSS3);
    let plant = w.done(SPAWN_DOWNED_PLANT_BOSS);
    Ok(if plant && one_in(rng, 80)? && !any_npcs(ctx, 477) {
        477
    } else if one_in(rng, 50)? && !any_npcs(ctx, 251) {
        251
    } else if plant && one_in(rng, 5)? && !any_npcs(ctx, 466) {
        466
    } else if plant && one_in(rng, 20)? && !any_npcs(ctx, 463) {
        463
    } else if plant && one_in(rng, 20)? && count_npcs(ctx, 467) < 2 {
        467
    } else if one_in(rng, 15)? {
        159
    } else if flag14 && one_in(rng, 13)? {
        253
    } else if one_in(rng, 8)? {
        469
    } else if plant && one_in(rng, 7)? {
        468
    } else if plant && one_in(rng, 5)? {
        460
    } else if one_in(rng, 4)? {
        162
    } else if one_in(rng, 3)? {
        461
    } else if one_in(rng, 2)? {
        462
    } else {
        166
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_state(x: i32, y: i32) -> NpcAiState {
        let mut state = NpcAiState { version: NPC_UPDATE_STATE_VERSION, phase: PH_START, ..NpcAiState::default() };
        state.args.kind = NPC_ENTRY_SPAWN_AN_NPC as u16;
        let mut ints = state.args.ints;
        ints[0] = x;
        ints[1] = y;
        state.args.ints = ints;
        state.input.max_tiles_x = 64;
        state.input.max_tiles_y = 64;
        state.input.world_surface = 30.0;
        state.input.rock_layer = 40.0;
        state.spawner.default_target = 3;
        state
    }

    fn host() -> NpcHostResult {
        NpcHostResult { int_value: 7, ..NpcHostResult::default() }
    }

    /// Runs the segment to DONE (answering every command), returns the spawned types.
    fn run(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, guardian: bool) -> Result<Vec<i32>, i32> {
        let mut spawned = Vec::new();
        let mut c = advance(state, None, ctx, rng)?;
        for _ in 0..8 {
            match c.kind {
                NPC_CMD_DONE => return Ok(spawned),
                spawn_kit::SEGMENT_NEXT => return Err(-100),
                NPC_CMD_SERVICE => {
                    let ints = c.ints;
                    let mut h = host();
                    if ints[0] == spawn_kit::KIT_S_SPAWN_NATURAL {
                        spawned.push(ints[3]);
                    } else {
                        assert_eq!(ints[0], U12_S_NO_DUNGEON_GUARDIAN);
                        h.bool_value = guardian as u8;
                    }
                    c = advance(state, Some(&h), ctx, rng)?;
                }
                k => panic!("unexpected command {k}"),
            }
        }
        panic!("no DONE");
    }

    #[test]
    fn segment_b_branches_run_to_done() {
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };

        // Meteor: one spawn of 23 at (x * 16 + 8, y * 16) with the default target.
        let mut st = base_state(10, 20);
        st.spawner.zone_meteor = 1;
        let mut rng = UnifiedRandom::new(1);
        let c = advance(&mut st, None, &ctx, &mut rng).unwrap();
        let ints = c.ints;
        assert_eq!((ints[0], ints[1], ints[2], ints[3], ints[5]), (spawn_kit::KIT_S_SPAWN_NATURAL, 168, 320, 23, 3));
        assert_eq!({ st.phase }, PH_FINISH);
        assert_eq!({ advance(&mut st, Some(&host()), &ctx, &mut rng).unwrap().kind }, NPC_CMD_DONE);

        // No branch: hand over to segment C.
        let mut st = base_state(10, 20);
        let c = advance(&mut st, None, &ctx, &mut UnifiedRandom::new(1)).unwrap();
        assert_eq!(({ c.kind }, { st.phase }), (spawn_kit::SEGMENT_NEXT, spawn_kit::SEGMENT_C));

        // Old One's Army: return without a spawn.
        let mut st = base_state(10, 20);
        st.spawner.zone_old_one_army = 1;
        st.spawner.world.world |= SPAWN_WORLD_DD2_ONGOING;
        assert_eq!(run(&mut st, &ctx, &mut UnifiedRandom::new(1), false).unwrap(), Vec::<i32>::new());

        // Snow moon, pumpkin moon (every wave) and the eclipse: each ends with at most two spawns.
        for seed in 0..40 {
            for wave in 0..=21 {
                for moon in [SPAWN_WORLD_SNOW_MOON, SPAWN_WORLD_PUMPKIN_MOON] {
                    let mut st = base_state(10, 20);
                    st.spawner.world.world |= moon;
                    st.spawner.world.wave_number = wave;
                    let got = run(&mut st, &ctx, &mut UnifiedRandom::new(seed), false).unwrap();
                    assert!(got.len() <= 2 && got.iter().all(|t| (305..=352).contains(t)), "{moon} {wave}: {got:?}");
                }
            }
            let mut st = base_state(10, 20);
            st.input.day_time = 1;
            st.input.eclipse = 1;
            st.spawner.world.progress |= SPAWN_DOWNED_PLANT_BOSS;
            let got = run(&mut st, &ctx, &mut UnifiedRandom::new(seed), false).unwrap();
            assert_eq!(got.len(), 1);
        }
        // Below the surface at night the moons do not apply.
        let mut st = base_state(10, 35);
        st.spawner.world.world |= SPAWN_WORLD_SNOW_MOON;
        assert_eq!({ advance(&mut st, None, &ctx, &mut UnifiedRandom::new(1)).unwrap().kind }, spawn_kit::SEGMENT_NEXT);
    }

    #[test]
    fn dungeon_branch_reads_walls_and_books() {
        use crate::tile_grid::TileRecord;
        // Walls 94 under the spawn tile (num40 = 1), a book (tile 50, active) at (20, 12).
        let _g = crate::npc::ai_118::tests::grid_tiles(64, 64, |x, y| {
            let mut r = TileRecord { present: 1, wall: 94, ..TileRecord::default() };
            if (x, y) == (20, 12) {
                r.tile_type = 50;
                r.s_header = 0x20;
            }
            r
        });
        // NetIdMap: -13 / -14 are not blue slimes (no luck draws).
        assert_eq!(spawn_kit::trs_npc_spawn_set_tables([0u32].as_ptr(), 1, [0u32].as_ptr(), 1, [0u32].as_ptr(), 1, [0i32; 70].as_ptr(), 70), 0);
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let w = NpcSpawnWorld::default();
        assert_eq!(find_nearby_book(&ctx, &w, 10, 10, 32, 32).unwrap(), Some((20, 12)));
        assert_eq!(find_nearby_book(&ctx, &w, 30, 30, 32, 32).unwrap(), None);
        // Guardian before Skeletron unless NoDungeonGuardian.
        let mut st = base_state(16, 20);
        st.spawner.zone_dungeon = 1;
        assert_eq!(run(&mut st, &ctx, &mut UnifiedRandom::new(2), false).unwrap(), vec![68]);
        for seed in 0..60 {
            for (downed, hard) in [(false, false), (true, false), (true, true)] {
                let mut st = base_state(16, 20);
                st.spawner.zone_dungeon = 1;
                st.spawner.hard_dungeon = hard as u8;
                if downed {
                    st.spawner.world.progress |= SPAWN_DOWNED_BOSS3;
                }
                let got = run(&mut st, &ctx, &mut UnifiedRandom::new(seed), true).unwrap();
                assert!(got.len() <= 1, "{got:?}");
                assert!(!got.contains(&68));
            }
        }
        // A spike ball near the spawn tile.
        let mut ns2 = ns.clone();
        ns2[5].active = 1;
        ns2[5].ai_style = 20;
        let mut ai = ns2[5].ai;
        ai[1] = 16.0 * 16.0;
        ai[2] = 20.0 * 16.0;
        ns2[5].ai = ai;
        let ctx2 = NpcContext { input: &input, players: &ps, npcs: &ns2 };
        assert!(near_spike_ball(&ctx2, 16, 20));
        assert!(!near_spike_ball(&ctx, 16, 20));
    }
}
