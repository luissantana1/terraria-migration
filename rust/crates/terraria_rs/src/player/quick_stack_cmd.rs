//! Plan 72 10a.6 follow-up (user decision 2 of the one-stop batch, 2026-12-18): the quick stack button, local command kind 26
//! (`PLAYER_LOCAL_CMD_QUICK_STACK`), entry 920 (`PLAYER_ENTRY_QUICK_STACK`), unit 57 (after the claim's 919; inside the unit's 16
//! slots 912..927, so `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts (`Main.cs` 42736-42747, `Player.cs` 23366-23373): the click on the quick stack button (`mouseLeft` and
//! `mouseLeftRelease`, with `chest == -1` and no pending inventory action) runs `player[myPlayer].QuickStackAllChests()` and then
//! `SoundEngine.PlaySound(12)`. `QuickStackAllChests` does nothing while the inventory is locked (`HasLockedInventory`), and else
//! calls `QuickStacking.QuickStackToNearbyInventories(this, smartStack)` with `smartStack` read from
//! `Settings.StackToChestsPreferredMode`. The sound is the client's (`stack_to_chests` plays 12 on the click); this record is the
//! stack only.
//!
//! Why the executor is C#: the stack moves items between the inventory and the nearby containers, which are managed `Chest` and
//! `Item` state (the chest store syncs through `ChestBridge`). So the sim checks the record and yields CALL 866 op 26
//! (`SLOT_FX_QUICK_STACK`); the executor (`PlayerSlotCalls.cs`, `SlotCall.QuickStack`) runs the managed method, as ops 20-25 do.
//!
//! Layout (`ints`): `ints[0]`, `ints[1]` and `ints[2]` are reserved and must be 0 (no bits are defined: the button has no
//! arguments, and the mode is read from the managed settings, as vanilla does). A non-zero int is malformed.
//!
//! Verdicts, in this order: `Malformed` (a reserved int is not 0), `Multiplayer` (`netMode != 0` without the linked host's local
//! scope `PLAYER_WORLD_LINKED_LOCAL`, declines until step 13, decision 113: a VANILLA DIFFERENCE, the real multiplayer stack does
//! not run), `NotLocal`, `Stack` (yields op 26).
//!
//! Output: ONE op, CALL 866 op 26: no arguments. Declines (nothing yielded) for every other verdict.

use super::*;

/// The entry is wired (unit 57 admits entry 920).
pub const ADMITTED: bool = true;

/// The phase after the op 26 yield: DONE.
pub const P_STACK_AFTER: u16 = 1;

/// The facts of one quick stack record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickStackFacts {
    /// Every reserved `ints` value is 0.
    pub reserved_zero: bool,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// This entry's player is the local player.
    pub local: bool,
    /// The linked host's local scope (`PLAYER_WORLD_LINKED_LOCAL`).
    pub linked_local: bool,
}

/// The verdict, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickStackVerdict {
    /// A reserved `ints` value is not 0.
    Malformed,
    /// `Main.netMode != 0` without the linked local scope (declines until step 13).
    Multiplayer,
    /// The entry's player is not the local player.
    NotLocal,
    /// Yields op 26.
    Stack,
}

/// The quick stack verdict (see the enum for the order).
pub fn quick_stack_verdict(f: &QuickStackFacts) -> QuickStackVerdict {
    if !f.reserved_zero {
        return QuickStackVerdict::Malformed;
    }
    if f.net_mode != 0 && !f.linked_local {
        return QuickStackVerdict::Multiplayer;
    }
    if !f.local {
        return QuickStackVerdict::NotLocal;
    }
    QuickStackVerdict::Stack
}

/// The record (`PLAYER_LOCAL_CMD_QUICK_STACK`) of one click on the quick stack button.
pub fn quick_stack_record() -> PlayerLocalCommand {
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_QUICK_STACK, reserved: 0, ints: [0, 0, 0] }
}

/// CALL 866 op 26 (`SLOT_FX_QUICK_STACK`): no arguments.
pub fn quick_stack_call() -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_QUICK_STACK).build()
}

/// The entry (`PLAYER_ENTRY_QUICK_STACK`). Only `Stack` yields (op 26); every other verdict declines.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let i0 = a.int()?;
    let i1 = a.int()?;
    let i2 = a.int()?;
    let facts = QuickStackFacts {
        reserved_zero: i0 == 0 && i1 == 0 && i2 == 0,
        net_mode: state.input.net_mode,
        local: state.record.who_am_i == state.input.my_player,
        linked_local: state.input.has(PLAYER_WORLD_LINKED_LOCAL),
    };
    match quick_stack_verdict(&facts) {
        QuickStackVerdict::Stack => {
            let c = quick_stack_call()?;
            yield_at(state, P_STACK_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 26: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 920.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_STACK_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_QUICK_STACK
}

#[cfg(test)]
mod quick_stack_tests {
    use super::*;

    fn ok() -> QuickStackFacts {
        QuickStackFacts { reserved_zero: true, net_mode: 0, local: true, linked_local: false }
    }

    #[test]
    fn kind_26_is_entry_920_and_op_26() {
        assert_eq!(PLAYER_LOCAL_CMD_QUICK_STACK, 26);
        assert_eq!(PLAYER_ENTRY_QUICK_STACK, 920);
        assert_eq!(SLOT_FX_QUICK_STACK, 26);
        assert!(admits(PLAYER_ENTRY_QUICK_STACK));
        assert!(player_admitted(PLAYER_ENTRY_QUICK_STACK), "920 is wired (kind 26, unit 57)");
        assert!(player_admitted(PLAYER_ENTRY_CLAIM_BANNER), "919 stays the claim");
        assert!(!player_admitted(PLAYER_ENTRY_NPC_INTERACT + 1), "921 is not wired");
        assert_eq!(PLAYER_ENTRY_QUICK_STACK >> 4, PLAYER_UNIT_DRESSER, "920 is inside unit 57");
        assert_eq!(player_item_rows(PLAYER_ENTRY_QUICK_STACK), 0, "the stack is a managed write (op 26), no item rows");
        assert_eq!(PLAYER_ENTRY_SLOTS, 928, "not raised");
        let cmd = quick_stack_record();
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_QUICK_STACK));
    }

    #[test]
    fn the_record_has_three_zero_ints() {
        let r = quick_stack_record();
        assert_eq!(({ r.kind }, { r.ints }), (PLAYER_LOCAL_CMD_QUICK_STACK, [0, 0, 0]));
    }

    #[test]
    fn a_reserved_int_is_malformed_first() {
        assert_eq!(quick_stack_verdict(&ok()), QuickStackVerdict::Stack);
        assert_eq!(quick_stack_verdict(&QuickStackFacts { reserved_zero: false, net_mode: 2, ..ok() }), QuickStackVerdict::Malformed, "malformed before multiplayer");
        assert_eq!(quick_stack_verdict(&QuickStackFacts { reserved_zero: false, local: false, ..ok() }), QuickStackVerdict::Malformed);
    }

    #[test]
    fn the_linked_local_scope_admits_netmode_2_and_real_multiplayer_still_declines() {
        assert_eq!(quick_stack_verdict(&QuickStackFacts { net_mode: 2, linked_local: true, ..ok() }), QuickStackVerdict::Stack);
        assert_eq!(quick_stack_verdict(&QuickStackFacts { net_mode: 2, linked_local: true, local: false, ..ok() }), QuickStackVerdict::NotLocal);
        assert_eq!(quick_stack_verdict(&QuickStackFacts { net_mode: 2, ..ok() }), QuickStackVerdict::Multiplayer);
        assert_eq!(quick_stack_verdict(&QuickStackFacts { net_mode: 1, ..ok() }), QuickStackVerdict::Multiplayer);
    }

    #[test]
    fn not_local_declines_after_the_scope_check() {
        assert_eq!(quick_stack_verdict(&QuickStackFacts { local: false, ..ok() }), QuickStackVerdict::NotLocal);
        assert_eq!(quick_stack_verdict(&QuickStackFacts { net_mode: 1, local: false, ..ok() }), QuickStackVerdict::Multiplayer, "multiplayer before the local check");
    }

    #[test]
    fn op_26_has_no_arguments() {
        let c = quick_stack_call().expect("the call builds");
        assert_eq!({ c.ints }[..2], [PLAYER_CALL_SLOT_FX, SLOT_FX_QUICK_STACK]);
        assert_eq!({ c.ints }[2], 0, "no argument after the op");
    }

    fn record(i0: i32, i1: i32, i2: i32) -> PlayerCommand {
        OutWriter::done().int(i0).int(i1).int(i2).build().unwrap()
    }

    fn run(i0: i32, i1: i32, i2: i32, rec: PlayerRecord, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        let mut items = crate::player::tests::item_table();
        crate::player::tests::run_item_entry(PLAYER_ENTRY_QUICK_STACK, record(i0, i1, i2), rec, PlayerFacts::default(), input, &mut items)
    }

    #[test]
    fn a_stack_through_the_entry_yields_op_26_and_waits_for_its_resume() {
        let (st, state, c) = run(0, 0, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!(st, 0);
        assert_eq!({ c.ints }[..2], [PLAYER_CALL_SLOT_FX, SLOT_FX_QUICK_STACK]);
        assert_eq!({ state.phase }, P_STACK_AFTER);
    }

    #[test]
    fn declines_through_the_entry_yield_nothing() {
        let (st, state, _) = run(0, 0, 0, PlayerRecord::default(), PlayerWorldInput { net_mode: 1, ..Default::default() });
        assert_ne!(st, 0, "multiplayer declines");
        assert_ne!({ state.phase }, P_STACK_AFTER);
        let (st, state, _) = run(0, 0, 1, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "a reserved int that is not 0 declines");
        assert_ne!({ state.phase }, P_STACK_AFTER);
    }
}
