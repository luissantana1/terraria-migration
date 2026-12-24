//! ABI 31 (plans/56-npc-module-roadmap.md, N31-002): the one-call NPC update, `trs_npc_update_all`. The NPC twin of
//! the projectile walk (plans/54-projectile-one-call-update.md): one native entry point per tick drives
//! `Main.UpdateWorld_NPCs`'s `for (k = 0; k < 200; k++) npc[k].UpdateNPC(k)` as a resumable command loop.
//!
//! * **Native owns** the 0..199 slot order, the inactive skip (pristine `UpdateNPC` sets `whoAmI = i` and returns for
//!   an inactive NPC: the host writes `whoAmI` for the skipped slots, nothing else happens), each active slot's entry
//!   16 run (the update pump of npc/update.rs, unchanged) and when a slot is committed.
//! * **Sync points.** begin: the active flags of all 200 slots. [`NPC_CMD_WALK_SNAPSHOT`]: the slot's record, input and
//!   `Main.rand`, packed immediately before its update (so writes by earlier slots are seen). Every command of the
//!   slot's pump: exactly the per-NPC loop's contract (Main.rand and the staged record applied before the command,
//!   repacked after it). [`NPC_CMD_WALK_COMMIT`]: the finished record and stream, then the host refreshes the active
//!   flags of the later slots (an NPC spawned into a later slot is updated this tick, as in pristine).
//! * **Fallback.** A native error in a slot yields [`NPC_CMD_WALK_FALLBACK`]; the host restores the NPC and
//!   `Main.rand` to the snapshot and runs the managed body. A host-side failure (a command it cannot run, an exception)
//!   is handled by the host the same way, and it answers with `walk_abandon` = 1. Either way the walk moves on.
//! * **Folded** (step 11f, update/nested.rs). A CALL whose entry needs nothing from the host is answered here; the others
//!   (AI, FindFrame, CheckActive, and any entry that wants a service, a sound, a strike) go through the host as before.
//!
//! `state` lives in host memory and is updated in place; on an error status neither the state nor the command is
//! written. `host == null` begins a walk; every later call answers the previous command.

use super::update::{nested, NPC_ENTRY_UPDATE_NPC, NPC_UPDATE_STATE_VERSION};
use super::*;

pub const NPC_WALK_STATE_VERSION: u32 = 3;

pub const WALK_SEEK: u32 = 0;
pub const WALK_SNAPSHOT: u32 = 1;
pub const WALK_RUN: u32 = 2;
pub const WALK_COMMIT: u32 = 3;
pub const WALK_FALLBACK: u32 = 4;
pub const WALK_DONE: u32 = 5;

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcUpdateAllState {
    pub version: u32,
    /// The slot being updated (-1 before the first).
    pub slot: i32,
    /// `WALK_*`: what the walk waits for.
    pub phase: u32,
    pub complete: u32,
    pub snapshots: u32,
    pub commits: u32,
    pub fallbacks: u32,
    /// Inactive slots skipped by the seek.
    pub skipped: u32,
    /// The last native status that caused a fallback.
    pub last_error: i32,
    /// The slot's update pump (entry 16).
    pub inner: NpcAiState,
}

fn walk_command(kind: u16, slot: i32, value: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = slot;
    c.ints[1] = value;
    c
}

fn seek(w: &mut NpcUpdateAllState, active: &[u8]) -> NpcCommand {
    let mut s = w.slot + 1;
    while (s as usize) < active.len() {
        if active[s as usize] != 0 {
            w.slot = s;
            w.phase = WALK_SNAPSHOT;
            w.snapshots += 1;
            return walk_command(NPC_CMD_WALK_SNAPSHOT, s, 0);
        }
        w.skipped += 1;
        s += 1;
    }
    w.slot = active.len() as i32;
    w.phase = WALK_DONE;
    w.complete = 1;
    NpcCommand::new(NPC_CMD_DONE)
}

/// Step 11f: advance the slot's pump, answering here every CALL that needs nothing from the host (update/nested.rs), until a
/// command only the host can run, DONE or an error. `fresh` is the input the host would build now; `peers_stale` says that the
/// host's NPC table is out of date (it is repacked when an entry on the host side needs it).
fn run_inner(w: &mut NpcUpdateAllState, host: Option<&NpcHostResult>, fresh: &NpcAiInput, ps: &[NpcPlayer], ns: &[NpcPeer], peers_stale: bool) -> Result<NpcCommand, i32> {
    let input = w.inner.input;
    let ctx = NpcContext { input: &input, players: ps, npcs: ns };
    let nested_ctx = NpcContext { input: fresh, players: ps, npcs: if peers_stale { &[] } else { ns } };
    let mut command = super::update::advance_entry(&mut w.inner, host, &ctx)?;
    while command.kind == NPC_CMD_CALL && nested::enabled() {
        let Some(value) = nested::answer(&command, &mut w.inner.record, &mut w.inner.rng, fresh, &nested_ctx) else { break };
        command = super::update::advance_entry(&mut w.inner, Some(&nested::host_result(value)), &ctx)?;
    }
    Ok(command)
}

/// The slot's pump produced `result`: pass a host command on, turn DONE into a commit and an error into a fallback.
fn after_inner(w: &mut NpcUpdateAllState, result: Result<NpcCommand, i32>) -> NpcCommand {
    match result {
        Ok(c) if c.kind == NPC_CMD_DONE => {
            w.phase = WALK_COMMIT;
            w.commits += 1;
            walk_command(NPC_CMD_WALK_COMMIT, w.slot, 0)
        }
        Ok(c) => {
            w.phase = WALK_RUN;
            c
        }
        Err(e) => {
            w.phase = WALK_FALLBACK;
            w.fallbacks += 1;
            w.last_error = e;
            walk_command(NPC_CMD_WALK_FALLBACK, w.slot, e)
        }
    }
}

fn step(w: &mut NpcUpdateAllState, host: Option<&NpcHostResult>, active: &[u8], input: Option<&NpcAiInput>, ps: &[NpcPlayer], ns: &[NpcPeer]) -> Result<NpcCommand, i32> {
    let Some(h) = host else {
        *w = NpcUpdateAllState { version: NPC_WALK_STATE_VERSION, slot: -1, phase: WALK_SEEK, ..NpcUpdateAllState::default() };
        return Ok(seek(w, active));
    };
    if w.version != NPC_WALK_STATE_VERSION {
        return Err(NPC_ERR_BAD_STATE);
    }
    match w.phase {
        WALK_SNAPSHOT => {
            let input = *input.ok_or(NPC_ERR_BAD_ARGUMENT)?;
            let mut args = NpcCommand::new(NPC_ENTRY_UPDATE_NPC as u16);
            args.ints[0] = w.slot;
            w.inner = NpcAiState {
                version: NPC_UPDATE_STATE_VERSION,
                ai_style: h.record.ai_style,
                rng: h.rng,
                input,
                record: h.record,
                args,
                ..NpcAiState::default()
            };
            let result = run_inner(w, None, &input, ps, ns, h.reserved != 0);
            Ok(after_inner(w, result))
        }
        WALK_RUN => {
            if h.walk_abandon != 0 {
                w.fallbacks += 1;
                return Ok(seek(w, active));
            }
            if w.inner.waiting == NPC_CMD_DONE {
                return Err(NPC_ERR_BAD_STATE);
            }
            w.inner.rng = h.rng;
            if h.record_changed != 0 {
                w.inner.record = h.record;
            }
            let own = w.inner.input;
            let result = run_inner(w, Some(h), input.unwrap_or(&own), ps, ns, h.reserved != 0);
            Ok(after_inner(w, result))
        }
        WALK_COMMIT | WALK_FALLBACK => Ok(seek(w, active)),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// One step of the walk. `active` = the 200 active flags (refreshed by the host after every commit / fallback);
/// `input` = the slot's input as the host would build it now (the slot's pump keeps the snapshot's; the entries answered here,
/// update/nested.rs, use this one). Returns 0 or an `NPC_ERR_*` code; the
/// command is DONE (kind 0) with `state.complete` = 1 when every slot is done.
#[no_mangle]
pub extern "C" fn trs_npc_update_all(
    state: *mut NpcUpdateAllState,
    host: *const NpcHostResult,
    active: *const u8,
    count: i32,
    input: *const NpcAiInput,
    players: *const NpcPlayer,
    player_count: i32,
    npcs: *const NpcPeer,
    npc_count: i32,
    command_out: *mut NpcCommand,
) -> i32 {
    if state.is_null() || command_out.is_null() || active.is_null() || count != NPC_SLOTS as i32 || crate::ffi_slice::is_bad(active, count) {
        return NPC_ERR_BAD_ARGUMENT;
    }
    let Some((ps, ns)) = (unsafe { tables(players, player_count, npcs, npc_count) }) else {
        return NPC_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let mut w = unsafe { std::ptr::read_unaligned(state) };
        let host = if host.is_null() { None } else { Some(unsafe { std::ptr::read_unaligned(host) }) };
        let input = if input.is_null() { None } else { Some(unsafe { std::ptr::read_unaligned(input) }) };
        let active = unsafe { crate::ffi_slice::slice(active, NPC_SLOTS) };
        match step(&mut w, host.as_ref(), active, input.as_ref(), ps, ns) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state, w);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables_empty() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        (vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn call(w: &mut NpcUpdateAllState, host: Option<&NpcHostResult>, active: &[u8], input: &NpcAiInput) -> (i32, NpcCommand) {
        let (ps, ns) = tables_empty();
        let mut c = NpcCommand::default();
        let h = host.map_or(std::ptr::null(), |h| h as *const _);
        let status = trs_npc_update_all(w, h, active.as_ptr(), NPC_SLOTS as i32, input, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut c);
        (status, c)
    }

    #[test]
    fn walk_snapshots_active_slots_in_order_and_commits_each() {
        let mut active = vec![0u8; NPC_SLOTS];
        active[3] = 1;
        active[150] = 1;
        let input = NpcAiInput { max_tiles_x: 100, max_tiles_y: 100, ..NpcAiInput::default() };
        let mut w = NpcUpdateAllState::default();
        let (s, c) = call(&mut w, None, &active, &input);
        assert_eq!((s, { c.kind }, { c.ints }[0]), (0, NPC_CMD_WALK_SNAPSHOT, 3));
        // An inactive record: entry 16 finishes at once (whoAmI = i), so the walk commits.
        let host = NpcHostResult { record: NpcRecord::default(), record_changed: 1, ..NpcHostResult::default() };
        let (s, c) = call(&mut w, Some(&host), &active, &input);
        assert_eq!((s, { c.kind }, { c.ints }[0]), (0, NPC_CMD_WALK_COMMIT, 3));
        assert_eq!({ w.inner.record.who_am_i }, 3);
        // A slot activated meanwhile (a spawn into slot 7) is updated this tick.
        active[7] = 1;
        let (s, c) = call(&mut w, Some(&host), &active, &input);
        assert_eq!((s, { c.kind }, { c.ints }[0]), (0, NPC_CMD_WALK_SNAPSHOT, 7));
        let _ = call(&mut w, Some(&host), &active, &input);
        let (_, c) = call(&mut w, Some(&host), &active, &input);
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_WALK_SNAPSHOT, 150));
        let _ = call(&mut w, Some(&host), &active, &input);
        let (s, c) = call(&mut w, Some(&host), &active, &input);
        assert_eq!((s, { c.kind }, { w.complete }, { w.commits }, { w.snapshots }), (0, NPC_CMD_DONE, 1, 3, 3));
        assert_eq!({ w.skipped }, 197);
        // A finished walk refuses more answers.
        assert_eq!(call(&mut w, Some(&host), &active, &input).0, NPC_ERR_BAD_STATE);
    }

    #[test]
    fn abandon_moves_on_and_bad_arguments_leave_the_state_alone() {
        let mut active = vec![0u8; NPC_SLOTS];
        active[0] = 1;
        active[1] = 1;
        let input = NpcAiInput::default();
        let mut w = NpcUpdateAllState::default();
        let _ = call(&mut w, None, &active, &input);
        // Pretend slot 0 is mid-run and the host abandons it.
        w.phase = WALK_RUN;
        let host = NpcHostResult { walk_abandon: 1, ..NpcHostResult::default() };
        let (s, c) = call(&mut w, Some(&host), &active, &input);
        assert_eq!((s, { c.kind }, { c.ints }[0], { w.fallbacks }), (0, NPC_CMD_WALK_SNAPSHOT, 1, 1));
        let before = w;
        let (ps, ns) = tables_empty();
        let mut c = NpcCommand::default();
        assert_eq!(trs_npc_update_all(&mut w, &host, active.as_ptr(), 199, &input, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut c), NPC_ERR_BAD_ARGUMENT);
        assert_eq!(w, before);
    }
}
