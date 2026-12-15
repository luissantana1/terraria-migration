//! Value and rarity arithmetic (plans/59 step 4; pristine Item.cs 49428-49440 `buyPrice`/`sellPrice`, 49913-49920
//! `GetStoreValue`, 49904-49911 `OnPurchase`, and the rarity updates in `Prefix`). The popup colours
//! (`GetPopupRarityColor`, `GetPhaseColor`) are presentation and stay managed.

/// `Item.buyPrice(platinum, gold, silver, copper)`: the sum in copper units. Int arithmetic wraps, as unchecked C# does.
pub fn buy_price(platinum: i32, gold: i32, silver: i32, copper: i32) -> i32 {
    copper
        .wrapping_add(silver.wrapping_mul(100))
        .wrapping_add(gold.wrapping_mul(100).wrapping_mul(100))
        .wrapping_add(platinum.wrapping_mul(100).wrapping_mul(100).wrapping_mul(100))
}

/// `Item.sellPrice(...)`: the buy price times five.
pub fn sell_price(platinum: i32, gold: i32, silver: i32, copper: i32) -> i32 {
    buy_price(platinum, gold, silver, copper).wrapping_mul(5)
}

/// `Item.GetStoreValue()`: the custom shop price when the item has one (`shopCustomPrice`, a nullable the record does
/// not hold, so the caller passes it), else `value`.
pub fn store_value(custom_price: Option<i32>, value: i32) -> i32 {
    custom_price.unwrap_or(value)
}

/// `Player.GetItemExpectedPrice` (pristine Player.cs 35707-35745) for `calcForBuying`, no custom currency: `store_value` is
/// `Item.GetStoreValue()`, `discount` is `discountAvailable`, `price_adjustment` `currentShoppingSettings.PriceAdjustment`.
/// The discount (0.8, truncated) skips a buy-once item; buy-once is divided by 5 after the adjustment, minimum 1 for a non-zero
/// store value. `Math.Round` ties to even. Shared by the UI's tooltip and the sim's buy validation (plan 70 8d5c-1, 8d5c-2).
pub fn shop_buy_price(store_value: i32, buy_once: bool, discount: bool, price_adjustment: f32) -> i64 {
    let mut buying = store_value;
    if discount && !buy_once {
        buying = (buying as f32 * 0.8) as i32;
    }
    let mut price: i64 = if buy_once {
        (buying as f32 / price_adjustment).round_ties_even() as i64
    } else {
        (buying as f32 * price_adjustment).round_ties_even() as i64
    };
    if buy_once {
        price /= 5;
        if store_value != 0 && price < 1 {
            price = 1;
        }
    }
    price
}

/// The `rare` update that `Item.Prefix` applies from the prefix's value factor `num2` (Item.cs 580-595), then the clamp
/// to [-1, 11] when `rare` is above -11.
pub fn prefix_rarity(rare: i32, num2: f32) -> i32 {
    let n2 = num2 as f64;
    let mut r = if n2 >= 1.2 {
        rare + 2
    } else if n2 >= 1.05 {
        rare + 1
    } else if n2 <= 0.8 {
        rare - 2
    } else if n2 <= 0.95 {
        rare - 1
    } else {
        rare
    };
    if r > -11 {
        if r < -1 {
            r = -1;
        }
        if r > 11 {
            r = 11;
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_follow_the_copper_units() {
        assert_eq!(buy_price(0, 0, 0, 1), 1);
        assert_eq!(buy_price(0, 1, 0, 0), 10_000);
        assert_eq!(buy_price(1, 0, 0, 0), 1_000_000);
        // sellPrice(0, 1) = 5 * 10000 = 50000 (the shadow orb value, pristine shadowOrbPrice's sibling).
        assert_eq!(sell_price(0, 1, 0, 0), 50_000);
        assert_eq!(sell_price(0, 0, 5, 0), 2_500);
    }

    #[test]
    fn store_value_prefers_the_custom_price() {
        assert_eq!(store_value(Some(7), 100), 7);
        assert_eq!(store_value(None, 100), 100);
    }

    #[test]
    fn prefix_rarity_steps_and_clamps() {
        assert_eq!(prefix_rarity(0, 1.2), 2);
        // 1.05f as a double is 1.04999995, below the literal 1.05: pristine's comparison is on the double, so a
        // factor of exactly 1.05f takes no step. 1.1f does.
        assert_eq!(prefix_rarity(0, 1.05f32), 0);
        assert_eq!(prefix_rarity(0, 1.1f32), 1);
        assert_eq!(prefix_rarity(0, 1.0), 0);
        // 0.8 gives -2, and the clamp (rare > -11 and rare < -1) brings it to -1.
        assert_eq!(prefix_rarity(0, 0.8), -1);
        assert_eq!(prefix_rarity(0, 0.95), -1);
        // Clamp to [-1, 11] when above -11.
        assert_eq!(prefix_rarity(10, 1.2), 11);
        assert_eq!(prefix_rarity(-2, 0.8), -1);
        // The clamp tests the updated value: -11 + 2 = -9 is above -11, so it clamps to -1.
        assert_eq!(prefix_rarity(-11, 1.2), -1);
        // Only a value that is still at or below -11 after the update is left alone. A factor of 0.8f is a double
        // slightly above 0.8, so it takes the -1 step, not the -2 one: -13 - 1 = -14.
        assert_eq!(prefix_rarity(-13, 0.8f32), -14);
    }
}
