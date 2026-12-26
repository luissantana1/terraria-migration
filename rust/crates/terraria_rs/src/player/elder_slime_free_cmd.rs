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

/// Bit 0 `hovered` (`flag2`).
pub(crate) const FREE_BIT_HOVERED: i32 = 1 << 0;
/// Bit 1 `click` (`mouseRight && npcChatRelease`).
pub(crate) const FREE_BIT_CLICK: i32 = 1 << 1;
/// Bit 2 `talking_to_this` (`player.talkNPC == i`).
pub(crate) const FREE_BIT_TALKING_THIS: i32 = 1 << 2;
/// Bit 3 `has_slime` (`TryFreeingElderSlime`'s item scan finds item 327).
pub(crate) const FREE_BIT_HAS_SLIME: i32 = 1 << 3;
/// Bit 4 `shimmer_transparent` (`NPC.CurrentlyShimmerTransparent()`: the hover loop skips the NPC).
pub(crate) const FREE_BIT_SHIMMER_TRANSPARENT: i32 = 1 << 4;
const FREE_WORD_RESERVED: i32 = !((1 << 5) - 1);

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

#[cfg(test)]
mod elder_slime_free_tests {
    use super::*;

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        let w = FreeWord { hovered: true, click: true, talking_this: false, has_slime: true, shimmer_transparent: false };
        assert_eq!(FreeWord::decode(w.encode()), Some(w));
        assert_eq!(FreeWord::decode(1 << 5), None, "bit 5 is reserved");
        assert_eq!(FreeWord::decode(1 << 4), Some(FreeWord { shimmer_transparent: true, ..FreeWord::default() }), "bit 4 is the shimmer fact");
        assert_eq!(FreeWord::decode(-1), None, "a negative word is malformed");
    }

}
