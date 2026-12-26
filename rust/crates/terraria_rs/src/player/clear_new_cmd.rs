//! Plan 71 9e follow-up (gap 1, user answer 2 of 2026-12-17): the hover clear of `newAndShiny`, local command kind 23
//! (`PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY`), entry 917 (`PLAYER_ENTRY_CLEAR_NEW_AND_SHINY`), unit 57 (after the sacrifice's 916;
//! inside the unit's 16 slots 912..927, so `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts (`UI/ItemSlot.cs`): `LeftClick` (886-898) and `RightClick` (1614-1624) return at once when
//! `Main.LocalPlayerHasPendingInventoryActions()`; otherwise the first write is `inv[slot].newAndShiny = false`, before every
//! branch. `Handle` calls them on the hovered slot, so the flag is cleared on every hovered tick. `MouseHover` does not clear it.
//!
//! Why the executor is C# and not native: `newAndShiny` is a field of the item rows (`item_record.rs`), but entry 917 has NO item
//! rows (`player_item_rows`: entries from `PLAYER_ENTRY_FIRST_ABI35` get none unless they are kill-me entries). A native write
//! would need an item-table ABI change for this entry. So the clear is the plain executor of CALL 866 op 23
//! (`PlayerSlotCalls.cs`, `SlotCall.ClearNewAndShiny`), the same shape as ops 20-22: it re-checks the state and writes the managed
//! `Item`. The sim does the native checks (the record's shape, the facts, multiplayer, the local player, pending actions).
//!
//! Layout (`ints`): `ints[0]` the context, `ints[1]` the slot, `ints[2]` the facts word ([`ClearWord`]: bit 0 `pending`, the sender's
//! `Main.LocalPlayerHasPendingInventoryActions()`; bits 1..=30 reserved, a negative word or a reserved bit is malformed).
//! The client sends the record only on a hovered tick where the slot's item has `newAndShiny` (see `trs_client::click_router`);
//! the executor does not need the flag itself (writing 0 over 0 is the same).
//!
//! Output: ONE op, CALL 866 op 23 (`SLOT_FX_CLEAR_NEW_AND_SHINY`): i2 the context, i3 the slot. Declines (nothing yielded) for
//! every other verdict. Multiplayer (`netMode != 0`) declines until step 13 (decision 113), like kinds 16-22. Contexts other than
//! 0 and 2 (the owner's inventory: slots 0..=57), 3 (the open chest `Main.chest[player.chest]`), 4 (the open bank: `player.chest`
//! -2, -3 or -4) and 32 (the void vault: `player.chest` -5): slots 0..=39. Every other context is malformed. ItemSlot.LeftClick and
//! RightClick clear `newAndShiny` for every array (ItemSlot.cs 893, 1621); the C# executor checks that the container open in the
//! context matches (`PlayerSlotCalls.cs`). Armour, dyes and the other arrays are not cleared here (a gap, see the status section).

/// The last slot of a chest or bank array (`Chest.item` has 40 slots by default; a world chest is resized only by a multiplayer
/// message, which the managed executor declines here, so 0..=39 covers every container the snapshot shows: `CONTAINER_ROWS`).
pub const CHEST_LAST_SLOT: i32 = 39;

const CLEAR_WORD_BITS: i32 = 0x1;

/// The facts word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClearWord {
    /// `Main.LocalPlayerHasPendingInventoryActions()`: vanilla returns before the clear.
    pub pending: bool,
}

impl ClearWord {
    /// The word, or `None` for a negative word or a reserved bit.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & !CLEAR_WORD_BITS != 0 {
            return None;
        }
        Some(Self { pending: word & 1 != 0 })
    }

    /// The word's bits (the inverse of [`ClearWord::decode`]).
    pub fn encode(self) -> i32 {
        self.pending as i32
    }
}

#[cfg(test)]
mod clear_new_tests {
    use super::*;

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        assert_eq!(ClearWord::decode(0), Some(ClearWord { pending: false }));
        assert_eq!(ClearWord::decode(1), Some(ClearWord { pending: true }));
        for bits in 0..2 {
            assert_eq!(ClearWord::decode(bits).map(|w| w.encode()), Some(bits));
        }
        assert_eq!(ClearWord::decode(2), None, "bit 1 is reserved");
        assert_eq!(ClearWord::decode(-1), None);
        assert_eq!(ClearWord::decode(i32::MIN), None);
    }

}
