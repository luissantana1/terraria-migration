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

use super::*;

/// The entry is wired (unit 57 admits entry 914).
pub const ADMITTED: bool = true;

/// The phase after the CALL 631 yield: DONE.
pub const P_EMOTE_AFTER: u16 = 1;

/// `EmoteID.Count` (151: ids 0 to 150; `trs_ui::emote_id::COUNT`).
pub const EMOTE_COUNT: i32 = 151;

/// The 27 unlock flags in word order (bit `2 + index`), the field order of `trs_ui::emote_menu::EmoteUnlocks`.
pub const UNLOCK_NAMES: [&str; 27] = [
    "downedGoblins", "downedFrost", "downedPirates", "downedMartians", "downedBoss1", "downedBoss2", "downedSlimeKing", "downedDeerclops",
    "downedQueenBee", "downedBoss3", "hardMode", "downedQueenSlime", "downedMechBoss1", "downedMechBoss3", "downedMechBoss2",
    "downedPlantBoss", "downedGolemBoss", "downedFishron", "downedEmpressOfLight", "downedAncientCultist", "downedMoonlord",
    "downedHalloweenTree", "downedHalloweenKing", "downedChristmasTree", "downedChristmasIceQueen", "downedChristmasSantank",
    "dd2InvasionAnyDifficulty",
];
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

/// The facts of one emote record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmoteFacts {
    /// `ints[0]`.
    pub id: i32,
    /// `ints[1]` decoded.
    pub word: Option<EmoteWord>,
    /// `ints[2]`, must be 0.
    pub reserved: i32,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// This entry's player is the local player (`who_am_i == my_player`).
    pub local: bool,
    /// `Player.dead` (`MakeLocalPlayerEmote` does nothing for a dead local player).
    pub dead: bool,
    /// The linked host's local scope (`PLAYER_WORLD_LINKED_LOCAL`, plan 72 10b): the netMode 2 host acts as the local player.
    pub linked_local: bool,
}

/// The verdict, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmoteVerdict {
    /// An id outside 0..151, a missing or reserved-bit word, or a reserved int set.
    Malformed,
    /// `Main.netMode != 0`.
    Multiplayer,
    /// The entry's player is not the local player.
    NotLocal,
    /// No click on this emote.
    NoClick,
    /// The emote menu is not open.
    MenuClosed,
    /// The id is listed only with an unlock flag that is not set.
    Locked,
    /// The local player is dead (vanilla makes no bubble).
    Dead,
    /// Yields CALL 631.
    Pick,
}

/// The emote verdict (see the enum for the order).
pub fn emote_verdict(f: &EmoteFacts) -> EmoteVerdict {
    let (Some(word), Ok(need)) = (f.word, required_unlock(f.id)) else {
        return EmoteVerdict::Malformed;
    };
    if f.reserved != 0 {
        return EmoteVerdict::Malformed;
    }
    if f.net_mode != 0 && !f.linked_local {
        return EmoteVerdict::Multiplayer;
    }
    if !f.local {
        return EmoteVerdict::NotLocal;
    }
    if !word.click {
        return EmoteVerdict::NoClick;
    }
    if !word.window_open {
        return EmoteVerdict::MenuClosed;
    }
    if let Some(bit) = need {
        if word.unlocks & (1 << bit) == 0 {
            return EmoteVerdict::Locked;
        }
    }
    if f.dead {
        return EmoteVerdict::Dead;
    }
    EmoteVerdict::Pick
}

/// CALL 631 (`PLAYER_CALL_EMOTE_LOCAL_PLAYER`): `ints[1]` the emote id.
pub fn emote_call(id: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_EMOTE_LOCAL_PLAYER).int(id).build()
}

/// The entry (`PLAYER_ENTRY_EMOTE_PICK`). Only `Pick` yields (CALL 631); every other verdict declines.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let id = a.int()?;
    let word_raw = a.int()?;
    let reserved = a.int()?;
    let facts = EmoteFacts {
        id,
        word: EmoteWord::decode(word_raw),
        reserved,
        net_mode: state.input.net_mode,
        local: state.record.who_am_i == state.input.my_player,
        dead: state.record.dead != 0,
        linked_local: state.input.has(PLAYER_WORLD_LINKED_LOCAL),
    };
    match emote_verdict(&facts) {
        EmoteVerdict::Pick => {
            let c = emote_call(id)?;
            yield_at(state, P_EMOTE_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after CALL 631: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 914.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_EMOTE_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_EMOTE_PICK
}

#[cfg(test)]
mod emote_tests {
    use super::*;

    fn ok() -> EmoteFacts {
        EmoteFacts { id: 3, word: Some(EmoteWord { window_open: true, click: true, unlocks: 0 }), reserved: 0, net_mode: 0, local: true, dead: false, linked_local: false }
    }

    #[test]
    fn the_linked_local_scope_admits_netmode_2_and_real_multiplayer_still_declines() {
        // Plan 72 10b: the linked host (netMode 2 with the local scope bit) emotes as the local player.
        assert_eq!(emote_verdict(&EmoteFacts { net_mode: 2, linked_local: true, ..ok() }), EmoteVerdict::Pick);
        assert_eq!(emote_verdict(&EmoteFacts { net_mode: 2, linked_local: true, local: false, ..ok() }), EmoteVerdict::NotLocal);
        assert_eq!(emote_verdict(&EmoteFacts { net_mode: 2, linked_local: true, dead: true, ..ok() }), EmoteVerdict::Dead);
        assert_eq!(emote_verdict(&EmoteFacts { id: 500, net_mode: 2, linked_local: true, ..ok() }), EmoteVerdict::Malformed, "malformed still first");
        // Real multiplayer (no scope bit) still declines.
        assert_eq!(emote_verdict(&EmoteFacts { net_mode: 2, ..ok() }), EmoteVerdict::Multiplayer);
        assert_eq!(emote_verdict(&EmoteFacts { net_mode: 1, ..ok() }), EmoteVerdict::Multiplayer);
    }

    fn with(f: EmoteFacts, change: impl Fn(&mut EmoteWord)) -> EmoteFacts {
        let mut w = f.word.unwrap();
        change(&mut w);
        EmoteFacts { word: Some(w), ..f }
    }

    #[test]
    fn kind_20_is_entry_914_and_reuses_call_631() {
        assert_eq!(PLAYER_LOCAL_CMD_EMOTE_PICK, 20);
        assert_eq!(PLAYER_ENTRY_EMOTE_PICK, 914);
        assert_eq!(PLAYER_CALL_EMOTE_LOCAL_PLAYER, 631);
        assert!(admits(PLAYER_ENTRY_EMOTE_PICK));
        assert!(player_admitted(PLAYER_ENTRY_EMOTE_PICK), "914 is wired (kind 20, unit 57)");
        assert!(player_admitted(PLAYER_ENTRY_PYLON_TELEPORT), "913 stays the pylon");
        assert_eq!(PLAYER_ENTRY_EMOTE_PICK >> 4, PLAYER_UNIT_DRESSER, "914 is inside unit 57");
        assert_eq!(player_item_rows(PLAYER_ENTRY_EMOTE_PICK), 0);
        assert_eq!(PLAYER_ENTRY_SLOTS, 928, "not raised");
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_EMOTE_PICK, reserved: 0, ints: [3, 3, 0] };
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_EMOTE_PICK));
    }

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        let w = EmoteWord { window_open: true, click: false, unlocks: 0x5A5A5A5 & UNLOCK_BITS as u32 };
        assert_eq!(EmoteWord::decode(w.encode()), Some(w));
        assert_eq!(EmoteWord::decode(0x1FFF_FFFF).map(|w| w.encode()), Some(0x1FFF_FFFF), "all 29 bits round trip");
        assert_eq!(EmoteWord::decode(1 << 29), None, "bit 29 is reserved");
        assert_eq!(EmoteWord::decode(1 << 30), None, "bit 30 is reserved");
        assert_eq!(EmoteWord::decode(-1), None);
        assert_eq!(EmoteWord::decode(0), Some(EmoteWord::default()));
        assert_eq!(UNLOCK_NAMES.len(), 27);
    }

    #[test]
    fn an_always_listed_emote_picks() {
        assert_eq!(emote_verdict(&ok()), EmoteVerdict::Pick);
        for id in [0, 14, 100, 148, 149, 125, 145, 12, 72, 61, 98] {
            assert_eq!(emote_verdict(&EmoteFacts { id, ..ok() }), EmoteVerdict::Pick, "id {id} has no unlock flag");
        }
    }

    #[test]
    fn every_id_in_range_is_pickable_with_its_flag_and_locked_without_it() {
        let mut gated = 0;
        for id in 0..EMOTE_COUNT {
            let need = required_unlock(id).unwrap();
            let all = EmoteFacts { word: Some(EmoteWord { window_open: true, click: true, unlocks: UNLOCK_BITS }), id, ..ok() };
            assert_eq!(emote_verdict(&all), EmoteVerdict::Pick, "id {id} with every flag");
            let none = EmoteFacts { id, ..ok() };
            match need {
                None => assert_eq!(emote_verdict(&none), EmoteVerdict::Pick, "id {id}"),
                Some(bit) => {
                    gated += 1;
                    assert_eq!(emote_verdict(&none), EmoteVerdict::Locked, "id {id}");
                    let one = EmoteFacts { word: Some(EmoteWord { window_open: true, click: true, unlocks: 1 << bit }), id, ..ok() };
                    assert_eq!(emote_verdict(&one), EmoteVerdict::Pick, "id {id} with only its flag {}", UNLOCK_NAMES[bit as usize]);
                }
            }
        }
        assert_eq!(gated, 30, "4 critters and 26 bosses are gated");
    }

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

    #[test]
    fn each_gate_declines_in_order() {
        assert_eq!(emote_verdict(&EmoteFacts { word: None, ..ok() }), EmoteVerdict::Malformed);
        assert_eq!(emote_verdict(&EmoteFacts { id: -1, ..ok() }), EmoteVerdict::Malformed);
        assert_eq!(emote_verdict(&EmoteFacts { id: EMOTE_COUNT, ..ok() }), EmoteVerdict::Malformed);
        assert_eq!(emote_verdict(&EmoteFacts { reserved: 1, ..ok() }), EmoteVerdict::Malformed);
        assert_eq!(emote_verdict(&EmoteFacts { net_mode: 1, ..ok() }), EmoteVerdict::Multiplayer);
        assert_eq!(emote_verdict(&EmoteFacts { net_mode: 2, ..ok() }), EmoteVerdict::Multiplayer);
        assert_eq!(emote_verdict(&EmoteFacts { local: false, ..ok() }), EmoteVerdict::NotLocal);
        assert_eq!(emote_verdict(&with(ok(), |w| w.click = false)), EmoteVerdict::NoClick);
        assert_eq!(emote_verdict(&with(ok(), |w| w.window_open = false)), EmoteVerdict::MenuClosed);
        assert_eq!(emote_verdict(&EmoteFacts { id: 53, ..ok() }), EmoteVerdict::Locked);
        assert_eq!(emote_verdict(&EmoteFacts { dead: true, ..ok() }), EmoteVerdict::Dead);
        // The order: a malformed id wins over multiplayer, multiplayer over a missing click.
        assert_eq!(emote_verdict(&EmoteFacts { id: 500, net_mode: 1, ..ok() }), EmoteVerdict::Malformed);
        assert_eq!(emote_verdict(&EmoteFacts { net_mode: 1, ..with(ok(), |w| w.click = false) }), EmoteVerdict::Multiplayer);
        assert_eq!(emote_verdict(&EmoteFacts { dead: true, id: 53, ..ok() }), EmoteVerdict::Locked, "locked is checked before dead");
    }

    #[test]
    fn call_631_has_the_existing_layout() {
        let c = emote_call(148).expect("the call builds");
        assert_eq!({ c.ints }[..2], [PLAYER_CALL_EMOTE_LOCAL_PLAYER, 148]);
        assert_eq!({ c.kind }, PLAYER_CMD_CALL);
    }

    fn record(id: i32, word: i32, reserved: i32) -> PlayerCommand {
        OutWriter::done().int(id).int(word).int(reserved).build().unwrap()
    }

    fn run(id: i32, word: i32, reserved: i32, rec: PlayerRecord, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        let mut items = crate::player::tests::item_table();
        crate::player::tests::run_item_entry(PLAYER_ENTRY_EMOTE_PICK, record(id, word, reserved), rec, PlayerFacts::default(), input, &mut items)
    }

    fn word() -> i32 {
        ok().word.unwrap().encode()
    }

    #[test]
    fn a_pick_through_the_entry_yields_call_631_and_waits_for_its_resume() {
        let (_, state, c) = run(3, word(), 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!({ c.ints }[..2], [PLAYER_CALL_EMOTE_LOCAL_PLAYER, 3]);
        assert_eq!({ state.phase }, P_EMOTE_AFTER);
    }

    #[test]
    fn declines_through_the_entry_yield_nothing() {
        let (st, state, _) = run(3, word(), 0, PlayerRecord::default(), PlayerWorldInput { net_mode: 1, ..Default::default() });
        assert_ne!(st, 0, "multiplayer declines");
        assert_ne!({ state.phase }, P_EMOTE_AFTER);
        let not_local = PlayerRecord { who_am_i: 2, ..PlayerRecord::default() };
        let (st, state, _) = run(3, word(), 0, not_local, PlayerWorldInput { my_player: 0, ..Default::default() });
        assert_ne!(st, 0, "another player's record declines");
        assert_ne!({ state.phase }, P_EMOTE_AFTER);
        let dead = PlayerRecord { dead: 1, ..PlayerRecord::default() };
        let (st, state, _) = run(3, word(), 0, dead, PlayerWorldInput::default());
        assert_ne!(st, 0, "a dead player declines");
        assert_ne!({ state.phase }, P_EMOTE_AFTER);
        let (st, _, _) = run(151, word(), 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "an id past the count declines");
        let (st, _, _) = run(3, word(), 1, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "a reserved int declines");
    }
}
