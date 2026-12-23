//! Plan 70 8f v58 (decision 118): the teleport pylon's click on the full map, local command kind 19
//! (`PLAYER_LOCAL_CMD_PYLON_TELEPORT`), entry 913 (`PLAYER_ENTRY_PYLON_TELEPORT`), unit 57 (after the dresser's entry 912).
//!
//! Pristine facts (`Map/TeleportPylonsMapLayer.cs`, `Draw` 30-111; `GameContent/TeleportPylonsSystem.cs`):
//! * A pylon is drawn and clickable only when `IsRevealed` (113-120): `!Main.teamBasedSpawnsSeed`, else `Main.Map.IsRevealed(x, y)`.
//!   The reveal is the client's discovered copy (decision 117): a sender fact.
//! * A click on a pylon (`mouseLeft && mouseLeftRelease`, 84) sets `cancelWormHole` and reads the pylon's `onScreen` flag from the
//!   draw context (72-79). On screen (96-101): `mouseLeftRelease = false`, `mapFullscreen = false`,
//!   `PlayerInput.LockGamepadButtons("MouseLeft")`, `PylonSystem.RequestTeleportation(info, LocalPlayer)`, `SoundEngine.PlaySound(11)`.
//!   Off screen (102-109) the map pans to the pylon instead: a UI-only change, so this command declines it.
//! * `IsPlayerNearAPylon` (39, 209) only colours the draw. The click does not check it: the server checks the range, the NPCs and
//!   the biome (`TeleportPylonsSystem.HandleTeleportRequest`), so the native side does not check them either.
//!
//! Layout (`ints`): `ints[0]` the index into the v58 pylon list (`UiSection::pylons`, 0 up to [`UI_PYLON_MAX`]); `ints[1]` the facts
//! word ([`PylonWord`]: bit 0 `map_open` (`Main.mapFullscreen`), 1 `revealed`, 2 `on_screen`, 3 `click`, 4 `listed`: the index is in the
//! v58 list, a sender fact because the player module does not carry the UI section; bits 5..=7 reserved); `ints[2]` reserved (0).
//!
//! Output: ONE op, CALL 866 op 19 (`SLOT_FX_PYLON_TELEPORT`): i2 the index, i3 0 (reserved). The C# executor re-checks the index
//! against the managed `Main.PylonSystem.Pylons` and runs the click's effects (`PlayerSlotCalls.cs`). Multiplayer
//! (`Main.netMode != 0`) declines, as the other kinds do (the server path is step 13).

use super::*;
use crate::sim::snapshot::UI_PYLON_MAX;

/// The entry is wired (unit 57 admits entry 913 only, beside the dresser's 912).
pub const ADMITTED: bool = true;

/// The phase after the op 19 yield: DONE.
pub const P_PYLON_AFTER: u16 = 1;

/// The facts bits in use (0..=4).
const PYLON_WORD_BITS: i32 = 0x1F;

/// The facts word (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PylonWord {
    /// `Main.mapFullscreen`.
    pub map_open: bool,
    /// `TeleportPylonsMapLayer.IsRevealed` for this pylon.
    pub revealed: bool,
    /// The pylon's `onScreen` flag from the draw context (the teleport branch; off screen pans instead).
    pub on_screen: bool,
    /// The click: `mouseLeft && mouseLeftRelease` over this pylon.
    pub click: bool,
    /// The index is in the v58 pylon list (the managed side's check).
    pub listed: bool,
}

impl PylonWord {
    /// The word, or `None` for a negative word or a reserved bit.
    pub fn decode(word: i32) -> Option<Self> {
        if !(0..=PYLON_WORD_BITS).contains(&word) {
            return None;
        }
        Some(Self {
            map_open: word & 1 != 0,
            revealed: word & 2 != 0,
            on_screen: word & 4 != 0,
            click: word & 8 != 0,
            listed: word & 16 != 0,
        })
    }

    /// The word's bits (the inverse of [`PylonWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.map_open as i32) | ((self.revealed as i32) << 1) | ((self.on_screen as i32) << 2) | ((self.click as i32) << 3) | ((self.listed as i32) << 4)
    }
}

/// The facts of one pylon record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PylonFacts {
    /// `ints[0]`: the index into the v58 list.
    pub index: i32,
    /// `ints[1]` decoded; `None` for a negative word or a reserved bit.
    pub word: Option<PylonWord>,
    /// `ints[2]`: reserved, must be 0.
    pub reserved: i32,
    /// `Main.netMode`.
    pub net_mode: i32,
}

/// The verdict for one pylon record, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PylonVerdict {
    /// An index outside 0..[`UI_PYLON_MAX`], a missing facts word, or a reserved int set.
    Malformed,
    /// `Main.netMode != 0`: declined, the managed click runs.
    Multiplayer,
    /// No click on this pylon.
    NoClick,
    /// The full map is not open.
    MapClosed,
    /// The pylon is not revealed (its click is not drawn).
    NotRevealed,
    /// The pylon is off screen: the click pans the map (UI only), so this command declines.
    OffScreen,
    /// The index is not in the v58 list (the sender's fact).
    NotListed,
    /// The teleport: op 19 is yielded; the managed `RequestTeleportation` runs in the executor.
    Teleport,
}

/// The pylon verdict (see the enum for the order).
pub fn pylon_verdict(f: &PylonFacts) -> PylonVerdict {
    let Some(word) = f.word else {
        return PylonVerdict::Malformed;
    };
    if !(0..UI_PYLON_MAX as i32).contains(&f.index) || f.reserved != 0 {
        return PylonVerdict::Malformed;
    }
    if f.net_mode != 0 {
        return PylonVerdict::Multiplayer;
    }
    if !word.click {
        return PylonVerdict::NoClick;
    }
    if !word.map_open {
        return PylonVerdict::MapClosed;
    }
    if !word.revealed {
        return PylonVerdict::NotRevealed;
    }
    if !word.on_screen {
        return PylonVerdict::OffScreen;
    }
    if !word.listed {
        return PylonVerdict::NotListed;
    }
    PylonVerdict::Teleport
}

/// CALL 866 op 19 (`SLOT_FX_PYLON_TELEPORT`): i2 the pylon index, i3 the reserved 0.
pub fn pylon_call(index: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_PYLON_TELEPORT).int(index).int(0).build()
}

/// The entry (`PLAYER_ENTRY_PYLON_TELEPORT`). Declines (nothing written, nothing yielded) for every verdict except `Teleport`,
/// which yields op 19 and nothing else is written natively (the coins are not spent: vanilla's teleport is free).
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let index = a.int()?;
    let word_raw = a.int()?;
    let reserved = a.int()?;
    let facts = PylonFacts { index, word: PylonWord::decode(word_raw), reserved, net_mode: state.input.local_net_mode() };
    match pylon_verdict(&facts) {
        PylonVerdict::Teleport => {
            let c = pylon_call(index)?;
            yield_at(state, P_PYLON_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 19: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 913: the start at phase 0 without a host result, the resume after op 19.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_PYLON_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired (unit 57 admits entry 913 through this module).
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_PYLON_TELEPORT
}

#[cfg(test)]
mod pylon_tests {
    use super::*;

    /// A valid teleport: the map open, the pylon revealed, on screen, clicked, listed.
    fn ok() -> PylonFacts {
        PylonFacts {
            index: 2,
            word: Some(PylonWord { map_open: true, revealed: true, on_screen: true, click: true, listed: true }),
            reserved: 0,
            net_mode: 0,
        }
    }

    fn with(f: PylonFacts, change: impl Fn(&mut PylonWord)) -> PylonFacts {
        let mut w = f.word.unwrap();
        change(&mut w);
        PylonFacts { word: Some(w), ..f }
    }

    #[test]
    fn kind_19_is_entry_913_and_op_19() {
        assert_eq!(PLAYER_LOCAL_CMD_PYLON_TELEPORT, 19);
        assert_eq!(PLAYER_ENTRY_PYLON_TELEPORT, 913);
        assert_eq!(SLOT_FX_PYLON_TELEPORT, 19);
        assert_eq!(P_PYLON_AFTER, 1);
        assert!(admits(PLAYER_ENTRY_PYLON_TELEPORT));
        assert!(super::super::player_admitted(PLAYER_ENTRY_PYLON_TELEPORT), "913 is wired (kind 19, unit 57)");
        assert!(super::super::player_admitted(PLAYER_ENTRY_DRESSER_APPEARANCE), "912 stays the dresser");
        assert!(!super::super::player_admitted(PLAYER_ENTRY_NPC_INTERACT + 1), "922 is not wired");
    }

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        assert_eq!(PylonWord::decode(0x1F), Some(PylonWord { map_open: true, revealed: true, on_screen: true, click: true, listed: true }));
        for bits in 0..32 {
            let w = PylonWord::decode(bits).expect("bits 0..=4 are the facts");
            assert_eq!(w.encode(), bits);
        }
        assert_eq!(PylonWord::decode(0x20), None, "bit 5 is reserved");
        assert_eq!(PylonWord::decode(-1), None, "a negative word is malformed");
    }

    #[test]
    fn a_full_word_teleports() {
        assert_eq!(pylon_verdict(&ok()), PylonVerdict::Teleport);
    }

    #[test]
    fn each_gate_declines_in_order() {
        assert_eq!(pylon_verdict(&PylonFacts { word: None, ..ok() }), PylonVerdict::Malformed);
        assert_eq!(pylon_verdict(&PylonFacts { index: -1, ..ok() }), PylonVerdict::Malformed);
        assert_eq!(pylon_verdict(&PylonFacts { index: UI_PYLON_MAX as i32, ..ok() }), PylonVerdict::Malformed);
        assert_eq!(pylon_verdict(&PylonFacts { reserved: 1, ..ok() }), PylonVerdict::Malformed);
        assert_eq!(pylon_verdict(&PylonFacts { net_mode: 1, ..ok() }), PylonVerdict::Multiplayer);
        assert_eq!(pylon_verdict(&with(ok(), |w| w.click = false)), PylonVerdict::NoClick);
        assert_eq!(pylon_verdict(&with(ok(), |w| w.map_open = false)), PylonVerdict::MapClosed);
        assert_eq!(pylon_verdict(&with(ok(), |w| w.revealed = false)), PylonVerdict::NotRevealed);
        assert_eq!(pylon_verdict(&with(ok(), |w| w.on_screen = false)), PylonVerdict::OffScreen, "off screen pans, it does not teleport");
        assert_eq!(pylon_verdict(&with(ok(), |w| w.listed = false)), PylonVerdict::NotListed);
    }

    #[test]
    fn the_last_index_of_the_list_is_valid() {
        assert_eq!(pylon_verdict(&PylonFacts { index: UI_PYLON_MAX as i32 - 1, ..ok() }), PylonVerdict::Teleport);
    }

    #[test]
    fn op_19_has_the_layout_of_the_proposal() {
        let c = pylon_call(3).expect("the call builds");
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_PYLON_TELEPORT, 3, 0], "index 3, reserved 0");
    }

    fn record(index: i32, word: i32, reserved: i32) -> PlayerCommand {
        OutWriter::done().int(index).int(word).int(reserved).build().unwrap()
    }

    #[test]
    fn a_teleport_through_the_entry_yields_op_19_and_waits_for_its_resume() {
        let mut items = crate::player::tests::item_table();
        let word = ok().word.unwrap().encode();
        let (_, state, c) = crate::player::tests::run_item_entry(PLAYER_ENTRY_PYLON_TELEPORT, record(2, word, 0), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_PYLON_TELEPORT, 2, 0]);
        assert_eq!({ state.phase }, P_PYLON_AFTER);
    }

    #[test]
    fn a_declined_click_through_the_entry_yields_nothing() {
        let mut items = crate::player::tests::item_table();
        let word = PylonWord { map_open: true, revealed: true, on_screen: false, click: true, listed: true }.encode();
        let (_, state, _) = crate::player::tests::run_item_entry(PLAYER_ENTRY_PYLON_TELEPORT, record(2, word, 0), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_ne!({ state.phase }, P_PYLON_AFTER, "an off screen click does not teleport");
    }
}
