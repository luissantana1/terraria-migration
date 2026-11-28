//! ABI 32 unit 11 `liquid`. Entry 179 is **ported and admitted** (N32-003); the others are stubs.
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_WET_COLLISION (176): `WetCollision(bool fallThrough, bool ignorePlats, float movementSpeed)`
//! * entry PLAYER_ENTRY_DRY_COLLISION (177): `DryCollision(bool fallThrough, bool ignorePlats)`
//! * entry PLAYER_ENTRY_SLOPING_COLLISION (178): `SlopingCollision(bool fallThrough, bool ignorePlats)`
//! * entry PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT (179): `SlopeDownMovement()` -- ported
//! * entry PLAYER_ENTRY_TRY_FLOATING_IN_FLUID (180): `TryFloatingInFluid()`
//! * entry PLAYER_ENTRY_CHECK_DROWNING (181): `CheckDrowning()`
//! * entry PLAYER_ENTRY_TRY_TO_SHIMMER_UNSTUCK (182): `TryToShimmerUnstuck()`
//! * entry PLAYER_ENTRY_SHIMMER_UNSTUCK (183): `ShimmerUnstuck()`
//!
//! Source: pristine Player.cs WetCollision 23620-23635, TryFloatingInFluid 23637-23682, DryCollision 23684-23779
//! (TileCollision 23781-23790 is `player::player_tile_collision`), SlopingCollision 23866-23895, SlopeDownMovement
//! 23602-23618, CheckDrowning 23375-23501, TryToShimmerUnstuck 29096-29108, ShimmerUnstuck 29110-29139,
//! TryFindingShimmerFreeSpot 29141-29187 (not hooked: a helper here), ShouldFloatInWater 3856-3870 (a property).
//!
//! SlopeDownMovement: one phase, no draws, no host calls; `Collision.WalkDownSlope` runs on the native tile grid (no grid
//! = `PLAYER_ERR_GRID`, so the host runs the managed method).
//!
//! Ids: presentation and service `player_unit_id(11, 0..=999)` = 211000..=211999 (none used yet); the C# host side is
//! `csharp/common/PortDiag/PlayerUnit11Liquid.cs` (`PresentationUnit11` / `ServiceUnit11`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission: SlopeDownMovement is done.
pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            slope_down_movement(&mut state.record, &state.facts, ctx.input)?;
            finish(state, done())
        }
        PLAYER_ENTRY_WET_COLLISION
        | PLAYER_ENTRY_DRY_COLLISION
        | PLAYER_ENTRY_SLOPING_COLLISION
        | PLAYER_ENTRY_TRY_FLOATING_IN_FLUID
        | PLAYER_ENTRY_CHECK_DROWNING
        | PLAYER_ENTRY_TRY_TO_SHIMMER_UNSTUCK
        | PLAYER_ENTRY_SHIMMER_UNSTUCK => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `SlopeDownMovement()` (pristine 23602): `Collision.WalkDownSlope(position, velocity, width, height, gravity * gravDir)`
/// unless riding mount 48; `sloping` is set when the vertical velocity changed.
pub fn slope_down_movement(r: &mut PlayerRecord, f: &PlayerFacts, input: &PlayerWorldInput) -> Result<(), i32> {
    r.sloping = 0;
    if !f.mount_active() || f.mount_type != 48 {
        let y = r.velocity_y;
        let gravity = r.gravity * r.grav_dir;
        let (px, py, vx, vy) = walk_down_slope(r, input, gravity)?;
        r.position_x = px;
        r.position_y = py;
        r.velocity_x = vx;
        r.velocity_y = vy;
        if r.velocity_y != y {
            r.sloping = 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mount_48_skips_the_slope_walk_and_clears_sloping() {
        // Mount 48 never touches the grid, so this runs without one.
        let r = PlayerRecord { sloping: 1, velocity_y: 3.0, ..PlayerRecord::default() };
        let f = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 48, ..PlayerFacts::default() };
        let (status, state, command) = crate::player::tests::run_entry(PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT, PlayerCommand::default(), r, f, PlayerWorldInput::default());
        assert_eq!((status, { command.kind }, { state.record.sloping }, { state.record.velocity_y }), (0, PLAYER_CMD_DONE, 0, 3.0));
    }

    #[test]
    fn flat_ground_leaves_the_player_alone() {
        let _grid = crate::player::tests_grid::grid_tiles(64, 64, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let input = PlayerWorldInput { max_tiles_x: 64, max_tiles_y: 64, ..PlayerWorldInput::default() };
        // Standing on the floor at tile row 40 (feet at y = 640).
        let r = PlayerRecord { position_x: 400.0, position_y: 640.0 - 42.0, width: 20, height: 42, velocity_x: 1.0, gravity: 0.4, grav_dir: 1.0, ..PlayerRecord::default() };
        let (status, state, _) = crate::player::tests::run_entry(PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!(status, 0);
        assert_eq!(({ state.record.position_x }, { state.record.position_y }, { state.record.sloping }), (400.0, 598.0, 0));
    }
}
