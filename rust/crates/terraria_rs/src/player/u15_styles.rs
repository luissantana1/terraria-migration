//! ABI 33 unit 15 `styles`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_APPLY_USE_STYLE` (240): `ItemCheck_ApplyUseStyle(float mountOffset, Item sItem, Rectangle heldItemFrame)`
//! * `PLAYER_ENTRY_APPLY_HOLD_STYLE` (241): `ItemCheck_ApplyHoldStyle(float mountOffset, Item sItem, Rectangle heldItemFrame)`
//! * `PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT` (242): `ApplyItemPositionOffsetFromMount(ref Vector2 pos)`
//! * `PLAYER_ENTRY_APPLY_HEAD_OFFSET_FROM_MOUNT` (243): `ApplyHeadOffsetFromMount(ref Vector2 pos)`
//! * `PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE` (244): `GetAdjustedItemScale(Item item) -> float`
//! * `PLAYER_ENTRY_APPLY_RANGE_COMPENSATION` (245): `ApplyRangeCompensation(float rangeCompensation, Vector2 startPos, Vector2 targetPos) -> Vector2`
//! * `PLAYER_ENTRY_CAN_VISUALLY_HOLD_ITEM` (246): `CanVisuallyHoldItem(Item item) -> bool`
//! * `PLAYER_ENTRY_FLIP_ITEM_LOCATION_FOR_GRAVITY` (247): `FlipItemLocationAndRotationForGravity()`
//! * `PLAYER_ENTRY_GET_ARM_POSITION` (248): `GetArmPosition() -> Vector2`
//!
//! Source (pristine Player.cs, ~1523 lines): ItemCheck_ApplyUseStyle 51378-52103, ItemCheck_ApplyHoldStyle 50931-51284, GetArmPosition 51294-51314, GetFrontHandPosition 51316-51346, GetBackHandPosition 51348-51376, ApplyItemPositionOffsetFromMount 52105-52262, ApplyHeadOffsetFromMount 52264-52365, FlipItemLocationAndRotationForGravity 52367-52375, CanVisuallyHoldItem 50887-50929, GetItemDrawFrame 42953-42975, GetAdjustedItemScale 42977-42985, ApplyMeleeScale 42987-42993, ApplyRangeCompensation 42995-43005.
//!
//! Ids: presentation and service `player_unit_id(15, 0..=999)` = 215000..=215999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit15Styles.cs` (`PresentationUnit15` / `ServiceUnit15`).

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
        PLAYER_ENTRY_APPLY_USE_STYLE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_HOLD_STYLE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_HEAD_OFFSET_FROM_MOUNT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_RANGE_COMPENSATION => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CAN_VISUALLY_HOLD_ITEM => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_FLIP_ITEM_LOCATION_FOR_GRAVITY => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_ARM_POSITION => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
