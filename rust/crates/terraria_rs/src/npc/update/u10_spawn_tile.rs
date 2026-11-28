//! ABI 31 unit 10 `spawn_tile` (plans/npc-spawn-brief.md). **Stub**: not ported yet, every entry runs managed.
//!
//! Entries (npc/update.rs):
//! * entry 160 `Spawner.FindSpawnTile(player, out x, out y, out xRange)` -> bool (DONE: i0 bool, i1 x, i2 y, i3 xRange)
//! * entry 161 `Spawner.PostCheckChosenSpawnTile(x, y, tileType, wallType)` -> bool
//! * entry 162 `Spawner.SetSpawnFlagsForChosenTile(x, y, groundTileY, tileType, wallType)`
//! * entry 163 `NPC.SpawnOnPlayer(plr, npcType, ai0..ai3)` (static)
//! * entry 164 `NPC.SpawnBoss(x, y, Type, targetPlayerIndex, ai0..ai3)` (static)
//! * entry 165 `NPC.SpawnWOF(pos)` (static)
//! * entry 166 `NPC.SpawnSkeletron(onWho, redHatMode)` (static)
//!
//! Source (pristine NPC.cs): 970-1011 FindSpawnTile (GetSpawnArea = kit `get_spawn_area`, HasTileSpawnSpace = kit);
//! 1023-1049 PostCheckChosenSpawnTile; 1051-1282 SetSpawnFlagsForChosenTile (+ 428-441 the dual-dungeon zone scan,
//! `NPCSpawningFlagsForDualDungeons.ScanZonesFor`: a service of this unit); 81461-81623 SpawnOnPlayer (the 245 / 370
//! / 398 cases, the tile search, SpawnBoss = CALL 68); 81650-81704 SpawnBoss (achievements, `NewNPC` with the boss
//! source = SPAWN_NPC source 3 with i6 = player, chat lines); 81300-81407 SpawnWOF; 81408-81460 SpawnSkeletron.
//! About 720 lines.
//!
//! The four static entries pack a fresh spawner (player facts of `plr` / `targetPlayerIndex` / `onWho` when given).
//!
//! Ids: presentation and service `npc_unit_id(10, 0..=999)` = 160000..=160999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit10SpawnTile.cs` (`PresentationUnit10` / `ServiceUnit10`, which get the managed
//! `NPC.Spawner`).

use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = false;

/// Per-entry admission.
#[allow(dead_code)]
pub fn admits(entry: i32) -> bool {
    ADMITTED && matches!(entry, NPC_ENTRY_FIND_SPAWN_TILE | NPC_ENTRY_POST_CHECK_SPAWN_TILE | NPC_ENTRY_SET_SPAWN_FLAGS_FOR_TILE | NPC_ENTRY_SPAWN_ON_PLAYER | NPC_ENTRY_SPAWN_BOSS | NPC_ENTRY_SPAWN_WOF | NPC_ENTRY_SPAWN_SKELETRON)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(NPC_ERR_NOT_ADMITTED)
}
