//! Plan 72 10a.6 (user approval 2026-12-18, part A): the hotbar click, local command kind 24 (`PLAYER_LOCAL_CMD_HOTBAR_SELECT`),
//! entry 918 (`PLAYER_ENTRY_HOTBAR_SELECT`), unit 57 (after the clear's 917; inside the unit's 16 slots 912..927, so
//! `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts: `Main.DrawHotbar` (Main.cs 44531-44538): on a click (`mouseLeft`) while `!player.hbLocked` and `!blockMouse`,
//! `player.changeItem = i`. `Player.cs` 25279-25283 consumes it at once: `selectedItemState.Select(changeItem)` and
//! `changeItem = -1`. `changeItem` is a field of the player record (`record.rs`, `change_item`), and the managed and native copies
//! are synced both ways (`PlayerRecord.g.cs` 1388 and 2436).
//!
//! Why the write is a C# executor: the managed `selectedItemState` (the selection the managed Player applies) is not a sim field,
//! and the consumer runs in managed code. So the sim checks the record and yields CALL 866 op 24 (`SLOT_FX_HOTBAR_SELECT`); the
//! executor sets `Main.player[myPlayer].changeItem = slot` (`PlayerSlotCalls.cs`), as ops 20-23 do for their managed writes.
//!
//! Layout (`ints`): `ints[0]` the hotbar slot (0..=9), `ints[1]` reserved (0), `ints[2]` the facts word ([`HotbarWord`]: bit 0
//! `locked`, the sender's `player.hbLocked`; bits 1..=30 reserved, a negative word or a reserved bit is malformed). Layout note:
//! `ints[1]` is reserved so the three-int shape of kinds 9-23 holds; a non-zero value is NOT checked (kind 9's reserved words are
//! not checked either).
//!
//! Verdicts, in this order: `Malformed` (word, or slot outside 0..=9), `Multiplayer` (`netMode != 0` without the linked host's local
//! scope `PLAYER_WORLD_LINKED_LOCAL`, declines until step 13, decision 113: a VANILLA DIFFERENCE, the hotbar click does nothing in
//! multiplayer here; the linked host is netMode 2 but acts as the local player, plan 72 10b), `NotLocal`, `Locked` (`hbLocked`, vanilla
//! does not set `changeItem`), `Select` (yields op 24).
//!
//! Output: ONE op, CALL 866 op 24: i2 the slot, i3 reserved (0). Declines (nothing yielded) for every other verdict.

const HOTBAR_WORD_BITS: i32 = 0x1;

/// The facts word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HotbarWord {
    /// `player.hbLocked`: vanilla's click does not set `changeItem`.
    pub locked: bool,
}

impl HotbarWord {
    /// The word, or `None` for a negative word or a reserved bit.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & !HOTBAR_WORD_BITS != 0 {
            return None;
        }
        Some(Self { locked: word & 1 != 0 })
    }

    /// The word's bits (the inverse of [`HotbarWord::decode`]).
    pub fn encode(self) -> i32 {
        self.locked as i32
    }
}

#[cfg(test)]
mod hotbar_tests {
    use super::*;

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        assert_eq!(HotbarWord::decode(0), Some(HotbarWord { locked: false }));
        assert_eq!(HotbarWord::decode(1), Some(HotbarWord { locked: true }));
        for bits in 0..2 {
            assert_eq!(HotbarWord::decode(bits).map(|w| w.encode()), Some(bits));
        }
        assert_eq!(HotbarWord::decode(2), None, "bit 1 is reserved");
        assert_eq!(HotbarWord::decode(-1), None);
        assert_eq!(HotbarWord::decode(i32::MIN), None);
    }

}
