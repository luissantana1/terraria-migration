//! Plan 70 8d6d (decisions 85-87 and 89): the reforge click, local command kind 12 (`PLAYER_LOCAL_CMD_REFORGE`), entry 906
//! (`PLAYER_ENTRY_REFORGE`, unit 56). The pristine click is the reforge button of `Main.DrawInventory` (Main.cs 42527-42560):
//! the price is `reforgeItem.value * stack` (x 0.8 with `discountAvailable`, x `PriceAdjustment`, / 3), and the click
//! `mouseLeftRelease && mouseLeft && reforgeCooldown <= 0 && player.BuyItem(price)` runs `ReforgeItemInReforgeSlot`
//! (Main.cs 42796: `ResetPrefix`, `Prefix(-2)`, popups, particles and sounds; managed).
//!
//! Decision 87: the reforge slot stays managed, so the sim cannot see the item. The sender computes the price and passes it.
//! Decision 86: the managed game rolls the prefix. The sim validates the click, the menu state visible to it, the cooldown
//! flag and the affordability (the coins of `shop_buy_coins`).
//!
//! VALIDATION SUBSET: every verdict declines (the entry writes nothing; the managed reforge runs). The native coin removal
//! (`BuyItem`) and the managed prefix roll need CALL op 14 (`SLOT_FX_REFORGE_APPLY`), which is NOT approved: it is only proposed
//! in plan 70 ("8d6d status"). [`ReforgeVerdict::AffordableNeedsApply`] is the one verdict that would need it.
//!
//! Command layout: `ints[0]` the price's low 32 bits, `ints[1]` its high 32 bits (the price is an `i64`; a negative high word
//! declines), `ints[2]` the facts word [`ReforgeWord`]: bit 0 the reforge menu is open (`InReforgeMenu`, a sender fact: the sim
//! does not have `talkNPC`), bit 1 `reforgeCooldown <= 0`, bit 2 `LocalPlayerHasPendingInventoryActions()`; bits 3..31 reserved
//! (must be 0; a negative word declines). The sender sends a record only for a click the managed gate accepts (the mouse state is
//! not in the word), and only with a reforge item in the slot (`price > 0` then).
//!
//! Output: [`PLAYER_ERR_DECLINED`] for every verdict in this subset.

use super::*;
use crate::player::shop_buy::owner_coins;

/// The facts word `ints[2]` (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReforgeWord {
    /// `InReforgeMenu` (the managed draw's flag; `talkNPC`, `InGuideCraftMenu` and the chest checks are folded in by the sender).
    pub menu_open: bool,
    /// `reforgeCooldown <= 0`.
    pub cooldown_ready: bool,
    /// `Main.LocalPlayerHasPendingInventoryActions()`.
    pub pending: bool,
}

/// The reserved bits of the facts word: 3..31.
const REFORGE_WORD_RESERVED: i32 = !0b111;

impl ReforgeWord {
    /// Decodes the word; `None` for a negative word or any reserved bit set.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & REFORGE_WORD_RESERVED != 0 {
            return None;
        }
        Some(Self { menu_open: word & 1 != 0, cooldown_ready: (word >> 1) & 1 != 0, pending: (word >> 2) & 1 != 0 })
    }

    /// The word for these facts (the inverse of [`ReforgeWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.menu_open as i32) | ((self.cooldown_ready as i32) << 1) | ((self.pending as i32) << 2)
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

/// The entry arguments (`PLAYER_ENTRY_REFORGE`) of a kind 12 record: the three ints as they are.
pub fn reforge_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

/// What the verdict reads. `price` and `word` are `None` when the record is malformed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReforgeFacts {
    pub price: Option<i64>,
    pub word: Option<ReforgeWord>,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// `Player.chest` (the reforge menu closes when a chest is open).
    pub chest: i32,
    /// `Main.npcShop` (the reforge menu closes when a shop is open).
    pub npc_shop: i32,
    /// The coins `Player.BuyItem` can spend ([`owner_coins`]).
    pub coins: i64,
}

/// The verdict for one reforge click. Every variant declines in this subset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReforgeVerdict {
    /// The price words or the facts word are malformed (a negative price, a negative or reserved word).
    Malformed,
    /// `Main.netMode != 0`: declined, as the craft does (decision 75); the multiplayer path stays managed.
    Multiplayer,
    /// Pending inventory actions. Conservative: the pristine reforge button does not read this flag. Re-check when native.
    Pending,
    /// The reforge menu is not open (the sender's flag is clear, a chest is open, or a shop is open): no click.
    MenuClosed,
    /// `reforgeCooldown > 0`: the click is ignored (the 60-tick cooldown after a top-tier reforge).
    Cooldown,
    /// The price is 0. Pristine `BuyItem(0)` succeeds and reforges for free; the free path is not ported, so it declines.
    ZeroPrice,
    /// `Player.BuyItem` fails: the coins the owner has are below the price (`CoinsCombineStacks` < price).
    CannotAfford,
    /// The click is valid and affordable: the native coin removal and the managed prefix roll need CALL op 14 (not approved).
    AffordableNeedsApply,
}

/// The reforge verdict, in the order of the pristine gate (the click condition, then `BuyItem`).
pub fn reforge_verdict(f: &ReforgeFacts) -> ReforgeVerdict {
    let (Some(price), Some(word)) = (f.price, f.word) else {
        return ReforgeVerdict::Malformed;
    };
    if f.net_mode != 0 {
        return ReforgeVerdict::Multiplayer;
    }
    if word.pending {
        return ReforgeVerdict::Pending;
    }
    if !word.menu_open || f.chest != -1 || f.npc_shop != 0 {
        return ReforgeVerdict::MenuClosed;
    }
    if !word.cooldown_ready {
        return ReforgeVerdict::Cooldown;
    }
    if price == 0 {
        return ReforgeVerdict::ZeroPrice;
    }
    if f.coins < price {
        return ReforgeVerdict::CannotAfford;
    }
    ReforgeVerdict::AffordableNeedsApply
}

/// The entry (`PLAYER_ENTRY_REFORGE`): decodes the arguments, reads the owner's coins and runs the verdict. Every verdict declines
/// in this subset, so nothing is written and the managed reforge runs.
pub fn start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let low = a.int()?;
    let high = a.int()?;
    let word = a.int()?;
    let coins = owner_coins(ctx, state.record.who_am_i)?;
    let facts = ReforgeFacts {
        price: price_of(low, high),
        word: ReforgeWord::decode(word),
        net_mode: state.input.net_mode,
        chest: state.record.chest,
        npc_shop: state.input.npc_shop,
        coins,
    };
    let _verdict = reforge_verdict(&facts);
    Err(PLAYER_ERR_DECLINED)
}

#[cfg(test)]
mod reforge_tests {
    use super::*;

    fn ok() -> ReforgeFacts {
        ReforgeFacts {
            price: Some(100),
            word: Some(ReforgeWord { menu_open: true, cooldown_ready: true, pending: false }),
            net_mode: 0,
            chest: -1,
            npc_shop: 0,
            coins: 1000,
        }
    }

    #[test]
    fn the_reforge_command_is_kind_12_and_entry_906() {
        assert_eq!(PLAYER_LOCAL_CMD_REFORGE, 12);
        assert_eq!(PLAYER_ENTRY_REFORGE, 906);
        assert!(super::super::u56_slot::admits(PLAYER_ENTRY_REFORGE));
        assert!(player_admitted(PLAYER_ENTRY_REFORGE));
        assert!(!player_admitted(PLAYER_ENTRY_REFORGE + 1), "907 is not wired");
        assert_eq!(player_item_rows(PLAYER_ENTRY_REFORGE), PLAYER_ITEM_ROWS_ABI33);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_REFORGE, reserved: 0, ints: [40, 0, 0b111] };
        let a = reforge_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [40, 0, 0b111]);
    }

    #[test]
    fn the_price_splits_into_two_words_and_a_negative_high_word_declines() {
        for p in [0_i64, 1, 99, 0xFFFF_FFFF, 0x1_0000_0000, 5_000_000_000, i64::MAX] {
            let (lo, hi) = price_words(p);
            assert_eq!(price_of(lo, hi), Some(p), "price {p} round-trips");
        }
        assert_eq!(price_of(0, -1), None, "a negative price is malformed");
    }

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = ReforgeWord { menu_open: true, cooldown_ready: false, pending: true };
        assert_eq!(ReforgeWord::decode(w.encode()), Some(w));
        assert_eq!(ReforgeWord::decode(0b1000), None, "bit 3 is reserved");
        assert_eq!(ReforgeWord::decode(-1), None, "a negative word is malformed");
        assert_eq!(ReforgeWord::decode(0), Some(ReforgeWord::default()));
    }

    #[test]
    fn a_malformed_price_or_word_is_malformed() {
        assert_eq!(reforge_verdict(&ReforgeFacts { price: None, ..ok() }), ReforgeVerdict::Malformed);
        assert_eq!(reforge_verdict(&ReforgeFacts { word: None, ..ok() }), ReforgeVerdict::Malformed);
    }

    #[test]
    fn multiplayer_declines() {
        assert_eq!(reforge_verdict(&ReforgeFacts { net_mode: 1, ..ok() }), ReforgeVerdict::Multiplayer);
        assert_eq!(reforge_verdict(&ReforgeFacts { net_mode: 2, ..ok() }), ReforgeVerdict::Multiplayer);
    }

    #[test]
    fn pending_declines_before_the_menu_is_read() {
        let f = ReforgeFacts { word: Some(ReforgeWord { menu_open: false, cooldown_ready: true, pending: true }), ..ok() };
        assert_eq!(reforge_verdict(&f), ReforgeVerdict::Pending);
    }

    #[test]
    fn a_closed_menu_or_an_open_chest_or_shop_is_menu_closed() {
        let closed = ReforgeFacts { word: Some(ReforgeWord { menu_open: false, cooldown_ready: true, pending: false }), ..ok() };
        assert_eq!(reforge_verdict(&closed), ReforgeVerdict::MenuClosed);
        assert_eq!(reforge_verdict(&ReforgeFacts { chest: 3, ..ok() }), ReforgeVerdict::MenuClosed);
        assert_eq!(reforge_verdict(&ReforgeFacts { npc_shop: 2, ..ok() }), ReforgeVerdict::MenuClosed);
    }

    #[test]
    fn the_cooldown_ignores_the_click() {
        let f = ReforgeFacts { word: Some(ReforgeWord { menu_open: true, cooldown_ready: false, pending: false }), ..ok() };
        assert_eq!(reforge_verdict(&f), ReforgeVerdict::Cooldown);
    }

    #[test]
    fn a_zero_price_declines_as_the_free_path_is_not_ported() {
        assert_eq!(reforge_verdict(&ReforgeFacts { price: Some(0), ..ok() }), ReforgeVerdict::ZeroPrice);
    }

    #[test]
    fn affordability_is_the_coins_against_the_price_exactly() {
        assert_eq!(reforge_verdict(&ReforgeFacts { coins: 99, ..ok() }), ReforgeVerdict::CannotAfford);
        assert_eq!(reforge_verdict(&ReforgeFacts { coins: 100, ..ok() }), ReforgeVerdict::AffordableNeedsApply, "BuyItem: coins < price fails, equal succeeds");
    }

    #[test]
    fn a_price_above_the_32_bit_range_is_affordable_only_with_the_coins() {
        let big = 5_000_000_000_i64;
        let (lo, hi) = price_words(big);
        let f = ReforgeFacts { price: price_of(lo, hi), coins: big - 1, ..ok() };
        assert_eq!(reforge_verdict(&f), ReforgeVerdict::CannotAfford);
        let f = ReforgeFacts { coins: big, ..f };
        assert_eq!(reforge_verdict(&f), ReforgeVerdict::AffordableNeedsApply);
    }
}
