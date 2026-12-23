//! Plan 70 8e3 dresser (decision 108): the clothes window's Save, Cancel and voice sample, local command kind 18
//! (`PLAYER_LOCAL_CMD_DRESSER_APPEARANCE`), entry 912 (`PLAYER_ENTRY_DRESSER_APPEARANCE`), unit 57.
//!
//! Pristine facts (`Main.cs`, the clothes window):
//! * `OpenClothesWindow` (45064) saves the six colours, the skin variant, the voice variant and the voice pitch (`oldClothesColor`,
//!   `oldClothesStyle`, `oldVoiceStyle`, `oldVoicePitch`) and sets `clothesWindow`. No sync.
//! * The picker, the clothing and voice cycles (`CycleClothingStyle`, `CycleVoiceStyle`) and the pitch drag write the MANAGED
//!   player live, as the frame or the click runs. They send nothing. The preview is `dresserInterfaceDummy` (client-kept), not the sim.
//! * Save (`SaveClothesWindow`, 45118; the Change click, `npcChatFocus1 && mouseLeft && mouseLeftRelease`, 45317): the colours are fixed
//!   (`FixItemsUsingPlayerColours`), sound 7, `clothesWindow` off, `NetMessage.SendData(4)`. This is the only commit: the appearance sync.
//! * Cancel (`CancelClothesWindow(quiet)`, 45093; the Cancel click, `npcChatFocus2`, 45322; the gate cancel, 45130-45135; the quiet close
//!   of `CloseAll`): the saved colours and variants go back on the player, the dummy takes the saved pitch, the colours are fixed,
//!   sound 11 unless quiet. Cancel does NOT restore the player's voice pitch (only the dummy's): kept as vanilla.
//! * Voice sample (the voice box click, 45564-45580, and the pitch drag, 45618-45636): the dummy plays `PlayHurtSound` with the
//!   player's voice variant and pitch, then `dresserInterfaceDummy.voicePitchOffset = voiceVariant` (the saved dummy voice VARIANT
//!   becomes the preview's PITCH). Kept as vanilla (decision 110).
//!
//! Decisions applied: the sim holds no appearance (colours, skin, voice and pitch are managed or client-kept), so the record carries
//! no colours. Cancel's restore reads the managed saved values (`oldClothesColor` etc.): six colours do not fit two ints. Window and
//! gate facts are sender bits, as the hair. `netMode != 0` declines, as the hair and the reforge do (decision 75).
//!
//! Layout (16 bytes, `ints`):
//! * `ints[0]` the selector: [`DRESSER_SAVE`] 1, [`DRESSER_CANCEL`] 2, [`DRESSER_VOICE_SAMPLE`] 3.
//! * `ints[1]` the value: the sample's voice variant (0..=[`DRESSER_VOICE_MAX`], `PlayerVoiceID.Sets.Colors` has 4 entries); 0 for Save
//!   and Cancel.
//! * `ints[2]` the facts word [`DresserWord`] (bits 0..=5; bits 6 and 7 are reserved and decline; a negative word declines).
//!
//! Output: an accepted record yields ONE op 18 (`SLOT_FX_DRESSER_APPLY`) with `[866, 18, selector, flags, voice]`. The flags are
//! [`DRESSER_FX_QUIET`] (1) for a quiet Cancel, else 0. Nothing is written natively. Every other verdict declines (nothing runs).

use super::*;

/// Whether the native pump runs this unit's entry.
pub const ADMITTED: bool = true;

/// The phase after the op 18 yield: DONE.
pub const P_DRESSER_AFTER: u16 = 1;

/// Selector 1: `SaveClothesWindow` (the appearance sync and the close).
pub const DRESSER_SAVE: i32 = 1;
/// Selector 2: `CancelClothesWindow` (the restore of the saved values).
pub const DRESSER_CANCEL: i32 = 2;
/// Selector 3: the voice sample (the box click and the pitch drag), with the quirk of decision 110.
pub const DRESSER_VOICE_SAMPLE: i32 = 3;
/// The largest voice variant (`PlayerVoiceID.Sets.Colors` has entries 0..=3).
pub const DRESSER_VOICE_MAX: i32 = 3;
/// `SLOT_FX_DRESSER_APPLY` flag 1: a quiet Cancel (no sound 11).
pub const DRESSER_FX_QUIET: i32 = 1;

/// The facts bits in use (0..=5).
const DRESSER_FACT_BITS: i32 = 0x3F;

/// The facts word (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DresserWord {
    /// `clothesWindow`.
    pub window_open: bool,
    /// `npcChatFocus1 && mouseLeft && mouseLeftRelease` (the Change click).
    pub click_save: bool,
    /// `npcChatFocus2 && mouseLeft && mouseLeftRelease` (the Cancel click).
    pub click_cancel: bool,
    /// The `quiet` argument of `CancelClothesWindow` (the quiet close of `CloseAll`).
    pub quiet: bool,
    /// `dresser_gate_open` and in range and the dresser tile active (the window is drawn).
    pub gate_clear: bool,
    /// The voice box click, or a pitch drag frame that plays the sample.
    pub sample_click: bool,
}

impl DresserWord {
    /// Decodes the word; `None` for a negative word or any reserved bit (6 and up) set.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & !DRESSER_FACT_BITS != 0 {
            return None;
        }
        Some(Self {
            window_open: word & 1 != 0,
            click_save: word & (1 << 1) != 0,
            click_cancel: word & (1 << 2) != 0,
            quiet: word & (1 << 3) != 0,
            gate_clear: word & (1 << 4) != 0,
            sample_click: word & (1 << 5) != 0,
        })
    }

    /// The word for these facts (the inverse of [`DresserWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.window_open as i32)
            | ((self.click_save as i32) << 1)
            | ((self.click_cancel as i32) << 2)
            | ((self.quiet as i32) << 3)
            | ((self.gate_clear as i32) << 4)
            | ((self.sample_click as i32) << 5)
    }
}

/// What the verdict reads. `word` is `None` when the word did not decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DresserFacts {
    pub selector: i32,
    pub voice: i32,
    pub word: Option<DresserWord>,
    /// `Main.netMode`.
    pub net_mode: i32,
}

/// The verdict for one dresser record, in the pristine order (the shape of the record, the multiplayer gate, the window, the click).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DresserVerdict {
    /// An unknown selector, a missing or reserved facts word, a value that does not fit the selector, or a click bit that the selector
    /// never has (for example Save with the quiet bit).
    Malformed,
    /// `Main.netMode != 0`: declined, the managed window runs.
    Multiplayer,
    /// The window is not open, or (Save and the sample) the gate is not clear.
    WindowClosed,
    /// Save without the Change click, or the sample without the sample click.
    NoClick,
    /// `SaveClothesWindow`: op 18 with selector 1.
    Save,
    /// `CancelClothesWindow`: op 18 with selector 2 (the quiet flag when the word says so).
    Cancel,
    /// The voice sample: op 18 with selector 3.
    Sample,
}

/// The dresser verdict (see the enum for the order).
pub fn dresser_verdict(f: &DresserFacts) -> DresserVerdict {
    let Some(w) = f.word else {
        return DresserVerdict::Malformed;
    };
    let shape_ok = match f.selector {
        DRESSER_SAVE => f.voice == 0 && !w.click_cancel && !w.quiet && !w.sample_click,
        DRESSER_CANCEL => f.voice == 0 && !w.click_save && !w.sample_click && !(w.quiet && w.click_cancel),
        DRESSER_VOICE_SAMPLE => (0..=DRESSER_VOICE_MAX).contains(&f.voice) && !w.click_save && !w.click_cancel && !w.quiet,
        _ => false,
    };
    if !shape_ok {
        return DresserVerdict::Malformed;
    }
    if f.net_mode != 0 {
        return DresserVerdict::Multiplayer;
    }
    match f.selector {
        DRESSER_SAVE => {
            if !w.window_open || !w.gate_clear {
                DresserVerdict::WindowClosed
            } else if !w.click_save {
                DresserVerdict::NoClick
            } else {
                DresserVerdict::Save
            }
        }
        DRESSER_VOICE_SAMPLE => {
            if !w.window_open || !w.gate_clear {
                DresserVerdict::WindowClosed
            } else if !w.sample_click {
                DresserVerdict::NoClick
            } else {
                DresserVerdict::Sample
            }
        }
        _ => {
            if !w.window_open {
                DresserVerdict::WindowClosed
            } else {
                DresserVerdict::Cancel
            }
        }
    }
}

/// CALL 866 op 18 (`SLOT_FX_DRESSER_APPLY`): i2 the selector, i3 the flags ([`DRESSER_FX_QUIET`]), i4 the voice variant (the sample's).
pub fn dresser_call(selector: i32, flags: i32, voice: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_DRESSER_APPLY).int(selector).int(flags).int(voice).build()
}

/// The entry (`PLAYER_ENTRY_DRESSER_APPEARANCE`). Declines (nothing written) for every verdict except Save, Cancel and Sample; those
/// yield op 18 and nothing else is written natively.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let selector = a.int()?;
    let voice = a.int()?;
    let word_raw = a.int()?;
    let facts = DresserFacts { selector, voice, word: DresserWord::decode(word_raw), net_mode: state.input.local_net_mode() };
    let quiet = matches!(facts.word, Some(w) if w.quiet);
    match dresser_verdict(&facts) {
        DresserVerdict::Save | DresserVerdict::Cancel | DresserVerdict::Sample => {
            let flags = if quiet { DRESSER_FX_QUIET } else { 0 };
            let c = dresser_call(selector, flags, voice)?;
            yield_at(state, P_DRESSER_AFTER, c)
        }
        DresserVerdict::Malformed | DresserVerdict::Multiplayer | DresserVerdict::WindowClosed | DresserVerdict::NoClick => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 18: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch: the start at phase 0 without a host result, the resume after op 18.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_DRESSER_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired (unit 57 admits entry 912 only).
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_DRESSER_APPEARANCE
}

#[cfg(test)]
mod dresser_tests {
    use super::*;

    /// A valid save: the window open, the gate clear, the Change click.
    fn save_ok() -> DresserFacts {
        DresserFacts {
            selector: DRESSER_SAVE,
            voice: 0,
            word: Some(DresserWord { window_open: true, click_save: true, gate_clear: true, ..Default::default() }),
            net_mode: 0,
        }
    }

    /// A valid cancel: the window open, the Cancel click.
    fn cancel_ok() -> DresserFacts {
        DresserFacts {
            selector: DRESSER_CANCEL,
            voice: 0,
            word: Some(DresserWord { window_open: true, click_cancel: true, ..Default::default() }),
            net_mode: 0,
        }
    }

    /// A valid voice sample for voice variant 2: the window open, the gate clear, the sample click.
    fn sample_ok() -> DresserFacts {
        DresserFacts {
            selector: DRESSER_VOICE_SAMPLE,
            voice: 2,
            word: Some(DresserWord { window_open: true, gate_clear: true, sample_click: true, ..Default::default() }),
            net_mode: 0,
        }
    }

    fn with_word(f: DresserFacts, edit: impl Fn(&mut DresserWord)) -> DresserFacts {
        let mut w = f.word.unwrap();
        edit(&mut w);
        DresserFacts { word: Some(w), ..f }
    }

    #[test]
    fn kind_18_and_entry_912_are_wired() {
        assert_eq!(PLAYER_LOCAL_CMD_DRESSER_APPEARANCE, 18);
        assert_eq!(PLAYER_ENTRY_DRESSER_APPEARANCE, 912);
        assert_eq!(SLOT_FX_DRESSER_APPLY, 18, "op 18 is the next free op after 17");
        assert_eq!(DRESSER_FX_QUIET, 1);
        assert!(admits(PLAYER_ENTRY_DRESSER_APPEARANCE));
        assert!(player_admitted(PLAYER_ENTRY_DRESSER_APPEARANCE), "912 is wired (kind 18, unit 57)");
        assert!(!player_admitted(PLAYER_ENTRY_NPC_INTERACT + 1), "921 is not wired");
        assert!(player_admitted(PLAYER_ENTRY_HAIR_BUY), "911 stays the hair buy, unit 56 (wired)");
        assert_eq!(PLAYER_UNIT_DRESSER, 57);
        assert!(PLAYER_UNIT_COUNT >= 58, "unit 57 is the dresser: the unit count grows by one (10b-8 adds units 58 and up)");
        assert!(PLAYER_ENTRY_SLOTS >= 928);
        assert_eq!(player_item_rows(PLAYER_ENTRY_DRESSER_APPEARANCE), 0, "the dresser reads no item rows");
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_DRESSER_APPEARANCE, reserved: 0, ints: [1, 0, 1 | 2 | 16] };
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_DRESSER_APPEARANCE));
    }

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = DresserWord { window_open: true, click_save: false, click_cancel: true, quiet: false, gate_clear: true, sample_click: true };
        assert_eq!(DresserWord::decode(w.encode()), Some(w));
        assert_eq!(DresserWord::decode(1 << 6), None, "bit 6 is reserved");
        assert_eq!(DresserWord::decode(1 << 7), None, "bit 7 is reserved");
        assert_eq!(DresserWord::decode(-1), None, "a negative word is malformed");
        assert_eq!(DresserWord::decode(0), Some(DresserWord::default()));
        assert_eq!(DresserWord::decode(0x3F).map(|w| w.encode()), Some(0x3F), "all six bits round trip");
    }

    #[test]
    fn the_accepted_selectors_are_save_cancel_and_sample() {
        assert_eq!(dresser_verdict(&save_ok()), DresserVerdict::Save);
        assert_eq!(dresser_verdict(&cancel_ok()), DresserVerdict::Cancel);
        assert_eq!(dresser_verdict(&sample_ok()), DresserVerdict::Sample);
    }

    #[test]
    fn a_cancel_without_a_click_is_accepted_as_the_gate_or_quiet_close() {
        // The gate's cancel (45130) and CloseAll(quiet) carry no click bit; the window must still be open.
        let gate = with_word(cancel_ok(), |w| w.click_cancel = false);
        assert_eq!(dresser_verdict(&gate), DresserVerdict::Cancel);
        let quiet = with_word(gate, |w| w.quiet = true);
        assert_eq!(dresser_verdict(&quiet), DresserVerdict::Cancel);
    }

    #[test]
    fn malformed_selector_value_or_word_declines() {
        assert_eq!(dresser_verdict(&DresserFacts { selector: 0, ..save_ok() }), DresserVerdict::Malformed);
        assert_eq!(dresser_verdict(&DresserFacts { selector: 4, ..save_ok() }), DresserVerdict::Malformed);
        assert_eq!(dresser_verdict(&DresserFacts { selector: -1, ..save_ok() }), DresserVerdict::Malformed);
        assert_eq!(dresser_verdict(&DresserFacts { word: None, ..save_ok() }), DresserVerdict::Malformed);
        assert_eq!(dresser_verdict(&DresserFacts { voice: 1, ..save_ok() }), DresserVerdict::Malformed, "Save carries no voice");
        assert_eq!(dresser_verdict(&DresserFacts { voice: 1, ..cancel_ok() }), DresserVerdict::Malformed, "Cancel carries no voice");
        assert_eq!(dresser_verdict(&DresserFacts { voice: -1, ..sample_ok() }), DresserVerdict::Malformed, "the voice variant is 0..=3");
        assert_eq!(dresser_verdict(&DresserFacts { voice: DRESSER_VOICE_MAX + 1, ..sample_ok() }), DresserVerdict::Malformed);
    }

    #[test]
    fn a_click_bit_the_selector_never_has_declines() {
        assert_eq!(dresser_verdict(&with_word(save_ok(), |w| w.click_cancel = true)), DresserVerdict::Malformed, "Save and Cancel clicks are exclusive");
        assert_eq!(dresser_verdict(&with_word(save_ok(), |w| w.quiet = true)), DresserVerdict::Malformed, "a Save is never quiet");
        assert_eq!(dresser_verdict(&with_word(save_ok(), |w| w.sample_click = true)), DresserVerdict::Malformed);
        assert_eq!(dresser_verdict(&with_word(cancel_ok(), |w| w.click_save = true)), DresserVerdict::Malformed, "a Cancel is never the Change click");
        assert_eq!(dresser_verdict(&with_word(cancel_ok(), |w| w.sample_click = true)), DresserVerdict::Malformed);
        assert_eq!(dresser_verdict(&with_word(cancel_ok(), |w| w.click_cancel = false)), DresserVerdict::Cancel);
        assert_eq!(dresser_verdict(&with_word(cancel_ok(), |w| { w.quiet = true; w.click_cancel = false; })), DresserVerdict::Cancel, "a quiet Cancel without the Cancel click is the CloseAll path");
        assert_eq!(dresser_verdict(&with_word(cancel_ok(), |w| w.quiet = true)), DresserVerdict::Malformed, "a quiet Cancel is never the Cancel click");
        assert_eq!(dresser_verdict(&with_word(sample_ok(), |w| w.click_save = true)), DresserVerdict::Malformed);
        assert_eq!(dresser_verdict(&with_word(sample_ok(), |w| w.click_cancel = true)), DresserVerdict::Malformed);
        assert_eq!(dresser_verdict(&with_word(sample_ok(), |w| w.quiet = true)), DresserVerdict::Malformed);
    }

    #[test]
    fn multiplayer_declines_every_selector() {
        assert_eq!(dresser_verdict(&DresserFacts { net_mode: 1, ..save_ok() }), DresserVerdict::Multiplayer);
        assert_eq!(dresser_verdict(&DresserFacts { net_mode: 2, ..cancel_ok() }), DresserVerdict::Multiplayer);
        assert_eq!(dresser_verdict(&DresserFacts { net_mode: 1, ..sample_ok() }), DresserVerdict::Multiplayer);
    }

    #[test]
    fn a_closed_window_declines() {
        assert_eq!(dresser_verdict(&with_word(save_ok(), |w| w.window_open = false)), DresserVerdict::WindowClosed);
        assert_eq!(dresser_verdict(&with_word(cancel_ok(), |w| w.window_open = false)), DresserVerdict::WindowClosed, "CancelClothesWindow does nothing when the window is closed");
        assert_eq!(dresser_verdict(&with_word(sample_ok(), |w| w.window_open = false)), DresserVerdict::WindowClosed);
    }

    #[test]
    fn the_gate_closes_save_and_the_sample_but_not_cancel() {
        assert_eq!(dresser_verdict(&with_word(save_ok(), |w| w.gate_clear = false)), DresserVerdict::WindowClosed, "chat text, inventory, chest, shop, talk NPC or guide menu");
        assert_eq!(dresser_verdict(&with_word(sample_ok(), |w| w.gate_clear = false)), DresserVerdict::WindowClosed);
        assert_eq!(dresser_verdict(&with_word(cancel_ok(), |w| w.gate_clear = false)), DresserVerdict::Cancel, "the gate's own cancel runs when the gate is shut");
    }

    #[test]
    fn save_and_the_sample_need_their_click() {
        assert_eq!(dresser_verdict(&with_word(save_ok(), |w| w.click_save = false)), DresserVerdict::NoClick);
        assert_eq!(dresser_verdict(&with_word(sample_ok(), |w| w.sample_click = false)), DresserVerdict::NoClick);
    }

    #[test]
    fn op_18_has_the_layout_of_the_proposal() {
        let s = dresser_call(DRESSER_SAVE, 0, 0).expect("the call builds");
        assert_eq!({ s.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_DRESSER_APPLY, 1, 0, 0], "save: selector 1, no flags");
        let q = dresser_call(DRESSER_CANCEL, DRESSER_FX_QUIET, 0).expect("the call builds");
        assert_eq!({ q.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_DRESSER_APPLY, 2, 1, 0], "quiet cancel: flag 1");
        let v = dresser_call(DRESSER_VOICE_SAMPLE, 0, 3).expect("the call builds");
        assert_eq!({ v.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_DRESSER_APPLY, 3, 0, 3], "sample: selector 3, the voice variant last");
    }

    fn record(selector: i32, voice: i32, word: i32) -> PlayerCommand {
        OutWriter::done().int(selector).int(voice).int(word).build().unwrap()
    }

    #[test]
    fn a_save_through_the_entry_yields_op_18_with_flags_0() {
        let mut items = crate::player::tests::item_table();
        let word = DresserWord { window_open: true, click_save: true, gate_clear: true, ..Default::default() };
        let (_, state, c) = crate::player::tests::run_item_entry(PLAYER_ENTRY_DRESSER_APPEARANCE, record(DRESSER_SAVE, 0, word.encode()), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_DRESSER_APPLY, 1, 0, 0]);
        assert_eq!({ state.phase }, P_DRESSER_AFTER, "the save waits for op 18's resume");
    }

    #[test]
    fn a_quiet_cancel_through_the_entry_yields_op_18_with_the_quiet_flag() {
        let mut items = crate::player::tests::item_table();
        let word = DresserWord { window_open: true, quiet: true, ..Default::default() };
        let (_, state, c) = crate::player::tests::run_item_entry(PLAYER_ENTRY_DRESSER_APPEARANCE, record(DRESSER_CANCEL, 0, word.encode()), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_DRESSER_APPLY, 2, DRESSER_FX_QUIET, 0]);
        assert_eq!({ state.phase }, P_DRESSER_AFTER);
    }

    #[test]
    fn a_sample_through_the_entry_yields_op_18_with_the_voice_variant() {
        let mut items = crate::player::tests::item_table();
        let word = DresserWord { window_open: true, gate_clear: true, sample_click: true, ..Default::default() };
        let (_, _, c) = crate::player::tests::run_item_entry(PLAYER_ENTRY_DRESSER_APPEARANCE, record(DRESSER_VOICE_SAMPLE, 1, word.encode()), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_DRESSER_APPLY, 3, 0, 1]);
    }
}
