//! Plan 72 10a.7 item 4 (NPC choices, decision 8e3e, no snapshot bump): the NPC chat choice's click, local command kind 27
//! (`PLAYER_LOCAL_CMD_NPC_INTERACT`), entry 921 (`PLAYER_ENTRY_NPC_INTERACT`), unit 57 (inside 912..927, so `PLAYER_ENTRY_SLOTS`
//! stays 928).
//!
//! Pristine facts (`NPCChatPanel.cs` `DrawButtons`): a click on a choice button runs that `NPCInteraction.Interact()`, where the
//! choice is one of `NPCInteractions.All` filtered by `Condition()` for the talked NPC. The list is built by the host
//! (`csharp/common/PortDiag/NpcChoiceFeed.cs`, frame kind 0x88), so the click names the registry index and the host re-checks
//! `Condition()` before `Interact()`. The executor is C# (`PlayerSlotCalls.cs`, `SlotCall.NpcInteract`), so this module yields CALL 866
//! op 27 with the index and nothing else.
//!
//! Layout (`ints`): `ints[0]` the registry index (>= 0), `ints[1]` and `ints[2]` reserved (0). A negative index or a non-zero reserved
//! int is malformed.
//!
//! Verdicts, in this order: `Malformed`, `Multiplayer` (`netMode != 0` without the linked host's local scope
//! `PLAYER_WORLD_LINKED_LOCAL`, declines until step 13: a VANILLA DIFFERENCE), `NotLocal`, `Interact` (yields op 27).
//!
//! Output: ONE op, CALL 866 op 27 with the index. Declines (nothing yielded) for every other verdict.

use super::*;

/// The entry is wired (unit 57 admits entry 921).
pub const ADMITTED: bool = true;

/// The phase after the op 27 yield: DONE.
pub const P_INTERACT_AFTER: u16 = 1;

/// The facts of one choice click.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcInteractFacts {
    /// The index is not negative and the reserved `ints` are 0.
    pub well_formed: bool,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// This entry's player is the local player.
    pub local: bool,
    /// The linked host's local scope (`PLAYER_WORLD_LINKED_LOCAL`).
    pub linked_local: bool,
}

/// The verdict, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpcInteractVerdict {
    /// A negative index or a reserved `ints` value is not 0.
    Malformed,
    /// `Main.netMode != 0` without the linked local scope (declines until step 13).
    Multiplayer,
    /// The entry's player is not the local player.
    NotLocal,
    /// Yields op 27 with the index.
    Interact,
}

/// The choice verdict (see the enum for the order).
pub fn npc_interact_verdict(f: &NpcInteractFacts) -> NpcInteractVerdict {
    if !f.well_formed {
        return NpcInteractVerdict::Malformed;
    }
    if f.net_mode != 0 && !f.linked_local {
        return NpcInteractVerdict::Multiplayer;
    }
    if !f.local {
        return NpcInteractVerdict::NotLocal;
    }
    NpcInteractVerdict::Interact
}

/// The record (`PLAYER_LOCAL_CMD_NPC_INTERACT`) of one click on a choice: `index` is the registry index.
pub fn npc_interact_record(index: i32) -> PlayerLocalCommand {
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_NPC_INTERACT, reserved: 0, ints: [index, 0, 0] }
}

/// CALL 866 op 27 (`SLOT_FX_NPC_INTERACT`): the registry index.
pub fn npc_interact_call(index: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_NPC_INTERACT).int(index).build()
}

/// The entry (`PLAYER_ENTRY_NPC_INTERACT`). Only `Interact` yields (op 27); every other verdict declines.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let index = a.int()?;
    let i1 = a.int()?;
    let i2 = a.int()?;
    let facts = NpcInteractFacts {
        well_formed: index >= 0 && i1 == 0 && i2 == 0,
        net_mode: state.input.net_mode,
        local: state.record.who_am_i == state.input.my_player,
        linked_local: state.input.has(PLAYER_WORLD_LINKED_LOCAL),
    };
    match npc_interact_verdict(&facts) {
        NpcInteractVerdict::Interact => {
            let c = npc_interact_call(index)?;
            yield_at(state, P_INTERACT_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 27: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 921.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_INTERACT_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_NPC_INTERACT
}

#[cfg(test)]
mod npc_interact_tests {
    use super::*;

    fn ok() -> NpcInteractFacts {
        NpcInteractFacts { well_formed: true, net_mode: 0, local: true, linked_local: false }
    }

    #[test]
    fn kind_27_is_entry_921_and_op_27() {
        assert_eq!(PLAYER_LOCAL_CMD_NPC_INTERACT, 27);
        assert_eq!(PLAYER_ENTRY_NPC_INTERACT, 921);
        assert_eq!(SLOT_FX_NPC_INTERACT, 27);
        assert!(admits(PLAYER_ENTRY_NPC_INTERACT));
        assert!(player_admitted(PLAYER_ENTRY_NPC_INTERACT), "921 is wired (kind 27, unit 57)");
        assert!(player_admitted(PLAYER_ENTRY_QUICK_STACK), "920 stays the quick stack");
        assert!(!player_admitted(PLAYER_ENTRY_NPC_INTERACT + 1), "922 is not wired");
        assert_eq!(PLAYER_ENTRY_NPC_INTERACT >> 4, PLAYER_UNIT_DRESSER, "921 is inside unit 57");
        assert_eq!(player_item_rows(PLAYER_ENTRY_NPC_INTERACT), 0, "the choice is a managed call (op 27), no item rows");
        assert_eq!(PLAYER_ENTRY_SLOTS, 928, "not raised");
        let cmd = npc_interact_record(3);
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_NPC_INTERACT));
    }

    #[test]
    fn the_record_carries_the_index_and_two_zero_ints() {
        let r = npc_interact_record(41);
        assert_eq!(({ r.kind }, { r.ints }), (PLAYER_LOCAL_CMD_NPC_INTERACT, [41, 0, 0]));
    }

    #[test]
    fn a_negative_index_or_a_reserved_int_is_malformed_first() {
        assert_eq!(npc_interact_verdict(&ok()), NpcInteractVerdict::Interact);
        assert_eq!(npc_interact_verdict(&NpcInteractFacts { well_formed: false, net_mode: 2, ..ok() }), NpcInteractVerdict::Malformed, "malformed before multiplayer");
    }

    #[test]
    fn the_linked_local_scope_admits_netmode_2_and_real_multiplayer_still_declines() {
        assert_eq!(npc_interact_verdict(&NpcInteractFacts { net_mode: 2, linked_local: true, ..ok() }), NpcInteractVerdict::Interact);
        assert_eq!(npc_interact_verdict(&NpcInteractFacts { net_mode: 2, ..ok() }), NpcInteractVerdict::Multiplayer);
        assert_eq!(npc_interact_verdict(&NpcInteractFacts { net_mode: 1, local: false, ..ok() }), NpcInteractVerdict::Multiplayer, "multiplayer before the local check");
    }

    #[test]
    fn not_local_declines() {
        assert_eq!(npc_interact_verdict(&NpcInteractFacts { local: false, ..ok() }), NpcInteractVerdict::NotLocal);
    }

    #[test]
    fn op_27_carries_the_index() {
        let c = npc_interact_call(41).expect("the call builds");
        assert_eq!({ c.ints }[..3], [PLAYER_CALL_SLOT_FX, SLOT_FX_NPC_INTERACT, 41]);
    }

    fn record(i0: i32, i1: i32, i2: i32) -> PlayerCommand {
        OutWriter::done().int(i0).int(i1).int(i2).build().unwrap()
    }

    fn run(i0: i32, i1: i32, i2: i32, rec: PlayerRecord, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        let mut items = crate::player::tests::item_table();
        crate::player::tests::run_item_entry(PLAYER_ENTRY_NPC_INTERACT, record(i0, i1, i2), rec, PlayerFacts::default(), input, &mut items)
    }

    #[test]
    fn an_interact_through_the_entry_yields_op_27_and_waits_for_its_resume() {
        let (st, state, c) = run(7, 0, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!(st, 0);
        assert_eq!({ c.ints }[..3], [PLAYER_CALL_SLOT_FX, SLOT_FX_NPC_INTERACT, 7]);
        assert_eq!({ state.phase }, P_INTERACT_AFTER);
    }

    #[test]
    fn declines_through_the_entry_yield_nothing() {
        let (st, state, _) = run(7, 0, 0, PlayerRecord::default(), PlayerWorldInput { net_mode: 1, ..Default::default() });
        assert_ne!(st, 0, "multiplayer declines");
        assert_ne!({ state.phase }, P_INTERACT_AFTER);
        let (st, state, _) = run(-1, 0, 0, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "a negative index declines");
        assert_ne!({ state.phase }, P_INTERACT_AFTER);
    }
}
