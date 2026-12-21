//! Plan 72 10b-8: a small queue of presentation commands for the visual units (58 and up).
//!
//! A visual method (`WingFrame`, `PlayerFrame`, ...) does its state logic natively and hands every dust, light, sound or
//! particle block to the host as one PRESENTATION command, at the place pristine runs it. The blocks read only fields the
//! method does not change after the block (checked per block in its unit), so the method computes its logic first and then
//! plays the queued blocks in pristine order: the record the host applies before each command is the one the blocks read.
//!
//! Layout in `state.locals`: `[0]` count, `[1]` next, then entries of four ints `[id, a, b, c]` from index 2 (at most
//! [`PQ_CAP`] entries). Floats of a block go in `state.locals_f`: two per entry (`[2 * k]`, `[2 * k + 1]`). The driver phase
//! is [`PQ_PHASE`]; a unit enters it with [`pq_drive`] after the logic.

use super::*;

/// The phase a unit resumes at after each queued presentation.
pub const PQ_PHASE: u16 = 990;
/// The most entries one method queues.
pub const PQ_CAP: usize = 7;

/// Empties the queue.
pub fn pq_clear(state: &mut PlayerState) {
    state.locals[0] = 0;
    state.locals[1] = 0;
}

/// Queues the presentation `id` with ints `a`, `b`, `c` (ints[1..=3] of the command) and floats `f0`, `f1`. More than
/// [`PQ_CAP`] entries is a native failure.
pub fn pq_push(state: &mut PlayerState, id: i32, a: i32, b: i32, c: i32, f0: f32, f1: f32) -> Result<(), i32> {
    let n = state.locals[0] as usize;
    if n >= PQ_CAP {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    let base = 2 + 4 * n;
    state.locals[base] = id;
    state.locals[base + 1] = a;
    state.locals[base + 2] = b;
    state.locals[base + 3] = c;
    state.locals_f[2 * n] = f0;
    state.locals_f[2 * n + 1] = f1;
    state.locals[0] = n as i32 + 1;
    Ok(())
}

/// Yields the next queued presentation (resuming at [`PQ_PHASE`]), or finishes the entry when the queue is empty.
pub fn pq_drive(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (n, k) = (state.locals[0], state.locals[1]);
    if k >= n {
        return finish(state, done());
    }
    let base = 2 + 4 * k as usize;
    let mut c = presentation(state.locals[base]);
    c.ints[1] = state.locals[base + 1];
    c.ints[2] = state.locals[base + 2];
    c.ints[3] = state.locals[base + 3];
    let mut f = c.floats;
    f[0] = state.locals_f[2 * k as usize];
    f[1] = state.locals_f[2 * k as usize + 1];
    c.floats = f;
    state.locals[1] = k + 1;
    yield_at(state, PQ_PHASE, c)
}
