//! Plan 70 8g (user decision of 2026-12-16): the creative research (sacrifice) confirm click, local command kind 22
//! (`PLAYER_LOCAL_CMD_SACRIFICE`), entry 916 (`PLAYER_ENTRY_SACRIFICE`), unit 57 (after the power's 915; inside the unit's 16 slots
//! 912..927, so `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts (`GameContent/UI/Elements/UICreativeInfiniteItemsDisplay.cs` 464-486, `GameContent/Creative/CreativeUI.cs` 266-329,
//! `ItemsSacrificedUnlocksTracker.cs`):
//! * The confirm button's click (and `SacrificeItemInSacrificeSlot`) is `SacrificeWhatYouCan`: `GetSacrificeNumbers`, then
//!   `Main.CreativeMenu.SacrificeItem(out n)`. The item that is sacrificed is the SACRIFICE SLOT's item (`CreativeUI._itemSlotsForUI[0]`,
//!   managed, not the mouse item and not in the snapshot or the item rows). `SacrificeItem`: `TryGetSacrificeNumbers(item.type)` (false:
//!   `CannotSacrifice`), remainder = clamp(needed - have, 0, needed) (0: `CannotSacrifice`), `n = min(remainder, item.stack)`, the
//!   request packet (`SendToServer`), `RegisterItemSacrifice(type, n)` (research progress, unlock, `LastEditId`), `item.stack -= n`
//!   (air at 0), the rest of the stack goes back to the player (`GetItem`, `ReturnItemFromSlot`); the result is `SacrificedAndDone` when
//!   `n == remainder`, else `SacrificedButNotDone`.
//! * The sounds (63 at the burst, 64 at the completion) belong to the UI's animation (`creative_sacrifice.rs` `visual_frame`), not to the
//!   click; the executor plays none. The UI reply (`apply_result`: animation timer, `_researchComplete`, the remembered numbers) is the
//!   sender's, from `n` and `n == remainder`.
//!
//! Layout (`ints`): `ints[0]` the item type (1..`VANILLA_ITEM_COUNT`), `ints[1]` the count to sacrifice (1..=[`MAX_COUNT`]), `ints[2]`
//! the facts word ([`SacrificeWord`], below; a negative word or a reserved bit is malformed). The record is what the sacrifice page's
//! out event produces (`SacrificeRequest { item_id, amount_have, amount_needed }` plus the slot's stack): item type = `item_id`, count =
//! `min(clamp(amount_needed - amount_have, 0, amount_needed), slot stack)`.
//!
//! Facts (sender): bit 0 `window_open` (`CreativeMenu.Enabled`, not blocked), bit 1 `click` (the confirm click), bit 2 `journey`
//! (`Main.IsJourneyMode`), bit 3 `research_page` (`IsShowingResearchMenu`: the sacrifice page is the shown page), bit 4 `numbers_ok`
//! (`TryGetSacrificeNumbers(type)`: the catalog has this item), bit 5 `count_fits` (the count equals `min(remainder, slot stack)` and the
//! remainder is not 0). Bits 6..=30 are reserved.
//!
//! What the sim can and cannot see: nothing of the slot (item, stack) or the tracker is in the snapshot or the item rows, so the native
//! verdict checks the record's shape and the sender's facts only; the executor (`PlayerSlotCalls.cs` op 22) re-checks every one of them
//! against the managed state before it calls `SacrificeItem` and declines (nothing runs) on any mismatch.
//!
//! Output: ONE op, CALL 866 op 22 (`SLOT_FX_SACRIFICE`): i2 the item type, i3 the count. Multiplayer (`netMode != 0`) declines until
//! step 13 (decision 113): the managed click sends its request and the server's tracker answers there.

use super::*;

/// The entry is wired (unit 57 admits entry 916).
pub const ADMITTED: bool = true;

/// The phase after the op 22 yield: DONE.
pub const P_SACRIFICE_AFTER: u16 = 1;

/// The largest count of one sacrifice (`Item.maxStack` is at most 9999; the count is the slot's stack at most).
pub const MAX_COUNT: i32 = 9999;

/// `ItemID.Count` (the same 6196 as `u30_equips`; `defaults_table::VANILLA_ITEM_COUNT` exists only in test builds).
const ITEM_COUNT: i32 = 6196;
const SACRIFICE_WORD_BITS: i32 = 0x3F;

/// The facts word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SacrificeWord {
    /// `CreativeMenu.Enabled` and not blocked.
    pub window_open: bool,
    /// The confirm click.
    pub click: bool,
    /// `Main.IsJourneyMode`.
    pub journey: bool,
    /// `IsShowingResearchMenu` (the sacrifice page is shown).
    pub research_page: bool,
    /// `TryGetSacrificeNumbers` knows the item.
    pub numbers_ok: bool,
    /// The count is `min(remainder, slot stack)` and the remainder is not 0.
    pub count_fits: bool,
}

impl SacrificeWord {
    /// The word, or `None` for a negative word or a reserved bit.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & !SACRIFICE_WORD_BITS != 0 {
            return None;
        }
        Some(Self {
            window_open: word & 1 != 0,
            click: word & (1 << 1) != 0,
            journey: word & (1 << 2) != 0,
            research_page: word & (1 << 3) != 0,
            numbers_ok: word & (1 << 4) != 0,
            count_fits: word & (1 << 5) != 0,
        })
    }

    /// The word's bits.
    pub fn encode(self) -> i32 {
        (self.window_open as i32)
            | ((self.click as i32) << 1)
            | ((self.journey as i32) << 2)
            | ((self.research_page as i32) << 3)
            | ((self.numbers_ok as i32) << 4)
            | ((self.count_fits as i32) << 5)
    }
}

/// The facts of one sacrifice record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SacrificeFacts {
    /// `ints[0]`.
    pub item: i32,
    /// `ints[1]`.
    pub count: i32,
    /// `ints[2]` decoded.
    pub word: Option<SacrificeWord>,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// This entry's player is the local player.
    pub local: bool,
    /// The linked host's local scope (`PLAYER_WORLD_LINKED_LOCAL`, plan 72 10b): the netMode 2 host acts as the local player.
    pub linked_local: bool,
}

/// The verdict, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SacrificeVerdict {
    /// An item type outside 1..`VANILLA_ITEM_COUNT`, a count outside 1..=[`MAX_COUNT`], or a missing or reserved-bit word.
    Malformed,
    /// `Main.netMode != 0`.
    Multiplayer,
    /// The entry's player is not the local player.
    NotLocal,
    /// No click.
    NoClick,
    /// The creative menu is not open.
    MenuClosed,
    /// Not Journey mode.
    NotJourney,
    /// The sacrifice page is not the shown page.
    NotResearchPage,
    /// The catalog has no research cost for the item (`TryGetSacrificeNumbers` is false).
    NotResearchable,
    /// The count is not `min(remainder, slot stack)`, or the remainder is 0.
    BadCount,
    /// Yields op 22.
    Sacrifice,
}

/// The sacrifice verdict (see the enum for the order).
pub fn sacrifice_verdict(f: &SacrificeFacts) -> SacrificeVerdict {
    let Some(word) = f.word else {
        return SacrificeVerdict::Malformed;
    };
    if !(1..ITEM_COUNT).contains(&f.item) || !(1..=MAX_COUNT).contains(&f.count) {
        return SacrificeVerdict::Malformed;
    }
    if f.net_mode != 0 && !f.linked_local {
        return SacrificeVerdict::Multiplayer;
    }
    if !f.local {
        return SacrificeVerdict::NotLocal;
    }
    if !word.click {
        return SacrificeVerdict::NoClick;
    }
    if !word.window_open {
        return SacrificeVerdict::MenuClosed;
    }
    if !word.journey {
        return SacrificeVerdict::NotJourney;
    }
    if !word.research_page {
        return SacrificeVerdict::NotResearchPage;
    }
    if !word.numbers_ok {
        return SacrificeVerdict::NotResearchable;
    }
    if !word.count_fits {
        return SacrificeVerdict::BadCount;
    }
    SacrificeVerdict::Sacrifice
}

/// CALL 866 op 22 (`SLOT_FX_SACRIFICE`): i2 the item type, i3 the count.
pub fn sacrifice_call(item: i32, count: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_SACRIFICE).int(item).int(count).build()
}

/// The entry (`PLAYER_ENTRY_SACRIFICE`). Only `Sacrifice` yields (op 22); every other verdict declines.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let item = a.int()?;
    let count = a.int()?;
    let word_raw = a.int()?;
    let facts = SacrificeFacts { item, count, word: SacrificeWord::decode(word_raw), net_mode: state.input.net_mode, local: state.record.who_am_i == state.input.my_player, linked_local: state.input.has(PLAYER_WORLD_LINKED_LOCAL) };
    match sacrifice_verdict(&facts) {
        SacrificeVerdict::Sacrifice => {
            let c = sacrifice_call(item, count)?;
            yield_at(state, P_SACRIFICE_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 22: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 916.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_SACRIFICE_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_SACRIFICE
}

#[cfg(test)]
mod sacrifice_tests {
    use super::*;

    fn all() -> SacrificeWord {
        SacrificeWord { window_open: true, click: true, journey: true, research_page: true, numbers_ok: true, count_fits: true }
    }

    fn ok() -> SacrificeFacts {
        SacrificeFacts { item: 9, count: 50, word: Some(all()), net_mode: 0, local: true, linked_local: false }
    }

    #[test]
    fn the_linked_local_scope_admits_netmode_2_and_real_multiplayer_still_declines() {
        // Plan 72 10b: the linked host (netMode 2 with the local scope bit) sacrifices as the local player.
        assert_eq!(sacrifice_verdict(&SacrificeFacts { net_mode: 2, linked_local: true, ..ok() }), SacrificeVerdict::Sacrifice);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { net_mode: 2, linked_local: true, local: false, ..ok() }), SacrificeVerdict::NotLocal);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { item: 0, net_mode: 2, linked_local: true, ..ok() }), SacrificeVerdict::Malformed, "malformed still first");
        // Real multiplayer (no scope bit) still declines.
        assert_eq!(sacrifice_verdict(&SacrificeFacts { net_mode: 2, ..ok() }), SacrificeVerdict::Multiplayer);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { net_mode: 1, ..ok() }), SacrificeVerdict::Multiplayer);
    }

    fn with(change: impl Fn(&mut SacrificeWord)) -> SacrificeFacts {
        let mut w = all();
        change(&mut w);
        SacrificeFacts { word: Some(w), ..ok() }
    }

    #[test]
    fn kind_22_is_entry_916_and_op_22() {
        assert_eq!(PLAYER_LOCAL_CMD_SACRIFICE, 22);
        assert_eq!(PLAYER_ENTRY_SACRIFICE, 916);
        assert_eq!(SLOT_FX_SACRIFICE, 22);
        assert!(admits(PLAYER_ENTRY_SACRIFICE));
        assert!(player_admitted(PLAYER_ENTRY_SACRIFICE), "916 is wired (kind 22, unit 57)");
        assert!(player_admitted(PLAYER_ENTRY_SET_POWER), "915 stays the power");
        assert!(!player_admitted(PLAYER_ENTRY_HOTBAR_SELECT + 1), "919 is not wired");
        assert_eq!(PLAYER_ENTRY_SACRIFICE >> 4, PLAYER_UNIT_DRESSER, "916 is inside unit 57");
        assert_eq!(player_item_rows(PLAYER_ENTRY_SACRIFICE), 0);
        assert_eq!(PLAYER_ENTRY_SLOTS, 928, "not raised");
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SACRIFICE, reserved: 0, ints: [9, 50, all().encode()] };
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_SACRIFICE));
    }

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        for bits in 0..64 {
            assert_eq!(SacrificeWord::decode(bits).map(|w| w.encode()), Some(bits));
        }
        assert_eq!(all().encode(), 0x3F);
        assert_eq!(SacrificeWord::decode(64), None, "bit 6 is reserved");
        assert_eq!(SacrificeWord::decode(-1), None);
        assert_eq!(SacrificeWord::decode(i32::MIN), None);
    }

    #[test]
    fn a_complete_record_sacrifices() {
        assert_eq!(sacrifice_verdict(&ok()), SacrificeVerdict::Sacrifice);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { count: 1, ..ok() }), SacrificeVerdict::Sacrifice);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { count: MAX_COUNT, ..ok() }), SacrificeVerdict::Sacrifice);
    }

    #[test]
    fn malformed_items_counts_and_words() {
        assert_eq!(sacrifice_verdict(&SacrificeFacts { word: None, ..ok() }), SacrificeVerdict::Malformed);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { item: 0, ..ok() }), SacrificeVerdict::Malformed, "air is not an item");
        assert_eq!(sacrifice_verdict(&SacrificeFacts { item: -1, ..ok() }), SacrificeVerdict::Malformed);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { item: ITEM_COUNT, ..ok() }), SacrificeVerdict::Malformed);
        assert_eq!(ITEM_COUNT, crate::item::defaults_table::VANILLA_ITEM_COUNT);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { item: ITEM_COUNT - 1, ..ok() }), SacrificeVerdict::Sacrifice);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { count: 0, ..ok() }), SacrificeVerdict::Malformed);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { count: -5, ..ok() }), SacrificeVerdict::Malformed);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { count: MAX_COUNT + 1, ..ok() }), SacrificeVerdict::Malformed);
    }

    #[test]
    fn each_gate_declines_in_order() {
        assert_eq!(sacrifice_verdict(&SacrificeFacts { net_mode: 1, ..ok() }), SacrificeVerdict::Multiplayer);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { net_mode: 2, ..ok() }), SacrificeVerdict::Multiplayer);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { local: false, ..ok() }), SacrificeVerdict::NotLocal);
        assert_eq!(sacrifice_verdict(&with(|w| w.click = false)), SacrificeVerdict::NoClick);
        assert_eq!(sacrifice_verdict(&with(|w| w.window_open = false)), SacrificeVerdict::MenuClosed);
        assert_eq!(sacrifice_verdict(&with(|w| w.journey = false)), SacrificeVerdict::NotJourney);
        assert_eq!(sacrifice_verdict(&with(|w| w.research_page = false)), SacrificeVerdict::NotResearchPage);
        assert_eq!(sacrifice_verdict(&with(|w| w.numbers_ok = false)), SacrificeVerdict::NotResearchable);
        assert_eq!(sacrifice_verdict(&with(|w| w.count_fits = false)), SacrificeVerdict::BadCount);
        // The order: each earlier gate wins over every later one.
        assert_eq!(sacrifice_verdict(&SacrificeFacts { item: 0, net_mode: 1, ..ok() }), SacrificeVerdict::Malformed, "malformed wins over multiplayer");
        assert_eq!(sacrifice_verdict(&SacrificeFacts { net_mode: 1, local: false, ..with(|w| w.click = false) }), SacrificeVerdict::Multiplayer);
        assert_eq!(sacrifice_verdict(&SacrificeFacts { local: false, ..with(|w| w.click = false) }), SacrificeVerdict::NotLocal);
        assert_eq!(sacrifice_verdict(&with(|w| { w.click = false; w.window_open = false })), SacrificeVerdict::NoClick);
        assert_eq!(sacrifice_verdict(&with(|w| { w.window_open = false; w.journey = false })), SacrificeVerdict::MenuClosed);
        assert_eq!(sacrifice_verdict(&with(|w| { w.journey = false; w.research_page = false })), SacrificeVerdict::NotJourney);
        assert_eq!(sacrifice_verdict(&with(|w| { w.research_page = false; w.numbers_ok = false })), SacrificeVerdict::NotResearchPage);
        assert_eq!(sacrifice_verdict(&with(|w| { w.numbers_ok = false; w.count_fits = false })), SacrificeVerdict::NotResearchable);
    }

    #[test]
    fn op_22_has_the_layout_of_the_proposal() {
        let c = sacrifice_call(9, 50).expect("the call builds");
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_SACRIFICE, 9, 50]);
    }

    fn record(item: i32, count: i32, word: i32) -> PlayerCommand {
        OutWriter::done().int(item).int(count).int(word).build().unwrap()
    }

    fn run(item: i32, count: i32, word: i32, rec: PlayerRecord, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        let mut items = crate::player::tests::item_table();
        crate::player::tests::run_item_entry(PLAYER_ENTRY_SACRIFICE, record(item, count, word), rec, PlayerFacts::default(), input, &mut items)
    }

    #[test]
    fn a_sacrifice_through_the_entry_yields_op_22_and_waits_for_its_resume() {
        let (st, state, c) = run(9, 50, all().encode(), PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!(st, 0);
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_SACRIFICE, 9, 50]);
        assert_eq!({ state.phase }, P_SACRIFICE_AFTER);
    }

    #[test]
    fn declines_through_the_entry_yield_nothing() {
        let word = all().encode();
        let (st, state, _) = run(9, 50, word, PlayerRecord::default(), PlayerWorldInput { net_mode: 1, ..Default::default() });
        assert_ne!(st, 0, "multiplayer declines");
        assert_ne!({ state.phase }, P_SACRIFICE_AFTER);
        let other = PlayerRecord { who_am_i: 3, ..PlayerRecord::default() };
        let (st, state, _) = run(9, 50, word, other, PlayerWorldInput { my_player: 0, ..Default::default() });
        assert_ne!(st, 0, "another player's record declines");
        assert_ne!({ state.phase }, P_SACRIFICE_AFTER);
        let (st, _, _) = run(0, 50, word, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "item 0 declines");
        let (st, _, _) = run(9, 0, word, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "count 0 declines");
        let (st, _, _) = run(9, 50, word | 64, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "a reserved bit declines");
        let no_click = SacrificeWord { click: false, ..all() }.encode();
        let (st, _, _) = run(9, 50, no_click, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "no click declines");
        let not_journey = SacrificeWord { journey: false, ..all() }.encode();
        let (st, _, _) = run(9, 50, not_journey, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "not Journey declines");
    }
}
