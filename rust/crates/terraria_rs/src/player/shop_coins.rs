//! Plan 70 8d5f-1 (decision 67): `Player.BuyItem`'s coin part, native: the affordability check, the coin removal and the change
//! (`TryPurchasing`, pristine Player.cs 35748-35905 and 35838-35980).
//!
//! The rows are the owner's inventory (59 rows, `rows[0]`) and the four banks (piggy, safe, forge, void vault: `rows[1..=4]`, each
//! the bank's whole row array). The function works on copies: it returns the rows after the purchase, and the caller writes back
//! only the rows that changed. Nothing here writes to the world or the sim.
//!
//! Vanilla facts kept as they are (each one is a place where a naive port would differ):
//! * The affordability sum is `Utils.CoinsCount(inventory, 58, 57, 56, 55, 54)` (the inventory's coins in rows 0..=53, never the
//!   coin slots 54..=58) plus `Utils.CoinsCount(bank)` for each bank, combined with `CoinsCombineStacks` (capped at 9999999999).
//!   Below the price: nothing is written ([`CoinPurchase::CannotAfford`]).
//! * Coins are removed greedily from the highest denomination down, in the order of the coin list: the inventory's coins (rows
//!   0..=53) first, then bank 1, 2, 3 and 4 (each in row order). A stack that is used up becomes air (`SetDefaults(0)`), and its
//!   slot is appended to the EMPTY list of the INVENTORY (`slotsEmpty`) even when it is a bank's slot (vanilla's `slotsEmpty.Add`).
//! * When coins are still missing and an empty slot exists, one coin of the next larger denomination is broken into 100 of the
//!   next smaller one: the empty slot of the same container (or the inventory's list when that bank has no empty slot) gets it.
//!   The loop then pays again. With no empty slot left the purchase is rolled back to the saved rows.
//! * The saved rows (`dictionary`) are overwritten at every touch, not only the first one, so a rollback restores the state before
//!   the LAST touch of each row, as vanilla does.
//! * The empty lists are sorted by their Y (the slot index) in descending order after each change. `List.Sort` on equal keys is
//!   not reproduced: when two entries of one list share a Y (an inventory slot and a bank slot with the same index), the native
//!   port DECLINES (`PLAYER_ERR_DECLINED`, nothing is written). Any other sort result is the same for every algorithm.
//! * A vanilla exception (an empty list read at `list[0]`) is a decline too.
//! * `SetDefaults(0)` gives [`ItemRecord::new_item`], as the coin code of ChestUI does (plan 70 8d2e E-d); the managed object keeps
//!   its width and height in vanilla, which the coin rows never read.

use super::*;
use crate::item::defaults::{apply_defaults, DefaultsEnv};
use std::collections::HashMap;

/// The inventory's row count (`Player.inventory` has 59 entries; row 59 is the loose `Main.mouseItem`, not here).
pub const COIN_INV_ROWS: usize = 59;
/// The inventory rows that `Player.BuyItem` never spends and never uses as change slots: 54..=58 (the coin and ammo slots).
const COIN_SLOTS_FIRST: usize = 54;
const COIN_SLOTS_LAST: usize = 58;
/// The number of banks (piggy, safe, forge, void vault).
pub const COIN_BANKS: usize = 4;

/// The result of the coin part of `Player.BuyItem`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoinPurchase {
    /// `CoinsCombineStacks(...) < price`: `BuyItem` returns false before any change.
    CannotAfford,
    /// The coins were enough but no change could be made: `TryPurchasing` rolled back, `BuyItem` returns false. The rows are the
    /// saved rows (see the module comment: the state before the last touch of each row).
    RolledBack,
    /// `BuyItem` returns true: the price is paid, the rows are the purchase's result.
    Paid,
}

type Pt = (usize, usize);

/// `Utils.CoinsCombineStacks`: the sum, capped at 9999999999 as soon as the running sum reaches it.
fn combine(counts: &[i64]) -> i64 {
    let mut num: i64 = 0;
    for &c in counts {
        num += c;
        if num >= 9_999_999_999 {
            return 9_999_999_999;
        }
    }
    num
}

/// The coins `BuyItem` can spend: the inventory without the slots 54..=58, then each bank in full.
pub fn spendable_coins(rows: &[Vec<ItemRecord>]) -> i64 {
    let inv = crate::item_sorting::coins_count(&rows[0], &[54, 55, 56, 57, 58]);
    let mut counts = vec![inv];
    for bank in &rows[1..] {
        counts.push(crate::item_sorting::coins_count(bank, &[]));
    }
    combine(&counts)
}

fn is_coin(r: &ItemRecord) -> bool {
    crate::item::inventory::is_a_coin(r)
}

fn in_coin_slots(j: usize, k: usize) -> bool {
    j == 0 && (COIN_SLOTS_FIRST..=COIN_SLOTS_LAST).contains(&k)
}

/// The empty rows of container `j` in descending row order (`list2` for j = 0, `list4..7` for the banks), without the coin slots.
fn empties(rows: &[Vec<ItemRecord>], j: usize) -> Vec<Pt> {
    let mut out = Vec::new();
    for k in (0..rows[j].len()).rev() {
        let r = &rows[j][k];
        if !in_coin_slots(j, k) && (r.type_ == 0 || r.stack == 0) {
            out.push((j, k));
        }
    }
    out
}

/// The coin rows of every container, in order (inventory first, then the banks), without the coin slots.
fn coin_rows(rows: &[Vec<ItemRecord>]) -> Vec<Pt> {
    let mut out = Vec::new();
    for (j, cont) in rows.iter().enumerate() {
        for (k, r) in cont.iter().enumerate() {
            if !in_coin_slots(j, k) && is_coin(r) {
                out.push((j, k));
            }
        }
    }
    out
}

/// `Item.SetDefaults(t)` on a new record, with the stack the caller sets.
fn set_defaults<E: DefaultsEnv>(env: &E, t: i32) -> Result<ItemRecord, i32> {
    let mut r = ItemRecord::new_item();
    apply_defaults(&mut r, t, env).map_err(|_| PLAYER_ERR_DECLINED)?;
    Ok(r)
}

/// The change lists: `slotsEmpty` (the inventory's list, which also takes bank slots of removed coins) and the four bank lists.
struct Lists {
    slots_empty: Vec<Pt>,
    bank_empty: [Vec<Pt>; COIN_BANKS],
}

impl Lists {
    /// The list of `TryPurchasing`'s `list` for container `j`: the bank's own list when it is not empty, else `slotsEmpty`.
    fn target(&self, j: usize) -> usize {
        if (1..=COIN_BANKS).contains(&j) && !self.bank_empty[j - 1].is_empty() {
            j
        } else {
            0
        }
    }

    fn list_mut(&mut self, which: usize) -> &mut Vec<Pt> {
        if which == 0 {
            &mut self.slots_empty
        } else {
            &mut self.bank_empty[which - 1]
        }
    }
}

/// Sorts a list by Y, descending (`DelegateMethods.CompareYReverse`). Declines on two equal keys (see the module comment).
fn sort_by_y_desc(list: &mut Vec<Pt>) -> Result<(), i32> {
    let mut ys: Vec<usize> = list.iter().map(|p| p.1).collect();
    ys.sort_unstable();
    if ys.windows(2).any(|w| w[0] == w[1]) {
        return Err(PLAYER_ERR_DECLINED);
    }
    list.sort_by(|a, b| b.1.cmp(&a.1));
    Ok(())
}

/// `Player.BuyItem(price)` for the coin part, on copies. `rows` is the inventory (59 rows) followed by the four banks. Returns the
/// purchase's result and the rows after it. `Err(PLAYER_ERR_DECLINED)` for a case the port does not reproduce (a tie in a sort, an
/// empty list vanilla reads, a missing definition): the caller writes nothing.
pub fn buy_item<E: DefaultsEnv>(env: &E, rows: &[Vec<ItemRecord>], price: i64) -> Result<(CoinPurchase, Vec<Vec<ItemRecord>>), i32> {
    if rows.len() != 1 + COIN_BANKS || rows[0].len() != COIN_INV_ROWS {
        return Err(PLAYER_ERR_DECLINED);
    }
    let mut rows: Vec<Vec<ItemRecord>> = rows.to_vec();
    if spendable_coins(&rows) < price {
        return Ok((CoinPurchase::CannotAfford, rows));
    }
    let mut slot_coins = coin_rows(&rows);
    let mut lists = Lists {
        slots_empty: empties(&rows, 0),
        bank_empty: [empties(&rows, 1), empties(&rows, 2), empties(&rows, 3), empties(&rows, 4)],
    };
    let rolled_back = try_purchasing(env, &mut rows, &mut slot_coins, &mut lists, price)?;
    let result = if rolled_back { CoinPurchase::RolledBack } else { CoinPurchase::Paid };
    Ok((result, rows))
}

/// `Player.TryPurchasing` on the copies: true when it rolled back (vanilla's `result`), false when the price was paid.
fn try_purchasing<E: DefaultsEnv>(env: &E, rows: &mut [Vec<ItemRecord>], slot_coins: &mut Vec<Pt>, lists: &mut Lists, price: i64) -> Result<bool, i32> {
    let mut num = price;
    let mut saved: HashMap<Pt, ItemRecord> = HashMap::new();
    while num > 0 {
        // The removal, from platinum down to copper; every matching coin is visited in list order.
        let mut num2: i64 = 1_000_000;
        for i in 0..4i32 {
            if num >= num2 {
                for &(x, y) in slot_coins.clone().iter() {
                    if rows[x][y].type_ == 74 - i {
                        let num3 = num / num2;
                        let before = rows[x][y];
                        saved.insert((x, y), before);
                        if num3 < before.stack as i64 {
                            rows[x][y].stack -= num3 as i32;
                        } else {
                            rows[x][y] = ItemRecord::new_item();
                            lists.slots_empty.push((x, y));
                        }
                        num -= num2 * (before.stack as i64 - rows[x][y].stack as i64);
                    }
                }
            }
            num2 /= 100;
        }
        if num <= 0 {
            continue;
        }
        if !lists.slots_empty.is_empty() {
            // The change: break one coin of the next larger denomination into 100 of the next smaller one.
            let mut item: Option<Pt> = None;
            for j in 0..=COIN_BANKS {
                let mut num2: i64 = 10_000;
                for k in 0..3i32 {
                    if num >= num2 {
                        if let Some(p) = slot_coins.iter().position(|&(x, y)| x == j && rows[x][y].type_ == 74 - k && rows[x][y].stack >= 1) {
                            let (x, y) = slot_coins[p];
                            let target = lists.target(j);
                            rows[x][y].stack -= 1;
                            if rows[x][y].stack <= 0 {
                                rows[x][y] = ItemRecord::new_item();
                                lists.list_mut(target).push((x, y));
                            }
                            let dst = take_first(lists, target)?;
                            saved.insert(dst, rows[dst.0][dst.1]);
                            let mut r = set_defaults(env, 73 - k)?;
                            r.stack = 100;
                            rows[dst.0][dst.1] = r;
                            item = Some(dst);
                            break;
                        }
                    }
                    if item.is_some() {
                        break;
                    }
                    num2 /= 100;
                }
                for l in 0..2i32 {
                    if item.is_some() {
                        continue;
                    }
                    if let Some(p) = slot_coins.iter().position(|&(x, y)| x == j && rows[x][y].type_ == 73 + l && rows[x][y].stack >= 1) {
                        let (x, y) = slot_coins[p];
                        let target = lists.target(j);
                        rows[x][y].stack -= 1;
                        if rows[x][y].stack <= 0 {
                            rows[x][y] = ItemRecord::new_item();
                            lists.list_mut(target).push((x, y));
                        }
                        let dst = take_first(lists, target)?;
                        saved.insert(dst, rows[dst.0][dst.1]);
                        let mut r = set_defaults(env, 72 + l)?;
                        r.stack = 100;
                        rows[dst.0][dst.1] = r;
                        item = Some(dst);
                    }
                }
                if let Some(it) = item {
                    slot_coins.push(it);
                    break;
                }
            }
            sort_by_y_desc(&mut lists.slots_empty)?;
            for b in 0..COIN_BANKS {
                sort_by_y_desc(&mut lists.bank_empty[b])?;
            }
            continue;
        }
        // No empty slot for the change: restore the saved rows and fail.
        for (&(x, y), &r) in saved.iter() {
            rows[x][y] = r;
        }
        return Ok(true);
    }
    Ok(false)
}

/// `list[0]` of the chosen list, removed from it (`list.RemoveAt(0)`); declines when the list is empty (vanilla throws).
fn take_first(lists: &mut Lists, which: usize) -> Result<Pt, i32> {
    let list = lists.list_mut(which);
    if list.is_empty() {
        return Err(PLAYER_ERR_DECLINED);
    }
    Ok(list.remove(0))
}

#[cfg(test)]
mod shop_coins_tests {
    use super::*;
    use crate::item::world_native::NativeDefaults;
    use std::cell::Cell;

    fn coin(t: i32, stack: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = stack;
        r
    }

    /// (type, stack) of a row: the change records come from the defaults table, so tests compare these two fields.
    fn ts(r: &ItemRecord) -> (i32, i32) {
        (r.type_, r.stack)
    }

    /// A plain item (type 1, one stack): not a coin, not empty.
    fn plain() -> ItemRecord {
        coin(1, 1)
    }

    /// The owner's rows: 59 inventory rows (all air) and four banks of 40 air rows.
    fn empty_rows() -> Vec<Vec<ItemRecord>> {
        let mut rows = vec![vec![ItemRecord::new_item(); COIN_INV_ROWS]];
        for _ in 0..COIN_BANKS {
            rows.push(vec![ItemRecord::new_item(); 40]);
        }
        rows
    }

    /// Every inventory row 0..=53 holds a plain item, and every bank row too: no empty slot anywhere.
    fn full_rows() -> Vec<Vec<ItemRecord>> {
        let mut rows = empty_rows();
        for j in 0..rows.len() {
            for k in 0..rows[j].len() {
                if !in_coin_slots(j, k) {
                    rows[j][k] = plain();
                }
            }
        }
        rows
    }

    fn value(rows: &[Vec<ItemRecord>]) -> i64 {
        spendable_coins(rows)
    }

    fn run(rows: &[Vec<ItemRecord>], price: i64) -> (CoinPurchase, Vec<Vec<ItemRecord>>) {
        // The defaults need the item registry and the world conditions (as the u56 tests set them): without them every
        // SetDefaults faults and the coin types stay air.
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let out = buy_item(&env, rows, price).expect("no decline");
        assert_eq!(fault.get(), 0, "the defaults env must not fault");
        out
    }

    #[test]
    fn the_affordability_sum_ignores_the_coin_slots_54_to_58() {
        let mut rows = empty_rows();
        rows[0][54] = coin(71, 10); // copper in a coin slot: not spendable
        rows[0][58] = coin(74, 1); // platinum in a coin slot: not spendable
        rows[0][3] = coin(71, 5); // copper in a plain slot: spendable
        rows[1][7] = coin(72, 2); // a bank silver: 200
        assert_eq!(value(&rows), 205);
        let (result, out) = run(&rows, 206);
        assert_eq!(result, CoinPurchase::CannotAfford);
        assert_eq!(out, rows, "nothing is written when the price is not met");
    }

    #[test]
    fn exact_removal_from_one_inventory_coin() {
        let mut rows = empty_rows();
        rows[0][3] = coin(73, 1); // one gold
        rows[0][10] = plain();
        let (result, out) = run(&rows, 10_000);
        assert_eq!(result, CoinPurchase::Paid);
        assert_eq!(out[0][3], ItemRecord::new_item(), "the gold stack is used up: air");
        assert_eq!(out[0][10], plain());
        assert_eq!(value(&out), 0);
    }

    #[test]
    fn exact_removal_takes_the_inventory_first_then_the_bank_and_leaves_the_rest() {
        // inventory: silver 1 (row 10), copper 50 (row 11); piggy: gold 2 (row 7). Price 10050 = gold 1 + copper 50.
        let mut rows = empty_rows();
        rows[0][10] = coin(72, 1);
        rows[0][11] = coin(71, 50);
        rows[1][7] = coin(73, 2);
        let (result, out) = run(&rows, 10_050);
        assert_eq!(result, CoinPurchase::Paid);
        // The gold pass (num2 10000) takes one gold from the bank (num3 = 1 < 2): the bank keeps one.
        assert_eq!(out[1][7], coin(73, 1));
        // The copper pass takes the 50 copper of row 11 (num3 = 50 is not below the stack 50): row 11 is air.
        assert_eq!(out[0][11], ItemRecord::new_item());
        assert_eq!(out[0][10], coin(72, 1), "the silver is not touched");
        assert_eq!(value(&out), 100 + 10_000);
    }

    #[test]
    fn change_breaks_a_platinum_into_gold_in_the_first_empty_inventory_slot() {
        // One platinum in row 2 and every other inventory row empty: the price is one gold. The platinum is broken into 100 gold
        // in the highest empty row (53); one gold is paid and 99 remain there.
        let mut rows = empty_rows();
        rows[0][2] = coin(74, 1);
        let (result, out) = run(&rows, 10_000);
        assert_eq!(result, CoinPurchase::Paid);
        assert_eq!(out[0][2], ItemRecord::new_item(), "the platinum was broken");
        assert_eq!(ts(&out[0][53]), (73, 99), "the change is the 99 gold left in the highest empty row");
        assert_eq!(value(&out), 990_000);
        for k in 0..COIN_INV_ROWS {
            if k != 53 {
                assert!(k == 2 || out[0][k] == ItemRecord::new_item(), "row {k} is not written");
            }
        }
    }

    #[test]
    fn change_into_a_bank_uses_the_banks_own_empty_slot_when_it_has_one() {
        // Piggy row 0 holds a platinum; the inventory has one empty slot (53); piggy's rows 1..39 are empty. The price is one
        // gold: the platinum is broken in piggy (its own empty list), so the change lands in piggy row 39, not in the inventory.
        let mut rows = empty_rows();
        for k in 0..53 {
            rows[0][k] = plain();
        }
        rows[1][0] = coin(74, 1);
        let (result, out) = run(&rows, 10_000);
        assert_eq!(result, CoinPurchase::Paid);
        assert_eq!(out[1][0], ItemRecord::new_item());
        assert_eq!(ts(&out[1][39]), (73, 99), "the bank's highest empty row gets the change");
        assert_eq!(out[0][53], ItemRecord::new_item(), "the inventory's empty slot is not used");
    }

    #[test]
    fn no_empty_slot_for_the_change_rolls_back() {
        // A platinum and no empty row anywhere: 10000 is needed, the platinum is not broken, the purchase fails.
        let mut rows = full_rows();
        rows[0][0] = coin(74, 1);
        let (result, out) = run(&rows, 10_000);
        assert_eq!(result, CoinPurchase::RolledBack);
        assert_eq!(out, rows, "the rollback restores the saved rows");
    }

    #[test]
    fn a_price_of_zero_pays_nothing_and_writes_nothing() {
        let rows = full_rows();
        let (result, out) = run(&rows, 0);
        assert_eq!(result, CoinPurchase::Paid);
        assert_eq!(out, rows);
    }

    #[test]
    fn a_tie_between_an_inventory_slot_and_a_bank_slot_declines() {
        // Piggy row 5 holds a copper that the price takes (the removal adds slot (1,5) to the inventory's list). Row 5 of the
        // inventory is empty too, so the list holds two entries with Y = 5 when the change sorts it: vanilla's order for that tie
        // is not reproduced, so the port declines.
        let mut rows = empty_rows();
        for k in 0..53 {
            if k != 5 {
                rows[0][k] = plain();
            }
        }
        rows[0][2] = coin(74, 1);
        rows[1][5] = coin(71, 1);
        // Price 10001: the copper is removed (its slot joins the list), then the platinum is broken into gold in the highest
        // empty row (53); the list still holds (0,5) and (1,5), equal keys, when it is sorted.
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        assert_eq!(buy_item(&env, &rows, 10_001).err(), Some(PLAYER_ERR_DECLINED));
    }

    #[test]
    fn a_wrong_shape_declines() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let short = vec![vec![ItemRecord::new_item(); 58]; 5];
        assert_eq!(buy_item(&env, &short, 1).err(), Some(PLAYER_ERR_DECLINED));
        let three = empty_rows()[..4].to_vec();
        assert_eq!(buy_item(&env, &three, 1).err(), Some(PLAYER_ERR_DECLINED));
    }
}
