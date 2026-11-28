//! ABI 33 unit 18 `shoot_b`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_DESTROY_OLDEST_PROXIMITY_MINES` (288): `DestroyOldestProximityMinesOverMinesCap(int minesCap)`
//! * `PLAYER_ENTRY_FIND_SHARP_TEARS_SPOT` (289): `FindSharpTearsSpot(Vector2 targetSpot) -> Point`
//! * `PLAYER_ENTRY_MINION_ALT_FEATURE_USE` (290): `ItemCheck_MinionAltFeatureUse(Item sItem, bool cShoot)`
//! * `PLAYER_ENTRY_TURRET_ALT_FEATURE_USE` (291): `ItemCheck_TurretAltFeatureUse(Item sItem, bool cShoot)`
//! * segment B of `ItemCheck_Shoot` (entry 272, phases 1000..=1999, `player/shoot.rs`): [`shoot_segment`], pristine 48421-49235 (815 lines)
//!
//! Source (pristine Player.cs, ~992 lines): SpawnDigtoiseOnCursor 50097-50109, TrySpawnDigtoiseAt 50111-50129, FindSharpTearsSpot 50211-50269, FindSharpTearsOpening 50271-50290, DestroyOldestProximityMinesOverMinesCap 47468-47509, ItemCheck_MinionAltFeatureUse 50387-50394, ItemCheck_TurretAltFeatureUse 50396-50411.
//!
//! Ids: presentation and service `player_unit_id(18, 0..=999)` = 218000..=218999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit18ShootB.cs` (`PresentationUnit18` / `ServiceUnit18`).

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
        PLAYER_ENTRY_DESTROY_OLDEST_PROXIMITY_MINES => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_FIND_SHARP_TEARS_SPOT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_MINION_ALT_FEATURE_USE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TURRET_ALT_FEATURE_USE => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// Segment B of `ItemCheck_Shoot` (phases 1000..=1999). Ends with `shoot::segment_next(state, shoot::SEGMENT_C)`.
pub fn shoot_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}
