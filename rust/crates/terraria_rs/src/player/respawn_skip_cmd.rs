//! Plan 70 8e1 follow-up C (decision 95): the respawn skip, local command kind 13 (`PLAYER_LOCAL_CMD_RESPAWN_SKIP`), entry 907
//! (`PLAYER_ENTRY_RESPAWN_SKIP`, unit 56). The pristine click is the jump on the death screen (`Main.DrawInterface_35_YouDied`,
//! Main.cs 46283-46313): `if (LocalPlayer.AllowsRespawnTimerSkip()) { ... if (Utils.JustBecameTrue(jump, ref _respawnSkipButtonClickable))
//! { LocalPlayer.releaseJump = false; LocalPlayer.SkipRespawnTime(); } }`. `Player.SkipRespawnTime` (Player.cs 39411) is only
//! `respawnTimer = 1;`: it has no host effect (no sound, no text, no CALL), so the whole effect is native.
//!
//! `Player.AllowsRespawnTimerSkip` (Player.cs 39350) reads the ghost flag and the pvp death and the dead-time lockout, the NPC and
//! boss blockers, and the moon and event state. The sim owns `ghost` (checked here, natively); the rest are not sim rows
//! (`pvpDeath` is in the UI section, the blockers are NPC and boss rows of the managed side), so the sender folds them into
//! bit 0 of the facts word, as the v55 section does (`UI_LOCAL_SKIP_ALLOWED`, computed managed-side).
//!
//! Command layout: `ints[0]` the facts word [`SkipWord`]: bit 0 `AllowsRespawnTimerSkip()` (managed-side, see above), bit 1 the jump
//! edge (`Utils.JustBecameTrue`, the managed edge state `_respawnSkipButtonClickable`); bits 2..31 reserved (must be 0; a negative
//! word declines). `ints[1]` and `ints[2]` reserved (must be 0). No input bit: the jump is already in the input word.
//!
//! Verdict order (the pristine order of the draw, then the sim's own checks): `Malformed`, `Multiplayer` (`netMode != 0`, the
//! multiplayer path stays managed, as the craft and the reforge do), `NotDead` (the death screen draws only when dead), `Ghost`,
//! `NotAllowed`, `NoEdge`, then `Skip`. There is no timer gate: vanilla's draw calls `SkipRespawnTime()` (`respawnTimer = 1`)
//! whatever the timer holds. With a timer at 0 the player is due to respawn in this tick's update; the skip sets the timer to 1 and
//! the update's decrement (`Player.cs` 17172) brings it back to 0 and respawns him in the same tick, as vanilla does.
//!
//! Effect of `Skip` (native, no CALL): `releaseJump = false` (`record.release_jump`), `SkipRespawnTime()` (`record.respawn_timer = 1`).
//! Output: DONE (no operands). Every decline writes nothing; the managed draw runs.

use super::*;

pub const ADMITTED: bool = true;

/// The respawn skip's entry (`PLAYER_ENTRY_RESPAWN_SKIP`) is run by unit 56; this is its admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_RESPAWN_SKIP
}

/// Bit 0 `AllowsRespawnTimerSkip()` (managed-side).
pub const SKIP_BIT_ALLOWED: i32 = 1 << 0;
/// Bit 1 the jump edge (`Utils.JustBecameTrue(Triggers.Current.Jump, ref _respawnSkipButtonClickable)`).
pub const SKIP_BIT_EDGE: i32 = 1 << 1;
/// The reserved bits of the facts word: 2..31.
const SKIP_WORD_RESERVED: i32 = !(SKIP_BIT_ALLOWED | SKIP_BIT_EDGE);

/// The facts word `ints[0]` (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkipWord {
    pub allowed: bool,
    pub edge: bool,
}

impl SkipWord {
    /// Decodes the word; `None` for a negative word or any reserved bit set.
    pub fn decode(word: i32) -> Option<Self> {
        if word < 0 || word & SKIP_WORD_RESERVED != 0 {
            return None;
        }
        Some(Self { allowed: word & SKIP_BIT_ALLOWED != 0, edge: word & SKIP_BIT_EDGE != 0 })
    }

    /// The word for these facts (the inverse of [`SkipWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.allowed as i32) * SKIP_BIT_ALLOWED | (self.edge as i32) * SKIP_BIT_EDGE
    }
}

/// What the verdict reads. `word` is `None` when the record is malformed (a bad word or a reserved int).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkipFacts {
    pub word: Option<SkipWord>,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// `Player.dead` (the sim's record).
    pub dead: bool,
    /// `Player.ghost` (the sim's record).
    pub ghost: bool,
    /// `Player.respawnTimer` (the sim's record). Not read by the verdict (no timer gate); the skip sets it to 1.
    pub respawn_timer: i32,
}

/// The verdict for one jump click on the death screen, in the order of the module comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipVerdict {
    Malformed,
    Multiplayer,
    NotDead,
    Ghost,
    NotAllowed,
    NoEdge,
    /// The click is valid: `releaseJump = false`, `respawnTimer = 1`, natively.
    Skip,
}

pub fn skip_verdict(f: &SkipFacts) -> SkipVerdict {
    let Some(word) = f.word else {
        return SkipVerdict::Malformed;
    };
    if f.net_mode != 0 {
        return SkipVerdict::Multiplayer;
    }
    if !f.dead {
        return SkipVerdict::NotDead;
    }
    if f.ghost {
        return SkipVerdict::Ghost;
    }
    if !word.allowed {
        return SkipVerdict::NotAllowed;
    }
    if !word.edge {
        return SkipVerdict::NoEdge;
    }
    SkipVerdict::Skip
}

/// The entry arguments (`PLAYER_ENTRY_RESPAWN_SKIP`) of a kind 13 record: the three ints as they are.
pub fn respawn_skip_entry_args(cmd: &PlayerLocalCommand) -> PlayerCommand {
    let ints = cmd.ints;
    OutWriter::done().int(ints[0]).int(ints[1]).int(ints[2]).build().unwrap_or_default()
}

/// The entry (`PLAYER_ENTRY_RESPAWN_SKIP`). `Skip` writes the two sim fields and returns DONE; every other verdict declines
/// (nothing written; the managed draw runs its own skip).
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let word = a.int()?;
    let reserved_1 = a.int()?;
    let reserved_2 = a.int()?;
    let facts = SkipFacts {
        word: if reserved_1 == 0 && reserved_2 == 0 { SkipWord::decode(word) } else { None },
        net_mode: state.input.net_mode,
        dead: state.record.dead != 0,
        ghost: state.record.ghost != 0,
        respawn_timer: state.record.respawn_timer,
    };
    match skip_verdict(&facts) {
        SkipVerdict::Skip => {
            // LocalPlayer.releaseJump = false; LocalPlayer.SkipRespawnTime() (respawnTimer = 1).
            state.record.release_jump = 0;
            state.record.respawn_timer = 1;
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

#[cfg(test)]
mod respawn_skip_tests {
    use super::*;

    fn facts() -> SkipFacts {
        SkipFacts {
            word: Some(SkipWord { allowed: true, edge: true }),
            net_mode: 0,
            dead: true,
            ghost: false,
            respawn_timer: 600,
        }
    }

    fn state_with(word: i32, r1: i32, r2: i32) -> PlayerState {
        let mut state = PlayerState::default();
        state.args = OutWriter::done().int(word).int(r1).int(r2).build().unwrap();
        state.args.kind = PLAYER_ENTRY_RESPAWN_SKIP as u16;
        state
    }

    #[test]
    fn the_respawn_skip_is_kind_13_and_entry_907() {
        assert_eq!(PLAYER_LOCAL_CMD_RESPAWN_SKIP, 13);
        assert_eq!(PLAYER_ENTRY_RESPAWN_SKIP, 907);
        assert!(super::super::u56_slot::admits(PLAYER_ENTRY_RESPAWN_SKIP));
        assert!(player_admitted(PLAYER_ENTRY_RESPAWN_SKIP));
        assert!(player_admitted(PLAYER_ENTRY_NPC_TALK), "908 is the NPC talk (kind 14)");
        assert!(player_admitted(PLAYER_ENTRY_ELDER_SLIME_FREE), "909 is the elder slime (kind 15)");
        assert!(!player_admitted(PLAYER_ENTRY_CLEAR_NEW_AND_SHINY + 1), "918 is not wired");
        assert_eq!(player_item_rows(PLAYER_ENTRY_RESPAWN_SKIP), 0, "the skip reads no item rows");
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_RESPAWN_SKIP, reserved: 0, ints: [3, 0, 0] };
        let a = respawn_skip_entry_args(&cmd);
        assert_eq!({ a.ints }[..3], [3, 0, 0]);
    }

    #[test]
    fn the_facts_word_round_trips_and_reserved_bits_decline() {
        for allowed in [false, true] {
            for edge in [false, true] {
                let w = SkipWord { allowed, edge };
                assert_eq!(SkipWord::decode(w.encode()), Some(w));
            }
        }
        assert_eq!(SkipWord::decode(0b100), None, "bit 2 is reserved");
        assert_eq!(SkipWord::decode(-1), None, "a negative word is malformed");
    }

    #[test]
    fn a_malformed_word_is_malformed() {
        assert_eq!(skip_verdict(&SkipFacts { word: None, ..facts() }), SkipVerdict::Malformed);
    }

    #[test]
    fn multiplayer_declines() {
        assert_eq!(skip_verdict(&SkipFacts { net_mode: 1, ..facts() }), SkipVerdict::Multiplayer);
    }

    #[test]
    fn a_living_player_is_not_on_the_death_screen() {
        assert_eq!(skip_verdict(&SkipFacts { dead: false, ..facts() }), SkipVerdict::NotDead);
    }

    #[test]
    fn a_ghost_declines_as_allows_respawn_timer_skip() {
        assert_eq!(skip_verdict(&SkipFacts { ghost: true, ..facts() }), SkipVerdict::Ghost);
    }

    #[test]
    fn a_blocked_skip_or_no_jump_edge_declines() {
        let blocked = SkipFacts { word: Some(SkipWord { allowed: false, edge: true }), ..facts() };
        assert_eq!(skip_verdict(&blocked), SkipVerdict::NotAllowed);
        let held = SkipFacts { word: Some(SkipWord { allowed: true, edge: false }), ..facts() };
        assert_eq!(skip_verdict(&held), SkipVerdict::NoEdge);
    }

    #[test]
    fn a_timer_at_or_below_zero_still_skips_as_vanilla() {
        // Vanilla has no timer gate: SkipRespawnTime sets respawnTimer = 1 whatever it was.
        assert_eq!(skip_verdict(&SkipFacts { respawn_timer: 0, ..facts() }), SkipVerdict::Skip);
        assert_eq!(skip_verdict(&SkipFacts { respawn_timer: -3, ..facts() }), SkipVerdict::Skip);
    }

    #[test]
    fn a_valid_click_skips() {
        assert_eq!(skip_verdict(&facts()), SkipVerdict::Skip);
        assert_eq!(skip_verdict(&SkipFacts { respawn_timer: 1, ..facts() }), SkipVerdict::Skip);
    }

    #[test]
    fn the_entry_sets_the_timer_to_one_and_clears_the_jump_release() {
        let mut state = state_with(SkipWord { allowed: true, edge: true }.encode(), 0, 0);
        state.record.dead = 1;
        state.record.respawn_timer = 600;
        state.record.release_jump = 1;
        let inp = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &inp, players: &[], npcs: &[], projectiles: &[], items: &[] };
        let c = start(&mut state, &ctx).expect("the skip runs");
        assert_eq!({ c.ints[0] }, 0, "DONE carries no operands");
        assert_eq!({ state.waiting }, PLAYER_CMD_DONE);
        assert_eq!({ state.record.respawn_timer }, 1, "SkipRespawnTime: respawnTimer = 1");
        assert_eq!({ state.record.release_jump }, 0, "releaseJump = false");
    }

    #[test]
    fn the_entry_declines_and_writes_nothing_when_not_allowed() {
        let mut state = state_with(SkipWord { allowed: false, edge: true }.encode(), 0, 0);
        state.record.dead = 1;
        state.record.respawn_timer = 600;
        state.record.release_jump = 1;
        let inp = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &inp, players: &[], npcs: &[], projectiles: &[], items: &[] };
        assert_eq!(start(&mut state, &ctx), Err(PLAYER_ERR_DECLINED));
        assert_eq!((state.record.respawn_timer, state.record.release_jump), (600, 1));
    }

    #[test]
    fn a_nonzero_reserved_int_declines() {
        let mut state = state_with(SkipWord { allowed: true, edge: true }.encode(), 1, 0);
        state.record.dead = 1;
        state.record.respawn_timer = 600;
        let inp = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &inp, players: &[], npcs: &[], projectiles: &[], items: &[] };
        assert_eq!(start(&mut state, &ctx), Err(PLAYER_ERR_DECLINED));
        assert_eq!({ state.record.respawn_timer }, 600);
    }
}
