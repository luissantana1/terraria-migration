//! NPC AI style 118: not ported yet (ABI 29). Replace this stub with the port and set ADMITTED when it is complete.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = false;

pub fn advance(_state: &mut NpcAiState, _host: Option<&NpcHostResult>, _ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    Err(NPC_ERR_NOT_ADMITTED)
}
