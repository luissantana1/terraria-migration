//! ABI 32 unit 9 `wings`. **Stub** (not ported).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_WING_MOVEMENT: `WingMovement()`
//! * entry PLAYER_ENTRY_WING_AIR_LOGIC_TWEAKS: `WingAirLogicTweaks()`
//! * entry PLAYER_ENTRY_CARPET_MOVEMENT: `CarpetMovement()`
//! * entry PLAYER_ENTRY_WALL_CLIMB_MOVEMENT: `WallClimbMovement()`
//! * entry PLAYER_ENTRY_WALLSLIDE_MOVEMENT: `WallslideMovement()`
//! * entry PLAYER_ENTRY_ROLLER_SKATE_MOVEMENT: `RollerSkateMovement()`
//!
//! Source: pristine Player.cs WingMovement 22201-22421, WingAirLogicTweaks 29558-29582, CarpetMovement 22020-22068, WallClimbMovement 21783-21926, WallslideMovement 21928-22018, RollerSkateMovement 28760-28803.
//!
//! Ids: presentation and service `player_unit_id(9, 0..=999)` = 209000..=209999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit9Wings.cs` (`PresentationUnit9` / `ServiceUnit9`).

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
        PLAYER_ENTRY_WING_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_WING_AIR_LOGIC_TWEAKS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CARPET_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_WALL_CLIMB_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_WALLSLIDE_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_ROLLER_SKATE_MOVEMENT => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
