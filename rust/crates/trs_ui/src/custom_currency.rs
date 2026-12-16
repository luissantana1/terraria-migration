//! Custom currencies (plan 70, 8g10c): the rules and the draws of pristine `GameContent/UI/CustomCurrencySystem.cs` (272),
//! `CustomCurrencyManager.cs` (148) and `CustomCurrencySingleCoin.cs` (108).
//!
//! The rules are pure functions over item rows: a coin is a `CoinItem` (type and stack), an empty slot has type 0 (the stack
//! of an empty slot is never read by these rules). `CustomCurrencyManager.BuyItem` is the purchase: decision 130 (G10) says it
//! is the 8d5 shop command, not a new one, so the sim-side wiring is not here (see the 8g10c status). The savings draw reads
//! the bank counts from the caller and keeps the coin animation in `CoinSlotState::custom` (vanilla `CoinSlot.Custom`).
//!
//! Registry: pristine registers one currency, `CustomCurrencyManager.Initialize` (`CustomCurrencySingleCoin(3817, 999)`, the
//! defender medals, `CustomCurrencyID.DefenderMedals` = 0). The DD2 event pays in the same medals; no other currency exists.
//! Localized strings come as caller values (`Lang.tip[50]`, `Currency.DefenderMedals_PriceText`).

use std::collections::BTreeMap;

use trs_render::ui::{Dst, UiBatch, UiError};

use crate::coin::{CoinItem, CoinSlotState};
use crate::draw::{color_mul, Assets};
use crate::in_game_popups::centered_rect;
use crate::popup_text::measure_mouse_text;
use crate::textdraw::{draw_border_string_four_way, FontId, TextFonts};

/// `CustomCurrencySystem._currencyCap` default (`999999999L`).
pub const DEFAULT_CURRENCY_CAP: i64 = 999_999_999;
/// The inventory slots `CustomCurrencyManager.BuyItem` never uses (`ignoreSlots` 58, 57, 56, 55, 54: the ammo and the mouse slot).
pub const BUY_IGNORE_INVENTORY: [usize; 5] = [58, 57, 56, 55, 54];
/// The defender medal (`CustomCurrencySingleCoin(3817, 999)` in `CustomCurrencyManager.Initialize`).
pub const DEFENDER_MEDAL_ITEM: i32 = 3817;
pub const DEFENDER_MEDAL_CAP: i64 = 999;
/// `CustomCurrencyID.DefenderMedals` after `Initialize` (the first registration, index 0).
pub const DEFENDER_MEDALS_ID: i32 = 0;
/// `CustomCurrencySingleCoin` defaults: `CurrencyDrawScale`, `CurrencyTextKey`, `CurrencyTextColor` (240, 100, 120).
pub const DEFENDER_MEDAL_DRAW_SCALE: f32 = 0.8;
pub const DEFENDER_MEDAL_TEXT_KEY: &str = "Currency.DefenderMedals_PriceText";
pub const DEFENDER_MEDAL_TEXT_COLOUR: [u8; 4] = [240, 100, 120, 255];

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// A slot: `Point(X, Y)` in vanilla, X the item array (0 the inventory, 1-4 the banks), Y the slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub x: usize,
    pub y: usize,
}

/// The two kinds of currency: the base `CustomCurrencySystem` (several denominations; its purchase breaks coins into the
/// copper to platinum coins, `ItemID` 71-74) and `CustomCurrencySingleCoin` (one coin item, its own draw and price text).
#[derive(Clone, Debug, PartialEq)]
pub enum CurrencyKind {
    Base,
    SingleCoin { draw_scale: f32, text_key: &'static str, text_colour: [u8; 4] },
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
            kind: CurrencyKind::SingleCoin { draw_scale: DEFENDER_MEDAL_DRAW_SCALE, text_key: DEFENDER_MEDAL_TEXT_KEY, text_colour: DEFENDER_MEDAL_TEXT_COLOUR },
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
    pub fn count_currency(&self, inv: &[CoinItem], ignore: &[usize]) -> (i64, bool) {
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

    /// `GetPriceText(lines, ref currentLine, price)`: the price line of the single coin currency, `[c/RRGGBB:...]` with the
    /// colour `CurrencyTextColor * (mouseTextColor / 255f)` (truncated, decision 98). `tip50` is `Lang.tip[50]`, `currency_text`
    /// the localized `CurrencyTextKey`. The base currency adds no line.
    pub fn price_text(&self, mouse_text_colour: u8, tip50: &str, currency_text: &str, price: i64) -> Option<String> {
        match &self.kind {
            CurrencyKind::Base => None,
            CurrencyKind::SingleCoin { text_colour, .. } => {
                let c = color_mul(*text_colour, mouse_text_colour as f32 / 255.0);
                Some(format!("[c/{:02X}{:02X}{:02X}:{} {} {}]", c[0], c[1], c[2], tip50, price, currency_text))
            }
        }
    }

    /// `TryPurchasing(price, inv, slotCoins, slotsEmpty, banks...)`. `inv` is the five item arrays (inventory, bank, bank2,
    /// bank3, bank4), `slot_coins` the coin slots, `empties[k]` the empty slots of array `k` (index 0 is vanilla's
    /// `slotsEmpty`). On failure the arrays are restored.
    pub fn try_purchasing(&self, price: i64, inv: &mut [Vec<CoinItem>], slot_coins: &mut Vec<Point>, empties: &mut [Vec<Point>; 5]) -> bool {
        match self.kind {
            CurrencyKind::Base => purchase_base(price, inv, slot_coins, empties),
            CurrencyKind::SingleCoin { .. } => purchase_single(price, inv, slot_coins, empties),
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

fn at(inv: &mut [Vec<CoinItem>], p: Point) -> &mut CoinItem {
    &mut inv[p.x][p.y]
}

fn set_air(item: &mut CoinItem) {
    *item = CoinItem { item_type: 0, stack: 0 };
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

fn restore(dict: &BTreeMap<Point, CoinItem>, inv: &mut [Vec<CoinItem>]) {
    for (p, v) in dict {
        *at(inv, *p) = *v;
    }
}

/// `CustomCurrencySystem.TryPurchasing` (the base): the coins of the denominations 74 to 71 are spent first, then the change
/// is made by breaking a larger coin (`k` loop) or a neighbouring denomination (`l` loop) into 100 of the smaller one.
fn purchase_base(price: i64, inv: &mut [Vec<CoinItem>], slot_coins: &mut Vec<Point>, empties: &mut [Vec<Point>; 5]) -> bool {
    let mut num = price;
    // `dictionary`: a slot's item before its last change; overwritten at every change, as vanilla does.
    let mut dict: BTreeMap<Point, CoinItem> = BTreeMap::new();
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
fn change(sc: Point, j: usize, new_type: i32, inv: &mut [Vec<CoinItem>], empties: &mut [Vec<Point>; 5], dict: &mut BTreeMap<Point, CoinItem>) -> Option<Point> {
    let target = if j >= 1 && !empties[j].is_empty() { j } else { 0 };
    at(inv, sc).stack -= 1;
    if at(inv, sc).stack <= 0 {
        set_air(at(inv, sc));
        empties[target].push(sc);
    }
    let dest = *empties[target].first()?;
    dict.insert(dest, *at(inv, dest));
    *at(inv, dest) = CoinItem { item_type: new_type, stack: 100 };
    empties[target].remove(0);
    Some(dest)
}

/// `CustomCurrencySingleCoin.TryPurchasing`: the coins are taken in order, each as far as the price needs; an emptied slot goes
/// to the empty list of its array. On failure the arrays are restored.
fn purchase_single(price: i64, inv: &mut [Vec<CoinItem>], slot_coins: &mut Vec<Point>, empties: &mut [Vec<Point>; 5]) -> bool {
    let cache: Vec<Vec<CoinItem>> = inv.to_vec();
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

/// `CustomCurrencyManager.BuyItem(player, price, currencyIndex)`. `inv` holds the five item arrays of the player: the
/// inventory (with the ignored slots 54-58), and the four banks. Returns whether the price was paid; the arrays change only
/// when it was.
pub fn buy_item(currency: &CustomCurrency, price: i64, inv: &mut [Vec<CoinItem>]) -> bool {
    assert_eq!(inv.len(), 5, "BuyItem reads five item arrays: the inventory and four banks");
    let (n0, _) = currency.count_currency(&inv[0], &BUY_IGNORE_INVENTORY);
    let (n1, _) = currency.count_currency(&inv[1], &[]);
    let (n2, _) = currency.count_currency(&inv[2], &[]);
    let (n3, _) = currency.count_currency(&inv[3], &[]);
    let (n4, _) = currency.count_currency(&inv[4], &[]);
    let (total, _) = currency.combine_stacks(&[n0, n1, n2, n3, n4]);
    if total < price {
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

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn half_origin(size: [u32; 2]) -> [f32; 2] {
    [size[0] as f32 / 2.0, size[1] as f32 / 2.0]
}

/// `CustomCurrencyManager.DrawSavings(sb, currencyIndex, shopx, shopy, horizontal)`. `counts` are the bank counts
/// `[bank, bank2, bank3, bank4]` (`CountCurrency` of each, the caller's); nothing is drawn when their combined total is 0.
/// `label` is `Lang.inter[66]` ("Savings"). The coin animation is `coins.custom` (the single coin's `DrawSavingsMoney`).
#[allow(clippy::too_many_arguments)]
pub fn draw_savings(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    currency: &CustomCurrency,
    counts: [i64; 4],
    label: &str,
    shopx: f32,
    shopy: f32,
    horizontal: bool,
    mouse_text_colour: u8,
    coins: &mut CoinSlotState,
) -> Result<(), UiError> {
    let (total, _) = currency.combine_stacks(&counts);
    if total <= 0 {
        return Ok(());
    }
    let [num, num2, num3, num4] = counts;
    // The four bank icons: bank4 (4076) at (96, 50), bank3 (3813) and bank2 (346) at (80, 50), bank (87) at (70, 60); each
    // drawn at 0.65 of its size, centred (`Utils.CenteredRectangle`).
    for (item, shown, dx, dy) in [(4076, num4 > 0, 96.0f32, 50.0f32), (3813, num3 > 0, 80.0, 50.0), (346, num2 > 0, 80.0, 50.0), (87, num > 0, 70.0, 60.0)] {
        if shown {
            let tex = assets.get(&format!("Images/Item_{item}"));
            let size = [tex.size[0] as f32 * 0.65, tex.size[1] as f32 * 0.65];
            let r = centered_rect([shopx + dx, shopy + dy], size);
            batch.draw_rect(tex.id, tex.size, None, [r.x, r.y, r.width, r.height], WHITE)?;
        }
    }
    let white_mouse = color_mul(WHITE, mouse_text_colour as f32 / 255.0);
    draw_border_string_four_way(batch, fonts, FontId::MouseText, &u16s(label), shopx, shopy + 40.0, white_mouse, BLACK, [0.0, 0.0], 1.0)?;
    draw_savings_money(batch, assets, fonts, currency, label, shopx, shopy, total, horizontal, coins)
}

/// `CustomCurrencySingleCoin.DrawSavingsMoney` (the base currency draws nothing here): the coin at the savings place and its
/// count. Horizontal: after the label; vertical: under the icons, the count moves 6 left above 99.
#[allow(clippy::too_many_arguments)]
fn draw_savings_money(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, currency: &CustomCurrency, label: &str, shopx: f32, shopy: f32, total: i64, horizontal: bool, coins: &mut CoinSlotState) -> Result<(), UiError> {
    let CurrencyKind::SingleCoin { draw_scale, .. } = currency.kind else {
        return Ok(());
    };
    let Some(&(coin, _)) = currency.value_per_unit.first() else {
        return Ok(());
    };
    // `CoinSlot.UpdateCustom(num, (int)totalCoins, out drawState)`.
    let st = coins.update_custom(coin, total as i32);
    let tex = assets.get(&format!("Images/Item_{coin}"));
    let origin = half_origin(tex.size);
    let total_text = total.to_string();
    let (white, black) = (WHITE, BLACK);
    if horizontal {
        let label_w = measure_mouse_text(fonts, label)[0];
        let pos = [shopx + label_w + 45.0, shopy + 50.0 - st.coin_y_offset];
        batch.draw(tex.id, tex.size, None, Dst::Pos(pos), white, 0.0, origin, [draw_scale; 2], 0, 0.0)?;
        draw_border_string_four_way(batch, fonts, FontId::ItemStack, &u16s(&total_text), pos[0] - 11.0, pos[1], white, black, [0.3, 0.3], 0.75 * st.stack_text_scale)?;
    } else {
        let shift = if total > 99 { -6.0f32 } else { 0.0 };
        let pos = [shopx + 11.0, shopy + 75.0 - st.coin_y_offset];
        batch.draw(tex.id, tex.size, None, Dst::Pos(pos), white, 0.0, origin, [draw_scale; 2], 0, 0.0)?;
        draw_border_string_four_way(batch, fonts, FontId::ItemStack, &u16s(&total_text), shopx + shift, shopy + 75.0, white, black, [0.3, 0.3], 0.75 * st.stack_text_scale)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coin(t: i32, stack: i32) -> CoinItem {
        CoinItem { item_type: t, stack }
    }

    fn air() -> CoinItem {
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
    fn arrays(inv_len: usize) -> Vec<Vec<CoinItem>> {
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
    fn the_price_line_uses_the_truncated_colour() {
        let medal = CustomCurrency::single_coin(3817, 999);
        // 128 / 255: 240 -> 120 (0x78), 100 -> 50 (0x32), 120 -> 60 (0x3C).
        assert_eq!(medal.price_text(128, "Price:", "Defender Medals", 5).unwrap(), "[c/78323C:Price: 5 Defender Medals]");
        assert_eq!(medal.price_text(255, "Price:", "Defender Medals", 5).unwrap(), "[c/F06478:Price: 5 Defender Medals]");
        assert_eq!(base_coins().price_text(255, "Price:", "x", 5), None);
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        for name in ["Images/Item_4076", "Images/Item_3813", "Images/Item_346", "Images/Item_87", "Images/Item_3817"] {
            a.add(name, 20, 20);
        }
        a
    }

    fn empty_fonts(a: &mut Assets) -> std::rc::Rc<TextFonts> {
        use std::collections::HashMap;
        let glyph = a.add("Images/UI/Glyphs_0", 1, 1);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                crate::textdraw::FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).unwrap();
        b
    }

    fn textures(b: &UiBatch) -> Vec<Dst> {
        b.calls()
            .iter()
            .filter_map(|c| match c {
                trs_render::ui::UiCall::Texture { dst, .. } => Some(*dst),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_vertical_savings_draw_has_the_bank_icons_then_the_medal() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut coins = CoinSlotState::default();
        let mut b = begun();
        draw_savings(&mut b, &a, &fonts, &medal, [2, 0, 0, 1], "Savings", 100.0, 200.0, false, 255, &mut coins).unwrap();
        let dsts = textures(&b);
        // The void vault icon (bank4) and the piggy icon (bank), then the medal at (shopx + 11, shopy + 75 - offset).
        assert_eq!(dsts.len(), 3);
        let mut expect = coins.clone();
        let st = expect.update_custom(3817, 3);
        assert_eq!(dsts[2], Dst::Pos([111.0, 275.0 - st.coin_y_offset]));
        assert!(coins.custom.contains_key(&3817));
    }

    #[test]
    fn nothing_is_drawn_for_an_empty_savings() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut coins = CoinSlotState::default();
        let mut b = begun();
        draw_savings(&mut b, &a, &fonts, &medal, [0, 0, 0, 0], "Savings", 0.0, 0.0, true, 255, &mut coins).unwrap();
        assert!(textures(&b).is_empty());
        assert!(coins.custom.is_empty());
    }

    #[test]
    fn the_base_savings_draw_has_no_coin() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let mut coins = CoinSlotState::default();
        let mut b = begun();
        draw_savings(&mut b, &a, &fonts, &base_coins(), [1, 0, 0, 0], "Savings", 0.0, 0.0, true, 255, &mut coins).unwrap();
        assert_eq!(textures(&b).len(), 1);
        assert!(coins.custom.is_empty());
    }
}
