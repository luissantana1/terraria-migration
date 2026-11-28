//! ABI 32 unit 2 `body_b`: segment B of `Player.Update(int i)` (entry 16), phases 1000..=1999. **Stub** (not ported).
//!
//! Source: pristine Player.cs 25672-26497: `bool flag9 = pStone` .. ResetEffects / UpdateDyes / buffs / equips / armor sets (CALLs), merman / werewolf, stealth (3106, shroomite, vortex), stat caps, debuff speed factors, regen (CALLs), run speeds, UpdateJumpHeight (CALL), rope and pulley prelude, grapple count, brain of gravity, forced gravity.
//! Ends with `body::segment_next(state, SEGMENT_C)` (see `player/body.rs` for the hand-over, the shared local slots and this
//! segment's own `locals` block). The entry is admitted only when units 1..=5 all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(2, 0..=999)` = 202000..=202999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit2BodyB.cs` (`PresentationUnit2` / `ServiceUnit2`).

use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = false;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
