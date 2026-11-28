//! ABI 30 unit 7 `death`: death events. **Stub, not ported yet** (N30-008).
//!
//! Entries (npc/update.rs):
//! * entry 112 `DoDeathEvents(Player closestPlayer)`
//! * entry 113 `DoDeathEvents_BeforeLoot(Player closestPlayer)`
//!
//! Source: pristine NPC.cs 80164-80482 DoDeathEvents, 79882-79891 DoDeathEvents_BeforeLoot, 79912-80064
//! DropBossPotionsAndHearts / CelebrateBossDeath / CreateBrickBoxForWallOfFlesh / SummonDungeonSpirit /
//! AdvanceSlimeRain, 80483-80497 ViolentlySpawnNerdySlime, 79396-79685 GetMoonEventPointScalar /
//! CheckProgressFrostMoon / CheckProgressPumpkinMoon. World flags (`NPC.downedX`, `Main.*`), chat broadcasts,
//! achievements, item drops and tile placement are services.
//!
//! Ids: presentation and service `npc_unit_id(7, 0..=999)` = 157000..=157999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit7Death.cs` (`PresentationUnit7` / `ServiceUnit7`).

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
