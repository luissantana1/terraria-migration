//! Plan 70 8g (user decision of 2026-12-16): the creative research (sacrifice) confirm click, local command kind 22
//! (`PLAYER_LOCAL_CMD_SACRIFICE`), entry 916 (`PLAYER_ENTRY_SACRIFICE`), unit 57 (after the power's 915; inside the unit's 16 slots
//! 912..927, so `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts (`GameContent/UI/Elements/UICreativeInfiniteItemsDisplay.cs` 464-486, `GameContent/Creative/CreativeUI.cs` 266-329,
//! `ItemsSacrificedUnlocksTracker.cs`):
//! * The confirm button's click (and `SacrificeItemInSacrificeSlot`) is `SacrificeWhatYouCan`: `GetSacrificeNumbers`, then
//!   `Main.CreativeMenu.SacrificeItem(out n)`. The item that is sacrificed is the SACRIFICE SLOT's item (`CreativeUI._itemSlotsForUI[0]`,
//!   managed, not the mouse item and not in the snapshot or the item rows). `SacrificeItem`: `TryGetSacrificeNumbers(item.type)` (false:
//!   `CannotSacrifice`), remainder = clamp(needed - have, 0, needed) (0: `CannotSacrifice`), `n = min(remainder, item.stack)`, the
//!   request packet (`SendToServer`), `RegisterItemSacrifice(type, n)` (research progress, unlock, `LastEditId`), `item.stack -= n`
//!   (air at 0), the rest of the stack goes back to the player (`GetItem`, `ReturnItemFromSlot`); the result is `SacrificedAndDone` when
//!   `n == remainder`, else `SacrificedButNotDone`.
//! * The sounds (63 at the burst, 64 at the completion) belong to the UI's animation (`creative_sacrifice.rs` `visual_frame`), not to the
//!   click; the executor plays none. The UI reply (`apply_result`: animation timer, `_researchComplete`, the remembered numbers) is the
//!   sender's, from `n` and `n == remainder`.
//!
//! Layout (`ints`): `ints[0]` the item type (1..`VANILLA_ITEM_COUNT`), `ints[1]` the count to sacrifice (1..=[`MAX_COUNT`]), `ints[2]`
//! the facts word ([`SacrificeWord`], below; a negative word or a reserved bit is malformed). The record is what the sacrifice page's
//! out event produces (`SacrificeRequest { item_id, amount_have, amount_needed }` plus the slot's stack): item type = `item_id`, count =
//! `min(clamp(amount_needed - amount_have, 0, amount_needed), slot stack)`.
//!
//! Facts (sender): bit 0 `window_open` (`CreativeMenu.Enabled`, not blocked), bit 1 `click` (the confirm click), bit 2 `journey`
//! (`Main.IsJourneyMode`), bit 3 `research_page` (`IsShowingResearchMenu`: the sacrifice page is the shown page), bit 4 `numbers_ok`
//! (`TryGetSacrificeNumbers(type)`: the catalog has this item), bit 5 `count_fits` (the count equals `min(remainder, slot stack)` and the
//! remainder is not 0). Bits 6..=30 are reserved.
//!
//! What the sim can and cannot see: nothing of the slot (item, stack) or the tracker is in the snapshot or the item rows, so the native
//! verdict checks the record's shape and the sender's facts only; the executor (`PlayerSlotCalls.cs` op 22) re-checks every one of them
//! against the managed state before it calls `SacrificeItem` and declines (nothing runs) on any mismatch.
//!
//! Output: ONE op, CALL 866 op 22 (`SLOT_FX_SACRIFICE`): i2 the item type, i3 the count. Multiplayer (`netMode != 0`) declines until
//! step 13 (decision 113): the managed click sends its request and the server's tracker answers there.

/// The facts word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SacrificeWord {
    /// `CreativeMenu.Enabled` and not blocked.
    pub window_open: bool,
    /// The confirm click.
    pub click: bool,
    /// `Main.IsJourneyMode`.
    pub journey: bool,
    /// `IsShowingResearchMenu` (the sacrifice page is shown).
    pub research_page: bool,
    /// `TryGetSacrificeNumbers` knows the item.
    pub numbers_ok: bool,
    /// The count is `min(remainder, slot stack)` and the remainder is not 0.
    pub count_fits: bool,
}

impl SacrificeWord {

    /// The word's bits.
    pub fn encode(self) -> i32 {
        (self.window_open as i32)
            | ((self.click as i32) << 1)
            | ((self.journey as i32) << 2)
            | ((self.research_page as i32) << 3)
            | ((self.numbers_ok as i32) << 4)
            | ((self.count_fits as i32) << 5)
    }
}
