//! ABI 32 unit 3 `body_c`: segment C of `Player.Update(int i)` (entry 16), phases 2000..=2999. **Stub** (not ported).
//!
//! Source: pristine Player.cs 26498-27155: `if (pulley) {..} else if (grappling[0] == -1 && !tongued) {` .. up to `else if (!flag19)`: wings and movement-speed modifiers, mount speeds, HorizontalMovement / JumpMovement / DashMovement / CarpetMovement (CALLs), gravity control, flag19 / flag20, rocket boots, wing flight start; hands over at D_MID_BRANCH or D_AFTER_BRANCH (body.rs).
//! Ends with `body::segment_next(state, D_MID_BRANCH or D_AFTER_BRANCH)` (see `player/body.rs` for the hand-over, the shared local slots and this
//! segment's own `locals` block). The entry is admitted only when units 1..=5 all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(3, 0..=999)` = 203000..=203999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit3BodyC.cs` (`PresentationUnit3` / `ServiceUnit3`).

use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = false;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
