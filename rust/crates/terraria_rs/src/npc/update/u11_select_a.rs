//! ABI 31 unit 11 `select_a` (plans/npc-spawn-brief.md). **Stub**: not ported yet, every entry runs managed.
//!
//! Segment A of the select chain, entry 176 `Spawner.SpawnAnNPC(x, y, tileType, wallType, xRange, target)`
//! (args i0..i5). The chain (npc/update.rs `select_chain`) is admitted only when units 11..=14 are all `ADMITTED`.
//!
//! Source (pristine NPC.cs): 1284-1296 the prologue (GetZombieSettings 5602-5626, GetGnomeChance = kit, maxValue,
//! tooWindyForButterflies, the wind flag; keep them in `spawner.locals` for the later segments: see the brief),
//! 1297-2635 the chain from `if (ZoneTowerNebula)` through the `else if (spawnFriendly)` block (towers, sky, invasions,
//! statue mimic, dual dungeon, living tree, bartender, spiders, underground desert, the water branches, the
//! bound town NPCs, the friendly critters). Helpers it uses: kit (gem bunny/squirrel, dragonfly, cattail, frog,
//! lava bait, luck); SharkSpawnChance 5565-5583 (its projectile scan is a service), CheckToSpawnSpider 5797-5808 and
//! IsThisAGoodPlaceForAStatueMimic (a service) are this unit's.
//! About 1,350 lines. Phases 0..=999; no match hands over to segment B (`spawn_kit::segment_next(state, SEGMENT_B)`).
//!
//! Ids: presentation and service `npc_unit_id(11, 0..=999)` = 161000..=161999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit11SelectA.cs` (`PresentationUnit11` / `ServiceUnit11`, which get the managed
//! `NPC.Spawner`).

use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = false;

/// Per-entry admission.
#[allow(dead_code)]
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == NPC_ENTRY_SPAWN_AN_NPC
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(NPC_ERR_NOT_ADMITTED)
}
