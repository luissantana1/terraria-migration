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

pub const ADMITTED: bool = true;

pub fn admits(entry: i32) -> bool {
    ADMITTED && (entry == PLAYER_ENTRY_SLOT_RIGHT || entry == PLAYER_ENTRY_SLOT_LEFT || entry == PLAYER_ENTRY_SLOT_ALT || entry == PLAYER_ENTRY_SLOT_TOGGLE || entry == PLAYER_ENTRY_SLOT_EQUIP || entry == PLAYER_ENTRY_SLOT_HIDE || entry == PLAYER_ENTRY_CHEST_BUTTON || entry == PLAYER_ENTRY_INV_SORT || entry == PLAYER_ENTRY_SHOP_BUY || entry == PLAYER_ENTRY_CRAFT || entry == PLAYER_ENTRY_REFORGE || entry == PLAYER_ENTRY_RESPAWN_SKIP || entry == PLAYER_ENTRY_NPC_TALK || entry == PLAYER_ENTRY_ELDER_SLIME_FREE || entry == PLAYER_ENTRY_HAIR_CHANGE || entry == PLAYER_ENTRY_HAIR_BUY)
}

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

pub fn is_container_context(context: i32) -> bool {
    context == 3 || context == 4 || context == 32
}

/// The store key of `context`'s container, or `None` when the open container is not the context's kind (a world chest for
/// context 3, a bank for 4 and 32).
fn context_key(state: &PlayerState, context: i32) -> Option<i32> {
    let chest = state.record.chest;
    if (context == 3) != (chest >= 0) {
        return None;
    }
    crate::sim::snapshot::container_key(state.record.who_am_i as u8, chest)
}

fn container_slot_ok(state: &PlayerState, context: i32, slot: i32) -> Result<(), i32> {
    let key = context_key(state, context).ok_or(PLAYER_ERR_DECLINED)?;
    if slot < 0 || slot as usize >= crate::chest_store::container_len(key) {
        return Err(PLAYER_ERR_DECLINED);
    }
    match crate::chest_store::container_row(key, slot) {
        Some((_, present)) if present != 0 => Ok(()),
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// Row `slot` of `context`'s table: the open container's store row for contexts 3, 4 and 32, the item table otherwise.
fn read_slot(state: &PlayerState, ctx: &PlayerContext, context: i32, slot: i32) -> Result<ItemRecord, i32> {
    if is_container_context(context) {
        let key = context_key(state, context).ok_or(PLAYER_ERR_TABLE)?;
        return match crate::chest_store::container_row(key, slot) {
            Some((r, present)) if present != 0 => Ok(r),
            _ => Err(PLAYER_ERR_TABLE),
        };
    }
    ctx.item_record(slot).ok_or(PLAYER_ERR_TABLE)
}

/// Writes row `slot` of `context`'s table (the store for contexts 3, 4 and 32; a null-free row, presence 1).
fn write_slot(state: &mut PlayerState, ctx: &PlayerContext, context: i32, slot: i32, record: ItemRecord) -> Result<(), i32> {
    if is_container_context(context) {
        let key = context_key(state, context).ok_or(PLAYER_ERR_TABLE)?;
        return crate::chest_store::container_set(key, slot, record, 1).map_err(|_| PLAYER_ERR_TABLE);
    }
    set_item(state, ctx, slot, record)
}

const MOUSE_ROW: i32 = PLAYER_ITEM_ROW_LOOSE_0;
const L_I: usize = 0;
const L_NUM: usize = 1;
const L_SPLIT: usize = 2;
const L_CTX: usize = 3;
const L_SLOT: usize = 4;
const L_DELAY: usize = 5;

const P_HEAD: u16 = 1;
const P_AFTER_ANNOUNCE: u16 = 2;
const P_AFTER_COIN: u16 = 3;
const P_AFTER_SOUND: u16 = 4;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if state.args.kind as i32 == PLAYER_ENTRY_SLOT_LEFT {
        return advance_left(state, host, ctx);
    }
    if state.args.kind as i32 == PLAYER_ENTRY_SLOT_ALT {
        return advance_alt(state, host, ctx);
    }
    if state.args.kind as i32 == PLAYER_ENTRY_SLOT_TOGGLE {
        return advance_toggle(state, host, ctx);
    }
    if state.args.kind as i32 == PLAYER_ENTRY_SLOT_EQUIP {
        return advance_equip(state, host, ctx);
    }
    if state.args.kind as i32 == PLAYER_ENTRY_SLOT_HIDE {
        return advance_hide(state, host, ctx);
    }
    if state.args.kind as i32 == PLAYER_ENTRY_CHEST_BUTTON {
        return advance_chest_button(state, host, ctx);
    }
    if state.args.kind as i32 == PLAYER_ENTRY_INV_SORT {
        return advance_inv_sort(state, host, ctx);
    }
    if state.args.kind as i32 == PLAYER_ENTRY_SHOP_BUY {
        return advance_shop_buy(state, host, ctx);
    }
    if state.args.kind as i32 == PLAYER_ENTRY_CRAFT {
        return match (state.phase, host) {
            (0, None) => super::craft_cmd::start(state, ctx),
            (p, _) if p == super::craft_native::P_CRAFT_AFTER => super::craft_native::drive(state, ctx),
            _ => Err(PLAYER_ERR_BAD_STATE),
        };
    }
    if state.args.kind as i32 == PLAYER_ENTRY_REFORGE {
        return match (state.phase, host) {
            (0, None) => super::reforge_cmd::start(state, ctx),
            (p, _) if p == super::reforge_cmd::P_REFORGE_AFTER => super::reforge_cmd::drive(state, ctx),
            _ => Err(PLAYER_ERR_BAD_STATE),
        };
    }
    if state.args.kind as i32 == PLAYER_ENTRY_RESPAWN_SKIP {
        return match (state.phase, host) {
            (0, None) => super::respawn_skip_cmd::start(state, ctx),
            _ => Err(PLAYER_ERR_BAD_STATE),
        };
    }
    if state.args.kind as i32 == PLAYER_ENTRY_NPC_TALK {
        return match (state.phase, host) {
            (0, None) => super::npc_talk_cmd::start(state, ctx),
            (p, _) if p == super::npc_talk_cmd::P_NPC_TALK_AFTER => super::npc_talk_cmd::drive(state, ctx),
            _ => Err(PLAYER_ERR_BAD_STATE),
        };
    }
    if state.args.kind as i32 == PLAYER_ENTRY_ELDER_SLIME_FREE {
        return match (state.phase, host) {
            (0, None) => super::elder_slime_free_cmd::start(state, ctx),
            (p, _) if p == super::elder_slime_free_cmd::P_ELDER_SLIME_FREE_AFTER => super::elder_slime_free_cmd::drive(state, ctx),
            _ => Err(PLAYER_ERR_BAD_STATE),
        };
    }
    if state.args.kind as i32 == PLAYER_ENTRY_HAIR_CHANGE || state.args.kind as i32 == PLAYER_ENTRY_HAIR_BUY {
        return match (state.phase, host) {
            (0, None) => super::hair_cmd::start(state, ctx),
            (p, _) if p == super::hair_cmd::P_HAIR_AFTER => super::hair_cmd::drive(state, ctx),
            _ => Err(PLAYER_ERR_BAD_STATE),
        };
    }
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (P_AFTER_ANNOUNCE, Some(_)) => {
            pickup_count(state, ctx)
        }
        (P_AFTER_COIN, Some(_)) => {
            let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
            c.ints[0] = 12;
            c.ints[1] = -1;
            c.ints[2] = -1;
            c.ints[3] = 1;
            c.floats[0] = 1.0;
            c.floats[1] = 0.0;
            yield_at(state, P_AFTER_SOUND, c)
        }
        (P_AFTER_SOUND, Some(_)) => {
            // RefreshStackSplitCooldown().
            let split = state.locals[L_SPLIT];
            state.locals[L_SPLIT] = if split == 0 { 30 } else { state.locals[L_DELAY] };
            state.locals[L_I] += 1;
            loop_head(state, ctx)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn finish_with_split(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let split = state.locals[L_SPLIT];
    let c = OutWriter::done().int(split).build()?;
    finish(state, c)
}

fn same_stack(a: &ItemRecord, b: &ItemRecord) -> bool {
    // Item.CanStack: the same type and prefix.
    a.type_ == b.type_ && a.prefix == b.prefix
}

fn is_air(r: &ItemRecord) -> bool {
    // Item.IsAir.
    !(r.type_ > 0 && r.stack > 0)
}

fn start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let context = a.int()?;
    let slot = a.int()?;
    let flags = a.int()?;
    let split = a.int()?;
    let fast = a.int()?;
    let delay = a.int()?;
    let has = |bit: i32| flags & bit != 0;
    let cont = is_container_context(context);
    if cont {
        container_slot_ok(state, context, slot)?;
    } else if (context != 0 && context != 2) || !(0..58).contains(&slot) {
        return Err(PLAYER_ERR_DECLINED);
    }
    let inv = read_slot(state, ctx, context, slot).map_err(|_| PLAYER_ERR_DECLINED)?;
    let mouse = ctx.item_record(MOUSE_ROW).ok_or(PLAYER_ERR_DECLINED)?;
    state.locals[L_SPLIT] = split;
    state.locals[L_CTX] = context;
    state.locals[L_SLOT] = slot;
    state.locals[L_DELAY] = delay;
    state.locals[L_I] = 0;
    // The decisions that read only: vanilla's order, with the declines first (nothing is written before them).
    let pending = has(SLOT_FLAG_PENDING_ACTIONS);
    let animating = state.record.item_animation > 0;
    let mut special = false;
    if !pending && !animating && has(SLOT_FLAG_MOUSE_RIGHT) && context != 6 && context != 34 && (is_air(&mouse) || !same_stack(&inv, &mouse)) {
        let gamepad = has(SLOT_FLAG_GAMEPAD_UI);
        // The equipment case is `case 0, 3, 4, 32` of RightClick's switch (SwapEquip on release: declined here).
        special = (!gamepad && context == 0 && has(SLOT_FLAG_OPENABLE_BAG))
            || (!gamepad && has(SLOT_FLAG_CAN_ITEM_SWAP_AT) && inv.stack == 1 && has(SLOT_FLAG_HAS_ITEM_SWAP))
            || ((context == 0 || cont) && inv.stack == 1 && !gamepad && (has(SLOT_FLAG_CAN_BE_EQUIPPED) || inv.dye > 0));
        if special && has(SLOT_FLAG_MOUSE_RIGHT_RELEASE) {
            return Err(PLAYER_ERR_DECLINED);
        }
    }
    if pending {
        return finish_with_split(state);
    }
    // inv[slot].newAndShiny = false
    if inv.new_and_shiny != 0 {
        let mut r = inv;
        r.new_and_shiny = 0;
        write_slot(state, ctx, context, slot, r)?;
    }
    if animating || !has(SLOT_FLAG_MOUSE_RIGHT) || context == 6 || context == 34 || special {
        return finish_with_split(state);
    }
    if split > 1 || is_air(&inv) {
        return finish_with_split(state);
    }
    state.locals[L_NUM] = fast + 1;
    loop_head(state, ctx)
}

/// The loop's test: `(CanStack(mouse, inv[slot]) && mouse.stack < mouse.maxStack) || mouse.type == 0`.
fn loop_head(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let slot = state.locals[L_SLOT];
    let context = state.locals[L_CTX];
    if state.locals[L_I] >= state.locals[L_NUM] {
        return finish_with_split(state);
    }
    let inv = read_slot(state, ctx, context, slot)?;
    let mouse = ctx.item_record(MOUSE_ROW).ok_or(PLAYER_ERR_TABLE)?;
    if !((same_stack(&mouse, &inv) && mouse.stack < mouse.max_stack) || mouse.type_ == 0) {
        // The loop body does nothing for this and every later iteration (nothing changes between them).
        return finish_with_split(state);
    }
    // PickupItemIntoMouse: `if (Main.mouseItem.type == 0)` clone the slot into the mouse.
    if mouse.type_ == 0 {
        let mut m = inv;
        m.stack = 0;
        m.favorited = (inv.favorited != 0 && inv.stack == 1) as u8;
        set_item(state, ctx, MOUSE_ROW, m)?;
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_ANNOUNCE).int(inv.type_).int(inv.stack).int(state.locals[L_CTX]).int(21).build()?;
        return yield_at(state, P_AFTER_ANNOUNCE, c);
    }
    pickup_count(state, ctx)
}

/// `Main.mouseItem.stack++; inv[slot].stack--; if (inv[slot].stack <= 0) inv[slot] = new Item();` then the coin slot state.
fn pickup_count(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let slot = state.locals[L_SLOT];
    let context = state.locals[L_CTX];
    let mut mouse = ctx.item_record(MOUSE_ROW).ok_or(PLAYER_ERR_TABLE)?;
    mouse.stack += 1;
    set_item(state, ctx, MOUSE_ROW, mouse)?;
    let mut inv = read_slot(state, ctx, context, slot)?;
    inv.stack -= 1;
    if inv.stack <= 0 {
        inv = ItemRecord::new_item();
    }
    write_slot(state, ctx, context, slot, inv)?;
    queue_coin_state_fx(state.record.who_am_i as i32, slot, state.locals[L_CTX], inv.type_, inv.stack);
    let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_COIN_STATE).int(slot).int(state.locals[L_CTX]).int(inv.type_).int(inv.stack).build()?;
    yield_at(state, P_AFTER_COIN, c)
}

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
/// `Main.LocalPlayerHasPendingInventoryActions()`.
pub const SLOT_L_FLAG_PENDING: i32 = 1 << 2;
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

const LE_ANN1: i32 = 1 << 0;
const LE_NOTE: i32 = 1 << 1;
const LE_ANN2: i32 = 1 << 2;
const LE_SOUND: i32 = 1 << 3;
const LE_COIN: i32 = 1 << 4;
const LE_SLOT: usize = 11;
const LE_CTX: usize = 12;
const P_LEFT_EFFECTS: u16 = 5;

/// The entry arguments of a kind B record (`PLAYER_LOCAL_CMD_SLOT_LEFT`): the three ints as they are.
pub fn left_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

fn advance_left(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start_left(state, ctx),
        (P_LEFT_EFFECTS, Some(_)) => next_left_effect(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

use super::pick_movement::{blocked_from_bank, pick_item_movement_action, PickFacts};
use crate::item_sorting_layers::SortOutput;
use crate::item::defaults::{apply_defaults, DefaultsEnv};

/// The left click's facts: the host's `FitsAmmoSlot` answer for the carried item, the open container for the bank rule.
struct LeftFacts {
    chest: i32,
    fits_ammo: bool,
}

impl PickFacts for LeftFacts {
    fn fits_ammo_slot(&self, _item: &ItemRecord) -> bool {
        self.fits_ammo
    }
    fn blocked_into_container(&self, item: &ItemRecord) -> bool {
        blocked_from_bank(item, self.chest)
    }
}

fn done_left(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let c = OutWriter::done().build()?;
    finish(state, c)
}

fn start_left(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let context = a.int()?;
    let slot = a.int()?;
    let flags = a.int()?;
    let has = |bit: i32| flags & bit != 0;
    let cont = is_container_context(context);
    if cont {
        container_slot_ok(state, context, slot)?;
    } else if (context != 0 && context != 2) || !(0..58).contains(&slot) {
        return Err(PLAYER_ERR_DECLINED);
    }
    let mut inv = read_slot(state, ctx, context, slot).map_err(|_| PLAYER_ERR_DECLINED)?;
    let mut mouse = ctx.item_record(MOUSE_ROW).ok_or(PLAYER_ERR_DECLINED)?;
    // `if (Main.LocalPlayerHasPendingInventoryActions()) return;` comes first.
    if has(SLOT_L_FLAG_PENDING) {
        return done_left(state);
    }
    let release = has(SLOT_L_FLAG_MOUSE_LEFT) && has(SLOT_L_FLAG_MOUSE_LEFT_RELEASE);
    // OverrideLeftClick's acting paths: declined before any write.
    if release && (has(SLOT_L_FLAG_OVERRIDE_CURSOR) || has(SLOT_L_FLAG_SHIFT_TILE_ENTITY)) {
        return Err(PLAYER_ERR_DECLINED);
    }
    // PickItemMovementAction case 4 and 32 (the bank): IsBlockedFromTransferIntoChest, a favourite 3213 into the piggy bank
    // (bank, -2) or a favourite 4131 / 5325 into the void vault (bank4, -5). Declined before any write (vanilla does nothing).
    if release && (context == 4 || context == 32) && blocked_from_bank(&mouse, state.record.chest) {
        return Err(PLAYER_ERR_DECLINED);
    }
    // `inv[slot].newAndShiny = false;`
    if inv.new_and_shiny != 0 {
        inv.new_and_shiny = 0;
        write_slot(state, ctx, context, slot, inv)?;
    }
    if release && (!super::item_use::item_time_is_zero(&state.record) || state.record.item_animation != 0) {
        return done_left(state);
    }
    // PickItemMovementAction: context 0 is case 0; context 2 is case 0 only for ammo; 3, 4 and 32 are case 0 (the bank
    // rule above). Other results switch to nothing.
    let facts = LeftFacts { chest: state.record.chest, fits_ammo: has(SLOT_L_FLAG_MOUSE_FITS_AMMO) };
    let case0 = matches!(context, 0 | 2 | 3 | 4 | 32) && pick_item_movement_action(&[], context, slot, &mouse, &facts) == Some(0);
    if !release || !case0 {
        return done_left(state);
    }
    // MouseItemSwap (retainFavoriteOnMoveAt: contexts 0, 1, 2, 5 and 32; contexts 3 and 4 clear both favourites).
    std::mem::swap(&mut inv, &mut mouse);
    if !matches!(context, 0 | 1 | 2 | 5 | 32) {
        inv.favorited = 0;
        mouse.favorited = 0;
    }
    let mut mask = LE_COIN | LE_ANN1;
    // AnnounceTransfer 1: the slot's row (from 21 to the context) or the carried row (from the context to 21).
    let (ann1_type, ann1_amount, ann1_from, ann1_to) = if inv.stack > 0 {
        (inv.type_, inv.stack, 21, context)
    } else {
        (mouse.type_, mouse.stack, context, 21)
    };
    state.extra[1] = ann1_type;
    state.extra[2] = ann1_amount;
    state.extra[3] = ann1_from;
    state.extra[4] = ann1_to;
    // AchievementsHelper.NotifyItemPickup(player, inv[slot]) on the grid only.
    if inv.stack > 0 && context == 0 {
        mask |= LE_NOTE;
        state.extra[5] = inv.type_;
        state.extra[6] = inv.stack;
    }
    // `if (inv[slot].type == 0 || inv[slot].stack < 1) inv[slot] = new Item();`
    if inv.type_ == 0 || inv.stack < 1 {
        inv = ItemRecord::new_item();
    }
    // Item.CanStack(Main.mouseItem, inv[slot]): the favourite swap, then the stack merge.
    if same_stack(&mouse, &inv) {
        let f = inv.favorited;
        inv.favorited = mouse.favorited;
        mouse.favorited = f;
        if inv.stack != inv.max_stack && mouse.stack != mouse.max_stack {
            if mouse.stack + inv.stack <= mouse.max_stack {
                inv.stack += mouse.stack;
                mouse.stack = 0;
                state.extra[7] = inv.type_;
                state.extra[8] = inv.stack;
                state.extra[9] = 21;
                state.extra[10] = context;
            } else {
                let n = mouse.max_stack - inv.stack;
                inv.stack += n;
                mouse.stack -= n;
                state.extra[7] = inv.type_;
                // The transfer amount is `n`, or the item's stack when `n` is 0 (ItemTransferInfo).
                state.extra[8] = if n != 0 { n } else { inv.stack };
                state.extra[9] = 21;
                state.extra[10] = context;
            }
            mask |= LE_ANN2;
        }
    }
    // `if (Main.mouseItem.type == 0 || Main.mouseItem.stack < 1) Main.mouseItem = new Item();`
    if mouse.type_ == 0 || mouse.stack < 1 {
        mouse = ItemRecord::new_item();
    }
    // `if (Main.mouseItem.type > 0 || inv[slot].type > 0) SoundEngine.PlaySound(7);`
    if mouse.type_ > 0 || inv.type_ > 0 {
        mask |= LE_SOUND;
    }
    write_slot(state, ctx, context, slot, inv)?;
    set_item(state, ctx, MOUSE_ROW, mouse)?;
    state.extra[LE_SLOT] = slot;
    state.extra[LE_CTX] = context;
    state.extra[0] = mask;
    next_left_effect(state, ctx)
}

fn next_left_effect(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mask = state.extra[0];
    if mask & LE_ANN1 != 0 {
        state.extra[0] = mask & !LE_ANN1;
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX)
            .int(SLOT_FX_ANNOUNCE)
            .int(state.extra[1])
            .int(state.extra[2])
            .int(state.extra[3])
            .int(state.extra[4])
            .build()?;
        return yield_at(state, P_LEFT_EFFECTS, c);
    }
    if mask & LE_NOTE != 0 {
        state.extra[0] = mask & !LE_NOTE;
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_NOTIFY).int(state.extra[5]).int(state.extra[6]).build()?;
        return yield_at(state, P_LEFT_EFFECTS, c);
    }
    if mask & LE_ANN2 != 0 {
        state.extra[0] = mask & !LE_ANN2;
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX)
            .int(SLOT_FX_ANNOUNCE)
            .int(state.extra[7])
            .int(state.extra[8])
            .int(state.extra[9])
            .int(state.extra[10])
            .build()?;
        return yield_at(state, P_LEFT_EFFECTS, c);
    }
    if mask & LE_SOUND != 0 {
        state.extra[0] = mask & !LE_SOUND;
        let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
        c.ints[0] = 7;
        c.ints[1] = -1;
        c.ints[2] = -1;
        c.ints[3] = 1;
        c.floats[0] = 1.0;
        c.floats[1] = 0.0;
        return yield_at(state, P_LEFT_EFFECTS, c);
    }
    if mask & LE_COIN != 0 {
        state.extra[0] = mask & !LE_COIN;
        // CoinSlot.ForceSlotState(slot, context, inv[slot]): the row as it is after the writes.
        let slot = state.extra[LE_SLOT];
        let item = read_slot(state, ctx, state.extra[LE_CTX], slot)?;
        queue_coin_state_fx(state.record.who_am_i as i32, slot, state.extra[LE_CTX], item.type_, item.stack);
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX)
            .int(SLOT_FX_COIN_STATE)
            .int(slot)
            .int(state.extra[LE_CTX])
            .int(item.type_)
            .int(item.stack)
            .build()?;
        return yield_at(state, P_LEFT_EFFECTS, c);
    }
    done_left(state)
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
/// `Main.LocalPlayerHasPendingInventoryActions()`: LeftClick returns before anything (vanilla, no write).
pub const SLOT_ALT_FLAG_PENDING: i32 = 1 << 2;
/// A chest, the shop, the research menu, the reforge menu or the guide craft menu is open.
pub const SLOT_ALT_FLAG_MENU: i32 = 1 << 3;
/// `tileEntityAnchor.IsInValidUseTileEntity() && ShiftInUse` (OverrideLeftClick's first branch; `ShiftInUse` includes the
/// gamepad hint's `ShiftForcedOn`).
pub const SLOT_ALT_FLAG_SHIFT_TILE_ENTITY: i32 = 1 << 4;
/// `Main.IsJourneyMode`: the research call (TryResearchingItem) runs, which needs the research state (S5).
pub const SLOT_ALT_FLAG_JOURNEY: i32 = 1 << 5;

const AE_SND_TRASH: i32 = 1 << 0;
const AE_SND_7: i32 = 1 << 1;
const AE_ANNOUNCE: i32 = 1 << 2;
const AE_COIN: i32 = 1 << 3;
const AE_TURN: i32 = 1 << 4;
const P_ALT_EFFECTS: u16 = 6;
const TRASH_ROW: i32 = PLAYER_ITEM_ROW_LOOSE_1;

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

fn advance_alt(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start_alt(state, ctx),
        (P_ALT_EFFECTS, Some(_)) => next_alt_effect(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn start_alt(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let context = a.int()?;
    let slot = a.int()?;
    let action = a.int()?;
    let flags = a.int()?;
    let has = |bit: i32| flags & bit != 0;
    if (context != 0 && context != 2) || !(0..58).contains(&slot) || action != SLOT_ALT_ACTION_TRASH {
        return Err(PLAYER_ERR_DECLINED);
    }
    if !(has(SLOT_ALT_FLAG_MOUSE_LEFT) && has(SLOT_ALT_FLAG_MOUSE_LEFT_RELEASE)) {
        return Err(PLAYER_ERR_DECLINED);
    }
    // LeftClick's pending return comes first: nothing changes.
    if has(SLOT_ALT_FLAG_PENDING) {
        return done_left(state);
    }
    let inv = ctx.item_record(slot).ok_or(PLAYER_ERR_DECLINED)?;
    ctx.item_record(TRASH_ROW).ok_or(PLAYER_ERR_DECLINED)?;
    if has(SLOT_ALT_FLAG_SHIFT_TILE_ENTITY) || has(SLOT_ALT_FLAG_MENU) || has(SLOT_ALT_FLAG_JOURNEY) {
        return Err(PLAYER_ERR_DECLINED);
    }
    if inv.favorited != 0 || is_air(&inv) {
        return Err(PLAYER_ERR_DECLINED);
    }
    // `inv[slot].newAndShiny = false;` (LeftClick, before OverrideLeftClick).
    let mut inv = inv;
    if inv.new_and_shiny != 0 {
        inv.new_and_shiny = 0;
        set_item(state, ctx, slot, inv)?;
    }
    // `Main.LocalPlayer.trashItem = item.Clone();` (a copy of the record).
    let trash = inv;
    set_item(state, ctx, TRASH_ROW, trash)?;
    // `item.TurnToAir()` is the managed call (CALL 866 op 4): `SetDefaults(0)` keeps the fields it does not reset (the
    // width and height), which a native new record would not. The slot row is not written here, so the host's copy is the one.
    state.extra[1] = trash.type_;
    state.extra[2] = trash.stack;
    state.extra[3] = context;
    state.extra[4] = slot;
    state.extra[5] = context;
    state.extra[6] = 0;
    state.extra[7] = 0;
    state.extra[0] = AE_SND_TRASH | AE_SND_7 | AE_ANNOUNCE | AE_TURN | AE_COIN;
    next_alt_effect(state, ctx)
}

fn next_alt_effect(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mask = state.extra[0];
    if mask & AE_SND_TRASH != 0 {
        state.extra[0] = mask & !AE_SND_TRASH;
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_SOUND_TRASH).build()?;
        return yield_at(state, P_ALT_EFFECTS, c);
    }
    if mask & AE_SND_7 != 0 {
        state.extra[0] = mask & !AE_SND_7;
        let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
        c.ints[0] = 7;
        c.ints[1] = -1;
        c.ints[2] = -1;
        c.ints[3] = 1;
        c.floats[0] = 1.0;
        c.floats[1] = 0.0;
        return yield_at(state, P_ALT_EFFECTS, c);
    }
    if mask & AE_ANNOUNCE != 0 {
        state.extra[0] = mask & !AE_ANNOUNCE;
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX)
            .int(SLOT_FX_ANNOUNCE)
            .int(state.extra[1])
            .int(state.extra[2])
            .int(state.extra[3])
            .int(SLOT_ALT_ACTION_TRASH)
            .build()?;
        return yield_at(state, P_ALT_EFFECTS, c);
    }
    if mask & AE_TURN != 0 {
        state.extra[0] = mask & !AE_TURN;
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_TURN_TO_AIR).int(state.extra[4]).build()?;
        return yield_at(state, P_ALT_EFFECTS, c);
    }
    if mask & AE_COIN != 0 {
        state.extra[0] = mask & !AE_COIN;
        queue_coin_state_fx(state.record.who_am_i as i32, state.extra[4], state.extra[5], state.extra[6], state.extra[7]);
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX)
            .int(SLOT_FX_COIN_STATE)
            .int(state.extra[4])
            .int(state.extra[5])
            .int(state.extra[6])
            .int(state.extra[7])
            .build()?;
        return yield_at(state, P_ALT_EFFECTS, c);
    }
    done_left(state)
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
pub const SLOT_T_FLAG_PENDING: i32 = 1 << 2;
/// `canFavoriteAt[context]` (true for contexts 0, 1, 2 and 32; the wrapper passes it, the entry takes contexts 0 and 2).
pub const SLOT_T_FLAG_CAN_FAVORITE: i32 = 1 << 3;
/// `tileEntityAnchor.IsInValidUseTileEntity() && ShiftInUse` (OverrideLeftClick's first branch).
pub const SLOT_T_FLAG_SHIFT_TILE_ENTITY: i32 = 1 << 4;

/// The entry arguments (`PLAYER_ENTRY_SLOT_TOGGLE`) of a kind A record: context, slot, flags.
pub fn toggle_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

fn advance_toggle(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start_toggle(state, ctx),
        (P_TOGGLE_SOUND, Some(_)) => done_left(state),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

const P_TOGGLE_SOUND: u16 = 7;

fn start_toggle(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let context = a.int()?;
    let slot = a.int()?;
    let flags = a.int()?;
    let has = |bit: i32| flags & bit != 0;
    if (context != 0 && context != 2) || !(0..58).contains(&slot) {
        return Err(PLAYER_ERR_DECLINED);
    }
    if !(has(SLOT_T_FLAG_MOUSE_LEFT) && has(SLOT_T_FLAG_MOUSE_LEFT_RELEASE)) || !has(SLOT_T_FLAG_CAN_FAVORITE) || has(SLOT_T_FLAG_SHIFT_TILE_ENTITY) {
        return Err(PLAYER_ERR_DECLINED);
    }
    if has(SLOT_T_FLAG_PENDING) {
        return done_left(state);
    }
    let mut inv = ctx.item_record(slot).ok_or(PLAYER_ERR_DECLINED)?;
    // `inv[slot].newAndShiny = false;` (LeftClick, before OverrideLeftClick).
    if inv.new_and_shiny != 0 {
        inv.new_and_shiny = 0;
    }
    // `ToggleFavorited(item)`: the flag flips, then the sound 12.
    inv.favorited = (inv.favorited == 0) as u8;
    set_item(state, ctx, slot, inv)?;
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = 12;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    yield_at(state, P_TOGGLE_SOUND, c)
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
/// `Main.LocalPlayerHasPendingInventoryActions()`: RightClick returns before anything (no write).
pub const SLOT_E_FLAG_PENDING: i32 = 1 << 2;
/// `PlayerInput.UsingGamepadUI`: the branches are the gamepad's (the hint's Grapple), not this path: declined.
pub const SLOT_E_FLAG_GAMEPAD_UI: i32 = 1 << 3;
/// `Main.mouseItem.IsAir || !Item.CanStack(inv[slot], Main.mouseItem)`: the branch chain is reached only then.
pub const SLOT_E_FLAG_MOUSE_CANNOT_STACK: i32 = 1 << 4;
/// `ItemID.Sets.OpenableBag[inv[slot].type]` (context 0): TryOpenContainer runs first (8d2e): declined.
pub const SLOT_E_FLAG_OPENABLE_BAG: i32 = 1 << 5;
/// `canItemSwapAt[0] && inv[slot].stack == 1 && ItemID.Sets.HasItemSwap[inv[slot].type]`.
pub const SLOT_E_FLAG_ITEM_SWAP: i32 = 1 << 6;
/// `inv[slot].stack == 1 && (inv[slot].CanBeEquipped() || inv[slot].dye > 0)` (the case 0 equip branch).
pub const SLOT_E_FLAG_EQUIP: i32 = 1 << 7;
/// `player.itemAnimation > 0` (RightClick returns after the newAndShiny clear).
pub const SLOT_E_FLAG_ITEM_ANIMATION: i32 = 1 << 8;

const P_EQUIP_CALL: u16 = 8;

/// The entry arguments (`PLAYER_ENTRY_SLOT_EQUIP`) of a kind E record: the three ints as they are.
pub fn equip_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

fn advance_equip(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start_equip(state, ctx),
        (P_EQUIP_CALL, Some(_)) => done_equip(state),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn done_equip(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let c = OutWriter::done().build()?;
    finish(state, c)
}

fn start_equip(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let context = a.int()?;
    let slot = a.int()?;
    let flags = a.int()?;
    let has = |bit: i32| flags & bit != 0;
    if context != 0 || !(0..58).contains(&slot) {
        return Err(PLAYER_ERR_DECLINED);
    }
    // Every decline is decided here, before the first write: the managed RightClick then runs from the start.
    if has(SLOT_E_FLAG_PENDING) {
        return done_equip(state);
    }
    if !has(SLOT_E_FLAG_MOUSE_RIGHT) || has(SLOT_E_FLAG_GAMEPAD_UI) || has(SLOT_E_FLAG_OPENABLE_BAG) || !has(SLOT_E_FLAG_MOUSE_CANNOT_STACK) {
        return Err(PLAYER_ERR_DECLINED);
    }
    if !(has(SLOT_E_FLAG_ITEM_SWAP) || has(SLOT_E_FLAG_EQUIP)) {
        return Err(PLAYER_ERR_DECLINED);
    }
    let mut inv = ctx.item_record(slot).ok_or(PLAYER_ERR_DECLINED)?;
    // `inv[slot].newAndShiny = false;` (before the itemAnimation return).
    if inv.new_and_shiny != 0 {
        inv.new_and_shiny = 0;
        set_item(state, ctx, slot, inv)?;
    }
    if has(SLOT_E_FLAG_ITEM_ANIMATION) || !has(SLOT_E_FLAG_MOUSE_RIGHT_RELEASE) {
        return done_equip(state);
    }
    // The branch: TryItemSwap first, then SwapEquip (the switch's case 0). The host runs the managed body.
    let op = if has(SLOT_E_FLAG_ITEM_SWAP) { SLOT_FX_TRY_ITEM_SWAP } else { SLOT_FX_SWAP_EQUIP };
    let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(op).int(slot).build()?;
    yield_at(state, P_EQUIP_CALL, c)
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

/// Toggle 0: `hideVisibleAccessory[slot]` (page 0, slots 3..=9).
pub const SLOT_H_TOGGLE_ACCESSORY: i32 = 0;
/// Toggle 1: `TogglePet` (slot 0) or `ToggleLight` (slot 1), `hideMisc[slot]` (misc page).
pub const SLOT_H_TOGGLE_MISC: i32 = 1;
/// Toggle 2: the super cart icon (`enabledSuperCart`, slot 0, shown only when `unlockedSuperCart`).
pub const SLOT_H_TOGGLE_CART: i32 = 2;
/// `Main.mouseLeft && Main.mouseLeftRelease` (the click).
pub const SLOT_H_FLAG_MOUSE_LEFT: i32 = 1 << 0;
pub const SLOT_H_FLAG_MOUSE_LEFT_RELEASE: i32 = 1 << 1;
/// `Main.mouseItem.IsAir` (the icon branch needs an empty cursor).
pub const SLOT_H_FLAG_MOUSE_AIR: i32 = 1 << 2;
/// The cursor is on the icon's rectangle and `!PlayerInput.IgnoreMouseInterface` (the client's hit test).
pub const SLOT_H_FLAG_ON_ICON: i32 = 1 << 3;

const P_HIDE_FLIP: u16 = 9;
const P_HIDE_BUFF: u16 = 10;
const P_HIDE_SOUND: u16 = 11;
const H_BUFF_ROW: usize = L_SPLIT;
const SLOT_FX_HIDE_BUFF_TYPE_LIGHT: i32 = 27;

/// Plan 70 8d3d (decision 54, amended by decision 57): queue the coin-state effect of a `CoinSlot.ForceSlotState(slot,
/// context, item)` reset beside its host CALL `SLOT_FX_COIN_STATE`, which is still yielded as before. The row always goes
/// to the snapshot's client-effect section; it goes to the host's effect queue only while the sim defers its effects
/// (SIM_EFFECTS=1). See `sim::defer_client_fx`.
fn queue_coin_state_fx(who: i32, slot: i32, context: i32, item_type: i32, stack: i32) {
    let _ = crate::sim::defer_client_fx(
        crate::sim::effect::FX_PLAYER,
        who,
        PLAYER_FX_COIN_STATE,
        [slot, context, item_type, stack, 0, 0, 0, 0],
    );
}

/// Plan 70 8d5e (decision 69): queue the glow of one `ItemSlot.SetGlow(slot, value, chest)` beside its host CALL
/// `SLOT_FX_SET_GLOW` (op 10), which is still yielded as before. Ints `[slot, chest flag]`, floats[0] the value. The row always
/// goes to the snapshot's client-effect section; the host queue gets it only while the sim defers its effects (SIM_EFFECTS=1).
fn queue_set_glow_fx(who: i32, slot: i32, chest: bool, value: f32) {
    let mut floats = [0.0f32; 16];
    floats[0] = value;
    let _ = crate::sim::defer_client_row(
        crate::sim::effect::FX_PLAYER,
        who,
        PLAYER_FX_SET_GLOW,
        [slot, chest as i32, 0, 0, 0, 0, 0, 0],
        floats,
    );
}

/// Plan 70 8d5g (decision 71): the glow-clear flag row of kind 25 (`ItemSlot.forceClearGlowsOnChest = true`, `Player.cs` 29020),
/// queued where the body's `ChestChangeEvents` step sees the change (`u1_body_a.rs`, step 49). Same routing as [`queue_set_glow_fx`].
pub(super) fn queue_clear_chest_glows_fx(who: i32) {
    let mut ints = [0i32; 8];
    ints[0] = -1;
    ints[1] = 1;
    ints[2] = crate::player::PLAYER_FX_SET_GLOW_CLEAR_CHEST;
    let _ = crate::sim::defer_client_row(crate::sim::effect::FX_PLAYER, who, PLAYER_FX_SET_GLOW, ints, [0.0f32; 16]);
}

/// Plan 70 8d5g (decision 71): `Player.ChestChangeEvents` (`Player.cs` 29005-29022), the flag's condition, outside `Main.netMode == 1`:
/// `lastChest != chest && chest >= 0 && Main.chest[chest] != null`. `exists` is the world chest at `chest`. Pure, for the tests.
pub(super) fn chest_change_clears_glows(last_chest: i32, chest: i32, exists: bool) -> bool {
    last_chest != chest && chest >= 0 && exists
}

/// The entry arguments (`PLAYER_ENTRY_SLOT_HIDE`) of a kind F record: the three ints as they are.
pub fn hide_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

/// A CALL of a hooked entry with ints from ints[1..] (the shape of `u40_teleport`'s `call_with`).
fn call_with(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = call(id);
    for (k, v) in ints.iter().enumerate() {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().enumerate() {
        c.floats[k] = *v;
    }
    c
}

fn advance_hide(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start_hide(state, ctx),
        (P_HIDE_FLIP, Some(h)) => after_hide_flip(state, h, ctx),
        (P_HIDE_BUFF, Some(_)) => next_hide_buff(state, ctx),
        (P_HIDE_SOUND, Some(_)) => done_hide(state),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn done_hide(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let c = OutWriter::done().build()?;
    finish(state, c)
}

fn hide_sound(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = 12;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    yield_at(state, P_HIDE_SOUND, c)
}

fn start_hide(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let toggle = a.int()?;
    let slot = a.int()?;
    let flags = a.int()?;
    let has = |bit: i32| flags & bit != 0;
    // The toggle and slot are kept in the locals: the args are not read again after the managed flip.
    state.locals[L_CTX] = toggle;
    state.locals[L_SLOT] = slot;
    // Declines, all before any write: an unknown toggle, a slot the icon does not have.
    let slot_ok = match toggle {
        SLOT_H_TOGGLE_ACCESSORY => (3..=9).contains(&slot),
        SLOT_H_TOGGLE_MISC => (0..=1).contains(&slot),
        SLOT_H_TOGGLE_CART => slot == 0,
        _ => return Err(PLAYER_ERR_DECLINED),
    };
    if !slot_ok {
        return Err(PLAYER_ERR_DECLINED);
    }
    // No click (or the cursor not on the icon, or a carried item): vanilla's branch does nothing.
    if !(has(SLOT_H_FLAG_MOUSE_LEFT) && has(SLOT_H_FLAG_MOUSE_LEFT_RELEASE) && has(SLOT_H_FLAG_MOUSE_AIR) && has(SLOT_H_FLAG_ON_ICON)) {
        return done_hide(state);
    }
    match toggle {
        SLOT_H_TOGGLE_ACCESSORY => {
            let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_HIDE_TOGGLE).int(0).int(slot).build()?;
            yield_at(state, P_HIDE_FLIP, c)
        }
        SLOT_H_TOGGLE_MISC => {
            // The pet or light row must exist (the clear reads its buffType); decline otherwise, before the managed flip.
            if ctx.item_record(PLAYER_ITEM_ROW_MISC_EQUIP + slot).is_none() {
                return Err(PLAYER_ERR_DECLINED);
            }
            let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_HIDE_TOGGLE).int(1).int(slot).build()?;
            yield_at(state, P_HIDE_FLIP, c)
        }
        _ => {
            // The icon is drawn only when `unlockedSuperCart`; otherwise the managed branch runs (declined here).
            if state.record.unlocked_super_cart == 0 {
                return Err(PLAYER_ERR_DECLINED);
            }
            state.record.enabled_super_cart ^= 1;
            hide_sound(state)
        }
    }
}

fn after_hide_flip(state: &mut PlayerState, host: &PlayerHostResult, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let toggle = state.locals[L_CTX];
    let slot = state.locals[L_SLOT];
    // The accessory has no buff clear.
    if toggle != SLOT_H_TOGGLE_MISC || host.int_value == 0 {
        return hide_sound(state);
    }
    // TogglePet / ToggleLight hid the item: ClearBuff(miscEquips[slot].buffType); ToggleLight also clears 102 and 101 when that
    // buffType is 27. The row was checked at the start and the flip does not change items.
    let buff = ctx.item_record(PLAYER_ITEM_ROW_MISC_EQUIP + slot).ok_or(PLAYER_ERR_TABLE)?.buff_type;
    state.locals[L_SPLIT] = buff;
    state.locals[L_I] = 0;
    state.locals[L_NUM] = if slot == 1 && buff == SLOT_FX_HIDE_BUFF_TYPE_LIGHT { 3 } else { 1 };
    next_hide_buff(state, ctx)
}

fn next_hide_buff(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let i = state.locals[L_I];
    if i >= state.locals[L_NUM] {
        return hide_sound(state);
    }
    let value = match i {
        0 => state.locals[H_BUFF_ROW],
        1 => 102,
        _ => 101,
    };
    state.locals[L_I] = i + 1;
    yield_at(state, P_HIDE_BUFF, call_with(PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_CLEAR_BUFF, &[value], &[]))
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

const P_CHEST_SORT: u16 = 1;
const P_CHEST_DEPOSIT: u16 = 2;
const P_CHEST_LOOT: u16 = 3;
const P_CHEST_RESTOCK: u16 = 4;
const P_CHEST_GLOW: u16 = 5;

/// The entry arguments (`PLAYER_ENTRY_CHEST_BUTTON`) of a kind G record: the three ints as they are.
pub fn chest_button_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

fn advance_chest_button(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start_chest_button(state, ctx),
        (P_CHEST_SORT, Some(_)) => done_chest_button(state),
        // The native sort's glow calls (decision 48); the plan is recomputed from the unchanged rows.
        (P_CHEST_GLOW, Some(_)) => {
            let plan = native_sort_plan(state).ok_or(PLAYER_ERR_BAD_STATE)?;
            native_sort_step(state, plan)
        }
        // The deposit and quick-stack loops resume here after each sound or coin command; `scratch[0]` is the button.
        (P_CHEST_DEPOSIT, Some(_)) if state.scratch[0] == CHEST_BUTTON_DEPOSIT_ALL => deposit_drive(state, ctx),
        (P_CHEST_DEPOSIT, Some(_)) if state.scratch[0] == CHEST_BUTTON_QUICK_STACK => quick_drive(state, ctx),
        (P_CHEST_LOOT, Some(_)) => loot_drive(state, ctx),
        (P_CHEST_RESTOCK, Some(_)) => done_chest_button(state),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn done_chest_button(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let c = OutWriter::done().build()?;
    finish(state, c)
}

fn start_chest_button(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let button = a.int()?;
    let r1 = a.int()?;
    let r2 = a.int()?;
    // Declines before any write: an unknown id, buttons 0 and 3 (LootAll and Restock, E-c), reserved words set.
    if r1 != 0 || r2 != 0 {
        return Err(PLAYER_ERR_DECLINED);
    }
    if button == CHEST_BUTTON_DEPOSIT_ALL || button == CHEST_BUTTON_QUICK_STACK {
        state.scratch[0] = button;
        return if button == CHEST_BUTTON_DEPOSIT_ALL { start_deposit(state, ctx) } else { start_quick(state, ctx) };
    }
    if button == CHEST_BUTTON_LOOT_ALL {
        return start_loot(state, ctx);
    }
    if button == CHEST_BUTTON_RESTOCK {
        return start_restock(state, ctx);
    }
    if button != CHEST_BUTTON_SORT {
        return Err(PLAYER_ERR_DECLINED);
    }
    let chest = state.record.chest;
    // Vanilla `SortChest` does nothing without an open container.
    if chest == -1 {
        return done_chest_button(state);
    }
    // World chests (>= 0) and the four banks (-2..-5) are the containers `GetCurrentContainer` knows.
    if chest < -5 {
        return Err(PLAYER_ERR_DECLINED);
    }
    // Plan 70 8d2e E2-3: the native sort completes only when it routes no effect (see `native_chest_sort`); otherwise the
    // host sort (CALL op 9) runs as before.
    if let Some(plan) = native_sort_plan(state) {
        state.scratch[3] = 0;
        return native_sort_step(state, plan);
    }
    let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_SORT_CHEST).int(chest).build()?;
    yield_at(state, P_CHEST_SORT, c)
}

/// Plan 70 8d2e E2-3 (glow routed by decision 48): `ItemSorting.SortChest()` on the open container (world chest or bank)
/// natively, from the native sort tables (`item_sorting_tables`) and the owner's damage multipliers. Returns the plan: the rows
/// before the sort and the output, when the sort can complete natively. None (nothing written) for every other case: netMode 1,
/// an absent container or table, a name table not pushed, any `SortError` (Unsupported, Invariant, BadInput: decision 47 (b)),
/// and any run that would route an overflow spawn or a sync slot (no route exists; the host sort runs them).
fn native_sort_plan(state: &PlayerState) -> Option<(Vec<ItemRecord>, SortOutput)> {
    use crate::item::registry;
    use crate::item_sorting::NativeSortLookups;
    use crate::item_sorting_layers::{sort_container, SortTables};
    use crate::item_sorting_tables::{completes_natively, names, sort_tables};
    let net_mode = { state.input.net_mode };
    if net_mode == 1 {
        return None;
    }
    let chest = state.record.chest;
    let key = chest_key(state).ok()?;
    let rows = container_rows(key).ok()?;
    let tables = sort_tables(state.input.has(PLAYER_WORLD_REMIX)).ok()?;
    let names = names()?;
    let count = registry::item_count().ok()?;
    let lk = NativeSortLookups { item_count: count };
    let damage = {
        let r = &state.record;
        [r.melee_damage, r.ranged_damage, r.magic_damage, r.minion_damage]
    };
    let t = SortTables { records: &tables.records, names: &names, white: &tables.white, lk: &lk };
    let out = sort_container(&rows, &t, damage, chest, net_mode).ok()?;
    if !completes_natively(&out.effects) {
        return None;
    }
    Some((rows, out))
}

/// One step of a native chest sort (decision 48): every glow of the plan is one CALL 866 op `SLOT_FX_SET_GLOW` (i2 slot, i3 chest,
/// floats[0] the value), in the glow loop's order, yielded one per resume. The plan is recomputed on each resume from the rows,
/// which are unchanged until the last glow has played (the glow reads no row, so its order against the writes is not observable).
/// Then the changed rows are written with `cont_put` and the entry is DONE. `scratch[3]` counts the glows played.
fn native_sort_step(state: &mut PlayerState, plan: (Vec<ItemRecord>, SortOutput)) -> Result<PlayerCommand, i32> {
    let (before, out) = plan;
    let i = state.scratch[3] as usize;
    if let Some(g) = out.effects.glow.get(i) {
        state.scratch[3] += 1;
        queue_set_glow_fx(state.record.who_am_i as i32, g.slot as i32, g.chest, g.value);
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_SET_GLOW).int(g.slot as i32).bool(g.chest).float(g.value).build()?;
        return yield_at(state, P_CHEST_GLOW, c);
    }
    let key = chest_key(state)?;
    for (r, (b, a)) in before.iter().zip(out.rows.iter()).enumerate() {
        if b != a {
            cont_put(key, r as i32, *a)?;
        }
    }
    done_chest_button(state)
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

const P_INV_GLOW: u16 = 1;
const P_INV_HOST: u16 = 2;
const P_INV_SOUND: u16 = 3;

/// The entry arguments (`PLAYER_ENTRY_INV_SORT`) of a kind I record: the three ints as they are.
pub fn inv_sort_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

/// `PlayerCommand` sound 12 (`SoundEngine.PlaySound(12)`), the same shape as `sound_seven`.
fn sound_twelve() -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = 12;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// `Player.IsStackingItems()` (pristine Player.cs 23285-23301): a set `inventoryChestStack` bit over a non-empty row returns
/// true; a set bit over an empty row is cleared (vanilla's write, kept). Then `disableVoidBag >= 0` is true.
fn is_stacking_items(state: &mut PlayerState, rows: &[ItemRecord]) -> bool {
    for i in 0..INVENTORY_LEN_CHEST_STACK {
        if state.record.inventory_chest_stack_bit(i as i32) {
            if rows[i].type_ != 0 && rows[i].stack != 0 {
                return true;
            }
            state.record.set_inventory_chest_stack_bit(i as i32, false);
        }
    }
    state.record.disable_void_bag >= 0
}

const INVENTORY_LEN_CHEST_STACK: usize = 59;

fn start_inv_sort(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let flags = a.int()?;
    let r1 = a.int()?;
    let r2 = a.int()?;
    if flags & !SLOT_FLAG_PENDING_ACTIONS != 0 || r1 != 0 || r2 != 0 {
        return Err(PLAYER_ERR_DECLINED);
    }
    let rows = inventory_rows(ctx).map_err(|_| PLAYER_ERR_DECLINED)?;
    // Main.cs 42760: the whole click is gated on !LocalPlayerHasPendingInventoryActions(), so with the pending flag there
    // is no SortInventory call and no sound 12: the entry changes nothing and plays nothing (decision 62).
    if flags & SLOT_FLAG_PENDING_ACTIONS != 0 {
        let c = OutWriter::done().build()?;
        return finish(state, c);
    }
    // HasLockedInventory() via IsStackingItems() (evaluated first, as vanilla): SortInventory does nothing, the click's
    // sound 12 still plays.
    if is_stacking_items(state, &rows) {
        return yield_at(state, P_INV_SOUND, sound_twelve());
    }
    match native_inv_sort_plan(state, &rows) {
        Some(plan) => {
            state.scratch[3] = 0;
            inv_sort_step(state, ctx, plan)
        }
        None => {
            let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_SORT_INVENTORY).build()?;
            yield_at(state, P_INV_HOST, c)
        }
    }
}

/// The native inventory sort (vanilla `SortInventory()` on the owner's rows 0..=58): the rows before the sort and the output,
/// when it can complete natively. None (nothing written) for netMode 1, a missing table or name, any `SortError`, a
/// `SetDefaults` failure and an overflow spawn (no route for a spawn: the host call runs it). `rows` must be the 59 inventory rows.
fn native_inv_sort_plan(state: &PlayerState, rows: &[ItemRecord]) -> Option<(Vec<ItemRecord>, SortOutput)> {
    use crate::item::registry;
    use crate::item_sorting::NativeSortLookups;
    use crate::item_sorting_layers::{sort_inventory, SortTables};
    use crate::item_sorting_tables::{completes_natively, names, sort_tables};
    if { state.input.net_mode } == 1 {
        return None;
    }
    let remix = state.input.has(PLAYER_WORLD_REMIX);
    let tables = sort_tables(remix).ok()?;
    let names = names()?;
    let count = registry::item_count().ok()?;
    let lk = NativeSortLookups { item_count: count };
    let damage = {
        let r = &state.record;
        [r.melee_damage, r.ranged_damage, r.magic_damage, r.minion_damage]
    };
    let t = SortTables { records: &tables.records, names: &names, white: &tables.white, lk: &lk };
    // HasItem(905): inventory[0..58] (vanilla's loop runs to 58), type 905 with stack > 0.
    let has_905 = rows[..58].iter().any(|r| r.type_ == 905 && r.stack > 0);
    let failed = std::cell::Cell::new(false);
    let sd = |r: &mut ItemRecord, ty: i32| {
        if crate::item_sorting_tables::sort_set_defaults(remix, r, ty).is_err() {
            failed.set(true);
        }
    };
    let out = sort_inventory(rows, &t, damage, state.record.chest, false, has_905, &sd).ok()?;
    if failed.get() || !completes_natively(&out.effects) {
        return None;
    }
    Some((rows.to_vec(), out))
}

/// One step of the native inventory sort: each glow is one CALL 866 op `SLOT_FX_SET_GLOW` (i2 slot, i3 chest, floats[0] the value),
/// yielded one per resume; then the changed rows are written (`write_slot`, context 0); then sound 12.
fn inv_sort_step(state: &mut PlayerState, ctx: &PlayerContext, plan: (Vec<ItemRecord>, SortOutput)) -> Result<PlayerCommand, i32> {
    let (before, out) = plan;
    let i = state.scratch[3] as usize;
    if let Some(g) = out.effects.glow.get(i) {
        state.scratch[3] += 1;
        queue_set_glow_fx(state.record.who_am_i as i32, g.slot as i32, g.chest, g.value);
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_SET_GLOW).int(g.slot as i32).bool(g.chest).float(g.value).build()?;
        return yield_at(state, P_INV_GLOW, c);
    }
    for (r, (b, a)) in before.iter().zip(out.rows.iter()).enumerate() {
        if b != a {
            write_slot(state, ctx, 0, r as i32, *a)?;
        }
    }
    yield_at(state, P_INV_SOUND, sound_twelve())
}

fn advance_inv_sort(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start_inv_sort(state, ctx),
        // The plan is recomputed from the rows, which are unchanged until the writes (after the last glow).
        (P_INV_GLOW, Some(_)) => {
            let rows = inventory_rows(ctx).map_err(|_| PLAYER_ERR_BAD_STATE)?;
            let plan = native_inv_sort_plan(state, &rows).ok_or(PLAYER_ERR_BAD_STATE)?;
            inv_sort_step(state, ctx, plan)
        }
        (P_INV_HOST, Some(_)) => yield_at(state, P_INV_SOUND, sound_twelve()),
        (P_INV_SOUND, Some(_)) => {
            let c = OutWriter::done().build()?;
            finish(state, c)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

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

/// Shop slots (`shop[npcShop].item`, 40 rows).
pub const SHOP_BUY_SLOTS: i32 = 40;

/// Facts the buy reads, as the entry gathers them (pure input to [`shop_buy_verdict`]). Plan 70 8d5f-2 (the word layout of the
/// section header): bits 17..25 `stackDelay`, bit 25 `LocalPlayerHasPendingInventoryActions`, bit 26 `ShiftInUse`.
#[derive(Clone, Copy, Debug)]
pub struct ShopBuyFacts {
    /// `Main.npcShop` and `Player.chest` (the shop is open only with no chest open).
    pub npc_shop: i32,
    pub chest: i32,
    /// The clicked row `shop[npcShop].item[slot]`; `None` when the slot is past the open shop's rows.
    pub shop_row: Option<ItemRecord>,
    /// Plan 70 8d5d (decision 68): the row's `shopCustomPrice` (`Item.shopCustomPrice`, an `int?`); `None` when the row has none.
    pub custom_price: Option<i32>,
    /// The carried item (`Main.mouseItem`, row 59).
    pub carried: ItemRecord,
    /// `Main.stackSplit`, `Main.superFastStack`, `Main.cursorOverride == 2`, `Main.stackDelay`, the button (0 left, 1 right).
    pub stack_split: i32,
    pub super_fast_stack: i32,
    pub cursor_override_two: bool,
    pub stack_delay: i32,
    pub button: i32,
    /// `Main.LocalPlayerHasPendingInventoryActions()`: `RightClick` returns at once.
    pub pending: bool,
    /// `ItemSlot.ShiftInUse` (the shift key; the forced shift is folded in, as for kind B).
    pub shift_held: bool,
    /// `Player.itemAnimation > 0`: `RightClick` returns after the `newAndShiny` clear.
    pub item_animation: bool,
    /// `discountAvailable` (`Player.discountAvailable`).
    pub discount: bool,
    /// The coins the buy can spend: [`shop_buy_coins`].
    pub coins: i64,
}

/// The verdict of a shop buy click (see the header of this section for what each one means for the entry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShopBuyVerdict {
    /// The arguments or the shop rows do not fit (a malformed record, or no row for the slot).
    Malformed,
    /// No shop is open (`npcShop <= 0`) or a chest is open: `HandleShopSlot` is not reached (the managed body runs).
    NoShop,
    /// `LocalPlayerHasPendingInventoryActions()`: `RightClick` returns before anything (no clear, no effect).
    Pending,
    /// Vanilla does nothing after the `newAndShiny` clear: the item animation, `cursorOverride == 2`, `stackSplit > 1`, an empty
    /// shop slot, a carried item that cannot take it (`CanStack`, or a full carried stack).
    NoEffect,
    /// The left click: `PickItemMovementAction` result 3 and `OverrideLeftClick` are not ported. Declines.
    LeftNotNative,
    /// A custom currency item (`shopSpecialCurrency != -1`): `CustomCurrencyManager` (8g9b), not ported. Declines.
    CustomCurrency,
    /// A prefixed shop item: `Item.Prefix` is not native. Declines.
    Unsupported,
    /// `Player.BuyItem` fails (fewer coins than the price): the loop buys nothing (the clear is still yielded).
    CannotAfford { price: i64, coins: i64 },
    /// The buy goes ahead for `price` (native, `shop_buy.rs`).
    Buyable { price: i64 },
}

/// The coins a buy can spend: `Utils.CoinsCount` over the inventory without rows 54..58 (`Player.BuyItem`, 35748) plus the four banks.
/// `inventory` is the 59 inventory rows; `banks` are the banks' rows (piggy, safe, forge, void vault), each whole.
pub fn shop_buy_coins(inventory: &[ItemRecord], banks: &[Vec<ItemRecord>]) -> i64 {
    // Utils.CoinsCount(inventory, 58, 57, 56, 55, 54): rows 0..=53 (the coin slots are ignored), plus each bank in full.
    let inv = crate::item_sorting::coins_count(inventory, &[54, 55, 56, 57, 58]);
    let bank_sum: i64 = banks.iter().map(|b| crate::item_sorting::coins_count(b, &[])).sum();
    inv + bank_sum
}

/// The verdict of a shop buy click, from the facts alone (vanilla's order: `RightClick` (pending, the clear, the item
/// animation), then `HandleShopSlot` (the left click declines), then `BuyItem`).
pub fn shop_buy_verdict(f: &ShopBuyFacts) -> ShopBuyVerdict {
    use crate::item::stacking::can_stack;
    use crate::item::value::{shop_buy_price, store_value};
    if f.button != 0 && f.button != 1 {
        return ShopBuyVerdict::Malformed;
    }
    if f.npc_shop <= 0 || f.chest != -1 {
        return ShopBuyVerdict::NoShop;
    }
    let row = match f.shop_row {
        Some(r) => r,
        None => return ShopBuyVerdict::Malformed,
    };
    if f.pending {
        return ShopBuyVerdict::Pending;
    }
    if f.button == 0 {
        return ShopBuyVerdict::LeftNotNative;
    }
    if f.item_animation || f.cursor_override_two || f.stack_split > 1 {
        return ShopBuyVerdict::NoEffect;
    }
    let carried = f.carried;
    if row.type_ <= 0 {
        return ShopBuyVerdict::NoEffect;
    }
    // `!Item.CanStack(Main.mouseItem, inv[slot]) && Main.mouseItem.type != 0`: return.
    if carried.type_ != 0 && !can_stack(carried.type_, carried.prefix, row.type_, row.prefix) {
        return ShopBuyVerdict::NoEffect;
    }
    // Every iteration `continue`s on a full carried stack (`stack >= maxStack`), so nothing is bought.
    if carried.type_ != 0 && carried.stack >= carried.max_stack {
        return ShopBuyVerdict::NoEffect;
    }
    if row.shop_special_currency != -1 {
        return ShopBuyVerdict::CustomCurrency;
    }
    if row.prefix != 0 {
        return ShopBuyVerdict::Unsupported;
    }
    // Price: `GetItemExpectedPrice` with no custom currency: `GetStoreValue` (the custom price when set, else the value; plan 70
    // 8d5d, decision 68). `priceAdjustment` is 1.0 (the happiness price is deferred, decision 66).
    let price = shop_buy_price(store_value(f.custom_price, row.value), row.buy_once != 0, f.discount, 1.0);
    if f.coins < price {
        return ShopBuyVerdict::CannotAfford { price, coins: f.coins };
    }
    ShopBuyVerdict::Buyable { price }
}

/// The entry arguments (`PLAYER_ENTRY_SHOP_BUY`) of a kind J record: the three ints as they are.
pub fn shop_buy_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

/// The bank rows of `owner`'s bank `bank` as whole records (air for an absent row), for [`shop_buy_coins`].
fn owner_bank_rows(owner: i32, bank: i32) -> Vec<ItemRecord> {
    let len = crate::chest_store::bank_len(owner, bank) as i32;
    (0..len)
        .map(|row| match crate::chest_store::bank_row(owner, bank, row) {
            Some((r, present)) if present != 0 => r,
            _ => ItemRecord::new_item(),
        })
        .collect()
}

fn start_shop_buy(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    super::shop_buy::start(state, ctx)
}

fn advance_shop_buy(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start_shop_buy(state, ctx),
        (p, _) if p == super::shop_buy::P_SHOP_AFTER => super::shop_buy::drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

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

const CD_NUM: usize = 0;
const CD_ROW: usize = 1;
const CD_STAGE: usize = 2;
const CD_FLAG: usize = 3;
const D_NUM_START: i32 = 0;
const D_STACK: i32 = 1;
const D_EMPTY: i32 = 2;
const D_COIN: i32 = 3;
/// A `SetDefaults(0)` (CALL 866 op 4, TurnToAir, on the row with stack 0), then a sound, then the stage in `scratch[1]`; the row in `scratch[2]`.
const D_TURN_SOUND: i32 = 4;
const Q_ROW1: i32 = 10;
const Q_J1: i32 = 11;
const Q_ROW2: i32 = 12;
const Q_J2: i32 = 13;
const CHEST_QUICK_FIRST_SLOT: i32 = 10;
const CHEST_DEPOSIT_LAST_SLOT: i32 = 50;
const CHEST_BANK_LAST_SLOT: i32 = 54;

/// `Main.netMode == 1` is the client; the sync messages (32) stay host-side (plan 70 step 13).
fn chest_button_gate(state: &PlayerState, ctx: &PlayerContext) -> Result<i32, i32> {
    let net_mode = { state.input.net_mode };
    if net_mode == 1 {
        return Err(PLAYER_ERR_DECLINED);
    }
    let chest = state.record.chest;
    // GetCurrentContainer is null for -1 (vanilla throws for a stackable item); -6 and below are not containers.
    if chest == -1 || chest < -5 {
        return Err(PLAYER_ERR_DECLINED);
    }
    let key = chest_key(state)?;
    for row in CHEST_QUICK_FIRST_SLOT..CHEST_BANK_LAST_SLOT {
        if ctx.item_record(row).is_none() {
            return Err(PLAYER_ERR_DECLINED);
        }
    }
    // An absent container row declines; coins do not (plan 70 E-d: MoveCoins is native, `run_move_coins`).
    let len = crate::chest_store::container_len(key) as i32;
    for i in 0..len {
        cont_row(key, i).map_err(|_| PLAYER_ERR_DECLINED)?;
    }
    Ok(key)
}

fn chest_key(state: &PlayerState) -> Result<i32, i32> {
    crate::sim::snapshot::container_key(state.record.who_am_i as u8, state.record.chest).ok_or(PLAYER_ERR_DECLINED)
}

fn cont_row(key: i32, row: i32) -> Result<ItemRecord, i32> {
    match crate::chest_store::container_row(key, row) {
        Some((r, present)) if present != 0 => Ok(r),
        _ => Err(PLAYER_ERR_TABLE),
    }
}

fn cont_put(key: i32, row: i32, r: ItemRecord) -> Result<(), i32> {
    crate::chest_store::container_set(key, row, r, 1).map_err(|_| PLAYER_ERR_TABLE)
}

fn inv_row(ctx: &PlayerContext, row: i32) -> Result<ItemRecord, i32> {
    ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)
}

fn is_coin_row(r: &ItemRecord) -> bool {
    // `ItemRecord` is packed: the field is copied, not referenced.
    let t = { r.type_ };
    (71..=74).contains(&t)
}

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

/// `Item.type` 71..74 as the denomination index 1..4; 0 for any other type.
fn coin_index(t: i32) -> usize {
    match t {
        71 => 1,
        72 => 2,
        73 => 3,
        74 => 4,
        _ => 0,
    }
}

/// `SetDefaults(71 + denom)` on a new Item (denom 0..3); the caller sets the stack and clamps it to `max_stack`.
fn coin_item<E: DefaultsEnv>(env: &E, denom: usize) -> Result<ItemRecord, i32> {
    let mut r = ItemRecord::new_item();
    apply_defaults(&mut r, 71 + denom as i32, env).map_err(|_| PLAYER_ERR_DECLINED)?;
    Ok(r)
}

/// `List.Remove(value)`: the first occurrence, if any.
fn remove_value(v: &mut Vec<usize>, x: usize) {
    if let Some(p) = v.iter().position(|&y| y == x) {
        v.remove(p);
    }
}

/// `ChestUI.MoveCoins(pInv, cInv, cInv.Length)` on copies: `inv` the owner's rows 0..=58 (`pInv`), `cont` the target container
/// rows (`cInv`). Changes both in place; returns the sound 7 flag.
fn move_coins<E: DefaultsEnv>(env: &E, inv: &mut [ItemRecord], cont: &mut [ItemRecord]) -> Result<bool, i32> {
    let n = cont.len();
    let mut array = [0i32; 4];
    let mut list: Vec<usize> = Vec::new();
    let mut list2: Vec<usize> = Vec::new();
    let mut flag = false;
    let mut flag2 = false;
    let mut array2: Vec<i32> = vec![-1; n];
    // First loop: the container's rows. Empty or malformed rows go to list2 and are reset; coin stacks are taken (their
    // denomination is kept in array2 for the return to their own slot).
    for i in 0..n {
        array2[i] = -1;
        if cont[i].stack < 1 || cont[i].type_ < 1 {
            list2.push(i);
            cont[i] = ItemRecord::new_item();
        }
        if cont[i].stack > 0 {
            let num2 = coin_index(cont[i].type_);
            array2[i] = num2 as i32 - 1;
            if num2 > 0 {
                array[num2 - 1] += cont[i].stack;
                list2.push(i);
                cont[i] = ItemRecord::new_item();
                flag2 = true;
            }
        }
    }
    if !flag2 {
        // Vanilla returns 0 here; the first loop's resets above are already written.
        return Ok(false);
    }
    // The inventory's non-favourited coin stacks (`j != 58`).
    for j in 0..inv.len() {
        if j != 58 && inv[j].stack > 0 && inv[j].favorited == 0 {
            let num3 = coin_index(inv[j].type_);
            if num3 > 0 {
                flag = true;
                array[num3 - 1] += inv[j].stack;
                list.push(j);
                inv[j] = ItemRecord::new_item();
            }
        }
    }
    // Carry: 100 of a denomination makes one of the next; platinum (index 3) never carries.
    for k in 0..3 {
        while array[k] >= 100 {
            array[k] -= 100;
            array[k + 1] += 1;
        }
    }
    // Second loop: each empty container slot gets its own denomination back, if that is left.
    for l in 0..n {
        if array2[l] < 0 || cont[l].type_ != 0 {
            continue;
        }
        let d = array2[l] as usize;
        if array[d] > 0 {
            let mut r = coin_item(env, d)?;
            r.stack = array[d].min(r.max_stack);
            array[d] -= r.stack;
            cont[l] = r;
            array2[l] = -1;
        }
        remove_value(&mut list2, l);
    }
    // Third loop: the remaining empty container slots take the highest denomination left.
    for m in 0..n {
        if array2[m] < 0 || cont[m].type_ != 0 {
            continue;
        }
        let mut d: i32 = 3;
        while d >= 0 {
            let u = d as usize;
            if array[u] > 0 {
                let mut r = coin_item(env, u)?;
                r.stack = array[u].min(r.max_stack);
                array[u] -= r.stack;
                cont[m] = r;
                array2[m] = -1;
                break;
            }
            d -= 1;
        }
        remove_value(&mut list2, m);
    }
    // Fourth loop: the rest of list2 (empty rows that were not coin slots), highest denomination first.
    while !list2.is_empty() {
        let num8 = list2[0];
        let mut d: i32 = 3;
        while d >= 0 {
            let u = d as usize;
            if array[u] > 0 {
                let mut r = coin_item(env, u)?;
                r.stack = array[u].min(r.max_stack);
                array[u] -= r.stack;
                cont[num8] = r;
                break;
            }
            d -= 1;
        }
        list2.remove(0);
    }
    // Fifth loop: the inventory slots the coins came out of, highest denomination first.
    let mut d: i32 = 3;
    while d >= 0 && !list.is_empty() {
        let u = d as usize;
        let num11 = list[0];
        if array[u] > 0 {
            let mut r = coin_item(env, u)?;
            r.stack = array[u].min(r.max_stack);
            array[u] -= r.stack;
            inv[num11] = r;
            flag = false;
            list.remove(0);
        }
        if array[u] <= 0 {
            d -= 1;
        }
    }
    Ok(flag)
}

/// Runs `ChestUI.MoveCoins` for the container `key` on the owner's inventory rows 0..=58: declines before any write when a
/// native lookup has no copy (the fault cell); then writes the changed rows (inventory through `set_item`, the container through
/// the store). Returns the sound flag, which the caller yields after these writes.
fn run_move_coins(state: &mut PlayerState, ctx: &PlayerContext, key: i32) -> Result<bool, i32> {
    let before_inv = inventory_rows(ctx)?;
    let before_cont = container_rows(key)?;
    let mut inv = before_inv.clone();
    let mut cont = before_cont.clone();
    let fault = std::cell::Cell::new(0);
    let env = crate::item::world_native::NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
    let sound = move_coins(&env, &mut inv, &mut cont)?;
    if fault.get() != 0 {
        return Err(PLAYER_ERR_DECLINED);
    }
    for r in 0..inv.len() {
        if inv[r] != before_inv[r] {
            set_item(state, ctx, r as i32, inv[r])?;
        }
    }
    for r in 0..cont.len() {
        if cont[r] != before_cont[r] {
            cont_put(key, r as i32, cont[r])?;
        }
    }
    Ok(sound)
}

/// `Item.CanStack` (the same type and prefix) on two records.
fn q_member(r: &ItemRecord) -> bool {
    // QuickStack's `list2`: a container row with a type, a stack, not a coin.
    r.type_ > 0 && r.stack > 0 && !is_coin_row(r)
}

/// The sound 7 command, as the left-click entry plays it (`SoundEngine.PlaySound(7)`).
fn sound_seven() -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = 7;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// Vanilla `inv.SetDefaults(0)` after a move that emptied the slot: the managed call keeps the fields it does not reset (width,
/// height), so the row is written with stack 0 and the host runs TurnToAir on it. The sound follows (vanilla plays it first).
fn turn_then_sound(state: &mut PlayerState, slot: i32, next: i32) -> Result<PlayerCommand, i32> {
    state.scratch[1] = next;
    state.scratch[2] = slot;
    state.locals[CD_FLAG] = 0;
    state.locals[CD_STAGE] = D_TURN_SOUND;
    turn_sound_step(state)
}

fn turn_sound_step(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    if state.locals[CD_FLAG] == 0 {
        state.locals[CD_FLAG] = 1;
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_TURN_TO_AIR).int(state.scratch[2]).build()?;
        return yield_at(state, P_CHEST_DEPOSIT, c);
    }
    state.locals[CD_FLAG] = 0;
    state.locals[CD_STAGE] = state.scratch[1];
    yield_at(state, P_CHEST_DEPOSIT, sound_seven())
}

fn load_dict(state: &PlayerState) -> u64 {
    (state.extra[0] as u32 as u64) | ((state.extra[1] as u32 as u64) << 32)
}

fn store_dict(state: &mut PlayerState, d: u64) {
    state.extra[0] = (d & 0xffff_ffff) as u32 as i32;
    state.extra[1] = (d >> 32) as u32 as i32;
}

fn dict_bit(j: i32) -> u64 {
    1u64 << (j - CHEST_QUICK_FIRST_SLOT)
}

fn start_deposit(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let key = chest_button_gate(state, ctx)?;
    // `ChestUI.DepositAll` calls MoveCoins on the target first (541-557); its sound comes after its writes, before the loop.
    let sound = run_move_coins(state, ctx, key)?;
    state.locals[CD_NUM] = 49;
    state.locals[CD_ROW] = 0;
    state.locals[CD_STAGE] = D_NUM_START;
    if sound {
        return yield_at(state, P_CHEST_DEPOSIT, sound_seven());
    }
    deposit_drive(state, ctx)
}

/// `ChestUI.DepositAll` after MoveCoins: the loop over inventory slots 49 down to 10, then the stackable merge, the empty slot,
/// and the coin state of each qualifying slot.
fn deposit_drive(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let key = chest_key(state)?;
    loop {
        let num = state.locals[CD_NUM];
        match state.locals[CD_STAGE] {
            D_NUM_START => {
                if num < CHEST_QUICK_FIRST_SLOT {
                    return done_chest_button(state);
                }
                let inv = inv_row(ctx, num)?;
                if !(inv.stack > 0 && inv.type_ > 0 && inv.favorited == 0) {
                    state.locals[CD_NUM] = num - 1;
                    continue;
                }
                state.locals[CD_ROW] = 0;
                state.locals[CD_STAGE] = if inv.max_stack > 1 { D_STACK } else { D_EMPTY };
            }
            D_STACK => {
                // Stackable containers: rows whose stack is below the maximum and that take the item (`CanStack`), in row order.
                let mut inv = inv_row(ctx, num)?;
                let len = crate::chest_store::container_len(key) as i32;
                let mut row = state.locals[CD_ROW];
                while row < len {
                    let mut cont = cont_row(key, row)?;
                    if cont.stack < cont.max_stack && same_stack(&inv, &cont) {
                        let mut n = inv.stack;
                        if inv.stack + cont.stack > cont.max_stack {
                            n = cont.max_stack - cont.stack;
                        }
                        inv.stack -= n;
                        cont.stack += n;
                        cont_put(key, row, cont)?;
                        set_item(state, ctx, num, inv)?;
                        // A full stack ends the stackable scan (vanilla `break`): SetDefaults(0), the sound, then the empty-slot step
                        // (which sees stack 0).
                        if inv.stack <= 0 {
                            state.locals[CD_ROW] = 0;
                            return turn_then_sound(state, num, D_EMPTY);
                        }
                        state.locals[CD_STAGE] = D_STACK;
                        state.locals[CD_ROW] = row + 1;
                        return yield_at(state, P_CHEST_DEPOSIT, sound_seven());
                    }
                    row += 1;
                }
                state.locals[CD_STAGE] = D_EMPTY;
                state.locals[CD_ROW] = 0;
            }
            D_EMPTY => {
                // The first empty row (stack 0) takes the rest of the stack, as a whole record (`Clone`), then the slot is air.
                let inv = inv_row(ctx, num)?;
                state.locals[CD_STAGE] = D_COIN;
                if inv.stack > 0 {
                    let len = crate::chest_store::container_len(key) as i32;
                    let mut row = state.locals[CD_ROW];
                    while row < len {
                        if cont_row(key, row)?.stack == 0 {
                            cont_put(key, row, inv)?;
                            let mut emptied = inv;
                            emptied.stack = 0;
                            set_item(state, ctx, num, emptied)?;
                            return turn_then_sound(state, num, D_COIN);
                        }
                        row += 1;
                    }
                }
            }
            D_TURN_SOUND => return turn_sound_step(state),
            D_COIN => {
                // CoinSlot.ForceSlotState(num, 0, inv[num]) after the slot's work, for every slot that qualified.
                let inv = inv_row(ctx, num)?;
                state.locals[CD_NUM] = num - 1;
                state.locals[CD_STAGE] = D_NUM_START;
                queue_coin_state_fx(state.record.who_am_i as i32, num, 0, inv.type_, inv.stack);
                let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_COIN_STATE).int(num).int(0).int(inv.type_).int(inv.stack).build()?;
                return yield_at(state, P_CHEST_DEPOSIT, c);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// Vanilla `QuickStack` (voidStack false): the dictionary D0 is the inventory slots 10 up to 50 (54 for the banks) whose type is
/// a container row's type (container rows with a type, a stack and no coin) and not favourited. Phase 1 merges each such row into
/// the container's non-empty rows; phase 2 drops the slots that are now empty, then fills empty rows (rows with type 0 or stack
/// at most 0) from the first slot of the dictionary, the first one as a whole record.
fn start_quick(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let chest = state.record.chest;
    let key = chest_button_gate(state, ctx)?;
    // `ChestUI.QuickStack` calls MoveCoins for the banks only (665-680, the piggy bank, safe, forge and void vault); a world chest has none.
    let sound = if chest <= -2 { run_move_coins(state, ctx, key)? } else { false };
    let len = crate::chest_store::container_len(key) as i32;
    let mut types = Vec::new();
    for i in 0..len {
        let r = cont_row(key, i)?;
        if q_member(&r) {
            types.push(r.type_);
        }
    }
    let last = if chest <= -2 { CHEST_BANK_LAST_SLOT } else { CHEST_DEPOSIT_LAST_SLOT };
    let mut d0: u64 = 0;
    for j in CHEST_QUICK_FIRST_SLOT..last {
        let inv = inv_row(ctx, j)?;
        let t = { inv.type_ };
        if types.contains(&t) && inv.favorited == 0 {
            d0 |= dict_bit(j);
        }
    }
    store_dict(state, d0);
    state.locals[CD_NUM] = CHEST_QUICK_FIRST_SLOT;
    state.locals[CD_ROW] = 0;
    state.locals[CD_STAGE] = Q_ROW1;
    if sound {
        return yield_at(state, P_CHEST_DEPOSIT, sound_seven());
    }
    quick_drive(state, ctx)
}

fn quick_last_slot(state: &PlayerState) -> i32 {
    if state.record.chest <= -2 { CHEST_BANK_LAST_SLOT } else { CHEST_DEPOSIT_LAST_SLOT }
}

fn quick_drive(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let key = chest_key(state)?;
    let last = quick_last_slot(state);
    loop {
        match state.locals[CD_STAGE] {
            D_TURN_SOUND => return turn_sound_step(state),
            Q_ROW1 => {
                // Phase 1: the container's rows (`list2`) in order, each merged with the dictionary slots in order.
                let i = state.locals[CD_ROW];
                let len = crate::chest_store::container_len(key) as i32;
                if i >= len {
                    // Phase 2 setup: vanilla removes the dictionary's slots whose stack is 0 now (`list4`).
                    let mut d1 = load_dict(state);
                    for j in CHEST_QUICK_FIRST_SLOT..last {
                        if d1 & dict_bit(j) != 0 && inv_row(ctx, j)?.stack == 0 {
                            d1 &= !dict_bit(j);
                        }
                    }
                    store_dict(state, d1);
                    state.locals[CD_ROW] = 0;
                    state.locals[CD_STAGE] = Q_ROW2;
                    continue;
                }
                if q_member(&cont_row(key, i)?) {
                    state.locals[CD_NUM] = CHEST_QUICK_FIRST_SLOT;
                    state.locals[CD_STAGE] = Q_J1;
                } else {
                    state.locals[CD_ROW] = i + 1;
                }
            }
            Q_J1 => {
                let i = state.locals[CD_ROW];
                let j = state.locals[CD_NUM];
                if j >= last {
                    state.locals[CD_ROW] = i + 1;
                    state.locals[CD_STAGE] = Q_ROW1;
                    continue;
                }
                if load_dict(state) & dict_bit(j) == 0 {
                    state.locals[CD_NUM] = j + 1;
                    continue;
                }
                let mut inv = inv_row(ctx, j)?;
                let mut cont = cont_row(key, i)?;
                if !same_stack(&inv, &cont) {
                    state.locals[CD_NUM] = j + 1;
                    continue;
                }
                let room = cont.max_stack - cont.stack;
                if room == 0 {
                    // vanilla `break`: this container row is full; the next row.
                    state.locals[CD_ROW] = i + 1;
                    state.locals[CD_STAGE] = Q_ROW1;
                    continue;
                }
                let mut n = inv.stack;
                if n > room {
                    n = room;
                }
                cont.stack += n;
                inv.stack -= n;
                cont_put(key, i, cont)?;
                set_item(state, ctx, j, inv)?;
                state.locals[CD_NUM] = j + 1;
                if inv.stack == 0 {
                    // vanilla `SetDefaults(0)` on the emptied slot, then the sound.
                    return turn_then_sound(state, j, Q_J1);
                }
                return yield_at(state, P_CHEST_DEPOSIT, sound_seven());
            }
            Q_ROW2 => {
                // Phase 2: the container's empty rows (type 0 or stack at most 0) in order; a row not yet visited keeps its state.
                let i = state.locals[CD_ROW];
                let len = crate::chest_store::container_len(key) as i32;
                if i >= len {
                    return done_chest_button(state);
                }
                let cont = cont_row(key, i)?;
                if cont.type_ == 0 || cont.stack <= 0 {
                    state.locals[CD_FLAG] = 1;
                    state.locals[CD_NUM] = CHEST_QUICK_FIRST_SLOT;
                    state.locals[CD_STAGE] = Q_J2;
                } else {
                    state.locals[CD_ROW] = i + 1;
                }
            }
            Q_J2 => {
                let i = state.locals[CD_ROW];
                let j = state.locals[CD_NUM];
                let flag = state.locals[CD_FLAG] != 0;
                if j >= last {
                    state.locals[CD_ROW] = i + 1;
                    state.locals[CD_STAGE] = Q_ROW2;
                    continue;
                }
                if load_dict(state) & dict_bit(j) == 0 {
                    state.locals[CD_NUM] = j + 1;
                    continue;
                }
                let mut inv = inv_row(ctx, j)?;
                let mut cont = cont_row(key, i)?;
                if inv.stack == 0 || (!flag && !same_stack(&inv, &cont)) {
                    state.locals[CD_NUM] = j + 1;
                    continue;
                }
                if flag {
                    // The first slot takes the empty row as a whole record; the slot is air.
                    cont_put(key, i, inv)?;
                    set_item(state, ctx, j, ItemRecord::new_item())?;
                    state.locals[CD_FLAG] = 0;
                    state.locals[CD_NUM] = j + 1;
                    return yield_at(state, P_CHEST_DEPOSIT, sound_seven());
                }
                let room = cont.max_stack - cont.stack;
                if room == 0 {
                    // The sound is played before vanilla's `break`, so the command still comes out.
                    state.locals[CD_ROW] = i + 1;
                    state.locals[CD_STAGE] = Q_ROW2;
                    return yield_at(state, P_CHEST_DEPOSIT, sound_seven());
                }
                let mut n = inv.stack;
                if n > room {
                    n = room;
                }
                cont.stack += n;
                inv.stack -= n;
                if inv.stack == 0 {
                    inv = ItemRecord::new_item();
                }
                cont_put(key, i, cont)?;
                set_item(state, ctx, j, inv)?;
                state.locals[CD_NUM] = j + 1;
                return yield_at(state, P_CHEST_DEPOSIT, sound_seven());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}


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

const L_STAGE_PLAN: i32 = 0;
const L_STAGE_COIN: i32 = 1;
const L_EFFECT: usize = 12;
const LOOT_INV_ROWS: i32 = 59;

fn loot_context(chest: i32) -> i32 {
    if chest >= 0 {
        3
    } else if chest == -5 {
        32
    } else {
        4
    }
}

/// The rows 0..=58 as records, or a decline when one is absent.
fn inventory_rows(ctx: &PlayerContext) -> Result<Vec<ItemRecord>, i32> {
    (0..LOOT_INV_ROWS).map(|r| ctx.item_record(r).ok_or(PLAYER_ERR_DECLINED)).collect()
}

fn container_rows(key: i32) -> Result<Vec<ItemRecord>, i32> {
    let len = crate::chest_store::container_len(key) as i32;
    (0..len).map(|r| cont_row(key, r).map_err(|_| PLAYER_ERR_DECLINED)).collect()
}

/// `useVoidBag()` / `HasItem(4131)` over rows 0..=57.
fn has_void_bag(inventory: &[ItemRecord]) -> bool {
    inventory[..58].iter().any(|r| r.stack > 0 && r.type_ == 4131)
}

struct LootRun {
    effects: Vec<crate::item::world_native::PickupEffect>,
    left: ItemRecord,
}

/// One `player.GetItem(src, settings)` on the copies (`inventory` 59 rows, `bank` the void vault rows when reachable).
fn loot_core(ctx: &PlayerContext, owner: bool, inventory: &mut [ItemRecord], bank: &mut [ItemRecord], src: ItemRecord, chest: i32, vault: bool) -> Result<LootRun, i32> {
    use crate::item::inventory::{get_item, GetItemSettings};
    use crate::item::world_native::{NativeDefaults, PickupRecorder};
    let settings = if chest > -1 { GetItemSettings::LOOT_ALL_FROM_CHEST } else { GetItemSettings::LOOT_ALL_FROM_BANK };
    let bag = has_void_bag(inventory);
    let fault = std::cell::Cell::new(0);
    let effects = std::cell::RefCell::new(Vec::new());
    let mut env = NativeDefaults::recording(ctx.input.has(PLAYER_WORLD_REMIX), &fault, PickupRecorder { log: &effects, my_player: owner, use_void_bag: bag, void_vault: Some(vault) });
    let left = get_item(&mut env, inventory, bank, src, settings).map_err(|_| PLAYER_ERR_DECLINED)?;
    if fault.get() != 0 {
        return Err(PLAYER_ERR_DECLINED);
    }
    Ok(LootRun { effects: effects.into_inner(), left })
}

/// The void vault's rows (`bank4`) of this player when the loot can reach them (a world chest and a void bag); an empty vec
/// otherwise. A vault the store does not hold declines.
fn loot_bank(state: &PlayerState, chest: i32, vault: bool) -> Result<(i32, Vec<ItemRecord>), i32> {
    if chest < 0 || !vault {
        return Ok((-1, Vec::new()));
    }
    let key = crate::sim::snapshot::container_key(state.record.who_am_i as u8, -5).ok_or(PLAYER_ERR_DECLINED)?;
    let rows = container_rows(key)?;
    if rows.is_empty() {
        return Err(PLAYER_ERR_DECLINED);
    }
    Ok((key, rows))
}

fn loot_skips(src: &ItemRecord, chest: i32) -> bool {
    src.type_ <= 0 || (chest == -5 && src.favorited != 0)
}

fn start_loot(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let key = chest_button_gate(state, ctx)?;
    let chest = state.record.chest;
    let owner = state.record.who_am_i == state.input.my_player;
    let mut inventory = inventory_rows(ctx)?;
    // `IsVoidVaultEnabled` is a bit fixed for the whole click (the player update refreshes it), so it is read once.
    let vault = has_void_bag(&inventory);
    state.extra[13] = vault as i32;
    let (_, mut bank) = loot_bank(state, chest, vault)?;
    let mut rows = container_rows(key)?;
    for row in rows.iter_mut() {
        if loot_skips(row, chest) {
            continue;
        }
        let run = loot_core(ctx, owner, &mut inventory, &mut bank, *row, chest, vault)?;
        *row = run.left;
    }
    state.locals[CD_ROW] = 0;
    state.locals[CD_STAGE] = L_STAGE_PLAN;
    state.extra[L_EFFECT] = 0;
    loot_drive(state, ctx)
}

fn pickup_call(state: &mut PlayerState, ctx: &PlayerContext, e: crate::item::world_native::PickupEffect) -> Result<PlayerCommand, i32> {
    use crate::item::world_native::PickupEffect as E;
    let (id, ints): (i32, Vec<i32>) = match e {
        E::Sound(id) => (PLAYER_CALL_PICKUP_SOUND, vec![id]),
        E::Log { target, slot, context, count } => (PLAYER_CALL_PICKUP_LOG, vec![(target == crate::item::inventory::LogTarget::Void) as i32, slot as i32, context, count]),
        E::Popup { item, count, long_text, void } => {
            set_item(state, ctx, MOUSE_ROW, item)?;
            (PLAYER_CALL_PICKUP_POPUP, vec![count, long_text as i32, void as i32])
        }
        E::Notify { item, count } => {
            set_item(state, ctx, MOUSE_ROW, item)?;
            (PLAYER_CALL_PICKUP_NOTIFY, vec![count.is_some() as i32, count.unwrap_or(0)])
        }
        E::LucyAxe => (PLAYER_CALL_PICKUP_LUCY_AXE, vec![]),
    };
    yield_at(state, P_CHEST_LOOT, call_with(id, &ints, &[]))
}

fn loot_drive(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let chest = state.record.chest;
    let key = chest_key(state)?;
    let len = crate::chest_store::container_len(key) as i32;
    let owner = state.record.who_am_i == state.input.my_player;
    loop {
        if state.locals[CD_STAGE] == L_STAGE_COIN {
            state.locals[CD_ROW] += 1;
            state.locals[CD_STAGE] = L_STAGE_PLAN;
            state.extra[L_EFFECT] = 0;
        }
        let row = state.locals[CD_ROW];
        if row >= len {
            return done_chest_button(state);
        }
        let src = cont_row(key, row).map_err(|_| PLAYER_ERR_TABLE)?;
        if loot_skips(&src, chest) {
            state.locals[CD_ROW] = row + 1;
            continue;
        }
        let before = inventory_rows(ctx).map_err(|_| PLAYER_ERR_TABLE)?;
        let mut inventory = before.clone();
        let vault = state.extra[13] != 0;
        let (bank_key, mut bank) = loot_bank(state, chest, vault).map_err(|_| PLAYER_ERR_TABLE)?;
        let bank_before = bank.clone();
        let run = loot_core(ctx, owner, &mut inventory, &mut bank, src, chest, vault).map_err(|_| PLAYER_ERR_TABLE)?;
        let n = state.extra[L_EFFECT] as usize;
        if let Some(&e) = run.effects.get(n) {
            state.extra[L_EFFECT] = (n + 1) as i32;
            return pickup_call(state, ctx, e);
        }
        for r in 0..LOOT_INV_ROWS as usize {
            if inventory[r] != before[r] {
                set_item(state, ctx, r as i32, inventory[r])?;
            }
        }
        for r in 0..bank.len() {
            if bank[r] != bank_before[r] {
                cont_put(bank_key, r as i32, bank[r])?;
            }
        }
        cont_put(key, row, run.left)?;
        state.locals[CD_STAGE] = L_STAGE_COIN;
        queue_coin_state_fx(state.record.who_am_i as i32, row, loot_context(chest), run.left.type_, run.left.stack);
        let c = OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_COIN_STATE).int(row).int(loot_context(chest)).int(run.left.type_).int(run.left.stack).build()?;
        return yield_at(state, P_CHEST_LOOT, c);
    }
}

/// `ChestUI.Restock` on copies: `inventory` the rows 0..=58, `item` the container rows. Returns whether anything moved
/// (`flag`), or `None` when `PickItemMovementAction` has no native answer.
fn restock_compute(inventory: &mut [ItemRecord], item: &mut [ItemRecord], lookups: &dyn crate::item::stacking::ItemLookups, chest: i32) -> Option<bool> {
    use super::pick_movement::{pick_item_movement_action as pick, OwnerFacts};
    let facts = OwnerFacts { chest };
    let mut types: Vec<i32> = Vec::new();
    let mut list: Vec<usize> = Vec::new();
    let mut list2: Vec<usize> = Vec::new();
    for num in (0..=57usize).rev() {
        let it = inventory[num];
        if (num < 50 || num >= 54) && !(71..=74).contains(&{ it.type_ }) {
            if it.stack == 0 || it.type_ == 0 {
                list2.push(num);
            } else if it.max_stack > 1 && (it.favorited == 0 || !crate::item::stacking::only_need_one_in_record(&it, lookups)) {
                types.push(it.type_);
                if it.stack < it.max_stack {
                    list.push(num);
                }
            }
        }
    }
    let mut flag = false;
    for i in 0..item.len() {
        if item[i].stack < 1 || item[i].prefix != 0 || !types.contains(&{ item[i].type_ }) {
            continue;
        }
        let mut flag2 = false;
        let mut j = 0usize;
        while j < list.len() {
            let num2 = list[j];
            let context = if num2 >= 50 { 2 } else { 0 };
            if !same_stack(&inventory[num2], &item[i]) || pick(inventory, context, num2 as i32, &item[i], &facts)? == -1 {
                j += 1;
                continue;
            }
            let mut num3 = item[i].stack;
            if inventory[num2].max_stack - inventory[num2].stack < num3 {
                num3 = inventory[num2].max_stack - inventory[num2].stack;
            }
            inventory[num2].stack += num3;
            item[i].stack -= num3;
            flag = true;
            let removed = inventory[num2].stack == inventory[num2].max_stack;
            if removed {
                list.remove(j);
            }
            if item[i].stack == 0 {
                item[i] = ItemRecord::new_item();
                flag2 = true;
                break;
            }
            if !removed {
                j += 1;
            }
        }
        if flag2 || list2.is_empty() || item[i].ammo == 0 {
            continue;
        }
        for k in 0..list2.len() {
            let slot = list2[k];
            let context2 = if slot >= 50 { 2 } else { 0 };
            if pick(inventory, context2, slot as i32, &item[i], &facts)? != -1 {
                let tmp = inventory[slot];
                inventory[slot] = item[i];
                item[i] = tmp;
                list.push(slot);
                list2.remove(k);
                flag = true;
                break;
            }
        }
    }
    Some(flag)
}

fn start_restock(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let key = chest_button_gate(state, ctx)?;
    let chest = state.record.chest;
    let before = inventory_rows(ctx)?;
    let cont_before = container_rows(key)?;
    let mut inventory = before.clone();
    let mut item = cont_before.clone();
    let fault = std::cell::Cell::new(0);
    let lookups = crate::item::world_native::NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
    let flag = restock_compute(&mut inventory, &mut item, &lookups, chest).ok_or(PLAYER_ERR_DECLINED)?;
    for r in 0..58usize {
        if inventory[r] != before[r] {
            set_item(state, ctx, r as i32, inventory[r])?;
        }
    }
    for r in 0..item.len() {
        if item[r] != cont_before[r] {
            cont_put(key, r as i32, item[r])?;
        }
    }
    if flag {
        return yield_at(state, P_CHEST_RESTOCK, sound_seven());
    }
    done_chest_button(state)
}


#[cfg(test)]
mod chest_button_tests {
    use super::*;
    use crate::player::tests::{resume, run_entry};

    /// Drives entry 902 (no item rows): (status, commands seen as (kind, ints[0], ints[1], ints[2])).
    fn drive(button: i32, r1: i32, r2: i32, chest: i32) -> (i32, Vec<(u16, i32, i32, i32)>) {
        let args = OutWriter::done().int(button).int(r1).int(r2).build().unwrap();
        let mut record = PlayerRecord::default();
        record.chest = chest;
        let (mut status, mut state, mut c) = run_entry(PLAYER_ENTRY_CHEST_BUTTON, args, record, PlayerFacts::default(), PlayerWorldInput::default());
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            let ints = c.ints;
            seen.push((c.kind, ints[0], ints[1], ints[2]));
            let (s, n, next) = resume(&state, PlayerHostResult::default());
            status = s;
            state = n;
            c = next;
        }
        (status, seen)
    }

    #[test]
    fn the_record_becomes_the_three_entry_ints_and_the_entry_has_the_inventory_rows() {
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_CHEST_BUTTON, reserved: 0, ints: [4, 0, 0] };
        let args = chest_button_entry_args(&cmd);
        let ints = args.ints;
        assert_eq!([ints[0], ints[1], ints[2]], [4, 0, 0]);
        assert!(admits(PLAYER_ENTRY_CHEST_BUTTON));
        assert_eq!(player_item_rows(PLAYER_ENTRY_CHEST_BUTTON), PLAYER_ITEM_ROWS_ABI33);
        assert!(player_admitted(PLAYER_ENTRY_CHEST_BUTTON));
        assert!(player_admitted(PLAYER_ENTRY_INV_SORT));
        assert!(player_admitted(PLAYER_ENTRY_RESPAWN_SKIP), "907 is the respawn skip (kind M)");
        assert!(!player_admitted(PLAYER_ENTRY_CLAIM_BANNER + 1), "905 is the craft (kind K), 906 the reforge (kind L), 907 the respawn skip (kind M), 908 the NPC talk (kind N), 909 the elder slime (kind O), 910 the hair change (kind P), 911 the hair buy (kind Q), 912 the dresser (kind R), 913 the pylon (kind 19), 914 the emote (kind 20), 915 the set power (kind 21), 916 the sacrifice (kind 22), 917 the clear (kind 23), 918 the hotbar (kind 24), 919 the claim (kind 25), 920 is not wired");
    }

    #[test]
    fn sort_is_one_host_call_with_the_open_container_then_done() {
        // Without the names table the native sort declines, so the host sort runs (decision 47 (b)); the lock keeps the glow
        // tests from setting the table meanwhile.
        let _g = crate::item_sorting_tables::TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::item_sorting_tables::test_set_names(None);
        for chest in [-2, -3, -4, -5, 0, 7] {
            let (status, seen) = drive(CHEST_BUTTON_SORT, 0, 0, chest);
            assert_eq!(status, 0, "chest {chest}");
            assert_eq!(seen, vec![(PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_SORT_CHEST, chest)], "chest {chest}");
        }
    }

    #[test]
    fn sort_with_nothing_open_is_done_with_no_call() {
        let (status, seen) = drive(CHEST_BUTTON_SORT, 0, 0, -1);
        assert_eq!(status, 0);
        assert!(seen.is_empty());
    }

    #[test]
    fn buttons_zero_to_three_decline_before_any_write() {
        for button in [CHEST_BUTTON_LOOT_ALL, CHEST_BUTTON_DEPOSIT_ALL, CHEST_BUTTON_QUICK_STACK, CHEST_BUTTON_RESTOCK] {
            for chest in [-2, -5, 3] {
                let (status, seen) = drive(button, 0, 0, chest);
                assert_eq!(status, PLAYER_ERR_DECLINED, "button {button} chest {chest}");
                assert!(seen.is_empty(), "button {button} chest {chest}");
            }
        }
    }

    #[test]
    fn unknown_ids_reserved_words_and_bad_containers_decline() {
        for button in [5, 9, -1, 100] {
            assert_eq!(drive(button, 0, 0, 0).0, PLAYER_ERR_DECLINED, "button {button}");
        }
        assert_eq!(drive(CHEST_BUTTON_SORT, 1, 0, 0).0, PLAYER_ERR_DECLINED, "reserved i1 set");
        assert_eq!(drive(CHEST_BUTTON_SORT, 0, 1, 0).0, PLAYER_ERR_DECLINED, "reserved i2 set");
        assert_eq!(drive(CHEST_BUTTON_SORT, 0, 0, -6).0, PLAYER_ERR_DECLINED, "container below the banks");
    }

    #[test]
    fn the_command_slot_reads_at_most_four_records_and_only_kind_eight() {
        let rec = |kind: u16, b: i32| PlayerLocalCommand { kind, reserved: 0, ints: [b, 0, 0] };
        let mut input = PlayerLocalInput { player: 3, command_count: 4, ..PlayerLocalInput::default() };
        input.commands[0] = rec(PLAYER_LOCAL_CMD_CHEST_BUTTON, 0);
        input.commands[1] = rec(PLAYER_LOCAL_CMD_TOGGLE_HB_LOCK, 9);
        input.commands[2] = rec(PLAYER_LOCAL_CMD_CHEST_BUTTON, 4);
        input.commands[3] = rec(PLAYER_LOCAL_CMD_CHEST_BUTTON, 3);
        let mut out = [[0i32; 3]; PLAYER_LOCAL_COMMAND_SLOTS];
        assert_eq!(input.chest_button_records(&mut out), 3);
        assert_eq!([out[0][0], out[1][0], out[2][0]], [0, 4, 3]);
        // A count of five is clamped to four, and a record past the count is never read.
        input.command_count = 5;
        assert_eq!(input.chest_button_records(&mut out), 3);
        input.command_count = 2;
        assert_eq!(input.chest_button_records(&mut out), 1);
        assert_eq!(out[0][0], 0);
        input.command_count = 0;
        assert_eq!(input.chest_button_records(&mut out), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn args(ctx: i32, slot: i32, flags: i32, split: i32, fast: i32, delay: i32) -> PlayerCommand {
        OutWriter::done().int(ctx).int(slot).int(flags).int(split).int(fast).int(delay).build().unwrap()
    }

    const RIGHT: i32 = SLOT_FLAG_MOUSE_RIGHT | SLOT_FLAG_MOUSE_RIGHT_RELEASE | SLOT_FLAG_CAN_ITEM_SWAP_AT;

    fn run(items: &mut [PlayerItemRow], a: PlayerCommand, record: PlayerRecord) -> (i32, Box<PlayerState>, PlayerCommand) {
        run_item_entry(PLAYER_ENTRY_SLOT_RIGHT, a, record, PlayerFacts::default(), PlayerWorldInput::default(), items)
    }

    fn put(items: &mut [PlayerItemRow], row: usize, t: i32, stack: i32, max: i32) {
        items[row].record.type_ = t;
        items[row].record.stack = stack;
        items[row].record.max_stack = max;
        items[row].sets = 0;
    }

    /// Drive every command: the host answers each one, the rows are the table.
    fn drive(items: &mut [PlayerItemRow], a: PlayerCommand, record: PlayerRecord) -> (i32, Vec<(u16, i32, i32)>, PlayerCommand) {
        let (mut status, mut state, mut c) = run(items, a, record);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            seen.push((c.kind, { c.ints }[0], { c.ints }[1]));
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), items);
            status = s;
            state = n;
            c = next;
        }
        (status, seen, c)
    }

    // ---- 8d2a-4b: ItemSlot.LeftClick (entry 897) ----

    const LREL: i32 = SLOT_L_FLAG_MOUSE_LEFT | SLOT_L_FLAG_MOUSE_LEFT_RELEASE;

    fn largs(context: i32, slot: i32, flags: i32) -> PlayerCommand {
        OutWriter::done().int(context).int(slot).int(flags).build().unwrap()
    }

    /// Drive a left entry to DONE: (status, the (kind, ints[0], ints[1]) of each command, the DONE command).
    fn drive_left(items: &mut [PlayerItemRow], a: PlayerCommand, record: PlayerRecord) -> (i32, Vec<(u16, i32, i32)>, PlayerCommand) {
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_SLOT_LEFT, a, record, PlayerFacts::default(), PlayerWorldInput::default(), items);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            seen.push((c.kind, { c.ints }[0], { c.ints }[1]));
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), items);
            status = s;
            state = n;
            c = next;
        }
        (status, seen, c)
    }

    fn fav_stack(items: &[PlayerItemRow], row: usize) -> (i32, u8, i32, u8) {
        let r = items[row].record;
        ({ r.type_ }, { r.favorited }, { r.stack }, { r.new_and_shiny })
    }

    /// The effects of a plain grid release: the announce (CALL 866 op 0), the coin state (op 1) and the sound (7).
    #[test]
    fn a_left_release_picks_up_the_whole_stack() {
        let mut items = item_table();
        put(&mut items, 3, 206, 10, 999);
        items[59].present = 1;
        let (status, seen, _) = drive_left(&mut items, largs(0, 3, LREL), PlayerRecord::default());
        assert_eq!(status, 0);
        assert_eq!(fav_stack(&items, 3), (0, 0, 0, 0), "the slot is air");
        assert_eq!(fav_stack(&items, 59).0, 206);
        assert_eq!(fav_stack(&items, 59).2, 10);
        assert_eq!(seen, vec![(PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_ANNOUNCE), (PLAYER_CMD_SOUND, 7, -1), (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_COIN_STATE)]);
    }

    #[test]
    fn a_left_release_places_the_carried_stack_and_notifies_on_the_grid() {
        let mut items = item_table();
        put(&mut items, 4, 0, 0, 999);
        items[4].record = ItemRecord::new_item();
        put(&mut items, 59, 206, 3, 999);
        items[59].present = 1;
        let (_, seen, _) = drive_left(&mut items, largs(0, 4, LREL), PlayerRecord::default());
        assert_eq!(fav_stack(&items, 4).0, 206);
        assert_eq!(fav_stack(&items, 4).2, 3);
        assert_eq!(fav_stack(&items, 59).0, 0, "the carried row is air");
        assert!(seen.iter().any(|s| *s == (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_NOTIFY)), "the grid notifies the pickup");
        // The ammo context places without the notify.
        let mut items2 = item_table();
        put(&mut items2, 54, 0, 0, 999);
        items2[54].record = ItemRecord::new_item();
        put(&mut items2, 59, 206, 3, 999);
        items2[59].present = 1;
        let (_, seen2, _) = drive_left(&mut items2, largs(2, 54, LREL | SLOT_L_FLAG_MOUSE_FITS_AMMO), PlayerRecord::default());
        assert!(!seen2.iter().any(|s| s.1 == PLAYER_CALL_SLOT_FX && s.2 == SLOT_FX_NOTIFY));
        assert_eq!(fav_stack(&items2, 54).2, 3);
    }

    #[test]
    fn a_merge_adds_up_to_the_max_and_keeps_the_rest_in_the_mouse() {
        let mut items = item_table();
        put(&mut items, 5, 75, 10, 999);
        put(&mut items, 59, 75, 5, 999);
        items[59].present = 1;
        let (_, seen, _) = drive_left(&mut items, largs(0, 5, LREL), PlayerRecord::default());
        assert_eq!((fav_stack(&items, 5).2, fav_stack(&items, 59).0), (15, 0), "the merged stack, the carried row emptied");
        assert_eq!(seen.iter().filter(|s| s.1 == PLAYER_CALL_SLOT_FX && s.2 == SLOT_FX_ANNOUNCE).count(), 2, "the pick and the merge are both announced");
        // Overflow: the slot holds 990 of 999 and the carried stack is 20: the slot takes 9 and the mouse keeps 11.
        put(&mut items, 6, 75, 20, 999);
        put(&mut items, 59, 75, 990, 999);
        let _ = drive_left(&mut items, largs(0, 6, LREL), PlayerRecord::default());
        assert_eq!((fav_stack(&items, 6).2, fav_stack(&items, 59).2), (999, 11));
    }

    #[test]
    fn a_different_type_swaps_and_a_favourite_moves_with_the_stack() {
        let mut items = item_table();
        put(&mut items, 7, 3, 10, 999);
        put(&mut items, 59, 1, 3, 999);
        items[59].present = 1;
        let _ = drive_left(&mut items, largs(0, 7, LREL), PlayerRecord::default());
        assert_eq!((fav_stack(&items, 7).0, fav_stack(&items, 7).2, fav_stack(&items, 59).0, fav_stack(&items, 59).2), (1, 3, 3, 10));
        // A favourite slot picked into a free mouse: the favourite goes with the stack (the swap moves the record).
        let mut items = item_table();
        put(&mut items, 8, 75, 10, 999);
        items[8].record.favorited = 1;
        items[59].present = 1;
        let _ = drive_left(&mut items, largs(0, 8, LREL), PlayerRecord::default());
        assert_eq!(fav_stack(&items, 59).1, 1);
        // Same type, favourite in the slot, merge: the favourite follows the swapped record and then the favourite swap.
        let mut items = item_table();
        put(&mut items, 9, 75, 10, 999);
        items[9].record.favorited = 1;
        put(&mut items, 59, 75, 5, 999);
        items[59].present = 1;
        let _ = drive_left(&mut items, largs(0, 9, LREL), PlayerRecord::default());
        assert_eq!((fav_stack(&items, 9).1, fav_stack(&items, 9).2), (1, 15));
    }

    #[test]
    fn a_press_without_release_only_clears_new_and_shiny() {
        let mut items = item_table();
        put(&mut items, 10, 75, 10, 999);
        items[10].record.new_and_shiny = 1;
        put(&mut items, 59, 0, 0, 999);
        items[59].present = 1;
        let (_, seen, _) = drive_left(&mut items, largs(0, 10, SLOT_L_FLAG_MOUSE_LEFT), PlayerRecord::default());
        assert_eq!((fav_stack(&items, 10), seen.len()), ((75, 0, 10, 0), 0));
    }

    #[test]
    fn the_declines_and_the_early_returns_write_nothing() {
        let mut items = item_table();
        put(&mut items, 11, 75, 10, 999);
        items[11].record.new_and_shiny = 1;
        put(&mut items, 59, 0, 0, 999);
        items[59].present = 1;
        // The cursor paths of OverrideLeftClick and the tile-entity shift path: declined before any write.
        for flag in [SLOT_L_FLAG_OVERRIDE_CURSOR, SLOT_L_FLAG_SHIFT_TILE_ENTITY] {
            let status = run_item_entry(PLAYER_ENTRY_SLOT_LEFT, largs(0, 11, LREL | flag), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0;
            assert_eq!(status, PLAYER_ERR_DECLINED, "flag {flag}");
        }
        assert_eq!(fav_stack(&items, 11), (75, 0, 10, 1), "a decline changes nothing");
        // Other contexts and the bad slot decline.
        assert_eq!(run_item_entry(PLAYER_ENTRY_SLOT_LEFT, largs(1, 11, LREL), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0, PLAYER_ERR_DECLINED);
        assert_eq!(run_item_entry(PLAYER_ENTRY_SLOT_LEFT, largs(0, 58, LREL), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0, PLAYER_ERR_DECLINED);
        // The pending return happens before newAndShiny is cleared.
        let _ = drive_left(&mut items, largs(0, 11, LREL | SLOT_L_FLAG_PENDING), PlayerRecord::default());
        assert_eq!(fav_stack(&items, 11), (75, 0, 10, 1));
        // A held animation: newAndShiny clears, nothing else moves.
        let record = PlayerRecord { item_animation: 3, ..PlayerRecord::default() };
        let _ = drive_left(&mut items, largs(0, 11, LREL), record);
        assert_eq!(fav_stack(&items, 11), (75, 0, 10, 0));
        // Context 2 with a carried item that does not fit the ammo slot: nothing is picked.
        let _ = drive_left(&mut items, largs(2, 11, LREL), PlayerRecord::default());
        assert_eq!(fav_stack(&items, 11), (75, 0, 10, 0));
        assert_eq!(fav_stack(&items, 59).0, 0);
    }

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

    #[test]
    fn picks_one_into_an_empty_mouse_and_clears_the_slot() {
        let mut items = item_table();
        put(&mut items, 3, 206, 1, 99);
        items[MOUSE_ROW as usize].present = 1;
        items[3].record.favorited = 1;
        let (status, seen, done) = drive(&mut items, args(0, 3, RIGHT, 0, 0, 7), PlayerRecord::default());
        assert_eq!((status, { done.ints }[0]), (0, 30), "stackSplit 0 becomes 30");
        assert_eq!({ items[3].record.type_ }, 0, "the slot is air");
        assert_eq!(items[3].record, ItemRecord::new_item());
        assert_eq!(({ items[59].record.type_ }, { items[59].record.stack }, { items[59].record.favorited }), (206, 1, 1), "a lone favourite stays favourite");
        assert_eq!(seen.iter().map(|s| (s.0, s.1, s.2)).collect::<Vec<_>>(), vec![
            (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_ANNOUNCE),
            (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_COIN_STATE),
            (PLAYER_CMD_SOUND, 12, -1),
        ]);
    }

    #[test]
    fn splits_a_stack_and_uses_the_delay_after_the_first() {
        let mut items = item_table();
        put(&mut items, 5, 75, 10, 99);
        items[59].present = 1;
        let (_, _, done) = drive(&mut items, args(0, 5, RIGHT, 0, 0, 7), PlayerRecord::default());
        assert_eq!(({ items[5].record.stack }, { items[59].record.stack }, { done.ints }[0]), (9, 1, 30));
        // Same type in the mouse: no announce, stackSplit takes the delay.
        let (_, seen, done) = drive(&mut items, args(0, 5, RIGHT, 1, 0, 7), PlayerRecord::default());
        assert_eq!(({ items[5].record.stack }, { items[59].record.stack }, { done.ints }[0]), (8, 2, 7));
        assert_eq!(seen.len(), 2, "coin state and sound only");
        // Over the split gate: nothing.
        let (_, seen, done) = drive(&mut items, args(0, 5, RIGHT, 2, 0, 7), PlayerRecord::default());
        assert_eq!(({ items[5].record.stack }, { done.ints }[0], seen.len()), (8, 2, 0));
        // superFastStack 2: three picks, each one refreshing the cooldown.
        let (_, _, done) = drive(&mut items, args(0, 5, RIGHT, 0, 2, 7), PlayerRecord::default());
        assert_eq!(({ items[5].record.stack }, { items[59].record.stack }, { done.ints }[0]), (5, 5, 7));
    }

    #[test]
    fn a_full_or_different_mouse_stack_takes_nothing() {
        let mut items = item_table();
        put(&mut items, 5, 75, 10, 99);
        put(&mut items, 59, 75, 99, 99);
        items[59].present = 1;
        let (_, seen, _) = drive(&mut items, args(0, 5, RIGHT, 0, 0, 7), PlayerRecord::default());
        assert_eq!(({ items[5].record.stack }, seen.len()), (10, 0));
        put(&mut items, 59, 76, 3, 99);
        let (_, seen, _) = drive(&mut items, args(0, 5, RIGHT, 0, 0, 7), PlayerRecord::default());
        assert_eq!(({ items[5].record.stack }, seen.len()), (10, 0));
    }

    #[test]
    fn declines_the_branches_that_are_not_the_plain_pickup() {
        let mut items = item_table();
        put(&mut items, 5, 75, 1, 99);
        items[59].present = 1;
        for flag in [SLOT_FLAG_OPENABLE_BAG, SLOT_FLAG_HAS_ITEM_SWAP, SLOT_FLAG_CAN_BE_EQUIPPED] {
            let (status, _, _) = run(&mut items, args(0, 5, RIGHT | flag, 0, 0, 7), PlayerRecord::default());
            assert_eq!(status, PLAYER_ERR_DECLINED, "flag {flag}");
        }
        // The same branch with the button still held returns with no change.
        let (status, seen, _) = drive(&mut items, args(0, 5, (RIGHT & !SLOT_FLAG_MOUSE_RIGHT_RELEASE) | SLOT_FLAG_OPENABLE_BAG, 0, 0, 7), PlayerRecord::default());
        assert_eq!((status, { items[5].record.stack }, seen.len()), (0, 1, 0));
        // Other contexts decline too.
        assert_eq!(run(&mut items, args(1, 5, RIGHT, 0, 0, 7), PlayerRecord::default()).0, PLAYER_ERR_DECLINED);
        assert_eq!(run(&mut items, args(15, 5, RIGHT, 0, 0, 7), PlayerRecord::default()).0, PLAYER_ERR_DECLINED);
    }

    #[test]
    fn the_early_returns() {
        let mut items = item_table();
        put(&mut items, 5, 75, 10, 99);
        items[5].record.new_and_shiny = 1;
        items[59].present = 1;
        // Pending actions: not even newAndShiny changes.
        let _ = drive(&mut items, args(0, 5, RIGHT | SLOT_FLAG_PENDING_ACTIONS, 0, 0, 7), PlayerRecord::default());
        assert_eq!(({ items[5].record.new_and_shiny }, { items[5].record.stack }), (1, 10));
        // Animating: newAndShiny clears, nothing is picked.
        let record = PlayerRecord { item_animation: 3, ..PlayerRecord::default() };
        let _ = drive(&mut items, args(0, 5, RIGHT, 0, 0, 7), record);
        assert_eq!(({ items[5].record.new_and_shiny }, { items[5].record.stack }), (0, 10));
        // Button not down.
        let _ = drive(&mut items, args(0, 5, SLOT_FLAG_CAN_ITEM_SWAP_AT, 0, 0, 7), PlayerRecord::default());
        assert_eq!({ items[5].record.stack }, 10);
        // The ammo context takes the same path.
        let (_, _, _) = drive(&mut items, args(2, 5, RIGHT, 0, 0, 7), PlayerRecord::default());
        assert_eq!({ items[5].record.stack }, 9);
    }
}

#[cfg(test)]
mod alt_tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn put(items: &mut [PlayerItemRow], row: usize, t: i32, stack: i32, max: i32) {
        items[row].record.type_ = t;
        items[row].record.stack = stack;
        items[row].record.max_stack = max;
        items[row].sets = 0;
    }

    fn altargs(context: i32, slot: i32, action: i32, flags: i32) -> PlayerCommand {
        OutWriter::done().int(context).int(slot).int(action).int(flags).build().unwrap()
    }

    /// Drive a kind D entry to DONE: (status, the (kind, ints[0], ints[1]) of each command).
    fn drive_alt(items: &mut [PlayerItemRow], a: PlayerCommand, record: PlayerRecord) -> (i32, Vec<(u16, i32, i32)>) {
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_SLOT_ALT, a, record, PlayerFacts::default(), PlayerWorldInput::default(), items);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            seen.push((c.kind, { c.ints }[0], { c.ints }[1]));
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), items);
            status = s;
            state = n;
            c = next;
        }
        (status, seen)
    }

    const ALT_RELEASE: i32 = SLOT_ALT_FLAG_MOUSE_LEFT | SLOT_ALT_FLAG_MOUSE_LEFT_RELEASE;

    fn rec(items: &[PlayerItemRow], row: usize) -> (i32, i32, i32, u8, u8) {
        let r = items[row].record;
        ({ r.type_ }, { r.stack }, { r.prefix } as i32, { r.favorited }, { r.new_and_shiny })
    }

    #[test]
    fn the_trash_action_moves_the_stack_to_the_trash_row_and_empties_the_slot() {
        let mut items = item_table();
        put(&mut items, 3, 206, 10, 999);
        items[3].record.new_and_shiny = 1;
        items[TRASH_ROW as usize].present = 1;
        put(&mut items, TRASH_ROW as usize, 75, 4, 999);
        let (status, seen) = drive_alt(&mut items, altargs(0, 3, 6, ALT_RELEASE), PlayerRecord::default());
        assert_eq!(status, 0);
        assert_eq!(rec(&items, 3), (206, 10, 0, 0, 0), "the slot is left to the host's TurnToAir (CALL 866 op 4); new and shiny is cleared first");
        assert_eq!(rec(&items, TRASH_ROW as usize).0, 206, "the trash row takes the stack");
        assert_eq!(rec(&items, TRASH_ROW as usize).1, 10);
        assert_eq!(
            seen,
            vec![
                (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_SOUND_TRASH),
                (PLAYER_CMD_SOUND, 7, -1),
                (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_ANNOUNCE),
                (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_TURN_TO_AIR),
                (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_COIN_STATE),
            ],
            "TrashItem sound, sound 7, the announce (to trash, 6), TurnToAir, the coin slot state, in vanilla's order"
        );
    }

    #[test]
    fn the_ammo_context_trashes_too_and_the_declines_write_nothing() {
        let mut items = item_table();
        put(&mut items, 54, 771, 40, 999);
        items[54].record.new_and_shiny = 1;
        items[TRASH_ROW as usize].present = 1;
        let (status, _) = drive_alt(&mut items, altargs(2, 54, 6, ALT_RELEASE), PlayerRecord::default());
        assert_eq!((status, rec(&items, TRASH_ROW as usize).0), (0, 771));
        // Declines, each before any write: a held button, another cursor value, the menu, the tile entity, Journey, a favourite, air.
        let mut items = item_table();
        put(&mut items, 11, 75, 10, 999);
        items[11].record.new_and_shiny = 1;
        items[TRASH_ROW as usize].present = 1;
        put(&mut items, TRASH_ROW as usize, 0, 0, 999);
        let before = rec(&items, 11);
        for (ctx, slot, action, flags) in [
            (0, 11, 6, SLOT_ALT_FLAG_MOUSE_LEFT),
            (0, 11, 9, ALT_RELEASE),
            (0, 11, 10, ALT_RELEASE),
            (1, 11, 6, ALT_RELEASE),
            (0, 58, 6, ALT_RELEASE),
            (0, 11, 6, ALT_RELEASE | SLOT_ALT_FLAG_MENU),
            (0, 11, 6, ALT_RELEASE | SLOT_ALT_FLAG_SHIFT_TILE_ENTITY),
            (0, 11, 6, ALT_RELEASE | SLOT_ALT_FLAG_JOURNEY),
        ] {
            let status = run_item_entry(PLAYER_ENTRY_SLOT_ALT, altargs(ctx, slot, action, flags), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0;
            assert_eq!(status, PLAYER_ERR_DECLINED, "ctx {ctx} slot {slot} action {action} flags {flags}");
        }
        assert_eq!(rec(&items, 11), before, "a decline changes nothing");
        assert_eq!(rec(&items, TRASH_ROW as usize).0, 0);
        // A favourite and an air slot decline.
        items[11].record.favorited = 1;
        let status = run_item_entry(PLAYER_ENTRY_SLOT_ALT, altargs(0, 11, 6, ALT_RELEASE), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0;
        assert_eq!(status, PLAYER_ERR_DECLINED);
        items[11].record = ItemRecord::new_item();
        let status = run_item_entry(PLAYER_ENTRY_SLOT_ALT, altargs(0, 11, 6, ALT_RELEASE), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0;
        assert_eq!(status, PLAYER_ERR_DECLINED);
    }

    #[test]
    fn a_pending_inventory_action_returns_before_anything() {
        let mut items = item_table();
        put(&mut items, 12, 75, 10, 999);
        items[12].record.new_and_shiny = 1;
        items[TRASH_ROW as usize].present = 1;
        let (status, seen) = drive_alt(&mut items, altargs(0, 12, 6, ALT_RELEASE | SLOT_ALT_FLAG_PENDING), PlayerRecord::default());
        assert_eq!(status, 0);
        assert!(seen.is_empty());
        assert_eq!(rec(&items, 12), (75, 10, 0, 0, 1), "nothing is cleared or moved");
    }

    #[test]
    fn a_kind_d_record_becomes_the_entry_arguments() {
        let word = pack_alt_word(SLOT_ALT_ACTION_TRASH, ALT_RELEASE | SLOT_ALT_FLAG_SHIFT_TILE_ENTITY);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SLOT_ALT, reserved: 0, ints: [2, 54, word] };
        assert_eq!({ cmd.kind }, PLAYER_LOCAL_CMD_SLOT_ALT);
        let a = alt_entry_args(&cmd);
        assert_eq!({ a.ints }[..4], [2, 54, 6, (ALT_RELEASE | SLOT_ALT_FLAG_SHIFT_TILE_ENTITY)]);
    }

    #[test]
    fn entry_898_takes_the_mouse_and_the_trash_rows() {
        assert_eq!(player_item_rows(PLAYER_ENTRY_SLOT_ALT), PLAYER_ITEM_ROWS_ABI33);
        assert!(player_admitted(PLAYER_ENTRY_SLOT_ALT));
    }
}

#[cfg(test)]
mod toggle_tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    const TREL: i32 = SLOT_T_FLAG_MOUSE_LEFT | SLOT_T_FLAG_MOUSE_LEFT_RELEASE | SLOT_T_FLAG_CAN_FAVORITE;

    fn targs(context: i32, slot: i32, flags: i32) -> PlayerCommand {
        OutWriter::done().int(context).int(slot).int(flags).build().unwrap()
    }

    fn drive_toggle(items: &mut [PlayerItemRow], a: PlayerCommand, record: PlayerRecord) -> (i32, Vec<(u16, i32, i32)>) {
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_SLOT_TOGGLE, a, record, PlayerFacts::default(), PlayerWorldInput::default(), items);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            seen.push((c.kind, { c.ints }[0], { c.ints }[1]));
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), items);
            status = s;
            state = n;
            c = next;
        }
        (status, seen)
    }

    #[test]
    fn the_favourite_flips_with_the_sound_and_nothing_moves() {
        let mut items = item_table();
        items[5].record.type_ = 2;
        items[5].record.stack = 10;
        items[5].record.new_and_shiny = 1;
        let (status, seen) = drive_toggle(&mut items, targs(0, 5, TREL), PlayerRecord::default());
        assert_eq!(status, 0);
        assert_eq!((items[5].record.favorited, items[5].record.stack, items[5].record.new_and_shiny), (1, 10, 0));
        assert_eq!(seen, vec![(PLAYER_CMD_SOUND, 12, -1)]);
        let (_, _) = drive_toggle(&mut items, targs(2, 5, TREL), PlayerRecord::default());
        assert_eq!(items[5].record.favorited, 0, "a second toggle clears it");
    }

    #[test]
    fn the_declines_and_the_pending_return() {
        let mut items = item_table();
        items[6].record.type_ = 2;
        items[6].record.stack = 10;
        let before = items[6].record;
        for flags in [SLOT_T_FLAG_MOUSE_LEFT | SLOT_T_FLAG_CAN_FAVORITE, TREL | SLOT_T_FLAG_SHIFT_TILE_ENTITY, SLOT_T_FLAG_MOUSE_LEFT_RELEASE | SLOT_T_FLAG_MOUSE_LEFT] {
            let status = run_item_entry(PLAYER_ENTRY_SLOT_TOGGLE, targs(0, 6, flags), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0;
            assert_eq!(status, PLAYER_ERR_DECLINED, "flags {flags}");
        }
        assert_eq!(items[6].record.favorited, before.favorited);
        assert!(run_item_entry(PLAYER_ENTRY_SLOT_TOGGLE, targs(1, 6, TREL), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0 == PLAYER_ERR_DECLINED);
        let (status, seen) = drive_toggle(&mut items, targs(0, 6, TREL | SLOT_T_FLAG_PENDING), PlayerRecord::default());
        assert_eq!((status, seen.len(), items[6].record.favorited), (0, 0, 0), "pending: nothing changes");
    }

    #[test]
    fn a_kind_a_record_becomes_the_entry_arguments() {
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SLOT_TOGGLE, reserved: 0, ints: [2, 54, TREL] };
        let a = toggle_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [2, 54, TREL]);
        assert_eq!(player_item_rows(PLAYER_ENTRY_SLOT_TOGGLE), PLAYER_ITEM_ROWS_ABI33);
        assert!(player_admitted(PLAYER_ENTRY_SLOT_TOGGLE));
    }
}

#[cfg(test)]
mod equip_tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    const EQUIP_RELEASE: i32 = SLOT_E_FLAG_MOUSE_RIGHT | SLOT_E_FLAG_MOUSE_RIGHT_RELEASE | SLOT_E_FLAG_MOUSE_CANNOT_STACK;

    fn put(items: &mut [PlayerItemRow], row: usize, t: i32, stack: i32) {
        items[row].record.type_ = t;
        items[row].record.stack = stack;
        items[row].record.max_stack = 1;
        items[row].present = 1;
        items[row].sets = 0;
    }

    fn args(context: i32, slot: i32, flags: i32) -> PlayerCommand {
        OutWriter::done().int(context).int(slot).int(flags).build().unwrap()
    }

    /// Drive a kind E entry to DONE: (status, the (kind, ints[0], ints[1]) of each command).
    fn drive(items: &mut [PlayerItemRow], a: PlayerCommand) -> (i32, Vec<(u16, i32, i32)>) {
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_SLOT_EQUIP, a, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), items);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            seen.push((c.kind, { c.ints }[0], { c.ints }[1]));
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), items);
            status = s;
            state = n;
            c = next;
        }
        (status, seen)
    }

    #[test]
    fn the_item_swap_branch_calls_the_managed_try_item_swap_after_the_new_and_shiny_clear() {
        let mut items = item_table();
        put(&mut items, 3, 4131, 1);
        items[3].record.new_and_shiny = 1;
        let (status, seen) = drive(&mut items, args(0, 3, EQUIP_RELEASE | SLOT_E_FLAG_ITEM_SWAP));
        assert_eq!(status, 0);
        assert_eq!(items[3].record.new_and_shiny, 0);
        assert_eq!(seen, vec![(PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_TRY_ITEM_SWAP)]);
    }

    #[test]
    fn the_equip_branch_calls_the_managed_swap_equip_and_the_item_swap_wins_when_both_hold() {
        let mut items = item_table();
        put(&mut items, 7, 2, 1);
        let (status, seen) = drive(&mut items, args(0, 7, EQUIP_RELEASE | SLOT_E_FLAG_EQUIP));
        assert_eq!((status, seen), (0, vec![(PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_SWAP_EQUIP)]));
        let (status, seen) = drive(&mut items, args(0, 7, EQUIP_RELEASE | SLOT_E_FLAG_EQUIP | SLOT_E_FLAG_ITEM_SWAP));
        assert_eq!((status, seen), (0, vec![(PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_TRY_ITEM_SWAP)]));
    }

    #[test]
    fn no_release_or_an_item_animation_is_a_return_with_no_call() {
        let mut items = item_table();
        put(&mut items, 5, 2, 1);
        let held = SLOT_E_FLAG_MOUSE_RIGHT | SLOT_E_FLAG_MOUSE_CANNOT_STACK | SLOT_E_FLAG_EQUIP;
        assert_eq!(drive(&mut items, args(0, 5, held)), (0, vec![]));
        assert_eq!(drive(&mut items, args(0, 5, EQUIP_RELEASE | SLOT_E_FLAG_EQUIP | SLOT_E_FLAG_ITEM_ANIMATION)), (0, vec![]));
        assert_eq!(drive(&mut items, args(0, 5, EQUIP_RELEASE | SLOT_E_FLAG_EQUIP | SLOT_E_FLAG_PENDING)), (0, vec![]));
    }

    #[test]
    fn every_other_case_declines_before_any_write() {
        let mut items = item_table();
        put(&mut items, 9, 2, 1);
        items[9].record.new_and_shiny = 1;
        let base = EQUIP_RELEASE | SLOT_E_FLAG_EQUIP;
        for flags in [
            base & !SLOT_E_FLAG_MOUSE_RIGHT,
            base | SLOT_E_FLAG_GAMEPAD_UI,
            base | SLOT_E_FLAG_OPENABLE_BAG,
            base & !SLOT_E_FLAG_MOUSE_CANNOT_STACK,
            SLOT_E_FLAG_MOUSE_RIGHT | SLOT_E_FLAG_MOUSE_RIGHT_RELEASE | SLOT_E_FLAG_MOUSE_CANNOT_STACK,
        ] {
            let (status, seen) = drive(&mut items, args(0, 9, flags));
            assert_eq!(status, PLAYER_ERR_DECLINED, "flags {flags:#x}");
            assert!(seen.is_empty());
            assert_eq!(items[9].record.new_and_shiny, 1, "no write before a decline");
        }
        let (status, _) = drive(&mut items, args(2, 9, base));
        assert_eq!(status, PLAYER_ERR_DECLINED, "context 2 has no equip branch");
        let (status, _) = drive(&mut items, args(0, 58, base));
        assert_eq!(status, PLAYER_ERR_DECLINED, "slot 58 is the carried row's slot range");
    }
}

#[cfg(test)]
mod hide_tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    const ALL: i32 = SLOT_H_FLAG_MOUSE_LEFT | SLOT_H_FLAG_MOUSE_LEFT_RELEASE | SLOT_H_FLAG_MOUSE_AIR | SLOT_H_FLAG_ON_ICON;

    fn hargs(toggle: i32, slot: i32, flags: i32) -> PlayerCommand {
        OutWriter::done().int(toggle).int(slot).int(flags).build().unwrap()
    }

    /// Drives the entry; `int_value` is the host's answer to the managed flip (the new bit). Returns the status, the final
    /// state's record and the commands seen as (kind, ints[0], ints[1]).
    fn drive(items: &mut [PlayerItemRow], a: PlayerCommand, record: PlayerRecord, int_value: i32) -> (i32, PlayerRecord, Vec<(u16, i32, i32)>) {
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_SLOT_HIDE, a, record, PlayerFacts::default(), PlayerWorldInput::default(), items);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            seen.push((c.kind, { c.ints }[0], { c.ints }[1]));
            let host = PlayerHostResult { int_value, ..PlayerHostResult::default() };
            let (s, n, next) = resume_items(&state, host, items);
            status = s;
            state = n;
            c = next;
        }
        (status, state.record, seen)
    }

    fn misc_row(items: &mut [PlayerItemRow], slot: usize, buff: i32) {
        items[(PLAYER_ITEM_ROW_MISC_EQUIP as usize) + slot].present = 1;
        items[(PLAYER_ITEM_ROW_MISC_EQUIP as usize) + slot].record.buff_type = buff;
    }

    #[test]
    fn the_accessory_click_flips_the_managed_bit_then_plays_the_sound() {
        let mut items = item_table();
        let (status, _, seen) = drive(&mut items, hargs(SLOT_H_TOGGLE_ACCESSORY, 5, ALL), PlayerRecord::default(), 1);
        assert_eq!(status, 0);
        // CALL 866 (op 7: toggle 0, slot 5), then the sound 12.
        assert_eq!(seen, vec![(PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_HIDE_TOGGLE), (PLAYER_CMD_SOUND, 12, -1)]);
    }

    #[test]
    fn the_pet_hide_clears_its_buff_natively_and_the_light_clears_three() {
        let mut items = item_table();
        misc_row(&mut items, 0, 60);
        let (status, _, seen) = drive(&mut items, hargs(SLOT_H_TOGGLE_MISC, 0, ALL), PlayerRecord::default(), 1);
        assert_eq!(status, 0);
        assert_eq!(seen, vec![(PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_HIDE_TOGGLE), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_CLEAR_BUFF, 60), (PLAYER_CMD_SOUND, 12, -1)]);
        let mut items = item_table();
        misc_row(&mut items, 1, SLOT_FX_HIDE_BUFF_TYPE_LIGHT);
        let (_, _, seen) = drive(&mut items, hargs(SLOT_H_TOGGLE_MISC, 1, ALL), PlayerRecord::default(), 1);
        let clears: Vec<i32> = seen.iter().filter(|s| s.1 == PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_CLEAR_BUFF).map(|s| s.2).collect();
        assert_eq!(clears, vec![27, 102, 101], "ToggleLight clears its buff, then 102 and 101 when the buff is 27");
    }

    #[test]
    fn a_misc_show_clears_nothing() {
        let mut items = item_table();
        misc_row(&mut items, 0, 60);
        let (status, _, seen) = drive(&mut items, hargs(SLOT_H_TOGGLE_MISC, 0, ALL), PlayerRecord::default(), 0);
        assert_eq!(status, 0);
        assert_eq!(seen, vec![(PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_HIDE_TOGGLE), (PLAYER_CMD_SOUND, 12, -1)]);
    }

    #[test]
    fn the_super_cart_flips_the_record_when_unlocked() {
        let mut items = item_table();
        let mut record = PlayerRecord::default();
        record.unlocked_super_cart = 1;
        let (status, record, seen) = drive(&mut items, hargs(SLOT_H_TOGGLE_CART, 0, ALL), record, 0);
        assert_eq!((status, record.enabled_super_cart), (0, 1));
        assert_eq!(seen, vec![(PLAYER_CMD_SOUND, 12, -1)]);
        let (_, record, _) = drive(&mut items, hargs(SLOT_H_TOGGLE_CART, 0, ALL), record, 0);
        assert_eq!(record.enabled_super_cart, 0, "a second click turns it off");
    }

    #[test]
    fn the_declines_come_before_any_write() {
        let mut items = item_table();
        let mut record = PlayerRecord::default();
        record.unlocked_super_cart = 0;
        for a in [hargs(SLOT_H_TOGGLE_ACCESSORY, 2, ALL), hargs(SLOT_H_TOGGLE_ACCESSORY, 10, ALL), hargs(SLOT_H_TOGGLE_MISC, 2, ALL), hargs(SLOT_H_TOGGLE_CART, 1, ALL), hargs(7, 0, ALL), hargs(SLOT_H_TOGGLE_CART, 0, ALL)] {
            let status = run_item_entry(PLAYER_ENTRY_SLOT_HIDE, a, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items).0;
            assert_eq!(status, PLAYER_ERR_DECLINED, "{:?}", { a.ints });
        }
        // The misc pet with no item row (the table is short): declined before the managed flip.
        let mut short = item_table();
        short[PLAYER_ITEM_ROW_MISC_EQUIP as usize].present = 0;
        let status = run_item_entry(PLAYER_ENTRY_SLOT_HIDE, hargs(SLOT_H_TOGGLE_MISC, 0, ALL), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut short).0;
        assert_eq!(status, PLAYER_ERR_DECLINED);
    }

    #[test]
    fn no_click_is_a_no_op() {
        let mut items = item_table();
        for flags in [ALL & !SLOT_H_FLAG_MOUSE_LEFT_RELEASE, ALL & !SLOT_H_FLAG_MOUSE_AIR, ALL & !SLOT_H_FLAG_ON_ICON, 0] {
            let (status, _, seen) = drive(&mut items, hargs(SLOT_H_TOGGLE_ACCESSORY, 3, flags), PlayerRecord::default(), 1);
            assert_eq!((status, seen.len()), (0, 0), "flags {flags}");
        }
    }

    #[test]
    fn a_kind_f_record_becomes_the_entry_arguments() {
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SLOT_HIDE, reserved: 0, ints: [1, 1, ALL] };
        let a = hide_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [1, 1, ALL]);
        assert_eq!(player_item_rows(PLAYER_ENTRY_SLOT_HIDE), PLAYER_ITEM_ROWS);
        assert!(player_admitted(PLAYER_ENTRY_SLOT_HIDE));
    }
}

#[cfg(test)]
mod chest_deposit_tests {
    use super::*;
    use crate::chest_store::{test_clear_bank, test_set_bank};
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    // Each test owns one player (the store is global; the tests run in parallel).
    const PIGGY: i32 = -2;

    /// The defaults table needs the item count and the world conditions (MoveCoins' SetDefaults(71..74)); the bridge pushes both
    /// in the server, so the tests push the vanilla count and no world condition. Every test calls this before its first drive.
    fn ready_defaults() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
    }

    fn set_row(items: &mut [PlayerItemRow], row: usize, t: i32, stack: i32, max: i32, fav: u8) {
        items[row].record.type_ = t;
        items[row].record.stack = stack;
        items[row].record.max_stack = max;
        items[row].record.favorited = fav;
        items[row].sets = 0;
    }

    fn bank(rows: &[(usize, i32, i32, i32)]) -> Vec<ItemRecord> {
        let mut v = vec![ItemRecord::new_item(); 40];
        for &(i, t, s, m) in rows {
            v[i].type_ = t;
            v[i].stack = s;
            v[i].max_stack = m;
        }
        v
    }

    /// Drives entry 902 with `button` for `owner` (open container `chest`); returns (status, commands as
    /// (kind, ints[0], ints[1], ints[2])).
    fn drive(owner: i32, items: &mut [PlayerItemRow], button: i32, chest: i32, net_mode: i32) -> (i32, Vec<(u16, i32, i32, i32)>) {
        let args = OutWriter::done().int(button).int(0).int(0).build().unwrap();
        let mut record = PlayerRecord::default();
        record.who_am_i = owner;
        record.chest = chest;
        let input = PlayerWorldInput { net_mode, ..PlayerWorldInput::default() };
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_CHEST_BUTTON, args, record, PlayerFacts::default(), input, items);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            seen.push((c.kind, { c.ints }[0], { c.ints }[1], { c.ints }[2]));
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), items);
            status = s;
            state = n;
            c = next;
        }
        (status, seen)
    }

    fn call_kind() -> u16 {
        OutWriter::call(PLAYER_CALL_SLOT_FX).build().unwrap().kind
    }

    #[test]
    fn deposit_all_into_the_piggy_bank_merges_then_reports_the_coin_state() {
        let owner = 21;
        let mut items = item_table();
        set_row(&mut items, 10, 9, 20, 999, 0);
        test_set_bank(owner, 0, &bank(&[(0, 9, 5, 999)]));
        let (status, seen) = drive(owner, &mut items, 1, PIGGY, 0);
        assert_eq!(status, 0);
        assert_eq!(
            seen,
            vec![(call_kind(), PLAYER_CALL_SLOT_FX, SLOT_FX_TURN_TO_AIR, 10), (PLAYER_CMD_SOUND, 7, -1, -1), (call_kind(), PLAYER_CALL_SLOT_FX, SLOT_FX_COIN_STATE, 10)],
            "the emptied slot is turned to air (vanilla SetDefaults(0)), then the sound, then the coin state"
        );
        // The row is left to the host's TurnToAir (the test host runs no CALLs): the stack is 0 here.
        assert_eq!({ items[10].record.stack }, 0);
        assert_eq!(crate::chest_store::bank_row(owner, 0, 0).map(|(r, _)| { r.stack }), Some(25));
        test_clear_bank(owner, 0);
    }

    /// The bank's rows (piggy bank, row 0 to 39) as records.
    fn bank_rows(owner: i32) -> Vec<ItemRecord> {
        (0..40).map(|i| crate::chest_store::bank_row(owner, 0, i).map(|(r, _)| r).unwrap_or(ItemRecord::new_item())).collect()
    }

    /// (type, stack) of a record, by value (the record is packed).
    fn ts(r: ItemRecord) -> (i32, i32) {
        (r.type_, r.stack)
    }

    /// The coin value (copper units) of records: 1, 100, 10000 and 1000000 per copper, silver, gold and platinum stack item.
    fn coin_value(rows: &[ItemRecord]) -> i64 {
        rows.iter()
            .map(|r| {
                let s = r.stack as i64;
                match r.type_ {
                    71 => s,
                    72 => s * 100,
                    73 => s * 10_000,
                    74 => s * 1_000_000,
                    _ => 0,
                }
            })
            .sum()
    }

    /// The owner's rows 0..=58 and the piggy bank, as records (for the value of all coins).
    fn all_rows(owner: i32, items: &[PlayerItemRow]) -> Vec<ItemRecord> {
        let mut v: Vec<ItemRecord> = (0..59).map(|i| items[i].record).collect();
        v.extend(bank_rows(owner));
        v
    }

    #[test]
    fn deposit_all_moves_coins_into_the_bank_and_keeps_their_value() {
        let owner = 25;
        let mut items = item_table();
        ready_defaults();
        set_row(&mut items, 12, 71, 40, 100, 0);
        set_row(&mut items, 50, 72, 3, 100, 0);
        set_row(&mut items, 13, 73, 2, 100, 1);
        test_set_bank(owner, 0, &bank(&[(0, 71, 70, 100)]));
        let before: i64 = coin_value(&all_rows(owner, &items));
        let (status, _) = drive(owner, &mut items, 1, PIGGY, 0);
        assert_eq!(status, 0);
        assert_eq!(coin_value(&all_rows(owner, &items)), before, "MoveCoins and the deposit keep the coin value");
        assert_eq!({ items[13].record.stack }, 2, "a favourited coin stack is not moved");
        assert!(bank_rows(owner).iter().any(|r| r.type_ == 71 && r.stack > 0), "copper is in the bank");
        test_clear_bank(owner, 0);
    }

    #[test]
    fn deposit_all_caps_platinum_at_the_max_stack_per_slot() {
        // Platinum keeps the item default maxStack (CommonMaxStack 9999, vanilla Item.SetDefaults): the cap is 9999 per slot.
        let owner = 26;
        let mut items = item_table();
        ready_defaults();
        set_row(&mut items, 13, 74, 9999, 9999, 0);
        set_row(&mut items, 14, 74, 9999, 9999, 0);
        set_row(&mut items, 15, 74, 5, 9999, 0);
        test_set_bank(owner, 0, &bank(&[(0, 74, 9999, 9999)]));
        let before: i64 = coin_value(&all_rows(owner, &items));
        assert_eq!(drive(owner, &mut items, 1, PIGGY, 0).0, 0);
        assert_eq!(coin_value(&all_rows(owner, &items)), before, "the platinum is kept over the slots");
        assert!(all_rows(owner, &items).iter().all(|r| r.stack <= 9999), "no stack above 9999");
        assert_eq!({ bank_rows(owner)[0].stack }, 9999, "the bank's first row is full");
        test_clear_bank(owner, 0);
    }

    #[test]
    fn quick_stack_with_a_full_bank_of_copper_carries_to_silver_in_row_zero() {
        let owner = 27;
        let mut items = item_table();
        ready_defaults();
        test_set_bank(owner, 0, &bank(&(0..40).map(|i| (i, 71, 100, 100)).collect::<Vec<_>>()));
        let before: i64 = coin_value(&all_rows(owner, &items));
        let (status, seen) = drive(owner, &mut items, 2, PIGGY, 0);
        assert_eq!(status, 0);
        assert_eq!(coin_value(&all_rows(owner, &items)), before, "4000 copper is kept");
        let b = bank_rows(owner);
        assert_eq!(ts(b[0]), (72, 40), "row 0 gets the 40 silver");
        assert!(b[1..].iter().all(|r| r.stack == 0), "the other rows are empty");
        assert!(seen.iter().all(|s| s.0 != PLAYER_CMD_SOUND), "no coin came out of the inventory: MoveCoins plays no sound");
        test_clear_bank(owner, 0);
    }

    #[test]
    fn quick_stack_puts_a_leftover_coin_in_the_first_empty_bank_row_before_the_inventory() {
        // ChestUI.cs MoveCoins: the empty container rows (`list2`) take the leftover coins before the emptied inventory slots do.
        let owner = 28;
        let mut items = item_table();
        ready_defaults();
        set_row(&mut items, 12, 71, 40, 100, 0);
        test_set_bank(owner, 0, &bank(&[(0, 71, 70, 100)]));
        let before: i64 = coin_value(&all_rows(owner, &items));
        let (status, seen) = drive(owner, &mut items, 2, PIGGY, 0);
        assert_eq!(status, 0);
        assert_eq!(coin_value(&all_rows(owner, &items)), before);
        assert_eq!(ts(bank_rows(owner)[0]), (71, 10));
        assert_eq!(ts(bank_rows(owner)[1]), (72, 1), "the silver goes to the first empty bank row");
        assert_eq!({ items[12].record.stack }, 0, "the inventory slot stays empty");
        assert_eq!(seen, vec![(PLAYER_CMD_SOUND, 7, -1, -1)], "no coin came back into the inventory: the sound plays");
        test_clear_bank(owner, 0);
    }

    #[test]
    fn deposit_all_with_no_coin_in_the_bank_leaves_inventory_coins_to_the_loop() {
        let owner = 29;
        let mut items = item_table();
        ready_defaults();
        set_row(&mut items, 10, 71, 40, 100, 1);
        set_row(&mut items, 11, 72, 2, 100, 0);
        test_set_bank(owner, 0, &bank(&[]));
        let before: i64 = coin_value(&all_rows(owner, &items));
        assert_eq!(drive(owner, &mut items, 1, PIGGY, 0).0, 0);
        assert_eq!(coin_value(&all_rows(owner, &items)), before);
        assert_eq!(ts(bank_rows(owner)[0]), (72, 2), "the silver is deposited into the first empty row");
        assert_eq!({ items[10].record.stack }, 40, "the favourited copper stays");
        test_clear_bank(owner, 0);
    }

    #[test]
    fn deposit_all_plays_the_move_coins_sound_when_no_coin_comes_back() {
        let owner = 30;
        let mut items = item_table();
        ready_defaults();
        set_row(&mut items, 12, 71, 3, 100, 0);
        test_set_bank(owner, 0, &bank(&[(0, 71, 5, 100)]));
        let (status, seen) = drive(owner, &mut items, 1, PIGGY, 0);
        assert_eq!(status, 0);
        assert_eq!(seen, vec![(PLAYER_CMD_SOUND, 7, -1, -1)], "MoveCoins' sound comes first; the emptied slot adds no command");
        assert_eq!(ts(bank_rows(owner)[0]), (71, 8));
        assert_eq!({ items[12].record.stack }, 0);
        test_clear_bank(owner, 0);
    }

    #[test]
    fn deposit_all_declines_net_mode_one_and_nothing_open() {
        let owner = 22;
        let mut items = item_table();
        set_row(&mut items, 10, 9, 20, 999, 0);
        test_set_bank(owner, 0, &bank(&[(0, 9, 5, 999)]));
        assert_eq!(drive(owner, &mut items, 1, PIGGY, 1).0, PLAYER_ERR_DECLINED, "netMode 1");
        assert_eq!(drive(owner, &mut items, 2, PIGGY, 1).0, PLAYER_ERR_DECLINED, "netMode 1 quick stack");
        assert_eq!(drive(owner, &mut items, 1, -1, 0).0, PLAYER_ERR_DECLINED, "nothing open");
        test_clear_bank(owner, 0);
    }

    #[test]
    fn quick_stack_merges_into_a_partial_row_and_skips_favourites() {
        let owner = 23;
        let mut items = item_table();
        set_row(&mut items, 12, 9, 3, 999, 0);
        set_row(&mut items, 13, 9, 4, 999, 1);
        test_set_bank(owner, 0, &bank(&[(0, 9, 10, 999)]));
        let (status, seen) = drive(owner, &mut items, 2, PIGGY, 0);
        assert_eq!(status, 0);
        assert_eq!(seen, vec![(call_kind(), PLAYER_CALL_SLOT_FX, SLOT_FX_TURN_TO_AIR, 12), (PLAYER_CMD_SOUND, 7, -1, -1)]);
        assert_eq!(crate::chest_store::bank_row(owner, 0, 0).map(|(r, _)| { r.stack }), Some(13));
        assert_eq!({ items[12].record.stack }, 0, "emptied; the host's TurnToAir makes it air");
        assert_eq!({ items[13].record.stack }, 4, "favourite stays");
        test_clear_bank(owner, 0);
    }

    #[test]
    fn quick_stack_fills_an_empty_row_with_the_first_whole_stack() {
        let owner = 24;
        let mut items = item_table();
        set_row(&mut items, 12, 9, 3, 999, 0);
        test_set_bank(owner, 0, &bank(&[(0, 9, 999, 999)]));
        let (status, seen) = drive(owner, &mut items, 2, PIGGY, 0);
        assert_eq!(status, 0);
        assert_eq!(seen, vec![(PLAYER_CMD_SOUND, 7, -1, -1)], "phase 1 has no room; phase 2 moves the slot as a whole");
        let (row, _) = crate::chest_store::bank_row(owner, 0, 1).expect("row 1");
        assert_eq!(({ row.type_ }, { row.stack }), (9, 3));
        assert_eq!({ items[12].record.type_ }, 0);
        test_clear_bank(owner, 0);
    }
}

#[cfg(test)]
mod chest_loot_restock_tests {
    use super::*;
    use crate::chest_store::{test_clear_bank, test_set_bank};
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    const PIGGY: i32 = -2;

    fn set_row(items: &mut [PlayerItemRow], row: usize, t: i32, stack: i32, max: i32, fav: u8) {
        items[row].record.type_ = t;
        items[row].record.stack = stack;
        items[row].record.max_stack = max;
        items[row].record.favorited = fav;
        items[row].sets = 0;
    }

    fn table() -> Vec<PlayerItemRow> {
        let mut items = item_table();
        items[59].present = 1;
        items[59].record = ItemRecord::new_item();
        items
    }

    fn bank(rows: &[(usize, i32, i32, i32)]) -> Vec<ItemRecord> {
        let mut v = vec![ItemRecord::new_item(); 40];
        for &(i, t, s, m) in rows {
            v[i].type_ = t;
            v[i].stack = s;
            v[i].max_stack = m;
        }
        v
    }

    fn drive(owner: i32, items: &mut [PlayerItemRow], button: i32, chest: i32, net_mode: i32) -> (i32, Vec<(u16, i32, i32, i32)>) {
        let args = OutWriter::done().int(button).int(0).int(0).build().unwrap();
        let mut record = PlayerRecord::default();
        record.who_am_i = owner;
        record.chest = chest;
        let input = PlayerWorldInput { net_mode, my_player: owner, ..PlayerWorldInput::default() };
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_CHEST_BUTTON, args, record, PlayerFacts::default(), input, items);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            seen.push((c.kind, { c.ints }[0], { c.ints }[1], { c.ints }[2]));
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), items);
            status = s;
            state = n;
            c = next;
        }
        (status, seen)
    }

    #[test]
    fn loot_all_moves_a_row_to_the_inventory_and_ends_with_the_coin_state() {
        let owner = 31;
        let mut items = table();
        test_set_bank(owner, 0, &bank(&[(0, 9, 5, 999)]));
        let (status, seen) = drive(owner, &mut items, CHEST_BUTTON_LOOT_ALL, PIGGY, 0);
        test_clear_bank(owner, 0);
        // Declined is acceptable only when the test host lacks a native lookup; report which.
        assert_eq!(status, 0, "status {status}");
        let last = seen.last().copied().expect("effects");
        assert_eq!(last, (OutWriter::call(PLAYER_CALL_SLOT_FX).build().unwrap().kind, PLAYER_CALL_SLOT_FX, SLOT_FX_COIN_STATE, 0));
        assert!(seen.iter().any(|c| c.1 == PLAYER_CALL_PICKUP_SOUND || c.0 == PLAYER_CMD_SOUND || c.1 == PLAYER_CALL_PICKUP_POPUP));
        let total: i32 = (0..50).map(|r| if { items[r].record.type_ } == 9 { { items[r].record.stack } } else { 0 }).sum();
        assert_eq!(total, 5);
    }

    #[test]
    fn loot_all_declines_net_mode_one_and_nothing_open() {
        let owner = 32;
        let mut items = table();
        test_set_bank(owner, 0, &bank(&[(0, 9, 5, 999)]));
        assert_eq!(drive(owner, &mut items, CHEST_BUTTON_LOOT_ALL, PIGGY, 1).0, PLAYER_ERR_DECLINED);
        assert_eq!(drive(owner, &mut items, CHEST_BUTTON_LOOT_ALL, -1, 0).0, PLAYER_ERR_DECLINED);
        assert_eq!(drive(owner, &mut items, CHEST_BUTTON_RESTOCK, PIGGY, 1).0, PLAYER_ERR_DECLINED);
        assert_eq!(drive(owner, &mut items, CHEST_BUTTON_RESTOCK, -1, 0).0, PLAYER_ERR_DECLINED);
        test_clear_bank(owner, 0);
    }

    #[test]
    fn restock_tops_up_a_partial_stack_from_the_container_and_plays_the_sound_once() {
        let owner = 33;
        let mut items = table();
        set_row(&mut items, 12, 9, 3, 999, 0);
        test_set_bank(owner, 0, &bank(&[(0, 9, 10, 999), (1, 9, 4, 999)]));
        let (status, seen) = drive(owner, &mut items, CHEST_BUTTON_RESTOCK, PIGGY, 0);
        assert_eq!(status, 0);
        assert_eq!(seen, vec![(PLAYER_CMD_SOUND, 7, -1, -1)]);
        assert_eq!({ items[12].record.stack }, 17);
        assert_eq!(crate::chest_store::bank_row(owner, 0, 0).map(|(r, _)| ({ r.type_ }, { r.stack })), Some((0, 0)));
        assert_eq!(crate::chest_store::bank_row(owner, 0, 1).map(|(r, _)| ({ r.type_ }, { r.stack })), Some((0, 0)));
        test_clear_bank(owner, 0);
    }

    #[test]
    fn restock_with_nothing_to_move_is_silent() {
        let owner = 34;
        let mut items = table();
        set_row(&mut items, 12, 9, 3, 999, 0);
        test_set_bank(owner, 0, &bank(&[(0, 10, 10, 999)]));
        let (status, seen) = drive(owner, &mut items, CHEST_BUTTON_RESTOCK, PIGGY, 0);
        assert_eq!((status, seen.len()), (0, 0));
        assert_eq!({ items[12].record.stack }, 3);
        test_clear_bank(owner, 0);
    }

    #[test]
    fn restock_swaps_ammo_into_an_empty_ammo_slot_only_when_it_fits() {
        let owner = 35;
        let mut items = table();
        // The inventory has an arrow stack (type 40) somewhere, so arrows in the container are restocked; row 54 is an empty ammo slot.
        set_row(&mut items, 12, 40, 999, 999, 0);
        let mut b = bank(&[(0, 40, 50, 999)]);
        b[0].ammo = 40;
        test_set_bank(owner, 0, &b);
        let (status, seen) = drive(owner, &mut items, CHEST_BUTTON_RESTOCK, PIGGY, 0);
        assert_eq!(status, 0);
        // Row 12 is full (list holds only partial stacks), so the arrows go to the first empty slot that fits: the ammo slot 57.
        assert_eq!(seen, vec![(PLAYER_CMD_SOUND, 7, -1, -1)]);
        assert_eq!({ items[57].record.type_ }, 40);
        assert_eq!({ items[57].record.stack }, 50);
        test_clear_bank(owner, 0);
    }
}

#[cfg(test)]
mod chest_sort_glow_tests {
    use super::*;
    use crate::chest_store::test_set_bank;
    use crate::item_sorting_tables::{test_set_names, TEST_NAMES_LOCK};
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn ready() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
    }

    fn bank(rows: &[(usize, i32, i32, i32)]) -> Vec<ItemRecord> {
        let mut v = vec![ItemRecord::new_item(); 40];
        for &(i, t, s, m) in rows {
            v[i].type_ = t;
            v[i].stack = s;
            v[i].max_stack = m;
        }
        v
    }

    /// One command seen by the test: its kind, the 866 op, i2, i3, the float, and the container rows at the moment it was emitted.
    struct Step {
        kind: u16,
        call: i32,
        op: i32,
        slot: i32,
        chest: i32,
        value: f32,
        store: Vec<ItemRecord>,
    }

    /// Drives entry 902, button 4 (Sort), on the piggy bank (-2) of `owner`, and records every command with the store at that point.
    fn drive_sort(owner: i32) -> (i32, Vec<Step>) {
        let mut items = item_table();
        let args = OutWriter::done().int(CHEST_BUTTON_SORT).int(0).int(0).build().unwrap();
        let mut record = PlayerRecord::default();
        record.who_am_i = owner;
        record.chest = -2;
        let key = crate::sim::snapshot::container_key(owner as u8, -2).unwrap();
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_CHEST_BUTTON, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let mut steps = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            let (ints, floats) = ({ c.ints }, { c.floats });
            steps.push(Step { kind: c.kind, call: ints[0], op: ints[1], slot: ints[2], chest: ints[3], value: floats[0], store: container_rows(key).unwrap() });
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), &mut items);
            status = s;
            state = n;
            c = next;
        }
        (status, steps)
    }

    #[test]
    fn glow_calls_carry_the_plan_slots_and_values_in_order_and_the_rows_are_written_last() {
        let _g = TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ready();
        let owner = 44;
        let names = vec![String::new(); crate::item::defaults_table::VANILLA_ITEM_COUNT as usize + 48];
        test_set_names(Some(names));
        // Four single items of different types: a non-trivial order, so the sort changes the rows.
        // Real items: the native defaults record of each type with its stack (a bare row would disagree with its white list).
        let defaults = crate::item_sorting_tables::sort_tables(false).expect("tables");
        let mut input = vec![ItemRecord::new_item(); 40];
        for (i, t) in [5, 1, 3, 2].into_iter().enumerate() {
            input[i] = defaults.records[(t + 48) as usize];
            input[i].stack = 1;
        }
        test_set_bank(owner, 0, &input);
        let key = crate::sim::snapshot::container_key(owner as u8, -2).unwrap();
        // The expected plan, from the same unchanged store.
        let mut pre = PlayerState::default();
        pre.record.who_am_i = owner;
        pre.record.chest = -2;
        let (rows_before, out) = native_sort_plan(&pre).expect("the native sort completes with glow only");
        assert_eq!(rows_before, input, "the store holds the input before the sort");
        assert_ne!(out.rows, input, "the sort changes the rows, so the write is observable");
        assert!(!out.effects.glow.is_empty());

        let _sim = crate::sim::SIM_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::sim::with_sim(|s| s.begin_tick(3));
        let (status, steps) = drive_sort(owner);
        assert_eq!(status, 0);
        assert_eq!(steps.len(), out.effects.glow.len(), "one CALL per glow, nothing else");
        for (step, g) in steps.iter().zip(out.effects.glow.iter()) {
            assert_eq!(step.kind, PLAYER_CMD_CALL);
            assert_eq!(step.call, PLAYER_CALL_SLOT_FX, "CALL 866");
            assert_eq!(step.op, SLOT_FX_SET_GLOW, "the op number");
            assert_eq!(step.slot, g.slot as i32, "i2 is the slot");
            assert_eq!(step.chest, g.chest as i32, "i3 is the chest flag");
            assert_eq!(step.value.to_bits(), g.value.to_bits(), "the glow value, bit for bit");
            assert_eq!(step.store, input, "no row is written while glows are still to play");
        }
        // Plan 70 8d5e (decision 69): each CALL has its glow effect in the client section, in the same order, with the same operands.
        assert_glow_rows_match(owner, &out.effects.glow);
        let after = container_rows(key).unwrap();
        assert_eq!(after, out.rows, "the sorted rows are written after the last glow");
        test_set_names(None);
    }

    /// The client-effect section of the global sim, read after a sort on `owner`: one glow row per glow, in order, with the
    /// slot and chest flag in ints[0..2] and the value in floats[0] (bit for bit). The caller holds `SIM_TEST_LOCK`.
    pub(super) fn assert_glow_rows_match(owner: i32, glows: &[crate::item_sorting_layers::GlowEffect]) {
        let rows: Vec<crate::sim::effect::Effect> = crate::sim::with_sim(|s| s.client_fx.iter().copied().filter(|e| { e.kind } == PLAYER_FX_SET_GLOW).collect());
        assert_eq!(rows.len(), glows.len(), "one client glow row per glow");
        for (row, g) in rows.iter().zip(glows.iter()) {
            assert_eq!(row.source, crate::sim::effect::FX_PLAYER);
            let (entity, ints, floats) = ({ row.entity }, { row.ints }, { row.floats });
            assert_eq!(entity, owner, "the owner is the entity");
            assert_eq!((ints[0], ints[1]), (g.slot as i32, g.chest as i32), "ints: slot, chest flag");
            assert_eq!(floats[0].to_bits(), g.value.to_bits(), "floats[0] is the glow value, bit for bit");
            assert!(ints[2..].iter().all(|v| *v == 0) && floats[1..].iter().all(|v| *v == 0.0), "the other operands are 0");
        }
    }
}

#[cfg(test)]
mod inv_sort_tests {
    use super::*;
    use crate::item_sorting::NativeSortLookups;
    use crate::item_sorting_layers::{sort_inventory, GlowEffect, SortOutput, SortTables};
    use crate::item_sorting_tables::{names, sort_set_defaults, sort_tables, test_set_names, TEST_NAMES_LOCK};
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn ready() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
        test_set_names(Some(vec![String::new(); crate::item::defaults_table::VANILLA_ITEM_COUNT as usize + 48]));
    }

    /// A real row of type `t` with `stack` (the defaults record, as the sort tables build it).
    fn row(t: i32, stack: i32) -> ItemRecord {
        let defaults = sort_tables(false).expect("tables");
        let mut r = defaults.records[(t + 48) as usize];
        r.stack = stack;
        r
    }

    /// The 59 inventory rows of a fixture, in the item table layout (rows 0..58 set, the rest air).
    fn fixture(cells: &[(usize, ItemRecord)]) -> Vec<ItemRecord> {
        let mut v = vec![ItemRecord::new_item(); 59];
        for (i, r) in cells {
            v[*i] = *r;
        }
        v
    }

    fn table_with(rows: &[ItemRecord]) -> Vec<PlayerItemRow> {
        let mut items = item_table();
        for (i, r) in rows.iter().enumerate() {
            items[i].record = *r;
            items[i].present = 1;
            items[i].sets = 0;
        }
        items
    }

    /// `PlayerRecord` as the sim gives it: no open container, void bag enabled check off (`disableVoidBag` -1).
    fn record() -> PlayerRecord {
        let mut r = PlayerRecord::default();
        r.chest = -1;
        r.disable_void_bag = -1;
        r
    }

    /// The vanilla result on the same rows (the same tables, names and lookups the native plan reads).
    fn expected(rows: &[ItemRecord], has905: bool) -> SortOutput {
        let tables = sort_tables(false).expect("tables");
        let names = names().expect("names");
        let lk = NativeSortLookups { item_count: crate::item::registry::item_count().expect("count") };
        let t = SortTables { records: &tables.records, names: &names, white: &tables.white, lk: &lk };
        let r = PlayerRecord::default();
        let damage = [r.melee_damage, r.ranged_damage, r.magic_damage, r.minion_damage];
        let sd = |x: &mut ItemRecord, ty: i32| {
            sort_set_defaults(false, x, ty).expect("defaults");
        };
        sort_inventory(rows, &t, damage, -1, false, has905, &sd).expect("sort")
    }

    /// Drives entry 903 with `flags` and returns (status, commands as (kind, ints, float)).
    fn drive(items: &mut [PlayerItemRow], flags: i32, rec: PlayerRecord, net_mode: i32) -> (i32, Vec<(u16, [i32; 4], f32)>) {
        let args = OutWriter::done().int(flags).int(0).int(0).build().unwrap();
        let input = PlayerWorldInput { net_mode, ..PlayerWorldInput::default() };
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_INV_SORT, args, rec, PlayerFacts::default(), input, items);
        let mut seen = Vec::new();
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            let i = { c.ints };
            seen.push((c.kind, [i[0], i[1], i[2], i[3]], { c.floats }[0]));
            let (s, n, next) = resume_items(&state, PlayerHostResult::default(), items);
            status = s;
            state = n;
            c = next;
        }
        if status == 0 {
            seen.push((PLAYER_CMD_DONE, [0; 4], 0.0));
        }
        (status, seen)
    }

    fn is_sound12(c: &(u16, [i32; 4], f32)) -> bool {
        c.0 == PLAYER_CMD_SOUND && c.1[0] == 12
    }

    /// Checks the sort's commands: one glow CALL (866, op 10) per expected glow, in order, then sound 12, then DONE.
    fn check_glows_then_sound(seen: &[(u16, [i32; 4], f32)], glows: &[GlowEffect]) {
        assert_eq!(seen.len(), glows.len() + 2, "glows, sound, done: {seen:?}");
        for (c, g) in seen.iter().zip(glows.iter()) {
            assert_eq!(c.0, PLAYER_CMD_CALL);
            assert_eq!(c.1[0], PLAYER_CALL_SLOT_FX);
            assert_eq!(c.1[1], SLOT_FX_SET_GLOW, "op 10");
            assert_eq!(c.1[2], g.slot as i32, "i2 is the slot");
            assert_eq!(c.1[3], g.chest as i32, "i3 is the chest flag (false for the inventory sort)");
            assert_eq!(c.2.to_bits(), g.value.to_bits(), "the glow value bit for bit");
        }
        assert!(is_sound12(&seen[glows.len()]), "sound 12 after the glows");
        assert_eq!(seen[glows.len() + 1].0, PLAYER_CMD_DONE);
    }

    fn fixture_favourites() -> Vec<ItemRecord> {
        let mut fav = row(1, 1);
        fav.favorited = 1;
        let mut fav2 = row(1, 1);
        fav2.favorited = 1;
        fixture(&[(0, row(3, 1)), (10, row(5, 1)), (11, fav), (12, row(3, 1)), (30, fav2)])
    }

    fn fixture_coin_in_grid() -> Vec<ItemRecord> {
        fixture(&[(0, row(3, 1)), (10, row(5, 1)), (11, row(71, 5)), (12, row(3, 1)), (13, row(74, 1))])
    }

    fn fixture_full_ammo() -> Vec<ItemRecord> {
        fixture(&[(10, row(40, 20)), (11, row(5, 1)), (54, row(40, 30)), (55, row(14, 40)), (56, row(40, 10)), (57, row(14, 5))])
    }

    /// Plan 70 8d5e (decision 69): the inventory sort's glows are client glow rows too, beside their CALLs (the `inv_sort_step` site).
    #[test]
    fn inventory_sort_glows_are_also_client_glow_rows() {
        let _g = TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ready();
        let _sim = crate::sim::SIM_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let rows = fixture_full_ammo();
        let rec = record();
        let owner = rec.who_am_i;
        let want = expected(&rows, false);
        assert!(!want.effects.glow.is_empty(), "the fixture glows");
        crate::sim::with_sim(|s| s.begin_tick(5));
        let mut items = table_with(&rows);
        let (status, _seen) = drive(&mut items, 0, rec, 0);
        assert_eq!(status, 0);
        super::chest_sort_glow_tests::assert_glow_rows_match(owner, &want.effects.glow);
    }

    #[test]
    fn native_sort_equals_sort_inventory_on_fixtures() {
        let _g = TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ready();
        let mut changed = 0;
        for rows in [fixture_favourites(), fixture_coin_in_grid(), fixture_full_ammo()] {
            let mut items = table_with(&rows);
            let (status, seen) = drive(&mut items, 0, record(), 0);
            assert_eq!(status, 0, "the native route completes");
            let want = expected(&rows, false);
            if want.rows != rows {
                changed += 1;
            }
            check_glows_then_sound(&seen, &want.effects.glow);
            for r in 0..59 {
                assert_eq!(items[r].record, want.rows[r], "row {r} equals sort_inventory's");
            }
        }
        assert!(changed >= 2, "the sort changes the fixtures (non-vacuous)");
        test_set_names(None);
    }

    #[test]
    fn locked_inventory_changes_nothing() {
        let _g = TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ready();
        let rows = fixture_favourites();
        // (a) the pending inventory actions (the flag from the command).
        let mut items = table_with(&rows);
        let (status, seen) = drive(&mut items, SLOT_FLAG_PENDING_ACTIONS, record(), 0);
        assert_eq!(status, 0);
        assert_eq!(seen.len(), 1, "done only, no sound 12 (Main.cs 42760 gates the click): {seen:?}");
        assert_eq!(seen[0].0, PLAYER_CMD_DONE);
        for r in 0..59 {
            assert_eq!(items[r].record, rows[r], "no row changes (pending)");
        }
        // (b) IsStackingItems: a set chest-stack bit over a non-empty row.
        let mut rec = record();
        rec.set_inventory_chest_stack_bit(10, true);
        let mut items = table_with(&rows);
        let (status, seen) = drive(&mut items, 0, rec, 0);
        assert_eq!(status, 0);
        assert_eq!(seen.len(), 2, "locked by the stack bit: {seen:?}");
        assert!(is_sound12(&seen[0]), "the stack-bit lock still plays sound 12");
        for r in 0..59 {
            assert_eq!(items[r].record, rows[r], "no row changes (stack bit)");
        }
        // (c) a set bit over an empty row is cleared (vanilla's write) and the sort runs.
        let mut rec = record();
        rec.set_inventory_chest_stack_bit(40, true);
        let mut items = table_with(&rows);
        let (status, seen) = drive(&mut items, 0, rec, 0);
        assert_eq!(status, 0);
        assert!(seen.len() > 2, "not locked, the sort glows");
        test_set_names(None);
    }

    #[test]
    fn item_905_in_the_inventory_skips_the_coin_sort() {
        let _g = TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ready();
        let mut rows = fixture_coin_in_grid();
        rows[20] = row(905, 1);
        let without = expected(&rows, false);
        let with = expected(&rows, true);
        assert_ne!(with.rows, without.rows, "HasItem(905) changes the result (non-vacuous)");
        let mut items = table_with(&rows);
        let (status, seen) = drive(&mut items, 0, record(), 0);
        assert_eq!(status, 0);
        check_glows_then_sound(&seen, &with.effects.glow);
        for r in 0..59 {
            assert_eq!(items[r].record, with.rows[r], "row {r} equals the has-905 result");
        }
        test_set_names(None);
    }

    #[test]
    fn decline_paths_yield_the_host_call_then_sound() {
        let _g = TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ready();
        let rows = fixture_favourites();
        // (a) names missing: no table, the host runs the sort.
        test_set_names(None);
        let mut items = table_with(&rows);
        let (status, seen) = drive(&mut items, 0, record(), 0);
        assert_eq!(status, 0);
        assert_eq!(seen.len(), 3, "CALL, sound, done: {seen:?}");
        assert_eq!((seen[0].0, seen[0].1[0], seen[0].1[1]), (PLAYER_CMD_CALL, PLAYER_CALL_SLOT_FX, SLOT_FX_SORT_INVENTORY));
        assert_eq!(SLOT_FX_SORT_INVENTORY, 11);
        assert!(is_sound12(&seen[1]));
        for r in 0..59 {
            assert_eq!(items[r].record, rows[r], "no native write on decline");
        }
        // (b) netMode 1 with the names present.
        ready();
        let mut items = table_with(&rows);
        let (status, seen) = drive(&mut items, 0, record(), 1);
        assert_eq!(status, 0);
        assert_eq!((seen[0].0, seen[0].1[1]), (PLAYER_CMD_CALL, SLOT_FX_SORT_INVENTORY), "netMode 1 declines");
        test_set_names(None);
    }

    #[test]
    fn overflow_spawn_declines_to_the_host_call() {
        let _g = TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ready();
        // Slots 0..=53 full of non-coins; two copper stacks in slots 54 and 55 (coin rows outside the placement slots 0..=53).
        // 100 copper is one silver: SortCoins has two coin rows for one stack (no early return) and no free placement slot, so
        // the silver is given back as overflow when the tries run out.
        let mut cells: Vec<(usize, ItemRecord)> = (0..54).map(|i| (i, row(3, 1))).collect();
        cells.push((54, row(71, 50)));
        cells.push((55, row(71, 50)));
        let rows = fixture(&cells);
        assert!(!expected(&rows, false).effects.overflow_spawns.is_empty(), "the fixture overflows (non-vacuous)");
        let mut items = table_with(&rows);
        let (status, seen) = drive(&mut items, 0, record(), 0);
        assert_eq!(status, 0);
        assert_eq!((seen[0].0, seen[0].1[1]), (PLAYER_CMD_CALL, SLOT_FX_SORT_INVENTORY), "the spawn goes to the host");
        test_set_names(None);
    }

    #[test]
    fn malformed_args_decline_before_any_write() {
        let _g = TEST_NAMES_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ready();
        let rows = fixture_favourites();
        // A flag other than the pending bit (the mouse-right bit).
        let mut items = table_with(&rows);
        let (status, seen) = drive(&mut items, SLOT_FLAG_MOUSE_RIGHT, record(), 0);
        assert_eq!(status, PLAYER_ERR_DECLINED);
        assert!(seen.is_empty(), "no command before the decline");
        for r in 0..59 {
            assert_eq!(items[r].record, rows[r]);
        }
        test_set_names(None);
    }

    #[test]
    fn kind_9_and_entry_903_are_wired() {
        assert_eq!(PLAYER_LOCAL_CMD_INV_SORT, 9);
        assert_eq!(PLAYER_ENTRY_INV_SORT, 903);
        assert!(admits(PLAYER_ENTRY_INV_SORT));
        assert!(player_admitted(PLAYER_ENTRY_INV_SORT));
        assert!(!player_admitted(PLAYER_ENTRY_CLAIM_BANNER + 1), "904 is the shop buy (kind J), 905 the craft (kind K), 906 the reforge (kind L), 907 the respawn skip (kind M), 908 the NPC talk (kind N), 909 the elder slime (kind O), 910 and 911 the hair (kinds P and Q), 912 the dresser (kind R), 913 the pylon (kind 19), 914 the emote (kind 20), 915 the set power (kind 21), 916 the sacrifice (kind 22), 917 the clear (kind 23), 918 the hotbar (kind 24), 919 the claim (kind 25), 920 is not wired");
        assert_eq!(player_item_rows(PLAYER_ENTRY_INV_SORT), PLAYER_ITEM_ROWS_ABI33);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_INV_SORT, reserved: 0, ints: [SLOT_FLAG_PENDING_ACTIONS, 0, 0] };
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_INV_SORT));
        let a = inv_sort_entry_args(&cmd);
        assert_eq!({ a.ints }[0], SLOT_FLAG_PENDING_ACTIONS);
    }
}

#[cfg(test)]
mod shop_buy_tests {
    use super::*;
    use crate::player::tests::{item_table, run_item_entry};
    use std::sync::Mutex;

    /// The shop rows are one global store: these tests take the lock while they set it.
    static SHOP_LOCK: Mutex<()> = Mutex::new(());

    /// A real-looking item of `t` with `stack` and `value` (no tables needed).
    fn item(t: i32, stack: i32, value: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = stack;
        r.max_stack = 99;
        r.value = value;
        r
    }

    fn coin(t: i32, stack: i32) -> ItemRecord {
        item(t, stack, 0)
    }

    /// A shop click the shop accepts: open shop, a right click (no carried-item rule), coins to spare, the row of 100.
    fn base() -> ShopBuyFacts {
        ShopBuyFacts {
            npc_shop: 2,
            chest: -1,
            shop_row: Some(item(5, 1, 100)),
            custom_price: None,
            carried: ItemRecord::new_item(),
            stack_split: 0,
            super_fast_stack: 0,
            cursor_override_two: false,
            stack_delay: 0,
            button: 1,
            pending: false,
            shift_held: false,
            item_animation: false,
            discount: false,
            coins: 1_000_000,
        }
    }

    #[test]
    fn kind_10_and_entry_904_are_wired() {
        assert_eq!(PLAYER_LOCAL_CMD_SHOP_BUY, 10);
        assert_eq!(PLAYER_ENTRY_SHOP_BUY, 904);
        assert!(admits(PLAYER_ENTRY_SHOP_BUY));
        assert!(player_admitted(PLAYER_ENTRY_SHOP_BUY));
        assert!(player_admitted(PLAYER_ENTRY_RESPAWN_SKIP) && player_admitted(PLAYER_ENTRY_NPC_TALK) && player_admitted(PLAYER_ENTRY_ELDER_SLIME_FREE) && !player_admitted(PLAYER_ENTRY_CLAIM_BANNER + 1), "907 to 919 are wired, 920 is not");
        assert_eq!(player_item_rows(PLAYER_ENTRY_SHOP_BUY), PLAYER_ITEM_ROWS_ABI33);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SHOP_BUY, reserved: 0, ints: [3, 1, 0x1_0005] };
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_SHOP_BUY));
        let a = shop_buy_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [3, 1, 0x1_0005]);
    }

    #[test]
    fn no_shop_or_an_open_chest_is_refused() {
        let mut f = base();
        f.npc_shop = 0;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoShop);
        let mut f = base();
        f.chest = 3;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoShop);
        let mut f = base();
        f.chest = -2;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoShop, "a bank open is a chest open (chest < -1 is not -1)");
    }

    #[test]
    fn a_slot_past_the_rows_or_a_bad_button_is_malformed() {
        let mut f = base();
        f.shop_row = None;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Malformed);
        let mut f = base();
        f.button = 2;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Malformed);
    }

    #[test]
    fn an_empty_shop_slot_does_nothing() {
        let mut f = base();
        f.shop_row = Some(ItemRecord::new_item());
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoEffect);
    }

    #[test]
    fn stack_split_above_one_and_cursor_override_do_nothing() {
        let mut f = base();
        f.stack_split = 2;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoEffect);
        let mut f = base();
        f.cursor_override_two = true;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoEffect);
    }

    #[test]
    fn the_left_click_declines_because_it_is_not_native() {
        // PickItemMovementAction result 3 and OverrideLeftClick are not ported: every left click declines, whatever the carried item.
        let mut f = base();
        f.button = 0;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::LeftNotNative);
        f.carried = item(5, 1, 0);
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::LeftNotNative);
    }

    #[test]
    fn a_full_carried_stack_takes_nothing_on_the_right() {
        let mut f = base();
        f.carried = item(5, 99, 0);
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoEffect, "a full carried stack takes nothing on the right");
    }

    #[test]
    fn pending_actions_and_the_item_animation_are_the_right_click_returns() {
        // Pending: RightClick returns before the clear, so no effect at all.
        let mut f = base();
        f.pending = true;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Pending);
        // The item animation: the clear happens, then RightClick returns: nothing is bought.
        let mut f = base();
        f.item_animation = true;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoEffect);
    }

    #[test]
    fn a_prefixed_row_is_declined_and_the_shift_and_delay_facts_do_not_change_the_verdict() {
        let mut f = base();
        f.shop_row = Some(ItemRecord { prefix: 3, ..item(5, 1, 100) });
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Unsupported);
        let mut f = base();
        f.shift_held = true;
        f.stack_delay = 9;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Buyable { price: 100 }, "shift and the delay only size the loop");
    }

    #[test]
    fn a_carried_item_that_cannot_stack_refuses_the_buy() {
        let mut f = base();
        f.carried = item(9, 1, 0);
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoEffect, "a different type on the right click");
        // Same type, different prefix: CanStack is false.
        let mut f = base();
        f.carried = item(5, 1, 0);
        f.carried.prefix = 3;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::NoEffect);
    }

    #[test]
    fn a_custom_currency_item_is_refused() {
        let mut f = base();
        f.shop_row = Some(ItemRecord { shop_special_currency: 2, ..item(5, 1, 100) });
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::CustomCurrency);
    }

    #[test]
    fn the_price_is_the_store_value_and_the_buy_needs_it() {
        let mut f = base();
        f.coins = 99;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::CannotAfford { price: 100, coins: 99 });
        f.coins = 100;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Buyable { price: 100 }, "exactly enough buys");
    }

    #[test]
    fn a_custom_shop_price_replaces_the_value_as_get_store_value_does() {
        // Plan 70 8d5d (decision 68): `GetStoreValue` is `shopCustomPrice ?? value`, so a custom price of 7 on a row of 100 costs 7.
        let mut f = base();
        f.custom_price = Some(7);
        f.coins = 6;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::CannotAfford { price: 7, coins: 6 });
        f.coins = 7;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Buyable { price: 7 });
        // A custom price of 0 is still set (not the value): it buys for nothing, as vanilla's `HasValue` test does.
        f.custom_price = Some(0);
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Buyable { price: 0 });
    }

    #[test]
    fn the_discount_applies_to_a_repeat_item_only() {
        let mut f = base();
        f.discount = true;
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Buyable { price: 80 }, "0.8 of 100");
        // A buy-once item: 500 / 5 = 100, no discount, the same with the discount flag.
        let mut f = base();
        f.discount = true;
        f.shop_row = Some(ItemRecord { buy_once: 1, ..item(5, 1, 500) });
        assert_eq!(shop_buy_verdict(&f), ShopBuyVerdict::Buyable { price: 100 });
    }

    #[test]
    fn coins_come_from_inventory_0_to_53_and_the_four_banks() {
        let mut inv = vec![ItemRecord::new_item(); 59];
        inv[54] = coin(71, 5); // copper in a coin slot: ignored (Utils.CoinsCount ignores 54..58)
        inv[58] = coin(73, 2); // gold in a coin slot: ignored
        inv[10] = coin(74, 9); // platinum in a plain slot: counted
        let banks = vec![
            vec![coin(74, 1)],        // piggy: one platinum
            vec![ItemRecord::new_item()],
            vec![coin(72, 3)],        // forge: three silver
            vec![coin(71, 7)],        // void vault: seven copper
        ];
        assert_eq!(shop_buy_coins(&inv, &banks), 9_000_000 + 1_000_000 + 300 + 7);
        assert_eq!(shop_buy_coins(&inv, &[]), 9_000_000);
    }

    /// Drives entry 904 with `args` (`[slot, button, word]`) and returns the status.
    fn drive(args: [i32; 3], shop: &[ItemRecord], carried: ItemRecord, coins: ItemRecord) -> i32 {
        let mut rows = vec![ItemRecord::new_item(); 59];
        rows[54] = coins;
        let mut items = item_table();
        for (i, r) in rows.iter().enumerate() {
            items[i].record = *r;
            items[i].present = 1;
            items[i].sets = 0;
        }
        items[PLAYER_ITEM_ROW_LOOSE_0 as usize].record = carried;
        items[PLAYER_ITEM_ROW_LOOSE_0 as usize].present = 1;
        crate::chest_store::set_shop_rows(shop);
        let a = OutWriter::done().int(args[0]).int(args[1]).int(args[2]).build().unwrap();
        let rec = PlayerRecord { chest: -1, disable_void_bag: -1, ..PlayerRecord::default() };
        let input = PlayerWorldInput { npc_shop: 2, ..PlayerWorldInput::default() };
        let (status, _state, _c) = run_item_entry(PLAYER_ENTRY_SHOP_BUY, a, rec, PlayerFacts::default(), input, &mut items);
        crate::chest_store::set_shop_rows(&[]);
        status
    }

    #[test]
    fn the_entry_declines_every_buy_and_writes_nothing() {
        let _guard = SHOP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let shop = [item(5, 1, 100)];
        // Slot out of range, bad button, reserved bits, a negative word: malformed, declined.
        assert_eq!(drive([40, 1, 0], &shop, ItemRecord::new_item(), coin(74, 1)), PLAYER_ERR_DECLINED);
        assert_eq!(drive([0, 2, 0], &shop, ItemRecord::new_item(), coin(74, 1)), PLAYER_ERR_DECLINED);
        assert_eq!(drive([0, 1, 1 << 27], &shop, ItemRecord::new_item(), coin(74, 1)), PLAYER_ERR_DECLINED);
        assert_eq!(drive([0, 1, -1], &shop, ItemRecord::new_item(), coin(74, 1)), PLAYER_ERR_DECLINED);
        // No shop rows (the shop closed): declined.
        assert_eq!(drive([0, 1, 0], &[], ItemRecord::new_item(), coin(74, 1)), PLAYER_ERR_DECLINED);
    }
}

#[cfg(test)]
mod chest_change_flag_tests {
    use super::*;

    #[test]
    fn the_flag_condition_is_vanilla_chest_changed_to_an_existing_chest() {
        assert!(chest_change_clears_glows(-1, 3, true), "a chest opened from none");
        assert!(chest_change_clears_glows(3, 5, true), "a chest changed to another");
        assert!(!chest_change_clears_glows(3, 3, true), "the same chest: no change");
        assert!(!chest_change_clears_glows(3, -1, true), "closed: chest < 0");
        assert!(!chest_change_clears_glows(-1, 3, false), "no world chest at the index");
    }
}
