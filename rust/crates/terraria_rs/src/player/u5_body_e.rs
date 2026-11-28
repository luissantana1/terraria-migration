//! ABI 32 unit 5 `body_e`: segment E of `Player.Update(int i)` (entry 16), phases 4000..=4999. **Stub** (not ported).
//!
//! Source: pristine Player.cs 27869-28533: lava damage, water / honey / shimmer entry and exit splashes, wet counters, mount liquid behaviour, gfxOffY, collision (Dry/Wet/Sloping CALLs, tracks), touching tiles, bouncing blocks, detonators, borders, ItemCheckWrapped / PlayerFrame CALLs, tail; ends the entry with DONE.
//! Ends with `body::segment_next(state, DONE)` (see `player/body.rs` for the hand-over, the shared local slots and this
//! segment's own `locals` block). The entry is admitted only when units 1..=5 all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(5, 0..=999)` = 205000..=205999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit5BodyE.cs` (`PresentationUnit5` / `ServiceUnit5`).

use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = false;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
