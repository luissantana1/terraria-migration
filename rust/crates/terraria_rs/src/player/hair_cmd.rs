//! Plan 70 8e3 hair (decision 108): the hair window's change and purchase, local command kinds 16 (`PLAYER_LOCAL_CMD_HAIR_CHANGE`,
//! entry 910 `PLAYER_ENTRY_HAIR_CHANGE`) and 17 (`PLAYER_LOCAL_CMD_HAIR_BUY`, entry 911 `PLAYER_ENTRY_HAIR_BUY`), unit 56.
//!
//! Pristine facts (`Main.DrawHairWindow` and its helpers, pristine `Main.cs`):
//! * `OpenHairWindow` (44569) saves the old style and colour and sets `hairWindow`. Only the Stylist (`TalkNPCType == 353`,
//!   `NPCInteractions.cs` 426-440) opens it.
//! * The picker writes `player.hair` on a style click (`mouseLeftRelease`, 45041) and `player.hairColor = selColor` every frame
//!   (`selColor = hslToRgb(hBar, sBar, lBar)`, alpha 255 by default, 45015-45016). The picker sends nothing: no sync call.
//! * The window cancels (old values back, no sync) when chat text, the inventory, a chest, a shop or the guide craft menu is open,
//!   or `talkNPC == -1` (44629-44631).
//! * The price (44703-44717) is 100000 for a changed style, 20000 for a changed colour, x0.8 with `discountAvailable`, x
//!   `PriceAdjustment`, rounded to 10000. It is computed on the client; the sim trusts it (decision 91, as the reforge does).
//!   `npcChatFocus1` is set only when the price is above 0 (44790), so a price of 0 cannot be bought.
//! * The buy is `npcChatFocus1 && mouseLeft && mouseLeftRelease` with `Player.BuyItem(price)` (44898): the coins are removed,
//!   then `BuyHairWindow` (44601) runs: sound 18, `hairWindow = false`, `SetTalkNPC(-1)`, `npcChatCornerItem = 0`,
//!   `NetMessage.SendData(4)`, `ContentSamples.FixItemsUsingPlayerColours()`. No achievement, no unlock (the unlock list is a
//!   managed caller input, decision 107).
//!
//! Decisions applied here: the coins go through `shop_buy::pay_price` (as the reforge does), and both kinds yield ONE op 17
//! (`SLOT_FX_HAIR_CHANGE`) with the purchase flag for the buy (see `player.rs`, "Plan 70 8e3").
//!
//! The talk NPC is in the v56 UI section, which the player module's input does not carry. So the Stylist check is a sender fact
//! (bit `stylist`, the sender's `talkNPC`'s type is 353); the executor re-checks the managed `talkNPC` for the change (a decline
//! there costs nothing). The buy's executor does not re-check it: the coins are gone by then.
//! The available-style list is a managed caller input (decision 107), so it is a sender fact too (bit `style_available`).
//!
//! Layout. The facts word `HairWord` has bits 0..=4: 0 `window_open` (`hairWindow`), 1 `stylist` (talkNPC type 353), 2
//! `style_available` (`Hairstyles.AvailableHairstyles` holds the style), 3 `gate_clear` (no chat text, no inventory, no guide
//! craft menu), 4 `buy_click` (`npcChatFocus1 && mouseLeft && mouseLeftRelease`, the buy only). Bits 5..=7 are reserved.
//! * `HAIR_CHANGE` (entry 910): `ints[0]` the style (0..228, `TextureAssets.PlayerHair`), `ints[1]` the colour 0xRRGGBB
//!   (0..=0xFFFFFF), `ints[2]` the facts word (bit 4 must be 0).
//! * `HAIR_BUY` (entry 911): `ints[0]` the style, `ints[1]` the colour in bits 0..24 and the facts word in bits 24..31 (so
//!   `ints[1]` is not negative), `ints[2]` the price in coins (above 0; trusted, decision 91).
//!
//! Output: `Change` yields op 17 with flags 0; `Pay` removes the coins (`pay_price`, the rows are written) and then yields op 17
//! with `HAIR_FX_PURCHASE`. Every other verdict declines: nothing is written, the managed window runs as before.
//! Multiplayer (`Main.netMode != 0`) declines, as the reforge and the craft do (decision 75).

use super::shop_buy::pay_price;
use super::*;
use crate::player::shop_buy::owner_coins;

/// The phase after the op 17 yield: DONE.
pub const P_HAIR_AFTER: u16 = 1;

/// The number of hair styles (`TextureAssets.PlayerHair` has 228 entries: styles 0..=227).
pub const HAIR_STYLE_COUNT: i32 = 228;
/// The largest colour word (0xRRGGBB).
pub const HAIR_COLOUR_MAX: i32 = 0x00FF_FFFF;
/// The facts bits in use (0..=4).
const HAIR_FACT_BITS: i32 = 0x1F;
/// Where the buy's facts word sits in `ints[1]`.
const HAIR_BUY_WORD_SHIFT: i32 = 24;

/// The facts word (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HairWord {
    pub window_open: bool,
    pub stylist: bool,
    pub style_available: bool,
    pub gate_clear: bool,
    pub buy_click: bool,
}

impl HairWord {
    /// Decodes the word; `None` for a negative word or any reserved bit (5 and up) set.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & !HAIR_FACT_BITS != 0 {
            return None;
        }
        Some(Self {
            window_open: word & 1 != 0,
            stylist: word & (1 << 1) != 0,
            style_available: word & (1 << 2) != 0,
            gate_clear: word & (1 << 3) != 0,
            buy_click: word & (1 << 4) != 0,
        })
    }

    /// The word for these facts (the inverse of [`HairWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.window_open as i32)
            | ((self.stylist as i32) << 1)
            | ((self.style_available as i32) << 2)
            | ((self.gate_clear as i32) << 3)
            | ((self.buy_click as i32) << 4)
    }
}

/// The colour and the facts word of a buy's `ints[1]`: colour in bits 0..24, the facts word in bits 24..31. `None` for a negative word.
pub fn split_buy_colour(ints1: i32) -> (i32, i32) {
    (ints1 & HAIR_COLOUR_MAX, ints1 >> HAIR_BUY_WORD_SHIFT)
}

/// The `ints[1]` of a buy record: the colour and the facts word packed as [`split_buy_colour`] reads them.
pub fn pack_buy_colour(colour: i32, word: i32) -> i32 {
    (colour & HAIR_COLOUR_MAX) | (word << HAIR_BUY_WORD_SHIFT)
}

/// What the verdict reads. `word`, `colour` and `style` are checked as given; `price` is `None` for a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HairFacts {
    pub buy: bool,
    pub style: i32,
    pub colour: i32,
    pub word: Option<HairWord>,
    pub price: Option<i32>,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// `Player.chest` (the window cancels when a chest is open).
    pub chest: i32,
    /// `Main.npcShop` (the window cancels when a shop is open).
    pub npc_shop: i32,
    /// The coins `Player.BuyItem` can spend ([`owner_coins`]); 0 for a change.
    pub coins: i64,
}

/// The verdict for one hair record, in the pristine order (the window's cancel gate, the style, then the buy).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HairVerdict {
    /// A style outside 0..228, a colour outside 0..=0xFFFFFF, a missing or reserved facts word, a buy without a price above 0, or a
    /// change with the buy bit set.
    Malformed,
    /// `Main.netMode != 0`: declined, the managed window runs.
    Multiplayer,
    /// The window is not open, the Stylist is not the talk NPC, the gate is not clear, a chest is open or a shop is open.
    WindowClosed,
    /// The style is not in the unlocked list (the caller's list, decision 107).
    NoStyle,
    /// A buy without the buy click (`npcChatFocus1 && mouseLeft && mouseLeftRelease`).
    NoClick,
    /// `Player.BuyItem` fails: the owner's coins are below the price.
    CannotAfford,
    /// A valid change: op 17 with flags 0, no coins.
    Change,
    /// A valid purchase: the native coin removal, then op 17 with `HAIR_FX_PURCHASE`.
    Pay,
}

/// The hair verdict (see the enum for the order).
pub fn hair_verdict(f: &HairFacts) -> HairVerdict {
    let Some(word) = f.word else {
        return HairVerdict::Malformed;
    };
    if !(0..HAIR_STYLE_COUNT).contains(&f.style) || !(0..=HAIR_COLOUR_MAX).contains(&f.colour) {
        return HairVerdict::Malformed;
    }
    if f.buy {
        match f.price {
            Some(p) if p > 0 => {}
            _ => return HairVerdict::Malformed,
        }
    } else if word.buy_click {
        return HairVerdict::Malformed;
    }
    if f.net_mode != 0 {
        return HairVerdict::Multiplayer;
    }
    if !word.window_open || !word.stylist || !word.gate_clear || f.chest != -1 || f.npc_shop != 0 {
        return HairVerdict::WindowClosed;
    }
    if !word.style_available {
        return HairVerdict::NoStyle;
    }
    if !f.buy {
        return HairVerdict::Change;
    }
    if !word.buy_click {
        return HairVerdict::NoClick;
    }
    let price = f.price.unwrap_or(0) as i64;
    if f.coins < price {
        return HairVerdict::CannotAfford;
    }
    HairVerdict::Pay
}

/// The entry arguments of a kind 16 or 17 record: the three ints as they are (the entry splits the buy's `ints[1]`).
pub fn hair_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

/// CALL 866 op 17 (`SLOT_FX_HAIR_CHANGE`): i2 the style, i3 the colour (0xRRGGBB), i4 the flags.
pub fn hair_call(style: i32, colour: i32, flags: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_HAIR_CHANGE).int(style).int(colour).int(flags).build()
}

/// The entry (`PLAYER_ENTRY_HAIR_CHANGE` or `PLAYER_ENTRY_HAIR_BUY`, chosen by the kind). Declines (nothing written) for every
/// verdict except `Change` and `Pay`. `Pay` removes the coins first (a fault declines before any write), then yields op 17.
pub fn start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let buy = state.args.kind as i32 == PLAYER_ENTRY_HAIR_BUY;
    let mut a = ArgReader::args(state);
    let style = a.int()?;
    let packed = a.int()?;
    let third = a.int()?;
    let (colour, word_raw) = if buy { split_buy_colour(packed) } else { (packed, third) };
    let owner = state.record.who_am_i;
    let coins = if buy { owner_coins(ctx, owner)? } else { 0 };
    let facts = HairFacts {
        buy,
        style,
        colour,
        word: HairWord::decode(word_raw),
        price: if buy { Some(third) } else { None },
        net_mode: state.input.local_net_mode(),
        chest: state.record.chest,
        npc_shop: state.input.npc_shop,
        coins,
    };
    match hair_verdict(&facts) {
        HairVerdict::Malformed | HairVerdict::Multiplayer | HairVerdict::WindowClosed | HairVerdict::NoStyle => Err(PLAYER_ERR_DECLINED),
        HairVerdict::NoClick | HairVerdict::CannotAfford => Err(PLAYER_ERR_DECLINED),
        HairVerdict::Change => {
            let c = hair_call(style, colour, 0)?;
            yield_at(state, P_HAIR_AFTER, c)
        }
        HairVerdict::Pay => {
            let price = facts.price.ok_or(PLAYER_ERR_DECLINED)? as i64;
            pay_price(state, ctx, owner, price)?;
            let c = hair_call(style, colour, HAIR_FX_PURCHASE)?;
            yield_at(state, P_HAIR_AFTER, c)
        }
    }
}

/// The resume after op 17: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

#[cfg(test)]
mod hair_tests {
    use super::*;
    use crate::item::world_native::NativeDefaults;
    use crate::player::shop_coins::{buy_item, spendable_coins, CoinPurchase, COIN_BANKS, COIN_INV_ROWS};
    use std::cell::Cell;

    /// A valid change: the window open with the Stylist, the gate clear, style 5 available, colour 0x102030.
    fn change_ok() -> HairFacts {
        HairFacts {
            buy: false,
            style: 5,
            colour: 0x10_2030,
            word: Some(HairWord { window_open: true, stylist: true, style_available: true, gate_clear: true, buy_click: false }),
            price: None,
            net_mode: 0,
            chest: -1,
            npc_shop: 0,
            coins: 0,
        }
    }

    /// A valid purchase: the change's facts plus the buy click, a price of 100000, 150000 coins.
    fn buy_ok() -> HairFacts {
        HairFacts {
            buy: true,
            word: Some(HairWord { buy_click: true, ..change_ok().word.unwrap() }),
            price: Some(100_000),
            coins: 150_000,
            ..change_ok()
        }
    }

    fn with_word(f: HairFacts, edit: impl Fn(&mut HairWord)) -> HairFacts {
        let mut w = f.word.unwrap();
        edit(&mut w);
        HairFacts { word: Some(w), ..f }
    }

    fn coin(t: i32, stack: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = stack;
        r
    }

    #[test]
    fn the_hair_commands_are_kinds_16_and_17_and_entries_910_and_911() {
        assert_eq!(PLAYER_LOCAL_CMD_HAIR_CHANGE, 16);
        assert_eq!(PLAYER_LOCAL_CMD_HAIR_BUY, 17);
        assert_eq!(PLAYER_ENTRY_HAIR_CHANGE, 910);
        assert_eq!(PLAYER_ENTRY_HAIR_BUY, 911);
        assert!(super::super::u56_slot::admits(PLAYER_ENTRY_HAIR_CHANGE) && super::super::u56_slot::admits(PLAYER_ENTRY_HAIR_BUY));
        assert!(player_admitted(PLAYER_ENTRY_HAIR_CHANGE), "910 is wired (kind 16)");
        assert!(player_admitted(PLAYER_ENTRY_HAIR_BUY), "911 is wired (kind 17)");
        assert!(player_admitted(PLAYER_ENTRY_ELDER_SLIME_FREE), "909 stays wired");
        assert!(!player_admitted(PLAYER_ENTRY_SLOTS), "PLAYER_ENTRY_SLOTS (928) is past unit 57 and not wired");
        assert_eq!(player_item_rows(PLAYER_ENTRY_HAIR_CHANGE), 0, "the change reads no item rows");
        assert_eq!(player_item_rows(PLAYER_ENTRY_HAIR_BUY), PLAYER_ITEM_ROWS_ABI33, "the buy reads the coins in the inventory rows");
        assert_eq!(SLOT_FX_HAIR_CHANGE, 17, "op 17 is the next free op after 16");
        assert_eq!(HAIR_FX_PURCHASE, 1);
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_HAIR_BUY, reserved: 0, ints: [5, 0x10_2030, 100_000] };
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_HAIR_BUY));
        let a = hair_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [5, 0x10_2030, 100_000]);
    }

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = HairWord { window_open: true, stylist: false, style_available: true, gate_clear: false, buy_click: true };
        assert_eq!(HairWord::decode(w.encode()), Some(w));
        assert_eq!(HairWord::decode(1 << 5), None, "bit 5 is reserved");
        assert_eq!(HairWord::decode(0b111_1111), None, "bits 5 and 6 are reserved");
        assert_eq!(HairWord::decode(-1), None, "a negative word is malformed");
        assert_eq!(HairWord::decode(0), Some(HairWord::default()));
    }

    #[test]
    fn the_buy_colour_packs_the_facts_word_into_the_top_byte() {
        let (c, w) = split_buy_colour(pack_buy_colour(0xAB_CDEF, 0b1_0101));
        assert_eq!((c, w), (0xAB_CDEF, 0b1_0101));
        assert!(pack_buy_colour(0xFF_FFFF, 0b1_1111) >= 0, "the top byte stays below the sign bit");
        assert_eq!(split_buy_colour(-1).1, -1, "a negative packed word has a negative facts word (declined)");
    }

    #[test]
    fn a_valid_change_and_a_valid_purchase_are_accepted() {
        assert_eq!(hair_verdict(&change_ok()), HairVerdict::Change);
        assert_eq!(hair_verdict(&buy_ok()), HairVerdict::Pay);
    }

    #[test]
    fn malformed_style_colour_word_or_price_declines() {
        assert_eq!(hair_verdict(&HairFacts { style: -1, ..change_ok() }), HairVerdict::Malformed);
        assert_eq!(hair_verdict(&HairFacts { style: HAIR_STYLE_COUNT, ..change_ok() }), HairVerdict::Malformed);
        assert_eq!(hair_verdict(&HairFacts { colour: -1, ..change_ok() }), HairVerdict::Malformed);
        assert_eq!(hair_verdict(&HairFacts { colour: HAIR_COLOUR_MAX + 1, ..change_ok() }), HairVerdict::Malformed);
        assert_eq!(hair_verdict(&HairFacts { word: None, ..change_ok() }), HairVerdict::Malformed);
        assert_eq!(hair_verdict(&HairFacts { price: Some(0), ..buy_ok() }), HairVerdict::Malformed, "a price of 0 is never bought (focus 1 needs a price above 0)");
        assert_eq!(hair_verdict(&HairFacts { price: Some(-5), ..buy_ok() }), HairVerdict::Malformed);
        assert_eq!(hair_verdict(&HairFacts { price: None, ..buy_ok() }), HairVerdict::Malformed);
        let change_with_click = with_word(change_ok(), |w| w.buy_click = true);
        assert_eq!(hair_verdict(&change_with_click), HairVerdict::Malformed, "the buy bit is reserved for a change");
    }

    #[test]
    fn multiplayer_declines() {
        assert_eq!(hair_verdict(&HairFacts { net_mode: 1, ..change_ok() }), HairVerdict::Multiplayer);
        assert_eq!(hair_verdict(&HairFacts { net_mode: 2, ..buy_ok() }), HairVerdict::Multiplayer);
    }

    #[test]
    fn a_closed_window_declines_on_each_gate() {
        assert_eq!(hair_verdict(&with_word(change_ok(), |w| w.window_open = false)), HairVerdict::WindowClosed);
        assert_eq!(hair_verdict(&with_word(change_ok(), |w| w.stylist = false)), HairVerdict::WindowClosed, "only the Stylist (type 353) opens it");
        assert_eq!(hair_verdict(&with_word(change_ok(), |w| w.gate_clear = false)), HairVerdict::WindowClosed, "chat text, inventory or guide menu open");
        assert_eq!(hair_verdict(&HairFacts { chest: 3, ..change_ok() }), HairVerdict::WindowClosed);
        assert_eq!(hair_verdict(&HairFacts { npc_shop: 2, ..buy_ok() }), HairVerdict::WindowClosed);
    }

    #[test]
    fn an_unlisted_style_declines() {
        assert_eq!(hair_verdict(&with_word(change_ok(), |w| w.style_available = false)), HairVerdict::NoStyle);
        assert_eq!(hair_verdict(&with_word(buy_ok(), |w| w.style_available = false)), HairVerdict::NoStyle);
    }

    #[test]
    fn a_buy_without_the_click_declines() {
        assert_eq!(hair_verdict(&with_word(buy_ok(), |w| w.buy_click = false)), HairVerdict::NoClick);
    }

    #[test]
    fn affordability_is_the_coins_against_the_price_exactly() {
        assert_eq!(hair_verdict(&HairFacts { coins: 99_999, ..buy_ok() }), HairVerdict::CannotAfford);
        assert_eq!(hair_verdict(&HairFacts { coins: 100_000, ..buy_ok() }), HairVerdict::Pay, "BuyItem: coins < price fails, equal succeeds");
    }

    #[test]
    fn op_17_has_the_layout_of_the_proposal() {
        let c = hair_call(5, 0x10_2030, HAIR_FX_PURCHASE).expect("the call builds");
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_HAIR_CHANGE, 5, 0x10_2030, HAIR_FX_PURCHASE]);
        let c = hair_call(227, 0, 0).expect("the call builds");
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_HAIR_CHANGE, 227, 0, 0], "a change has flags 0");
    }

    #[test]
    fn a_change_through_the_entry_yields_op_17_with_flags_0() {
        let mut rec = PlayerRecord::default();
        rec.chest = -1;
        let mut items = crate::player::tests::item_table();
        let word = HairWord { window_open: true, stylist: true, style_available: true, gate_clear: true, buy_click: false };
        let args = OutWriter::done().int(5).int(0x10_2030).int(word.encode()).build().unwrap();
        let (_, state, c) = crate::player::tests::run_item_entry(PLAYER_ENTRY_HAIR_CHANGE, args, rec, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_HAIR_CHANGE, 5, 0x10_2030, 0]);
        assert_eq!({ state.phase }, P_HAIR_AFTER, "the change waits for op 17's resume");
    }

    #[test]
    fn coin_removal_is_exact_across_the_inventory_and_a_bank() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
        let mut rows = vec![vec![ItemRecord::new_item(); COIN_INV_ROWS]];
        for _ in 0..COIN_BANKS {
            rows.push(vec![ItemRecord::new_item(); 40]);
        }
        rows[0][3] = coin(73, 1); // one gold coin in the inventory (10,000)
        rows[1][0] = coin(73, 2); // two gold coins in bank 1 (20,000)
        let before = spendable_coins(&rows);
        assert_eq!(before, 30_000);
        let price = 25_000_i64;
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let (result, after) = buy_item(&env, &rows, price).expect("no decline");
        assert_eq!(fault.get(), 0);
        assert_eq!(result, CoinPurchase::Paid);
        assert_eq!(spendable_coins(&after), before - price, "exactly the price leaves the owner's coins");
        assert_ne!(after[0], rows[0], "the inventory changed");
        assert_ne!(after[1], rows[1], "the bank changed");
    }

    #[test]
    fn a_short_purchase_moves_no_coins() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        crate::item::registry::set_world_conditions(0);
        let mut rows = vec![vec![ItemRecord::new_item(); COIN_INV_ROWS]];
        for _ in 0..COIN_BANKS {
            rows.push(vec![ItemRecord::new_item(); 40]);
        }
        rows[0][3] = coin(73, 1);
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let (result, after) = buy_item(&env, &rows, 10_001).expect("no decline");
        assert_eq!(result, CoinPurchase::CannotAfford);
        assert_eq!(after, rows, "nothing moves below the price");
    }
}
