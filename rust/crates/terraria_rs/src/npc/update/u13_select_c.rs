//! ABI 31 unit 13 `select_c` (plans/npc-spawn-brief.md). **Stub**: not ported yet, every entry runs managed.
//!
//! Segment C of the select chain (entry 176, see u11_select_a.rs). Phases 2000..=2999.
//!
//! Source (pristine NPC.cs): 3623-4174 (`else if (CheckToSpawnUndergroundFairy(..))` through the corruption tiles
//! branch), with the helpers only it uses: CheckToSpawnUndergroundFairy 5827-5855, CheckToSpawnUndergroundGnomes
//! 5754-5795, CanSpawnDevourer (kit), SpawnHornet (kit `spawn_hornet`), Spawning_SandstoneCheck (kit). About 550
//! lines plus ~100 of helpers. No match hands over to segment D (`spawn_kit::segment_next(state, SEGMENT_D)`).
//!
//! Ids: presentation and service `npc_unit_id(13, 0..=999)` = 163000..=163999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit13SelectC.cs` (`PresentationUnit13` / `ServiceUnit13`, which get the managed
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
