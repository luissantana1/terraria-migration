//! Plan 70 8e1 follow-up C (decision 95): the town NPC chat click, local command kind 14 (`PLAYER_LOCAL_CMD_NPC_TALK`), entry 908
//! (`PLAYER_ENTRY_NPC_TALK`, unit 56). The pristine click is `Main.HoverOverNPCs` (Main.cs 43893-44023), the branch of a non-elder NPC
//! with `flag3` (the town gate, or the smart cursor's NPC), `!player.dead`, then `mouseRight && npcChatRelease`, then
//! `talkNPC != i && !tileInteractionHappened`: `IngameUIWindows.CloseAll(quiet)`, `dropItemCheck`, `SetTalkNPC(i)`, `npcChatText =
//! GetChat()`, `SoundEngine.PlaySound(24)`. The loop skips an NPC that is inactive or `CurrentlyShimmerTransparent()` before anything.
//!
//! Decision 101 (CALL op 15, `SLOT_FX_NPC_TALK`, approved, added in follow-up D): the native checks run here (the verdict below), and a
//! `Talk` verdict yields op 15 with the NPC slot; the managed executor runs the click effects, which are managed state and host
//! effects (`talkNPC` is not a sim field, the chat text is a localized string). `Talk` is the only verdict that yields; every other
//! verdict declines and the managed body runs the click as before. The entry writes no sim field (no native effect before the op),
//! so a decline of the executor after the op loses no coins or items: the click simply does not happen (plan 70 "8e1 follow-up D").
//!
//! Command layout: `ints[0]` the NPC slot (0..`NPC_SLOTS`), `ints[1]` the facts word [`TalkWord`], `ints[2]` reserved (must be 0).
//! Facts word bits: 0 `hovered` (`flag2`: the mouse is over the NPC's box, or the smart cursor's NPC), 1 `click` (`mouseRight &&
//! npcChatRelease`), 2 `in_reach` (`worldRegion.Intersects` of the NPC's rect: the town gate's reach test, from the player's position),
//! 3 `smart_this` (`SmartInteractShowingGenuine && SmartInteractNPC == i`), 4 `owned_651` (`ownedProjectileCounts[651] > 0`), 5
//! `talking_to_this` (`player.talkNPC == i`), 6 `shimmer_transparent` (`NPC.CurrentlyShimmerTransparent()`, the loop's skip; a sender
//! fact because `NpcPeer` carries no shimmer field, plan 70 "8e1 follow-up D status"); bits 7..31 reserved (must be 0). The reach,
//! the owned count and the shimmer state are not sim rows, so the sender computes them. `stinky`, `mouseInterface`, `dead` and
//! `tileInteractionHappened` are the sim's record.
//!
//! Verdict order (the pristine order): `Malformed`, `NoNpc` (the slot is out of range, or the row is inactive), `ShimmerTransparent`
//! (the loop's skip), `ElderSlime` (type 685: kind 15's branch), `NotHoverable` (the type and AI exclusions of the hover gate), `NoHover`,
//! `NotTarget` (the town gate or the smart cursor, closed by 651, `stinky` and `mouseInterface`), `Dead`, `NoClick`, `AlreadyTalking`,
//! `TileInteraction`, `Talk` (valid: yields op 15). Every other verdict declines: the entry writes nothing and returns `PLAYER_ERR_DECLINED`.

use super::*;

pub const ADMITTED: bool = true;

pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_NPC_TALK
}

/// Bit 0 `hovered` (`flag2`).
pub const TALK_BIT_HOVERED: i32 = 1 << 0;
/// Bit 1 `click` (`mouseRight && npcChatRelease`).
pub const TALK_BIT_CLICK: i32 = 1 << 1;
/// Bit 2 `in_reach` (the town gate's `worldRegion.Intersects`).
pub const TALK_BIT_IN_REACH: i32 = 1 << 2;
/// Bit 3 `smart_this` (the smart cursor's NPC).
pub const TALK_BIT_SMART_THIS: i32 = 1 << 3;
/// Bit 4 `owned_651` (`ownedProjectileCounts[651] > 0`).
pub const TALK_BIT_OWNED_651: i32 = 1 << 4;
/// Bit 5 `talking_to_this` (`player.talkNPC == i`).
pub const TALK_BIT_TALKING_THIS: i32 = 1 << 5;
/// Bit 6 `shimmer_transparent` (`NPC.CurrentlyShimmerTransparent()`: the hover loop skips the NPC).
pub const TALK_BIT_SHIMMER_TRANSPARENT: i32 = 1 << 6;
const TALK_WORD_RESERVED: i32 = !((1 << 7) - 1);

/// The NPC slot range of the click (`Main.maxNPCs`).
pub const TALK_SLOTS: i32 = NPC_SLOTS as i32;

/// The facts word `ints[1]` (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TalkWord {
    pub hovered: bool,
    pub click: bool,
    pub in_reach: bool,
    pub smart_this: bool,
    pub owned_651: bool,
    pub talking_this: bool,
    pub shimmer_transparent: bool,
}

impl TalkWord {
    /// Decodes the word; `None` for a negative word or any reserved bit set.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & TALK_WORD_RESERVED != 0 {
            return None;
        }
        Some(Self {
            hovered: word & TALK_BIT_HOVERED != 0,
            click: word & TALK_BIT_CLICK != 0,
            in_reach: word & TALK_BIT_IN_REACH != 0,
            smart_this: word & TALK_BIT_SMART_THIS != 0,
            owned_651: word & TALK_BIT_OWNED_651 != 0,
            talking_this: word & TALK_BIT_TALKING_THIS != 0,
            shimmer_transparent: word & TALK_BIT_SHIMMER_TRANSPARENT != 0,
        })
    }

    /// The word for these facts (the inverse of [`TalkWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.hovered as i32) * TALK_BIT_HOVERED
            | (self.click as i32) * TALK_BIT_CLICK
            | (self.in_reach as i32) * TALK_BIT_IN_REACH
            | (self.smart_this as i32) * TALK_BIT_SMART_THIS
            | (self.owned_651 as i32) * TALK_BIT_OWNED_651
            | (self.talking_this as i32) * TALK_BIT_TALKING_THIS
            | (self.shimmer_transparent as i32) * TALK_BIT_SHIMMER_TRANSPARENT
    }
}

/// The NPC types of the town gate besides `townNPC` (`HoverOverNPCs`, Main.cs 43941).
pub const TALK_TOWN_TYPES: [i32; 8] = [105, 106, 123, 354, 376, 579, 453, 589];

/// What the verdict reads: the slot, the facts word (`None` when malformed), the NPC row (`None` when the slot has no row), and the
/// sim's record fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TalkFacts {
    pub slot: i32,
    pub word: Option<TalkWord>,
    pub npc: Option<NpcPeer>,
    pub dead: bool,
    pub stinky: bool,
    pub mouse_interface: bool,
    pub tile_interaction: bool,
}

/// The verdict for one town NPC chat click, in the pristine order of the module comment. Only `Talk` yields (op 15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TalkVerdict {
    Malformed,
    NoNpc,
    ElderSlime,
    NotHoverable,
    NoHover,
    NotTarget,
    Dead,
    NoClick,
    AlreadyTalking,
    TileInteraction,
    /// The hover loop skips a shimmer-transparent NPC (`CurrentlyShimmerTransparent`, Main.cs 43888).
    ShimmerTransparent,
    /// The click is valid: op 15 (`SLOT_FX_NPC_TALK`) runs the managed effects.
    Talk,
}

/// The NPC type of the elder slime (its own click, kind 15).
pub const TALK_ELDER_SLIME_TYPE: i32 = 685;

pub fn talk_verdict(f: &TalkFacts) -> TalkVerdict {
    let (true, Some(word)) = ((0..TALK_SLOTS).contains(&f.slot), f.word) else {
        return TalkVerdict::Malformed;
    };
    let Some(npc) = f.npc else {
        return TalkVerdict::NoNpc;
    };
    let active = { npc.active } != 0;
    if !active {
        return TalkVerdict::NoNpc;
    }
    if word.shimmer_transparent {
        return TalkVerdict::ShimmerTransparent;
    }
    let npc_type = { npc.npc_type };
    if npc_type == TALK_ELDER_SLIME_TYPE {
        return TalkVerdict::ElderSlime;
    }
    let ai_style = { npc.ai_style };
    let ai = { npc.ai };
    // The hover gate's exclusions (Main.cs 43905): 85, 341, 629 and AI style 87 unless ai[0] != 0; 694 with ai[3] == 3; 690; 488.
    let plain_or_moving = (npc_type != 85 && npc_type != 341 && npc_type != 629 && ai_style != 87) || ai[0] != 0.0;
    let excluded = !plain_or_moving || (npc_type == 694 && ai[3] == 3.0) || npc_type == 690 || npc_type == 488;
    if excluded {
        return TalkVerdict::NotHoverable;
    }
    if !word.hovered {
        return TalkVerdict::NoHover;
    }
    // flag3: the smart cursor's NPC, or a town NPC in reach. Then the closes of 651, stinky and the mouse interface.
    let town = ({ npc.town_npc } != 0) || TALK_TOWN_TYPES.contains(&npc_type);
    let mut flag3 = word.smart_this || (town && word.in_reach);
    if word.owned_651 || f.stinky || f.mouse_interface {
        flag3 = false;
    }
    if !flag3 {
        return TalkVerdict::NotTarget;
    }
    if f.dead {
        return TalkVerdict::Dead;
    }
    if !word.click {
        return TalkVerdict::NoClick;
    }
    if word.talking_this {
        return TalkVerdict::AlreadyTalking;
    }
    if f.tile_interaction {
        return TalkVerdict::TileInteraction;
    }
    TalkVerdict::Talk
}

/// The phase after the op 15 yield: DONE.
pub const P_NPC_TALK_AFTER: u16 = 1;

/// CALL 866 op 15 (`SLOT_FX_NPC_TALK`): i2 the NPC slot, i3 the flags (reserved, 0).
pub fn npc_talk_call(slot: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_NPC_TALK).int(slot).int(0).build()
}

/// The entry (`PLAYER_ENTRY_NPC_TALK`). Only `Talk` yields (op 15, the managed click effects); every other verdict declines
/// (nothing is written, the managed click runs). The entry writes no sim field before the op.
pub fn start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let slot = a.int()?;
    let word = a.int()?;
    let reserved = a.int()?;
    let facts = TalkFacts {
        slot,
        word: if reserved == 0 { TalkWord::decode(word) } else { None },
        npc: ctx.npc(slot).copied(),
        dead: state.record.dead != 0,
        stinky: state.record.stinky != 0,
        mouse_interface: state.record.mouse_interface != 0,
        tile_interaction: state.record.tile_interaction_happened != 0,
    };
    match talk_verdict(&facts) {
        TalkVerdict::Talk => {
            let c = npc_talk_call(slot)?;
            yield_at(state, P_NPC_TALK_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 15: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The entry arguments (`PLAYER_ENTRY_NPC_TALK`) of a kind 14 record: the three ints as they are.
pub fn npc_talk_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

#[cfg(test)]
mod npc_talk_tests {
    use super::*;

    /// A town NPC (type 22, the `townNPC` flag) at slot 7, alive, hovered and clicked, in reach.
    fn ok() -> TalkFacts {
        let npc = NpcPeer { active: 1, town_npc: 1, npc_type: 22, ai_style: 7, ..NpcPeer::default() };
        TalkFacts {
            slot: 7,
            word: Some(TalkWord { hovered: true, click: true, in_reach: true, ..TalkWord::default() }),
            npc: Some(npc),
            dead: false,
            stinky: false,
            mouse_interface: false,
            tile_interaction: false,
        }
    }

    fn with_npc(f: TalkFacts, edit: impl Fn(&mut NpcPeer)) -> TalkFacts {
        let mut npc = f.npc.unwrap();
        edit(&mut npc);
        TalkFacts { npc: Some(npc), ..f }
    }

    #[test]
    fn the_talk_command_is_kind_14_and_entry_908() {
        assert_eq!(PLAYER_LOCAL_CMD_NPC_TALK, 14);
        assert_eq!(PLAYER_ENTRY_NPC_TALK, 908);
        assert!(super::super::u56_slot::admits(PLAYER_ENTRY_NPC_TALK));
        assert!(player_admitted(PLAYER_ENTRY_NPC_TALK));
        assert!(player_admitted(PLAYER_ENTRY_RESPAWN_SKIP), "907 stays wired");
        assert!(player_admitted(PLAYER_ENTRY_ELDER_SLIME_FREE), "909 is the elder slime (kind 15)");
        assert!(player_admitted(PLAYER_ENTRY_HAIR_BUY), "911 is the hair buy (kind 17), wired by plan 70 8e3");
        assert!(player_admitted(PLAYER_ENTRY_DRESSER_APPEARANCE), "912 is the dresser (kind 18), wired by plan 70 8e3");
        assert!(!player_admitted(PLAYER_ENTRY_DRESSER_APPEARANCE + 1), "913 is past unit 57 and not wired");
        assert_eq!(player_item_rows(PLAYER_ENTRY_NPC_TALK), 0, "the talk reads no item rows");
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_NPC_TALK, reserved: 0, ints: [7, 0b11, 0] };
        let a = npc_talk_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [7, 0b11, 0]);
    }

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = TalkWord { hovered: true, click: false, in_reach: true, smart_this: false, owned_651: true, talking_this: false, shimmer_transparent: true };
        assert_eq!(TalkWord::decode(w.encode()), Some(w));
        assert_eq!(TalkWord::decode(1 << 7), None, "bit 7 is reserved");
        assert_eq!(TalkWord::decode(1 << 6), Some(TalkWord { shimmer_transparent: true, ..TalkWord::default() }), "bit 6 is the shimmer fact");
        assert_eq!(TalkWord::decode(-1), None, "a negative word is malformed");
    }

    #[test]
    fn a_bad_slot_or_word_is_malformed() {
        assert_eq!(talk_verdict(&TalkFacts { slot: -1, ..ok() }), TalkVerdict::Malformed);
        assert_eq!(talk_verdict(&TalkFacts { slot: TALK_SLOTS, ..ok() }), TalkVerdict::Malformed);
        assert_eq!(talk_verdict(&TalkFacts { word: None, ..ok() }), TalkVerdict::Malformed);
    }

    #[test]
    fn a_missing_or_inactive_npc_is_no_npc() {
        assert_eq!(talk_verdict(&TalkFacts { npc: None, ..ok() }), TalkVerdict::NoNpc);
        assert_eq!(talk_verdict(&with_npc(ok(), |n| n.active = 0)), TalkVerdict::NoNpc);
    }

    #[test]
    fn the_elder_slime_is_its_own_click() {
        assert_eq!(talk_verdict(&with_npc(ok(), |n| n.npc_type = 685)), TalkVerdict::ElderSlime);
    }

    #[test]
    fn the_hover_exclusions_come_first() {
        assert_eq!(talk_verdict(&with_npc(ok(), |n| { n.npc_type = 85; n.ai_style = 87; })), TalkVerdict::NotHoverable);
        assert_eq!(talk_verdict(&with_npc(ok(), |n| { n.npc_type = 690; })), TalkVerdict::NotHoverable);
        assert_eq!(talk_verdict(&with_npc(ok(), |n| { n.npc_type = 694; n.ai[3] = 3.0; })), TalkVerdict::NotHoverable);
        // A moving AI-87 NPC (ai[0] != 0) is hoverable again.
        assert_ne!(talk_verdict(&with_npc(ok(), |n| { n.npc_type = 85; n.ai_style = 87; n.ai[0] = 1.0; })), TalkVerdict::NotHoverable);
    }

    #[test]
    fn no_hover_declines() {
        let f = TalkFacts { word: Some(TalkWord { hovered: false, ..TalkWord::decode(ok().word.unwrap().encode()).unwrap() }), ..ok() };
        assert_eq!(talk_verdict(&f), TalkVerdict::NoHover);
    }

    #[test]
    fn the_town_gate_needs_reach_or_the_smart_cursor_and_no_closes() {
        let no_reach = TalkFacts { word: Some(TalkWord { hovered: true, click: true, ..TalkWord::default() }), ..ok() };
        assert_eq!(talk_verdict(&no_reach), TalkVerdict::NotTarget, "a town NPC out of reach is not a target");
        let listed = with_npc(no_reach, |n| { n.town_npc = 0; n.npc_type = 105; });
        let listed = TalkFacts { word: Some(TalkWord { in_reach: true, ..listed.word.unwrap() }), ..listed };
        assert_eq!(talk_verdict(&listed), TalkVerdict::Talk, "a listed type in reach is a target without townNPC");
        let smart = TalkFacts { word: Some(TalkWord { smart_this: true, click: true, hovered: true, ..TalkWord::default() }), ..no_reach_base() };
        assert_eq!(talk_verdict(&smart), TalkVerdict::Talk, "the smart cursor's NPC is a target");
        assert_eq!(talk_verdict(&TalkFacts { stinky: true, ..ok() }), TalkVerdict::NotTarget);
        assert_eq!(talk_verdict(&TalkFacts { mouse_interface: true, ..ok() }), TalkVerdict::NotTarget);
        let owned = TalkFacts { word: Some(TalkWord { owned_651: true, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(talk_verdict(&owned), TalkVerdict::NotTarget);
    }

    fn no_reach_base() -> TalkFacts {
        TalkFacts { word: None, ..ok() }
    }

    #[test]
    fn dead_then_no_click_then_talking_then_tile_interaction() {
        assert_eq!(talk_verdict(&TalkFacts { dead: true, ..ok() }), TalkVerdict::Dead);
        let no_click = TalkFacts { word: Some(TalkWord { click: false, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(talk_verdict(&no_click), TalkVerdict::NoClick);
        let talking = TalkFacts { word: Some(TalkWord { talking_this: true, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(talk_verdict(&talking), TalkVerdict::AlreadyTalking);
        assert_eq!(talk_verdict(&TalkFacts { tile_interaction: true, ..ok() }), TalkVerdict::TileInteraction);
    }

    #[test]
    fn a_shimmer_transparent_npc_is_skipped_before_the_type_checks() {
        let shimmer = TalkFacts { word: Some(TalkWord { shimmer_transparent: true, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(talk_verdict(&shimmer), TalkVerdict::ShimmerTransparent);
        // The loop's skip comes first: an elder slime that is shimmer-transparent is still the skip, not kind 15's branch.
        let elder = TalkFacts { word: Some(TalkWord { shimmer_transparent: true, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(talk_verdict(&with_npc(elder, |n| n.npc_type = 685)), TalkVerdict::ShimmerTransparent);
        assert_ne!(talk_verdict(&ok()), TalkVerdict::ShimmerTransparent, "the bit clear is not the skip");
    }

    #[test]
    fn a_valid_click_is_talk() {
        assert_eq!(talk_verdict(&ok()), TalkVerdict::Talk);
    }

    #[test]
    fn talk_yields_op_15_then_done_on_resume() {
        assert_eq!(SLOT_FX_NPC_TALK, 15);
        assert_eq!(P_NPC_TALK_AFTER, 1);
        let mut state = PlayerState::default();
        state.args = OutWriter::done().int(7).int(ok().word.unwrap().encode()).int(0).build().unwrap();
        state.args.kind = PLAYER_ENTRY_NPC_TALK as u16;
        let npcs: Vec<NpcPeer> = (0..NPC_SLOTS).map(|i| if i == 7 { ok().npc.unwrap() } else { NpcPeer::default() }).collect();
        let inp = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &inp, players: &[], npcs: &npcs, projectiles: &[], items: &[] };
        let before = state.record;
        let c = start(&mut state, &ctx).expect("the talk yields op 15");
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_NPC_TALK, 7, 0], "op 15: the slot, the reserved flags 0");
        assert_eq!({ state.phase }, P_NPC_TALK_AFTER);
        assert_eq!(state.record, before, "no sim field is written before the op");
        let d = drive(&mut state, &ctx).expect("the resume is DONE");
        assert_eq!({ d.kind }, PLAYER_CMD_DONE);
        assert_eq!({ state.waiting }, PLAYER_CMD_DONE);
    }

    #[test]
    fn every_other_verdict_declines_in_the_entry() {
        let declined = |f: TalkFacts| {
            let mut state = PlayerState::default();
            state.record.dead = f.dead as _;
            state.record.tile_interaction_happened = f.tile_interaction as _;
            state.record.stinky = f.stinky as _;
            state.record.mouse_interface = f.mouse_interface as _;
            let word = f.word.map(|w| w.encode()).unwrap_or(-1);
            state.args = OutWriter::done().int(f.slot).int(word).int(0).build().unwrap();
            state.args.kind = PLAYER_ENTRY_NPC_TALK as u16;
            let npcs: Vec<NpcPeer> = (0..NPC_SLOTS).map(|i| if i == 7 { f.npc.unwrap_or_default() } else { NpcPeer::default() }).collect();
            let inp = PlayerWorldInput::default();
            let ctx = PlayerContext { input: &inp, players: &[], npcs: &npcs, projectiles: &[], items: &[] };
            let before = state.record;
            let r = start(&mut state, &ctx);
            assert_eq!(state.record, before);
            r
        };
        assert_eq!(declined(TalkFacts { word: Some(TalkWord { click: false, ..ok().word.unwrap() }), ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(TalkFacts { dead: true, ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(TalkFacts { tile_interaction: true, ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(TalkFacts { word: Some(TalkWord { shimmer_transparent: true, ..ok().word.unwrap() }), ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(with_npc(ok(), |n| n.npc_type = 685)), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(TalkFacts { slot: 200, ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(TalkFacts { word: None, ..ok() }), Err(PLAYER_ERR_DECLINED));
    }
}
