//! ABI 35 unit 40 `teleport`: `Teleport` (640) and `Shellphone_Spawn` (642) are **ported** (native record and control flow, the
//! managed statements as CALLs 819..=825). `MagicConch` (641), `DemonConch` (643) and `TeleportationPotion` (644) are NOT
//! ported: their bodies use `Utils.CheckForGoodTeleportationSpot` (pristine Utils.cs 518-649 and its helpers) and
//! `TeleportHelpers.RequestMagicConchTeleportPosition` (GameContent/TeleportHelpers.cs 49-239 and its helpers). Those are not
//! Player methods of the split; plan 58 decision 1 keeps only the room-check, impending-doom and eye statics managed, so they
//! need a native port of their own (a sub-unit). Until then the three entries stay un-admitted and run managed.
//!
//! Pristine: Teleport 37772-37854 (try/catch: an exception in a CALL is a native failure, and the managed body runs with its
//! own catch), Shellphone_Spawn 56955-56972.
//!
//! Args (Teleport): floats[0..=1] newPos, ints[0] Style, ints[1] extraInfo. Args (Shellphone): none.
//! Locals (Teleport): locals[0] extraInfo2, locals_f[0] num, locals_f[1..=2] the old position (vector).

use super::u39_spawn::{force_clear_begin, force_clear_drive, FORCE_CLEAR_FIRST};
use super::u12_tiles::in_world;
use super::*;

/// Admitted: Teleport and Shellphone_Spawn. The conch and potion entries are not ported (see the module comment).
pub const ADMITTED: bool = true;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED && matches!(entry, PLAYER_ENTRY_TELEPORT | PLAYER_ENTRY_SHELLPHONE_SPAWN)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        PLAYER_ENTRY_TELEPORT => teleport(state, host, ctx),
        PLAYER_ENTRY_SHELLPHONE_SPAWN => shellphone_spawn(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

fn ans(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

fn owner(state: &PlayerState) -> bool {
    state.record.who_am_i == state.input.my_player
}

/// A CALL with ints from ints[1..] and floats from floats[0..].
fn call_with(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = call(id);
    for (k, v) in ints.iter().enumerate() {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().enumerate() {
        c.floats[k] = *v;
    }
    c
}

/// The entry CALL of another entry of this player (1000 + entry), with its arguments.
fn entry_call(entry: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    call_with(PLAYER_CALL_ENTRY_BASE + entry, ints, floats)
}

// ---- Teleport (640) -----------------------------------------------------------------------------------------------

// Phase map: 0 the funkytown cooldown (CALL 819); 1 the immunity timer and RemoveAllGrapplingHooks (CALL 530, style != 10);
// 2 StopVanityActions (CALL 742); 3 the shimmer clear (ClearBuff 353 through entry 450); 4 the effect at the entry (CALL 820);
// 5 PressurePlate (CALL 821); 6 position = newPos, SetOrRequestSpectating(-1) (CALL 567); 7 DoUnbreakableWallScan (CALL 790);
// 8 the sounds (CALL 822, style 8); 9 fallStart; 10 the camera and the map (CALL 823, owner); 11 the portal (style 4);
// 12 PressurePlate (CALL 821); 13 the shadows (CALL 796); 14 the exit effect (CALL 824); 15 DONE.
fn teleport(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx);
    let style = state.args.ints[0];
    let extra_info = state.args.ints[1];
    let new_pos = (state.args.floats[0], state.args.floats[1]);
    loop {
        match state.phase {
            0 => {
                state.phase = 1;
                return yield_at(state, 1, call_with(PLAYER_CALL_TP_FUNKY, &[], &[]));
            }
            1 => {
                state.record.environment_buff_immunity_timer = 4;
                state.phase = 2;
                if style != 10 {
                    return yield_at(state, 2, call_with(PLAYER_CALL_REMOVE_ALL_GRAPPLING_HOOKS, &[], &[]));
                }
            }
            2 => {
                state.phase = 3;
                return yield_at(state, 3, call(PLAYER_CALL_HURT_STOP_VANITY));
            }
            3 => {
                let r = &mut state.record;
                if r.shimmering != 0 || r.shimmer_wet != 0 {
                    r.shimmering = 0;
                    r.shimmer_wet = 0;
                    r.wet = 0;
                    state.phase = 4;
                    return yield_at(state, 4, entry_call(PLAYER_ENTRY_CLEAR_BUFF, &[353], &[]));
                }
                state.phase = 4;
            }
            4 => {
                // int extraInfo2 = 0; style 4: the last portal colour; style 9: the pylon style, and it is extraInfo2.
                let mut extra2 = 0;
                if style == 4 {
                    extra2 = state.record.last_portal_color_index;
                }
                if style == 9 {
                    state.record.last_teleport_pylon_style_used = extra_info;
                    extra2 = extra_info;
                }
                state.locals[0] = extra2;
                let r = &state.record;
                let num = (1f32 - r.teleport_time * 0.99f32).clamp(0.01f32, 1f32);
                state.locals_f[0] = num;
                state.locals_f[1] = r.position_x;
                state.locals_f[2] = r.position_y;
                state.phase = 5;
                return yield_at(state, 5, call_with(PLAYER_CALL_TP_EFFECT_ENTRY, &[style, extra2], &[num, new_pos.0, new_pos.1]));
            }
            5 => {
                state.phase = 6;
                return yield_at(state, 6, call_with(PLAYER_CALL_TP_PRESSURE, &[], &[]));
            }
            6 => {
                // position = newPos; netOffset = 0; SetOrRequestSpectating(-1)
                let r = &mut state.record;
                r.position_x = new_pos.0;
                r.position_y = new_pos.1;
                r.net_offset_x = 0f32;
                r.net_offset_y = 0f32;
                state.phase = 7;
                return yield_at(state, 7, call_with(PLAYER_CALL_SET_OR_REQUEST_SPECTATING, &[-1], &[]));
            }
            7 => {
                state.phase = 8;
                return yield_at(state, 8, call_with(PLAYER_CALL_SPAWN_UNBREAKABLE_SCAN, &[], &[]));
            }
            8 => {
                state.phase = 9;
                if style == 8 {
                    let (vx, vy) = (state.locals_f[1], state.locals_f[2]);
                    return yield_at(state, 9, call_with(PLAYER_CALL_TP_SOUNDS, &[], &[vx, vy, new_pos.0, new_pos.1]));
                }
            }
            9 => {
                state.record.fall_start = (state.record.position_y / 16f32) as i32;
                state.phase = 10;
            }
            10 => {
                // if (owner) { delay; StartCameraTransitionForPlayerTeleport(vector, 0.1f, delay); biomes; if (num > 0.1 || style != 0) {...} }
                state.phase = 11;
                if owner(state) {
                    let delay = if style == 1 { 10 } else { 0 };
                    let (vx, vy, num) = (state.locals_f[1], state.locals_f[2], state.locals_f[0]);
                    return yield_at(state, 11, call_with(PLAYER_CALL_TP_CAMERA, &[delay, style], &[vx, vy, num]));
                }
            }
            11 => {
                state.phase = 12;
                if style == 4 {
                    let r = &mut state.record;
                    r.last_portal_color_index = extra_info;
                    state.locals[0] = extra_info;
                    r.portal_physics_flag = 1;
                    r.gravity = 0f32;
                }
            }
            12 => {
                state.phase = 13;
                return yield_at(state, 13, call_with(PLAYER_CALL_TP_PRESSURE, &[], &[]));
            }
            13 => {
                state.phase = 14;
                return yield_at(state, 14, call_with(PLAYER_CALL_SPAWN_SHADOWS, &[], &[]));
            }
            14 => {
                // oldPosition = position + BlehOldPositionFixer; TeleportEffect(Exit, vector)
                let r = &mut state.record;
                r.old_position_x = r.position_x;
                r.old_position_y = r.position_y - 1f32;
                state.phase = 15;
                let (vx, vy, num) = (state.locals_f[1], state.locals_f[2], state.locals_f[0]);
                return yield_at(state, 15, call_with(PLAYER_CALL_TP_EFFECT_EXIT, &[style, state.locals[0]], &[num, vx, vy]));
            }
            15 => {
                state.record.teleport_time = 1f32;
                state.record.teleport_style = style;
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---- Shellphone_Spawn (642) ----------------------------------------------------------------------------------------

// Phase map: 0 the world spawn tile (CALL 792, the same resolution as Spawn_SetPositionAtWorldSpawn); 1 the force clear when the
// spawn is not valid (phases 60..=63), then Teleport (entry 640, style 11); 2 the velocity and the net message (CALL 825, netMode 2);
// 3 DONE.
fn shellphone_spawn(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            state.phase = 1;
            yield_at(state, 1, call_with(PLAYER_CALL_SPAWN_WORLD_TILE, &[], &[]))
        }
        1 => {
            let h = ans(host)?;
            let (fx, fy, flag, valid) = (h.ints[0], h.ints[1], h.ints[2] != 0, h.ints[3] != 0);
            if flag && !valid {
                force_clear_begin(state, fx, fy, 2);
                if let Some(c) = force_clear_drive(state, ctx.input)? {
                    return Ok(c);
                }
            }
            shellphone_teleport(state, fx, fy)
        }
        2 => shellphone_teleport_after(state, ctx),
        3 => finish(state, done()),
        FORCE_CLEAR_FIRST..=63 => match force_clear_drive(state, ctx.input)? {
            Some(c) => Ok(c),
            None => shellphone_teleport_from_state(state),
        },
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `new Point(floorX, floorY).ToWorldCoordinates(8f, 0f) - new Vector2(width / 2, height)`, then Teleport(newPos, 11).
fn shellphone_teleport(state: &mut PlayerState, floor_x: i32, floor_y: i32) -> Result<PlayerCommand, i32> {
    let r = &state.record;
    let x = (floor_x as f32) * 16f32 + 8f32 - ((r.width / 2) as f32);
    let y = (floor_y as f32) * 16f32 - (r.height as f32);
    state.locals_f[0] = x;
    state.locals_f[1] = y;
    state.phase = 2;
    yield_at(state, 2, entry_call(PLAYER_ENTRY_TELEPORT, &[11, 0], &[x, y]))
}

/// The Teleport answer's resume: `velocity = 0` and the net message (Shellphone_Spawn phase 2).
fn shellphone_teleport_after(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    state.record.velocity_x = 0f32;
    state.record.velocity_y = 0f32;
    state.phase = 3;
    if ctx.input.net_mode == 2 {
        let (x, y) = (state.locals_f[0], state.locals_f[1]);
        return yield_at(state, 3, call_with(PLAYER_CALL_TELEPORT_NET, &[11, 0], &[x, y]));
    }
    finish(state, done())
}

/// After the force clear: the teleport to the floor that was resolved (the floor is in the locals).
fn shellphone_teleport_from_state(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (fx, fy) = (state.locals[12], state.locals[13]);
    shellphone_teleport(state, fx, fy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_40_admits_teleport_and_shellphone_only() {
        assert!(admits(PLAYER_ENTRY_TELEPORT) && admits(PLAYER_ENTRY_SHELLPHONE_SPAWN));
        for entry in [PLAYER_ENTRY_MAGIC_CONCH, PLAYER_ENTRY_DEMON_CONCH, PLAYER_ENTRY_TELEPORTATION_POTION] {
            assert!(!admits(entry), "entry {entry} waits for the teleport spot utilities");
        }
    }

    #[test]
    fn call_ids_are_the_block_819_to_825() {
        assert_eq!(PLAYER_CALL_TP_FUNKY, 819);
        assert_eq!(PLAYER_CALL_TELEPORT_NET, 825);
    }
}
