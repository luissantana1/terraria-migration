//! ABI 32 unit 8 `dash`. **Stub** (not ported).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_DASH_MOVEMENT: `DashMovement()`
//!
//! Source: pristine Player.cs DashMovement 21207-21714, DoCommonDashHandle 21722-21781 (not hooked: port it here as a helper).
//!
//! Ids: presentation and service `player_unit_id(8, 0..=999)` = 208000..=208999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit8Dash.cs` (`PresentationUnit8` / `ServiceUnit8`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx, rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_DASH_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
