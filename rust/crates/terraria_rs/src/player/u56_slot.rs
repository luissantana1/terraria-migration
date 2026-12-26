//! Plan 70 8d2a-4a, unit 56 `slot` (decision 33, command kind C `SLOT_RIGHT`): `ItemSlot.RightClick(Item[] inv, int context,
//! int slot)` (pristine UI/ItemSlot.cs 1614-1694, `PickupItemIntoMouse` 1695-1746, `RefreshStackSplitCooldown` 1752-1762),
//! **plain pickup of contexts 0 (inventory grid) and 2 (ammo) only**, on the local player's own inventory.
//!
//! * `PLAYER_ENTRY_SLOT_RIGHT` (896). Item table: rows 0..=58 are `Player.inventory` (the row of `inv[slot]` is `slot`), row 59
//!   is the loose `Main.mouseItem` (the wrapper pins it as loose 0; the host writes it back like any dirty row).
//! * Inputs (ints, the wrapper builds them from what vanilla reads): `i0` context, `i1` slot, `i2` flag bits
//!   ([`SLOT_FLAG_MOUSE_RIGHT`] ..), `i3` `Main.stackSplit`, `i4` `Main.superFastStack`, `i5` `Main.stackDelay`. The client
//!   keeps `stackSplit` and `stackDelay` (decision 36); `superFastStack` is the client's shift-click counter (`Main.cs` 63134-
//!   63170); `mouseRight`, `mouseRightRelease` and `UsingGamepadUI` are input state; `LocalPlayerHasPendingInventoryActions`
//!   reads the client's `FakeCursorItem` and crafting requests; `canItemSwapAt[context]`, `ItemID.Sets.OpenableBag`,
//!   `ItemID.Sets.HasItemSwap` and `Item.CanBeEquipped()` are static facts the host computes for `inv[slot]`. `itemAnimation`
//!   is the record's.
//! * Output (DONE `ints[0]`): the new `Main.stackSplit` (`RefreshStackSplitCooldown` ran once per picked item).
//! * Declines (nothing mutated, the managed body runs): a context other than 0 or 2, a slot outside 0..=57, and every branch
//!   that is not the plain pickup when the right button was released: `TryOpenContainer` (8d2e), `TryItemSwap`, `SwapEquip`
//!   (kind E). A held button (no release) on those branches returns without a change, as vanilla does.
//! * Effects: the pick itself is native (field copies; `Clone()` is a copy of the record, `new Item()` is
//!   [`ItemRecord::new_item`]); `AnnounceTransfer` and `CoinSlot.ForceSlotState` are CALL [`PLAYER_CALL_SLOT_FX`]; the sound
//!   (`SoundEngine.PlaySound(12)`) is a sound command. Contexts 0 and 2 have no `NetMessage` and no achievement in this path.
//!
//! Locals: `locals[0]` loop index, `locals[1]` loop count, `locals[2]` stack split, `locals[3]` context, `locals[4]` slot,
//! `locals[5]` stack delay.

use super::*;

pub const SLOT_FLAG_MOUSE_RIGHT: i32 = 1 << 0;
pub const SLOT_FLAG_MOUSE_RIGHT_RELEASE: i32 = 1 << 1;
pub const SLOT_FLAG_GAMEPAD_UI: i32 = 1 << 2;
/// `Main.LocalPlayerHasPendingInventoryActions()`.
pub const SLOT_FLAG_PENDING_ACTIONS: i32 = 1 << 3;
/// `ItemSlot.canItemSwapAt[context]`.
pub const SLOT_FLAG_CAN_ITEM_SWAP_AT: i32 = 1 << 4;
/// `ItemID.Sets.OpenableBag[inv[slot].type]`.
pub const SLOT_FLAG_OPENABLE_BAG: i32 = 1 << 5;
/// `ItemID.Sets.HasItemSwap[inv[slot].type]`.
pub const SLOT_FLAG_HAS_ITEM_SWAP: i32 = 1 << 6;
/// `inv[slot].CanBeEquipped()`.
pub const SLOT_FLAG_CAN_BE_EQUIPPED: i32 = 1 << 7;

/// The packed third int of a kind C record (`PLAYER_LOCAL_CMD_SLOT_RIGHT`): bits 0..8 the `SLOT_FLAG_*`, bits 8..16
/// `superFastStack`, bits 16..24 `stackDelay`, bits 24..32 `stackSplit` (the client's clocks, decision 36; values are small).
pub fn pack_right_word(flags: i32, super_fast_stack: i32, stack_delay: i32, stack_split: i32) -> i32 {
    (flags & 0xFF) | ((super_fast_stack & 0xFF) << 8) | ((stack_delay & 0xFF) << 16) | ((stack_split & 0xFF) << 24)
}

/// The entry arguments (`PLAYER_ENTRY_SLOT_RIGHT`) of a kind C record: the same call the managed wrapper makes.
pub fn right_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    let w = ints[2];
    OutWriter::done().int(ints[0]).int(ints[1]).int(w & 0xFF).int((w >> 24) & 0xFF).int((w >> 8) & 0xFF).int((w >> 16) & 0xFF).build().unwrap_or_default()
}

// ---- Plan 70 8d2e part D: the open container's rows (contexts 3, 4, 32) ----
//
// Context 3 is the open world chest (`Main.chest[record.chest]`), contexts 4 and 32 the open bank (`record.chest` -2..-5,
// `GetCurrentContainer()`). The rows are the native chest store's (`chest_store`), keyed by `snapshot::container_key(who_am_i,
// chest)`; the item table is not used for them. A row that is absent, or a slot outside the container, declines before any write.

// ---- Plan 70 8d2a-4b: ItemSlot.LeftClick (entry 897, kind B `SLOT_LEFT`) ----
//
// LeftClick on contexts 0 (inventory grid) and 2 (ammo) on the local player's own inventory, `case 0` of the switch only
// (PickItemMovementAction: context 0 is always 0, context 2 is 0 only when the carried item FitsAmmoSlot). Native: the
// pending return, `newAndShiny`, the release-click early returns (animation, time), MouseItemSwap (retainFavoriteOnMoveAt
// is true for both contexts, so no favourite clear), the merge into the carried stack (CanStack, favourite swap, overflow).
// Declined before any write: a release with `Main.cursorOverride` in 2, 3, 6..10 (OverrideLeftClick's cursor paths, kinds A
// and D, S5) and a release with the tile-entity shift path (`PerformShiftClickAction`). Effects, in vanilla's order, are
// CALL 866 (AnnounceTransfer op 0, notify op 2, the coin slot op 1) and the sound 7.
//
// Inputs (ints): `i0` context, `i1` slot, `i2` the `SLOT_L_FLAG_*` bits. Output: DONE with no ints.
// Locals: none; the effects are queued in `state.extra` (mask in `extra[0]`, announce 1 in 1..=4, notify in 5..=6,
// announce 2 in 7..=10, the coin slot and context in 11 and 12).

pub const SLOT_L_FLAG_MOUSE_LEFT: i32 = 1 << 0;
pub const SLOT_L_FLAG_MOUSE_LEFT_RELEASE: i32 = 1 << 1;
/// `Main.mouseItem.FitsAmmoSlot()` (context 2 only).
pub const SLOT_L_FLAG_MOUSE_FITS_AMMO: i32 = 1 << 3;
/// `Main.cursorOverride` is one of 2, 3, 6, 7, 8, 9, 10 (OverrideLeftClick acts): the host declines a release with it.
pub const SLOT_L_FLAG_OVERRIDE_CURSOR: i32 = 1 << 4;
/// `tileEntityAnchor.IsInValidUseTileEntity() && ShiftInUse` (OverrideLeftClick's shift path): the host declines a release with it.
pub const SLOT_L_FLAG_SHIFT_TILE_ENTITY: i32 = 1 << 5;
/// `requests` bit 15, `Main.keyState.PressingShift()` (decision 36). Not read by the plain path.
pub const SLOT_L_FLAG_SHIFT_HELD: i32 = 1 << 6;
/// `requests` bit 16, `Main.keyState.PressingControl()` (decision 36). Not read by the plain path.
pub const SLOT_L_FLAG_CONTROL_HELD: i32 = 1 << 7;

/// The entry arguments of a kind B record (`PLAYER_LOCAL_CMD_SLOT_LEFT`): the three ints as they are.
pub fn left_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

// ---- Plan 70 8d2b: the alternate click's trash action (entry 898, kind D `SLOT_ALT`) ----
//
// `ItemSlot.OverrideLeftClick` case 6 (pristine UI/ItemSlot.cs 702-885, cursor override 6 = `AlternateClickAction.Trash`),
// on contexts 0 and 2 of the local player's own inventory, reached through `LeftClick` on a release (the 897 wrapper routes
// the release with cursor 6 here; vanilla's `OverrideLeftClick` runs inside `LeftClick` after the pending return and
// `newAndShiny`). Vanilla's order, native: `trashItem = item.Clone()` (the research call is Journey only: declined), the
// sound `TrashItem`, the sound 7, `AnnounceTransfer(trash, context, 6)`, `item.TurnToAir()`, `CoinSlot.ForceSlotState`.
//
// Who chooses the action: `GetAlternateClickAction` (choice from the row, the modifier keys and the options) runs on the
// client, as the `OverrideHover` result, and the record carries its cursor value. The sim does not re-derive it.
// Declined before any write (the managed `LeftClickCSharp` runs): a cursor value other than 6, a release that is not
// there, the tile-entity shift path (`ShiftInUse`, which includes `ItemSlot.ShiftForcedOn`: the gamepad hint's forced
// shift, folded into this bit by the wrapper), an open menu or chest or shop (`SLOT_ALT_FLAG_MENU`: the decision 34
// chests and the shop and the reforge, guide and research menus write other state), Journey mode (the research call,
// S5), a favourite item (vanilla's choice is null for a favourite) and an air slot.
//
// Inputs (ints): `i0` context, `i1` slot, `i2` the cursor value, `i3` the `SLOT_ALT_FLAG_*` bits. Output: DONE with no ints.
// Loose row 60 is `trashItem` (the wrapper passes it as loose 1). Effects are queued in `state.extra` (mask in `extra[0]`).

pub const SLOT_ALT_ACTION_TRASH: i32 = 6;
pub const SLOT_ALT_FLAG_MOUSE_LEFT: i32 = 1 << 0;
pub const SLOT_ALT_FLAG_MOUSE_LEFT_RELEASE: i32 = 1 << 1;
/// A chest, the shop, the research menu, the reforge menu or the guide craft menu is open.
pub const SLOT_ALT_FLAG_MENU: i32 = 1 << 3;
/// `tileEntityAnchor.IsInValidUseTileEntity() && ShiftInUse` (OverrideLeftClick's first branch; `ShiftInUse` includes the
/// gamepad hint's `ShiftForcedOn`).
pub const SLOT_ALT_FLAG_SHIFT_TILE_ENTITY: i32 = 1 << 4;
/// `Main.IsJourneyMode`: the research call (TryResearchingItem) runs, which needs the research state (S5).
pub const SLOT_ALT_FLAG_JOURNEY: i32 = 1 << 5;

/// The packed second word of a kind D record: the cursor value in bits 0..8, the `SLOT_ALT_FLAG_*` bits from bit 8.
pub fn pack_alt_word(action: i32, flags: i32) -> i32 {
    (action & 0xFF) | ((flags & 0xFFFF) << 8)
}

/// The entry arguments (`PLAYER_ENTRY_SLOT_ALT`) of a kind D record: context, slot, cursor value, flags.
pub fn alt_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    let w = ints[2];
    OutWriter::done().int(ints[0]).int(ints[1]).int(w & 0xFF).int((w >> 8) & 0xFFFF).build().unwrap_or_default()
}

// ---- Plan 70 8d2b: the favourite toggle (entry 899, kind A `SLOT_TOGGLE`) ----
//
// `ItemSlot.OverrideLeftClick` case 3 (cursor override 3, set by `OverrideHover` while the favourite key is held), on
// contexts 0 and 2 (`canFavoriteAt`): `ToggleFavorited(item)`, `item.favorited = !item.favorited` then `PlaySound(12)`, and
// LeftClick returns. Vanilla order inside LeftClick: the pending return, `newAndShiny = false`, then OverrideLeftClick (the
// tile-entity shift branch first). Declined before any write (the managed body runs): no release, `canFavoriteAt` false
// (the loadout share branch is for the armour and dye contexts only: not in 0 and 2), and the tile-entity shift path.
// Inputs (ints): `i0` context, `i1` slot, `i2` the `SLOT_T_FLAG_*` bits. Output: DONE with no ints.

pub const SLOT_T_FLAG_MOUSE_LEFT: i32 = 1 << 0;
pub const SLOT_T_FLAG_MOUSE_LEFT_RELEASE: i32 = 1 << 1;
/// `canFavoriteAt[context]` (true for contexts 0, 1, 2 and 32; the wrapper passes it, the entry takes contexts 0 and 2).
pub const SLOT_T_FLAG_CAN_FAVORITE: i32 = 1 << 3;

/// The entry arguments (`PLAYER_ENTRY_SLOT_TOGGLE`) of a kind A record: context, slot, flags.
pub fn toggle_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

// ---- Plan 70 8d2c: ItemSlot.RightClick's equipment branches (entry 900, kind E `EQUIP_SWAP`) ----
//
// Vanilla `RightClick` (pristine UI/ItemSlot.cs 1614-1694), context 0 (the only context here: `canItemSwapAt[2]` is false and
// the equip switch has no case 2). Order: the pending return; `inv[slot].newAndShiny = false`; the `itemAnimation > 0` return;
// `!Main.mouseRight` returns; then, when the mouse is air or cannot stack with the slot: the openable bag (TryOpenContainer,
// 8d2e: declined), `canItemSwapAt[0] && stack == 1 && HasItemSwap` -> `if (mouseRightRelease) TryItemSwap(inv[slot])` and return;
// the equip case (`stack == 1 && !UsingGamepadUI && (CanBeEquipped || dye > 0)`) -> `if (mouseRightRelease) SwapEquip(inv, 0,
// slot)` and return.
//
// What is native: the decision (a pure function of the flags, so every decline happens before any write) and the newAndShiny
// clear. What is not native: the swap bodies. `TryItemSwap` and `SwapEquip` (with `DyeSwap`, `ArmorSwap`, `EquipSwap`,
// `DisplayTransfer_TwoWay` and `AfterItemSwap`) run as host CALLs (PLAYER_CALL_SLOT_FX ops 5 and 6). Native ports of them need
// two values that are not in the snapshot (`ItemSlot.dyeSwapCounter`, which picks the dye slot, and `Main.EquipPageSelected`,
// the client's equipment page): see plan 70, "8d2c status", the questions for the user.
// Inputs (ints): `i0` context, `i1` slot, `i2` the `SLOT_E_FLAG_*` bits. Output: DONE with no ints.

pub const SLOT_E_FLAG_MOUSE_RIGHT: i32 = 1 << 0;
pub const SLOT_E_FLAG_MOUSE_RIGHT_RELEASE: i32 = 1 << 1;
/// `Main.mouseItem.IsAir || !Item.CanStack(inv[slot], Main.mouseItem)`: the branch chain is reached only then.
pub const SLOT_E_FLAG_MOUSE_CANNOT_STACK: i32 = 1 << 4;
/// `inv[slot].stack == 1 && (inv[slot].CanBeEquipped() || inv[slot].dye > 0)` (the case 0 equip branch).
pub const SLOT_E_FLAG_EQUIP: i32 = 1 << 7;
/// `player.itemAnimation > 0` (RightClick returns after the newAndShiny clear).
pub const SLOT_E_FLAG_ITEM_ANIMATION: i32 = 1 << 8;

/// The entry arguments (`PLAYER_ENTRY_SLOT_EQUIP`) of a kind E record: the three ints as they are.
pub fn equip_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

// ---- Plan 70 8d2d: the hide-icon clicks of the equipment pages (entry 901, kind F `HIDE_TOGGLE`) ----
//
// Vanilla (pristine Main.cs): page 0 accessory hide, 42314-42333 (`hideVisibleAccessory[slot]` for slots 3..=9; no
// `mouseLeftRelease` clear); misc page pet and light, 42119-42145 (`TogglePet` / `ToggleLight` for misc slots 0 and 1, then
// `mouseLeftRelease = false`); misc page super cart, 42147-42170 (`enabledSuperCart` flipped when `unlockedSuperCart`, then
// `mouseLeftRelease = false`). Each click plays sound 12. A click needs the button held and released, the mouse air (no carried
// item) and the cursor on the icon (the client's hit test, `!IgnoreMouseInterface` included).
//
// What is native: the decision (every decline before any write), the buff clear of `TogglePet` / `ToggleLight` (ClearBuff, entry
// 450 through a CALL, the 27 rule of `ToggleLight`: ClearBuff 102 and 101), the super cart flip (the record's
// `enabled_super_cart`) and the sound. What is a host CALL: the flip of the managed hide bit (`hideVisibleAccessory[slot]` or
// `hideMisc[slot]`, op 7), which the managed side owns (the snapshot reads it, and no native field exists); the result is the new bit.
// Inputs (ints): `i0` toggle, `i1` slot, `i2` the `SLOT_H_FLAG_*` bits. Output: DONE, no ints.

/// Toggle 1: `TogglePet` (slot 0) or `ToggleLight` (slot 1), `hideMisc[slot]` (misc page).
pub const SLOT_H_TOGGLE_MISC: i32 = 1;
/// `Main.mouseLeft && Main.mouseLeftRelease` (the click).
pub const SLOT_H_FLAG_MOUSE_LEFT: i32 = 1 << 0;
pub const SLOT_H_FLAG_MOUSE_LEFT_RELEASE: i32 = 1 << 1;
/// `Main.mouseItem.IsAir` (the icon branch needs an empty cursor).
pub const SLOT_H_FLAG_MOUSE_AIR: i32 = 1 << 2;
/// The cursor is on the icon's rectangle and `!PlayerInput.IgnoreMouseInterface` (the client's hit test).
pub const SLOT_H_FLAG_ON_ICON: i32 = 1 << 3;

/// The entry arguments (`PLAYER_ENTRY_SLOT_HIDE`) of a kind F record: the three ints as they are.
pub fn hide_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

// ---- Plan 70 8d2e E-a, kind G `CHEST_BUTTON` (command kind 8), entry 902 ----
// Wire format (fixed by E-a; the command record is [`PlayerLocalCommand`] with `kind` 8, `reserved` 0): `ints[0]` the button
// id, `ints[1]` and `ints[2]` reserved and 0. Entry args: the same three ints. Output: DONE, no ints.
// * Button 4, Sort: native (E2-3, decisions 47 and 48): `native_sort_plan` / `native_sort_step`, the glow as CALL op
//   `SLOT_FX_SET_GLOW` (10), one per resume, then the rows. The host `ItemSorting.SortChest()` (CALL op `SLOT_FX_SORT_CHEST`, 9,
//   i2 = the open container) runs only on a decline (netMode 1, a missing table or name, a `SortError`, an overflow spawn or a sync slot).
// * `record.chest == -1` (nothing open): DONE with no work, as vanilla's `SortChest` does (`chest != -1`).
// * Declines, before any write, so the managed `ChestUI` body runs: buttons 0 to 3 (LootAll, DepositAll, QuickStack, Restock:
//   E-b to E-d), any other id, reserved words not zero, and a container below -5.
// The button ids are vanilla's `ChestUI.DrawButtons` ids (`ChestUI.cs` 20-41, the `switch` at 255-285).

pub const CHEST_BUTTON_LOOT_ALL: i32 = 0;
pub const CHEST_BUTTON_DEPOSIT_ALL: i32 = 1;
pub const CHEST_BUTTON_QUICK_STACK: i32 = 2;
pub const CHEST_BUTTON_RESTOCK: i32 = 3;
pub const CHEST_BUTTON_SORT: i32 = 4;

/// The entry arguments (`PLAYER_ENTRY_CHEST_BUTTON`) of a kind G record: the three ints as they are.
pub fn chest_button_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

// ---- Plan 70 8d4b, kind I `INV_SORT` (command kind 9), entry 903: the inventory sort button ----
//
// Vanilla `Main.DrawInventory` 42772-42782: a click (`mouseLeft && mouseLeftRelease`, outside the pending actions) calls
// `ItemSorting.SortInventory()` (1560) and then `SoundEngine.PlaySound(12)`. `SortInventory` does nothing when
// `HasLockedInventory()` (`IsStackingItems()` or the pending flag); otherwise `SortCoins` (unless `HasItem(905)`), `SortAmmo`,
// then `Sort` over the non-ignored slots. Order here: glows (CALL 866 op 10, one per resume), the changed rows written with
// `write_slot`, then sound 12 (`PLAYER_CMD_SOUND`), then DONE. With the pending flag the click is gated off before the call
// (Main.cs 42760): no sort, no sound, DONE only (decision 62). A stack-bit lock sorts nothing but still plays sound 12 (vanilla).
//
// Wire format (fixed by 8d4b): the command record is [`PlayerLocalCommand`] with `kind` 9, `reserved` 0; `ints[0]` the flags
// (only `SLOT_FLAG_PENDING_ACTIONS` may be set), `ints[1]` and `ints[2]` reserved and 0. Entry args: the same three ints.
// Declines before any write (the managed body runs): malformed flags or reserved words, an absent inventory row.
// Native plan declines to the host CALL `SLOT_FX_SORT_INVENTORY` (11, plan 70 8d4c; the host runs vanilla `SortInventory()`):
// netMode 1, a `SortError`, a missing table or name, an overflow spawn (coins that do not fit), a `SetDefaults` failure.
// The host route is followed by sound 12 as in vanilla.

// ---- Plan 70 8d5c-2, kind J `SHOP_BUY` (command kind 10), entry 904: the NPC shop buy click (VALIDATION SUBSET) ----
//
// Vanilla `ItemSlot.HandleShopSlot` (pristine UI/ItemSlot.cs 2013-2060) on context 15 (the shop grid): the click runs only
// when `Main.stackSplit <= 1` and the button is valid (the left click only when `PickItemMovementAction` returns 3, 1544-1550);
// it buys `superFastStack + 1` times (`GetBulkBuyAmount` for bulk items), each time `Player.BuyItem` removes the coins
// (inventory 54..58 and the four banks), the bought item goes to the carried row (59), sound 18 (or 7), `shopSellbackHelper`
// and the buy-once stock change.
//
// Status (8d5f-3): the right click's purchase is native (`shop_buy.rs`, entry 904 through `shop_buy::start`): the verdict decides,
// the loop runs for `Buyable`. The left click, a prefixed row, a custom currency and the managed decline cases stay declined. The
// word layout (`ints[2]`): bits 0..8 `stackSplit`, 8..16 `superFastStack`, 16 `cursorOverride == 2`, 17..25 `stackDelay`, 25 pending
// inventory actions, 26 `ShiftInUse`; bits 27..31 reserved (must be 0). The host part is CALL op 12 (`SLOT_FX_SHOP_BUY_STATE`).

// Shop rows: the open shop's rows (`chest_store::shop_row`), pushed with the snapshot each tick (sim/mod.rs push). The coins:
// `Utils.CoinsCount` over inventory 54..58 and the four banks (piggy, safe, forge, void vault). The carried row: row 59.

// ---- Plan 70 8d2e E-b: DepositAll (button 1) and QuickStack (button 2), native ----
//
// Vanilla `ChestUI.DepositAll` (pristine ChestUI.cs 471-656) and `QuickStack` (657-822) on the owner's inventory rows 10..49
// (and 10..53 for the banks) and the open container's store rows. Effects, in vanilla's order: `SoundEngine.PlaySound(7)` per
// move (`PLAYER_CMD_SOUND`), and for DepositAll `CoinSlot.ForceSlotState(slot, 0, inv[slot])` per qualifying slot (CALL 866 op 1).
// `ItemSlot.DisplayTransfer_OneWay` is a no-op here (`TryDisplayTransfer` returns false, pristine ItemSlot.cs 3471), so it is not
// an effect. Declined before any write: netMode 1 (the sync messages stay host-side), chest -1 and below -5 (vanilla throws or
// has no container), and an absent row. DepositAll always calls MoveCoins on its target; QuickStack only on the banks (-2..-5).
// MoveCoins itself is native since E-d (`run_move_coins`, before the loops; its sound is yielded first).
//
// Each command is yielded after the writes of its move, with the next state already stored; the sound does not read state, so
// the order of the write and the sound is not observable. The loops keep their position in `locals` (`CD_*`) and, for QuickStack,
// the dictionary of vanilla's `dictionary` (the inventory slots whose type is in a container row, not favourited) in `extra[0..2]`.

// ---- Plan 70 8d2e E-d: `ChestUI.MoveCoins` (pristine ChestUI.cs 993-1204), native ----
//
// DepositAll (button 1) calls it on the owner's inventory and the target container (ChestUI.cs 541-557); QuickStack (button 2) on
// the banks only (665-680). LootAll and Restock never call it (plan 70, E-c "Finding"). The mirror keeps vanilla's order of
// operations and its quirks: the container's coin stacks and empty rows are gathered (the first loop also resets malformed
// rows), the inventory's non-favourited coin stacks (rows 0..57, not 58) are gathered, the copper, silver, gold and platinum counts
// carry at 100 (platinum never carries), each coin slot gets back its own denomination first, then the highest denominations fill
// the other empty rows, then the inventory's emptied slots, then the leftover empty rows. `PlaySound(7)` is last and plays only
// when coins came out of the inventory and none went back into it. Nothing is returned that DepositAll or QuickStack read:
// `Utils.CoinsCount` never sets `overFlowing`, so the vanilla return value is only a difference, and both callers ignore it.
// The effect is the sound command (the caller yields it after the writes). Net mode 1 declines before this (E-b gate).

// ---- Plan 70 8d2e E-c: LootAll (button 0) and Restock (button 3), native ----
//
// Neither vanilla body calls `ChestUI.MoveCoins` (ChestUI.cs 389-469 and 867-992), so coin rows are not a decline here: the coin
// merges of `Player.GetItem` (`DoCoins`) are part of the ported `get_item`.
//
// LootAll (ChestUI.cs 389-469): for each container row with a type (the void vault, -5, also skips favourites) `chest.item[i] =
// player.GetItem(chest.item[i], settings)`, with `LootAllFromChest` (void vault allowed) for a world chest and `LootAllFromBank`
// for the banks; then `CoinSlot.ForceSlotState(i, context, chest.item[i])` (context 3 chest, 4 banks, 32 void vault; CALL 866 op 1).
// Each row's pickup effects (sound, log, popup, notify, Lucy; the same records and CALLs 856-860 as the KillMe pickup) come out in
// the order `get_item` makes them, before the row's writes (the effects read no rows; row 59 carries the popup and notify item).
// The row's plan is recomputed on every resume from the unchanged rows (as the KillMe pickup does); the writes of a row happen
// after its last effect. `IsVoidVaultEnabled` (a host bit, refreshed every tick for the local player as `HasItem(4131)`) is read as
// `HasItem(4131)`; the C# wrapper runs managed when the bit differs. `DisplayTransfer_GetItem` and `GetItemLogger.Start/Stop` have no
// observable effect: there is no CALL op for Start/Stop, so the logger stays disabled and CALL 857's `Add` is a no-op, and the
// logger's entries are only read by the no-op `DisplayTransfer_GetItem`.
// The whole loop is simulated on copies in `start_loot` first; a fault (a lookup with no native copy), a void vault that is not in
// the store, or any error declines before the first write.
//
// Restock (ChestUI.cs 867-992) is `restock_compute` on copies of the inventory rows and the container rows, written back at once,
// then `SoundEngine.PlaySound(7)` when anything moved. `ItemSlot.PickItemMovementAction` is `pick_movement`.

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: i32 = SLOT_FLAG_MOUSE_RIGHT | SLOT_FLAG_MOUSE_RIGHT_RELEASE | SLOT_FLAG_CAN_ITEM_SWAP_AT;

    // ---- 8d2a-4b: ItemSlot.LeftClick (entry 897) ----

    #[test]
    fn a_kind_b_record_becomes_the_entry_arguments() {
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SLOT_LEFT, reserved: 0, ints: [2, 54, SLOT_L_FLAG_MOUSE_LEFT | SLOT_L_FLAG_CONTROL_HELD] };
        let a = left_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [2, 54, SLOT_L_FLAG_MOUSE_LEFT | SLOT_L_FLAG_CONTROL_HELD]);
    }

    #[test]
    fn a_kind_c_record_becomes_the_entry_arguments() {
        let word = pack_right_word(RIGHT, 3, 7, 30);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SLOT_RIGHT, reserved: 0, ints: [2, 55, word] };
        let a = right_entry_args(&cmd);
        assert_eq!({ a.ints }[..6], [2, 55, RIGHT, 30, 3, 7]);
    }

}

#[cfg(test)]
mod alt_tests {
    use super::*;

    const ALT_RELEASE: i32 = SLOT_ALT_FLAG_MOUSE_LEFT | SLOT_ALT_FLAG_MOUSE_LEFT_RELEASE;

    #[test]
    fn a_kind_d_record_becomes_the_entry_arguments() {
        let word = pack_alt_word(SLOT_ALT_ACTION_TRASH, ALT_RELEASE | SLOT_ALT_FLAG_SHIFT_TILE_ENTITY);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SLOT_ALT, reserved: 0, ints: [2, 54, word] };
        assert_eq!({ cmd.kind }, PLAYER_LOCAL_CMD_SLOT_ALT);
        let a = alt_entry_args(&cmd);
        assert_eq!({ a.ints }[..4], [2, 54, 6, (ALT_RELEASE | SLOT_ALT_FLAG_SHIFT_TILE_ENTITY)]);
    }

}
