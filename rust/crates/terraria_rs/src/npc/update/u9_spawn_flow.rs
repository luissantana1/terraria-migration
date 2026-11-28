//! ABI 31 unit 9 `spawn_flow` (plans/npc-spawn-brief.md). **Stub**: not ported yet, every entry runs managed.
//!
//! Entries (npc/update.rs):
//! * entry 144 `NPC.SpawnNPC()` (static): the whole spawn tick.
//!
//! Source (pristine NPC.cs): 81154-81163 `NPC.SpawnNPC` (noSpawnCycle, `RevengeManager.CheckRespawns` = kit service
//! 165002, `new Spawner().SpawnNPC()`); 264-288 the Spawner constructor (`numberOfActivePlayers` =
//! `world.active_players`, the invasion boss cap over the peer table; the host already packed a fresh Spawner, so
//! the constructor's fields are recomputed natively and written back); 290-307 `Spawner.SpawnNPC` (the player loop;
//! for each candidate set `spawner.player_index` and yield kit 165003 to get its facts); 309-343 `TrySpawnAnNPC`
//! (FindSpawnTile = CALL 64, CheckNotSpawningOnScreen / FindGroundTile / GetSpawnWallType = kit helpers,
//! PostCheckChosenSpawnTile = CALL 65, SetSpawnFlagsForChosenTile = CALL 66, SpawnAnNPC = CALL 67,
//! SyncNewlySpawnedNPCs = kit 165001 on a server); 345-364 `CanSpawnEnemiesNear`; 366-426 `SetSpawnFlags`;
//! 443-472 `ShouldSpawnInvasionEnemies`; 474-930 `GetSpawnRate`; 5912-5976 `SlimeRainSpawns`.
//! About 760 lines.
//!
//! `Main.tile` reads: kit `cell`; `Main.wallHouse` / `wallLight`: kit tables. `player.Center` is the packed player's
//! `center()`. `player.nearbyActiveNPCs` and `player.townNPCs` come from the packed player.
//!
//! Ids: presentation and service `npc_unit_id(9, 0..=999)` = 159000..=159999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit9SpawnFlow.cs` (`PresentationUnit9` / `ServiceUnit9`, which get the managed
//! `NPC.Spawner`).

use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = false;

/// Per-entry admission.
#[allow(dead_code)]
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == NPC_ENTRY_SPAWN_NPC
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(NPC_ERR_NOT_ADMITTED)
}
