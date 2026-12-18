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

use super::*;

/// The entry is wired (unit 57 admits entry 917).
pub const ADMITTED: bool = true;

/// The phase after the op 23 yield: DONE.
pub const P_CLEAR_NEW_AFTER: u16 = 1;

/// The last inventory slot (`Player.inventory` has 58 slots, 0..=57).
pub const LAST_SLOT: i32 = 57;

/// The last slot of a chest or bank array (`Chest.item` has 40 slots by default; a world chest is resized only by a multiplayer
/// message, which the managed executor declines here, so 0..=39 covers every container the snapshot shows: `CONTAINER_ROWS`).
pub const CHEST_LAST_SLOT: i32 = 39;

/// The last slot of `context` (see [`LAST_SLOT`] and [`CHEST_LAST_SLOT`]), or `None` for a context this entry does not clear.
pub fn last_slot(context: i32) -> Option<i32> {
    match context {
        0 | 2 => Some(LAST_SLOT),
        3 | 4 | 32 => Some(CHEST_LAST_SLOT),
        _ => None,
    }
}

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

/// The facts of one clear record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClearFacts {
    /// `ints[0]`.
    pub context: i32,
    /// `ints[1]`.
    pub slot: i32,
    /// `ints[2]` decoded.
    pub word: Option<ClearWord>,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// This entry's player is the local player.
    pub local: bool,
    /// The linked host's local scope (`PLAYER_WORLD_LINKED_LOCAL`, plan 72 10b): the netMode 2 host acts as the local player.
    pub linked_local: bool,
}

/// The verdict, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearVerdict {
    /// A context other than 0, 2, 3, 4 or 32, a slot outside the context's range (0..=57 or 0..=39), or a negative or reserved-bit word.
    Malformed,
    /// `Main.netMode != 0`.
    Multiplayer,
    /// The entry's player is not the local player.
    NotLocal,
    /// Pending inventory actions: vanilla returns before the clear.
    Pending,
    /// Yields op 23.
    Clear,
}

/// The clear verdict (see the enum for the order).
pub fn clear_verdict(f: &ClearFacts) -> ClearVerdict {
    let Some(word) = f.word else {
        return ClearVerdict::Malformed;
    };
    let Some(last) = last_slot(f.context) else {
        return ClearVerdict::Malformed;
    };
    if !(0..=last).contains(&f.slot) {
        return ClearVerdict::Malformed;
    }
    if f.net_mode != 0 && !f.linked_local {
        return ClearVerdict::Multiplayer;
    }
    if !f.local {
        return ClearVerdict::NotLocal;
    }
    if word.pending {
        return ClearVerdict::Pending;
    }
    ClearVerdict::Clear
}

/// The record (`PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY`) of the owner's inventory slot `slot` in `context`.
pub fn clear_record(context: i32, slot: i32, word: ClearWord) -> PlayerLocalCommand {
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, reserved: 0, ints: [context, slot, word.encode()] }
}

/// CALL 866 op 23 (`SLOT_FX_CLEAR_NEW_AND_SHINY`): i2 the context, i3 the slot. The executor resolves the array from the context.
pub fn clear_call(context: i32, slot: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_CLEAR_NEW_AND_SHINY).int(context).int(slot).build()
}

/// The entry (`PLAYER_ENTRY_CLEAR_NEW_AND_SHINY`). Only `Clear` yields (op 23); every other verdict declines.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let context = a.int()?;
    let slot = a.int()?;
    let word_raw = a.int()?;
    let facts = ClearFacts {
        context,
        slot,
        word: ClearWord::decode(word_raw),
        net_mode: state.input.net_mode,
        local: state.record.who_am_i == state.input.my_player,
        linked_local: state.input.has(PLAYER_WORLD_LINKED_LOCAL),
    };
    match clear_verdict(&facts) {
        ClearVerdict::Clear => {
            let c = clear_call(context, slot)?;
            yield_at(state, P_CLEAR_NEW_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 23: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 917.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_CLEAR_NEW_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_CLEAR_NEW_AND_SHINY
}

#[cfg(test)]
mod clear_new_tests {
    use super::*;

    fn ok() -> ClearFacts {
        ClearFacts { context: 0, slot: 5, word: Some(ClearWord::default()), net_mode: 0, local: true, linked_local: false }
    }

    #[test]
    fn the_linked_local_scope_admits_netmode_2_and_real_multiplayer_still_declines() {
        // Plan 72 10b: the linked host (netMode 2 with the local scope bit) clears new-and-shiny as the local player.
        assert_eq!(clear_verdict(&ClearFacts { net_mode: 2, linked_local: true, ..ok() }), ClearVerdict::Clear);
        assert_eq!(clear_verdict(&ClearFacts { net_mode: 2, linked_local: true, local: false, ..ok() }), ClearVerdict::NotLocal);
        assert_eq!(clear_verdict(&ClearFacts { slot: 99, net_mode: 2, linked_local: true, ..ok() }), ClearVerdict::Malformed, "malformed still first");
        // Real multiplayer (no scope bit) still declines, chests included.
        assert_eq!(clear_verdict(&ClearFacts { net_mode: 2, ..ok() }), ClearVerdict::Multiplayer);
        assert_eq!(clear_verdict(&ClearFacts { net_mode: 1, ..ok() }), ClearVerdict::Multiplayer);
        assert_eq!(clear_verdict(&ClearFacts { context: 3, net_mode: 2, ..ok() }), ClearVerdict::Multiplayer);
    }

    #[test]
    fn kind_23_is_entry_917_and_op_23() {
        assert_eq!(PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, 23);
        assert_eq!(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY, 917);
        assert_eq!(SLOT_FX_CLEAR_NEW_AND_SHINY, 23);
        assert!(admits(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY));
        assert!(player_admitted(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY), "917 is wired (kind 23, unit 57)");
        assert!(player_admitted(PLAYER_ENTRY_SACRIFICE), "916 stays the sacrifice");
        assert!(!player_admitted(PLAYER_ENTRY_HOTBAR_SELECT + 1), "919 is not wired");
        assert_eq!(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY >> 4, PLAYER_UNIT_DRESSER, "917 is inside unit 57");
        assert_eq!(player_item_rows(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY), 0, "the clear is a managed write (op 23), no item rows");
        assert_eq!(PLAYER_ENTRY_SLOTS, 928, "not raised");
        let cmd = clear_record(0, 5, ClearWord { pending: false });
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY));
    }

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

    #[test]
    fn a_record_clears_inventory_and_ammo_slots() {
        assert_eq!(clear_verdict(&ok()), ClearVerdict::Clear);
        assert_eq!(clear_verdict(&ClearFacts { context: 2, slot: 57, ..ok() }), ClearVerdict::Clear);
        assert_eq!(clear_verdict(&ClearFacts { slot: 0, ..ok() }), ClearVerdict::Clear);
    }

    #[test]
    fn a_record_clears_chest_and_bank_slots() {
        for context in [3, 4, 32] {
            for slot in [0, 17, 39] {
                assert_eq!(clear_verdict(&ClearFacts { context, slot, ..ok() }), ClearVerdict::Clear, "context {context} slot {slot}");
            }
        }
        assert_eq!(clear_verdict(&ClearFacts { context: 3, slot: 40, ..ok() }), ClearVerdict::Malformed, "a chest has slots 0..=39");
        assert_eq!(clear_verdict(&ClearFacts { context: 4, slot: 57, ..ok() }), ClearVerdict::Malformed, "a bank has slots 0..=39");
        assert_eq!(clear_verdict(&ClearFacts { context: 32, slot: -1, ..ok() }), ClearVerdict::Malformed);
        assert_eq!(last_slot(0), Some(57));
        assert_eq!(last_slot(3), Some(39));
        assert_eq!(last_slot(32), Some(39));
        assert_eq!(last_slot(1), None);
    }

    #[test]
    fn malformed_contexts_slots_and_words() {
        assert_eq!(clear_verdict(&ClearFacts { word: None, ..ok() }), ClearVerdict::Malformed);
        for context in [1, 5, 8, 29, 33, -1] {
            assert_eq!(clear_verdict(&ClearFacts { context, ..ok() }), ClearVerdict::Malformed, "context {context}");
        }
        assert_eq!(clear_verdict(&ClearFacts { slot: -1, ..ok() }), ClearVerdict::Malformed);
        assert_eq!(clear_verdict(&ClearFacts { slot: 58, ..ok() }), ClearVerdict::Malformed);
    }

    #[test]
    fn each_gate_declines_in_order() {
        assert_eq!(clear_verdict(&ClearFacts { net_mode: 1, ..ok() }), ClearVerdict::Multiplayer);
        assert_eq!(clear_verdict(&ClearFacts { net_mode: 2, ..ok() }), ClearVerdict::Multiplayer);
        assert_eq!(clear_verdict(&ClearFacts { local: false, ..ok() }), ClearVerdict::NotLocal);
        assert_eq!(clear_verdict(&ClearFacts { word: Some(ClearWord { pending: true }), ..ok() }), ClearVerdict::Pending);
        // Order: malformed first, then multiplayer, then the local check, then pending.
        assert_eq!(clear_verdict(&ClearFacts { slot: 99, net_mode: 1, ..ok() }), ClearVerdict::Malformed);
        assert_eq!(clear_verdict(&ClearFacts { net_mode: 1, local: false, ..ok() }), ClearVerdict::Multiplayer);
        assert_eq!(clear_verdict(&ClearFacts { context: 3, net_mode: 1, ..ok() }), ClearVerdict::Multiplayer, "a chest declines in multiplayer too");
        assert_eq!(clear_verdict(&ClearFacts { local: false, word: Some(ClearWord { pending: true }), ..ok() }), ClearVerdict::NotLocal);
    }

    #[test]
    fn op_23_has_the_layout_of_the_proposal() {
        let c = clear_call(2, 7).expect("the call builds");
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_CLEAR_NEW_AND_SHINY, 2, 7]);
    }

    fn record(context: i32, slot: i32, word: i32) -> PlayerCommand {
        OutWriter::done().int(context).int(slot).int(word).build().unwrap()
    }

    fn run(context: i32, slot: i32, word: i32, rec: PlayerRecord, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        let mut items = crate::player::tests::item_table();
        crate::player::tests::run_item_entry(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY, record(context, slot, word), rec, PlayerFacts::default(), input, &mut items)
    }

    #[test]
    fn a_clear_through_the_entry_yields_op_23_and_waits_for_its_resume() {
        let (st, state, c) = run(0, 5, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!(st, 0);
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_CLEAR_NEW_AND_SHINY, 0, 5]);
        assert_eq!({ state.phase }, P_CLEAR_NEW_AFTER);
    }

    #[test]
    fn declines_through_the_entry_yield_nothing() {
        let (st, state, _) = run(0, 5, 0, PlayerRecord::default(), PlayerWorldInput { net_mode: 1, ..Default::default() });
        assert_ne!(st, 0, "multiplayer declines");
        assert_ne!({ state.phase }, P_CLEAR_NEW_AFTER);
        let (st, state, _) = run(0, 5, 1, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "pending actions decline");
        assert_ne!({ state.phase }, P_CLEAR_NEW_AFTER);
        let other = PlayerRecord { who_am_i: 3, ..PlayerRecord::default() };
        let (st, state, _) = run(0, 5, 0, other, PlayerWorldInput { my_player: 0, ..Default::default() });
        assert_ne!(st, 0, "another player's record declines");
        assert_ne!({ state.phase }, P_CLEAR_NEW_AFTER);
        let (st, state, _) = run(1, 5, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "a context outside 0, 2, 3, 4 and 32 declines");
        assert_ne!({ state.phase }, P_CLEAR_NEW_AFTER);
        let (st, state, c) = run(4, 39, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!(st, 0, "a bank slot yields op 23");
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_CLEAR_NEW_AND_SHINY, 4, 39]);
        assert_eq!({ state.phase }, P_CLEAR_NEW_AFTER);
    }
}
