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

use super::*;

/// The entry is wired (unit 57 admits entry 919).
pub const ADMITTED: bool = true;

/// The phase after the op 25 yield: DONE.
pub const P_CLAIM_AFTER: u16 = 1;

/// The number of banner types (`BannerSystem.MaxBannerTypes`).
pub const BANNER_TYPES: i32 = 293;

/// The largest claim amount (the ushort of `HandleBannerClaimRequest`).
pub const MAX_AMOUNT: i32 = 65535;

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

/// The facts of one claim record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClaimFacts {
    /// `ints[0]`.
    pub banner: i32,
    /// `ints[1]`.
    pub amount: i32,
    /// `ints[2]` decoded.
    pub word: Option<ClaimWord>,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// This entry's player is the local player.
    pub local: bool,
    /// The linked host's local scope (`PLAYER_WORLD_LINKED_LOCAL`).
    pub linked_local: bool,
}

/// The verdict, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimVerdict {
    /// A negative or reserved-bit word, a banner outside 0..=292, or an amount outside 1..=65535 (0 only with `clear_new`).
    Malformed,
    /// `Main.netMode != 0` without the linked local scope (declines until step 13).
    Multiplayer,
    /// The entry's player is not the local player.
    NotLocal,
    /// Yields op 25.
    Claim,
}

/// The claim verdict (see the enum for the order).
pub fn claim_verdict(f: &ClaimFacts) -> ClaimVerdict {
    let Some(word) = f.word else {
        return ClaimVerdict::Malformed;
    };
    if !(0..BANNER_TYPES).contains(&f.banner) {
        return ClaimVerdict::Malformed;
    }
    // A grant needs 1..=65535; amount 0 is the hover's clear alone (the word's clear_new must be set).
    let amount_ok = (1..=MAX_AMOUNT).contains(&f.amount) || (f.amount == 0 && word.clear_new);
    if !amount_ok {
        return ClaimVerdict::Malformed;
    }
    if f.net_mode != 0 && !f.linked_local {
        return ClaimVerdict::Multiplayer;
    }
    if !f.local {
        return ClaimVerdict::NotLocal;
    }
    ClaimVerdict::Claim
}

/// The record (`PLAYER_LOCAL_CMD_CLAIM_BANNER`) of a claim of `amount` of `banner`.
pub fn claim_record(banner: i32, amount: i32, word: ClaimWord) -> PlayerLocalCommand {
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_CLAIM_BANNER, reserved: 0, ints: [banner, amount, word.encode()] }
}

/// CALL 866 op 25 (`SLOT_FX_CLAIM_BANNER`): i2 the banner, i3 the amount, i4 `clear_new` (0 or 1).
pub fn claim_call(banner: i32, amount: i32, word: ClaimWord) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_CLAIM_BANNER).int(banner).int(amount).int(word.clear_new as i32).build()
}

/// The entry (`PLAYER_ENTRY_CLAIM_BANNER`). Only `Claim` yields (op 25); every other verdict declines.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let banner = a.int()?;
    let amount = a.int()?;
    let word_raw = a.int()?;
    let word = ClaimWord::decode(word_raw);
    let facts = ClaimFacts {
        banner,
        amount,
        word,
        net_mode: state.input.net_mode,
        local: state.record.who_am_i == state.input.my_player,
        linked_local: state.input.has(PLAYER_WORLD_LINKED_LOCAL),
    };
    match claim_verdict(&facts) {
        ClaimVerdict::Claim => {
            let c = claim_call(banner, amount, word.unwrap_or_default())?;
            yield_at(state, P_CLAIM_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 25: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 919.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_CLAIM_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_CLAIM_BANNER
}

#[cfg(test)]
mod claim_banner_tests {
    use super::*;

    fn ok() -> ClaimFacts {
        ClaimFacts { banner: 5, amount: 2, word: Some(ClaimWord::default()), net_mode: 0, local: true, linked_local: false }
    }

    #[test]
    fn the_linked_local_scope_admits_netmode_2_and_real_multiplayer_still_declines() {
        assert_eq!(claim_verdict(&ClaimFacts { net_mode: 2, linked_local: true, ..ok() }), ClaimVerdict::Claim);
        assert_eq!(claim_verdict(&ClaimFacts { net_mode: 2, linked_local: true, local: false, ..ok() }), ClaimVerdict::NotLocal);
        assert_eq!(claim_verdict(&ClaimFacts { net_mode: 2, ..ok() }), ClaimVerdict::Multiplayer);
        assert_eq!(claim_verdict(&ClaimFacts { net_mode: 1, ..ok() }), ClaimVerdict::Multiplayer);
        assert_eq!(claim_verdict(&ClaimFacts { net_mode: 2, linked_local: true, banner: 293, ..ok() }), ClaimVerdict::Malformed, "malformed first");
    }

    #[test]
    fn kind_25_is_entry_919_and_op_25() {
        assert_eq!(PLAYER_LOCAL_CMD_CLAIM_BANNER, 25);
        assert_eq!(PLAYER_ENTRY_CLAIM_BANNER, 919);
        assert_eq!(SLOT_FX_CLAIM_BANNER, 25);
        assert!(admits(PLAYER_ENTRY_CLAIM_BANNER));
        assert!(player_admitted(PLAYER_ENTRY_CLAIM_BANNER), "919 is wired (kind 25, unit 57)");
        assert!(player_admitted(PLAYER_ENTRY_HOTBAR_SELECT), "918 stays the hotbar");
        assert!(!player_admitted(PLAYER_ENTRY_NPC_INTERACT + 1), "921 is not wired");
        assert_eq!(PLAYER_ENTRY_CLAIM_BANNER >> 4, PLAYER_UNIT_DRESSER, "919 is inside unit 57");
        assert_eq!(player_item_rows(PLAYER_ENTRY_CLAIM_BANNER), 0, "the claim is a managed write (op 25), no item rows");
        assert_eq!(PLAYER_ENTRY_SLOTS, 928, "not raised");
        let cmd = claim_record(5, 2, ClaimWord { clear_new: true });
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_CLAIM_BANNER));
    }

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        assert_eq!(ClaimWord::decode(0), Some(ClaimWord { clear_new: false }));
        assert_eq!(ClaimWord::decode(1), Some(ClaimWord { clear_new: true }));
        assert_eq!(ClaimWord::decode(2), None, "bit 1 is reserved");
        assert_eq!(ClaimWord::decode(-1), None);
    }

    #[test]
    fn malformed_banners_and_amounts() {
        for banner in [-1, 293, i32::MAX] {
            assert_eq!(claim_verdict(&ClaimFacts { banner, ..ok() }), ClaimVerdict::Malformed, "banner {banner}");
        }
        assert_eq!(claim_verdict(&ClaimFacts { banner: 292, ..ok() }), ClaimVerdict::Claim, "the last banner");
        for amount in [0, -3, 65536] {
            assert_eq!(claim_verdict(&ClaimFacts { amount, ..ok() }), ClaimVerdict::Malformed, "amount {amount} without clear_new");
        }
        assert_eq!(claim_verdict(&ClaimFacts { amount: 65535, ..ok() }), ClaimVerdict::Claim);
        assert_eq!(claim_verdict(&ClaimFacts { word: None, ..ok() }), ClaimVerdict::Malformed);
    }

    #[test]
    fn amount_zero_is_the_hover_clear_only_with_clear_new() {
        let clear = ClaimWord { clear_new: true };
        assert_eq!(claim_verdict(&ClaimFacts { amount: 0, word: Some(clear), ..ok() }), ClaimVerdict::Claim, "clear only");
        assert_eq!(claim_verdict(&ClaimFacts { amount: 0, word: Some(clear), net_mode: 2, ..ok() }), ClaimVerdict::Multiplayer);
        assert_eq!(claim_verdict(&ClaimFacts { amount: 0, word: Some(clear), net_mode: 2, linked_local: true, ..ok() }), ClaimVerdict::Claim);
        assert_eq!(claim_verdict(&ClaimFacts { amount: 0, word: Some(clear), local: false, ..ok() }), ClaimVerdict::NotLocal);
        assert_eq!(claim_verdict(&ClaimFacts { amount: 0, word: Some(clear), banner: 293, ..ok() }), ClaimVerdict::Malformed);
        assert_eq!(claim_verdict(&ClaimFacts { amount: -1, word: Some(clear), ..ok() }), ClaimVerdict::Malformed);
    }

    #[test]
    fn each_gate_declines_in_order() {
        assert_eq!(claim_verdict(&ClaimFacts { local: false, ..ok() }), ClaimVerdict::NotLocal);
        assert_eq!(claim_verdict(&ClaimFacts { net_mode: 1, local: false, ..ok() }), ClaimVerdict::Multiplayer, "multiplayer before the local check");
    }

    #[test]
    fn op_25_has_the_layout_of_the_record() {
        let c = claim_call(7, 3, ClaimWord { clear_new: true }).expect("the call builds");
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_CLAIM_BANNER, 7, 3, 1]);
    }

    fn record(banner: i32, amount: i32, word: i32) -> PlayerCommand {
        OutWriter::done().int(banner).int(amount).int(word).build().unwrap()
    }

    fn run(banner: i32, amount: i32, word: i32, rec: PlayerRecord, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        let mut items = crate::player::tests::item_table();
        crate::player::tests::run_item_entry(PLAYER_ENTRY_CLAIM_BANNER, record(banner, amount, word), rec, PlayerFacts::default(), input, &mut items)
    }

    #[test]
    fn a_claim_through_the_entry_yields_op_25_and_waits_for_its_resume() {
        let (st, state, c) = run(5, 2, 1, PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!(st, 0);
        assert_eq!({ c.ints }[..5], [PLAYER_CALL_SLOT_FX, SLOT_FX_CLAIM_BANNER, 5, 2, 1]);
        assert_eq!({ state.phase }, P_CLAIM_AFTER);
    }

    #[test]
    fn declines_through_the_entry_yield_nothing() {
        let (st, state, _) = run(5, 2, 0, PlayerRecord::default(), PlayerWorldInput { net_mode: 1, ..Default::default() });
        assert_ne!(st, 0, "multiplayer declines");
        assert_ne!({ state.phase }, P_CLAIM_AFTER);
        let (st, state, _) = run(293, 2, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "a banner outside 0..=292 declines");
        assert_ne!({ state.phase }, P_CLAIM_AFTER);
    }
}
