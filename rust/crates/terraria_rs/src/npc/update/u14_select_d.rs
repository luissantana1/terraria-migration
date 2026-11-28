//! ABI 31 unit 14 `select_d` (plans/npc-spawn-brief.md). **Stub**: not ported yet, every entry runs managed.
//!
//! Segment D of the select chain (entry 176, see u11_select_a.rs). Phases 3000..=3999.
//!
//! Source (pristine NPC.cs): 4175-5250 (`else if (surfaceSpawn)` through the final `else`), with CheckToSpawnRockGolem
//! 5810-5825 (GetBasicSlimeToSpawn, the gem critters, dragonflies, cattails, frogs, lava bait: kit). Ends the chain
//! with DONE (`done_with(0, 0.0)`). About 1,075 lines.
//!
//! Ids: presentation and service `npc_unit_id(14, 0..=999)` = 164000..=164999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit14SelectD.cs` (`PresentationUnit14` / `ServiceUnit14`, which get the managed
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
