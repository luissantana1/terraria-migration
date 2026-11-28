//! ABI 33 unit 20 `mining`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_USE_MINING_TOOLS` (320): `ItemCheck_UseMiningTools(Item sItem)`
//! * `PLAYER_ENTRY_PICK_TILE` (321): `PickTile(int x, int y, int pickPower, int dealDamageAsIfBaseNumberIs = -1)`
//! * `PLAYER_ENTRY_PICK_WALL` (322): `PickWall(int x, int y, int damage)`
//! * `PLAYER_ENTRY_GET_OTHER_PLAYERS_PICK_TILE` (323): `GetOtherPlayersPickTile(int x, int y, int pickDamage)`
//! * `PLAYER_ENTRY_HAS_ENOUGH_PICK_POWER_TO_HURT_TILE` (324): `HasEnoughPickPowerToHurtTile(int x, int y) -> bool`
//! * `PLAYER_ENTRY_IS_TARGET_TILE_IN_ITEM_RANGE` (325): `IsTargetTileInItemRange(Item sItem) -> bool`
//! * `PLAYER_ENTRY_IS_NEAR_FAIRY` (326): `isNearFairy() -> bool`
//! * `PLAYER_ENTRY_IS_NEAR_NPC` (327): `isNearNPC(int type, float range = -1f) -> bool`
//! * `PLAYER_ENTRY_USE_LAWN_MOWER` (328): `ItemCheck_UseLawnMower(Item sItem)`
//! * `PLAYER_ENTRY_TRY_DESTROYING_DRONES` (329): `ItemCheck_TryDestroyingDrones(Item sItem)`
//! * `PLAYER_ENTRY_USE_TELEPORT_ROD` (330): `ItemCheck_UseTeleportRod(Item sItem)`
//! * `PLAYER_ENTRY_TRY_REPLANTING_HERBS` (331): `TryReplantingHerbs(int herbStyle)`
//! * `PLAYER_ENTRY_CLEAR_MINING_CACHE_AT` (332): `ClearMiningCacheAt(int x, int y, int hitTileCacheType)`
//! * `PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY` (333): `GetTargetTileWithReverseGravity(out int screenTargetTileX, out int screenTargetTileY)`
//!
//! Source (pristine Player.cs, ~1230 lines): GetTargetTileWithReverseGravity 53049-53057, ItemCheck_UseMiningTools 46057-46117, ItemCheck_UseMiningTools_ActuallyUseMiningTool 46119-46256, ItemCheck_UseMiningTools_TryFindingWallToHammer 46307-46381, ItemCheck_UseMiningTools_TryHittingWall 46383-46391, CanPlayerSmashWall 46393-46416, PickWall 46418-46443, ItemCheck_UseMiningTools_TryPoundingTile 46445-46787, IsAHammerTarget 46009-46016, IsTilePoundable 46018-46029, UseShovel 46031-46041, DamageTileWithShovel 46043-46055, IsBottomOfTreeTrunkNoRoots 46258-46277, TryReplantingTree 46279-46297, TryReplantingHerbs 46299-46305, IsTargetTileInItemRange 46789-46792, GetOtherPlayersPickTile 54483-54487, PickTile 54489-54559, PickTile_DetermineDamage 54561-54577, ClearMiningCacheAt 54579-54583, isNearFairy 54585-54598, isNearNPC 54600-54617, HasEnoughPickPowerToHurtTile 54619-54634, GetPickaxeDamage 54636-54825, DoesPickTargetTransformOnKill 54827-54834, GetBestPickaxe 40499-40510, ItemCheck_UseLawnMower 47459-47466, ItemCheck_TryDestroyingDrones 45716-45743, ItemCheck_UseTeleportRod 45949-46007.
//!
//! Ids: presentation and service `player_unit_id(20, 0..=999)` = 220000..=220999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit20Mining.cs` (`PresentationUnit20` / `ServiceUnit20`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx, rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_USE_MINING_TOOLS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PICK_TILE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PICK_WALL => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_OTHER_PLAYERS_PICK_TILE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_HAS_ENOUGH_PICK_POWER_TO_HURT_TILE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_IS_TARGET_TILE_IN_ITEM_RANGE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_IS_NEAR_FAIRY => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_IS_NEAR_NPC => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_USE_LAWN_MOWER => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_DESTROYING_DRONES => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_USE_TELEPORT_ROD => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_REPLANTING_HERBS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CLEAR_MINING_CACHE_AT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
