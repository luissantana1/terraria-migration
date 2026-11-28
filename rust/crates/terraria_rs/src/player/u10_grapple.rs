//! ABI 32 unit 10 `grapple`. **Stub** (not ported).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_GRAPPLE_MOVEMENT: `GrappleMovement()`
//! * entry PLAYER_ENTRY_STICKY_MOVEMENT: `StickyMovement()`
//! * entry PLAYER_ENTRY_FIND_PULLEY: `FindPulley()`
//! * entry PLAYER_ENTRY_CAN_MOVE_FORWARD_ON_ROPE: `CanMoveForwardOnRope(dir, x, y) -> bool`
//! * entry PLAYER_ENTRY_QUEEN_SLIME_HOOK_TELEPORT: `DoQueenSlimeHookTeleport(Vector2)`
//!
//! Source: pristine Player.cs GrappleMovement 22793-22920, GetGrapplingForces 22939-23038 (not hooked: a helper here), DoQueenSlimeHookTeleport 22922-22937, StickyMovement 23092-23269, FindPulley 19769-19874, CanMoveForwardOnRope 24437-24456.
//!
//! Ids: presentation and service `player_unit_id(10, 0..=999)` = 210000..=210999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit10Grapple.cs` (`PresentationUnit10` / `ServiceUnit10`).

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
        PLAYER_ENTRY_GRAPPLE_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_STICKY_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_FIND_PULLEY => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CAN_MOVE_FORWARD_ON_ROPE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_QUEEN_SLIME_HOOK_TELEPORT => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
