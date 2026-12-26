//! Plan 70 8d6d (decisions 85-87, 89-91): the reforge click, local command kind 12 (`PLAYER_LOCAL_CMD_REFORGE`), entry 906
//! (`PLAYER_ENTRY_REFORGE`, unit 56). The pristine click is the reforge button of `Main.DrawInventory` (Main.cs 42527-42560):
//! `mouseLeftRelease && mouseLeft && reforgeCooldown <= 0 && player.BuyItem(price)` runs `ReforgeItemInReforgeSlot` (Main.cs 42796).
//! The click reads no pending-inventory-actions flag (re-checked 2026-12-15 against pristine, plan 70 "8d6d2 status").
//! The price is `reforgeItem.value * stack` (x 0.8 with `discountAvailable`, x `PriceAdjustment`, / 3), computed on the client
//! (decision 91: the sim trusts the sender's price).
//!
//! Decision 90 (CALL op 14, `SLOT_FX_REFORGE_APPLY`, approved): the native side removes the coins (`BuyItem`, via
//! `shop_buy::pay_price` over `shop_coins::buy_item`), writes the rows, and then yields op 14. The managed executor runs the
//! prefix roll and the effects of `ReforgeItemInReforgeSlot` and never charges again. Decision 86 holds: the managed game rolls
//! the prefix (`Main.rand`); the sim does not see the reforge slot (decision 87).
//!
//! Command layout: `ints[0]` the price's low 32 bits, `ints[1]` its high 32 bits (the price is an `i64`; a negative high word
//! declines), `ints[2]` the facts word [`ReforgeWord`]: bit 0 the reforge menu is open (`InReforgeMenu`, a sender fact: the sim
//! does not have `talkNPC`), bit 1 `reforgeCooldown <= 0`; bits 2..31 reserved (must be 0; a negative word declines). The sender
//! sends a record only for a click the managed gate accepts (the mouse state is not in the word), and only with a reforge item
//! in the slot (`price > 0`, or the free case with `price == 0`).
//!
//! Output: DONE after the op 14 call (no operands). Declines write nothing (the managed reforge runs).

/// The facts word `ints[2]` (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReforgeWord {
    /// `InReforgeMenu` (the managed draw's flag; `talkNPC`, `InGuideCraftMenu` and the chest checks are folded in by the sender).
    pub menu_open: bool,
    /// `reforgeCooldown <= 0`.
    pub cooldown_ready: bool,
}

impl ReforgeWord {

    /// The word for these facts (the inverse of [`ReforgeWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.menu_open as i32) | ((self.cooldown_ready as i32) << 1)
    }
}

/// The price from its two words; `None` when the high word is negative (the price is never negative).
pub fn price_of(low: i32, high: i32) -> Option<i64> {
    if high < 0 {
        return None;
    }
    Some(((high as i64) << 32) | (low as u32 as i64))
}

/// The two words of a price (the inverse of [`price_of`] for a non-negative price).
pub fn price_words(price: i64) -> (i32, i32) {
    (price as u32 as i32, (price >> 32) as i32)
}

#[cfg(test)]
mod reforge_tests {
    use super::*;

    #[test]
    fn the_price_splits_into_two_words_and_a_negative_high_word_declines() {
        for p in [0_i64, 1, 99, 0xFFFF_FFFF, 0x1_0000_0000, 5_000_000_000, i64::MAX] {
            let (lo, hi) = price_words(p);
            assert_eq!(price_of(lo, hi), Some(p), "price {p} round-trips");
        }
        assert_eq!(price_of(0, -1), None, "a negative price is malformed");
    }

}
