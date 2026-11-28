//! ABI 32 unit 1 `body_a`: segment A of `Player.Update(int i)` (entry 16), phases 0..=999. **Stub** (not ported).
//!
//! Source: pristine Player.cs 24542-25671: prologue: per-tick defaults, liquid speed factors, timers, gravity scaling by depth, social shadow and teleport visuals (CALL), ghost / dead early returns (CALL Ghost / UpdateDead), faelings, the local input block (one CALL: PLAYER_CALL_READ_INPUT; pristine 24957-25486 stay managed), fall tracking (25487-25578), chest events, tile target, UpdateParticles / UpdateImmunity, cooldown timers, potion delays.
//! Ends with `body::segment_next(state, SEGMENT_B)` (see `player/body.rs` for the hand-over, the shared local slots and this
//! segment's own `locals` block). The entry is admitted only when units 1..=5 all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(1, 0..=999)` = 201000..=201999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit1BodyA.cs` (`PresentationUnit1` / `ServiceUnit1`).

use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = false;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
