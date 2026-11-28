//! ABI 32 unit 4 `body_d`: segment D of `Player.Update(int i)` (entry 16), phases 3000..=3999. **Stub** (not ported).
//!
//! Source: pristine Player.cs 27156-27868: phase 3000: `else if (!flag19)` .. the end of the CCed-else branch (falling, wing glide, cart ramps, max fall speed); phase 3500: pristine 27600 .. 27868 (wing slowdown, GrabItems, LookForTileInteractions, tongue, the local block 27681-27825, control timers, GrappleMovement / StickyMovement / CheckDrowning CALLs).
//! Ends with `body::segment_next(state, SEGMENT_E)` (see `player/body.rs` for the hand-over, the shared local slots and this
//! segment's own `locals` block). The entry is admitted only when units 1..=5 all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(4, 0..=999)` = 204000..=204999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit4BodyD.cs` (`PresentationUnit4` / `ServiceUnit4`).

use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = false;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
