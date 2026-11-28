//! ABI 30 unit 1 `body`: the `UpdateNPC` body (the skeleton of the tick). **Stub, not ported yet** (N30-002).
//!
//! Entries (npc/update.rs):
//! * entry 16 `UpdateNPC(int i)`
//!
//! Source: pristine NPC.cs 91548-91798 `UpdateNPC` (netOffset smoothing, the bottom-of-world strike of town NPCs, the buff
//! helper calls, the gravity application, gfxOffY easing, the extraValue dust, `immune[]` countdown, the friendly
//! hurt checks, the noTileCollide move, `SwitchTiles`), 92175-92254 `UpdateNPC_UpdateGravity` (pure; inline it and
//! publish `NPC.gravity` with shared service 1 before CALL AI), 91814-91838 `SubAI_HandleTemporaryCatchableNPCPlayer
//! Invulnerability` (private counter: CALL 30). Everything the body calls is a CALL (`NPC_CALL_*`): the helpers of the
//! other units (they come back native through their wrappers when admitted), AI, FindFrame, the VFX/sound/light
//! presentation, UpdateNetworkCode, CheckDialogue, TryPortalJumping, IdleSounds.
//!
//! Ids: presentation and service `npc_unit_id(1, 0..=999)` = 151000..=151999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit1Body.cs` (`PresentationUnit1` / `ServiceUnit1`).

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
