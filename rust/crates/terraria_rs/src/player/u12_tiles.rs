//! ABI 32 unit 12 `tiles`. Entries 200, 201 and 203 are **ported and admitted** (N32-003); the others are stubs.
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_UPDATE_TOUCHING_TILES (192): `UpdateTouchingTiles()`
//! * entry PLAYER_ENTRY_TRY_BOUNCING_BLOCKS (193): `TryBouncingBlocks(bool Falling)`
//! * entry PLAYER_ENTRY_CHECK_CRACKED_BRICK_BREAK (194): `CheckCrackedBrickBreak()`
//! * entry PLAYER_ENTRY_CHECK_ICE_BREAK (195): `CheckIceBreak()`
//! * entry PLAYER_ENTRY_APPLY_TOUCH_DAMAGE (196): `ApplyTouchDamage(int tileId, int x, int y)`
//! * entry PLAYER_ENTRY_BORDERS_MOVEMENT (197): `BordersMovement()`
//! * entry PLAYER_ENTRY_TRY_LANDING_ON_DETONATOR (198): `TryLandingOnDetonator()`
//! * entry PLAYER_ENTRY_UPDATE_NET_OFFSET (199): `UpdateNetOffset(bool fallThrough, bool ignorePlats)`
//! * entry PLAYER_ENTRY_RESIZE_HITBOX (200): `ResizeHitbox()` -- ported
//! * entry PLAYER_ENTRY_UPDATE_CONTROL_HOLDS (201): `UpdateControlHolds()` -- ported
//! * entry PLAYER_ENTRY_FLOOR_VISUALS (202): `FloorVisuals(bool Falling)`
//! * entry PLAYER_ENTRY_RESET_FLOOR_FLAGS (203): `ResetFloorFlags()` -- ported
//!
//! Source: pristine Player.cs UpdateTouchingTiles 57879-57910, TryBouncingBlocks 35169-35232, CheckCrackedBrickBreak
//! 23503-23574, CheckIceBreak 23576-23600, GetHurtTile 29204-29225 (a helper here), ApplyTouchDamage 29227-29273,
//! BordersMovement 24234-24316, TryLandingOnDetonator 35155-35167, UpdateNetOffset 28964-28995, ResizeHitbox
//! 29461-29476, UpdateControlHolds 29334-29355, FloorVisuals 23897-23933 + GetFloorTile 23944-23972 (MakeFloorDust
//! 23979-24232 is presentation: CALL 145), ResetFloorFlags 23935-23942.
//!
//! Ported entries: ResizeHitbox, ResetFloorFlags and UpdateControlHolds are one phase each, no host calls, no draws.
//! UpdateControlHolds moves the static `FlexibleWandCycleOffset` (`state.statics`) for the local player holding a
//! flexible tile wand.
//!
//! Ids: presentation and service `player_unit_id(12, 0..=999)` = 212000..=212999 (none used yet); the C# host side is
//! `csharp/common/PortDiag/PlayerUnit12Tiles.cs` (`PresentationUnit12` / `ServiceUnit12`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission: the three small entries are done.
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_RESIZE_HITBOX | PLAYER_ENTRY_UPDATE_CONTROL_HOLDS | PLAYER_ENTRY_RESET_FLOOR_FLAGS)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        PLAYER_ENTRY_RESIZE_HITBOX => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            resize_hitbox(&mut state.record, &state.facts);
            finish(state, done())
        }
        PLAYER_ENTRY_RESET_FLOOR_FLAGS => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            reset_floor_flags(&mut state.record);
            finish(state, done())
        }
        PLAYER_ENTRY_UPDATE_CONTROL_HOLDS => update_control_holds(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `ResizeHitbox()` (pristine 29461): feet stay put while the box becomes 20 x (42 + HeightOffsetBoost), or the mount's
/// `Delegations.PlayerSize` size when it answers one.
pub fn resize_hitbox(r: &mut PlayerRecord, f: &PlayerFacts) {
    r.position_y += r.height as f32;
    r.width = 20;
    r.height = 42 + f.height_offset_boost();
    if f.mount_active() && f.mount(PLAYER_MOUNT_SIZE_OVERRIDE) {
        r.width = f.mount_size_x;
        r.height = f.mount_size_y;
    }
    r.position_y -= r.height as f32;
}

/// `ResetFloorFlags()` (pristine 23935).
pub fn reset_floor_flags(r: &mut PlayerRecord) {
    r.slippy = 0;
    r.slippy2 = 0;
    r.sticky = 0;
    r.powerrun = 0;
    r.running_on_sand = 0;
}

/// `UpdateControlHolds()` (pristine 29334).
fn update_control_holds(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if host.is_some() {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    let r = &mut state.record;
    if r.who_am_i == ctx.input.my_player && state.facts.held(PLAYER_HELD_FLEXIBLE_WAND) {
        if r.control_up != 0 && r.release_up != 0 {
            state.statics.flexible_wand_cycle_offset -= 1;
        }
        if r.control_down != 0 && r.release_down != 0 {
            state.statics.flexible_wand_cycle_offset += 1;
        }
    }
    r.release_up = (r.control_up == 0) as u8;
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::run_entry;

    #[test]
    fn resize_keeps_the_feet_and_honours_the_mount() {
        let r = PlayerRecord { position_y: 100.0, height: 50, width: 30, ..PlayerRecord::default() };
        let (status, s, _) = run_entry(PLAYER_ENTRY_RESIZE_HITBOX, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((status, { s.record.width }, { s.record.height }, { s.record.position_y }), (0, 20, 42, 108.0));
        let stool = PlayerFacts { helper_flags: PLAYER_HELPER_STOOL_IN_USE, stool_height_boost: 12, ..PlayerFacts::default() };
        let (_, s, _) = run_entry(PLAYER_ENTRY_RESIZE_HITBOX, PlayerCommand::default(), r, stool, PlayerWorldInput::default());
        assert_eq!(({ s.record.height }, { s.record.position_y }), (54, 96.0));
        let mount = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE | PLAYER_MOUNT_SIZE_OVERRIDE, mount_height_boost: 30, mount_size_x: 40, mount_size_y: 20, ..PlayerFacts::default() };
        let (_, s, _) = run_entry(PLAYER_ENTRY_RESIZE_HITBOX, PlayerCommand::default(), r, mount, PlayerWorldInput::default());
        assert_eq!(({ s.record.width }, { s.record.height }, { s.record.position_y }), (40, 20, 130.0));
    }

    #[test]
    fn floor_flags_reset() {
        let r = PlayerRecord { slippy: 1, slippy2: 1, sticky: 1, powerrun: 1, running_on_sand: 1, ice_skate: 1, ..PlayerRecord::default() };
        let (_, s, _) = run_entry(PLAYER_ENTRY_RESET_FLOOR_FLAGS, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(({ s.record.slippy }, { s.record.sticky }, { s.record.running_on_sand }, { s.record.ice_skate }), (0, 0, 0, 1));
    }

    #[test]
    fn control_holds_release_up_and_wand_offset() {
        // A remote player (the server's case): the wand offset is untouched, releaseUp follows controlUp.
        let r = PlayerRecord { who_am_i: 0, control_up: 1, release_up: 1, control_down: 1, release_down: 1, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let wand = PlayerFacts { held_flags: PLAYER_HELD_FLEXIBLE_WAND, ..PlayerFacts::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_UPDATE_CONTROL_HOLDS, PlayerCommand::default(), r, wand, input);
        assert_eq!((status, { c.kind }, { s.record.release_up }, { s.statics.flexible_wand_cycle_offset }), (0, PLAYER_CMD_DONE, 0, 0));
        // The local player with a wand, up and down both pressed after release: -1 then +1.
        let local = PlayerWorldInput { my_player: 0, ..input };
        let (_, s, _) = run_entry(PLAYER_ENTRY_UPDATE_CONTROL_HOLDS, PlayerCommand::default(), PlayerRecord { release_down: 0, ..r }, wand, local);
        assert_eq!({ s.statics.flexible_wand_cycle_offset }, -1);
        let (_, s, _) = run_entry(PLAYER_ENTRY_UPDATE_CONTROL_HOLDS, PlayerCommand::default(), PlayerRecord { control_up: 0, ..r }, wand, local);
        assert_eq!(({ s.statics.flexible_wand_cycle_offset }, { s.record.release_up }), (1, 1));
    }
}
