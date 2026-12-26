//! Plan 70 8g (decision 129): a Journey power's set, local command kind 21 (`PLAYER_LOCAL_CMD_SET_POWER`), entry 915
//! (`PLAYER_ENTRY_SET_POWER`), unit 57 (after the emote's 914; inside the unit's 16 slots, so `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts (`GameContent/Creative/CreativePowers.cs`, `CreativePowerManager.cs`, `CreativePowersHelper.cs`):
//! * The ids are the registration order of `CreativePowerManager.Initialize` (15 powers, see [`POWER_COUNT`] and the `POWER_*` table).
//! * Every UI action sends a packet with `SendToServerOrLoopback`; in `netMode == 0` the loopback runs the power's
//!   `DeserializeNetMessage` at once. Toggle: the TARGET state (`!Enabled`, the caller computes it). Shared toggle: `SetPowerInfo(bool)`.
//!   Per-player toggle: `SetEnabledState(myPlayer, bool)`. Shared button: `UsePower()`. Shared slider: the cache is set and
//!   `UpdateInfoFromSliderValueCache()` runs. Per-player slider: `PushChangeAndSetSlider(value)` (clamps to 0..1).
//! * Every click is gated by `CreativePowersHelper.IsAvailableForPlayer(power, myPlayer)` (the permission level; in `netMode == 0`
//!   only `LockedForEveryone` fails). `GetIsUnlocked()` is `true` for all 15 powers, so there is no unlock bit.
//!
//! Layout (`ints`): `ints[0]` the power id (0..[`POWER_COUNT`]); `ints[1]` the value (encoding below); `ints[2]` the facts word
//! ([`PowerWord`]: bit 0 `window_open` (`Main.CreativeMenu.Enabled`, not blocked), bit 1 `click` (the button click, or the slider
//! commit), bit 2 `permitted` (`IsAvailableForPlayer`), bit 3 `journey` (`Main.IsJourneyMode`); bits 4..=30 reserved, a negative word
//! is malformed).
//!
//! Value encoding by [`PowerKind`]: `Toggle` 0 or 1 (the target state); `Button` exactly 1 ("use"); `Slider` the `f32` bits of the
//! slider fraction, which must be in `0.0..=1.0` (so `0..=0x3F80_0000`; NaN, infinity, negatives and -0.0 are malformed). There is no
//! sub-option power: the menu's option buttons are tree state, not powers, so `PowerValue::Int` has no producer and is malformed
//! for every id.
//!
//! Output: ONE op, CALL 866 op 21 (`SLOT_FX_SET_POWER`): i2 the power id, i3 the value. The C# executor looks the power up in
//! `CreativePowerManager.Instance` and calls the setter of its kind (`PlayerSlotCalls.cs`). Multiplayer (`netMode != 0`) declines, as
//! the other kinds do (decision 113): the powers' own network sync stays managed.

const POWER_WORD_BITS: i32 = 0xF;

/// The facts word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerWord {
    /// The powers menu is open.
    pub window_open: bool,
    /// The button click or the slider commit.
    pub click: bool,
    /// `CreativePowersHelper.IsAvailableForPlayer(power, myPlayer)`.
    pub permitted: bool,
    /// `Main.IsJourneyMode`.
    pub journey: bool,
}

impl PowerWord {
    /// The word, or `None` for a negative word or a reserved bit.
    pub fn decode(word: i32) -> Option<Self> {
        if !(0..=POWER_WORD_BITS).contains(&word) {
            return None;
        }
        Some(Self { window_open: word & 1 != 0, click: word & 2 != 0, permitted: word & 4 != 0, journey: word & 8 != 0 })
    }

    /// The word's bits.
    pub fn encode(self) -> i32 {
        (self.window_open as i32) | ((self.click as i32) << 1) | ((self.permitted as i32) << 2) | ((self.journey as i32) << 3)
    }
}

#[cfg(test)]
mod power_tests {
    use super::*;

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        for bits in 0..16 {
            assert_eq!(PowerWord::decode(bits).map(|w| w.encode()), Some(bits));
        }
        assert_eq!(PowerWord::decode(16), None, "bit 4 is reserved");
        assert_eq!(PowerWord::decode(-1), None);
    }

}
