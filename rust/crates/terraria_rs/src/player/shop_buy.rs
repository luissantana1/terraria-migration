//! Plan 70 8d5f-2 and 8d5f-3 (decision 67): the NPC shop's RIGHT click (`ItemSlot.RightClick` context 15 -> `HandleShopSlot`,
//! pristine UI/ItemSlot.cs 1614-1632 and 2013-2060), native: the buy loop, the coins (`shop_coins::buy_item`), the carried row,
//! sounds 18 and 7, and the host's part through CALL 866 op 12 (`SLOT_FX_SHOP_BUY_STATE`, the sellback helper and the buy-once stock).
//!
//! Kind 10 (`PLAYER_LOCAL_CMD_SHOP_BUY`), entry 904, arguments `[slot, button, word]` (`u56_slot.rs`). Only the right button is
//! native: the left click (`PickItemMovementAction` result 3 and `OverrideLeftClick`) is not ported and declines.
//!
//! Order, as vanilla: `RightClick` returns at a pending inventory action (no effect at all); otherwise `newAndShiny = false` on the
//! shop row (CALL op 12, [`SHOP_FX_CLEAR_NEW`]); then the item-animation return; then `HandleShopSlot`: the cursor override, the
//! stack split, the row, `CanStack`. The bulk count `superFastStack + 1` (times `GetBulkBuyAmount` when `CanBulkBuy`: a shop item
//! or buy-once, and Shift held). Each buy: the carried-full check, `Player.BuyItem` (`shop_coins::buy_item`), the stock check, sound
//! 18 (value > 0) or 7 on the first iteration only, `mouseItem.SetDefaults` and `stack = 0` when the carried slot is air, the
//! sellback (CALL op 12, [`SHOP_FX_SELLBACK`], the row's stack), `mouseItem.stack++`, `RefreshStackSplitCooldown`, and the buy-once
//! stock change (CALL op 12, [`SHOP_FX_BUYONCE`], the new stack; 0 means `SetDefaults(0)` on the host).
//!
//! Two passes, so a decline never comes after an effect: the whole loop is first run on copies (`simulate`); any decline stops the
//! entry with nothing written. The second pass runs one iteration per resume: it reads the world again, writes the changed rows,
//! and yields the iteration's sound and CALL. The loop state is in `locals` ([`L_I`] .. [`L_DISCOUNT`]).
//!
//! Output: DONE with the new `Main.stackSplit` (`ints[0]`).

use super::shop_coins::{buy_item, CoinPurchase, COIN_BANKS, COIN_INV_ROWS};
use super::u56_slot::{shop_buy_coins, shop_buy_verdict, ShopBuyFacts, ShopBuyVerdict, SHOP_BUY_SLOTS};
use super::*;
use crate::item::defaults::{apply_defaults, DefaultsEnv};
use crate::item::world_native::NativeDefaults;
use std::cell::Cell;

/// `SHOP_FX_*` flags of CALL op 12 (`i3`): the sellback of `i4` (the row's stack before the buy), the buy-once stock to `i5`,
/// and `newAndShiny = false` on the row.
pub const SHOP_FX_SELLBACK: i32 = 1;
pub const SHOP_FX_BUYONCE: i32 = 2;
pub const SHOP_FX_CLEAR_NEW: i32 = 4;

/// `ints[2]` (kind 10's word): bits 0..8 `stackSplit`, 8..16 `superFastStack`, 16 `cursorOverride == 2`, 17..25 `stackDelay`,
/// 25 pending inventory actions, 26 `ShiftInUse`; bits 27..31 are reserved (must be 0).
const SHOP_WORD_RESERVED: i32 = !((1 << 27) - 1);

/// The bank's row count (`Player.bank*.item`, 40 rows each; a bank without its 40 rows declines).
const BANK_ROWS: usize = 40;
/// The loose carried row (`Main.mouseItem`).
const MOUSE_ROW: i32 = PLAYER_ITEM_ROW_LOOSE_0;
/// The phase after a yield.
pub const P_SHOP_AFTER: u16 = 1;

const L_I: usize = 0;
const L_NUM: usize = 1;
const L_ROW_STACK: usize = 2;
const L_ROW_TYPE: usize = 3;
const L_SPLIT: usize = 4;
const L_STACK_DELAY: usize = 5;
const L_PEND_SOUND: usize = 6;
const L_PEND_CALL: usize = 7;
const L_CALL_FLAGS: usize = 8;
const L_CALL_SELL: usize = 9;
const L_CALL_NEW: usize = 10;
const L_SLOT: usize = 11;
const L_DISCOUNT: usize = 12;

/// The row's fields the loop reads and that do not change during the loop (the stack and the type are in `Lp`).
#[derive(Clone, Copy)]
struct Static {
    row: ItemRecord,
    custom: Option<i32>,
    discount: bool,
    stack_delay: i32,
}

/// The loop counters and the shop row's live stack and type (type 0 is air: a buy-once row that ran out).
#[derive(Clone, Copy)]
struct Lp {
    i: i32,
    num: i32,
    row_stack: i32,
    row_type: i32,
    split: i32,
}

/// The rows the buy touches: the owner's inventory (`rows[0]`, 59) and the four banks (`rows[1..=4]`, 40 each), and the carried row.
#[derive(Clone)]
struct World {
    rows: Vec<Vec<ItemRecord>>,
    carried: ItemRecord,
}

/// What one iteration yields, in order: a sound (0 for none) and a CALL op 12 (`flags`, `sell`, `new stack`).
#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Out {
    sound: i32,
    call: Option<(i32, i32, i32)>,
}

/// `Main.stackSplit = Main.stackSplit == 0 ? 30 : Main.stackDelay` (`RefreshStackSplitCooldown`).
fn refresh_split(split: i32, stack_delay: i32) -> i32 {
    if split == 0 {
        30
    } else {
        stack_delay
    }
}

/// One iteration of `HandleShopSlot`'s loop on `w` and `lp` (the caller advances `lp.i`). Pure apart from the defaults env.
fn step<E: DefaultsEnv>(env: &E, st: &Static, w: &mut World, lp: &mut Lp) -> Result<Out, i32> {
    let mut out = Out::default();
    let carried = w.carried;
    // `Main.mouseItem.stack >= maxStack && Main.mouseItem.type != 0`: continue.
    if carried.type_ != 0 && carried.stack >= carried.max_stack {
        return Ok(out);
    }
    // An air row (a buy-once that ran out) prices at 0 and buys nothing (vanilla's `stack <= 0` continue).
    if lp.row_type == 0 || lp.row_stack <= 0 {
        return Ok(out);
    }
    let row = st.row;
    let price = crate::item::value::shop_buy_price(crate::item::value::store_value(st.custom, row.value), row.buy_once != 0, st.discount, 1.0);
    let (result, rows) = buy_item(env, &w.rows, price)?;
    w.rows = rows;
    if result != CoinPurchase::Paid || lp.row_stack <= 0 {
        return Ok(out);
    }
    if lp.i == 0 {
        out.sound = if row.value > 0 { 18 } else { 7 };
    }
    if w.carried.type_ == 0 {
        // `mouseItem.SetDefaults(type)`; the prefix (`Prefix`) is not native: a prefixed row declines (the verdict declines it first).
        if row.prefix != 0 {
            return Err(PLAYER_ERR_DECLINED);
        }
        let mut c = ItemRecord::new_item();
        apply_defaults(&mut c, row.type_, env).map_err(|_| PLAYER_ERR_DECLINED)?;
        c.stack = 0;
        w.carried = c;
    }
    let sell = row.buy_once == 0 && row.shop_special_currency == -1;
    w.carried.stack += 1;
    lp.split = refresh_split(lp.split, st.stack_delay);
    let mut flags = 0;
    let mut sell_stack = 0;
    let mut new_stack = 0;
    if sell {
        flags |= SHOP_FX_SELLBACK;
        sell_stack = lp.row_stack;
    }
    if row.buy_once != 0 {
        flags |= SHOP_FX_BUYONCE;
        lp.row_stack -= 1;
        if lp.row_stack <= 0 {
            lp.row_stack = 0;
            lp.row_type = 0;
        }
        new_stack = lp.row_stack;
    }
    if flags != 0 {
        out.call = Some((flags, sell_stack, new_stack));
    }
    Ok(out)
}

/// The whole loop on copies: `Err` when any iteration declines (nothing has been yielded or written yet).
fn simulate<E: DefaultsEnv>(env: &E, st: &Static, w0: &World, lp0: Lp) -> Result<(), i32> {
    let mut w = w0.clone();
    let mut lp = lp0;
    while lp.i < lp.num {
        step(env, st, &mut w, &mut lp)?;
        lp.i += 1;
    }
    Ok(())
}

/// The owner's rows: the inventory (rows 0..=58) and the four banks (40 rows each), and the carried row (59).
fn load_world(ctx: &PlayerContext, owner: i32) -> Result<World, i32> {
    let mut inv = Vec::with_capacity(COIN_INV_ROWS);
    for r in 0..COIN_INV_ROWS as i32 {
        inv.push(ctx.item_record(r).ok_or(PLAYER_ERR_DECLINED)?);
    }
    let mut rows = vec![inv];
    for bank in 0..COIN_BANKS as i32 {
        if crate::chest_store::bank_len(owner, bank) != BANK_ROWS {
            return Err(PLAYER_ERR_DECLINED);
        }
        let mut b = Vec::with_capacity(BANK_ROWS);
        for r in 0..BANK_ROWS as i32 {
            match crate::chest_store::bank_row(owner, bank, r) {
                Some((rec, present)) if present != 0 => b.push(rec),
                _ => return Err(PLAYER_ERR_DECLINED),
            }
        }
        rows.push(b);
    }
    let carried = ctx.item_record(MOUSE_ROW).ok_or(PLAYER_ERR_DECLINED)?;
    Ok(World { rows, carried })
}

/// The coins `Player.BuyItem` can spend for `owner` (the inventory and the four banks, [`shop_buy_coins`]). Used by the reforge
/// verdict (plan 70 8d6d), which reads the same rows; a bank without its 40 rows declines.
pub(super) fn owner_coins(ctx: &PlayerContext, owner: i32) -> Result<i64, i32> {
    let world = load_world(ctx, owner)?;
    Ok(shop_buy_coins(&world.rows[0], &world.rows[1..]))
}

/// `Player.BuyItem(price)` for the owner's coins (plan 70 8d6d2, the reforge; the shop uses the same [`buy_item`] inside its loop):
/// loads the world, removes the coins with `shop_coins::buy_item` and writes the changed rows. Writes nothing and declines when the
/// purchase is not paid (vanilla's `BuyItem` returns false: a rollback, or the coins are short), or when a defaults fault occurs.
pub(super) fn pay_price(state: &mut PlayerState, ctx: &PlayerContext, owner: i32, price: i64) -> Result<(), i32> {
    let before = load_world(ctx, owner)?;
    let fault = Cell::new(0);
    let env = NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
    let (result, rows) = buy_item(&env, &before.rows, price)?;
    if fault.get() != 0 || result != CoinPurchase::Paid {
        return Err(PLAYER_ERR_DECLINED);
    }
    let w = World { rows, carried: before.carried };
    write_world(state, ctx, owner, &before, &w)
}

/// Writes the rows that differ from `before`: inventory through `set_item`, banks through the store, the carried row through `set_item`.
fn write_world(state: &mut PlayerState, ctx: &PlayerContext, owner: i32, before: &World, w: &World) -> Result<(), i32> {
    for r in 0..COIN_INV_ROWS {
        if w.rows[0][r] != before.rows[0][r] {
            set_item(state, ctx, r as i32, w.rows[0][r])?;
        }
    }
    for b in 0..COIN_BANKS {
        for r in 0..BANK_ROWS {
            if w.rows[b + 1][r] != before.rows[b + 1][r] {
                let key = crate::chest_store::bank_key(owner, b as i32)?;
                crate::chest_store::container_set(key, r as i32, w.rows[b + 1][r], 1)?;
            }
        }
    }
    if w.carried != before.carried {
        set_item(state, ctx, MOUSE_ROW, w.carried)?;
    }
    Ok(())
}

/// The sound command (`SoundEngine.PlaySound(id)`, as `sound_seven` builds it).
pub(super) fn shop_sound(id: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = id;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// CALL 866 op 12 (`SLOT_FX_SHOP_BUY_STATE`): i2 shop slot, i3 flags, i4 sellback stack, i5 new buy-once stack.
fn shop_call(slot: i32, flags: i32, sell: i32, new_stack: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_SHOP_BUY_STATE).int(slot).int(flags).int(sell).int(new_stack).build()
}

fn static_of(slot: i32, discount: bool, stack_delay: i32) -> Result<Static, i32> {
    let row = crate::chest_store::shop_row(slot).ok_or(PLAYER_ERR_TABLE)?;
    Ok(Static { row, custom: crate::chest_store::shop_custom_price(slot), discount, stack_delay })
}

/// The start of the entry: the verdict decides; the loop runs only for a `Buyable` verdict.
pub fn start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let slot = a.int()?;
    let button = a.int()?;
    let word = a.int()?;
    if !(0..SHOP_BUY_SLOTS).contains(&slot) || (button != 0 && button != 1) || word < 0 || word & SHOP_WORD_RESERVED != 0 {
        return Err(PLAYER_ERR_DECLINED);
    }
    if state.input.net_mode == 1 {
        return Err(PLAYER_ERR_DECLINED);
    }
    let owner = state.record.who_am_i;
    let world = load_world(ctx, owner)?;
    let coins = shop_buy_coins(&world.rows[0], &world.rows[1..]);
    let facts = ShopBuyFacts {
        npc_shop: state.input.npc_shop,
        chest: state.record.chest,
        shop_row: crate::chest_store::shop_row(slot),
        custom_price: crate::chest_store::shop_custom_price(slot),
        carried: world.carried,
        stack_split: word & 0xFF,
        super_fast_stack: (word >> 8) & 0xFF,
        cursor_override_two: (word >> 16) & 1 != 0,
        stack_delay: (word >> 17) & 0xFF,
        pending: (word >> 25) & 1 != 0,
        shift_held: (word >> 26) & 1 != 0,
        item_animation: state.record.item_animation > 0,
        button,
        discount: state.record.discount_available != 0,
        coins,
    };
    let verdict = shop_buy_verdict(&facts);
    let split = facts.stack_split;
    match verdict {
        ShopBuyVerdict::Malformed | ShopBuyVerdict::NoShop | ShopBuyVerdict::LeftNotNative | ShopBuyVerdict::CustomCurrency | ShopBuyVerdict::Unsupported => {
            Err(PLAYER_ERR_DECLINED)
        }
        ShopBuyVerdict::Pending => {
            // `RightClick` returns before anything: no effect; the split is unchanged.
            let c = OutWriter::done().int(split).build()?;
            finish(state, c)
        }
        ShopBuyVerdict::NoEffect | ShopBuyVerdict::CannotAfford { .. } | ShopBuyVerdict::Buyable { .. } => {
            let buying = matches!(verdict, ShopBuyVerdict::Buyable { .. });
            let st = static_of(slot, facts.discount, facts.stack_delay)?;
            let mut lp = Lp { i: 0, num: 0, row_stack: st.row.stack, row_type: st.row.type_, split };
            if buying {
                // `num = superFastStack + 1`, times `GetBulkBuyAmount` when `CanBulkBuy` (a shop item or buy-once, and Shift).
                let mut num = facts.super_fast_stack + 1;
                if (st.row.is_a_shop_item != 0 || st.row.buy_once != 0) && facts.shift_held {
                    let amount = if st.row.buy_once != 0 { st.row.stack.min(10) } else { 10 };
                    num *= amount;
                }
                lp.num = num;
                let fault = Cell::new(0);
                let env = NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
                simulate(&env, &st, &world, lp)?;
                if fault.get() != 0 {
                    return Err(PLAYER_ERR_DECLINED);
                }
            }
            // The right click's clear of `newAndShiny` comes first (RightClick, before the item-animation return).
            if facts.item_animation {
                lp.num = 0;
            }
            state.locals[L_I] = 0;
            state.locals[L_NUM] = lp.num;
            state.locals[L_ROW_STACK] = lp.row_stack;
            state.locals[L_ROW_TYPE] = lp.row_type;
            state.locals[L_SPLIT] = lp.split;
            state.locals[L_STACK_DELAY] = facts.stack_delay;
            state.locals[L_SLOT] = slot;
            state.locals[L_DISCOUNT] = facts.discount as i32;
            state.locals[L_PEND_SOUND] = 0;
            state.locals[L_PEND_CALL] = 1;
            state.locals[L_CALL_FLAGS] = SHOP_FX_CLEAR_NEW;
            state.locals[L_CALL_SELL] = 0;
            state.locals[L_CALL_NEW] = 0;
            drive(state, ctx)
        }
    }
}

/// One resume of the loop: the pending sound and CALL first, then the next iteration, then DONE.
pub fn drive(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    loop {
        if state.locals[L_PEND_SOUND] != 0 {
            let id = state.locals[L_PEND_SOUND];
            state.locals[L_PEND_SOUND] = 0;
            return yield_at(state, P_SHOP_AFTER, shop_sound(id));
        }
        if state.locals[L_PEND_CALL] != 0 {
            state.locals[L_PEND_CALL] = 0;
            let c = shop_call(state.locals[L_SLOT], state.locals[L_CALL_FLAGS], state.locals[L_CALL_SELL], state.locals[L_CALL_NEW])?;
            return yield_at(state, P_SHOP_AFTER, c);
        }
        if state.locals[L_I] >= state.locals[L_NUM] {
            let c = OutWriter::done().int(state.locals[L_SPLIT]).build()?;
            return finish(state, c);
        }
        let owner = state.record.who_am_i;
        let slot = state.locals[L_SLOT];
        let fault = Cell::new(0);
        let env = NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
        let st = static_of(slot, state.locals[L_DISCOUNT] != 0, state.locals[L_STACK_DELAY])?;
        let mut w = load_world(ctx, owner)?;
        let before = w.clone();
        let mut lp = Lp {
            i: state.locals[L_I],
            num: state.locals[L_NUM],
            row_stack: state.locals[L_ROW_STACK],
            row_type: state.locals[L_ROW_TYPE],
            split: state.locals[L_SPLIT],
        };
        let out = step(&env, &st, &mut w, &mut lp)?;
        if fault.get() != 0 {
            return Err(PLAYER_ERR_TABLE);
        }
        write_world(state, ctx, owner, &before, &w)?;
        state.locals[L_I] = lp.i + 1;
        state.locals[L_ROW_STACK] = lp.row_stack;
        state.locals[L_ROW_TYPE] = lp.row_type;
        state.locals[L_SPLIT] = lp.split;
        if out.sound != 0 {
            state.locals[L_PEND_SOUND] = out.sound;
        }
        if let Some((flags, sell, new_stack)) = out.call {
            state.locals[L_PEND_CALL] = 1;
            state.locals[L_CALL_FLAGS] = flags;
            state.locals[L_CALL_SELL] = sell;
            state.locals[L_CALL_NEW] = new_stack;
        }
    }
}

#[cfg(test)]
mod shop_buy_native_tests {
    use super::*;
    use std::cell::Cell;

    fn setup() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
    }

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

    fn empty_world() -> World {
        let mut rows = vec![vec![ItemRecord::new_item(); COIN_INV_ROWS]];
        for _ in 0..COIN_BANKS {
            rows.push(vec![ItemRecord::new_item(); BANK_ROWS]);
        }
        World { rows, carried: ItemRecord::new_item() }
    }

    fn st(row: ItemRecord) -> Static {
        Static { row, custom: None, discount: false, stack_delay: 7 }
    }

    fn lp(num: i32, row: &ItemRecord) -> Lp {
        Lp { i: 0, num, row_stack: row.stack, row_type: row.type_, split: 0 }
    }

    /// Runs the loop on `w` (no decline) and returns every iteration's output, in order.
    fn run(w: &mut World, s: &Static, mut l: Lp) -> Vec<Out> {
        setup();
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let mut outs = Vec::new();
        while l.i < l.num {
            outs.push(step(&env, s, w, &mut l).expect("no decline"));
            l.i += 1;
        }
        assert_eq!(fault.get(), 0);
        outs
    }

    #[test]
    fn one_buy_takes_the_price_from_the_coins_and_fills_the_carried_row() {
        // Row: a plain item of value 100 (sound 18 on the first iteration), one gold coin in the inventory.
        let row = item(5, 1, 100);
        let mut w = empty_world();
        w.rows[0][3] = coin(73, 1);
        let outs = run(&mut w, &st(row), lp(1, &row));
        assert_eq!(outs[0].sound, 18);
        assert_eq!(outs[0].call, Some((SHOP_FX_SELLBACK, 1, 0)), "the sellback of the row's stack");
        assert_eq!(w.rows[0][3], ItemRecord::new_item(), "the gold pays the 100 copper");
        assert_eq!({ w.rows[0][53].type_ }, 72, "the 100 copper change is one silver in the highest empty row");
        assert_eq!(({ w.carried.type_ }, { w.carried.stack }), (5, 1));
    }

    #[test]
    fn a_value_of_zero_plays_sound_seven_and_only_on_the_first_iteration() {
        let row = item(5, 2, 0);
        let mut w = empty_world();
        w.rows[0][0] = coin(74, 1);
        let outs = run(&mut w, &st(row), lp(2, &row));
        assert_eq!(outs[0].sound, 7, "value 0: sound 7");
        assert_eq!(outs[1].sound, 0, "sound only on the first iteration");
        assert_eq!({ w.carried.stack }, 2);
    }

    #[test]
    fn bulk_buys_fill_the_stack_and_the_refresh_uses_the_delay_after_the_first() {
        let row = item(5, 1, 1);
        let mut w = empty_world();
        for k in 0..3 {
            w.rows[0][k] = coin(74, 1);
        }
        let mut l = lp(3, &row);
        let outs = run(&mut w, &st(row), l);
        assert_eq!({ w.carried.stack }, 3);
        assert!(outs.iter().all(|o| o.call == Some((SHOP_FX_SELLBACK, 1, 0))));
        // The split: 0 -> 30 on the first buy, then the delay (7) on each repeat.
        l.split = 0;
        assert_eq!((refresh_split(0, 7), refresh_split(30, 7)), (30, 7));
    }

    #[test]
    fn a_buy_once_row_loses_its_stock_and_then_buys_nothing() {
        // Buy-once stack 2, three iterations: two buys (stock 1, then 0 = SetDefaults(0) on the host), then nothing.
        let row = ItemRecord { buy_once: 1, ..item(5, 2, 1) };
        let mut w = empty_world();
        for k in 0..3 {
            w.rows[0][k] = coin(74, 1);
        }
        let outs = run(&mut w, &st(row), lp(3, &row));
        assert_eq!(outs[0].call, Some((SHOP_FX_BUYONCE, 0, 1)));
        assert_eq!(outs[1].call, Some((SHOP_FX_BUYONCE, 0, 0)));
        assert_eq!(outs[2], Out::default(), "the row is air: no buy, no sound, no call");
        assert_eq!({ w.carried.stack }, 2);
    }

    #[test]
    fn an_unaffordable_buy_writes_and_yields_nothing() {
        let row = item(5, 1, 100);
        let mut w = empty_world();
        w.rows[0][0] = coin(71, 5);
        let before = w.clone();
        let outs = run(&mut w, &st(row), lp(1, &row));
        assert_eq!(outs, vec![Out::default()]);
        assert_eq!(w.rows, before.rows);
        assert_eq!(w.carried, before.carried);
    }

    #[test]
    fn a_full_carried_stack_is_skipped_and_a_partial_one_takes_more() {
        let row = item(5, 1, 1);
        let mut w = empty_world();
        w.carried = item(5, 99, 0);
        w.rows[0][0] = coin(71, 10);
        let outs = run(&mut w, &st(row), lp(1, &row));
        assert_eq!(outs, vec![Out::default()], "a full carried stack buys nothing");
    }

    #[test]
    fn a_prefixed_row_declines_before_any_effect_in_the_simulation() {
        let row = ItemRecord { prefix: 3, ..item(5, 1, 1) };
        let mut w = empty_world();
        w.rows[0][0] = coin(74, 1);
        setup();
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let l = lp(1, &row);
        assert_eq!(simulate(&env, &st(row), &w, l), Err(PLAYER_ERR_DECLINED));
    }

    #[test]
    fn a_tie_in_the_change_declines_the_whole_loop() {
        // The shop_coins tie (inventory slot 5 and a bank slot 5 both empty in the change list) declines the loop.
        let row = item(5, 1, 10_001);
        let mut w = empty_world();
        for k in 0..53 {
            if k != 5 {
                w.rows[0][k] = item(1, 1, 0);
            }
        }
        w.rows[0][2] = coin(74, 1);
        w.rows[1][5] = coin(71, 1);
        setup();
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        assert_eq!(simulate(&env, &st(row), &w, lp(1, &row)), Err(PLAYER_ERR_DECLINED));
    }

    #[test]
    fn the_refresh_split_is_30_then_the_delay() {
        assert_eq!(refresh_split(0, 9), 30);
        assert_eq!(refresh_split(1, 9), 9);
        assert_eq!(refresh_split(30, 9), 9);
    }
}
