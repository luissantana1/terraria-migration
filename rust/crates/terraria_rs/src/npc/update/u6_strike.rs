//! ABI 30 unit 6 `strike`: StrikeNPC and checkDead. **Stub, not ported yet** (N30-007).
//!
//! Entries (npc/update.rs):
//! * entry 96 `StrikeNPC_Inner(Damage, knockBack, hitDirection, crit, fromNet, owner)` -> int
//! * entry 97 `checkDead()`
//!
//! Source: pristine NPC.cs 82228-82567 StrikeNPC_Inner (the outer `StrikeNPC` keeps the netcode and pending-damage
//! bookkeeping managed), 82137-82162 checkArmorPenetration, 82631-82656 NPCLuck / LadyBugLuck 82602-82630,
//! 78995-79232 checkDead, 79233-79260 DropTombstoneTownNPC (service), 79378-79395 DropEoWLoot, 78987-78994
//! PrepareForDeathAnimation. CombatText, HitEffect (CALL 28, 8,449 lines of dust/gore) and the hit/death sounds stay
//! managed presentation; NPCLoot is CALL 29 (drop database).
//!
//! Ids: presentation and service `npc_unit_id(6, 0..=999)` = 156000..=156999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit6Strike.cs` (`PresentationUnit6` / `ServiceUnit6`).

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
