//! ABI 30 unit 3 `collision`: tile collision and movement (the dry path). **Stub, not ported yet** (N30-004).
//!
//! Entries (npc/update.rs):
//! * entry 48 `UpdateCollision()`
//!
//! Source: pristine NPC.cs 93846-93905 UpdateCollision, 93906-94130 ConveyorBeltCollision, Collision_MoveWhileDry,
//! ApplyTileCollision, Collision_MoveSlopesAndStairFall, the Snail/Normal/Sandshark/SolarSroller/StardustCell/
//! BlazingWheel movers, Collision_MoveWhileWet; 94131-94206 GetTileCollisionParameters; 94241-94375
//! Collision_DecideFallThroughPlatforms; 94666-94675 Collision_WalkDownSlopes. The water and lava checks it calls
//! (entries 64/65) belong to unit 4: CALL 10/11. Collision itself is native (`tile_collision`, `slope_collision`,
//! `step_up`, `step_down` in npc.rs).
//!
//! Ids: presentation and service `npc_unit_id(3, 0..=999)` = 153000..=153999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit3Collision.cs` (`PresentationUnit3` / `ServiceUnit3`).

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
