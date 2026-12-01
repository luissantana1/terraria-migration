//! ABI 35 unit 41 `status` (scaffolding, phase B2): StatusFromNPC, StatusToNPC, StatusToPlayerPvP (entries 656..=658). Not ported and not admitted yet.
//!
//! Brief: plans/player-abi35-brief.md. Ids: player.rs "ABI 35" table.

use super::*;

/// Not admitted: the unit is a stub until its phase C step (ABI 35).
pub const ADMITTED: bool = false;

/// Per-entry admission. Stub: nothing is admitted.
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
