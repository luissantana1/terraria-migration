//! ABI 33 unit 22 `place_misc`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_PLACE_WALLS` (352): `PlaceThing_Walls()`
//! * `PLAYER_ENTRY_PLACE_LOCK_CHEST` (353): `PlaceThing_LockChest()`
//! * `PLAYER_ENTRY_PLACE_ITEM_IN_EXTRACTINATOR` (354): `PlaceThing_ItemInExtractinator(ref ItemCheckContext context)`
//! * `PLAYER_ENTRY_PLACE_XMAS_TREE_TOPS` (355): `PlaceThing_XMasTreeTops()`
//! * `PLAYER_ENTRY_PLACE_CANNON_BALL` (356): `PlaceThing_CannonBall()`
//! * `PLAYER_ENTRY_PLACE_PAINT_SCRAPER` (357): `PlaceThing_PaintScraper()`
//! * `PLAYER_ENTRY_PLACE_PAINT_ROLLER` (358): `PlaceThing_PaintRoller()`
//! * `PLAYER_ENTRY_PLACE_PAINTBRUSH` (359): `PlaceThing_Paintbrush()`
//! * `PLAYER_ENTRY_BLOCK_PLACEMENT_FOR_ASSORTED_THINGS` (360): `PlaceThing_Tiles_BlockPlacementForAssortedThings(bool canPlace) -> bool`
//! * `PLAYER_ENTRY_CHECK_ROPE_USABILITY` (361): `PlaceThing_Tiles_CheckRopeUsability(bool canUse) -> bool`
//! * `PLAYER_ENTRY_CHECK_WAND_USABILITY` (362): `PlaceThing_Tiles_CheckWandUsability(bool canUse) -> bool`
//! * `PLAYER_ENTRY_CHECK_FLEXIBLE_WAND` (363): `PlaceThing_Tiles_CheckFlexibleWand(bool canUse) -> bool`
//! * `PLAYER_ENTRY_CHECK_GAMEPAD_TORCH_USABILITY` (364): `PlaceThing_Tiles_CheckGamepadTorchUsability(bool canUse) -> bool`
//! * `PLAYER_ENTRY_TRY_PAINTING` (365): `TryPainting(int x, int y, bool paintingAWall = false, bool applyItemAnimation = true)`
//! * `PLAYER_ENTRY_SHOOT_FROM_CANNON` (366): `ShootFromCannon(int x, int y)`
//!
//! Source (pristine Player.cs, ~1027 lines): PlaceThing_Tiles_BlockPlacementForAssortedThings 41442-41766, PlaceThing_Tiles_CheckRopeUsability 41912-41952, PlaceThing_Tiles_CheckFlexibleWand 41954-41959, TryGetFlexibleWandAvailableUsageCount 41961-41979, PlaceThing_Tiles_CheckWandUsability 41981-41997, PlaceThing_Tiles_CheckGamepadTorchUsability 41999-42007, PlaceThing_Walls 39997-40031, PlaceThing_Walls_FillEmptySpace 40033-40112, PlaceThing_TryReplacingWalls 40217-40230, PlaceThing_ValidWallForReplacement 40232-40240, PlaceThing_LockChest 42009-42069, PlaceThing_ItemInExtractinator 42071-42104, TryGettingItemTraderFromBlock 42106-42114, PlaceThing_XMasTreeTops 42116-42199, PlaceThing_CannonBall 42201-42213, PlaceThing_PaintScraper 42215-42227, PlaceThing_PaintScraper_LongMoss 42229-42275, PlaceThing_PaintScraper_TryScraping 42277-42296, PlaceThing_PaintRoller 42298-42314, PlaceThing_Paintbrush 42316-42332, FindPaintOrCoating 42334-42351, TryPainting 42353-42367, ApplyCoating 42369-42399, ApplyPaint 42401-42431, ShootFromCannon 42433-42477, ExtractinatorUse 42479-42486, DropItemFromExtractinator 42488-42496.
//!
//! Ids: presentation and service `player_unit_id(22, 0..=999)` = 222000..=222999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit22PlaceMisc.cs` (`PresentationUnit22` / `ServiceUnit22`).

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
        PLAYER_ENTRY_PLACE_WALLS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PLACE_LOCK_CHEST => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PLACE_ITEM_IN_EXTRACTINATOR => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PLACE_XMAS_TREE_TOPS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PLACE_CANNON_BALL => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PLACE_PAINT_SCRAPER => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PLACE_PAINT_ROLLER => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PLACE_PAINTBRUSH => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_BLOCK_PLACEMENT_FOR_ASSORTED_THINGS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CHECK_ROPE_USABILITY => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CHECK_WAND_USABILITY => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CHECK_FLEXIBLE_WAND => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CHECK_GAMEPAD_TORCH_USABILITY => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_PAINTING => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_SHOOT_FROM_CANNON => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
