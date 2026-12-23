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

use super::shop_buy::pay_price;
use super::*;
use crate::player::shop_buy::owner_coins;

/// The phase after the op 14 yield: DONE.
pub const P_REFORGE_AFTER: u16 = 1;

/// The facts word `ints[2]` (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReforgeWord {
    /// `InReforgeMenu` (the managed draw's flag; `talkNPC`, `InGuideCraftMenu` and the chest checks are folded in by the sender).
    pub menu_open: bool,
    /// `reforgeCooldown <= 0`.
    pub cooldown_ready: bool,
}

/// The reserved bits of the facts word: 2..31.
const REFORGE_WORD_RESERVED: i32 = !0b11;

impl ReforgeWord {
    /// Decodes the word; `None` for a negative word or any reserved bit set.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & REFORGE_WORD_RESERVED != 0 {
            return None;
        }
        Some(Self { menu_open: word & 1 != 0, cooldown_ready: (word >> 1) & 1 != 0 })
    }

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

/// The entry arguments (`PLAYER_ENTRY_REFORGE`) of a kind 12 record: the three ints as they are.
pub fn reforge_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

/// CALL 866 op 14 (`SLOT_FX_REFORGE_APPLY`): i2 the price's low word, i3 its high word, i4 the flags.
pub fn reforge_call(low: i32, high: i32, flags: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_REFORGE_APPLY).int(low).int(high).int(flags).build()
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

/// The verdict for one reforge click, in the order of the pristine gate (the menu, the click condition, then `BuyItem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReforgeVerdict {
    /// The price words or the facts word are malformed (a negative price, a negative or reserved word).
    Malformed,
    /// `Main.netMode != 0`: declined, as the craft does (decision 75); the multiplayer path stays managed.
    Multiplayer,
    /// The reforge menu is not open (the sender's flag is clear, a chest is open, or a shop is open): no click.
    MenuClosed,
    /// `reforgeCooldown > 0`: the click is ignored (the 60-tick cooldown after a top-tier reforge).
    Cooldown,
    /// The price is 0: `BuyItem(0)` succeeds and moves no coins (`TryPurchasing` loops while `num > 0`). Op 14 with the free flag.
    Free,
    /// `Player.BuyItem` fails: the coins the owner has are below the price (`CoinsCombineStacks` < price).
    CannotAfford,
    /// The click is valid and affordable: the native coin removal, then op 14.
    Pay,
}

/// The reforge verdict, in the order of the pristine gate.
pub fn reforge_verdict(f: &ReforgeFacts) -> ReforgeVerdict {
    let (Some(price), Some(word)) = (f.price, f.word) else {
        return ReforgeVerdict::Malformed;
    };
    if f.net_mode != 0 {
        return ReforgeVerdict::Multiplayer;
    }
    if !word.menu_open || f.chest != -1 || f.npc_shop != 0 {
        return ReforgeVerdict::MenuClosed;
    }
    if !word.cooldown_ready {
        return ReforgeVerdict::Cooldown;
    }
    if price == 0 {
        return ReforgeVerdict::Free;
    }
    if f.coins < price {
        return ReforgeVerdict::CannotAfford;
    }
    ReforgeVerdict::Pay
}

/// The entry (`PLAYER_ENTRY_REFORGE`). Declines (nothing written) for every verdict except `Free` and `Pay`. `Pay` removes the
/// coins first (the rows are written; a rollback or a fault declines before any write), then yields op 14. `Free` yields op 14
/// with the free flag and moves no coins.
pub fn start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let low = a.int()?;
    let high = a.int()?;
    let word = a.int()?;
    let owner = state.record.who_am_i;
    let coins = owner_coins(ctx, owner)?;
    let facts = ReforgeFacts {
        price: price_of(low, high),
        word: ReforgeWord::decode(word),
        net_mode: state.input.local_net_mode(),
        chest: state.record.chest,
        npc_shop: state.input.npc_shop,
        coins,
    };
    match reforge_verdict(&facts) {
        ReforgeVerdict::Malformed | ReforgeVerdict::Multiplayer | ReforgeVerdict::MenuClosed | ReforgeVerdict::Cooldown => {
            Err(PLAYER_ERR_DECLINED)
        }
        ReforgeVerdict::CannotAfford => Err(PLAYER_ERR_DECLINED),
        ReforgeVerdict::Free => {
            let c = reforge_call(low, high, REFORGE_FX_FREE)?;
            yield_at(state, P_REFORGE_AFTER, c)
        }
        ReforgeVerdict::Pay => {
            let price = facts.price.ok_or(PLAYER_ERR_DECLINED)?;
            pay_price(state, ctx, owner, price)?;
            let c = reforge_call(low, high, 0)?;
            yield_at(state, P_REFORGE_AFTER, c)
        }
    }
}

/// The resume after op 14: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

#[cfg(test)]
mod reforge_tests {
    use super::*;
    use crate::item::world_native::NativeDefaults;
    use crate::player::shop_coins::{buy_item, spendable_coins, CoinPurchase, COIN_BANKS, COIN_INV_ROWS};
    use std::cell::Cell;

    fn ok() -> ReforgeFacts {
        ReforgeFacts {
            price: Some(100),
            word: Some(ReforgeWord { menu_open: true, cooldown_ready: true }),
            net_mode: 0,
            chest: -1,
            npc_shop: 0,
            coins: 1000,
        }
    }

    fn coin(t: i32, stack: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = stack;
        r
    }

    /// The owner's rows: 59 inventory rows and four banks of 40 rows, all air.
    fn empty_rows() -> Vec<Vec<ItemRecord>> {
        let mut rows = vec![vec![ItemRecord::new_item(); COIN_INV_ROWS]];
        for _ in 0..COIN_BANKS {
            rows.push(vec![ItemRecord::new_item(); 40]);
        }
        rows
    }

    #[test]
    fn the_reforge_command_is_kind_12_and_entry_906() {
        assert_eq!(PLAYER_LOCAL_CMD_REFORGE, 12);
        assert_eq!(PLAYER_ENTRY_REFORGE, 906);
        assert!(super::super::u56_slot::admits(PLAYER_ENTRY_REFORGE));
        assert!(player_admitted(PLAYER_ENTRY_REFORGE));
        assert!(player_admitted(PLAYER_ENTRY_RESPAWN_SKIP), "907 is the respawn skip (kind 13)");
        assert!(!player_admitted(PLAYER_ENTRY_NPC_INTERACT + 1), "921 is not wired (907 to 916 are kinds 13 to 22)");
        assert_eq!(player_item_rows(PLAYER_ENTRY_REFORGE), PLAYER_ITEM_ROWS_ABI33);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_REFORGE, reserved: 0, ints: [40, 0, 0b11] };
        let a = reforge_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [40, 0, 0b11]);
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
        let w = ReforgeWord { menu_open: true, cooldown_ready: false };
        assert_eq!(ReforgeWord::decode(w.encode()), Some(w));
        assert_eq!(ReforgeWord::decode(0b0100), None, "bit 2 is reserved (no pending flag: vanilla's click does not read it)");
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
    fn a_closed_menu_or_an_open_chest_or_shop_is_menu_closed() {
        let closed = ReforgeFacts { word: Some(ReforgeWord { menu_open: false, cooldown_ready: true }), ..ok() };
        assert_eq!(reforge_verdict(&closed), ReforgeVerdict::MenuClosed);
        assert_eq!(reforge_verdict(&ReforgeFacts { chest: 3, ..ok() }), ReforgeVerdict::MenuClosed);
        assert_eq!(reforge_verdict(&ReforgeFacts { npc_shop: 2, ..ok() }), ReforgeVerdict::MenuClosed);
    }

    #[test]
    fn the_cooldown_ignores_the_click() {
        let f = ReforgeFacts { word: Some(ReforgeWord { menu_open: true, cooldown_ready: false }), ..ok() };
        assert_eq!(reforge_verdict(&f), ReforgeVerdict::Cooldown);
    }

    #[test]
    fn a_pending_inventory_action_does_not_stop_the_click() {
        // Vanilla's click gate has no pending check (Main.cs 42548): the verdict has no pending input at all.
        let f = ReforgeFacts { word: Some(ReforgeWord { menu_open: true, cooldown_ready: true }), coins: 100, ..ok() };
        assert_eq!(reforge_verdict(&f), ReforgeVerdict::Pay);
    }

    #[test]
    fn a_zero_price_is_free_and_moves_no_coins() {
        assert_eq!(reforge_verdict(&ReforgeFacts { price: Some(0), coins: 0, ..ok() }), ReforgeVerdict::Free);
    }

    #[test]
    fn affordability_is_the_coins_against_the_price_exactly() {
        assert_eq!(reforge_verdict(&ReforgeFacts { coins: 99, ..ok() }), ReforgeVerdict::CannotAfford);
        assert_eq!(reforge_verdict(&ReforgeFacts { coins: 100, ..ok() }), ReforgeVerdict::Pay, "BuyItem: coins < price fails, equal succeeds");
    }

    #[test]
    fn a_price_above_the_32_bit_range_is_affordable_only_with_the_coins() {
        let big = 5_000_000_000_i64;
        let (lo, hi) = price_words(big);
        let f = ReforgeFacts { price: price_of(lo, hi), coins: big - 1, ..ok() };
        assert_eq!(reforge_verdict(&f), ReforgeVerdict::CannotAfford);
        let f = ReforgeFacts { coins: big, ..f };
        assert_eq!(reforge_verdict(&f), ReforgeVerdict::Pay);
    }

    #[test]
    fn op_14_has_the_layout_of_the_proposal() {
        assert_eq!(SLOT_FX_REFORGE_APPLY, 14);
        assert_eq!(REFORGE_FX_FREE, 1);
        let c = reforge_call(-5, 3, REFORGE_FX_FREE).expect("the call builds");
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_REFORGE_APPLY, -5, 3, REFORGE_FX_FREE]);
    }

    #[test]
    fn coin_removal_is_exact_across_the_inventory_and_a_bank() {
        // The defaults need the item registry and the world conditions (as the shop tests set them).
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
        let mut rows = empty_rows();
        rows[0][3] = coin(73, 1); // one gold coin in the inventory (10,000)
        rows[1][0] = coin(73, 2); // two gold coins in bank 1 (20,000)
        let before = spendable_coins(&rows);
        assert_eq!(before, 30_000);
        let price = 25_000_i64;
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let (result, after) = buy_item(&env, &rows, price).expect("no decline");
        assert_eq!(fault.get(), 0);
        assert_eq!(result, CoinPurchase::Paid, "the price is paid, not rolled back");
        assert_eq!(spendable_coins(&after), before - price, "exactly the price leaves the owner's coins (change returns the rest)");
        assert_ne!(after[0], rows[0], "the inventory changed");
        assert_ne!(after[1], rows[1], "the bank changed");
    }

    #[test]
    fn the_linked_local_scope_counts_as_single_player_and_real_multiplayer_does_not() {
        let mut input = PlayerWorldInput::default();
        input.net_mode = 2;
        assert_eq!(input.local_net_mode(), 2);
        input.world_flags = PLAYER_WORLD_LINKED_LOCAL;
        assert_eq!(input.local_net_mode(), 0);
        assert_eq!(reforge_verdict(&ReforgeFacts { net_mode: input.local_net_mode(), ..ok() }), ReforgeVerdict::Pay);
    }

    #[test]
    fn a_short_purchase_moves_no_coins() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
        let mut rows = empty_rows();
        rows[0][3] = coin(73, 1);
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let (result, after) = buy_item(&env, &rows, 10_001).expect("no decline");
        assert_eq!(result, CoinPurchase::CannotAfford);
        assert_eq!(after, rows, "nothing moves below the price");
    }
}
