//! Plan 72 10b-8: the nested sub-entry driver. A body unit (the `Update` segments) runs a hooked entry's own steps inside the
//! same native call, instead of yielding a CALL to the managed wrapper, which started a second pump for the same entry (native
//! -> C# wrapper -> native). The nested entry's CALLs, services and presentations still go to the host in order, as the same
//! pump's commands.
//!
//! How: [`begin`] saves the body's working state (`args`, `scratch`, `scratch_f`, `extra`, `locals`, `locals_f`, the phase to
//! resume at, the CALL the old path made) and a snapshot of the record and `Main.rand` in a frame, marks the state nested
//! (`state.entry` high 16 bits = the frame's nonce; the C# side never reads `entry`), clears the working arrays, loads the nested
//! entry's args and runs its first step. While the mark is set, `dispatch` hands every step to the nested entry
//! ([`intercept`]); the nested entry's DONE restores the body's working state, sets the phase to the resume phase and runs the body
//! at once with a blank host answer, exactly as the answer of the old CALL (a void CALL) resumed it.
//!
//! Failure: a native error of the nested entry (not of the host) restores the record and `Main.rand` from the snapshot and the
//! body's working state, and yields the old CALL (`fallback`) at the resume phase: the host then runs the wrapper, which is
//! the old path (it starts the entry natively again, or runs the managed body). So the result equals the old path's. The record
//! the host applies before that command is the restored one.
//!
//! The frames live in a thread-local table keyed by the nonce (a state is copied by value at every step, so its address is no
//! key; a pump the host starts for the same player while this one is yielded has no nonce and is never taken over). A pump that
//! aborts while nested leaves its frame behind; the table keeps at most [`MAX_FRAMES`] and drops the oldest.
//!
//! Limits: one level (a nested entry does not nest another), and the nested entry must be admitted. The C# side's per-entry
//! failure counters and route switch only see the fallback CALL.

use super::*;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Mutex;

const MAX_FRAMES: usize = 64;
const ENTRY_TABLE: usize = 1024;

// The host's say and the host's books (plan 72 10b-8 counter hook). `ALLOWED[e]`: the C# side pushes whether it would take entry `e`
// natively now (PLAYER_LIVE, the per-entry route, the global switch, startup ready); an entry that is not allowed takes the old CALL path
// at once, so the host's wrapper counts it and honours its switches. In production nothing is allowed until the host says so; the unit tests
// run with every entry allowed. `RUNS` / `FAILS`: what the driver completed natively and what failed back to the old CALL, per nested entry,
// read by the host's per-entry counters; `FAIL_LOG` the entries that failed since the host last looked (its once-per-entry log line).
static ALLOWED: [AtomicBool; ENTRY_TABLE] = [const { AtomicBool::new(cfg!(test)) }; ENTRY_TABLE];
static RUNS: [AtomicI64; ENTRY_TABLE] = [const { AtomicI64::new(0) }; ENTRY_TABLE];
static FAILS: [AtomicI64; ENTRY_TABLE] = [const { AtomicI64::new(0) }; ENTRY_TABLE];
static FAIL_LOG: Mutex<Vec<i32>> = Mutex::new(Vec::new());

fn slot(entry: i32) -> Option<usize> {
    usize::try_from(entry).ok().filter(|k| *k < ENTRY_TABLE)
}

/// Whether the host lets the driver run `entry`.
pub fn allowed(entry: i32) -> bool {
    slot(entry).is_some_and(|k| ALLOWED[k].load(Ordering::Relaxed))
}

/// `trs_player_nested_allow(entry, allowed)`: the host's switch for one nested entry (1 allowed, 0 take the old CALL path). 0 on success.
#[no_mangle]
pub extern "C" fn trs_player_nested_allow(entry: i32, allowed: i32) -> i32 {
    match slot(entry) {
        Some(k) => {
            ALLOWED[k].store(allowed != 0, Ordering::Relaxed);
            0
        }
        None => -1,
    }
}

/// `trs_player_nested_counts(entry, runs, fails)`: the driver's native completions and failures of `entry`. 0 on success.
#[no_mangle]
pub extern "C" fn trs_player_nested_counts(entry: i32, runs: *mut i64, fails: *mut i64) -> i32 {
    let Some(k) = slot(entry) else { return -1 };
    if runs.is_null() || fails.is_null() {
        return -1;
    }
    unsafe {
        *runs = RUNS[k].load(Ordering::Relaxed);
        *fails = FAILS[k].load(Ordering::Relaxed);
    }
    0
}

/// `trs_player_nested_take_failure()`: the next nested entry that failed since the host last asked, or -1.
#[no_mangle]
pub extern "C" fn trs_player_nested_take_failure() -> i32 {
    let mut log = FAIL_LOG.lock().unwrap_or_else(|e| e.into_inner());
    if log.is_empty() {
        -1
    } else {
        log.remove(0)
    }
}

fn count_run(entry: i32) {
    if let Some(k) = slot(entry) {
        RUNS[k].fetch_add(1, Ordering::Relaxed);
    }
}

fn count_failure(entry: i32) {
    if let Some(k) = slot(entry) {
        if FAILS[k].fetch_add(1, Ordering::Relaxed) == 0 {
            FAIL_LOG.lock().unwrap_or_else(|e| e.into_inner()).push(entry);
        }
    }
}

struct Frame {
    nonce: u16,
    /// The nested entry (the host's counters are per entry).
    entry: i32,
    record: Box<PlayerRecord>,
    rng: PlayerRng,
    args: PlayerCommand,
    scratch: [i32; 8],
    scratch_f: [f32; 8],
    extra: [i32; 16],
    locals: [i32; 32],
    locals_f: [f32; 16],
    outer_entry: i32,
    resume_phase: u16,
    fallback: PlayerCommand,
}

thread_local! {
    static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
    static NONCE: Cell<u16> = const { Cell::new(0) };
}

/// The nonce of a nested state (0 = not nested).
fn nonce_of(state: &PlayerState) -> u16 {
    ((state.entry as u32) >> 16) as u16
}

/// Frames alive on this thread (tests).
pub fn live_frames() -> usize {
    FRAMES.with(|f| f.borrow().len())
}

fn take(nonce: u16) -> Option<Frame> {
    FRAMES.with(|f| {
        let mut v = f.borrow_mut();
        v.iter().position(|x| x.nonce == nonce).map(|k| v.remove(k))
    })
}

fn restore_work(state: &mut PlayerState, f: &Frame) {
    state.args = f.args;
    state.scratch = f.scratch;
    state.scratch_f = f.scratch_f;
    state.extra = f.extra;
    state.locals = f.locals;
    state.locals_f = f.locals_f;
    state.entry = f.outer_entry;
    state.phase = f.resume_phase;
    state.waiting = 0;
}

/// Starts the hooked entry `entry` (`ints` / `floats` its arguments, as its wrapper would pass them) inside the running body.
/// `resume_phase` is where the body goes on when it is done and `fallback` the command the old path yielded (a void CALL).
/// Returns the nested entry's first command.
#[allow(clippy::too_many_arguments)]
pub fn begin(
    state: &mut PlayerState,
    ctx: &PlayerContext,
    rng: &mut UnifiedRandom,
    entry: i32,
    ints: [i32; 8],
    resume_phase: u16,
    fallback: PlayerCommand,
) -> Result<PlayerCommand, i32> {
    if nonce_of(state) != 0 {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    // The driver serves the `Update` entry (its body hands back through `dispatch`); a unit run on its own, as the unit tests do,
    // keeps the old CALL.
    if state.args.kind as i32 != PLAYER_ENTRY_UPDATE {
        return yield_at(state, resume_phase, fallback);
    }
    // An entry the host does not let run (its route, PLAYER_LIVE, its global switch): the old CALL, which the host's wrapper counts and
    // routes as before.
    if !allowed(entry) {
        return yield_at(state, resume_phase, fallback);
    }
    let nonce = NONCE.with(|n| {
        let mut v = n.get().wrapping_add(1);
        if v == 0 {
            v = 1;
        }
        n.set(v);
        v
    });
    let frame = Frame {
        nonce,
        entry,
        record: Box::new(state.record),
        rng: PlayerRng::from_rng(rng),
        args: state.args,
        scratch: state.scratch,
        scratch_f: state.scratch_f,
        extra: state.extra,
        locals: state.locals,
        locals_f: state.locals_f,
        outer_entry: state.entry,
        resume_phase,
        fallback,
    };
    FRAMES.with(|f| {
        let mut v = f.borrow_mut();
        v.push(frame);
        if v.len() > MAX_FRAMES {
            v.remove(0);
        }
    });
    state.entry = ((nonce as i32) << 16) | entry;
    state.args = PlayerCommand { kind: entry as u16, ints, ..PlayerCommand::default() };
    state.scratch = [0; 8];
    state.scratch_f = [0.0; 8];
    state.extra = [0; 16];
    state.locals = [0; 32];
    state.locals_f = [0.0; 16];
    state.phase = 0;
    state.waiting = 0;
    run(state, None, ctx, rng)
}

/// One nested step through the entry's unit; DONE and failure are the driver's.
fn run(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let nonce = nonce_of(state);
    match dispatch_entry(state, host, ctx, rng) {
        Ok(c) if c.kind != PLAYER_CMD_DONE => Ok(c),
        Ok(_) => {
            let f = take(nonce).ok_or(PLAYER_ERR_BAD_STATE)?;
            count_run(f.entry);
            restore_work(state, &f);
            // The body goes on as after the void CALL: a blank answer.
            dispatch(state, Some(&PlayerHostResult::default()), ctx, rng)
        }
        Err(_) => {
            let f = take(nonce).ok_or(PLAYER_ERR_BAD_STATE)?;
            count_failure(f.entry);
            state.record = *f.record;
            if let Ok(r) = f.rng.to_rng() {
                *rng = r;
            }
            restore_work(state, &f);
            let phase = f.resume_phase;
            yield_at(state, phase, f.fallback)
        }
    }
}

/// `dispatch`'s first look: a nested state is the nested entry's.
pub fn intercept(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Option<Result<PlayerCommand, i32>> {
    let nonce = nonce_of(state);
    if nonce == 0 || !FRAMES.with(|f| f.borrow().iter().any(|x| x.nonce == nonce)) {
        return None;
    }
    Some(run(state, host, ctx, rng))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>, Vec<PlayerProjectilePeer>) {
        crate::player::tests::tables_empty()
    }

    fn body_state(entry: i32, record: PlayerRecord) -> PlayerState {
        let mut s = PlayerState { version: PLAYER_STATE_VERSION, entry, record, ..PlayerState::default() };
        s.args = PlayerCommand { kind: PLAYER_ENTRY_UPDATE as u16, ..PlayerCommand::default() };
        s.locals[3] = 77;
        s.extra[2] = 9;
        s
    }

    /// WingFrame of a falling rocket-boots wearer through the driver: a presentation (the sound) and the dust, then the body's
    /// resume phase; the body's working arrays come back.
    #[test]
    fn a_nested_entry_yields_its_commands_then_the_body_goes_on() {
        let (ps, ns, js) = tables();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(5);
        let rec = PlayerRecord { who_am_i: 2, wings: 4, wings_logic: 4, rocket_delay2: 1, grav_dir: 1.0, ..PlayerRecord::default() };
        let mut st = body_state(16, rec);
        let fallback = call(PLAYER_CALL_WING_FRAME);
        let mut ints = [0i32; 8];
        ints[0] = 1; // wingFlap
        // The first command is the sound of the rocket boots (a presentation); the nested entry's phase is its own.
        let c = begin(&mut st, &ctx, &mut rng, PLAYER_ENTRY_WING_FRAME, ints, 4242, fallback).expect("begin");
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_PRESENTATION, super::super::u58_wing_frame::WF_SOUND));
        assert_eq!(live_frames(), 1);
        assert_ne!(nonce_of(&st), 0);
        assert_eq!({ st.extra }[2], 0, "the nested entry starts on clean working arrays");
        // Resume through the dispatcher: the dust, then DONE of the nested entry hands over to the body at the resume phase.
        let c = dispatch(&mut st, Some(&PlayerHostResult::default()), &ctx, &mut rng);
        let c = c.expect("dust");
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_PRESENTATION, super::super::u58_wing_frame::WF_ROCKET_DUST));
        // The next resume finishes the nested entry; the body then runs at phase 4242, which no unit knows: the error comes out of the
        // body's dispatch (not of the driver), and the frame is gone.
        let r = dispatch(&mut st, Some(&PlayerHostResult::default()), &ctx, &mut rng);
        assert!(r.is_err());
        assert_eq!(live_frames(), 0);
        assert_eq!((nonce_of(&st), { st.phase }, { st.locals }[3], { st.extra }[2]), (0, 4242, 77, 9), "the body's working state is restored");
        assert_eq!({ st.args.kind }, PLAYER_ENTRY_UPDATE as u16);
        assert_eq!({ st.record.wing_frame }, 0, "the frame logic ran natively on the shared record");
        assert_eq!({ st.record.rocket_delay2 }, 60);
    }

    /// A nested entry that errors: the record and `Main.rand` come back from the snapshot and the old CALL is yielded at the
    /// resume phase.
    #[test]
    fn a_nested_failure_restores_the_record_and_yields_the_old_call() {
        let (ps, ns, js) = tables();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(5);
        let rec = PlayerRecord { who_am_i: 2, wings: 47, wings_logic: 47, grav_dir: 1.0, wing_frame: 3, ..PlayerRecord::default() };
        let mut st = body_state(16, rec);
        let mut fallback = call(PLAYER_CALL_WING_FRAME);
        fallback.ints[1] = 1;
        // Wings 47 ask for GetWingStats first: a CALL. Answer it with a host result the unit refuses: a resume at the wrong state.
        let c = begin(&mut st, &ctx, &mut rng, PLAYER_ENTRY_WING_FRAME, [1, 0, 0, 0, 0, 0, 0, 0], 100, fallback).expect("begin");
        assert_eq!({ c.kind }, PLAYER_CMD_PRESENTATION); // GetWingStats is native now: the first command is the chicken dust
        // Damage the shared record and the rng as a half-run entry would, then break the nested state so the unit errors.
        st.record.wing_frame = 9;
        let _ = rng.next_max(100);
        st.phase = 777; // no such phase in the entry
        let c = dispatch(&mut st, Some(&PlayerHostResult::default()), &ctx, &mut rng).expect("fallback");
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_WING_FRAME, 1));
        assert_eq!(({ st.phase }, { st.waiting }, nonce_of(&st), live_frames()), (100, PLAYER_CMD_CALL, 0, 0));
        assert_eq!({ st.record.wing_frame }, 3, "the record is the snapshot");
        assert_eq!({ st.args.kind }, PLAYER_ENTRY_UPDATE as u16);
        let mut fresh = UnifiedRandom::new(5);
        assert_eq!(rng.next_max(1000).unwrap(), fresh.next_max(1000).unwrap(), "Main.rand is the snapshot's");
    }

    /// Runs `entry` through the driver from an `Update` state until it hands back to the body at phase 4242 (no unit knows it, so the
    /// body's dispatch errors there); returns the commands the nested entry yielded, each answered with a blank host result.
    fn drive(entry: i32, ints: [i32; 8], rec: PlayerRecord) -> (Vec<(u16, i32)>, PlayerState, UnifiedRandom) {
        let (ps, ns, js) = tables();
        let input = PlayerWorldInput { max_tiles_x: 8400, max_tiles_y: 2400, ..Default::default() };
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(7);
        let mut st = body_state(16, rec);
        let mut seen = Vec::new();
        let mut cmd = begin(&mut st, &ctx, &mut rng, entry, ints, 4242, call(1));
        for _ in 0..40 {
            match cmd {
                Ok(c) => {
                    seen.push((c.kind, c.ints[0]));
                    cmd = dispatch(&mut st, Some(&PlayerHostResult::default()), &ctx, &mut rng);
                }
                Err(_) => break,
            }
        }
        (seen, st, rng)
    }

    /// Group 2 (movement): the entry's own commands come out of the Update stream and the CALL that used to carry it is not among them;
    /// the driver returns to the body.
    #[test]
    fn movement_entries_run_inside_the_update_stream_without_their_call() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner()); // the counter-hook test switches one of these entries off for a moment
        let rec = PlayerRecord { who_am_i: 0, grav_dir: 1.0, grappling: [-1; 20], width: 20, height: 42, ..PlayerRecord::default() };
        for (entry, old_call) in [
            (PLAYER_ENTRY_HORIZONTAL_MOVEMENT, PLAYER_CALL_HORIZONTAL_MOVEMENT),
            (PLAYER_ENTRY_JUMP_MOVEMENT, PLAYER_CALL_JUMP_MOVEMENT),
            (PLAYER_ENTRY_DASH_MOVEMENT, PLAYER_CALL_DASH_MOVEMENT),
            (PLAYER_ENTRY_GRAPPLE_MOVEMENT, PLAYER_CALL_GRAPPLE_MOVEMENT),
            (PLAYER_ENTRY_STICKY_MOVEMENT, PLAYER_CALL_STICKY_MOVEMENT),
        ] {
            let (seen, st, _) = drive(entry, [0; 8], rec);
            assert!(!seen.contains(&(PLAYER_CMD_CALL, old_call)), "entry {entry}: {seen:?}");
            assert_eq!(({ st.phase }, nonce_of(&st), live_frames()), (4242, 0, 0), "entry {entry} handed back to the body");
        }
    }

    /// A nested failure in a group that draws `Main.rand` restores the stream: UpdateBuffs-like draws are made by the nested entry
    /// before it fails; the snapshot's stream comes back and the old CALL is yielded.
    #[test]
    fn a_nested_failure_after_draws_restores_the_random_stream() {
        let (ps, ns, js) = tables();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(11);
        let mut st = body_state(16, PlayerRecord { who_am_i: 0, grav_dir: 1.0, ..PlayerRecord::default() });
        let first = begin(&mut st, &ctx, &mut rng, PLAYER_ENTRY_PLAYER_FRAME, [0; 8], 55, call(PLAYER_CALL_PLAYER_FRAME)).expect("begin");
        assert_eq!({ first.kind }, PLAYER_CMD_SERVICE, "PlayerFrame asks for the visible accessories first");
        for _ in 0..5 {
            let _ = rng.next_max(1000); // draws the nested entry made
        }
        st.phase = 777; // the entry cannot continue
        st.waiting = PLAYER_CMD_CALL;
        let c = dispatch(&mut st, Some(&PlayerHostResult::default()), &ctx, &mut rng);
        let c = c.expect("the old CALL");
        assert_eq!(({ c.kind }, { c.ints }[0], { st.phase }), (PLAYER_CMD_CALL, PLAYER_CALL_PLAYER_FRAME, 55));
        let mut fresh = UnifiedRandom::new(11);
        assert_eq!(rng.next_max(1000).unwrap(), fresh.next_max(1000).unwrap());
    }

    /// Group 3 (regen): `UpdateLifeRegen` runs inside the Update stream; UpdateBuffs and UpdateEquips need the item table and stay CALLs
    /// (`player_item_rows(16)` is 0 for the Update entry).
    #[test]
    fn life_regen_runs_inside_the_update_stream_and_buffs_equips_keep_their_calls() {
        let rec = PlayerRecord { who_am_i: 0, grav_dir: 1.0, stat_life: 100, stat_life_max2: 100, width: 20, height: 42, ..PlayerRecord::default() };
        let (seen, st, _) = drive(PLAYER_ENTRY_UPDATE_LIFE_REGEN, [0; 8], rec);
        assert!(!seen.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_UPDATE_LIFE_REGEN)), "{seen:?}");
        assert_eq!(({ st.phase }, nonce_of(&st), live_frames()), (4242, 0, 0));
        assert_eq!(player_item_rows(PLAYER_ENTRY_UPDATE), 0);
        assert_eq!(player_item_rows(PLAYER_ENTRY_UPDATE_BUFFS), PLAYER_ITEM_ROWS);
        assert_eq!(player_item_rows(PLAYER_ENTRY_UPDATE_EQUIPS), PLAYER_ITEM_ROWS);
    }

    /// Group 4 (dead and ghost): both entries run inside the Update stream without their CALLs; the entries' own `ResetVisibleAccessories`
    /// is the inline record function (no CALL 104) and `CanConsumeConsumableItem` is no CALL either.
    #[test]
    fn dead_and_ghost_run_inside_the_update_stream_without_calls_86_87_104() {
        let rec = PlayerRecord { who_am_i: 0, grav_dir: 1.0, dead: 1, back: 5, shield: 2, width: 20, height: 42, grappling: [-1; 20], ..PlayerRecord::default() };
        for (entry, old_call) in [(PLAYER_ENTRY_UPDATE_DEAD, PLAYER_CALL_UPDATE_DEAD), (PLAYER_ENTRY_GHOST, PLAYER_CALL_GHOST)] {
            let (seen, st, _) = drive(entry, [0; 8], rec);
            assert!(!seen.contains(&(PLAYER_CMD_CALL, old_call)), "entry {entry}: {seen:?}");
            assert!(!seen.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_RESET_VISIBLE_ACCESSORIES)), "entry {entry}: {seen:?}");
            assert_eq!(({ st.phase }, nonce_of(&st), live_frames()), (4242, 0, 0), "entry {entry}");
            assert_eq!(({ st.record.back }, { st.record.shield }), (-1, -1), "the visible accessories were reset inline");
        }
    }

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    /// The counter hook: a completed nested run and a failure are counted per entry, a disabled entry takes the old CALL at once and
    /// counts nothing (the host's wrapper counts it), and the first failure of an entry reaches the host's log queue once.
    #[test]
    fn the_host_counts_completions_and_failures_and_a_disabled_entry_takes_the_old_call() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let entry = PLAYER_ENTRY_STICKY_MOVEMENT;
        let counts = || {
            let (mut r, mut f) = (0i64, 0i64);
            assert_eq!(trs_player_nested_counts(entry, &mut r, &mut f), 0);
            (r, f)
        };
        let (ps, ns, js) = tables();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(3);
        let rec = PlayerRecord { who_am_i: 0, grav_dir: 1.0, grappling: [-1; 20], width: 20, height: 42, ..PlayerRecord::default() };
        let (r0, f0) = counts();
        // Allowed: runs to the hand-back and counts one completion.
        let mut st = body_state(16, rec);
        let mut cmd = begin(&mut st, &ctx, &mut rng, entry, [0; 8], 4242, call(PLAYER_CALL_STICKY_MOVEMENT));
        for _ in 0..20 {
            match cmd {
                Ok(_) => cmd = dispatch(&mut st, Some(&PlayerHostResult::default()), &ctx, &mut rng),
                Err(_) => break,
            }
        }
        assert_eq!(counts(), (r0 + 1, f0));
        // Disabled: the old CALL at once, nothing counted, no frame.
        assert_eq!(trs_player_nested_allow(entry, 0), 0);
        let mut st = body_state(16, rec);
        let c = begin(&mut st, &ctx, &mut rng, entry, [0; 8], 4242, call(PLAYER_CALL_STICKY_MOVEMENT)).expect("old call");
        assert_eq!(({ c.kind }, { c.ints }[0], { st.phase }, live_frames()), (PLAYER_CMD_CALL, PLAYER_CALL_STICKY_MOVEMENT, 4242, 0));
        assert_eq!(counts(), (r0 + 1, f0));
        assert_eq!(trs_player_nested_allow(entry, 1), 0);
        // A failure: counted, queued for the host's log once.
        let _ = FAIL_LOG.lock().map(|mut l| l.clear());
        let mut st = body_state(16, rec);
        let _ = begin(&mut st, &ctx, &mut rng, PLAYER_ENTRY_PLAYER_FRAME, [0; 8], 55, call(PLAYER_CALL_PLAYER_FRAME));
        let (pr, pf) = {
            let (mut r, mut f) = (0i64, 0i64);
            trs_player_nested_counts(PLAYER_ENTRY_PLAYER_FRAME, &mut r, &mut f);
            (r, f)
        };
        st.phase = 777;
        let _ = dispatch(&mut st, Some(&PlayerHostResult::default()), &ctx, &mut rng);
        let (mut r, mut f) = (0i64, 0i64);
        trs_player_nested_counts(PLAYER_ENTRY_PLAYER_FRAME, &mut r, &mut f);
        assert_eq!((r, f), (pr, pf + 1));
        if pf == 0 {
            assert_eq!(trs_player_nested_take_failure(), PLAYER_ENTRY_PLAYER_FRAME);
        }
        assert_eq!(trs_player_nested_counts(-1, &mut r, &mut f), -1);
    }
}
