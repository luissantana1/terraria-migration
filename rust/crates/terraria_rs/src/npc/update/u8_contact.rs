//! ABI 30 unit 8 `contact`: NPC-vs-player and NPC-vs-NPC contact damage. **Stub, not ported yet** (N30-009).
//!
//! Entries (npc/update.rs):
//! * entry 128 `Player.Update_NPCCollision()` (no NPC record; args in update.rs)
//! * entry 129 `GetHurtByOtherNPCs(bool[] acceptableNPCIDs)`
//!
//! Source: pristine Player.cs 31624-31741 Update_NPCCollision, 31742-31750 CanParryAgainst; NPC.cs 96608-96794
//! GetMeleeCollisionData, 93736-93802 GetHurtByOtherNPCs / BeHurtByOtherNPC. Peers carry damage, coldDamage,
//! spriteDirection and netOffset (ABI 30). Player.Hurt (with `dodgeable`), StatusFromNPC, ApplyDamageToNPC,
//! AddBuff, GetBannerBuffEffect and the other NPC's `immune[255]` are services.
//!
//! Ids: presentation and service `npc_unit_id(8, 0..=999)` = 158000..=158999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit8Contact.cs` (`PresentationUnit8` / `ServiceUnit8`).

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
