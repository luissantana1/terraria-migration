//! Plan 70 8e1 follow-up C (decision 95): the elder slime's free, local command kind 15 (`PLAYER_LOCAL_CMD_ELDER_SLIME_FREE`), entry 909
//! (`PLAYER_ENTRY_ELDER_SLIME_FREE`, unit 56). The pristine click is the elder branch of `Main.HoverOverNPCs` (Main.cs 43922-43935, type 685):
//! `if (!player.dead) { noThrow = 4; if (mouseRight && npcChatRelease) { npcChatRelease = false; (gamepad: releaseInventory)
//! if (player.talkNPC != i && !player.tileInteractionHappened && TryFreeingElderSlime(i)) { NPC.TransformElderSlime(i); SoundEngine.PlaySound(22); } } }`.
//!
//! `TryFreeingElderSlime` (Main.cs 44012) takes one elder slime (item 327) from the inventory or the open void bag. `NPC.TransformElderSlime`
//! (NPC.cs 19179) sets the static `unlockedSlimeOldSpawn`, sends a net message, `nPC.Transform(679)` and a particle spawn, then sound 22.
//!
//! Decision 101 (CALL op 16, `SLOT_FX_ELDER_SLIME_FREE`, approved, added in follow-up D): the native checks run here, and a `Free` verdict
//! yields op 16 with the NPC slot. The managed executor runs `TryFreeingElderSlime`, the transform and the sound. The transform is a
//! managed effect, so the item take is not split out as a native row write: the whole free is the op. The entry writes no sim field
//! before the op. Every other verdict declines and the managed click runs as before.
//!
//! Command layout: `ints[0]` the NPC slot (0..`NPC_SLOTS`), `ints[1]` the facts word [`FreeWord`], `ints[2]` reserved (must be 0).
//! Facts word bits: 0 `hovered` (`flag2`: the mouse is over the slime's box, or the smart cursor's NPC), 1 `click` (`mouseRight &&
//! npcChatRelease`), 2 `talking_to_this` (`player.talkNPC == i`), 3 `has_slime` (`FindItemInInventoryOrOpenVoidBag(327) != -1`: the
//! item scan is the managed side, the item table is not packed for this entry), 4 `shimmer_transparent` (`NPC.CurrentlyShimmerTransparent()`,
//! the hover loop's skip: a sender fact, `NpcPeer` has no shimmer field); bits 5..31 reserved (must be 0).
//! `dead` and `tileInteractionHappened` are the sim's record.
//!
//! Verdict order (the pristine order): `Malformed`, `NoNpc` (the slot has no row, or the row is inactive), `ShimmerTransparent` (the
//! loop's skip), `NotElderSlime` (type != 685), `NoHover`, `Dead`, `NoClick`, `AlreadyTalking`, `TileInteraction`, `NoSlime`, `Free`
//! (valid: yields op 16). Only `Free` yields; every other verdict declines.

use super::*;

pub const ADMITTED: bool = true;

pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_ELDER_SLIME_FREE
}

/// Bit 0 `hovered` (`flag2`).
pub const FREE_BIT_HOVERED: i32 = 1 << 0;
/// Bit 1 `click` (`mouseRight && npcChatRelease`).
pub const FREE_BIT_CLICK: i32 = 1 << 1;
/// Bit 2 `talking_to_this` (`player.talkNPC == i`).
pub const FREE_BIT_TALKING_THIS: i32 = 1 << 2;
/// Bit 3 `has_slime` (`TryFreeingElderSlime`'s item scan finds item 327).
pub const FREE_BIT_HAS_SLIME: i32 = 1 << 3;
/// Bit 4 `shimmer_transparent` (`NPC.CurrentlyShimmerTransparent()`: the hover loop skips the NPC).
pub const FREE_BIT_SHIMMER_TRANSPARENT: i32 = 1 << 4;
const FREE_WORD_RESERVED: i32 = !((1 << 5) - 1);

/// The NPC type of the elder slime (`NPCID` 685).
pub const FREE_ELDER_SLIME_TYPE: i32 = 685;

/// The facts word `ints[1]` (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FreeWord {
    pub hovered: bool,
    pub click: bool,
    pub talking_this: bool,
    pub has_slime: bool,
    pub shimmer_transparent: bool,
}

impl FreeWord {
    /// Decodes the word; `None` for a negative word or any reserved bit set.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & FREE_WORD_RESERVED != 0 {
            return None;
        }
        Some(Self {
            hovered: word & FREE_BIT_HOVERED != 0,
            click: word & FREE_BIT_CLICK != 0,
            talking_this: word & FREE_BIT_TALKING_THIS != 0,
            has_slime: word & FREE_BIT_HAS_SLIME != 0,
            shimmer_transparent: word & FREE_BIT_SHIMMER_TRANSPARENT != 0,
        })
    }

    /// The word for these facts (the inverse of [`FreeWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.hovered as i32) * FREE_BIT_HOVERED
            | (self.click as i32) * FREE_BIT_CLICK
            | (self.talking_this as i32) * FREE_BIT_TALKING_THIS
            | (self.has_slime as i32) * FREE_BIT_HAS_SLIME
            | (self.shimmer_transparent as i32) * FREE_BIT_SHIMMER_TRANSPARENT
    }
}

/// What the verdict reads: the slot, the facts word (`None` when malformed), the NPC row (`None` when the slot has no row) and
/// the sim's record fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeFacts {
    pub slot: i32,
    pub word: Option<FreeWord>,
    pub npc: Option<NpcPeer>,
    pub dead: bool,
    pub tile_interaction: bool,
}

/// The verdict for one elder slime click, in the pristine order of the module comment. Every verdict declines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeVerdict {
    Malformed,
    NoNpc,
    NotElderSlime,
    NoHover,
    Dead,
    NoClick,
    AlreadyTalking,
    TileInteraction,
    NoSlime,
    /// The hover loop skips a shimmer-transparent NPC (`CurrentlyShimmerTransparent`, Main.cs 43888).
    ShimmerTransparent,
    /// The click is valid: op 16 (`SLOT_FX_ELDER_SLIME_FREE`) runs the managed free.
    Free,
}

pub fn free_verdict(f: &FreeFacts) -> FreeVerdict {
    let (true, Some(word)) = ((0..NPC_SLOTS as i32).contains(&f.slot), f.word) else {
        return FreeVerdict::Malformed;
    };
    let Some(npc) = f.npc else {
        return FreeVerdict::NoNpc;
    };
    if { npc.active } == 0 {
        return FreeVerdict::NoNpc;
    }
    if word.shimmer_transparent {
        return FreeVerdict::ShimmerTransparent;
    }
    if { npc.npc_type } != FREE_ELDER_SLIME_TYPE {
        return FreeVerdict::NotElderSlime;
    }
    if !word.hovered {
        return FreeVerdict::NoHover;
    }
    if f.dead {
        return FreeVerdict::Dead;
    }
    if !word.click {
        return FreeVerdict::NoClick;
    }
    if word.talking_this {
        return FreeVerdict::AlreadyTalking;
    }
    if f.tile_interaction {
        return FreeVerdict::TileInteraction;
    }
    if !word.has_slime {
        return FreeVerdict::NoSlime;
    }
    FreeVerdict::Free
}

/// The phase after the op 16 yield: DONE.
pub const P_ELDER_SLIME_FREE_AFTER: u16 = 1;

/// CALL 866 op 16 (`SLOT_FX_ELDER_SLIME_FREE`): i2 the NPC slot.
pub fn elder_slime_free_call(slot: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_ELDER_SLIME_FREE).int(slot).build()
}

/// The entry (`PLAYER_ENTRY_ELDER_SLIME_FREE`). Only `Free` yields (op 16); every other verdict declines (nothing is written).
pub fn start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let slot = a.int()?;
    let word = a.int()?;
    let reserved = a.int()?;
    let facts = FreeFacts {
        slot,
        word: if reserved == 0 { FreeWord::decode(word) } else { None },
        npc: ctx.npc(slot).copied(),
        dead: state.record.dead != 0,
        tile_interaction: state.record.tile_interaction_happened != 0,
    };
    match free_verdict(&facts) {
        FreeVerdict::Free => {
            let c = elder_slime_free_call(slot)?;
            yield_at(state, P_ELDER_SLIME_FREE_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 16: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The entry arguments (`PLAYER_ENTRY_ELDER_SLIME_FREE`) of a kind 15 record: the three ints as they are.
pub fn elder_slime_free_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

#[cfg(test)]
mod elder_slime_free_tests {
    use super::*;

    /// An elder slime (685) at slot 9, alive, hovered, clicked, with the item.
    fn ok() -> FreeFacts {
        let npc = NpcPeer { active: 1, npc_type: FREE_ELDER_SLIME_TYPE, ..NpcPeer::default() };
        FreeFacts {
            slot: 9,
            word: Some(FreeWord { hovered: true, click: true, talking_this: false, has_slime: true, shimmer_transparent: false }),
            npc: Some(npc),
            dead: false,
            tile_interaction: false,
        }
    }

    #[test]
    fn the_elder_slime_free_is_kind_15_and_entry_909() {
        assert_eq!(PLAYER_LOCAL_CMD_ELDER_SLIME_FREE, 15);
        assert_eq!(PLAYER_ENTRY_ELDER_SLIME_FREE, 909);
        assert!(super::super::u56_slot::admits(PLAYER_ENTRY_ELDER_SLIME_FREE));
        assert!(player_admitted(PLAYER_ENTRY_ELDER_SLIME_FREE));
        assert!(player_admitted(PLAYER_ENTRY_NPC_TALK), "908 stays wired");
        assert!(!player_admitted(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY + 1), "918 is not wired");
        assert_eq!(player_item_rows(PLAYER_ENTRY_ELDER_SLIME_FREE), 0, "the item scan is the facts bit, no rows");
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_ELDER_SLIME_FREE, reserved: 0, ints: [9, 0b1111, 0] };
        let a = elder_slime_free_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [9, 0b1111, 0]);
    }

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = FreeWord { hovered: true, click: true, talking_this: false, has_slime: true, shimmer_transparent: false };
        assert_eq!(FreeWord::decode(w.encode()), Some(w));
        assert_eq!(FreeWord::decode(1 << 5), None, "bit 5 is reserved");
        assert_eq!(FreeWord::decode(1 << 4), Some(FreeWord { shimmer_transparent: true, ..FreeWord::default() }), "bit 4 is the shimmer fact");
        assert_eq!(FreeWord::decode(-1), None, "a negative word is malformed");
    }

    #[test]
    fn a_bad_slot_or_word_is_malformed() {
        assert_eq!(free_verdict(&FreeFacts { slot: 200, ..ok() }), FreeVerdict::Malformed);
        assert_eq!(free_verdict(&FreeFacts { word: None, ..ok() }), FreeVerdict::Malformed);
    }

    #[test]
    fn a_missing_or_inactive_npc_is_no_npc() {
        assert_eq!(free_verdict(&FreeFacts { npc: None, ..ok() }), FreeVerdict::NoNpc);
        let mut inactive = ok();
        inactive.npc = Some(NpcPeer { active: 0, npc_type: FREE_ELDER_SLIME_TYPE, ..NpcPeer::default() });
        assert_eq!(free_verdict(&inactive), FreeVerdict::NoNpc);
    }

    #[test]
    fn another_npc_is_not_the_elder_slime() {
        let mut other = ok();
        other.npc = Some(NpcPeer { active: 1, npc_type: 22, ..NpcPeer::default() });
        assert_eq!(free_verdict(&other), FreeVerdict::NotElderSlime);
    }

    #[test]
    fn no_hover_dead_no_click_talking_and_tile_interaction_decline_in_order() {
        let no_hover = FreeFacts { word: Some(FreeWord { hovered: false, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(free_verdict(&no_hover), FreeVerdict::NoHover);
        assert_eq!(free_verdict(&FreeFacts { dead: true, ..ok() }), FreeVerdict::Dead);
        let no_click = FreeFacts { word: Some(FreeWord { click: false, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(free_verdict(&no_click), FreeVerdict::NoClick);
        let talking = FreeFacts { word: Some(FreeWord { talking_this: true, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(free_verdict(&talking), FreeVerdict::AlreadyTalking);
        assert_eq!(free_verdict(&FreeFacts { tile_interaction: true, ..ok() }), FreeVerdict::TileInteraction);
    }

    #[test]
    fn no_slime_declines() {
        let none = FreeFacts { word: Some(FreeWord { has_slime: false, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(free_verdict(&none), FreeVerdict::NoSlime);
    }

    #[test]
    fn a_shimmer_transparent_slime_is_skipped_before_the_checks() {
        let shimmer = FreeFacts { word: Some(FreeWord { shimmer_transparent: true, ..ok().word.unwrap() }), ..ok() };
        assert_eq!(free_verdict(&shimmer), FreeVerdict::ShimmerTransparent);
        assert_eq!(free_verdict(&ok()), FreeVerdict::Free, "the bit clear is not the skip");
    }

    #[test]
    fn a_valid_click_is_free_and_yields_op_16_then_done() {
        assert_eq!(free_verdict(&ok()), FreeVerdict::Free);
        assert_eq!(SLOT_FX_ELDER_SLIME_FREE, 16);
        let mut state = PlayerState::default();
        state.args = OutWriter::done().int(9).int(ok().word.unwrap().encode()).int(0).build().unwrap();
        state.args.kind = PLAYER_ENTRY_ELDER_SLIME_FREE as u16;
        let npcs: Vec<NpcPeer> = (0..NPC_SLOTS).map(|i| if i == 9 { ok().npc.unwrap() } else { NpcPeer::default() }).collect();
        let inp = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &inp, players: &[], npcs: &npcs, projectiles: &[], items: &[] };
        let before = state.record;
        let c = start(&mut state, &ctx).expect("the free yields op 16");
        assert_eq!({ c.ints }[..3], [PLAYER_CALL_SLOT_FX, SLOT_FX_ELDER_SLIME_FREE, 9], "op 16: the slot");
        assert_eq!({ state.phase }, P_ELDER_SLIME_FREE_AFTER);
        assert_eq!(state.record, before, "no sim field is written before the op");
        let d = drive(&mut state, &ctx).expect("the resume is DONE");
        assert_eq!({ d.kind }, PLAYER_CMD_DONE);
        assert_eq!({ state.waiting }, PLAYER_CMD_DONE);
    }

    #[test]
    fn every_other_verdict_declines_in_the_entry() {
        let declined = |f: FreeFacts| {
            let mut state = PlayerState::default();
            state.record.dead = f.dead as _;
            state.record.tile_interaction_happened = f.tile_interaction as _;
            let word = f.word.map(|w| w.encode()).unwrap_or(-1);
            state.args = OutWriter::done().int(f.slot).int(word).int(0).build().unwrap();
            state.args.kind = PLAYER_ENTRY_ELDER_SLIME_FREE as u16;
            let npcs: Vec<NpcPeer> = (0..NPC_SLOTS).map(|i| if i == 9 { f.npc.unwrap_or_default() } else { NpcPeer::default() }).collect();
            let inp = PlayerWorldInput::default();
            let ctx = PlayerContext { input: &inp, players: &[], npcs: &npcs, projectiles: &[], items: &[] };
            start(&mut state, &ctx)
        };
        assert_eq!(declined(FreeFacts { word: Some(FreeWord { has_slime: false, ..ok().word.unwrap() }), ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(FreeFacts { dead: true, ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(FreeFacts { tile_interaction: true, ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(FreeFacts { word: Some(FreeWord { shimmer_transparent: true, ..ok().word.unwrap() }), ..ok() }), Err(PLAYER_ERR_DECLINED));
        assert_eq!(declined(FreeFacts { word: None, ..ok() }), Err(PLAYER_ERR_DECLINED));
    }
}
