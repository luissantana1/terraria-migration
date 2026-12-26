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

/// Bit 0 `hovered` (`flag2`).
pub(crate) const TALK_BIT_HOVERED: i32 = 1 << 0;
/// Bit 1 `click` (`mouseRight && npcChatRelease`).
pub(crate) const TALK_BIT_CLICK: i32 = 1 << 1;
/// Bit 2 `in_reach` (the town gate's `worldRegion.Intersects`).
pub(crate) const TALK_BIT_IN_REACH: i32 = 1 << 2;
/// Bit 3 `smart_this` (the smart cursor's NPC).
pub(crate) const TALK_BIT_SMART_THIS: i32 = 1 << 3;
/// Bit 4 `owned_651` (`ownedProjectileCounts[651] > 0`).
pub(crate) const TALK_BIT_OWNED_651: i32 = 1 << 4;
/// Bit 5 `talking_to_this` (`player.talkNPC == i`).
pub(crate) const TALK_BIT_TALKING_THIS: i32 = 1 << 5;
/// Bit 6 `shimmer_transparent` (`NPC.CurrentlyShimmerTransparent()`: the hover loop skips the NPC).
pub(crate) const TALK_BIT_SHIMMER_TRANSPARENT: i32 = 1 << 6;
const TALK_WORD_RESERVED: i32 = !((1 << 7) - 1);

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

#[cfg(test)]
mod npc_talk_tests {
    use super::*;

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = TalkWord { hovered: true, click: false, in_reach: true, smart_this: false, owned_651: true, talking_this: false, shimmer_transparent: true };
        assert_eq!(TalkWord::decode(w.encode()), Some(w));
        assert_eq!(TalkWord::decode(1 << 7), None, "bit 7 is reserved");
        assert_eq!(TalkWord::decode(1 << 6), Some(TalkWord { shimmer_transparent: true, ..TalkWord::default() }), "bit 6 is the shimmer fact");
        assert_eq!(TalkWord::decode(-1), None, "a negative word is malformed");
    }

}
