//! Plan 70 8g (decision 129): the emote menu's pick, local command kind 20 (`PLAYER_LOCAL_CMD_EMOTE_PICK`), entry 914
//! (`PLAYER_ENTRY_EMOTE_PICK`), unit 57 (after the pylon's 913; inside the unit's 16 slots, so `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts:
//! * `EmoteButton.LeftClick` (`GameContent/UI/Elements/EmoteButton.cs` 95-100): `EmoteBubble.MakeLocalPlayerEmote(_emoteIndex)`, then
//!   `IngameFancyUI.Close()` (UI only, the caller's `CloseFancyUi` out event).
//! * `MakeLocalPlayerEmote` (`EmoteBubble.cs` 279-293): `if (netMode == 2 || !LocalPlayer.dead)`: in netMode 0 `NewBubble(id, anchor
//!   (LocalPlayer), 360)` then `CheckForNPCsToReactToEmoteBubble`; otherwise `SendData(120, ..., myPlayer, id)`.
//! * Which ids the menu offers (`UIEmotesMenu.InitializePage`, the seven `GetEmotes*` lists, 138-258): all 151 ids (0..`EmoteID.Count`)
//!   appear in some list; 15 ids are listed only when a world flag is set (critters 64, 66, 65, 71; bosses 39-60, 133, 143, 144, 150).
//!   The flags (`NPC.downed*`, `Main.hardMode`, `DD2Event.DownedInvasionAnyDifficulty`) are not all sim values: they are sender facts
//!   (bits 2..28 of the word, the field order of `trs_ui::emote_menu::EmoteUnlocks`).
//!
//! Reuse: the managed work is exactly `MakeLocalPlayerEmote(id)`, which CALL 631 (`PLAYER_CALL_EMOTE_LOCAL_PLAYER`, executor
//! `PlayerBuffCalls.cs` `BuffCallEmoteLocalPlayer`) already runs for the buff code (ids 146, 147, 148). CALL 866 op 20 is NOT added: the
//! verdict yields that existing call. The executor does not check the local player (the buff callers check it natively), so this
//! module does (`who_am_i == my_player`).
//!
//! Layout (`ints`): `ints[0]` the emote id (0..[`EMOTE_COUNT`]); `ints[1]` the facts word ([`EmoteWord`]: bit 0 `window_open` (the emote
//! menu is the open fancy UI), bit 1 `click` (`EmoteButton.LeftClick`), bits 2..=28 the 27 unlock flags in [`UNLOCK_NAMES`] order, bits
//! 29..=30 reserved, a negative word is malformed); `ints[2]` reserved (0).
//!
//! Output: ONE CALL 631 (`ints[1]` the id). Declines (nothing written, nothing yielded) for every other verdict. Multiplayer
//! (`netMode != 0`) declines, as the other kinds do (decision 113): the managed pick sends `SendData(120)` itself.

/// `EmoteID.Count` (151: ids 0 to 150; `trs_ui::emote_id::COUNT`).
pub const EMOTE_COUNT: i32 = 151;

const UNLOCK_BITS: u32 = (1 << 27) - 1;
const EMOTE_WORD_BITS: i32 = 0x1FFF_FFFF;

/// The unlock flag an id needs (its index in [`UNLOCK_NAMES`]), `None` for an id the menu always lists, `Err` for an id outside
/// 0..[`EMOTE_COUNT`]. The table is `GetEmotesCritters` and `GetEmotesBosses`; the other five lists are unconditional.
pub fn required_unlock(id: i32) -> Result<Option<u32>, ()> {
    if !(0..EMOTE_COUNT).contains(&id) {
        return Err(());
    }
    Ok(match id {
        64 => Some(0),
        66 => Some(1),
        65 | 59 => Some(2),
        71 | 60 => Some(3),
        39 => Some(4),
        40 | 41 => Some(5),
        51 => Some(6),
        150 => Some(7),
        42 => Some(8),
        43 => Some(9),
        44 => Some(10),
        144 => Some(11),
        45 => Some(12),
        46 => Some(13),
        47 => Some(14),
        48 => Some(15),
        49 => Some(16),
        50 => Some(17),
        143 => Some(18),
        52 => Some(19),
        53 => Some(20),
        54 => Some(21),
        55 => Some(22),
        56 => Some(23),
        57 => Some(24),
        58 => Some(25),
        133 => Some(26),
        _ => None,
    })
}

/// The facts word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmoteWord {
    /// The emote menu is open.
    pub window_open: bool,
    /// `EmoteButton.LeftClick` on this emote.
    pub click: bool,
    /// The unlock flags, bit `i` is `UNLOCK_NAMES[i]`.
    pub unlocks: u32,
}

impl EmoteWord {
    /// The word, or `None` for a negative word or a reserved bit (29, 30).
    pub fn decode(word: i32) -> Option<Self> {
        if !(0..=EMOTE_WORD_BITS).contains(&word) {
            return None;
        }
        Some(Self { window_open: word & 1 != 0, click: word & 2 != 0, unlocks: (word as u32 >> 2) & UNLOCK_BITS })
    }

    /// The word's bits (the inverse of [`EmoteWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.window_open as i32) | ((self.click as i32) << 1) | (((self.unlocks & UNLOCK_BITS) as i32) << 2)
    }
}

#[cfg(test)]
mod emote_tests {
    use super::*;

    #[test]
    fn the_unlock_table_matches_the_menu_lists() {
        // GetEmotesCritters: 64 goblins, 66 frost, 65 pirates, 71 martians. GetEmotesBosses (one flag each): the pirates (59) and the
        // martians (60) share their flags with the critters.
        assert_eq!((required_unlock(64), required_unlock(66), required_unlock(65), required_unlock(71)), (Ok(Some(0)), Ok(Some(1)), Ok(Some(2)), Ok(Some(3))));
        assert_eq!((required_unlock(59), required_unlock(60)), (Ok(Some(2)), Ok(Some(3))));
        assert_eq!((required_unlock(40), required_unlock(41)), (Ok(Some(5)), Ok(Some(5))), "boss 2 lists two emotes");
        assert_eq!((required_unlock(44), required_unlock(133), required_unlock(150), required_unlock(143), required_unlock(144)), (Ok(Some(10)), Ok(Some(26)), Ok(Some(7)), Ok(Some(18)), Ok(Some(11))));
        assert_eq!((required_unlock(46), required_unlock(47)), (Ok(Some(13)), Ok(Some(14))), "mech 3 is listed before mech 2");
        assert_eq!(required_unlock(-1), Err(()));
        assert_eq!(required_unlock(EMOTE_COUNT), Err(()));
    }

}
