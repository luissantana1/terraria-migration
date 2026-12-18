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

use super::*;

/// The entry is wired (unit 57 admits entry 918).
pub const ADMITTED: bool = true;

/// The phase after the op 24 yield: DONE.
pub const P_SELECT_AFTER: u16 = 1;

/// The number of hotbar slots (`Main.DrawHotbar` draws `i` in 0..10).
pub const HOTBAR_SLOTS: i32 = 10;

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

/// The facts of one hotbar record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HotbarFacts {
    /// `ints[0]`.
    pub slot: i32,
    /// `ints[2]` decoded.
    pub word: Option<HotbarWord>,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// This entry's player is the local player.
    pub local: bool,
    /// The linked host's local scope (`PLAYER_WORLD_LINKED_LOCAL`): the netMode 2 host acts as the client's local player.
    pub linked_local: bool,
}

/// The verdict, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotbarVerdict {
    /// A negative or reserved-bit word, or a slot outside 0..=9.
    Malformed,
    /// `Main.netMode != 0` (declines until step 13).
    Multiplayer,
    /// The entry's player is not the local player.
    NotLocal,
    /// `hbLocked`: vanilla's click does nothing.
    Locked,
    /// Yields op 24.
    Select,
}

/// The hotbar verdict (see the enum for the order).
pub fn hotbar_verdict(f: &HotbarFacts) -> HotbarVerdict {
    let Some(word) = f.word else {
        return HotbarVerdict::Malformed;
    };
    if !(0..HOTBAR_SLOTS).contains(&f.slot) {
        return HotbarVerdict::Malformed;
    }
    if f.net_mode != 0 && !f.linked_local {
        return HotbarVerdict::Multiplayer;
    }
    if !f.local {
        return HotbarVerdict::NotLocal;
    }
    if word.locked {
        return HotbarVerdict::Locked;
    }
    HotbarVerdict::Select
}

/// The record (`PLAYER_LOCAL_CMD_HOTBAR_SELECT`) of hotbar slot `slot`.
pub fn hotbar_record(slot: i32, word: HotbarWord) -> PlayerLocalCommand {
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_HOTBAR_SELECT, reserved: 0, ints: [slot, 0, word.encode()] }
}

/// CALL 866 op 24 (`SLOT_FX_HOTBAR_SELECT`): i2 the slot, i3 reserved (0). The executor sets the managed `changeItem`.
pub fn hotbar_call(slot: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_HOTBAR_SELECT).int(slot).int(0).build()
}

/// The entry (`PLAYER_ENTRY_HOTBAR_SELECT`). Only `Select` yields (op 24); every other verdict declines.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let slot = a.int()?;
    let _reserved = a.int()?;
    let word_raw = a.int()?;
    let facts = HotbarFacts {
        slot,
        word: HotbarWord::decode(word_raw),
        net_mode: state.input.net_mode,
        local: state.record.who_am_i == state.input.my_player,
        linked_local: state.input.has(PLAYER_WORLD_LINKED_LOCAL),
    };
    match hotbar_verdict(&facts) {
        HotbarVerdict::Select => {
            let c = hotbar_call(slot)?;
            yield_at(state, P_SELECT_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 24: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 918.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_SELECT_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_HOTBAR_SELECT
}

#[cfg(test)]
mod hotbar_tests {
    use super::*;

    fn ok() -> HotbarFacts {
        HotbarFacts { slot: 3, word: Some(HotbarWord::default()), net_mode: 0, local: true, linked_local: false }
    }

    #[test]
    fn the_linked_local_scope_admits_netmode_2_and_real_multiplayer_still_declines() {
        // The linked host: netMode 2 with the local scope, the local player selects.
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 2, linked_local: true, ..ok() }), HotbarVerdict::Select);
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 2, linked_local: true, slot: 9, ..ok() }), HotbarVerdict::Select);
        // The scope still needs the local player and the unlocked hotbar.
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 2, linked_local: true, local: false, ..ok() }), HotbarVerdict::NotLocal);
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 2, linked_local: true, word: Some(HotbarWord { locked: true }), ..ok() }), HotbarVerdict::Locked);
        // Real multiplayer (no scope bit) declines, as before.
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 2, ..ok() }), HotbarVerdict::Multiplayer);
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 1, ..ok() }), HotbarVerdict::Multiplayer);
        // Malformed still comes first.
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 2, linked_local: true, slot: 10, ..ok() }), HotbarVerdict::Malformed);
    }

    #[test]
    fn kind_24_is_entry_918_and_op_24() {
        assert_eq!(PLAYER_LOCAL_CMD_HOTBAR_SELECT, 24);
        assert_eq!(PLAYER_ENTRY_HOTBAR_SELECT, 918);
        assert_eq!(SLOT_FX_HOTBAR_SELECT, 24);
        assert!(admits(PLAYER_ENTRY_HOTBAR_SELECT));
        assert!(player_admitted(PLAYER_ENTRY_HOTBAR_SELECT), "918 is wired (kind 24, unit 57)");
        assert!(player_admitted(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY), "917 stays the clear");
        assert!(!player_admitted(PLAYER_ENTRY_HOTBAR_SELECT + 1), "919 is not wired");
        assert_eq!(PLAYER_ENTRY_HOTBAR_SELECT >> 4, PLAYER_UNIT_DRESSER, "918 is inside unit 57");
        assert_eq!(player_item_rows(PLAYER_ENTRY_HOTBAR_SELECT), 0, "the select is a managed write (op 24), no item rows");
        assert_eq!(PLAYER_ENTRY_SLOTS, 928, "not raised");
        let cmd = hotbar_record(3, HotbarWord::default());
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_HOTBAR_SELECT));
    }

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

    #[test]
    fn every_hotbar_slot_selects() {
        for slot in 0..10 {
            assert_eq!(hotbar_verdict(&HotbarFacts { slot, ..ok() }), HotbarVerdict::Select, "slot {slot}");
        }
    }

    #[test]
    fn malformed_slots_and_words() {
        assert_eq!(hotbar_verdict(&HotbarFacts { word: None, ..ok() }), HotbarVerdict::Malformed);
        for slot in [-1, 10, 58] {
            assert_eq!(hotbar_verdict(&HotbarFacts { slot, ..ok() }), HotbarVerdict::Malformed, "slot {slot}");
        }
    }

    #[test]
    fn each_gate_declines_in_order() {
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 1, ..ok() }), HotbarVerdict::Multiplayer);
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 2, ..ok() }), HotbarVerdict::Multiplayer);
        assert_eq!(hotbar_verdict(&HotbarFacts { local: false, ..ok() }), HotbarVerdict::NotLocal);
        assert_eq!(hotbar_verdict(&HotbarFacts { word: Some(HotbarWord { locked: true }), ..ok() }), HotbarVerdict::Locked);
        // Order: malformed first, then multiplayer, then the local check, then locked.
        assert_eq!(hotbar_verdict(&HotbarFacts { slot: 12, net_mode: 1, ..ok() }), HotbarVerdict::Malformed);
        assert_eq!(hotbar_verdict(&HotbarFacts { net_mode: 1, local: false, ..ok() }), HotbarVerdict::Multiplayer);
        assert_eq!(hotbar_verdict(&HotbarFacts { local: false, word: Some(HotbarWord { locked: true }), ..ok() }), HotbarVerdict::NotLocal);
    }

    #[test]
    fn op_24_has_the_layout_of_the_proposal() {
        let c = hotbar_call(7).expect("the call builds");
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_HOTBAR_SELECT, 7, 0]);
    }

    fn record(slot: i32, word: i32) -> PlayerCommand {
        OutWriter::done().int(slot).int(0).int(word).build().unwrap()
    }

    fn run(slot: i32, word: i32, rec: PlayerRecord, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        let mut items = crate::player::tests::item_table();
        crate::player::tests::run_item_entry(PLAYER_ENTRY_HOTBAR_SELECT, record(slot, word), rec, PlayerFacts::default(), input, &mut items)
    }

    #[test]
    fn a_select_through_the_entry_yields_op_24_and_waits_for_its_resume() {
        let (st, state, c) = run(4, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!(st, 0);
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_HOTBAR_SELECT, 4, 0]);
        assert_eq!({ state.phase }, P_SELECT_AFTER);
    }

    #[test]
    fn declines_through_the_entry_yield_nothing() {
        let (st, state, _) = run(4, 0, PlayerRecord::default(), PlayerWorldInput { net_mode: 1, ..Default::default() });
        assert_ne!(st, 0, "multiplayer declines");
        assert_ne!({ state.phase }, P_SELECT_AFTER);
        let (st, state, _) = run(4, 1, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "a locked hotbar declines");
        assert_ne!({ state.phase }, P_SELECT_AFTER);
        let other = PlayerRecord { who_am_i: 3, ..PlayerRecord::default() };
        let (st, state, _) = run(4, 0, other, PlayerWorldInput { my_player: 0, ..Default::default() });
        assert_ne!(st, 0, "another player's record declines");
        assert_ne!({ state.phase }, P_SELECT_AFTER);
        let (st, state, _) = run(10, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "slot 10 declines (malformed)");
        assert_ne!({ state.phase }, P_SELECT_AFTER);
    }
}
