//! ABI 33 unit 23 `tools`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_USE_BUCKETS` (368): `ItemCheck_UseBuckets(Item sItem)`
//! * `PLAYER_ENTRY_USE_WIRING_TOOLS` (369): `ItemCheck_UseWiringTools(Item sItem)`
//! * `PLAYER_ENTRY_CAN_DO_WIRE_STUFF_HERE` (370): `CanDoWireStuffHere(int x, int y) -> bool`
//! * `PLAYER_ENTRY_PULL_FISHING_BOBBERS` (371): `ItemCheck_PullFishingBobbers(Item sItem) -> bool`
//! * `PLAYER_ENTRY_RELEASE_CRITTER` (372): `ItemCheck_ReleaseCritter(Item sItem)`
//! * `PLAYER_ENTRY_FISHING_GET_BAIT` (373): `Fishing_GetBait(out int baitPower, out int baitType)`
//! * `PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE` (374): `PutItemInInventoryFromItemUsage(int type)`
//! * `PLAYER_ENTRY_HORSEMANS_BLADE_SPAWN_PUMPKIN` (375): `HorsemansBlade_SpawnPumpkin(int npcIndex, int dmg, float kb)`
//!
//! Source (pristine Player.cs, ~738 lines): ItemCheck_UseBuckets 46794-46980, ItemCheck_UseWiringTools 47242-47411, CanDoWireStuffHere 47413-47436, CanShowWireStuffHere 47438-47457, GetFishingConditions 42586-42616, Fishing_GetPowerMultiplier 42618-42662, Fishing_GetBait 42664-42690, Fishing_GetBestFishingPole 42692-42708, ItemCheck_PullFishingBobbers 53094-53125, ItemCheck_CheckFishingBobber_PullBobber 53127-53173, ItemCheck_CheckFishingBobber_ConsumeBait 53175-53252, ItemCheck_ReleaseCritter 44485-44504, PutItemInInventoryFromItemUsage 42551-42570, HorsemansBlade_SpawnPumpkin 42530-42549.
//!
//! Ids: presentation and service `player_unit_id(23, 0..=999)` = 223000..=223999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit23Tools.cs` (`PresentationUnit23` / `ServiceUnit23`).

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
        PLAYER_ENTRY_USE_BUCKETS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_USE_WIRING_TOOLS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CAN_DO_WIRE_STUFF_HERE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PULL_FISHING_BOBBERS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_RELEASE_CRITTER => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_FISHING_GET_BAIT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_HORSEMANS_BLADE_SPAWN_PUMPKIN => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
