//! ABI 33 unit 17 `shoot_a`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_SHOOT` (272): `ItemCheck_Shoot(int i, Item sItem, int weaponDamage, bool withAudioVisualFeedback = true)`
//! * `PLAYER_ENTRY_SILENTLY_SHOOT_ITEM` (273): `SilentlyShootItem(Item sItem)`
//! * `PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT` (274): `FindSentryRestingSpot(int checkProj, out int worldX, out int worldY, out int pushYUp)`
//! * `PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA` (275): `LimitPointToPlayerReachableArea(ref Vector2 pointPosition)`
//! * `PLAYER_ENTRY_GET_FARTHEST_SPAWN_POSITION_ON_LINE` (276): `GetFarthestSpawnPositionOnLine(Vector2 startPos, float speedX, float speedY) -> Vector2`
//! * `PLAYER_ENTRY_PACK_GEM_STAFF_FEATURES` (277): `PackGemStaffFeatures(int shoot) -> float`
//! * segment A of `ItemCheck_Shoot` (entry 272, phases 0..=999, `player/shoot.rs`): [`shoot_segment`], pristine 47549-48420 (872 lines)
//!
//! Source (pristine Player.cs, ~1048 lines): PackGemStaffFeatures 50076-50095, SilentlyShootItem 47544-47547, FindSentryRestingSpot 53744-53788, PickSentryLandingSpot 50131-50149, GetFarthestSpawnPositionOnLine 50151-50177, SpawnMinionOnCursor 50179-50209, LimitPointToPlayerReachableArea 45918-45947.
//!
//! Ids: presentation and service `player_unit_id(17, 0..=999)` = 217000..=217999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit17ShootA.cs` (`PresentationUnit17` / `ServiceUnit17`).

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
        PLAYER_ENTRY_SILENTLY_SHOOT_ITEM => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_FARTHEST_SPAWN_POSITION_ON_LINE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PACK_GEM_STAFF_FEATURES => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// Segment A of `ItemCheck_Shoot` (phases 0..=999). Ends with `shoot::segment_next(state, shoot::SEGMENT_B)`.
pub fn shoot_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
