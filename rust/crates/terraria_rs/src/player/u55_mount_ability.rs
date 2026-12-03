//! ABI 42 unit 55, part 3 (plans/61 unit 46): the mount's abilities, drill and hover, **ported**. Entries `Mount.Hover`
//! (887), `UpdateDrill` (888), `UseDrill` (889), `UseAbility` (890), `AimAbility` (891), `StartAbilityCharge` (892); and
//! UpdateEffects' Scutlix / Santank targeting and `CastSuperCartLaser` (called from [`super::u55_mount_frame`]).
//!
//! Native: the control flow, the mount and player state, the geometry (`ClampToDeadZone`, the eye positions,
//! `GetMinecartMechPoint`), the `Main.rand` draws that decide a projectile, the collision of Hover, the projectile spawns
//! (SPAWN_PROJECTILE, source `mount.GetProjectileSpawnSource`), the sounds. Host (CALL 861 ops 27..38): the world queries
//! that need managed state (CanBeChasedBy, the laser's NPC immunity, the drill's smart cursor with CanKillTile /
//! CanPlayerSmashWall, the altar check), lights, the drill's dust, `Tile.SmoothSlope`, the laser's strike
//! (`Projectile.Damage`). PickTile / PickWall are entry CALLs (321 / 322), Hurt is CALL 96.
//!
//! Pristine: Mount.cs Hover 3358, TryStabilizingSmallMountPositionBetweenSlopes 3570, StartAbilityCharge 2908,
//! UpdateDrill 3048, UseDrill 3071, UseAbility 3267, ClampToDeadZone 5362, AimAbility 5401, CastSuperCartLaser 5268,
//! GetMinecartMechPoint 5302, UpdateEffects case 9 / 46 4950-5013.

use super::mount::{wrap_angle, DRILL_BEAMS, SPEC_DRILL};
use super::mount_data_table::{DRILL_TEXTURE_SIZE, SANTANK_TEXTURE_SIZE, SCUTLIX_EYE_POSITIONS, SCUTLIX_TEXTURE_SIZE};
use super::mount_record::MountRecord;
use super::*;

const PI: f32 = std::f32::consts::PI;
/// `Mount.drillPickPower`, `drillPickTime`, `amountOfBeamsAtOnce` (public statics nothing in pristine writes).
const DRILL_PICK_POWER: i32 = 210;
const DRILL_PICK_TIME: i32 = 1;
const AMOUNT_OF_BEAMS_AT_ONCE: i32 = 2;

fn m_err(_: i32) -> i32 {
    PLAYER_ERR_MOUNT
}

fn ans(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

/// CALL 861 with `op`, ints[2..4], floats[0..4].
pub(super) fn op(op: i32, a: i32, b: i32, f: [f32; 4]) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_MOUNT_FX);
    c.ints[1] = op;
    c.ints[2] = a;
    c.ints[3] = b;
    let mut fl = c.floats;
    fl[..4].copy_from_slice(&f);
    c.floats = fl;
    c
}

/// `Lighting.AddLight(i, j, r, g, b)` (op 32).
fn light(i: i32, j: i32, rgb: [f32; 3]) -> PlayerCommand {
    op(MOUNT_FX_LIGHT_TILE, i, j, [rgb[0], rgb[1], rgb[2], 0.0])
}

fn vlen(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Vector2.ToRotation()`.
fn to_rotation(x: f32, y: f32) -> f32 {
    (y as f64).atan2(x as f64) as f32
}

/// `Vector2.Normalize` (XNA: a reciprocal multiply).
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let k = 1.0f32 / ((x * x + y * y) as f64).sqrt() as f32;
    (x * k, y * k)
}

/// `Utils.SafeNormalize(v, Vector2.Zero)`.
fn safe_normalize(x: f32, y: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        return (0.0, 0.0);
    }
    normalize(x, y)
}

/// `Utils.RotatedBy(v, radians)` around the origin.
fn rotated_by(x: f32, y: f32, radians: f64) -> (f32, f32) {
    let c = radians.cos() as f32;
    let s = radians.sin() as f32;
    (0.0f32 + (x * c - y * s), 0.0f32 + (x * s + y * c))
}

/// `Utils.RotatedByRandom(v, maxRadians)`: two `NextDouble` draws.
fn rotated_by_random(rng: &mut UnifiedRandom, x: f32, y: f32, max: f64) -> (f32, f32) {
    let a = rng.next_double() * max;
    let b = rng.next_double() * max;
    rotated_by(x, y, a - b)
}

/// `MathHelper.Lerp`.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// C# `Math.Sign(float)`.
fn sign_i(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

fn center(r: &PlayerRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32 / 2.0)
}

/// `Main.screenPosition + new Vector2(Main.mouseX, Main.mouseY)`.
fn mouse(input: &PlayerWorldInput) -> (f32, f32) {
    (input.screen_position_x + input.mouse_x as f32, input.screen_position_y + input.mouse_y as f32)
}

/// `Projectile.NewProjectile(GetProjectileSpawnSource(player), x, y, vx, vy, type, damage, 0f, owner, ai0, ai1)`.
fn spawn(owner: i32, pos: (f32, f32), vel: (f32, f32), t: i32, damage: i32, ai: (f32, f32)) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
    let mut f = c.floats;
    f[0] = pos.0;
    f[1] = pos.1;
    f[2] = vel.0;
    f[3] = vel.1;
    f[4] = 0.0;
    f[5] = ai.0;
    f[6] = ai.1;
    c.floats = f;
    c.ints[0] = t;
    c.ints[1] = damage;
    c.ints[2] = owner;
    c.ints[3] = PROJ_SOURCE_MOUNT;
    c
}

/// `SoundEngine.PlaySound(SoundID.ItemN.SoundId (2), x, y, ItemN.Style, volume)`.
fn item_sound(style: i32, pos: (f32, f32), volume: f32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = 2;
    c.ints[1] = pos.0 as i32;
    c.ints[2] = pos.1 as i32;
    c.ints[3] = style;
    let mut f = c.floats;
    f[0] = volume;
    f[1] = 0.0;
    c.floats = f;
    c
}

// ---- the drill's beams (flattened DrillMountData.beams) -------------------------------------------------------------

/// Beam `k`: (curTileTarget.X, curTileTarget.Y, cooldown, lastPurpose).
fn beam(m: &MountRecord, k: usize) -> [i32; 4] {
    let first = std::mem::offset_of!(MountRecord, drill_beam0_cur_tile_target_x);
    let base = m as *const MountRecord as *const u8;
    // SAFETY: four consecutive i32 fields per beam inside the packed record, read unaligned.
    std::array::from_fn(|f| unsafe { std::ptr::read_unaligned(base.add(first + k * 16 + f * 4) as *const i32) })
}

fn set_beam(m: &mut MountRecord, k: usize, v: [i32; 4]) {
    let first = std::mem::offset_of!(MountRecord, drill_beam0_cur_tile_target_x);
    let base = m as *mut MountRecord as *mut u8;
    for (f, x) in v.iter().enumerate() {
        // SAFETY: as in `beam`.
        unsafe { std::ptr::write_unaligned(base.add(first + k * 16 + f * 4) as *mut i32, *x) };
    }
}

fn drill(m: &MountRecord) -> Result<(), i32> {
    if m.spec_kind != SPEC_DRILL {
        return Err(PLAYER_ERR_MOUNT);
    }
    Ok(())
}

// ---- UpdateDrill (888) ------------------------------------------------------------------------------------------------

pub fn update_drill(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let mut m = state.statics.mount;
    drill(&m)?;
    for k in 0..DRILL_BEAMS {
        let mut b = beam(&m, k);
        if b[2] > 1 {
            b[2] -= 1;
        } else if b[2] == 1 {
            b[2] = 0;
            b[0] = -1;
            b[1] = -1;
        }
        set_beam(&mut m, k, b);
    }
    m.drill_diode_rotation = m.drill_diode_rotation * 0.85 + 0.15 * m.drill_diode_rotation_target;
    if m.drill_beam_cooldown > 0 {
        m.drill_beam_cooldown -= 1;
    }
    state.statics.mount = m;
    finish(state, done())
}

// ---- UseDrill (889) -------------------------------------------------------------------------------------------------

// locals: [0] i, [1] j, [2] / [3] the target, [4] the purpose (0 blocks, 1 walls), [5] flag2.
const U_LOOP_I: u16 = 10;
const U_LOOP_J: u16 = 11;
const U_POINT: u16 = 12;
const U_ALTAR: u16 = 13;
const U_PICK: u16 = 14;
const U_DUST: u16 = 16;
const U_SLOPE: u16 = 17;
const U_BEAM_DONE: u16 = 18;
const U_WALLS: u16 = 20;

pub fn use_drill(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let owner = state.record.who_am_i == state.input.my_player;
    let mut host = host;
    loop {
        match state.phase {
            0 => {
                let m = state.statics.mount;
                if m.type_ != 8 || m.ability_active == 0 {
                    return finish(state, done());
                }
                drill(&m)?;
                if state.record.control_use_item != 0 {
                    state.locals[4] = 0;
                    state.locals[0] = 0;
                    state.phase = U_LOOP_I;
                } else {
                    state.phase = U_WALLS;
                }
            }
            U_LOOP_I => {
                if state.locals[0] >= AMOUNT_OF_BEAMS_AT_ONCE || state.statics.mount.drill_beam_cooldown != 0 {
                    state.phase = if state.locals[4] == 0 { U_WALLS } else { return finish(state, done()) };
                    continue;
                }
                state.locals[1] = 0;
                state.phase = U_LOOP_J;
            }
            U_LOOP_J => {
                let j = state.locals[1];
                if j >= DRILL_BEAMS as i32 {
                    state.locals[0] += 1;
                    state.phase = U_LOOP_I;
                    continue;
                }
                if beam(&state.statics.mount, j as usize)[2] != 0 {
                    state.locals[1] += 1;
                    continue;
                }
                let q = if state.locals[4] == 0 { MOUNT_FX_DRILL_TARGET_BLOCKS } else { MOUNT_FX_DRILL_TARGET_WALLS };
                return yield_at(state, U_POINT, op(q, 0, 0, [0.0; 4]));
            }
            U_POINT => {
                let h = ans(host.take())?;
                let (px, py) = (h.ints[0], h.ints[1]);
                if (px, py) == (-1, -1) {
                    state.locals[1] += 1;
                    state.phase = U_LOOP_J;
                    continue;
                }
                state.locals[2] = px;
                state.locals[3] = py;
                let mut m = state.statics.mount;
                let k = state.locals[1] as usize;
                let b = beam(&m, k);
                set_beam(&mut m, k, [px, py, b[2], b[3]]);
                state.statics.mount = m;
                state.phase = U_DUST;
                if owner {
                    if state.locals[4] == 0 {
                        return yield_at(state, U_ALTAR, op(MOUNT_FX_DRILL_ALTAR, px, py, [0.0; 4]));
                    }
                    if state.record.no_building == 0 {
                        let c = OutWriter::call_entry(PLAYER_ENTRY_PICK_WALL).int(px).int(py).int(DRILL_PICK_POWER).build()?;
                        return yield_at(state, U_DUST, c);
                    }
                }
            }
            U_ALTAR => {
                // A demon altar outside hard mode hurts instead of mining: Hurt(ByOther(4), statLife / 2, -direction).
                let altar = ans(host.take())?.int_value != 0;
                state.locals[5] = !altar as i32;
                state.phase = U_PICK;
                if altar {
                    let r = &state.record;
                    let mut c = call(PLAYER_CALL_HURT_BY_OTHER);
                    c.ints[1] = 4;
                    c.ints[2] = r.stat_life / 2;
                    c.ints[3] = -r.direction;
                    c.ints[4] = 0;
                    c.ints[5] = 0;
                    c.ints[6] = 0;
                    c.ints[7] = -1;
                    return yield_at(state, U_PICK, c);
                }
            }
            U_PICK => {
                host = None;
                state.phase = U_DUST;
                if state.locals[5] != 0 && state.record.no_building == 0 {
                    let c = OutWriter::call_entry(PLAYER_ENTRY_PICK_TILE).int(state.locals[2]).int(state.locals[3]).int(DRILL_PICK_POWER).int(-1).build()?;
                    return yield_at(state, U_DUST, c);
                }
            }
            U_DUST => {
                return yield_at(state, U_SLOPE, op(MOUNT_FX_DRILL_DUST, state.locals[2], state.locals[3], [0.0; 4]));
            }
            U_SLOPE => {
                host = None;
                state.phase = U_BEAM_DONE;
                if owner && state.locals[4] == 0 {
                    return yield_at(state, U_BEAM_DONE, op(MOUNT_FX_DRILL_SMOOTH_SLOPE, state.locals[2], state.locals[3], [0.0; 4]));
                }
            }
            U_BEAM_DONE => {
                host = None;
                let mut m = state.statics.mount;
                let k = state.locals[1] as usize;
                let b = beam(&m, k);
                set_beam(&mut m, k, [b[0], b[1], DRILL_PICK_TIME, state.locals[4]]);
                state.statics.mount = m;
                state.locals[0] += 1;
                state.phase = U_LOOP_I;
            }
            U_WALLS => {
                if state.record.control_use_tile == 0 {
                    return finish(state, done());
                }
                state.locals[4] = 1;
                state.locals[0] = 0;
                state.phase = U_LOOP_I;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---- ClampToDeadZone, AimAbility (891), UseAbility (890), StartAbilityCharge (892) ------------------------------------

/// `ClampToDeadZone(mountedPlayer, position)`.
fn clamp_to_dead_zone(m: &MountRecord, r: &PlayerRecord, pos: (f32, f32)) -> (f32, f32) {
    let size = match m.type_ {
        9 => SCUTLIX_TEXTURE_SIZE,
        46 => SANTANK_TEXTURE_SIZE,
        8 => DRILL_TEXTURE_SIZE,
        _ => return pos,
    };
    let (num, num2) = (size[1] as i32, size[0] as i32);
    let c = center(r);
    let (mut x, mut y) = (pos.0 - c.0, pos.1 - c.1);
    if x > -num2 as f32 && x < num2 as f32 && y > -num as f32 && y < num as f32 {
        let num3 = num2 as f32 / x.abs();
        let num4 = num as f32 / y.abs();
        let k = if num3 > num4 { num4 } else { num3 };
        x *= k;
        y *= k;
    }
    (x + c.0, y + c.1)
}

/// `MathHelper.ToDegrees`.
fn to_degrees(radians: f32) -> f32 {
    (radians as f64 * 57.295779513082320876798154814105) as f32
}

/// The eye `k` of the Scutlix for `_frameExtra` (UseAbility / AimAbility).
fn scutlix_eye(m: &MountRecord, k: i32) -> Result<(f32, f32), i32> {
    let idx = (m.frame_extra - 6) * 2 + k;
    SCUTLIX_EYE_POSITIONS.get(usize::try_from(idx).map_err(|_| PLAYER_ERR_MOUNT)?).map(|v| (v[0], v[1])).ok_or(PLAYER_ERR_MOUNT)
}

// AimAbility: phase 0 computes and keeps the lights to send in locals (count in [0], tile x / y in [1..5], the charge in
// locals_f[0], the colour kind in [5]); DONE carries the bool.
pub fn aim_ability(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    if state.phase == 0 {
        let mouse = (state.args.floats[0], state.args.floats[1]);
        let mut m = state.statics.mount;
        m.aiming = 1;
        let mut result = false;
        state.locals[0] = 0;
        match m.type_ {
            9 | 46 => {
                let frame_extra = m.frame_extra;
                let r = &mut state.record;
                let direction = r.direction;
                let cl = clamp_to_dead_zone(&m, r, mouse);
                let c = center(r);
                let mut num3 = to_degrees(to_rotation(cl.0 - c.0, cl.1 - c.1));
                if num3 > 90.0 {
                    r.direction = -1;
                    num3 = 180.0 - num3;
                } else if num3 < -90.0 {
                    r.direction = -1;
                    num3 = -180.0 - num3;
                } else {
                    r.direction = 1;
                }
                m.flip_draw = ((r.direction > 0 && r.velocity_x < 0.0) || (r.direction < 0 && r.velocity_x > 0.0)) as u8;
                if m.type_ == 9 {
                    if num3 >= 0.0 {
                        if (num3 as f64) < 22.5 {
                            m.frame_extra = 8;
                        } else if (num3 as f64) < 67.5 {
                            m.frame_extra = 9;
                        } else if (num3 as f64) < 112.5 {
                            m.frame_extra = 10;
                        }
                    } else if (num3 as f64) > -22.5 {
                        m.frame_extra = 8;
                    } else if (num3 as f64) > -67.5 {
                        m.frame_extra = 7;
                    } else if (num3 as f64) > -112.5 {
                        m.frame_extra = 6;
                    }
                }
                let row = m.row().map_err(m_err)?;
                let charge = m.ability_charge as f32 / row.ability_charge_max as f32;
                if charge > 0.0 {
                    let bx = r.position_x + (r.width / 2) as f32;
                    let by = r.position_y + r.height as f32;
                    for k in 0..2 {
                        let (lx, ly) = if m.type_ == 9 {
                            let e = scutlix_eye(&m, k)?;
                            let y = by + e.1;
                            let x = if r.direction == -1 { bx - e.0 - row.x_offset as f32 } else { bx + e.0 + row.x_offset as f32 };
                            (x, y)
                        } else {
                            (bx + (r.width * r.direction) as f32, by - 12.0)
                        };
                        state.locals[1 + 2 * k as usize] = (lx / 16.0) as i32;
                        state.locals[2 + 2 * k as usize] = (ly / 16.0) as i32;
                    }
                    state.locals[0] = 2;
                    state.locals_f[0] = charge;
                    state.locals[5] = m.type_;
                }
                result = if m.frame_extra == frame_extra { r.direction != direction } else { true };
            }
            8 => {
                drill(&m)?;
                let r = &state.record;
                let cl = clamp_to_dead_zone(&m, r, mouse);
                let c = center(r);
                let mut num = to_rotation(cl.0 - c.0, cl.1 - c.1);
                if num < 0.0 {
                    num += PI * 2.0;
                }
                m.drill_diode_rotation_target = num;
                let mut num2 = m.drill_diode_rotation % (PI * 2.0);
                if num2 < 0.0 {
                    num2 += PI * 2.0;
                }
                if num2 < num {
                    if num - num2 > PI {
                        num2 += PI * 2.0;
                    }
                } else if num2 - num > PI {
                    num2 -= PI * 2.0;
                }
                m.drill_diode_rotation = num2;
                m.drill_crosshair_position_x = mouse.0;
                m.drill_crosshair_position_y = mouse.1;
                result = true;
            }
            _ => {}
        }
        state.statics.mount = m;
        state.locals[6] = result as i32;
        state.locals[7] = 0;
        state.phase = 1;
    }
    // Phase 1: the lights, one per yield.
    let k = state.locals[7];
    if k < state.locals[0] {
        state.locals[7] += 1;
        let charge = state.locals_f[0];
        let rgb = if state.locals[5] == 9 { [1.0 * charge, 0.0, 0.0] } else { [0.7, 0.4, 0.4] };
        let c = light(state.locals[1 + 2 * k as usize], state.locals[2 + 2 * k as usize], rgb);
        return yield_at(state, 1, c);
    }
    finish(state, done_with(state.locals[6], 0.0))
}

// UseAbility: phase 0 makes every decision and draw and plans the commands (projectiles and sounds, pristine order);
// they go out one per yield ([`send_plan`]).
pub fn use_ability(state: &mut PlayerState, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if state.phase == 0 {
        // A registered hook replaces the type's case (platform step 0b).
        if let Some(h) = super::mount::mount_hooks(state.statics.mount.type_).and_then(|h| h.use_ability) {
            let plan = h(state, rng)?;
            return send_plan(state, plan);
        }
        let mut mouse = (state.args.floats[0], state.args.floats[1]);
        let toggle_on = state.args.ints[0] != 0;
        let mut m = state.statics.mount;
        let owner = state.input.my_player == state.record.who_am_i;
        let my = state.input.my_player;
        let r = &state.record;
        let mut plan: Vec<PlayerCommand> = vec![];
        match m.type_ {
            9 => {
                if owner {
                    let row = m.row().map_err(m_err)?;
                    mouse = clamp_to_dead_zone(&m, r, mouse);
                    let bx = r.position_x + (r.width / 2) as f32;
                    let by = r.position_y + r.height as f32;
                    for k in 0..2 {
                        let e = scutlix_eye(&m, k)?;
                        let y = by + e.1 + row.y_offset as f32;
                        let x = if r.direction == -1 { bx - e.0 - row.x_offset as f32 } else { bx + e.0 + row.x_offset as f32 };
                        let (nx, ny) = normalize(mouse.0 - x, mouse.1 - y);
                        let (vx, vy) = (nx * 14.0, ny * 14.0);
                        plan.push(spawn(my, (x + vx, y + vy), (vx, vy), 606, 150, (0.0, 0.0)));
                    }
                }
            }
            46 => {
                if owner {
                    if m.ability_cooldown <= 10 {
                        let c = center(r);
                        let p = (c.0 + (r.width * -r.direction) as f32, c.1 + 26.0);
                        let v = rotated_by_random(rng, 0.0, -4.0, 0.10000000149011612);
                        plan.push(spawn(my, p, v, 930, 120, (0.0, 0.0)));
                        plan.push(item_sound(89, p, 0.2));
                    }
                    mouse = clamp_to_dead_zone(&m, r, mouse);
                    let bx = r.position_x + (r.width / 2) as f32;
                    let by = r.position_y + r.height as f32;
                    let p = (bx + (r.width * r.direction) as f32, by - 12.0);
                    let (nx, ny) = safe_normalize(mouse.0 - p.0, mouse.1 - p.1);
                    let v = rotated_by_random(rng, nx * 12.0, ny * 12.0, 0.20000000298023224);
                    plan.push(spawn(my, p, v, 14, 100, (0.0, 0.0)));
                    plan.push(item_sound(11, p, 0.2));
                }
            }
            8 => {
                if owner {
                    if !toggle_on {
                        m.ability_active = 0;
                    } else if m.ability_active == 0 {
                        let (mx, my_) = mouse_of(&state.input);
                        plan.push(spawn(r.who_am_i, (mx, my_), (0.0, 0.0), 453, 0, (mx - r.position_x, my_ - r.position_y)));
                        m.ability_active = 1;
                    }
                } else {
                    m.ability_active = toggle_on as u8;
                }
            }
            _ => {}
        }
        state.statics.mount = m;
        return send_plan(state, plan);
    }
    resume_plan(state)
}

fn mouse_of(input: &PlayerWorldInput) -> (f32, f32) {
    mouse(input)
}

/// StartAbilityCharge (892).
pub fn start_ability_charge(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    if state.phase == 0 {
        let mut m = state.statics.mount;
        let r = &state.record;
        let mut plan = vec![];
        if m.type_ == 9 {
            if state.input.my_player == r.who_am_i {
                let (mx, my) = mouse(&state.input);
                plan.push(spawn(r.who_am_i, (mx, my), (0.0, 0.0), 441, 0, (mx - r.position_x, my - r.position_y)));
            }
            m.ability_charging = 1;
        }
        state.statics.mount = m;
        return send_plan(state, plan);
    }
    resume_plan(state)
}

/// Send a planned list of commands (projectiles and sounds, pristine order) one per yield. The plan is stored in the
/// state: [`save_command`].
fn send_plan(state: &mut PlayerState, plan: Vec<PlayerCommand>) -> Result<PlayerCommand, i32> {
    if plan.len() > PLAN_SLOTS {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    state.locals[30] = plan.len() as i32;
    state.locals[31] = 0;
    for (k, c) in plan.iter().enumerate() {
        save_command(state, k, c);
    }
    resume_plan(state)
}

const PLAN_SLOTS: usize = 4;

/// Command `k` of a plan (at most [`PLAN_SLOTS`]): its kind and ints[0..5] in locals[6 + 6k ..]; its floats[0..7] in
/// `extra` (as bits) for commands 0 and 1 and in `locals_f` for 2 and 3. locals[30] / [31] are the length and the next.
fn save_command(state: &mut PlayerState, k: usize, c: &PlayerCommand) {
    let base = 6 + 6 * k;
    state.locals[base] = c.kind as i32;
    let ints = c.ints;
    let mut l = state.locals;
    l[base + 1..base + 6].copy_from_slice(&ints[0..5]);
    state.locals = l;
    let floats = c.floats;
    let fbase = 8 * k;
    for f in 0..7 {
        if fbase + f < 16 {
            state.extra[fbase + f] = floats[f].to_bits() as i32;
        } else {
            state.locals_f[fbase + f - 16] = floats[f];
        }
    }
}

fn load_command(state: &PlayerState, k: usize) -> PlayerCommand {
    let base = 6 + 6 * k;
    let mut c = PlayerCommand::new(state.locals[base] as u16);
    let mut ints = c.ints;
    let l = state.locals;
    ints[0..5].copy_from_slice(&l[base + 1..base + 6]);
    c.ints = ints;
    let mut floats = c.floats;
    let fbase = 8 * k;
    for f in 0..7 {
        floats[f] = if fbase + f < 16 { f32::from_bits(state.extra[fbase + f] as u32) } else { state.locals_f[fbase + f - 16] };
    }
    c.floats = floats;
    c
}

fn resume_plan(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let k = state.locals[31];
    if k < state.locals[30] {
        state.locals[31] += 1;
        let c = load_command(state, k as usize);
        return yield_at(state, 1, c);
    }
    finish(state, done())
}

// ---- Hover (887) ----------------------------------------------------------------------------------------------------

/// `DoesHoverIgnoresFatigue()`.
fn hover_ignores_fatigue(t: i32) -> bool {
    matches!(t, 7 | 8 | 12 | 23 | 44 | 49 | 56 | 61)
}

/// `Collision.TileCollision(position, velocity, width, height, false, false, gravDir).Y` (writes the Collision statics).
fn tile_collision_y(state: &mut PlayerState, px: f32, py: f32, vx: f32, vy: f32) -> Result<f32, i32> {
    let r = &state.record;
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    let (_, y, up, down) = crate::tile_grid::tile_collision(g, 0, px, py, vx, vy, r.width, r.height, false, false, r.grav_dir as i32, false, false, false, state.input.max_tiles_x, state.input.max_tiles_y)
        .map_err(|_| PLAYER_ERR_GRID)?;
    state.statics.set_tile_collision(up, down);
    Ok(y)
}

// Phases: 0 asks the wind for the Fishron special (type 12 while it rains, only when the rest of MountFishronSpecial is
// false); 1 the body; 2 after the light of mount 7 (DONE true).
pub fn hover(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let m = state.statics.mount;
            let r = &state.record;
            let flag2 = frame_hovers(&m);
            state.locals[0] = 0;
            if flag2 && m.type_ == 12 && fishron_base(r) && state.input.has(PLAYER_WORLD_RAINING) {
                return yield_at(state, 1, op(MOUNT_FX_EFFECT_WIND, 0, 0, [0.0; 4]));
            }
            hover_body(state, false)
        }
        1 => {
            let wind = ans(host)?.int_value != 0;
            hover_body(state, wind)
        }
        2 => finish(state, done_with(1, 0.0)),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn frame_hovers(m: &MountRecord) -> bool {
    let fs = m.frame_state;
    match m.type_ {
        49 => fs == 4,
        56 => fs == 2 || fs == 3,
        61 => fs == 2 || fs == 3 || fs == 4,
        _ => fs == 2 || fs == 4,
    }
}

/// MountFishronSpecial's first condition (the part that does not read the wind): when it is true the special is the wind.
fn fishron_base(r: &PlayerRecord) -> bool {
    r.stat_life >= r.stat_life_max2 / 2 && (r.wet == 0 || r.lava_wet != 0 || r.honey_wet != 0) && r.dripping == 0 && !(r.mount_fishron_special_counter > 0.0)
}

fn hover_body(state: &mut PlayerState, wind: bool) -> Result<PlayerCommand, i32> {
    let mut m = state.statics.mount;
    let row = m.row().map_err(m_err)?;
    let flag = hover_ignores_fatigue(m.type_);
    let default_gravity = state.statics.default_gravity;
    if frame_hovers(&m) {
        let r = &state.record;
        let mut flag3 = true;
        let mut num = 1.0f32;
        let mut num2 = r.gravity / default_gravity;
        if r.slow_fall != 0 {
            num2 /= 3.0;
        }
        if num2 < 0.25 {
            num2 = 0.25;
        }
        if !flag {
            if m.fly_time > 0 {
                m.fly_time -= 1;
            } else if m.fatigue < m.fatigue_max {
                m.fatigue += num2;
            } else {
                flag3 = false;
            }
        }
        let special = !fishron_base(r) || wind;
        if m.type_ == 12 && !special {
            num = 0.5;
        }
        let mut num3 = m.fatigue / m.fatigue_max;
        if flag {
            num3 = 0.0;
        }
        let flag4 = m.type_ != 48;
        let mut num4 = 4.0 * num3;
        let mut num5 = 4.0 * num3;
        let mut flag5 = false;
        if m.type_ == 48 {
            num4 = 0.0;
            num5 = 0.0;
            if !flag3 {
                flag5 = true;
            }
            if r.control_down != 0 {
                num5 = 8.0;
            }
        }
        if num4 == 0.0 {
            num4 = -0.001;
        }
        if num5 == 0.0 {
            num5 = -0.001;
        }
        let mut num6 = r.velocity_y;
        if (flag4 && (r.control_up != 0 || r.control_jump != 0)) & flag3 {
            num4 = -2.0 - 6.0 * (1.0 - num3);
            if m.type_ == 48 {
                num4 /= 3.0;
            }
            if m.type_ == 56 || m.type_ == 61 {
                num4 = 0.0 - row.dash_speed;
            }
            num6 -= row.acceleration * num;
        } else if r.control_down != 0 {
            num5 = 8.0;
            if m.type_ == 56 || m.type_ == 61 {
                num5 = row.dash_speed;
            }
            num6 += row.acceleration * num;
        } else if flag5 {
            let num7 = r.gravity * r.grav_dir;
            num6 += num7;
            num5 = 4.0;
        }
        if num6 < num4 {
            num6 = if !(num4 - num6 < row.acceleration) { num6 + row.acceleration * num } else { num4 };
        } else if num6 > num5 {
            num6 = if !(num6 - num5 < row.acceleration) { num6 - row.acceleration * num } else { num5 };
        }
        if m.type_ == 56 || m.type_ == 61 {
            if num4 != -0.001 {
                num6 = num6.max(num4);
            }
            if num5 != -0.001 {
                num6 = num6.min(num5);
            }
        }
        state.record.velocity_y = num6;
        if num4 == -0.001 && num5 == -0.001 && num6 == -0.001 {
            state.record.position_y -= -0.001;
            // TryStabilizingSmallMountPositionBetweenSlopes.
            if state.record.height < 42 {
                let r = &state.record;
                let (v, stair, stair_fall, sloping, up, down) = crate::tile_grid::npc_slope_collision(r.position_x, r.position_y, r.velocity_x, r.velocity_y, r.width, r.height, 1.0, false, state.input.max_tiles_x, state.input.max_tiles_y)
                    .map_err(|_| PLAYER_ERR_GRID)?;
                state.statics.set_slope_collision(stair, stair_fall, sloping, up, down);
                state.record.position_x = v[0];
                state.record.position_y = v[1];
            }
        }
        state.record.fall_start = (state.record.position_y / 16.0) as i32;
    } else if !flag {
        let r = &mut state.record;
        r.velocity_y += r.gravity * r.grav_dir;
    } else if state.record.velocity_y == 0.0 {
        let (px, py, g) = (state.record.position_x, state.record.position_y, state.record.grav_dir);
        let y = tile_collision_y(state, px, py, 0.0, g * 1.0)?;
        if y != 0.0 || state.record.control_down != 0 {
            state.record.velocity_y = 0.001;
        }
    } else if state.record.velocity_y == -0.001 {
        state.record.velocity_y -= -0.001;
    }
    let r = &mut state.record;
    let mut out = None;
    if m.type_ == 7 {
        let mut num8 = r.velocity_x / row.dash_speed;
        if (num8 as f64) > 0.95 {
            num8 = 0.95;
        }
        if (num8 as f64) < -0.95 {
            num8 = -0.95;
        }
        let full = PI / 4.0 * num8 / 2.0;
        let num9 = (2.0 - m.frame as f32 / 2.0).abs() / 2.0;
        let i = (r.position_x + (r.width / 2) as f32) as i32 / 16;
        let j = (r.position_y + (r.height / 2) as f32) as i32 / 16;
        out = Some(light(i, j, [0.4, 0.2 * num9, 0.0]));
        r.full_rotation = full;
    } else if m.type_ == 8 {
        let mut num10 = r.velocity_x / row.dash_speed;
        if (num10 as f64) > 0.95 {
            num10 = 0.95;
        }
        if (num10 as f64) < -0.95 {
            num10 = -0.95;
        }
        r.full_rotation = PI / 4.0 * num10 / 2.0;
        drill(&m)?;
        let mut outer = m.drill_outer_ring_rotation;
        outer += r.velocity_x / 80.0;
        if outer > PI {
            outer -= PI * 2.0;
        } else if outer < -PI {
            outer += PI * 2.0;
        }
        m.drill_outer_ring_rotation = outer;
    } else if m.type_ == 23 {
        let value = clamp_f((0.0 - r.velocity_y) / row.dash_speed, -1.0, 1.0);
        let value2 = clamp_f(r.velocity_x / row.dash_speed, -1.0, 1.0);
        let num11 = -PI / 16.0 * value * r.direction as f32;
        let num12 = PI / 16.0 * value2;
        r.full_rotation = num11 + num12;
        r.full_rotation_origin_x = (r.width / 2) as f32;
        r.full_rotation_origin_y = r.height as f32;
    }
    state.statics.mount = m;
    state.facts.mount_fly_time = m.fly_time;
    if let Some(c) = out {
        return yield_at(state, 2, c);
    }
    finish(state, done_with(1, 0.0))
}

fn clamp_f(v: f32, min: f32, max: f32) -> f32 {
    let v = if v > max { max } else { v };
    if v < min {
        min
    } else {
        v
    }
}

// ---- UpdateEffects: the Scutlix / Santank targeting and the super cart laser ----------------------------------------

fn bit(mask: &[i32; 8], k: i32) -> bool {
    (mask[(k / 32) as usize] as u32) >> (k % 32) & 1 != 0
}

/// `Collision.CanHitLine(a, w1, h1, b, w2, h2)`.
fn can_hit_line(input: &PlayerWorldInput, a: (f32, f32), w1: i32, h1: i32, b: (f32, f32), w2: i32, h2: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit_line(a.0, a.1, w1, h1, b.0, b.1, w2, h2, input.max_tiles_x, input.max_tiles_y).map_err(|_| PLAYER_ERR_GRID)
}

/// UpdateEffects case 9 / 46 after the chase mask (`mask`): picks the target; returns the commands in order (AimAbility,
/// UseAbility through the wrappers, as ops 28 / 29) and applies the mount changes between them at the right time by
/// planning: `aim` then (owner) StopAbilityCharge and `use`, or `aim` then `_abilityCharging = true`.
pub fn scutlix_target(state: &mut PlayerState, ctx: &PlayerContext, mask: &[i32; 8]) -> Result<Option<(f32, f32)>, i32> {
    let r = &state.record;
    let c = center(r);
    let mut vector = c;
    let mut flag2 = false;
    let mut num2 = 1500.0f32;
    let num3 = 850.0f32;
    for i in 0..NPC_SLOTS as i32 {
        if !bit(mask, i) {
            continue;
        }
        let n = ctx.npc(i).ok_or(PLAYER_ERR_TABLE)?;
        let nc = n.center();
        let v = (nc.0 - c.0, nc.1 - c.1);
        let num4 = vlen(v.0, v.1);
        let d = vlen(vector.0 - c.0, vector.1 - c.1);
        if num4 < num3 && ((d > num4 && num4 < num2) || !flag2) {
            let num5 = to_rotation(v.0, v.1).abs();
            let flag3 = !((r.direction == 1 && (num5 as f64) > 1.047197594907988) || (r.direction == -1 && (num5 as f64) < 2.0943951461045853));
            if can_hit_line(&state.input, c, 0, 0, (n.position_x, n.position_y), n.width, n.height)? & flag3 {
                num2 = num4;
                vector = nc;
                flag2 = true;
            }
        }
    }
    Ok(if flag2 { Some(vector) } else { None })
}

/// `GetMinecartMechPoint(mountedPlayer, offX, offY)`.
pub fn minecart_mech_point(r: &PlayerRecord, off_x: i32, off_y: i32) -> (f32, f32) {
    let mut num = sign_i(r.velocity_x);
    if num == 0 {
        num = r.direction;
    }
    let mut num2 = off_x as f32;
    let num3 = off_x.signum();
    if r.direction != num {
        num2 -= num3 as f32;
    }
    if num == -1 {
        num2 -= num3 as f32;
    }
    let fr = r.full_rotation;
    let v = rotated_by(num2 * num as f32, off_y as f32, fr as f64);
    let q = PI / 4.0;
    let mut v2 = rotated_by(lerp(0.0, -8.0, fr / q), lerp(0.0, 2.0, (fr / q).abs()), fr as f64);
    if num == sign_i(fr) {
        let k = lerp(1.0, 0.6, (fr / q).abs());
        v2 = (v2.0 * k, v2.1 * k);
    }
    let bottom = (r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32);
    (bottom.0 + v.0 + v2.0, bottom.1 + v.1 + v2.1)
}

/// One step of CastSuperCartLaser's NPC loop from NPC `start`: the next NPC in `mask` (active, not immune to the player,
/// damageable, chaseable) that passes the distance, line and angle tests; returns it with the new mech point and the
/// direction `v` (two `NextDouble` draws), or None at the end. `point` is the current mech point.
pub fn laser_next(state: &PlayerState, ctx: &PlayerContext, mask: &[i32; 8], start: i32, point: (f32, f32), rng: &mut UnifiedRandom) -> Result<Option<(i32, (f32, f32), (f32, f32))>, i32> {
    let r = &state.record;
    let mut num = sign_i(r.velocity_x);
    if num == 0 {
        num = r.direction;
    }
    for i in start..NPC_SLOTS as i32 {
        if !bit(mask, i) {
            continue;
        }
        let n = ctx.npc(i).ok_or(PLAYER_ERR_TABLE)?;
        let nc = n.center();
        if !(vlen(nc.0 - point.0, nc.1 - point.1) < 300.0) {
            continue;
        }
        if !can_hit_line(&state.input, (n.position_x, n.position_y), n.width, n.height, point, 0, 0)? {
            continue;
        }
        let ang = wrap_angle(to_rotation(nc.0 - point.0, nc.1 - point.1));
        let dir = wrap_angle(if r.full_rotation + num as f32 == -1.0 { PI } else { 0.0 });
        if !(wrap_angle(ang - dir).abs() < PI / 4.0) {
            continue;
        }
        let p2 = minecart_mech_point(r, -20, -39);
        let rx = (1.0f32 - 0.0) * rng.next_double() as f32 + 0.0;
        let ry = (1.0f32 - 0.0) * rng.next_double() as f32 + 0.0;
        let v = (n.position_x + n.width as f32 * rx - p2.0, n.position_y + n.height as f32 * ry - p2.1);
        return Ok(Some((i, p2, v)));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drill_mount() -> MountRecord {
        let mut m = MountRecord::default();
        m.active = 1;
        m.type_ = 8;
        m.data_type = 8;
        m.set_specific(SPEC_DRILL);
        m
    }

    #[test]
    fn update_drill_cools_the_beams_and_eases_the_diode() {
        let mut state = PlayerState::default();
        let mut m = drill_mount();
        set_beam(&mut m, 0, [5, 6, 2, 0]);
        set_beam(&mut m, 1, [7, 8, 1, 1]);
        m.drill_diode_rotation_target = 1.0;
        m.drill_beam_cooldown = 3;
        state.statics.mount = m;
        update_drill(&mut state).unwrap();
        let m = state.statics.mount;
        assert_eq!((beam(&m, 0), beam(&m, 1), { m.drill_beam_cooldown }), ([5, 6, 1, 0], [-1, -1, 0, 1], 2));
        assert_eq!({ m.drill_diode_rotation }, 0.15);
    }

    #[test]
    fn dead_zone_pushes_a_close_aim_to_the_texture_edge_and_the_mech_point_mirrors() {
        let m = drill_mount();
        let r = PlayerRecord { position_x: 100.0, position_y: 100.0, width: 20, height: 42, direction: 1, ..PlayerRecord::default() };
        // Centre (110, 121); 10 right is inside the 80 x 80 dead zone: scaled out to x = 80 from the centre.
        assert_eq!(clamp_to_dead_zone(&m, &r, (120.0, 121.0)), (190.0, 121.0));
        assert_eq!(clamp_to_dead_zone(&m, &r, (300.0, 121.0)), (300.0, 121.0));
        let p = minecart_mech_point(&r, 20, -19);
        let l = minecart_mech_point(&PlayerRecord { direction: -1, ..r }, 20, -19);
        assert_eq!((p, l), ((130.0, 123.0), (91.0, 123.0)));
    }
}
