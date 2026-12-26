//! Plan 72 10a.6 (user decisions 2026-12-18, item 2): the banner claim, local command kind 25 (`PLAYER_LOCAL_CMD_CLAIM_BANNER`),
//! entry 919 (`PLAYER_ENTRY_CLAIM_BANNER`), unit 57 (after the hotbar's 918; inside the unit's 16 slots 912..927, so
//! `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts (`UI/BannerClaimingUI.cs` 189-199 `TryClaimingBanner`, `GameContent/BannerSystem.cs`): the claim click calls
//! `RequestBannerClaim(banner, amount)`, which adds the banner's item to the fake cursor and sends a claim request. Under the
//! loopback (netMode 0) the host runs `HandleBannerClaimRequest`: amount below 1 becomes 1, the granted amount is
//! `min(amount, claimableBanners[banner])`, the count drops by it, a count of 0 clears `newBanner`, and the response gives the
//! item to the mouse cursor (`Main.playerInventory`, not dead, `mouseItem.TryAddStack`) or spawns the rest (`QuickSpawnItem`).
//! The fake cursor add and remove cancel, so the net effect is the grant. The window's `ClearNewBanner` (the highlight) is a
//! host write too, so the record carries it (user decision: the host clears the `newBanner` highlight from a command).
//!
//! Why the executor is C#: `claimableBanners`, `newBanner` and the mouse cursor are managed statics (`BannerSystem`, `Main`), not
//! sim fields. So the sim checks the record and yields CALL 866 op 25 (`SLOT_FX_CLAIM_BANNER`); the executor (`PlayerSlotCalls.cs`,
//! `SlotCall.ClaimBanner`) does the grant with the same rules, as ops 20-24 do for their managed writes.
//!
//! Layout (`ints`): `ints[0]` the banner (0..=292, `BannerSystem.MaxBannerTypes` 293), `ints[1]` the amount (1..=65535, the
//! ushort of `HandleBannerClaimRequest`; 0 only with `clear_new`: the hover's clear, no grant), `ints[2]` the facts word
//! ([`ClaimWord`]: bit 0 `clear_new`, the host clears the banner's `newBanner` highlight; bits 1..=30 reserved; a negative word
//! or a reserved bit is malformed). Amount 0 without `clear_new` is malformed.
//!
//! Verdicts, in this order: `Malformed` (word, banner, amount), `Multiplayer` (`netMode != 0` without the linked host's local
//! scope `PLAYER_WORLD_LINKED_LOCAL`, declines until step 13, decision 113), `NotLocal`, `Claim` (yields op 25).
//!
//! Output: ONE op, CALL 866 op 25: i2 the banner, i3 the amount, i4 `clear_new` (0 or 1). Declines (nothing yielded) otherwise.

const CLAIM_WORD_BITS: i32 = 0x1;

/// The facts word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClaimWord {
    /// The host clears the banner's `newBanner` highlight (`BannerSystem.ClearNewBanner`).
    pub clear_new: bool,
}

impl ClaimWord {
    /// The word, or `None` for a negative word or a reserved bit.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & !CLAIM_WORD_BITS != 0 {
            return None;
        }
        Some(Self { clear_new: word & 1 != 0 })
    }

    /// The word's bits (the inverse of [`ClaimWord::decode`]).
    pub fn encode(self) -> i32 {
        self.clear_new as i32
    }
}

#[cfg(test)]
mod claim_banner_tests {
    use super::*;

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        assert_eq!(ClaimWord::decode(0), Some(ClaimWord { clear_new: false }));
        assert_eq!(ClaimWord::decode(1), Some(ClaimWord { clear_new: true }));
        assert_eq!(ClaimWord::decode(2), None, "bit 1 is reserved");
        assert_eq!(ClaimWord::decode(-1), None);
    }

}
