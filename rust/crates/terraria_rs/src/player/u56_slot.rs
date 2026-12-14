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
    ADMITTED && entry == PLAYER_ENTRY_SLOT_RIGHT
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
