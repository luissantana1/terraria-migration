//! ABI 30 unit 4 `water`: water, lava, honey and shimmer contact, drowning. **Stub, not ported yet** (N30-005).
//!
//! Entries (npc/update.rs):
//! * entry 64 `Collision_WaterCollision(bool lava)` -> bool
//! * entry 65 `Collision_LavaCollision()` -> bool
//! * entry 66 `CheckDrowning()`
//! * entry 67 `TryRemovingWaterPerishableEffects(bool isInLava)`
//!
//! Source: pristine NPC.cs 94376-94600 Collision_WaterCollision (splash dust and sounds are presentation ids),
//! 94207-94240 FishTransformationDuringRain, 94601-94638 TryRemovingWaterPerishableEffects + TryAddingRepeatedBuff,
//! 94639-94665 Collision_LavaCollision, 96553-96599 CheckDrowning. `wet_collision` (npc.rs) is native.
//!
//! Ids: presentation and service `npc_unit_id(4, 0..=999)` = 154000..=154999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit4Water.cs` (`PresentationUnit4` / `ServiceUnit4`).

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = false;

/// Per-entry admission: a finished entry may be admitted before the rest of the unit.
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(NPC_ERR_NOT_ADMITTED)
}
