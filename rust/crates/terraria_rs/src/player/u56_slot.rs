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
    ADMITTED && (entry == PLAYER_ENTRY_SLOT_RIGHT || entry == PLAYER_ENTRY_SLOT_LEFT)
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
    if (context != 0 && context != 2) || !(0..58).contains(&slot) {
        return Err(PLAYER_ERR_DECLINED);
    }
    let inv = ctx.item_record(slot).ok_or(PLAYER_ERR_DECLINED)?;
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
        special = (!gamepad && context == 0 && has(SLOT_FLAG_OPENABLE_BAG))
            || (!gamepad && has(SLOT_FLAG_CAN_ITEM_SWAP_AT) && inv.stack == 1 && has(SLOT_FLAG_HAS_ITEM_SWAP))
            || (context == 0 && inv.stack == 1 && !gamepad && (has(SLOT_FLAG_CAN_BE_EQUIPPED) || inv.dye > 0));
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
        set_item(state, ctx, slot, r)?;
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
    if state.locals[L_I] >= state.locals[L_NUM] {
        return finish_with_split(state);
    }
    let inv = ctx.item_record(slot).ok_or(PLAYER_ERR_TABLE)?;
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
    let mut mouse = ctx.item_record(MOUSE_ROW).ok_or(PLAYER_ERR_TABLE)?;
    mouse.stack += 1;
    set_item(state, ctx, MOUSE_ROW, mouse)?;
    let mut inv = ctx.item_record(slot).ok_or(PLAYER_ERR_TABLE)?;
    inv.stack -= 1;
    if inv.stack <= 0 {
        inv = ItemRecord::new_item();
    }
    set_item(state, ctx, slot, inv)?;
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
    if (context != 0 && context != 2) || !(0..58).contains(&slot) {
        return Err(PLAYER_ERR_DECLINED);
    }
    let mut inv = ctx.item_record(slot).ok_or(PLAYER_ERR_DECLINED)?;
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
    // `inv[slot].newAndShiny = false;`
    if inv.new_and_shiny != 0 {
        inv.new_and_shiny = 0;
        set_item(state, ctx, slot, inv)?;
    }
    if release && (!super::item_use::item_time_is_zero(&state.record) || state.record.item_animation != 0) {
        return done_left(state);
    }
    // PickItemMovementAction: context 0 is case 0; context 2 is case 0 only for ammo. Other results switch to nothing.
    let case0 = context == 0 || has(SLOT_L_FLAG_MOUSE_FITS_AMMO);
    if !release || !case0 {
        return done_left(state);
    }
    // MouseItemSwap: both contexts retain the favourite, so the swap is the record swap.
    std::mem::swap(&mut inv, &mut mouse);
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
    set_item(state, ctx, slot, inv)?;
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
        let item = ctx.item_record(slot).ok_or(PLAYER_ERR_TABLE)?;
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
