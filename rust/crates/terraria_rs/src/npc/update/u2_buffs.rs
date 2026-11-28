//! ABI 30 unit 2 `buffs`: buff flags, soul drain, expiry, blood-moon conversion, DOTs and life regen. **Stub, not ported yet** (N30-003).
//!
//! Entries (npc/update.rs):
//! * entry 32 `UpdateNPC_BuffFlagsReset()`
//! * entry 33 `UpdateNPC_BuffSetFlags(bool lowerBuffTime)`
//! * entry 34 `UpdateNPC_SoulDrainDebuff()`
//! * entry 35 `UpdateNPC_BuffClearExpiredBuffs()`
//! * entry 36 `UpdateNPC_BloodMoonTransformations()`
//! * entry 37 `UpdateNPC_BuffApplyDOTs()`
//! * entry 38 `CheckLifeRegen()`
//!
//! Source: pristine NPC.cs 93454-93496 BuffFlagsReset, 93268-93453 BuffSetFlags, 92255-92284 SoulDrainDebuff,
//! 93193-93213 BuffClearExpiredBuffs, 93214-93267 BloodMoonTransformations + AttemptToConvertNPCToEvil,
//! 92895-93192 BuffApplyDOTs + GetDryadsBaneDamagePerSecond + ApplyEelWhipDoT + GetHurtByDebuff, 93803-93830
//! CheckLifeRegen; helpers 91184-91298 FindBuffIndex/AddBuff/RequestBuffRemoval/DelBuff (native helpers for this
//! unit; their netcode is a service). `UpdateNPC_BuffApplyVFX` (92444-92848) stays managed presentation.
//!
//! Ids: presentation and service `npc_unit_id(2, 0..=999)` = 152000..=152999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit2Buffs.cs` (`PresentationUnit2` / `ServiceUnit2`).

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
