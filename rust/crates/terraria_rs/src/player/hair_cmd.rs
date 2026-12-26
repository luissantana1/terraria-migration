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

/// The largest colour word (0xRRGGBB).
pub(crate) const HAIR_COLOUR_MAX: i32 = 0x00FF_FFFF;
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

/// The `ints[1]` of a buy record: the colour and the facts word packed as [`split_buy_colour`] reads them.
pub fn pack_buy_colour(colour: i32, word: i32) -> i32 {
    (colour & HAIR_COLOUR_MAX) | (word << HAIR_BUY_WORD_SHIFT)
}

#[cfg(test)]
mod hair_tests {
    use super::*;

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = HairWord { window_open: true, stylist: false, style_available: true, gate_clear: false, buy_click: true };
        assert_eq!(HairWord::decode(w.encode()), Some(w));
        assert_eq!(HairWord::decode(1 << 5), None, "bit 5 is reserved");
        assert_eq!(HairWord::decode(0b111_1111), None, "bits 5 and 6 are reserved");
        assert_eq!(HairWord::decode(-1), None, "a negative word is malformed");
        assert_eq!(HairWord::decode(0), Some(HairWord::default()));
    }

}
