//! Plan 70 8g (user decision of 2026-12-16, moved from `trs_ui::custom_currency`): the custom currency RULES of pristine
//! `GameContent/UI/CustomCurrencySystem.cs`, `CustomCurrencyManager.cs` and `CustomCurrencySingleCoin.cs` as pure functions over item
//! rows, so the sim (the 8d5 shop command, `shop_buy.rs`, whose verdict still declines `CustomCurrency`) can own the purchase.
//!
//! A coin is a [`CurrencyItem`] (type and stack); an empty slot has type 0 (the stack of an empty slot is never read by the counting).
//! The five item arrays of a player are `[inventory, bank, bank2, bank3, bank4]` (inventory slots 54..=58 are never used, see
//! [`BUY_IGNORE_INVENTORY`]).
//!
//! Entry points: [`can_afford`] (the pre-check of `CustomCurrencyManager.BuyItem`: the five arrays' total in the currency is at least
//! the price), [`can_afford_id`] (the same for a registry index), [`buy_item`] (the whole `BuyItem`: the pre-check, then
//! `TryPurchasing`; the arrays change only when it pays).
//!
//! Registry: pristine registers one currency, `CustomCurrencyManager.Initialize` (`CustomCurrencySingleCoin(3817, 999)`, the defender
//! medals, `CustomCurrencyID.DefenderMedals` = 0). The DD2 event pays in the same medals; no other currency exists.
//!
//! What stays in `trs_ui::custom_currency` (the display): the price line, the savings draw and their constants.
//!
//! The seam (what the caller passes): the player's five item arrays as `Vec<Vec<CurrencyItem>>` (inventory 59 slots, four banks of 40
//! slots each, from the sim's item rows; the snapshot carries only the open bank's rows), the price in units, and the currency (a
//! registry index from the item's `shopSpecialCurrency`, or a [`CustomCurrency`]). Not wired to `shop_buy.rs` yet: its
//! `CustomCurrency` verdict still declines.

use std::collections::BTreeMap;

/// `CustomCurrencySystem._currencyCap` default (`999999999L`).
pub const DEFAULT_CURRENCY_CAP: i64 = 999_999_999;
/// The inventory slots `CustomCurrencyManager.BuyItem` never uses (`ignoreSlots` 58, 57, 56, 55, 54: the ammo and the mouse slot).
pub const BUY_IGNORE_INVENTORY: [usize; 5] = [58, 57, 56, 55, 54];
/// The defender medal (`CustomCurrencySingleCoin(3817, 999)` in `CustomCurrencyManager.Initialize`).
pub const DEFENDER_MEDAL_ITEM: i32 = 3817;
pub const DEFENDER_MEDAL_CAP: i64 = 999;
/// `CustomCurrencyID.DefenderMedals` after `Initialize` (the first registration, index 0).
pub const DEFENDER_MEDALS_ID: i32 = 0;

/// One item row as the rules read it (`item.type`, `item.stack`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurrencyItem {
    pub item_type: i32,
    pub stack: i32,
}

/// A slot: `Point(X, Y)` in vanilla, X the item array (0 the inventory, 1-4 the banks), Y the slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub x: usize,
    pub y: usize,
}

/// The two kinds of currency: the base `CustomCurrencySystem` (several denominations; its purchase breaks coins into the
/// copper to platinum coins, `ItemID` 71-74) and `CustomCurrencySingleCoin` (one coin item, its own draw and price text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrencyKind {
    Base,
    SingleCoin,
}

/// One custom currency: `_valuePerUnit` (coin item id to units, insertion order kept), `_currencyCap`, and its kind.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomCurrency {
    pub kind: CurrencyKind,
    pub value_per_unit: Vec<(i32, i32)>,
    pub cap: i64,
}

impl CustomCurrency {
    /// `new CustomCurrencySystem()` with no coins yet (`SetCurrencyCap` and `Include` follow).
    pub fn base(cap: i64) -> Self {
        CustomCurrency { kind: CurrencyKind::Base, value_per_unit: Vec::new(), cap }
    }

    /// `new CustomCurrencySingleCoin(coinItemID, currencyCap)`: `Include(coin, 1)` and the cap.
    pub fn single_coin(coin_item: i32, cap: i64) -> Self {
        CustomCurrency {
            kind: CurrencyKind::SingleCoin,
            value_per_unit: vec![(coin_item, 1)],
            cap,
        }
    }

    /// `CustomCurrencySystem.Include(coin, howMuchIsItWorth)`: an upsert of the value.
    pub fn include(&mut self, coin: i32, worth: i32) {
        match self.value_per_unit.iter_mut().find(|(c, _)| *c == coin) {
            Some(entry) => entry.1 = worth,
            None => self.value_per_unit.push((coin, worth)),
        }
    }

    /// `_valuePerUnit.TryGetValue(item.type)`.
    pub fn value_of(&self, item_type: i32) -> Option<i32> {
        self.value_per_unit.iter().find(|(c, _)| *c == item_type).map(|(_, v)| *v)
    }

    /// `CustomCurrencySystem.Accepts(item)`.
    pub fn accepts(&self, item_type: i32) -> bool {
        self.value_of(item_type).is_some()
    }

    /// `CountCurrency(out overFlowing, inv, ignoreSlots)`: the units of the coins in `inv`, skipping `ignore`. Returns the cap
    /// (and `true`) as soon as the running total reaches it. The product is an `int` in vanilla (unchecked), so it wraps.
    pub fn count_currency(&self, inv: &[CurrencyItem], ignore: &[usize]) -> (i64, bool) {
        let mut num: i64 = 0;
        for (i, item) in inv.iter().enumerate() {
            if ignore.contains(&i) {
                continue;
            }
            if let Some(value) = self.value_of(item.item_type) {
                num += value.wrapping_mul(item.stack) as i64;
            }
            if num >= self.cap {
                return (self.cap, true);
            }
        }
        (num, false)
    }

    /// `CombineStacks(out overFlowing, coinCounts)`: the sum, capped the same way.
    pub fn combine_stacks(&self, coin_counts: &[i64]) -> (i64, bool) {
        let mut num: i64 = 0;
        for &c in coin_counts {
            num += c;
            if num >= self.cap {
                return (self.cap, true);
            }
        }
        (num, false)
    }

    /// `GetItemExpectedPrice` (base): the store value is both the selling and the buying price.
    pub fn expected_price(store_value: i32) -> (i64, i64) {
        (store_value as i64, store_value as i64)
    }

    /// `TryPurchasing(price, inv, slotCoins, slotsEmpty, banks...)`. `inv` is the five item arrays (inventory, bank, bank2,
    /// bank3, bank4), `slot_coins` the coin slots, `empties[k]` the empty slots of array `k` (index 0 is vanilla's
    /// `slotsEmpty`). On failure the arrays are restored.
    pub fn try_purchasing(&self, price: i64, inv: &mut [Vec<CurrencyItem>], slot_coins: &mut Vec<Point>, empties: &mut [Vec<Point>; 5]) -> bool {
        match self.kind {
            CurrencyKind::Base => purchase_base(price, inv, slot_coins, empties),
            CurrencyKind::SingleCoin => purchase_single(price, inv, slot_coins, empties),
        }
    }
}
/// `CustomCurrencyManager.Initialize` and the registry `_currencies` (indices from 0, never removed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomCurrencyRegistry {
    currencies: Vec<CustomCurrency>,
}

impl CustomCurrencyRegistry {
    /// `Initialize()`: the counter restarts and the defender medals are registered first (`DefenderMedals` = 0).
    pub fn initialize() -> Self {
        let mut r = CustomCurrencyRegistry::default();
        let id = r.register(CustomCurrency::single_coin(DEFENDER_MEDAL_ITEM, DEFENDER_MEDAL_CAP));
        debug_assert_eq!(id, DEFENDER_MEDALS_ID);
        r
    }

    /// `RegisterCurrency(collection)`: the next index.
    pub fn register(&mut self, currency: CustomCurrency) -> i32 {
        self.currencies.push(currency);
        (self.currencies.len() - 1) as i32
    }

    /// `_currencies[index]`; `None` where vanilla would throw (an unknown index, such as -1).
    pub fn get(&self, index: i32) -> Option<&CustomCurrency> {
        usize::try_from(index).ok().and_then(|i| self.currencies.get(i))
    }

    /// `IsCustomCurrency(item)`: any registered currency accepts the item type.
    pub fn is_custom_currency(&self, item_type: i32) -> bool {
        self.currencies.iter().any(|c| c.accepts(item_type))
    }

    /// `GetPrices(item, out calcForSelling, out calcForBuying)` for the item's `shopSpecialCurrency`.
    pub fn prices(&self, index: i32, store_value: i32) -> Option<(i64, i64)> {
        self.get(index).map(|_| CustomCurrency::expected_price(store_value))
    }
}
fn at(inv: &mut [Vec<CurrencyItem>], p: Point) -> &mut CurrencyItem {
    &mut inv[p.x][p.y]
}

fn set_air(item: &mut CurrencyItem) {
    *item = CurrencyItem { item_type: 0, stack: 0 };
}

fn sort_y_desc(list: &mut [Point]) {
    // `DelegateMethods.CompareYReverse`: Y descending. Stable, as .NET's sort for lists up to 16 items (cross-array ties of
    // longer lists may order differently; see the status).
    list.sort_by(|a, b| b.y.cmp(&a.y));
}

fn sort_all(empties: &mut [Vec<Point>; 5]) {
    for list in empties.iter_mut() {
        sort_y_desc(list);
    }
}

fn restore(dict: &BTreeMap<Point, CurrencyItem>, inv: &mut [Vec<CurrencyItem>]) {
    for (p, v) in dict {
        *at(inv, *p) = *v;
    }
}

/// `CustomCurrencySystem.TryPurchasing` (the base): the coins of the denominations 74 to 71 are spent first, then the change
/// is made by breaking a larger coin (`k` loop) or a neighbouring denomination (`l` loop) into 100 of the smaller one.
fn purchase_base(price: i64, inv: &mut [Vec<CurrencyItem>], slot_coins: &mut Vec<Point>, empties: &mut [Vec<Point>; 5]) -> bool {
    let mut num = price;
    // `dictionary`: a slot's item before its last change; overwritten at every change, as vanilla does.
    let mut dict: BTreeMap<Point, CurrencyItem> = BTreeMap::new();
    while num > 0 {
        let mut num2: i64 = 1_000_000;
        for i in 0..4i32 {
            if num >= num2 {
                for sc in slot_coins.clone() {
                    if at(inv, sc).item_type == 74 - i {
                        let num3 = num / num2;
                        let before = *at(inv, sc);
                        dict.insert(sc, before);
                        if num3 < at(inv, sc).stack as i64 {
                            at(inv, sc).stack -= num3 as i32;
                        } else {
                            set_air(at(inv, sc));
                            empties[0].push(sc);
                        }
                        num -= num2 * (dict[&sc].stack - at(inv, sc).stack) as i64;
                    }
                }
            }
            num2 /= 100;
        }
        if num <= 0 {
            continue;
        }
        if empties[0].is_empty() {
            restore(&dict, inv);
            return false;
        }
        sort_y_desc(&mut empties[0]);
        let mut item: Option<Point> = None;
        for j in 0..inv.len() {
            let mut num2: i64 = 10_000;
            for k in 0..3i32 {
                if num >= num2 {
                    for sc in slot_coins.clone() {
                        if sc.x == j && at(inv, sc).item_type == 74 - k && at(inv, sc).stack >= 1 {
                            item = change(sc, j, 73 - k, inv, empties, &mut dict);
                            break;
                        }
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
                for sc in slot_coins.clone() {
                    if sc.x == j && at(inv, sc).item_type == 73 + l && at(inv, sc).stack >= 1 {
                        item = change(sc, j, 72 + l, inv, empties, &mut dict);
                        break;
                    }
                }
            }
            if let Some(found) = item {
                slot_coins.push(found);
                break;
            }
        }
        sort_all(empties);
        if item.is_none() {
            // Vanilla loops again here with the same `num`. No coin can be broken, so the purchase cannot finish: fail (unreachable
            // after the pre-check of `BuyItem`).
            restore(&dict, inv);
            return false;
        }
    }
    true
}

/// One change step of the base purchase: one coin of `sc` is spent (its slot is emptied when the stack runs out) and the
/// first empty slot of the target list (the array's own list for banks that have one, else `slotsEmpty`) receives `new_type`
/// with a stack of 100. Returns the receiving slot.
fn change(sc: Point, j: usize, new_type: i32, inv: &mut [Vec<CurrencyItem>], empties: &mut [Vec<Point>; 5], dict: &mut BTreeMap<Point, CurrencyItem>) -> Option<Point> {
    let target = if j >= 1 && !empties[j].is_empty() { j } else { 0 };
    at(inv, sc).stack -= 1;
    if at(inv, sc).stack <= 0 {
        set_air(at(inv, sc));
        empties[target].push(sc);
    }
    let dest = *empties[target].first()?;
    dict.insert(dest, *at(inv, dest));
    *at(inv, dest) = CurrencyItem { item_type: new_type, stack: 100 };
    empties[target].remove(0);
    Some(dest)
}

/// `CustomCurrencySingleCoin.TryPurchasing`: the coins are taken in order, each as far as the price needs; an emptied slot goes
/// to the empty list of its array. On failure the arrays are restored.
fn purchase_single(price: i64, inv: &mut [Vec<CurrencyItem>], slot_coins: &mut Vec<Point>, empties: &mut [Vec<Point>; 5]) -> bool {
    let cache: Vec<Vec<CurrencyItem>> = inv.to_vec();
    let mut num = price;
    let mut i = 0usize;
    while i < slot_coins.len() {
        let item = slot_coins[i];
        let mut num2 = num;
        let stack = at(inv, item).stack as i64;
        if stack < num2 {
            num2 = stack;
        }
        num -= num2;
        at(inv, item).stack -= num2 as i32;
        if at(inv, item).stack == 0 {
            if item.x < empties.len() {
                empties[item.x].push(item);
            }
            slot_coins.remove(i);
        } else {
            i += 1;
        }
        if num == 0 {
            break;
        }
    }
    if num != 0 {
        for (x, arr) in cache.into_iter().enumerate() {
            inv[x] = arr;
        }
        return false;
    }
    true
}

/// The pre-check of `CustomCurrencyManager.BuyItem`: the player's total in `currency` over the five arrays (the inventory without
/// the ignored slots 54..=58, then the four banks; each count and the sum capped at the currency's cap) is at least `price`.
/// A price of 0 or less is always affordable (vanilla's `total < price` test).
pub fn can_afford(currency: &CustomCurrency, price: i64, inv: &[Vec<CurrencyItem>]) -> bool {
    assert_eq!(inv.len(), 5, "BuyItem reads five item arrays: the inventory and four banks");
    let (n0, _) = currency.count_currency(&inv[0], &BUY_IGNORE_INVENTORY);
    let (n1, _) = currency.count_currency(&inv[1], &[]);
    let (n2, _) = currency.count_currency(&inv[2], &[]);
    let (n3, _) = currency.count_currency(&inv[3], &[]);
    let (n4, _) = currency.count_currency(&inv[4], &[]);
    let (total, _) = currency.combine_stacks(&[n0, n1, n2, n3, n4]);
    total >= price
}

/// [`can_afford`] for a registry index (the item's `shopSpecialCurrency`); `false` for an index vanilla would throw on.
pub fn can_afford_id(registry: &CustomCurrencyRegistry, id: i32, price: i64, inv: &[Vec<CurrencyItem>]) -> bool {
    registry.get(id).is_some_and(|c| can_afford(c, price, inv))
}

/// `CustomCurrencyManager.BuyItem(player, price, currencyIndex)`. `inv` holds the five item arrays of the player: the
/// inventory (with the ignored slots 54-58), and the four banks. Returns whether the price was paid; the arrays change only
/// when it was.
pub fn buy_item(currency: &CustomCurrency, price: i64, inv: &mut [Vec<CurrencyItem>]) -> bool {
    if !can_afford(currency, price, inv) {
        return false;
    }
    let ignored = |j: usize, k: usize| j == 0 && BUY_IGNORE_INVENTORY.contains(&k);
    let mut slot_coins = Vec::new();
    for j in 0..5 {
        for k in 0..inv[j].len() {
            if !ignored(j, k) && currency.accepts(inv[j][k].item_type) {
                slot_coins.push(Point { x: j, y: k });
            }
        }
    }
    let mut empties: [Vec<Point>; 5] = Default::default();
    for (j, list) in empties.iter_mut().enumerate() {
        // `FindEmptySlots`: from the last slot down.
        for k in (0..inv[j].len()).rev() {
            if !ignored(j, k) && (inv[j][k].item_type == 0 || inv[j][k].stack == 0) {
                list.push(Point { x: j, y: k });
            }
        }
    }
    currency.try_purchasing(price, inv, &mut slot_coins, &mut empties)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coin(t: i32, stack: i32) -> CurrencyItem {
        CurrencyItem { item_type: t, stack }
    }

    fn air() -> CurrencyItem {
        coin(0, 0)
    }

    fn base_coins() -> CustomCurrency {
        let mut c = CustomCurrency::base(DEFAULT_CURRENCY_CAP);
        c.include(71, 1);
        c.include(72, 100);
        c.include(73, 10_000);
        c.include(74, 1_000_000);
        c
    }

    /// The five arrays of a player: inventory of `inv_len` slots and four banks of 40 slots, all empty.
    fn arrays(inv_len: usize) -> Vec<Vec<CurrencyItem>> {
        vec![vec![air(); inv_len], vec![air(); 40], vec![air(); 40], vec![air(); 40], vec![air(); 40]]
    }

    #[test]
    fn the_medal_registry_has_the_defender_medals_at_index_zero() {
        let r = CustomCurrencyRegistry::initialize();
        let c = r.get(DEFENDER_MEDALS_ID).unwrap();
        assert_eq!(c.value_per_unit, vec![(3817, 1)]);
        assert_eq!(c.cap, 999);
        assert!(r.is_custom_currency(3817));
        assert!(!r.is_custom_currency(74));
        assert!(r.get(1).is_none());
        assert!(r.get(-1).is_none());
        assert_eq!(r.prices(0, 50), Some((50, 50)));
        assert_eq!(r.prices(7, 50), None);
    }

    #[test]
    fn include_is_an_upsert_and_count_skips_the_ignored_slots() {
        let mut c = CustomCurrency::base(1000);
        c.include(71, 1);
        c.include(71, 2);
        assert_eq!(c.value_per_unit, vec![(71, 2)]);
        let inv = vec![coin(71, 5), coin(71, 3), air()];
        assert_eq!(c.count_currency(&inv, &[]), (16, false));
        assert_eq!(c.count_currency(&inv, &[1]), (10, false));
    }

    #[test]
    fn counting_and_combining_stop_at_the_cap() {
        let medal = CustomCurrency::single_coin(3817, 999);
        let inv = vec![coin(3817, 600), coin(3817, 600)];
        assert_eq!(medal.count_currency(&inv, &[]), (999, true));
        assert_eq!(medal.combine_stacks(&[400, 400]), (800, false));
        assert_eq!(medal.combine_stacks(&[400, 600]), (999, true));
    }

    #[test]
    fn a_single_coin_purchase_takes_the_coins_in_order_and_empties_a_slot() {
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut inv = vec![vec![coin(3817, 3), coin(3817, 4), air()]];
        let mut slots = vec![Point { x: 0, y: 0 }, Point { x: 0, y: 1 }];
        let mut empties: [Vec<Point>; 5] = Default::default();
        assert!(medal.try_purchasing(5, &mut inv, &mut slots, &mut empties));
        // Vanilla's single-coin purchase only lowers the stack: the emptied slot keeps its type with stack 0 (an empty slot
        // for the rules, which test the stack as well).
        assert_eq!(inv[0][0], coin(3817, 0));
        assert_eq!(inv[0][1], coin(3817, 2));
        assert_eq!(empties[0], vec![Point { x: 0, y: 0 }]);
        assert_eq!(slots, vec![Point { x: 0, y: 1 }]);
    }

    #[test]
    fn a_single_coin_purchase_that_cannot_be_paid_restores_every_array() {
        let medal = CustomCurrency::single_coin(3817, 999);
        let before = vec![vec![coin(3817, 3), coin(3817, 4)], vec![coin(3817, 1)]];
        let mut inv = before.clone();
        let mut slots = vec![Point { x: 0, y: 0 }, Point { x: 0, y: 1 }, Point { x: 1, y: 0 }];
        let mut empties: [Vec<Point>; 5] = Default::default();
        assert!(!medal.try_purchasing(10, &mut inv, &mut slots, &mut empties));
        assert_eq!(inv, before);
    }

    #[test]
    fn buy_item_takes_medals_from_a_bank_and_ignores_the_ammo_slots() {
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut inv = arrays(59);
        inv[1][3] = coin(3817, 5);
        assert!(buy_item(&medal, 3, &mut inv));
        assert_eq!(inv[1][3], coin(3817, 2));
        assert_eq!(inv[0], arrays(59)[0]);

        let mut ammo = arrays(59);
        ammo[0][54] = coin(3817, 9);
        let before = ammo.clone();
        assert!(!buy_item(&medal, 1, &mut ammo));
        assert_eq!(ammo, before);
    }

    #[test]
    fn a_base_purchase_breaks_a_platinum_coin_for_the_change() {
        // 1,500,000 copper paid with two platinum coins: one platinum is spent in full and the change (50 gold) is made
        // from the first empty slot taken in the descending order (slot 9), which then pays the rest.
        let c = base_coins();
        let mut inv = arrays(10);
        inv[0][0] = coin(74, 2);
        assert!(buy_item(&c, 1_500_000, &mut inv));
        assert_eq!(inv[0][0], air());
        assert_eq!(inv[0][9], coin(73, 50));
    }

    #[test]
    fn a_base_purchase_without_the_money_leaves_the_arrays_alone() {
        let c = base_coins();
        let mut inv = arrays(10);
        inv[0][0] = coin(74, 1);
        let before = inv.clone();
        assert!(!buy_item(&c, 2_000_000, &mut inv));
        assert_eq!(inv, before);
    }

    #[test]
    fn can_afford_counts_the_inventory_and_the_four_banks_without_the_ignored_slots() {
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut inv = arrays(59);
        assert!(can_afford(&medal, 0, &inv), "a price of 0 is free");
        assert!(!can_afford(&medal, 1, &inv));
        inv[0][2] = coin(3817, 2);
        inv[1][0] = coin(3817, 3);
        inv[4][39] = coin(3817, 5);
        assert!(can_afford(&medal, 10, &inv));
        assert!(!can_afford(&medal, 11, &inv));
        inv[0][54] = coin(3817, 90);
        inv[0][58] = coin(3817, 90);
        assert!(!can_afford(&medal, 11, &inv), "the ammo and mouse slots do not count");
    }

    #[test]
    fn can_afford_is_capped_at_the_currency_cap() {
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut inv = arrays(59);
        inv[0][0] = coin(3817, 700);
        inv[1][0] = coin(3817, 700);
        assert!(can_afford(&medal, 999, &inv));
        assert!(!can_afford(&medal, 1000, &inv), "the total is capped at 999");
    }

    #[test]
    fn can_afford_by_registry_id() {
        let r = CustomCurrencyRegistry::initialize();
        let mut inv = arrays(59);
        inv[2][5] = coin(3817, 4);
        assert!(can_afford_id(&r, DEFENDER_MEDALS_ID, 4, &inv));
        assert!(!can_afford_id(&r, DEFENDER_MEDALS_ID, 5, &inv));
        assert!(!can_afford_id(&r, 1, 0, &inv), "an unknown currency is never affordable");
        assert!(!can_afford_id(&r, -1, 0, &inv));
        inv[2][5] = coin(74, 100);
        assert!(!can_afford_id(&r, DEFENDER_MEDALS_ID, 1, &inv), "platinum is not a medal");
    }

    #[test]
    fn buy_item_pays_the_price_can_afford_accepts() {
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut inv = arrays(59);
        inv[0][0] = coin(3817, 4);
        assert!(can_afford(&medal, 4, &inv) && buy_item(&medal, 4, &mut inv));
        assert_eq!(inv[0][0].stack, 0);
        assert!(!can_afford(&medal, 1, &inv) && !buy_item(&medal, 1, &mut inv));
    }
}
