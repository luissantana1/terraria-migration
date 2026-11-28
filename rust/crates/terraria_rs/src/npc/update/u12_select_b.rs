//! ABI 31 unit 12 `select_b` (plans/npc-spawn-brief.md). **Stub**: not ported yet, every entry runs managed.
//!
//! Segment B of the select chain (entry 176, see u11_select_a.rs). Phases 1000..=1999.
//!
//! Source (pristine NPC.cs): 2636-3622: `else if (ZoneDungeon)`, `else if (ZoneMeteor)`, then the final `else`
//! block up to the eclipse branch: the Old One's Army check (2810), snow moon (2814-3233), pumpkin moon
//! (3234-3558), eclipse (3559-3622). About 990 lines. No match hands over to segment C
//! (`spawn_kit::segment_next(state, SEGMENT_C)`).
//!
//! Ids: presentation and service `npc_unit_id(12, 0..=999)` = 162000..=162999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit12SelectB.cs` (`PresentationUnit12` / `ServiceUnit12`, which get the managed
//! `NPC.Spawner`).

use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = false;

/// This segment has no entry of its own: `select_chain` (update.rs) calls `advance` for phases in its range.

/// Per-entry admission.
#[allow(dead_code)]
pub fn admits(_entry: i32) -> bool {
    false
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(NPC_ERR_NOT_ADMITTED)
}
