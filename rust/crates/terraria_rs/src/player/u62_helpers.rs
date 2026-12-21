//! Plan 72 10b-8 part 6: the player helper objects the player update runs, inline in the body units (no entry, no hook:
//! the CALLs `PLAYER_CALL_SITTING_UPDATE` 171, `SLEEPING_UPDATE` 172, `INTENTION_GUESSER_UPDATE` 175 and
//! `SHIMMER_UNSTUCK_HELPER_UPDATE` 176 are gone from the body). Pristine: `PlayerSittingHelper.UpdateSitting` (+ `SitUp`,
//! `GetSittingTargetInfo`) in GameContent/PlayerSittingHelper.cs, `PlayerSleepingHelper.UpdateState` (+ `StopSleeping`,
//! `SetIsSleepingAndAdjustPlayerRotation`, `GetSleepingTargetInfo`, `SetOffsetbyBed`), `PlayerIntentionGuesser.Update`
//! (DataStructures) and `ShimmerUnstuckHelper.Update` (GameContent).
//!
//! The helpers' state lives in the player record (generated, `tools/gen-player-record.py` SYNTH): `sitting_*`, `sleeping_*`,
//! `shimmer_*`, `intention_*`. The managed `Main.sittingManager` / `Main.sleepingManager` (per-tick seat stacking), the red-hat
//! Skeletron call, `NPC.AnyDanger`, the shimmer particle broadcast and the net sends stay with the host: services
//! [`H_SVC_MANAGER_NEXT`], [`H_SVC_MANAGER_ADD`], [`H_SVC_RED_HAT`], [`H_SVC_ANY_DANGER`], [`H_SVC_SHIMMER_PARTICLE`] and the
//! NET_SEND command 13 (`SendData(13)`). The tile reads use the native grid (`Framing.GetTileSafely`: out of range or absent is
//! the empty tile); with the grid off the step fails and the managed body runs.
//!
//! Not ported (state private to a managed struct or object, read by drawing or by hit code only): `PlayerEyeHelper.Update`
//! (`_state`, `_timeInState`, `EyeFrameToShow` are private; only the drawing reads the frame) and `TagEffectStack.Update`
//! (`_effectStates` with polymorphic `UniqueTagEffect` objects that run managed hooks when removed). Their CALLs 173 and 174
//! stay.

use super::*;

pub const H_SVC_MANAGER_NEXT: i32 = player_unit_id(PLAYER_UNIT_HELPERS, 0);
pub const H_SVC_MANAGER_ADD: i32 = player_unit_id(PLAYER_UNIT_HELPERS, 1);
pub const H_SVC_RED_HAT: i32 = player_unit_id(PLAYER_UNIT_HELPERS, 2);
pub const H_SVC_ANY_DANGER: i32 = player_unit_id(PLAYER_UNIT_HELPERS, 3);
pub const H_SVC_SHIMMER_PARTICLE: i32 = player_unit_id(PLAYER_UNIT_HELPERS, 4);

/// Which manager `H_SVC_MANAGER_*` asks (ints[1]): `Main.sittingManager` or `Main.sleepingManager`.
pub const MANAGER_SITTING: i32 = 0;
pub const MANAGER_SLEEPING: i32 = 1;

/// One helper step: done, or a command and the sub-phase to resume at.
pub enum HStep {
    Done,
    Yield(u16, PlayerCommand),
}

fn net13(who: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = 13;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = who;
    c
}

fn svc(id: i32, a: i32, b: i32, c3: i32, d: i32) -> PlayerCommand {
    let mut c = service(id);
    c.ints[1] = a;
    c.ints[2] = b;
    c.ints[3] = c3;
    c.ints[4] = d;
    c
}

/// The helper bits of the facts follow the record after an inline update (the body's later phases read the facts).
pub fn sync_facts(state: &mut PlayerState) {
    let r = &state.record;
    let mut bits = state.facts.helper_flags & !(PLAYER_HELPER_SITTING | PLAYER_HELPER_SLEEPING | PLAYER_HELPER_FULLY_ASLEEP);
    if r.sitting_is_sitting != 0 {
        bits |= PLAYER_HELPER_SITTING;
    }
    if r.sleeping_is_sleeping != 0 {
        bits |= PLAYER_HELPER_SLEEPING;
        if r.sleeping_time >= 120 {
            bits |= PLAYER_HELPER_FULLY_ASLEEP;
        }
    }
    state.facts.helper_flags = bits;
}

/// `(player.Bottom + new Vector2(0f, -2f)).ToTileCoordinates()`.
fn bottom_coords(r: &PlayerRecord) -> (i32, i32) {
    let bx = r.position_x + (r.width / 2) as f32;
    let by = r.position_y + r.height as f32 + -2.0;
    ((bx / 16.0) as i32, (by / 16.0) as i32)
}

/// `Framing.GetTileSafely(x, y)` on the native grid: `(active, type, frameX, frameY)`; the empty tile outside or absent.
fn tile_safely(x: i32, y: i32) -> Result<(bool, i32, i32, i32), i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Ok((false, 0, 0, 0));
    }
    let t = g.records[x as usize * g.height + y as usize];
    if t.present == 0 {
        return Ok((false, 0, 0, 0));
    }
    Ok((t.s_header & 0x60 == 0x20, t.tile_type as i32, t.frame_x as i32, t.frame_y as i32))
}

/// What `GetSittingTargetInfo` gives the update: `(targetDirection, seatDownOffset, IsAToilet)`, or `None` when the tile
/// cannot be sat on (pristine PlayerSittingHelper.cs 168-352).
pub fn sitting_target(direction: i32, tile: (bool, i32, i32, i32)) -> Option<(i32, (f32, f32), bool)> {
    let (active, ty, fx, fy) = tile;
    if crate::content_sets::tile::CAN_BE_SAT_ON_FOR_PLAYERS.get(ty) == 0 || !active {
        return None;
    }
    let mut dir = 1;
    let mut seat = (0.0f32, 0.0f32);
    let mut toilet = false;
    match ty {
        15 | 497 => {
            let num6 = ty == 15 && (fy / 40 == 1 || fy / 40 == 20);
            let value = ty == 15 && fy / 40 == 27;
            seat.1 = (value as i32 * 4) as f32;
            dir = if fx != 0 { 1 } else { -1 };
            if num6 || ty == 497 {
                toilet = true;
            }
        }
        102 => dir = direction,
        487 => {
            let num7 = fx % 72 / 18;
            dir = if num7 <= 1 { 1 } else { -1 };
            seat.1 -= 1.0;
        }
        89 => {
            dir = direction;
            let mut v = (-4.0f32, 2.0f32);
            let mut v2 = (4.0f32, 2.0f32);
            let mut v3 = (0.0f32, 2.0f32);
            let zero2 = (1.0f32, 0.0f32);
            match fx / 54 {
                0 | 2 | 14 | 15 | 17 | 20 | 21 | 22 | 23 | 25 | 26 | 27 | 28 | 35 | 37 | 38 | 39 | 40 | 41 | 42 => {
                    v3.1 = 1.0;
                    v.1 = 1.0;
                    v2.1 = 1.0;
                }
                1 => v3.1 = 1.0,
                3 | 4 | 5 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 16 | 18 | 19 | 36 => {
                    v3.1 = 0.0;
                    v.1 = 0.0;
                    v2.1 = 0.0;
                }
                6 => {
                    v3.1 = -1.0;
                    v.1 = -1.0;
                    v2.1 = -1.0;
                }
                24 => {
                    v3.1 = 0.0;
                    v.1 = -4.0;
                    v.0 = 0.0;
                    v2.0 = 0.0;
                    v2.1 = -4.0;
                }
                _ => {}
            }
            seat = if (fx % 54 == 0 && dir == -1) || (fx % 54 == 36 && dir == 1) {
                v
            } else if (fx % 54 == 0 && dir == 1) || (fx % 54 == 36 && dir == -1) {
                v2
            } else {
                v3
            };
            seat = (seat.0 + zero2.0, seat.1 + zero2.1);
        }
        _ => {}
    }
    Some((dir, seat, toilet))
}

/// `SetOffsetbyBed(bedStyle)` (pristine PlayerSleepingHelper.cs 266-317).
pub fn bed_offset(style: i32) -> (f32, f32) {
    match style {
        8 | 11 => (-11.0, 1.0),
        10 => (-9.0, -1.0),
        13 => (-11.0, -3.0),
        15 | 16 | 17 => (-7.0, -3.0),
        18 => (-9.0, -3.0),
        19 => (-3.0, -1.0),
        20 => (-9.0, -5.0),
        21 => (-9.0, 5.0),
        22 => (-7.0, 1.0),
        23 => (-5.0, -1.0),
        24 | 25 => (-7.0, 1.0),
        27 => (-9.0, 3.0),
        28 => (-9.0, 5.0),
        29 => (-11.0, -1.0),
        30 => (-9.0, 3.0),
        31 => (-7.0, 5.0),
        32 => (-7.0, -1.0),
        34..=37 => (-13.0, 1.0),
        38 => (-11.0, -3.0),
        _ => (-9.0, 1.0),
    }
}

/// `GetSleepingTargetInfo(x, y, ..)` for the update: `(targetDirection, visualoffset)` (pristine 213-251).
pub fn sleeping_target(tile: (bool, i32, i32, i32)) -> Option<(i32, (f32, f32))> {
    let (active, ty, fx, fy) = tile;
    if crate::content_sets::tile::CAN_BE_SLEPT_IN.get(ty) == 0 || !active {
        return None;
    }
    let dir = if fx / 72 == 0 { -1 } else { 1 };
    Some((dir, bed_offset(fy / 36)))
}

fn moving_controls(r: &PlayerRecord, f: &PlayerFacts) -> bool {
    r.control_left != 0 || r.control_right != 0 || r.control_up != 0 || r.control_down != 0 || r.control_jump != 0 || r.pulley != 0 || f.mount_active()
}

// ---- PlayerSittingHelper.UpdateSitting ------------------------------------------------------------------------------------------

/// Sub-phases (resume points) of [`sitting`].
const SIT_B: u16 = 1;
const SIT_NEXT: u16 = 2;
const SIT_C: u16 = 3;
const SIT_RED_HAT: u16 = 4;
const SIT_ADD: u16 = 5;
const SIT_DONE: u16 = 6;

/// `SitUp(player)` with the multiplayer broadcast: `Some(net command)` when the local player's change is sent.
fn sit_up(state: &mut PlayerState, my_player: i32) -> Option<PlayerCommand> {
    let r = &mut state.record;
    if r.sitting_is_sitting == 0 {
        return None;
    }
    r.sitting_is_sitting = 0;
    r.sitting_offset_x = 0.0;
    r.sitting_offset_y = 0.0;
    r.sitting_index = -1;
    r.sitting_is_a_toilet = 0;
    let who = r.who_am_i;
    sync_facts(state);
    (my_player == who).then(|| net13(who))
}

/// `sitting.UpdateSitting(this)`: `sub` 0 starts it, the others resume it after the command `Yield` named.
pub fn sitting(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, sub: u16) -> Result<HStep, i32> {
    let my = ctx.input.my_player;
    match sub {
        0 => {
            if state.record.sitting_is_sitting == 0 {
                return Ok(HStep::Done);
            }
            let (x, y) = bottom_coords(&state.record);
            let info = sitting_target(state.record.direction, tile_safely(x, y)?);
            let Some((dir, _, _)) = info else {
                // `SitUp(player); return;`
                return Ok(match sit_up(state, my) {
                    Some(c) => HStep::Yield(SIT_DONE, c),
                    None => HStep::Done,
                });
            };
            if moving_controls(&state.record, &state.facts) || dir != state.record.direction {
                if let Some(c) = sit_up(state, my) {
                    return Ok(HStep::Yield(SIT_B, c));
                }
            }
            sitting(state, None, ctx, SIT_B)
        }
        SIT_B => {
            let (x, y) = bottom_coords(&state.record);
            Ok(HStep::Yield(SIT_NEXT, svc(H_SVC_MANAGER_NEXT, MANAGER_SITTING, x, y, 0)))
        }
        SIT_NEXT => {
            let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.int_value >= 2 {
                if let Some(c) = sit_up(state, my) {
                    return Ok(HStep::Yield(SIT_C, c));
                }
            }
            sitting(state, None, ctx, SIT_C)
        }
        SIT_C => {
            if state.record.sitting_is_sitting == 0 {
                return Ok(HStep::Done);
            }
            let (x, y) = bottom_coords(&state.record);
            if ctx.input.net_mode != 1 && !(ctx.input.world_flags & PLAYER_WORLD_DAY_TIME != 0 && ctx.input.world_flags & PLAYER_WORLD_REMIX == 0) {
                let (_, ty, fx, _) = tile_safely(x, y)?;
                if ty == 89 && (2322..=2358).contains(&fx) {
                    return Ok(HStep::Yield(SIT_RED_HAT, svc(H_SVC_RED_HAT, state.record.who_am_i, 0, 0, 0)));
                }
            }
            sitting(state, None, ctx, SIT_RED_HAT)
        }
        SIT_RED_HAT => {
            let (x, y) = bottom_coords(&state.record);
            let (_, seat, toilet) = sitting_target(state.record.direction, tile_safely(x, y)?).ok_or(PLAYER_ERR_BAD_STATE)?;
            state.record.sitting_offset_x = seat.0;
            state.record.sitting_offset_y = seat.1;
            state.record.sitting_is_a_toilet = toilet as u8;
            Ok(HStep::Yield(SIT_ADD, svc(H_SVC_MANAGER_ADD, MANAGER_SITTING, state.record.who_am_i, x, y)))
        }
        SIT_ADD => {
            state.record.sitting_index = host.ok_or(PLAYER_ERR_BAD_STATE)?.int_value;
            Ok(HStep::Done)
        }
        SIT_DONE => Ok(HStep::Done),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- PlayerSleepingHelper.UpdateState --------------------------------------------------------------------------------------------

const SLP_DANGER: u16 = 1;
const SLP_AFTER_DANGER: u16 = 2;
const SLP_B: u16 = 3;
const SLP_C: u16 = 4;
const SLP_NEXT: u16 = 5;
const SLP_D: u16 = 6;
const SLP_ADD: u16 = 7;
const SLP_DONE: u16 = 8;

/// `StopSleeping(player)` with the broadcast; `SetIsSleepingAndAdjustPlayerRotation(false)` resets the rotation.
fn stop_sleeping(state: &mut PlayerState, my_player: i32) -> Option<PlayerCommand> {
    let r = &mut state.record;
    if r.sleeping_is_sleeping == 0 {
        return None;
    }
    r.sleeping_is_sleeping = 0;
    r.full_rotation = 0.0;
    r.full_rotation_origin_x = 0.0;
    r.full_rotation_origin_y = 0.0;
    r.sleeping_offset_x = 0.0;
    r.sleeping_offset_y = 0.0;
    r.sleeping_time = 0;
    r.sleeping_index = -1;
    r.sleeping_offset_x = 0.0;
    r.sleeping_offset_y = 0.0;
    let who = r.who_am_i;
    sync_facts(state);
    (my_player == who).then(|| net13(who))
}

/// `sleeping.UpdateState(this)`: `sub` 0 starts it, the others resume it.
pub fn sleeping(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, sub: u16) -> Result<HStep, i32> {
    let my = ctx.input.my_player;
    let w = ctx.input.world_flags;
    match sub {
        0 => {
            if state.record.sleeping_is_sleeping == 0 {
                state.record.sleeping_time = 0;
                sync_facts(state);
                return Ok(HStep::Done);
            }
            state.record.sleeping_time += 1;
            // DoesPlayerHaveReasonToActUpInBed: `NPC.AnyDanger(true)` first (a service), then the world and the use animation.
            Ok(HStep::Yield(SLP_DANGER, svc(H_SVC_ANY_DANGER, 0, 0, 0, 0)))
        }
        SLP_DANGER => {
            let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
            let day = w & PLAYER_WORLD_DAY_TIME != 0;
            let reason = h.bool_value != 0
                || h.int_value != 0
                || (w & PLAYER_WORLD_BLOOD_MOON != 0 && !day)
                || (w & PLAYER_WORLD_ECLIPSE != 0 && day)
                || state.record.item_animation > 0;
            if reason {
                state.record.sleeping_time = 0;
            }
            sleeping(state, None, ctx, SLP_AFTER_DANGER)
        }
        SLP_AFTER_DANGER => {
            let (x, y) = bottom_coords(&state.record);
            let Some((dir, _)) = sleeping_target(tile_safely(x, y)?) else {
                return Ok(match stop_sleeping(state, my) {
                    Some(c) => HStep::Yield(SLP_DONE, c),
                    None => HStep::Done,
                });
            };
            if moving_controls(&state.record, &state.facts) || dir != state.record.direction {
                if let Some(c) = stop_sleeping(state, my) {
                    return Ok(HStep::Yield(SLP_B, c));
                }
            }
            sleeping(state, None, ctx, SLP_B)
        }
        SLP_B => {
            let f = &state.facts;
            let mut flag = false;
            if state.record.item_animation > 0 {
                if f.held_damage > 0 && f.held_flags & PLAYER_HELD_NO_MELEE == 0 {
                    flag = true;
                }
                if f.held_fishing_pole > 0 {
                    flag = true;
                }
                if let Some(v) = crate::item::id_sets::FORCES_BREAKS_SLEEPING.get(f.held_type) {
                    flag = v;
                }
            }
            if flag {
                if let Some(c) = stop_sleeping(state, my) {
                    return Ok(HStep::Yield(SLP_C, c));
                }
            }
            sleeping(state, None, ctx, SLP_C)
        }
        SLP_C => {
            let (x, y) = bottom_coords(&state.record);
            Ok(HStep::Yield(SLP_NEXT, svc(H_SVC_MANAGER_NEXT, MANAGER_SLEEPING, x, y, 0)))
        }
        SLP_NEXT => {
            let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.int_value >= 2 {
                if let Some(c) = stop_sleeping(state, my) {
                    return Ok(HStep::Yield(SLP_D, c));
                }
            }
            sleeping(state, None, ctx, SLP_D)
        }
        SLP_D => {
            if state.record.sleeping_is_sleeping == 0 {
                sync_facts(state);
                return Ok(HStep::Done);
            }
            let (x, y) = bottom_coords(&state.record);
            let (_, off) = sleeping_target(tile_safely(x, y)?).ok_or(PLAYER_ERR_BAD_STATE)?;
            state.record.sleeping_offset_x = off.0;
            state.record.sleeping_offset_y = off.1;
            Ok(HStep::Yield(SLP_ADD, svc(H_SVC_MANAGER_ADD, MANAGER_SLEEPING, state.record.who_am_i, x, y)))
        }
        SLP_ADD => {
            state.record.sleeping_index = host.ok_or(PLAYER_ERR_BAD_STATE)?.int_value;
            sync_facts(state);
            Ok(HStep::Done)
        }
        SLP_DONE => {
            sync_facts(state);
            Ok(HStep::Done)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- ShimmerUnstuckHelper.Update and PlayerIntentionGuesser.Update -----------------------------------------------------------------

/// `shimmerUnstuckHelper.Update(this)`: `Some(particle service)` when the countdown ends this tick.
pub fn shimmer_update(r: &mut PlayerRecord) -> Option<PlayerCommand> {
    let flag = r.shimmering == 0 && r.shimmer_wet == 0;
    if flag {
        r.shimmer_indefinite_protection = 0;
    }
    if r.shimmer_time_left_unstuck > 0 && !flag {
        // StartUnstuck()
        r.shimmer_indefinite_protection = 1;
        r.shimmer_time_left_unstuck = 120;
    }
    if r.shimmer_indefinite_protection == 0 && r.shimmer_time_left_unstuck > 0 {
        r.shimmer_time_left_unstuck -= 1;
        if r.shimmer_time_left_unstuck == 0 {
            return Some(svc(H_SVC_SHIMMER_PARTICLE, 0, 0, 0, 0));
        }
    }
    None
}

/// `IntentionGuesser.Update(this)` (the local player only).
pub fn intention_update(r: &mut PlayerRecord, f: &PlayerFacts, my_player: i32) {
    if r.who_am_i != my_player {
        return;
    }
    r.intention_time += 1;
    if r.intention_action_time_left > 0 {
        r.intention_action_time_left -= 1;
    }
    if r.intention_kind != 0 {
        let (cx, cy) = (r.position_x + (r.width / 2) as f32, r.position_y + (r.height / 2) as f32);
        let (dx, dy) = (cx - r.intention_last_center_x, cy - r.intention_last_center_y);
        let dist = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        let mut flag = dist > 80.0;
        if r.control_jump != 0 {
            flag = true;
        }
        let using = r.item_animation > 0 || r.reuse_delay > 0 || r.channel != 0 || r.pending_item_reuse != 0;
        // GuessedPlayerIntention: None 0, HarvestTrees 1, HarvestTreasure 2 (pristine DataStructures/GuessedPlayerIntention.cs).
        if using && r.intention_kind == 2 && f.held_pick <= 0 {
            flag = true;
        }
        if using && r.intention_kind == 1 && f.held_axe <= 0 {
            flag = true;
        }
        if r.intention_time >= 480 {
            flag = true;
        }
        if r.dead != 0 {
            flag = true;
        }
        if flag {
            r.intention_kind = 0;
            r.intention_time = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seat_targets_follow_the_tile_tables() {
        // A chair (15) facing right when frameX != 0, a toilet style, the throne offsets and a bench (89).
        let chair = (true, 15, 18, 0);
        assert_eq!(sitting_target(1, chair), Some((1, (0.0, 0.0), false)));
        assert_eq!(sitting_target(1, (true, 15, 0, 40)), Some((-1, (0.0, 0.0), true)));
        assert_eq!(sitting_target(1, (true, 15, 0, 40 * 27)), Some((-1, (0.0, 4.0), false)));
        assert_eq!(sitting_target(-1, (true, 102, 0, 0)), Some((-1, (0.0, 0.0), false)));
        assert_eq!(sitting_target(1, (true, 487, 36, 0)), Some((-1, (0.0, -1.0), false)));
        // Bench style 0 (all offsets y = 1): frameX % 54 == 0 and facing left uses (-4, 2) -> y 1, plus zero2 (1, 0).
        assert_eq!(sitting_target(-1, (true, 89, 0, 0)), Some((-1, (-3.0, 1.0), false)));
        assert_eq!(sitting_target(1, (true, 89, 54 * 24, 0)), Some((1, (0.0 + 1.0, -4.0), false)));
        assert_eq!(sitting_target(1, (false, 15, 0, 0)), None);
        assert_eq!(sitting_target(1, (true, 1, 0, 0)), None);
    }

    #[test]
    fn bed_offsets_and_directions() {
        assert_eq!(bed_offset(0), (-9.0, 1.0));
        assert_eq!(bed_offset(36), (-13.0, 1.0));
        assert_eq!(bed_offset(38), (-11.0, -3.0));
        assert_eq!(sleeping_target((true, 79, 0, 36 * 10)), Some((-1, (-9.0, -1.0))));
        assert_eq!(sleeping_target((true, 79, 72, 0)), Some((1, (-9.0, 1.0))));
        assert_eq!(sleeping_target((false, 79, 0, 0)), None);
    }

    #[test]
    fn the_shimmer_helper_counts_down_and_fires_the_particle_once() {
        let mut r = PlayerRecord { shimmer_time_left_unstuck: 2, shimmering: 0, shimmer_wet: 1, ..PlayerRecord::default() };
        // In the shimmer with time left: StartUnstuck makes it indefinite and 120; no countdown while indefinite.
        assert!(shimmer_update(&mut r).is_none());
        assert_eq!(({ r.shimmer_indefinite_protection }, { r.shimmer_time_left_unstuck }), (1, 120));
        // Out of the shimmer: the protection ends, the countdown runs and fires at 0.
        r.shimmer_wet = 0;
        let mut fired = 0;
        for _ in 0..130 {
            if shimmer_update(&mut r).is_some() {
                fired += 1;
            }
        }
        assert_eq!((fired, { r.shimmer_time_left_unstuck }, { r.shimmer_indefinite_protection }), (1, 0, 0));
    }

    #[test]
    fn the_intention_guess_expires_by_distance_time_jump_and_wrong_tool() {
        let f = PlayerFacts::default();
        let base = PlayerRecord { who_am_i: 0, width: 20, height: 42, intention_kind: 1, intention_last_center_x: 10.0, intention_last_center_y: 21.0, ..PlayerRecord::default() };
        let mut r = base;
        intention_update(&mut r, &f, 0);
        assert_eq!(({ r.intention_kind }, { r.intention_time }), (1, 1), "an axe is needed only while using an item: no flag");
        let mut r = PlayerRecord { item_animation: 5, ..base };
        intention_update(&mut r, &f, 0);
        assert_eq!({ r.intention_kind }, 0, "using an item without an axe ends the tree guess");
        let mut r = PlayerRecord { position_x: 200.0, ..base };
        intention_update(&mut r, &f, 0);
        assert_eq!({ r.intention_kind }, 0, "more than 80 away");
        let mut r = PlayerRecord { intention_time: 479, ..base };
        intention_update(&mut r, &f, 0);
        assert_eq!(({ r.intention_kind }, { r.intention_time }), (0, 0), "480 ticks");
        let mut r = PlayerRecord { intention_action_time_left: 2, ..base };
        intention_update(&mut r, &f, 3);
        assert_eq!(({ r.intention_time }, { r.intention_action_time_left }), (0, 2), "another player's helper is not updated");
    }

    fn ctx_run(state: &mut PlayerState, input: &PlayerWorldInput, answers: &[PlayerHostResult], which: u8) -> Vec<(u16, i32)> {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let ctx = PlayerContext { input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut out = Vec::new();
        let (mut sub, mut host, mut k) = (0u16, None::<PlayerHostResult>, 0);
        for _ in 0..20 {
            let step = if which == 0 { sitting(state, host.as_ref(), &ctx, sub) } else { sleeping(state, host.as_ref(), &ctx, sub) };
            match step.expect("step") {
                HStep::Done => return out,
                HStep::Yield(next, c) => {
                    out.push((c.kind, c.ints[0]));
                    sub = next;
                    host = Some(answers.get(k).copied().unwrap_or_default());
                    k += 1;
                }
            }
        }
        panic!("no end {out:?}");
    }

    fn install_chair() -> std::sync::MutexGuard<'static, ()> {
        use crate::tile_grid::TileRecord;
        let guard = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(40, 40, std::mem::size_of::<TileRecord>() as i32, &mut tiles), 0);
        for x in 0..40usize {
            for y in 0..40usize {
                // A chair (15, frameX 18 = faces right) at tile (12, 14) and a bed (79) at (20, 14), both active.
                let t = match (x, y) {
                    (12, 14) => TileRecord { present: 1, s_header: 0x20, tile_type: 15, frame_x: 18, frame_y: 0, ..Default::default() },
                    (20, 14) => TileRecord { present: 1, s_header: 0x20, tile_type: 79, frame_x: 72, frame_y: 0, ..Default::default() },
                    _ => TileRecord { present: 1, ..Default::default() },
                };
                unsafe { *tiles.add(x * 40 + y) = t }
            }
        }
        guard
    }

    #[test]
    fn a_seated_player_keeps_the_seat_asks_the_manager_and_stands_up_when_a_key_is_pressed() {
        let g = install_chair();
        // Feet at the chair: Bottom = (200 + 10, 14 * 16 + 14 + 2)... coords (12, 14).
        let base = PlayerRecord { who_am_i: 0, direction: 1, width: 20, height: 42, position_x: 190.0, position_y: 14.0 * 16.0 + 16.0 - 42.0, sitting_is_sitting: 1, sitting_index: 0, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 0, world_flags: PLAYER_WORLD_DAY_TIME, ..Default::default() };
        let mut st = PlayerState { version: PLAYER_STATE_VERSION, record: base, ..PlayerState::default() };
        let mut idx = PlayerHostResult::default();
        idx.int_value = 1;
        let cmds = ctx_run(&mut st, &input, &[PlayerHostResult::default(), idx], 0);
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, H_SVC_MANAGER_NEXT), (PLAYER_CMD_SERVICE, H_SVC_MANAGER_ADD)]);
        assert_eq!(({ st.record.sitting_is_sitting }, { st.record.sitting_index }), (1, 1));
        // A pressed key: sit up, with the net message for the local player.
        let mut st = PlayerState { version: PLAYER_STATE_VERSION, record: PlayerRecord { control_left: 1, ..base }, ..PlayerState::default() };
        let cmds = ctx_run(&mut st, &input, &[], 0);
        // SitUp broadcasts, then the manager is still asked (pristine asks it whatever happened), and the seat is no longer taken.
        assert_eq!(cmds, vec![(PLAYER_CMD_NET_SEND, 13), (PLAYER_CMD_SERVICE, H_SVC_MANAGER_NEXT)]);
        assert_eq!(({ st.record.sitting_is_sitting }, { st.record.sitting_index }), (0, -1));
        *crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner()) = None;
        drop(g);
    }

    #[test]
    fn a_sleeper_counts_time_resets_it_for_danger_and_wakes_on_a_missing_bed() {
        let g = install_chair();
        // Feet at the bed tile (20, 14): Bottom.x = 330, direction 1 matches frameX 72 (style 1: right).
        let base = PlayerRecord { who_am_i: 0, direction: 1, width: 20, height: 42, position_x: 320.0, position_y: 14.0 * 16.0 + 16.0 - 42.0, sleeping_is_sleeping: 1, sleeping_time: 5, full_rotation: 1.0, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 0, world_flags: PLAYER_WORLD_DAY_TIME, ..Default::default() };
        let mut st = PlayerState { version: PLAYER_STATE_VERSION, record: base, ..PlayerState::default() };
        let mut danger = PlayerHostResult::default();
        danger.bool_value = 1;
        danger.int_value = 1;
        let cmds = ctx_run(&mut st, &input, &[danger, PlayerHostResult::default(), PlayerHostResult::default()], 1);
        assert_eq!(cmds[0], (PLAYER_CMD_SERVICE, H_SVC_ANY_DANGER));
        assert_eq!({ st.record.sleeping_time }, 0, "danger resets the sleep timer");
        assert_eq!({ st.record.sleeping_is_sleeping }, 1);
        // No bed under the feet: StopSleeping resets the rotation and broadcasts.
        let mut st = PlayerState { version: PLAYER_STATE_VERSION, record: PlayerRecord { position_x: 40.0, ..base }, ..PlayerState::default() };
        let cmds = ctx_run(&mut st, &input, &[PlayerHostResult::default()], 1);
        assert_eq!(cmds.last().copied(), Some((PLAYER_CMD_NET_SEND, 13)));
        assert_eq!(({ st.record.sleeping_is_sleeping }, { st.record.full_rotation }, { st.record.sleeping_index }), (0, 0.0, -1));
        // An awake player only zeroes the counter.
        let mut st = PlayerState { version: PLAYER_STATE_VERSION, record: PlayerRecord { sleeping_time: 9, ..PlayerRecord::default() }, ..PlayerState::default() };
        assert!(ctx_run(&mut st, &input, &[], 1).is_empty());
        assert_eq!({ st.record.sleeping_time }, 0);
        *crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner()) = None;
        drop(g);
    }
}
