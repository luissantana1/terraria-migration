//! ABI 33 unit 21 `place_tiles`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_PLACE_THING` (336): `PlaceThing(bool doPlacementAction, ref ItemCheckContext context)`
//! * `PLAYER_ENTRY_UPDATE_PLACEMENT_PREVIEW` (337): `UpdatePlacementPreview(Item sItem)`
//! * `PLAYER_ENTRY_BIOME_TORCH_PLACE_STYLE` (338): `BiomeTorchPlaceStyle(ref int type, ref int style, bool useWithoutTorchGodsFavor = false)`
//! * `PLAYER_ENTRY_BIOME_TORCH_HOLD_STYLE` (339): `BiomeTorchHoldStyle(int itemType) -> int`
//! * `PLAYER_ENTRY_BIOME_CAMPFIRE_PLACE_STYLE` (340): `BiomeCampfirePlaceStyle(ref int type, ref int style)`
//! * `PLAYER_ENTRY_BIOME_CAMPFIRE_HOLD_STYLE` (341): `BiomeCampfireHoldStyle(int itemType) -> int`
//! * `PLAYER_ENTRY_TORCH_GODS_FLAVOR` (342): `TorchGodsFlavor()`
//! * `PLAYER_ENTRY_CONSUME_FLEXIBLE_WAND_MATERIAL` (343): `PlaceThing_Tiles_PlaceIt_ConsumeFlexibleWandMaterial()`
//! * `PLAYER_ENTRY_GET_PLACEMENT_PREVIEW_OPACITY` (344): `GetPlacementPreviewOpacity() -> float`
//!
//! Source (pristine Player.cs, ~1480 lines): UpdatePlacementPreview 43820-43833, GetPlacementPreviewOpacity 43807-43818, FigureOutWhatToPlace 43835-43869, PlaceThing_Tiles_BlockPlacementForRepeatedPumpkins 41768-41784, PlaceThing_Tiles_BlockPlacementForRepeatedRainbowBoulders 41786-41803, PlaceThing_Tiles_BlockPlacementForRepeatedCoralAndBeachPiles 41805-41815, PlaceThing_Tiles_BlockPlacementForRepeatedPigronatas 41817-41831, PlaceThing_Tiles_BlockPlacementIfOverPlayers 41833-41893, PlaceThing_Tiles_IsBlockedByLava 41895-41910, PlaceThing 39977-39995, PlaceThing_Tiles 40114-40152, PlaceThing_IsReplaceableBlock 40154-40161, PlaceThing_Tiles_TryPlacing 40163-40189, ModifyFlexibleWandPlacementInfo 40191-40215, PlaceThing_TryReplacingTiles 40242-40316, PlaceThing_ValidTileForReplacement 40318-40447, PlaceThing_CheckPlatformSolidityForBlockSwap 40449-40460, PlaceThing_CheckSpecificValidtyCaseForBlockSwap 40462-40497, PlaceThing_Tiles_PlaceIt 40512-40574, PlaceThing_Tiles_PlaceIt_ConsumeFlexibleWandMaterial 40576-40587, TorchGodsFlavor 40589-40638, BiomeTorchPlaceStyle 40640-40693, BiomeTorchHoldStyle 40695-40750, BiomeCampfirePlaceStyle 40752-40805, BiomeCampfireHoldStyle 40807-40862, PlaceThing_Tiles_GetAutoAccessoryCache 40864-40892, PlaceThing_Tiles_PlaceIt_GetLegacyTileStyle 40894-40930, PlaceThing_Tiles_PlaceIt_UnslopeForSolids 40932-40958, PlaceThing_Tiles_PlaceIt_KillGrassForSolids 40960-40996, PlaceThing_Tiles_PlaceIt_AutoPaintAndActuate 40998-41073, PlaceThing_Tiles_PlaceIt_SpinSmartPlatform 41075-41171, GetSmartPlatformSlope 41173-41231, PlaceThing_Tiles_PlaceIt_TriggerLogicLamp 41233-41246, PlaceThing_Tiles_PlaceIt_SpinBedsAndBaths 41248-41254, PlaceThing_Tiles_PlaceIt_SpinChairs 41256-41270, PlaceThing_Tiles_PlaceIt_SpinTraps 41272-41285, PlaceThing_Tiles_PlaceIt_AdjustPlants 41287-41308, PlaceThing_Tiles_PlaceIt_StaffOfRegrowthCheck 41310-41440.
//!
//! Ids: presentation and service `player_unit_id(21, 0..=999)` = 221000..=221999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit21PlaceTiles.cs` (`PresentationUnit21` / `ServiceUnit21`).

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
        PLAYER_ENTRY_PLACE_THING => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_PLACEMENT_PREVIEW => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_BIOME_TORCH_PLACE_STYLE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_BIOME_TORCH_HOLD_STYLE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_BIOME_CAMPFIRE_PLACE_STYLE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_BIOME_CAMPFIRE_HOLD_STYLE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TORCH_GODS_FLAVOR => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CONSUME_FLEXIBLE_WAND_MATERIAL => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_PLACEMENT_PREVIEW_OPACITY => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
