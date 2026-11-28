//! ABI 33 unit 19 `shoot_c`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_TRY_PLACING_GOLF_BALL_NEAR_TEE` (304): `TryPlacingAGolfBallNearANearbyTee(Vector2 placePosition) -> bool`
//! * `PLAYER_ENTRY_GET_PREFERRED_GOLF_BALL_TO_USE` (305): `GetPreferredGolfBallToUse(out int projType)`
//! * `PLAYER_ENTRY_GET_ZENITH_TARGET` (306): `GetZenithTarget(Vector2 searchCenter, float maxDistance, out int npcTargetIndex) -> bool`
//! * segment C of `ItemCheck_Shoot` (entry 272, phases 2000..=2999, `player/shoot.rs`): [`shoot_segment`], pristine 49236-50074 (839 lines)
//!
//! Source (pristine Player.cs, ~975 lines): TryPlacingAGolfBallNearANearbyTee 50292-50352, GetPreferredGolfBallToUse 50354-50385, GetZenithTarget 47135-47159, GetSparkleGuitarTarget 47116-47133.
//!
//! Ids: presentation and service `player_unit_id(19, 0..=999)` = 219000..=219999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit19ShootC.cs` (`PresentationUnit19` / `ServiceUnit19`).

use super::*;

/// Every entry of the unit and its `ItemCheck_Shoot` segment are ported (the segment chain is admitted when units
/// 17..=19 all are).
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx, rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_TRY_PLACING_GOLF_BALL_NEAR_TEE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_PREFERRED_GOLF_BALL_TO_USE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_ZENITH_TARGET => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// Segment C of `ItemCheck_Shoot` (phases 2000..=2999). Ends with `finish(state, done())`.
pub fn shoot_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
