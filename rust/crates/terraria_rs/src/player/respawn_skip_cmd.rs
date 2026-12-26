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

/// Bit 0 `AllowsRespawnTimerSkip()` (managed-side).
pub(crate) const SKIP_BIT_ALLOWED: i32 = 1 << 0;
/// Bit 1 the jump edge (`Utils.JustBecameTrue(Triggers.Current.Jump, ref _respawnSkipButtonClickable)`).
pub(crate) const SKIP_BIT_EDGE: i32 = 1 << 1;

/// The facts word `ints[0]` (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkipWord {
    pub allowed: bool,
    pub edge: bool,
}

impl SkipWord {

    /// The word for these facts (the inverse of [`SkipWord::decode`]).
    pub fn encode(self) -> i32 {
        (self.allowed as i32) * SKIP_BIT_ALLOWED | (self.edge as i32) * SKIP_BIT_EDGE
    }
}
