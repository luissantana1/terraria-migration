//! ABI 32 unit 10 `grapple`. **Ported and admitted** (every entry).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_GRAPPLE_MOVEMENT (160): `GrappleMovement()` (+ `GetGrapplingForces`, `RefreshMovementAbilities`)
//! * entry PLAYER_ENTRY_STICKY_MOVEMENT (161): `StickyMovement()` (+ `Collision.StickyTiles`)
//! * entry PLAYER_ENTRY_FIND_PULLEY (162): `FindPulley()` (+ `WorldGen.IsRope` / `GetRopeEnds`)
//! * entry PLAYER_ENTRY_CAN_MOVE_FORWARD_ON_ROPE (163): `CanMoveForwardOnRope(dir, x, y) -> bool`
//! * entry PLAYER_ENTRY_QUEEN_SLIME_HOOK_TELEPORT (164): `DoQueenSlimeHookTeleport(Vector2)`
//!
//! Source: pristine Player.cs GrappleMovement 22793-22920, GetGrapplingForces 22939-23038 (not hooked: a helper here),
//! DoQueenSlimeHookTeleport 22922-22937, StickyMovement 23092-23269, FindPulley 19769-19874, CanMoveForwardOnRope
//! 24437-24456; Collision.cs StickyTiles 3375; WorldGen.cs IsRope 70850, GetRopeEnds 70801.
//!
//! Phases:
//! * GrappleMovement: 0 start (CALL 113 `StopVanityActions(true)`); 1 local player on a hookless mount: CALL 160
//!   `mount.TryDismount`; 2 movement abilities, frames, the 403 search, then the GetGrapplingForces loop (3; it yields
//!   service 210002 for each latched 865 hook's rotation and resumes in 4); 5 forces applied and the minecart hook
//!   (the minecart hook when it sits on a track, 314: phases G_HOOK_*); 6..=8 the three `ChangeDir` steps (service 210000 when the
//!   direction changes); 9 the jump (service 210001 `RemoveAllGrapplingHooks` after a jump off the hook); 10 done.
//! * StickyMovement: 0 the scan (presentation 210101, the cobweb dust inside StickyTiles, resumes in 1); 1 the cobweb
//!   break (TILE_OP KillTile for the local player, resumes in 2); 2 NET_SEND 17 (client only); 3 velocity and the
//!   honey dust (presentation 210100, resumes in 4); 4 done.
//! * FindPulley: one phase, plus presentation 210102 (`Main.cameraX`, local player only).
//! * CanMoveForwardOnRope: one phase, no host calls.
//! * DoQueenSlimeHookTeleport: 0 the 150 TileCollision steps, service 210004 `Teleport`; 1 NET_SEND 65; 2 done.
//!
//! Draws: StickyTiles' `Next(30)` (cobweb, moving), StickyMovement's `Next(min, max)` (local player on a cobweb) and
//! `Next(5)` (honey) are native; the dust presentations draw in C#.
//!
//! Ids: presentation and service `player_unit_id(10, 0..=999)` = 210000..=210999; the C# host side is
//! `csharp/common/PortDiag/PlayerUnit10Grapple.cs` (`PresentationUnit10` / `ServiceUnit10`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(
            entry,
            PLAYER_ENTRY_GRAPPLE_MOVEMENT | PLAYER_ENTRY_STICKY_MOVEMENT | PLAYER_ENTRY_FIND_PULLEY | PLAYER_ENTRY_CAN_MOVE_FORWARD_ON_ROPE | PLAYER_ENTRY_QUEEN_SLIME_HOOK_TELEPORT
        )
}

/// S: `ChangeDir(i1)` (the composite arm rotations are not in the record).
pub const SERVICE_CHANGE_DIR: i32 = player_unit_id(10, 0);
/// S: `RemoveAllGrapplingHooks()` (the blacklist and the projectile kills are managed).
pub const SERVICE_REMOVE_ALL_HOOKS: i32 = player_unit_id(10, 1);
/// S: `Main.projectile[i1].rotation` -> float_value (the projectile row has no rotation).
pub const SERVICE_PROJECTILE_ROTATION: i32 = player_unit_id(10, 2);
// 210003 (GrappleMovement's minecart hook) is native since ABI 42 unit 48: phases G_HOOK_*.
/// S: `Teleport(new Vector2(f0, f1), i1)`.
pub const SERVICE_TELEPORT: i32 = player_unit_id(10, 4);
/// P: StickyMovement's honey dust: i1 = count (1..=3), positions (f0, f1), (f2, f3), (f4, f5); each is
/// `Dust.NewDust(pos, 4, 16, 153, 0, 0, 50)`, scale += `Main.rand.Next(0, 6)` * 0.1, velocity *= 0.1, noGravity.
pub const PRESENTATION_HONEY_DUST: i32 = player_unit_id(10, 100);
/// P: StickyTiles' cobweb dust: `Dust.NewDust(new Vector2(i1 * 16, i2 * 16), 16, 16, 30)`.
pub const PRESENTATION_COBWEB_DUST: i32 = player_unit_id(10, 101);
/// P: `Main.cameraX = Main.cameraX + f0 - f1` (FindPulley, local player only).
pub const PRESENTATION_CAMERA_X: i32 = player_unit_id(10, 102);

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    match state.args.kind as i32 {
        PLAYER_ENTRY_GRAPPLE_MOVEMENT => grapple_movement(state, host, ctx),
        PLAYER_ENTRY_STICKY_MOVEMENT => sticky_movement(state, host, ctx, rng),
        PLAYER_ENTRY_FIND_PULLEY => {
            if host.is_some() {
                return if state.phase == 1 { finish(state, done()) } else { Err(PLAYER_ERR_BAD_STATE) };
            }
            find_pulley(state, ctx)
        }
        PLAYER_ENTRY_CAN_MOVE_FORWARD_ON_ROPE => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let a = { state.args.ints };
            let ok = can_move_forward_on_rope(&state.record, a[0], a[1], a[2], ctx.input)?;
            finish(state, done_with(ok as i32, 0.0))
        }
        PLAYER_ENTRY_QUEEN_SLIME_HOOK_TELEPORT => queen_slime_hook_teleport(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Vector helpers (FNA semantics).

/// `Vector2.Length()`: the float sum of squares, the square root in double.
fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Vector2.Normalize` (NaN for zero, as in FNA).
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)
}

/// `Utils.SafeNormalize(v, default)`.
fn safe_normalize(x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (dx, dy)
    } else {
        normalize(x, y)
    }
}

fn bool_i(b: u8) -> i32 {
    (b != 0) as i32
}

/// `MountID.Sets.CanUseHooks`.
fn mount_can_use_hooks(t: i32) -> bool {
    matches!(t, 54 | 57 | 58 | 59 | 60)
}

/// `MountID.Sets.Cart`.
fn mount_is_cart(t: i32) -> bool {
    matches!(t, 6 | 11 | 13 | 15 | 16 | 18 | 19 | 20 | 21 | 22 | 24 | 25 | 26 | 27 | 28 | 29 | 30 | 31 | 32 | 33 | 34 | 35 | 36 | 38 | 39 | 51 | 53)
}

/// `Main.tileRope` (Main.cs 9459-9467).
fn tile_rope(t: u16) -> bool {
    matches!(t, 213 | 214 | 353 | 365 | 366 | 449 | 450 | 451 | 504)
}

fn cell(x: i32, y: i32) -> Result<Option<crate::tile_grid::GolfCell>, i32> {
    crate::tile_grid::projectile_golf_cell(x, y).map_err(|_| PLAYER_ERR_GRID)
}

/// `Main.tile[x, y].active() && Main.tileRope[type]`; a null cell reads as an empty tile.
fn active_rope(x: i32, y: i32) -> Result<bool, i32> {
    Ok(cell(x, y)?.is_some_and(|c| c.active && tile_rope(c.tile_type)))
}

fn hook<'a>(ctx: &PlayerContext<'a>, r: &PlayerRecord, k: i32) -> Result<&'a PlayerProjectilePeer, i32> {
    ctx.projectile(r.grappling_at(k)).ok_or(PLAYER_ERR_TABLE)
}

fn net_send(msg: i32, number: i32, n2: f32, n3: f32, n4: f32, n5: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c.floats[0] = n2;
    c.floats[1] = n3;
    c.floats[2] = n4;
    c.ints[4] = n5;
    c
}

// ---------------------------------------------------------------------------------------------------------------------
// GrappleMovement (pristine 22793) + GetGrapplingForces (22939).
//
// scratch: 0 = the 403 hook slot (-1 none), 1 = forces loop index, 2 = forces hook count, 3 = preferred direction set,
// 4 = preferred direction, 5 = `flag2 | flag`, 6 = flag3; scratch_f: 0 / 1 = the forces sums.

const G_LOOP: u16 = 3;
const G_ROTATION: u16 = 4;
const G_APPLY: u16 = 5;
const G_DIR_PREFERRED: u16 = 6;
const G_DIR_RIGHT: u16 = 7;
const G_DIR_LEFT: u16 = 8;
const G_JUMP: u16 = 9;
const G_DONE: u16 = 10;
// ABI 42 unit 48: the minecart hook (was service 210003). scratch[7] / extra[0] the hook's tile, scratch_f[2..4] its
// `Position`, scratch_f[4..7] the rotation and origin the sparks see (set before SetMount).
const G_HOOK_ITEM: u16 = 11;
const G_HOOK_MOUNT: u16 = 12;
const G_HOOK_SPARKS: u16 = 13;

/// `ChangeDir(dir)`: nothing when the direction already matches, else the service; resumes at `next`.
fn change_dir(state: &mut PlayerState, dir: i32, next: u16) -> Option<Result<PlayerCommand, i32>> {
    if dir == state.record.direction {
        state.phase = next;
        return None;
    }
    let mut c = service(SERVICE_CHANGE_DIR);
    c.ints[1] = dir;
    Some(yield_at(state, next, c))
}

fn grapple_movement(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    if host.is_none() && state.phase != 0 {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    for _ in 0..64 {
        match state.phase {
            0 => {
                if host.is_some() {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
                if state.record.grappling_at(0) < 0 {
                    state.phase = G_DONE;
                    return finish(state, done());
                }
                let mut c = call(PLAYER_CALL_STOP_VANITY_ACTIONS);
                c.ints[1] = 1;
                return yield_at(state, 1, c);
            }
            1 => {
                host = None;
                if ctx.input.my_player == state.record.who_am_i && state.facts.mount_active() && !mount_can_use_hooks(state.facts.mount_type) {
                    return yield_at(state, 2, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
                }
                state.phase = 2;
            }
            2 => {
                host = None;
                grapple_prelude(state, ctx)?;
                state.phase = G_LOOP;
            }
            G_LOOP => {
                if host.is_some() {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
                if let Some(c) = forces_loop(state, ctx)? {
                    return yield_at(state, G_ROTATION, c);
                }
                state.phase = G_APPLY;
                if let Some(c) = grapple_apply_forces(state, ctx)? {
                    return yield_at(state, G_HOOK_ITEM, c);
                }
                state.phase = G_DIR_PREFERRED;
            }
            G_HOOK_ITEM => {
                // After RemoveAllGrapplingHooks: the cart to use (miscEquips[2], an item the entry has no row for).
                host = None;
                let mut c = call(PLAYER_CALL_MOUNT_FX);
                c.ints[1] = MOUNT_FX_HOOK_CART_TYPE;
                return yield_at(state, G_HOOK_MOUNT, c);
            }
            G_HOOK_MOUNT => {
                let Some(h) = host.take() else { return Err(PLAYER_ERR_BAD_STATE) };
                let num4 = h.int_value;
                let boost = super::mount_data_table::mount_data(num4).map_or(0, |row| row.height_boost);
                let r = &state.record;
                let num5 = r.height + boost;
                let (tx, ty) = (state.scratch[7], state.extra[0]);
                let pos = (state.scratch_f[2], state.scratch_f[3]);
                let s = super::minecart::settings_of(&state.facts);
                let on = super::minecart::on_grid(|g| super::minecart::get_on_track(g, &s, tx, ty, pos, r.width, num5))?;
                state.phase = G_DIR_PREFERRED;
                if let Some(p) = on {
                    let solid = super::minecart::on_grid(|g| teleport_search::solid_collision_v(g, ctx.input, p.0, p.1, r.width, num5 - 20, false))?;
                    if !solid {
                        let r = &mut state.record;
                        r.position_x = p.0;
                        r.position_y = p.1;
                        state.scratch_f[4] = r.full_rotation;
                        state.scratch_f[5] = r.full_rotation_origin_x;
                        state.scratch_f[6] = r.full_rotation_origin_y;
                        let mut c = call(PLAYER_CALL_MOUNT_SET_MOUNT);
                        c.ints[1] = num4;
                        return yield_at(state, G_HOOK_SPARKS, c);
                    }
                }
            }
            G_HOOK_SPARKS => {
                host = None;
                let mut c = call(PLAYER_CALL_MOUNT_FX);
                c.ints[1] = MOUNT_FX_HOOK_SPARKS;
                c.ints[2] = 25;
                let mut f = c.floats;
                f[..3].copy_from_slice(&[state.scratch_f[4], state.scratch_f[5], state.scratch_f[6]]);
                c.floats = f;
                return yield_at(state, G_DIR_PREFERRED, c);
            }
            G_ROTATION => {
                let Some(h) = host.take() else { return Err(PLAYER_ERR_BAD_STATE) };
                forces_rotated_hook(state, h.float_value);
                state.scratch[1] += 1;
                state.phase = G_LOOP;
            }
            G_DIR_PREFERRED => {
                host = None;
                if state.record.item_animation != 0 {
                    state.phase = G_JUMP;
                    continue;
                }
                let vx = state.record.velocity_x;
                if vx == 0.0 && state.scratch[3] != 0 {
                    let dir = state.scratch[4];
                    if let Some(c) = change_dir(state, dir, G_DIR_RIGHT) {
                        return c;
                    }
                } else {
                    state.phase = G_DIR_RIGHT;
                }
            }
            G_DIR_RIGHT => {
                host = None;
                if state.record.velocity_x > 0.0 {
                    if let Some(c) = change_dir(state, 1, G_DIR_LEFT) {
                        return c;
                    }
                } else {
                    state.phase = G_DIR_LEFT;
                }
            }
            G_DIR_LEFT => {
                host = None;
                if state.record.velocity_x < 0.0 {
                    if let Some(c) = change_dir(state, -1, G_JUMP) {
                        return c;
                    }
                } else {
                    state.phase = G_JUMP;
                }
            }
            G_DONE => {
                // After RemoveAllGrapplingHooks.
                if host.is_none() {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
                return finish(state, done());
            }
            G_JUMP => {
                host = None;
                let _ = host;
                let r = &mut state.record;
                if r.control_jump != 0 {
                    if r.release_jump != 0 {
                        let mut flag4 = state.scratch[5] != 0;
                        if r.control_down != 0 {
                            flag4 = false;
                        }
                        if state.scratch[6] != 0 && r.control_up == 0 {
                            flag4 = false;
                        }
                        if flag4 {
                            r.velocity_y = 0.0 - state.statics.jump_speed;
                            r.jump = if r.old_style_parkour != 0 { state.statics.jump_height / 2 } else { state.statics.jump_height };
                            r.release_jump = 0;
                        } else {
                            r.velocity_y += 0.01;
                            r.release_jump = 0;
                        }
                        super::u7_jump::refresh_double_jumps(r);
                        return yield_at(state, G_DONE, service(SERVICE_REMOVE_ALL_HOOKS));
                    }
                } else {
                    r.release_jump = 1;
                }
                state.phase = G_DONE;
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

/// GrappleMovement from `canCarpet = true` to the 403 search; starts the forces loop.
fn grapple_prelude(state: &mut PlayerState, ctx: &PlayerContext) -> Result<(), i32> {
    let r = &mut state.record;
    r.can_carpet = 1;
    r.carpet_frame = -1;
    r.wing_frame = 1;
    let (vx, vy) = (r.velocity_x, r.velocity_y);
    let flag = length(vx, vy) < 2.0;
    let flag2 = r.wet != 0 && (vy as f64) > -0.02 && (vy as f64) < 0.02;
    if (flag2 | flag) || vy == 0.0 {
        r.wing_frame = 0;
    }
    if r.wings == 4 {
        r.wing_frame = 3;
    }
    if r.wings == 30 {
        r.wing_frame = 0;
    }
    // RefreshMovementAbilities(true) (pristine 23040).
    r.wing_time = r.wing_time_max as f32;
    r.rocket_time = r.rocket_time_max;
    r.rocket_delay = 0;
    super::u7_jump::refresh_double_jumps(r);
    r.rocket_frame = 0;
    r.can_rocket = 0;
    r.rocket_release = 0;
    r.fall_start = (r.position_y / 16.0) as i32;
    let mut num = -1;
    for i in 0..r.grap_count {
        if hook(ctx, r, i)?.projectile_type == 403 {
            num = i;
        }
    }
    state.scratch = [num, 0, 0, 0, 0, (flag2 | flag) as i32, 0, 0];
    state.scratch_f[0] = 0.0;
    state.scratch_f[1] = 0.0;
    Ok(())
}

/// The GetGrapplingForces loop from `scratch[1]`; returns the rotation service when an 865 hook needs its rotation (the
/// loop resumes in [`forces_rotated_hook`] for that hook).
fn forces_loop(state: &mut PlayerState, ctx: &PlayerContext) -> Result<Option<PlayerCommand>, i32> {
    while state.scratch[1] < state.record.grap_count {
        let r = &state.record;
        let p = hook(ctx, r, state.scratch[1])?;
        let ai0 = { p.ai }[0];
        if ai0 != 2.0 || p.position_x.is_nan() || p.position_y.is_nan() {
            state.scratch[1] += 1;
            continue;
        }
        state.scratch_f[0] += p.position_x + (p.width / 2) as f32;
        state.scratch_f[1] += p.position_y + (p.height / 2) as f32;
        state.scratch[2] += 1;
        let (cx, cy) = r.center();
        let (pcx, pcy) = p.center();
        let gd = r.grav_dir;
        let input_x = (bool_i(r.control_right) - bool_i(r.control_left)) as f32;
        let input_y = (bool_i(r.control_down) - bool_i(r.control_up)) as f32 * gd;
        match p.projectile_type {
            446 => {
                let (mut x, mut y) = (input_x, input_y);
                if !(x == 0.0 && y == 0.0) {
                    (x, y) = normalize(x, y);
                }
                x *= 100.0;
                y *= 100.0;
                let (mut ux, mut uy) = normalize(cx - pcx + x, cy - pcy + y);
                if ux.is_nan() || uy.is_nan() {
                    (ux, uy) = (-0.0, -1.0);
                }
                let num4 = 200.0f32;
                state.scratch_f[0] += ux * num4;
                state.scratch_f[1] += uy * num4;
            }
            652 => {
                let (v2x, v2y) = safe_normalize(input_x, input_y, 0.0, 0.0);
                let (v3x, v3y) = (pcx - cx, pcy - cy);
                let (v4x, v4y) = safe_normalize(v3x, v3y, 0.0, 0.0);
                let (mut valx, mut valy) = (0.0f32, 0.0f32);
                if !(v2x == 0.0 && v2y == 0.0) {
                    let dot = v4x * v2x + v4y * v2y;
                    (valx, valy) = (v4x * dot, v4y * dot);
                }
                let mut num5 = 6.0f32;
                if valx * v3x + valy * v3y < 0.0 && length(v3x, v3y) >= 600.0 {
                    num5 = 0.0;
                }
                state.scratch_f[0] += 0.0 - v3x + valx * num5;
                state.scratch_f[1] += 0.0 - v3y + valy * num5;
            }
            865 => {
                let mut c = service(SERVICE_PROJECTILE_ROTATION);
                c.ints[1] = r.grappling_at(state.scratch[1]);
                return Ok(Some(c));
            }
            _ => {}
        }
        state.scratch[1] += 1;
    }
    Ok(None)
}

/// The 865 part of the forces loop, given the hook's rotation.
fn forces_rotated_hook(state: &mut PlayerState, rotation: f32) {
    let f = rotation - std::f32::consts::PI / 2.0;
    let (rx, ry) = ((f as f64).cos() as f32, (f as f64).sin() as f32);
    let (v5x, v5y) = safe_normalize(rx, ry, 0.0, 1.0);
    let (v6x, v6y) = (-v5x * 28.0, -v5y * 28.0);
    state.scratch_f[0] += v6x;
    state.scratch_f[1] += v6y;
    if v5x != 0.0 {
        state.scratch[3] = 1;
        state.scratch[4] = if v5x > 0.0 { 1 } else { -1 };
    }
}

/// The end of GetGrapplingForces and GrappleMovement up to the 403 minecart hook; returns the minecart service when the
/// hook sits on a track.
fn grapple_apply_forces(state: &mut PlayerState, ctx: &PlayerContext) -> Result<Option<PlayerCommand>, i32> {
    let r = &state.record;
    let (pvx, pvy) = if state.scratch[2] == 0 {
        (r.velocity_x, r.velocity_y)
    } else {
        let n3 = state.scratch[2] as f32;
        let num6 = state.scratch_f[0] / n3;
        let num7 = state.scratch_f[1] / n3;
        let (fx, fy) = r.center();
        let mut px = num6 - fx;
        let mut py = num7 - fy;
        let num8 = ((px * px + py * py) as f64).sqrt() as f32;
        let num9 = match hook(ctx, r, 0)?.projectile_type {
            315 => 14.0f32,
            73 | 74 => 12.5,
            487 => 12.0,
            646..=649 => 16.0,
            _ => 11.0,
        };
        let num10 = if num8 > num9 { num9 / num8 } else { 1.0 };
        px *= num10;
        py *= num10;
        (px, py)
    };
    let r = &mut state.record;
    if pvy > 0.0 {
        r.going_down_with_grapple = 1;
    }
    state.scratch[6] = (pvy > 0.0 && r.velocity_y == 0.0) as i32;
    r.velocity_x = pvx;
    r.velocity_y = pvy;
    let num = state.scratch[0];
    if num != -1 {
        let index = r.grappling_at(num);
        let p = ctx.projectile(index).ok_or(PLAYER_ERR_TABLE)?;
        let (x, y, w, h) = (r.position_x, r.position_y, r.width, r.height);
        if p.position_x < x + w as f32 && p.position_x + p.width as f32 >= x && p.position_y < y + h as f32 && p.position_y + p.height as f32 >= y {
            let num2 = (p.position_x + (p.width / 2) as f32) as i32 / 16;
            let num3 = (p.position_y + (p.height / 2) as f32) as i32 / 16;
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
            let (_, t) = crate::tile_grid::projectile_tile_active_type(num2, num3).map_err(|_| PLAYER_ERR_GRID)?;
            if t == 314 {
                // `Vector2 Position` from the hook, then RemoveAllGrapplingHooks; the rest at G_HOOK_ITEM.
                state.scratch[7] = num2;
                state.extra[0] = num3;
                state.scratch_f[2] = p.position_x + (p.width / 2) as f32 - (r.width / 2) as f32;
                state.scratch_f[3] = p.position_y + (p.height / 2) as f32 - (r.height / 2) as f32;
                return Ok(Some(service(SERVICE_REMOVE_ALL_HOOKS)));
            }
        }
    }
    Ok(None)
}

// ---------------------------------------------------------------------------------------------------------------------
// StickyMovement (pristine 23092) + Collision.StickyTiles (Collision.cs 3375).
//
// scratch: 0 / 1 = the sticky tile, 2 = flag (fast cart), 3 = flag2 (mount 56 / 61).

/// `Collision.StickyTiles`: (the tile, whether the cobweb dust spawns). The `Next(30)` draw is made here.
fn sticky_tiles(px: f32, py: f32, vx: f32, vy: f32, width: i32, height: i32, input: &PlayerWorldInput, rng: &mut UnifiedRandom) -> Result<Option<(i32, i32, bool)>, i32> {
    let mut num = (px / 16.0) as i32 - 1;
    let mut num2 = ((px + width as f32) / 16.0) as i32 + 2;
    let mut num3 = (py / 16.0) as i32 - 1;
    let mut num4 = ((py + height as f32) / 16.0) as i32 + 2;
    if num < 0 {
        num = 0;
    }
    if num2 > input.max_tiles_x {
        num2 = input.max_tiles_x;
    }
    if num3 < 0 {
        num3 = 0;
    }
    if num4 > input.max_tiles_y - 40 {
        num4 = input.max_tiles_y - 40;
    }
    let speed = (vx.abs() + vy.abs()) as f64;
    for i in num..num2 {
        for j in num3..num4 {
            let Some(c) = cell(i, j)? else { continue };
            if !c.nactive {
                continue;
            }
            let (tx, mut ty) = ((i * 16) as f32, (j * 16) as f32);
            if c.tile_type == 51 {
                let num5 = 0.0f32;
                if px + width as f32 > tx - num5 && px < tx + 16.0 + num5 && py + height as f32 > ty && (py as f64) < ty as f64 + 16.01 {
                    let dust = speed > 0.7 && rng.next_max(30).map_err(|_| PLAYER_ERR_RNG)? == 0;
                    return Ok(Some((i, j, dust)));
                }
            } else {
                if c.tile_type != 229 || c.slope != 0 {
                    continue;
                }
                let num6 = 1.0f32;
                let mut num7 = 16.01f32;
                if c.half {
                    ty += 8.0;
                    num7 -= 8.0;
                }
                if px + width as f32 > tx - num6 && px < tx + 16.0 + num6 && py + height as f32 > ty && py < ty + num7 {
                    return Ok(Some((i, j, false)));
                }
            }
        }
    }
    Ok(None)
}

fn sticky_movement(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut host = host;
    if host.is_none() && state.phase != 0 {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    for _ in 0..8 {
        match state.phase {
            0 => {
                if host.is_some() {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
                let r = &mut state.record;
                if r.shimmering != 0 {
                    return finish(state, done());
                }
                let f = &state.facts;
                let flag = f.mount_active() && f.mount_type > 0 && mount_is_cart(f.mount_type) && r.velocity_x.abs() > 5.0;
                // `mount.Type` is -1 while the mount is inactive (Mount.Reset), so `mount.Type == 61` needs it active.
                let flag2 = f.mount_active() && (f.mount_type == 56 || f.mount_type == 61);
                let dy = r.grav_dir * 0.01;
                let found = sticky_tiles(r.position_x - 0.0, r.position_y - dy, r.velocity_x, r.velocity_y, r.width, r.height, ctx.input, rng)?;
                let Some((x, y, dust)) = found else {
                    r.sticky_break = 0;
                    return finish(state, done());
                };
                state.scratch[0] = x;
                state.scratch[1] = y;
                state.scratch[2] = flag as i32;
                state.scratch[3] = flag2 as i32;
                if dust {
                    let mut c = presentation(PRESENTATION_COBWEB_DUST);
                    c.ints[1] = x;
                    c.ints[2] = y;
                    return yield_at(state, 1, c);
                }
                state.phase = 1;
            }
            1 => {
                host = None;
                let (x, y) = (state.scratch[0], state.scratch[1]);
                let t = cell(x, y)?.map_or(0, |c| c.tile_type);
                let r = &mut state.record;
                if r.who_am_i == ctx.input.my_player && t == 51 && (r.velocity_x != 0.0 || r.velocity_y != 0.0) {
                    r.sticky_break += 1;
                    let (min, max) = if state.scratch[3] != 0 { (80, 300) } else { (20, 100) };
                    let draw = rng.next_range(min, max).map_err(|_| PLAYER_ERR_RNG)?;
                    if (r.sticky_break > draw) | (state.scratch[2] != 0) {
                        r.sticky_break = 0;
                        let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
                        c.ints[0] = 0;
                        c.ints[1] = x;
                        c.ints[2] = y;
                        return yield_at(state, 2, c);
                    }
                }
                state.phase = 3;
            }
            2 => {
                host = None;
                let (x, y) = (state.scratch[0], state.scratch[1]);
                if ctx.input.net_mode == 1 && !cell(x, y)?.is_some_and(|c| c.active) {
                    return yield_at(state, 3, net_send(17, 0, x as f32, y as f32, 0.0, 0));
                }
                state.phase = 3;
            }
            3 => {
                // Entered directly or after NET_SEND 17.
                return sticky_velocity(state, rng);
            }
            4 => {
                if host.is_none() {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

/// StickyMovement from `if (flag) return;` to the end.
fn sticky_velocity(state: &mut PlayerState, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if state.scratch[2] != 0 {
        return finish(state, done());
    }
    let (num3, num4, flag2) = (state.scratch[0], state.scratch[1], state.scratch[3] != 0);
    let t = cell(num3, num4)?.map_or(0, |c| c.tile_type);
    let r = &mut state.record;
    r.fall_start = (r.position_y / 16.0) as i32;
    if t != 229 {
        r.jump = 0;
    }
    if flag2 {
        r.velocity_x *= 0.5;
        r.velocity_y *= 0.5;
        if length(r.velocity_x, r.velocity_y) < 0.0025 {
            let (nx, ny) = safe_normalize(r.velocity_x, r.velocity_y, 0.0, 0.0);
            r.velocity_x = nx * 0.0025;
            r.velocity_y = ny * 0.0025;
        }
    } else {
        if r.velocity_x > 1.0 {
            r.velocity_x = 1.0;
        }
        if r.velocity_x < -1.0 {
            r.velocity_x = -1.0;
        }
        if (r.velocity_x as f64) > 0.75 || (r.velocity_x as f64) < -0.75 {
            r.velocity_x *= 0.85;
        } else {
            r.velocity_x *= 0.6;
        }
        if r.grav_dir == -1.0 {
            if r.velocity_y < -1.0 {
                r.velocity_y = -1.0;
            }
            if r.velocity_y > 5.0 {
                r.velocity_y = 5.0;
            }
            if r.velocity_y > 0.0 {
                r.velocity_y *= 0.96;
            } else {
                r.velocity_y *= 0.3;
            }
        } else {
            if r.velocity_y > 1.0 {
                r.velocity_y = 1.0;
            }
            if r.velocity_y < -5.0 {
                r.velocity_y = -5.0;
            }
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.96;
            } else {
                r.velocity_y *= 0.3;
            }
        }
    }
    if t != 229 || rng.next_max(5).map_err(|_| PLAYER_ERR_RNG)? != 0 || (!((r.velocity_y as f64) > 0.15) && !(r.velocity_y < 0.0)) {
        return finish(state, done());
    }
    let left = ((num3 * 16) as f32) < r.position_x + (r.width / 2) as f32;
    let dust_x = if left { r.position_x - 4.0 } else { r.position_x + r.width as f32 - 2.0 };
    let mut c = presentation(PRESENTATION_HONEY_DUST);
    let mut count = 0usize;
    c.floats[0] = dust_x;
    c.floats[1] = (num4 * 16) as f32;
    count += 1;
    for k in 1..=2 {
        let below = cell(num3, num4 + k)?;
        if below.is_some_and(|b| b.tile_type == 229) && r.position_y + r.height as f32 > ((num4 + k) * 16) as f32 {
            c.floats[count * 2] = dust_x;
            c.floats[count * 2 + 1] = (num4 * 16 + 16 * k) as f32;
            count += 1;
        }
    }
    c.ints[1] = count as i32;
    yield_at(state, 4, c)
}

// ---------------------------------------------------------------------------------------------------------------------
// FindPulley (pristine 19769) and CanMoveForwardOnRope (24437).

/// `WorldGen.IsRope(x, y)` (rangeToCheck 5).
fn is_rope(x: i32, y: i32, input: &PlayerWorldInput) -> Result<bool, i32> {
    let Some(c) = cell(x, y)? else { return Ok(false) };
    if !c.active {
        return Ok(false);
    }
    if tile_rope(c.tile_type) {
        return Ok(true);
    }
    if c.tile_type != 314 && c.tile_type != 380 {
        let (.., platform) = crate::tile_grid::projectile_tile_bits(x, y).map_err(|_| PLAYER_ERR_GRID)?;
        if !platform {
            return Ok(false);
        }
    }
    // GetRopeEnds(x, y, out top, out bottom, treatEmptyAsTheRopeEnd: false, 5).
    let in_world = |x: i32, y: i32| x >= 0 && x < input.max_tiles_x && y >= 0 && y < input.max_tiles_y;
    let mut top = -1;
    let mut bottom = -1;
    let mut i = 1;
    while i <= 5 && in_world(x, y - i) {
        let Some(t) = cell(x, y - i)? else { break };
        if !t.active {
            break;
        }
        if tile_rope(t.tile_type) {
            top = y - i;
            break;
        }
        i += 1;
    }
    let num = y - top;
    let mut j = 1 + num;
    while j <= 5 + 1 && in_world(x, top + j) {
        let Some(t) = cell(x, top + j)? else { break };
        if !t.active {
            break;
        }
        if tile_rope(t.tile_type) {
            bottom = top + j;
            break;
        }
        j += 1;
    }
    Ok(top != -1 && bottom != -1)
}

fn find_pulley(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let input = ctx.input;
    let r = &mut state.record;
    if state.facts.helper(PLAYER_HELPER_STOOL_IN_USE) || (r.control_up == 0 && r.control_down == 0) {
        return finish(state, done());
    }
    let num = (r.position_x + (r.width / 2) as f32) as i32 / 16;
    let num2 = (r.position_y - 8.0) as i32 / 16;
    if !is_rope(num, num2, input)? {
        return finish(state, done());
    }
    let mut num3 = r.position_y;
    if !active_rope(num, num2 - 1)? && !active_rope(num, num2 + 1)? {
        num3 = (num2 * 16 + 22) as f32;
    }
    let half = r.width / 2;
    let mut num4 = (num * 16 + 8 - half + 6 * r.direction) as f32;
    let num5 = num * 16 + 8 - half + 6;
    let num6 = num * 16 + 8 - half;
    let num7 = num * 16 + 8 - half + -6;
    let mut num8 = 1;
    let mut num9 = (r.position_x - num5 as f32).abs();
    if (r.position_x - num6 as f32).abs() < num9 {
        num8 = 2;
        num9 = (r.position_x - num6 as f32).abs();
    }
    if (r.position_x - num7 as f32).abs() < num9 {
        num8 = 3;
    }
    if num8 == 1 {
        num4 = num5 as f32;
        r.pulley_dir = 2;
        r.direction = 1;
    }
    if num8 == 2 {
        num4 = num6 as f32;
        r.pulley_dir = 1;
    }
    if num8 == 3 {
        num4 = num7 as f32;
        r.pulley_dir = 2;
        r.direction = -1;
    }
    let mut placed = !solid_collision(num4, r.position_y, r.width, r.height, false, input)?;
    if !placed {
        num4 = num5 as f32;
        r.pulley_dir = 2;
        r.direction = 1;
        placed = !solid_collision(num4, r.position_y, r.width, r.height, false, input)?;
        if !placed {
            num4 = num7 as f32;
            r.pulley_dir = 2;
            r.direction = -1;
            placed = !solid_collision(num4, r.position_y, r.width, r.height, false, input)?;
        }
    }
    if !placed {
        return finish(state, done());
    }
    let camera = r.who_am_i == input.my_player;
    let old_x = r.position_x;
    r.pulley = 1;
    r.position_x = num4;
    r.gfx_off_y = r.position_y - num3;
    r.step_speed = 2.5;
    r.position_y = num3;
    r.velocity_x = 0.0;
    if camera {
        let mut c = presentation(PRESENTATION_CAMERA_X);
        c.floats[0] = old_x;
        c.floats[1] = num4;
        return yield_at(state, 1, c);
    }
    finish(state, done())
}

/// `CanMoveForwardOnRope(dir, x, y)`. A null neighbour reads as an empty tile.
fn can_move_forward_on_rope(r: &PlayerRecord, dir: i32, x: i32, y: i32, input: &PlayerWorldInput) -> Result<bool, i32> {
    let num = x + dir;
    if !active_rope(num, y)? {
        return Ok(false);
    }
    let num2 = num * 16 + 8 - r.width / 2;
    let y2 = (y * 16 + 22) as f32;
    Ok(!solid_collision(num2 as f32, y2, r.width, r.height, false, input)?)
}

// ---------------------------------------------------------------------------------------------------------------------
// DoQueenSlimeHookTeleport (pristine 22922).

fn queen_slime_hook_teleport(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let args = { state.args.floats };
            let (tx, ty) = (args[0], args[1]);
            let r = &state.record;
            let (mut x, mut y) = (r.position_x, r.position_y);
            let (hw, hh) = (vector_div(r.width as f32, 2.0), vector_div(r.height as f32, 2.0));
            for _ in 0..150 {
                let (dx, dy) = normalize(tx - (x + hw), ty - (y + hh));
                let (nx, ny) = safe_normalize(dx, dy, 0.0, 0.0);
                let (vx, vy) = (nx * 12.0, ny * 12.0);
                let (cx, cy) = player_tile_collision(r, &mut state.statics, ctx.input, x, y, vx, vy, true, true)?;
                x += cx;
                y += cy;
            }
            state.scratch_f[0] = x;
            state.scratch_f[1] = y;
            let mut c = service(SERVICE_TELEPORT);
            c.floats[0] = x;
            c.floats[1] = y;
            c.ints[1] = 10;
            yield_at(state, 1, c)
        }
        (1, Some(_)) => {
            let who = state.record.who_am_i;
            yield_at(state, 2, net_send(65, 0, who as f32, state.scratch_f[0], state.scratch_f[1], 10))
        }
        (2, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{resume, run_entry};
    use crate::player::tests_grid::{grid_tiles, solid_below};

    fn host_with(record: PlayerRecord) -> PlayerHostResult {
        PlayerHostResult { record, record_changed: 1, ..PlayerHostResult::default() }
    }

    #[test]
    fn grapple_without_hook_returns_and_with_hook_flies() {
        let mut r = PlayerRecord { grappling: [-1; 20], ..PlayerRecord::default() };
        let (status, _, c) = run_entry(PLAYER_ENTRY_GRAPPLE_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // One latched hook (empty tables: projectile 0 has type 0, ai[0] 0 -> no pull, velocity kept).
        r.grappling[0] = 0;
        r.grap_count = 1;
        r.velocity_x = 3.0;
        r.control_jump = 0;
        r.wing_time_max = 50;
        r.direction = 1;
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_GRAPPLE_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_CALL, PLAYER_CALL_STOP_VANITY_ACTIONS, 1));
        let (status, s, c) = resume(&s, host_with(s.record));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(({ s.record.velocity_x }, { s.record.wing_time }, { s.record.release_jump }, { s.record.can_carpet }), (3.0, 50.0, 1, 1));
    }

    #[test]
    fn grapple_jump_off_removes_hooks_and_turns() {
        let mut r = PlayerRecord { grappling: [-1; 20], ..PlayerRecord::default() };
        r.grappling[0] = 0;
        r.grap_count = 1;
        r.velocity_x = -1.0;
        r.control_jump = 1;
        r.release_jump = 1;
        r.direction = 1;
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let (_, s, _) = run_entry(PLAYER_ENTRY_GRAPPLE_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input);
        let (status, s, c) = resume(&s, host_with(s.record));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_SERVICE, SERVICE_CHANGE_DIR, -1));
        let mut turned = s.record;
        turned.direction = -1;
        let (status, s, c) = resume(&s, host_with(turned));
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_SERVICE, SERVICE_REMOVE_ALL_HOOKS));
        // flag (|v| < 2) -> jump: velocity.Y = -jumpSpeed (statics default 0), releaseJump false.
        assert_eq!(({ s.record.release_jump }, { s.record.velocity_y }), (0, 0.0));
        let (status, _, c) = resume(&s, host_with(s.record));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn forces_rotation_points_away_from_the_hook() {
        let mut s = PlayerState::default();
        forces_rotated_hook(&mut s, std::f32::consts::PI / 2.0);
        // rotation - PI/2 = 0 -> (1, 0) -> pull (-28, 0), direction +1.
        assert_eq!((s.scratch_f[0], s.scratch[3], s.scratch[4]), (-28.0, 1, 1));
    }

    #[test]
    fn sticky_cobweb_slows_and_honey_is_found() {
        // A 20 x 20 grid with a cobweb (51) at (5, 5).
        let _g = grid_tiles(20, 20, |x, y| {
            let mut t = solid_below(y, 99);
            if (x, y) == (5, 5) {
                t.s_header = 0x20;
                t.tile_type = 51;
            }
            t
        });
        let r = PlayerRecord { position_x: 76.0, position_y: 70.0, width: 20, height: 42, velocity_x: 3.0, velocity_y: 4.0, grav_dir: 1.0, jump: 5, ..PlayerRecord::default() };
        let input = PlayerWorldInput { max_tiles_x: 20, max_tiles_y: 60, my_player: 255, ..PlayerWorldInput::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_STICKY_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!(status, 0);
        let s = if { c.kind } == PLAYER_CMD_PRESENTATION {
            assert_eq!({ c.ints }[0], PRESENTATION_COBWEB_DUST);
            let (status, s, c) = resume(&s, host_with(s.record));
            assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
            s
        } else {
            assert_eq!({ c.kind }, PLAYER_CMD_DONE);
            s
        };
        assert_eq!(({ s.record.velocity_x }, { s.record.velocity_y }, { s.record.jump }), (1.0 * 0.85, 1.0 * 0.3, 0));
        // Nothing sticky: stickyBreak resets.
        let far = PlayerRecord { position_x: 200.0, sticky_break: 4, ..r };
        let (_, s, c) = run_entry(PLAYER_ENTRY_STICKY_MOVEMENT, PlayerCommand::default(), far, PlayerFacts::default(), input);
        assert_eq!(({ c.kind }, { s.record.sticky_break }), (PLAYER_CMD_DONE, 0));
    }

    #[test]
    fn pulley_snaps_onto_a_rope_and_rope_forward_checks() {
        // A rope column (213) at x = 5, rows 2..=10.
        let _g = grid_tiles(64, 64, |x, y| {
            let mut t = solid_below(y, 99);
            if x == 5 && (2..=10).contains(&y) {
                t.s_header = 0x20;
                t.tile_type = 213;
            }
            t
        });
        let input = PlayerWorldInput { max_tiles_x: 64, max_tiles_y: 64, my_player: 255, ..PlayerWorldInput::default() };
        let r = PlayerRecord { position_x: 75.0, position_y: 100.0, width: 20, height: 42, control_up: 1, direction: 1, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_FIND_PULLEY, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // Candidates 84 / 78 / 72: 78 (centred) is closest to 75 -> pulleyDir 1.
        assert_eq!(({ s.record.pulley }, { s.record.position_x }, { s.record.pulley_dir }, { s.record.step_speed }), (1, 78.0, 1, 2.5));
        let mut args = PlayerCommand::default();
        args.ints[0] = 1;
        args.ints[1] = 4;
        args.ints[2] = 5;
        let (status, _, c) = run_entry(PLAYER_ENTRY_CAN_MOVE_FORWARD_ON_ROPE, args, r, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_DONE, 1));
        args.ints[0] = -1;
        let (_, _, c) = run_entry(PLAYER_ENTRY_CAN_MOVE_FORWARD_ON_ROPE, args, r, PlayerFacts::default(), input);
        assert_eq!({ c.ints }[0], 0);
    }

    #[test]
    fn queen_slime_teleport_moves_then_syncs() {
        let _g = grid_tiles(64, 64, |_, y| solid_below(y, 30));
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_closed_door_rules(zero.as_ptr(), 1024), 0);
        let input = PlayerWorldInput { max_tiles_x: 64, max_tiles_y: 64, ..PlayerWorldInput::default() };
        let r = PlayerRecord { position_x: 100.0, position_y: 100.0, width: 20, height: 42, grav_dir: 1.0, who_am_i: 3, ..PlayerRecord::default() };
        let mut args = PlayerCommand::default();
        args.floats[0] = 300.0;
        args.floats[1] = 121.0;
        let (status, s, c) = run_entry(PLAYER_ENTRY_QUEEN_SLIME_HOOK_TELEPORT, args, r, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_SERVICE, SERVICE_TELEPORT, 10));
        // The centre reaches the target (x 290) within 150 steps of 12 px.
        assert!(({ c.floats }[0] - 290.0).abs() < 12.5, "{}", { c.floats }[0]);
        let (status, s, c) = resume(&s, host_with(s.record));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.floats }[0]), (0, PLAYER_CMD_NET_SEND, 65, 3.0));
        let (status, _, c) = resume(&s, host_with(s.record));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }
}
