//! ABI 30 unit 5 `despawn`: despawn (CheckActive) and trails. **Ported and admitted** (entries 80 and 81).
//!
//! Entries (npc/update.rs):
//! * entry 80 `CheckActive()`
//! * entry 81 `UpdateNPC_UpdateTrails()`
//!
//! Source: pristine NPC.cs 78849-78962 CheckActive, 78963-78986 CheckActive_WormSegments, 78738-78848
//! DoesntDespawnToInactivity(AndCountsNPCSlots); 92076-92174 UpdateNPC_UpdateTrails.
//!
//! Ids: presentation and service `npc_unit_id(5, 0..=999)` = 155000..=155999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit5Despawn.cs` (`PresentationUnit5` / `ServiceUnit5`).
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 155000 | presentation | trails mode 4: `Lighting.AddLight(i2, i3, 0.3f, 0f, 0.2f)` i1 times (pristine calls it once per shifted slot) |
//! | 155001 | service      | CheckActive facts: int_value = `NPC.activeTime` (private static), float_value = `Main.slimeRainNPCSlots`, bool_value bits: 0 `npcsFoundForCheckActive[134]`, 1 `npcsFoundForCheckActive[548]`, 2 `Main.slimeRainNPC[type]` |
//! | 155002 | service      | `Main.player[i1].nearbyActiveNPCs += f0` |
//! | 155003 | service      | `LadyBugLuck(i1, i2 != 0)` (private, stays managed) |
//! | 155004 | service      | `NPC.noSpawnCycle = true` (private static) |
//! | 155005 | service      | `NPC.RevengeManager.CacheEnemy(npc)` |
//! | 155006 | service      | worm segment step: if `Main.npc[i1]` is active with aiStyle 6, deactivate it, bool_value = 1, int_value = `(int)ai[0]`; else bool_value = 0 |
//!
//! CheckActive phases: 0 start (yields 155001 unless it returns at once); 1 facts answer, then the player loop;
//! 2 the player loop, resumed after 155002 / 155003 (extra[0] = player i, extra[1] = stage in the body: 0 top,
//! 1 after the nearbyActiveNPCs add, 2 after LadyBugLuck; extra[2] = flag2, extra[3] = fact bits, extra[4] =
//! activeTime, scratch_f[0] = slimeRainNPCSlots); 3 after 155004 (NET_SEND 23 next on a server); 4 after the
//! NET_SEND (155005 next when extraValue > 0); 5 after 155005, the worm walk; 6 after a 155006 step (extra[5] = the
//! segment index); 7 after a segment's NET_SEND 23. No `Main.rand` draws. The player hitboxes come from the player
//! table (packed once per tick; players do not move during the NPC loop).
//!
//! Trails: one phase, no draws. `NPCID.Sets.TrailingMode[type]` comes in `input.trailing_mode` and `oldPos.Length`
//! in `record.trail_length` (at most [`NPC_TRAIL_SLOTS`]; a longer one is an error, so the call runs managed).

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = true;

pub const P_TRAIL_LIGHT: i32 = npc_unit_id(NPC_UNIT_DESPAWN, 0);
pub const S_FACTS: i32 = npc_unit_id(NPC_UNIT_DESPAWN, 1);
pub const S_NEARBY_NPCS: i32 = npc_unit_id(NPC_UNIT_DESPAWN, 2);
pub const S_LADY_BUG_LUCK: i32 = npc_unit_id(NPC_UNIT_DESPAWN, 3);
pub const S_NO_SPAWN_CYCLE: i32 = npc_unit_id(NPC_UNIT_DESPAWN, 4);
pub const S_CACHE_ENEMY: i32 = npc_unit_id(NPC_UNIT_DESPAWN, 5);
pub const S_WORM_SEGMENT: i32 = npc_unit_id(NPC_UNIT_DESPAWN, 6);

const FACT_FOUND_134: i32 = 1 << 0;
const FACT_FOUND_548: i32 = 1 << 1;
const FACT_SLIME_RAIN_NPC: i32 = 1 << 2;

/// Per-entry admission: both entries are done.
pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == NPC_ENTRY_UPDATE_TRAILS
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        NPC_ENTRY_CHECK_ACTIVE => check_active(state, host, ctx),
        NPC_ENTRY_UPDATE_TRAILS => trails(state, host, ctx),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// CheckActive (entry 80).

/// `DoesntDespawnToInactivity()` (pristine NPC.cs 78743); `facts` carries `npcsFoundForCheckActive[134]` / `[548]`.
fn doesnt_despawn_to_inactivity(npc_type: i32, facts: i32) -> bool {
    match npc_type {
        8 | 9 | 11 | 12 | 14 | 15 | 36 | 40 | 41 | 88..=92 | 96 | 97 | 99 | 100 | 113..=115 | 118 | 119 | 128..=131 | 134..=136
        | 246..=249 | 263 | 267 | 328 | 379 | 380 | 392..=394 | 396..=398 | 400 | 422 | 437..=440 | 488 | 492 | 493 | 507
        | 517 | 548 | 549 | 551 | 564 | 565 => true,
        139 => facts & FACT_FOUND_134 != 0,
        552..=563 | 566..=578 => facts & FACT_FOUND_548 != 0,
        _ => false,
    }
}

/// XNA `Rectangle.Intersects` on (x, y, w, h); `Right`/`Bottom` wrap like C# unchecked ints.
fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0.wrapping_add(a.2) && a.0 < b.0.wrapping_add(b.2) && b.1 < a.1.wrapping_add(a.3) && a.1 < b.1.wrapping_add(b.3)
}

/// The two CheckActive rectangles: the active range (counts nearbyActiveNPCs) and the screen plus the NPC's size
/// (resets timeLeft). Computed once in pristine; the record's position and size do not change during the call.
fn rectangles(r: &NpcRecord, input: &NpcAiInput) -> ((i32, i32, i32, i32), (i32, i32, i32, i32)) {
    let (px, py, w, h) = (r.position_x, r.position_y, r.width, r.height);
    let (arx, ary, sw, sh) = (input.active_range_x, input.active_range_y, input.s_width, input.s_height);
    let rect = ((px + (w / 2) as f32 - arx as f32) as i32, (py + (h / 2) as f32 - ary as f32) as i32, arx.wrapping_mul(2), ary.wrapping_mul(2));
    let rect2 = (
        ((px + (w / 2) as f32) as f64 - sw as f64 * 0.5 - w as f64) as i32,
        ((py + (h / 2) as f32) as f64 - sh as f64 * 0.5 - h as f64) as i32,
        sw.wrapping_add(w.wrapping_mul(2)),
        sh.wrapping_add(h.wrapping_mul(2)),
    );
    (rect, rect2)
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

/// `NetMessage.SendData(23, -1, -1, null, number)`.
fn send_npc(number: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
    c.ints[0] = 23;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c
}

fn yield_cmd(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 100;
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(0, 0.0))
}

/// `CheckActive()` (pristine NPC.cs 78849).
fn check_active(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 || state.waiting == NPC_CMD_DONE {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match (state.phase, host) {
        (0, None) => {
            let r = &state.record;
            if r.active == 0 || (r.npc_type == 690 && { r.ai }[0] == 0.0) {
                return finish(state);
            }
            // DoesntDespawnToInactivity needs npcsFoundForCheckActive, and the loop needs activeTime: ask once.
            let mut c = service(S_FACTS);
            c.ints[1] = r.npc_type;
            yield_cmd(state, 1, c)
        }
        (1, Some(h)) => {
            let facts = h.bool_value as i32;
            if doesnt_despawn_to_inactivity(state.record.npc_type, facts) || state.record.town_npc != 0 {
                return finish(state);
            }
            state.extra = [0, 0, 0, facts, h.int_value, 0, 0, 0];
            state.scratch_f[0] = h.float_value;
            player_loop(state, ctx)
        }
        (2, Some(_)) => player_loop(state, ctx),
        (3, Some(_)) => after_no_spawn_cycle(state, ctx),
        (4, Some(_)) => after_send(state, ctx),
        (5, Some(_)) => worm_segments(state, ctx, None),
        (6, Some(h)) => {
            if h.bool_value == 0 {
                return finish(state);
            }
            let num = state.extra[5];
            state.extra[5] = h.int_value;
            if ctx.input.net_mode == 2 {
                return yield_cmd(state, 7, send_npc(num));
            }
            worm_segments(state, ctx, Some(h.int_value))
        }
        (7, Some(_)) => worm_segments(state, ctx, Some(state.extra[5])),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The `for (int i = 0; i < 255; i++)` loop and what follows it, resumable at `extra[0]` / stage `extra[1]`.
fn player_loop(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let input = ctx.input;
    let (rect, rect2) = rectangles(&state.record, input);
    let npc_type = state.record.npc_type;
    let flag = npc_type == 668; // DoesntDespawnToInactivityAndCountsNPCSlots
    let facts = state.extra[3];
    let active_time = state.extra[4];
    while state.extra[0] < 255 {
        let i = state.extra[0];
        let p = ctx.player(i).ok_or(NPC_ERR_TABLE)?;
        let hitbox = (p.position_x as i32, p.position_y as i32, p.width, p.height);
        if state.extra[1] == 0 {
            if p.active == 0 {
                state.extra[0] += 1;
                continue;
            }
            state.extra[1] = 1;
            if intersects(rect, hitbox) {
                state.extra[2] = 1;
                let r = &state.record;
                if npc_type != 25 && npc_type != 30 && npc_type != 33 && r.release_owner == 255 && r.life_max > 0 {
                    let amount = if input.world_flags & NPC_WORLD_SLIME_RAIN != 0 && facts & FACT_SLIME_RAIN_NPC != 0 {
                        r.npc_slots * state.scratch_f[0]
                    } else {
                        r.npc_slots
                    };
                    let mut c = service(S_NEARBY_NPCS);
                    c.ints[1] = i;
                    c.floats[0] = amount;
                    return yield_cmd(state, 2, c);
                }
            }
        }
        if state.extra[1] == 1 {
            if flag {
                state.extra[0] += 1;
                state.extra[1] = 0;
                continue;
            }
            state.extra[1] = 2;
            if intersects(rect2, hitbox) {
                state.record.time_left = active_time;
                state.record.despawn_encouraged = 0;
                if i == input.my_player && (npc_type == 604 || npc_type == 605) {
                    let mut c = service(S_LADY_BUG_LUCK);
                    c.ints[1] = i;
                    c.ints[2] = (npc_type == 605) as i32;
                    return yield_cmd(state, 2, c);
                }
            }
        }
        if state.extra[1] != 2 {
            return Err(NPC_ERR_BAD_STATE);
        }
        let r = &mut state.record;
        if r.boss != 0 {
            state.extra[2] = 1;
        }
        match npc_type {
            7 | 10 | 13 | 35 | 36 | 39 | 87 | 127..=131 | 392..=394 | 491 | 492 => state.extra[2] = 1,
            399 => {
                let ai0 = { r.ai }[0];
                if ai0 == 2.0 || ai0 == 1.0 {
                    r.time_left = active_time;
                }
                state.extra[2] = 1;
            }
            583..=585 => {
                if input.day_time == 0 && { r.ai }[2] == 0.0 {
                    state.extra[2] = 1;
                    r.time_left = active_time;
                }
            }
            _ => {}
        }
        state.extra[0] += 1;
        state.extra[1] = 0;
    }
    if flag {
        return finish(state);
    }
    let r = &mut state.record;
    r.time_left = r.time_left.wrapping_sub(1);
    if r.time_left <= 0 {
        state.extra[2] = 0;
    }
    if state.extra[2] == 0 && input.net_mode != 1 {
        // noSpawnCycle = true; active = false; (server) life = 0. The record is applied before the service runs.
        r.active = 0;
        if input.net_mode == 2 {
            r.life = 0;
        }
        return yield_cmd(state, 3, service(S_NO_SPAWN_CYCLE));
    }
    finish(state)
}

fn after_no_spawn_cycle(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    if ctx.input.net_mode == 2 {
        let who = state.record.who_am_i;
        return yield_cmd(state, 4, send_npc(who));
    }
    after_send(state, ctx)
}

fn after_send(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    if state.record.extra_value > 0 {
        return yield_cmd(state, 5, service(S_CACHE_ENEMY));
    }
    worm_segments(state, ctx, None)
}

/// `CheckActive_WormSegments()` (pristine NPC.cs 78963). `next` is the segment index to visit (None = start from
/// `ai[0]`). Each step is a service: the peer table is not fresh enough for another NPC's `active` this tick.
fn worm_segments(state: &mut NpcAiState, ctx: &NpcContext, next: Option<i32>) -> Result<NpcCommand, i32> {
    let _ = ctx;
    if state.record.ai_style != 6 {
        return finish(state);
    }
    let num = match next {
        Some(n) => n,
        None => ({ state.record.ai }[0]) as i32,
    };
    if num != state.record.who_am_i && num > 0 && num < NPC_SLOTS as i32 {
        state.extra[5] = num;
        let mut c = service(S_WORM_SEGMENT);
        c.ints[1] = num;
        return yield_cmd(state, 6, c);
    }
    finish(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Trails (entry 81).

/// Shift `oldPos` (and `oldRot` when `rot`) one slot back: `for (k = len - 1; k > 0; k--) oldPos[k] = oldPos[k - 1]`.
fn shift(r: &mut NpcRecord, len: usize, rot: bool) {
    let (mut xs, mut ys, mut rs) = (r.old_pos_x, r.old_pos_y, r.old_rot);
    for k in (1..len).rev() {
        xs[k] = xs[k - 1];
        ys[k] = ys[k - 1];
        if rot {
            rs[k] = rs[k - 1];
        }
    }
    r.old_pos_x = xs;
    r.old_pos_y = ys;
    r.old_rot = rs;
}

/// `oldPos[k] = position + netOffset` (and `oldRot[k] = rotation` when `rot`). `k >= len` is C#'s
/// IndexOutOfRangeException: an error, so the call runs managed.
fn set_slot(r: &mut NpcRecord, k: usize, rot: bool, len: usize) -> Result<(), i32> {
    if k >= len {
        return Err(NPC_ERR_BAD_STATE);
    }
    let (mut xs, mut ys, mut rs) = (r.old_pos_x, r.old_pos_y, r.old_rot);
    xs[k] = r.position_x + r.net_offset_x;
    ys[k] = r.position_y + r.net_offset_y;
    if rot {
        rs[k] = r.rotation;
    }
    r.old_pos_x = xs;
    r.old_pos_y = ys;
    r.old_rot = rs;
    Ok(())
}

/// `UpdateNPC_UpdateTrails` (pristine NPC.cs 92076).
fn trails(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {}
        (1, Some(_)) => {
            state.phase = 2;
            state.waiting = NPC_CMD_DONE;
            return Ok(done_with(0, 0.0));
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let mode = ctx.input.trailing_mode;
    let r = &mut state.record;
    let len = r.trail_length;
    if len < 0 || len as usize > NPC_TRAIL_SLOTS {
        return Err(NPC_ERR_BAD_STATE);
    }
    let len = len as usize;
    if mode == 0 {
        let mut local = r.local_ai;
        if local[3] <= 0.0 {
            local[3] = 2.0;
            r.local_ai = local;
            shift(r, len, false);
            set_slot(r, 0, false, len)?;
        }
        let mut local = r.local_ai;
        local[3] -= 1.0;
        r.local_ai = local;
    }
    if mode == 1 {
        shift(r, len, false);
        set_slot(r, 0, false, len)?;
    }
    if mode == 2 {
        let ai0 = { r.ai }[0];
        if ai0 as i32 == 4 || ai0 == 5.0 || ai0 == 6.0 {
            shift(r, len, true);
            set_slot(r, 0, true, len)?;
        } else {
            for k in (0..len).rev() {
                set_slot(r, k, true, len)?;
            }
        }
    }
    if mode == 3 {
        shift(r, len, true);
        set_slot(r, 0, true, len)?;
    }
    let mut lights = 0;
    match mode {
        4 => {
            shift(r, len, false);
            lights = len.saturating_sub(1) as i32;
            set_slot(r, 0, false, len)?;
        }
        5 | 6 => {
            shift(r, len, false);
            set_slot(r, 0, false, len)?;
        }
        7 => {
            shift(r, len, true);
            set_slot(r, 0, true, len)?;
        }
        _ => {}
    }
    if lights > 0 {
        // Lighting.AddLight((int)position.X / 16, (int)position.Y / 16, 0.3f, 0f, 0.2f) once per shifted slot.
        let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
        c.ints[0] = P_TRAIL_LIGHT;
        c.ints[1] = lights;
        c.ints[2] = (state.record.position_x as i32) / 16;
        c.ints[3] = (state.record.position_y as i32) / 16;
        state.phase = 1;
        state.waiting = NPC_CMD_PRESENTATION;
        return Ok(c);
    }
    state.phase = 2;
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(0, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trail_npc(len: i32) -> NpcRecord {
        let mut r = NpcRecord { active: 1, position_x: 100.0, position_y: 200.0, net_offset_x: 0.5, rotation: 1.25, trail_length: len, ..NpcRecord::default() };
        let mut xs = r.old_pos_x;
        for (k, x) in xs.iter_mut().enumerate().take(len as usize) {
            *x = k as f32;
        }
        r.old_pos_x = xs;
        r
    }

    fn run(mode: i32, r: NpcRecord) -> (i32, NpcAiState, NpcCommand) {
        let input = NpcAiInput { trailing_mode: mode, ..NpcAiInput::default() };
        super::super::tests::run_entry(NPC_ENTRY_UPDATE_TRAILS, NpcCommand::default(), r, input)
    }

    #[test]
    fn mode1_shifts_and_writes_position_plus_net_offset() {
        let (status, state, command) = run(1, trail_npc(10));
        assert_eq!(status, 0);
        assert_eq!({ command.kind }, NPC_CMD_DONE);
        let xs = state.record.old_pos_x;
        assert_eq!(xs[0], 100.5);
        assert_eq!(&xs[1..10], &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        assert_eq!(xs[10], 0.0, "slots past oldPos.Length are untouched");
    }

    #[test]
    fn mode0_only_every_other_tick_and_counts_local_ai3_down() {
        let (_, state, _) = run(0, trail_npc(10));
        assert_eq!({ state.record.local_ai }[3], 1.0);
        assert_eq!({ state.record.old_pos_x }[0], 100.5);
        let mut r = trail_npc(10);
        r.local_ai = [0.0, 0.0, 0.0, 1.0];
        let (_, state, _) = run(0, r);
        assert_eq!({ state.record.local_ai }[3], 0.0);
        assert_eq!({ state.record.old_pos_x }[0], 0.0, "no shift while localAI[3] > 0");
    }

    #[test]
    fn mode2_fills_every_slot_unless_charging() {
        let (_, state, _) = run(2, trail_npc(5));
        assert!({ state.record.old_pos_x }[..5].iter().all(|&x| x == 100.5));
        assert!({ state.record.old_rot }[..5].iter().all(|&x| x == 1.25));
        let mut r = trail_npc(5);
        r.ai = [4.0, 0.0, 0.0, 0.0];
        let (_, state, _) = run(2, r);
        assert_eq!(&{ state.record.old_pos_x }[..5], &[100.5, 0.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn mode4_yields_the_lights_then_finishes() {
        let (status, state, command) = run(4, trail_npc(10));
        assert_eq!(status, 0);
        assert_eq!(({ command.kind }, { command.ints }[0], { command.ints }[1]), (NPC_CMD_PRESENTATION, P_TRAIL_LIGHT, 9));
        assert_eq!(({ command.ints }[2], { command.ints }[3]), (6, 12));
        let (ps, ns) = (vec![NpcPlayer::default(); PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS]);
        let host = NpcHostResult { rng: state.rng, ..NpcHostResult::default() };
        let (mut out, mut c) = (NpcAiState::default(), NpcCommand::default());
        assert_eq!(trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut out, &mut c), 0);
        assert_eq!({ c.kind }, NPC_CMD_DONE);
    }

    #[test]
    fn long_trails_and_no_mode_are_handled() {
        let (status, state, _) = run(7, trail_npc(60));
        assert_eq!(status, 0);
        assert_eq!({ state.record.old_pos_x }[59], 58.0);
        let (status, state, _) = run(-1, trail_npc(10));
        assert_eq!(status, 0);
        assert_eq!({ state.record.old_pos_x }[0], 0.0);
        let (status, _, _) = run(1, trail_npc(65));
        assert_eq!(status, NPC_ERR_BAD_STATE);
    }

    // CheckActive -----------------------------------------------------------------------------------------------------

    fn ca_input(net_mode: i32) -> NpcAiInput {
        NpcAiInput { net_mode, s_width: 1920, s_height: 1080, active_range_x: 4032, active_range_y: 2268, ..NpcAiInput::default() }
    }

    fn ca_npc() -> NpcRecord {
        NpcRecord { active: 1, who_am_i: 3, npc_type: 1, position_x: 1000.0, position_y: 1000.0, width: 20, height: 20, life_max: 10, life: 10, npc_slots: 1.0, release_owner: 255, time_left: 1, ..NpcRecord::default() }
    }

    /// Run CheckActive against `players`, answering every command with `answer(command)` (int, float, bool).
    fn ca_run(record: NpcRecord, input: NpcAiInput, players: &[NpcPlayer], answer: impl Fn(&NpcCommand) -> (i32, f32, u8)) -> (NpcAiState, Vec<NpcCommand>) {
        let mut ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        ps[..players.len()].copy_from_slice(players);
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let args = NpcCommand { kind: NPC_ENTRY_CHECK_ACTIVE as u16, ..NpcCommand::default() };
        let rng = NpcRng::default();
        let (mut state, mut c) = (NpcAiState::default(), NpcCommand::default());
        assert_eq!(trs_npc_update_start(&args, &record, &input, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut c), 0);
        let mut seen = vec![c];
        while { c.kind } != NPC_CMD_DONE {
            let (iv, fv, bv) = answer(&c);
            let host = NpcHostResult { int_value: iv, float_value: fv, bool_value: bv, rng: state.rng, ..NpcHostResult::default() };
            let mut next = NpcAiState::default();
            assert_eq!(trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut c), 0);
            state = next;
            seen.push(c);
        }
        (state, seen)
    }

    fn ids(seen: &[NpcCommand]) -> Vec<(u16, i32)> {
        seen.iter().map(|c| ({ c.kind }, { c.ints }[0])).collect()
    }

    fn facts(c: &NpcCommand) -> (i32, f32, u8) {
        if { c.ints }[0] == S_FACTS { (750, 0.65, 0) } else { (0, 0.0, 0) }
    }

    #[test]
    fn check_active_skips_inactive_and_town_npcs() {
        let (_, seen) = ca_run(NpcRecord { active: 0, ..ca_npc() }, ca_input(0), &[], facts);
        assert_eq!(ids(&seen), vec![(NPC_CMD_DONE, 0)]);
        let (state, seen) = ca_run(NpcRecord { town_npc: 1, ..ca_npc() }, ca_input(0), &[], facts);
        assert_eq!(ids(&seen), vec![(NPC_CMD_SERVICE, S_FACTS), (NPC_CMD_DONE, 0)]);
        assert_eq!({ state.record.active }, 1);
        assert!(doesnt_despawn_to_inactivity(139, FACT_FOUND_134) && !doesnt_despawn_to_inactivity(139, 0));
        assert!(doesnt_despawn_to_inactivity(560, FACT_FOUND_548) && doesnt_despawn_to_inactivity(564, 0));
    }

    #[test]
    fn check_active_near_player_counts_slots_and_refreshes_time_left() {
        let p = NpcPlayer { active: 1, position_x: 1100.0, position_y: 1000.0, width: 20, height: 42, ..NpcPlayer::default() };
        let (state, seen) = ca_run(ca_npc(), ca_input(0), &[NpcPlayer::default(), p], facts);
        assert_eq!(ids(&seen), vec![(NPC_CMD_SERVICE, S_FACTS), (NPC_CMD_SERVICE, S_NEARBY_NPCS), (NPC_CMD_DONE, 0)]);
        assert_eq!(({ seen[1].ints }[1], { seen[1].floats }[0]), (1, 1.0));
        assert_eq!(({ state.record.time_left }, { state.record.active }), (749, 1));
    }

    #[test]
    fn check_active_despawns_alone_and_walks_worm_segments_on_a_server() {
        let (state, seen) = ca_run(ca_npc(), ca_input(0), &[], facts);
        assert_eq!(ids(&seen), vec![(NPC_CMD_SERVICE, S_FACTS), (NPC_CMD_SERVICE, S_NO_SPAWN_CYCLE), (NPC_CMD_DONE, 0)]);
        assert_eq!(({ state.record.active }, { state.record.time_left }, { state.record.life }), (0, 0, 10));
        let worm = NpcRecord { ai_style: 6, ai: [5.0, 0.0, 0.0, 0.0], extra_value: 3, ..ca_npc() };
        // Segment 5 points at 6, 6 at 3 (the head): the walk stops at whoAmI.
        let (state, seen) = ca_run(worm, ca_input(2), &[], |c| match ({ c.ints }[0], { c.ints }[1]) {
            (S_FACTS, _) => (750, 0.65, 0),
            (S_WORM_SEGMENT, 5) => (6, 0.0, 1),
            (S_WORM_SEGMENT, 6) => (3, 0.0, 1),
            _ => (0, 0.0, 0),
        });
        assert_eq!(
            ids(&seen),
            vec![
                (NPC_CMD_SERVICE, S_FACTS),
                (NPC_CMD_SERVICE, S_NO_SPAWN_CYCLE),
                (NPC_CMD_NET_SEND, 23),
                (NPC_CMD_SERVICE, S_CACHE_ENEMY),
                (NPC_CMD_SERVICE, S_WORM_SEGMENT),
                (NPC_CMD_NET_SEND, 23),
                (NPC_CMD_SERVICE, S_WORM_SEGMENT),
                (NPC_CMD_NET_SEND, 23),
                (NPC_CMD_DONE, 0),
            ]
        );
        assert_eq!(({ seen[2].ints }[3], { seen[5].ints }[3], { seen[7].ints }[3]), (3, 5, 6));
        assert_eq!(({ state.record.active }, { state.record.life }), (0, 0));
    }

    #[test]
    fn check_active_668_counts_slots_but_never_despawns() {
        let p = NpcPlayer { active: 1, position_x: 1000.0, position_y: 1000.0, width: 20, height: 42, ..NpcPlayer::default() };
        let (state, seen) = ca_run(NpcRecord { npc_type: 668, ..ca_npc() }, ca_input(0), &[p], facts);
        assert_eq!(ids(&seen), vec![(NPC_CMD_SERVICE, S_FACTS), (NPC_CMD_SERVICE, S_NEARBY_NPCS), (NPC_CMD_DONE, 0)]);
        assert_eq!(({ state.record.time_left }, { state.record.active }), (1, 1));
    }
}
