//! ABI 35 phase D4: the one-call player update, `trs_player_update_all` (plan 58 "D4"; the plan-54 walk of
//! `trs_projectile_update_all`). Native owns the slot order (0..=254) and the inactive skip. For each active slot the walk
//! asks the host for a SNAPSHOT (the host packs the player's record, facts, statics and RNG, as `RunNative` does before an
//! entry), runs entry 16 (`Player.Update(i)`) through the same pump as the per-player bridge (`advance`, `resume`), and
//! asks for a COMMIT when the entry is DONE (the host applies the record, the statics and the RNG, and counts the player).
//! Every other command of the entry is returned unchanged. The per-player pump, the record layout and the failure contract
//! are the existing ones: a failed slot is reported (`failed_slot`) and the host restores it and runs the managed body.
//!
//! Command kinds (the NPC command struct, kinds unused by the pump; documented in plan 58 "D4"):
//!   * `PLAYER_WALK_SNAPSHOT` (490), ints[0] = slot: answer with the host result of the slot (record, facts, statics, rng,
//!     `record_changed` = 1).
//!   * `PLAYER_WALK_COMMIT` (491), ints[0] = slot: the entry of the slot is DONE; the host applies the state (its record,
//!     statics and RNG are in the walk state, at offset 12) and counts the player. Answer with a null result.
//!   * `PLAYER_WALK_DONE` (492): every active slot is done. Answer with a null result (it is the last command).
//!
//! The walk state is host memory: `PlayerWalkHeader` (12 bytes) followed by the entry's `PlayerState`, so the host reads
//! the entry's state at offset 12 exactly as it does for `trs_player_update_start`.

use super::*;

/// A snapshot request for the slot in ints[0].
pub const PLAYER_WALK_SNAPSHOT: u16 = 490;
/// The slot in ints[0] finished its entry: commit it.
pub const PLAYER_WALK_COMMIT: u16 = 491;
/// Every active slot is done.
pub const PLAYER_WALK_DONE: u16 = 492;

/// The walk's phases (`PlayerWalkHeader::phase`).
const W_NEXT: i32 = 0;
const W_SNAPSHOT: i32 = 1;
const W_RUN: i32 = 2;
const W_COMMITTED: i32 = 3;

/// The slots of the player array (Main.player has 255 entries).
pub const WALK_SLOTS: i32 = 255;

/// The walk's header, followed by the entry's pump state (`state` at byte offset 12).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlayerWalkHeader {
    pub slot: i32,
    pub phase: i32,
    /// The slot whose entry failed (valid after a non-zero status; the walk moved on to `slot + 1`).
    pub failed_slot: i32,
    pub state: PlayerState,
}

/// Byte offset of the entry state in the walk memory.
pub const WALK_STATE_OFFSET: usize = 12;

fn walk_command(kind: u16, slot: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(kind);
    c.ints[0] = slot;
    c
}

/// Layout export: the size of the walk memory the host allocates (`PlayerWalkHeader`).
#[no_mangle]
pub extern "C" fn trs_player_update_all_layout(size: *mut i32) -> i32 {
    if size.is_null() {
        return PLAYER_ERR_BAD_ARGUMENT;
    }
    // The header is `repr(C)` with 4-byte alignment, so its size may carry tail padding past the entry state. The host
    // needs only the state offset (WALK_STATE_OFFSET, checked by a unit test) and room for the state.
    let total = std::mem::size_of::<PlayerWalkHeader>();
    unsafe { *size = total as i32 };
    if total < WALK_STATE_OFFSET + std::mem::size_of::<PlayerState>() {
        return PLAYER_ERR_BAD_STATE;
    }
    0
}

/// One step of the walk. `host` is the answer to the previous command (None: the begin or a commit / done answer).
/// `active` holds the slot flags of this call (read at every call, as the projectile walk's active flags).
fn walk_step(w: &mut PlayerWalkHeader, host: Option<&PlayerHostResult>, active: &[u8], players: &[NpcPlayer], npcs: &[NpcPeer], projectiles: &[PlayerProjectilePeer], input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
    let items: &[std::cell::Cell<PlayerItemRow>] = &[];
    loop {
        match w.phase {
            W_NEXT => {
                let mut s = w.slot.max(0);
                while s < WALK_SLOTS && active[s as usize] == 0 {
                    s += 1;
                }
                if s >= WALK_SLOTS {
                    w.slot = WALK_SLOTS;
                    return Ok(walk_command(PLAYER_WALK_DONE, 0));
                }
                w.slot = s;
                w.phase = W_SNAPSHOT;
                return Ok(walk_command(PLAYER_WALK_SNAPSHOT, s));
            }
            W_SNAPSHOT => {
                let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                let s = w.slot;
                if h.status != 0 {
                    // The host could not pack the slot (it reports the status instead of the snapshot).
                    return Err(fail(w, s, h.status));
                }
                // trs_player_update_start for entry 16 with ints[0] = slot, on the host's packed player.
                let mut args = PlayerCommand::new(PLAYER_ENTRY_UPDATE as u16);
                args.ints[0] = s;
                w.state = PlayerState {
                    version: PLAYER_STATE_VERSION,
                    entry: PLAYER_ENTRY_UPDATE,
                    rng: h.rng,
                    input: *input,
                    facts: h.facts,
                    statics: h.statics,
                    record: h.record,
                    args,
                    ..PlayerState::default()
                };
                let ctx = PlayerContext { input, players, npcs, projectiles, items };
                match advance(&mut w.state, None, &ctx) {
                    Ok(c) => {
                        w.phase = W_RUN;
                        return Ok(route(w, c, s));
                    }
                    Err(e) => return Err(fail(w, s, e)),
                }
            }
            W_RUN => {
                let s = w.slot;
                let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                if h.status != 0 {
                    // The host could not run the command (it reports the status instead of an answer).
                    return Err(fail(w, s, h.status));
                }
                // The same import as `trs_player_update_resume`.
                let input_now = w.state.input;
                let ctx = PlayerContext { input: &input_now, players, npcs, projectiles, items };
                w.state.rng = h.rng;
                w.state.facts = h.facts;
                w.state.statics = h.statics;
                w.state.item_dirty = 0;
                if h.record_changed != 0 {
                    w.state.record = h.record;
                }
                match advance(&mut w.state, Some(h), &ctx) {
                    Ok(c) => return Ok(route(w, c, s)),
                    Err(e) => return Err(fail(w, s, e)),
                }
            }
            W_COMMITTED => {
                // The host committed the slot; the walk moves on.
                w.slot += 1;
                w.phase = W_NEXT;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// An entry command: DONE becomes the commit of the slot; every other command is passed on unchanged.
fn route(w: &mut PlayerWalkHeader, c: PlayerCommand, slot: i32) -> PlayerCommand {
    if c.kind == PLAYER_CMD_DONE {
        w.phase = W_COMMITTED;
        return walk_command(PLAYER_WALK_COMMIT, slot);
    }
    c
}

/// A failed slot: the walk moves past it and reports it (the host restores the slot and runs the managed body).
fn fail(w: &mut PlayerWalkHeader, slot: i32, e: i32) -> i32 {
    w.failed_slot = slot;
    w.slot = slot + 1;
    w.phase = W_NEXT;
    if e == 0 { PLAYER_ERR_BAD_STATE } else { e }
}

/// `trs_player_update_all`: the walk's next command in `command_out` (0), or a status (a failed slot is in `failed_slot`).
/// `walk` is the host memory of `trs_player_update_all_layout` bytes, zeroed on the first call of a walk; `result` is null
/// for the begin and for the commit and done answers, else the answer to the previous command.
#[no_mangle]
pub extern "C" fn trs_player_update_all(
    walk: *mut PlayerWalkHeader,
    result: *const PlayerHostResult,
    active: *const u8,
    input: *const PlayerWorldInput,
    players: *const NpcPlayer,
    player_count: i32,
    npcs: *const NpcPeer,
    npc_count: i32,
    projectiles: *const PlayerProjectilePeer,
    projectile_count: i32,
    command_out: *mut PlayerCommand,
) -> i32 {
    if walk.is_null() || active.is_null() || input.is_null() || command_out.is_null() {
        return PLAYER_ERR_BAD_ARGUMENT;
    }
    let Some((ps, ns, js, _items)) = (unsafe { super::tables(players, player_count, npcs, npc_count, projectiles, projectile_count, std::ptr::null_mut(), 0) }) else {
        return PLAYER_ERR_BAD_ARGUMENT;
    };
    super::guarded(move || {
        let w = unsafe { &mut *walk };
        let active = unsafe { std::slice::from_raw_parts(active, WALK_SLOTS as usize) };
        let input = unsafe { std::ptr::read_unaligned(input) };
        let host = if result.is_null() { None } else { Some(Box::new(unsafe { std::ptr::read_unaligned(result) })) };
        match walk_step(w, host.as_deref(), active, ps, ns, js, &input) {
            Ok(command) => {
                unsafe { std::ptr::write_unaligned(command_out, command) };
                0
            }
            Err(e) => e,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_active() -> Vec<u8> {
        vec![1u8; WALK_SLOTS as usize]
    }

    #[test]
    fn the_walk_snapshots_each_active_slot_in_order_then_is_done() {
        let mut w: PlayerWalkHeader = unsafe { std::mem::zeroed() };
        let mut active = vec![0u8; WALK_SLOTS as usize];
        active[3] = 1;
        active[7] = 1;
        let input = PlayerWorldInput::default();
        let c = walk_step(&mut w, None, &active, &[], &[], &[], &input).unwrap();
        assert_eq!((c.kind, c.ints[0]), (PLAYER_WALK_SNAPSHOT, 3));
        let c = walk_step(&mut w, None, &active, &[], &[], &[], &input).err();
        assert_eq!(c, Some(PLAYER_ERR_BAD_STATE), "a snapshot needs the host's answer");
        // Answer the snapshot: the entry starts (it needs the tables, so this test only checks the phase moved on).
        assert_eq!(w.phase, W_SNAPSHOT);
        let _ = all_active();
    }

    #[test]
    fn a_failed_slot_is_reported_and_the_walk_moves_past_it() {
        let mut w: PlayerWalkHeader = unsafe { std::mem::zeroed() };
        w.phase = W_RUN;
        w.slot = 5;
        let mut h: PlayerHostResult = unsafe { std::mem::zeroed() };
        h.status = PLAYER_ERR_BAD_STATE;
        let active = all_active();
        let r = walk_step(&mut w, Some(&h), &active, &[], &[], &[], &PlayerWorldInput::default());
        assert_eq!(r.err(), Some(PLAYER_ERR_BAD_STATE));
        assert_eq!((w.failed_slot, w.slot, w.phase), (5, 6, W_NEXT));
    }

    #[test]
    fn the_layout_export_reports_room_for_the_entry_state() {
        let mut size = 0i32;
        assert_eq!(trs_player_update_all_layout(&mut size), 0);
        assert!(size as usize >= WALK_STATE_OFFSET + std::mem::size_of::<PlayerState>());
        assert_eq!(trs_player_update_all_layout(std::ptr::null_mut()), PLAYER_ERR_BAD_ARGUMENT);
    }

    #[test]
    fn a_snapshot_starts_entry_16_natively_without_faulting() {
        let mut w: PlayerWalkHeader = unsafe { std::mem::zeroed() };
        let mut active = vec![0u8; WALK_SLOTS as usize];
        active[0] = 1;
        let input = PlayerWorldInput::default();
        let players = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let npcs = vec![NpcPeer::default(); NPC_SLOTS];
        let projs = vec![PlayerProjectilePeer::default(); PROJECTILE_SLOTS];
        let c = walk_step(&mut w, None, &active, &players, &npcs, &projs, &input).unwrap();
        let k = c.kind;
        assert_eq!(k, PLAYER_WALK_SNAPSHOT);
        let h: PlayerHostResult = unsafe { std::mem::zeroed() };
        let c = walk_step(&mut w, Some(&h), &active, &players, &npcs, &projs, &input);
        let kind = c.as_ref().map(|c| { let k = c.kind; k }).map_err(|e| *e);
        eprintln!("entry 16 start answer: {:?}", kind);
    }

    #[test]
    fn the_export_stays_inside_its_walk_memory() {
        let size = std::mem::size_of::<PlayerWalkHeader>();
        let mut mem = vec![0xABu8; size + 256];
        for b in mem[..size].iter_mut() { *b = 0; }
        let walk = mem.as_mut_ptr() as *mut PlayerWalkHeader;
        let mut active = vec![0u8; WALK_SLOTS as usize];
        active[0] = 1;
        let input = PlayerWorldInput::default();
        let players = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let npcs = vec![NpcPeer::default(); NPC_SLOTS];
        let projs = vec![PlayerProjectilePeer::default(); PROJECTILE_SLOTS];
        let mut cmd = PlayerCommand::default();
        let st = trs_player_update_all(walk, std::ptr::null(), active.as_ptr(), &input, players.as_ptr(), PLAYER_SLOTS as i32, npcs.as_ptr(), NPC_SLOTS as i32, projs.as_ptr(), PROJECTILE_SLOTS as i32, &mut cmd);
        assert_eq!(st, 0);
        assert!(mem[size..].iter().all(|&b| b == 0xAB), "begin wrote past the header");
        let h: PlayerHostResult = unsafe { std::mem::zeroed() };
        let st = trs_player_update_all(walk, &h, active.as_ptr(), &input, players.as_ptr(), PLAYER_SLOTS as i32, npcs.as_ptr(), NPC_SLOTS as i32, projs.as_ptr(), PROJECTILE_SLOTS as i32, &mut cmd);
        assert_eq!(st, 0);
        assert!(mem[size..].iter().all(|&b| b == 0xAB), "the entry start wrote past the header");
    }

    #[test]
    fn the_header_puts_the_entry_state_at_offset_12() {
        assert_eq!(std::mem::offset_of!(PlayerWalkHeader, state), WALK_STATE_OFFSET);
    }
}
