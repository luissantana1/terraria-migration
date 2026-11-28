//! ABI 30 unit 5 `despawn`: despawn (CheckActive) and trails. **Partly ported**: entry 81 (trails, N30-006) is
//! native and admitted; entry 80 (CheckActive) is a stub for the unit porter.
//!
//! Entries (npc/update.rs):
//! * entry 80 `CheckActive()`
//! * entry 81 `UpdateNPC_UpdateTrails()` (ported, admitted)
//!
//! Source: pristine NPC.cs 78849-78962 CheckActive, 78963-78986 CheckActive_WormSegments, 78738-78848
//! DoesntDespawnToInactivity(AndCountsNPCSlots); 92076-92174 UpdateNPC_UpdateTrails (ported here).
//!
//! Ids: presentation and service `npc_unit_id(5, 0..=999)` = 155000..=155999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit5Despawn.cs` (`PresentationUnit5` / `ServiceUnit5`).
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 155000 | presentation | trails mode 4: `Lighting.AddLight(i2, i3, 0.3f, 0f, 0.2f)` i1 times (pristine calls it once per shifted slot) |
//!
//! Trails: one phase, no draws. `NPCID.Sets.TrailingMode[type]` comes in `input.trailing_mode` and `oldPos.Length`
//! in `record.trail_length` (at most [`NPC_TRAIL_SLOTS`]; a longer one is an error, so the call runs managed).

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = false;

pub const P_TRAIL_LIGHT: i32 = npc_unit_id(NPC_UNIT_DESPAWN, 0);

/// Per-entry admission: trails are done; CheckActive is not.
pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == NPC_ENTRY_UPDATE_TRAILS
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        NPC_ENTRY_UPDATE_TRAILS => trails(state, host, ctx),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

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
}
