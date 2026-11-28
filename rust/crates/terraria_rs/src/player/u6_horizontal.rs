//! ABI 32 unit 6 `horizontal`. **Stub** (not ported).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_HORIZONTAL_MOVEMENT: `HorizontalMovement()`
//! * entry PLAYER_ENTRY_CAN_BE_PUSHED_BY_WIND: `CanBePushedByWind() -> bool`
//! * entry PLAYER_ENTRY_TRY_USING_DIGGER_CART: `TryUsingDiggerCart()`
//! * entry PLAYER_ENTRY_MOW_THE_LAWN: `MowTheLawn()`
//! * entry PLAYER_ENTRY_MOW_GRASS_TILE: `MowGrassTile(Vector2 thePos)`
//!
//! Source: pristine Player.cs HorizontalMovement 19897-20324, CanBePushedByWind 19876-19895, TryUsingDiggerCart 20326-20347, MowTheLawn 20445-20499, MowGrassTile 20501-20532 (SpawnFastRunParticles 20349-20443 is presentation: CALL 144).
//!
//! Ids: presentation and service `player_unit_id(6, 0..=999)` = 206000..=206999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit6Horizontal.cs` (`PresentationUnit6` / `ServiceUnit6`).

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
        PLAYER_ENTRY_HORIZONTAL_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CAN_BE_PUSHED_BY_WIND => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_USING_DIGGER_CART => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_MOW_THE_LAWN => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_MOW_GRASS_TILE => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
