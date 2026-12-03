//! ABI 42 unit 55, part 2 (plans/61 unit 45): `Mount.UpdateFrame` (885) and `Mount.UpdateEffects` (886), **ported**. The
//! frame and effect state is native (the mount record, the player record, the idle `Main.rand` draws); every dust, light,
//! particle and sound block is one op of CALL [`PLAYER_CALL_MOUNT_FX`], at its pristine place, and the host runs the
//! pristine block there (its own `Main.rand` draws included, so the stream keeps pristine's order). The Scutlix /
//! Santank targeting with its abilities and the super cart laser are ops too until unit 46 ports the abilities.
//!
//! Pristine: Mount.cs UpdateFrame 3611-4554, UpdateFrame_Velociraptor 4556, UpdateFrame_GolfCart 4622, UpdateEffects
//! 4856-5265, RunSpeed 453, DashSpeed 490.
//!
//! Args: UpdateFrame ints[0] state, floats[0..2] velocity. Locals: locals[0] `state` as the method changes it.

use super::mount::{is_cart_type, wing_always_animated, IDLE_FRAMES_RAT, SPEC_BOOL};
use super::*;

fn ans(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

fn m_err(_: i32) -> i32 {
    PLAYER_ERR_MOUNT
}

fn rng_err(_: ()) -> i32 {
    PLAYER_ERR_RNG
}

/// CALL 861 with `op`, ints[2..4] = `a`, `b`, floats[0..2] = `v`.
fn fx(op: i32, a: i32, b: i32, v: (f32, f32)) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_MOUNT_FX);
    c.ints[1] = op;
    c.ints[2] = a;
    c.ints[3] = b;
    let mut f = c.floats;
    f[0] = v.0;
    f[1] = v.1;
    c.floats = f;
    c
}

/// XNA `Vector2.Length`.
fn vlen(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `MathHelper.Clamp`.
fn clamp(v: f32, min: f32, max: f32) -> f32 {
    let v = if v > max { max } else { v };
    if v < min {
        min
    } else {
        v
    }
}

/// `Utils.GetLerpValue(from, to, t, clamped: true)`.
fn lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
    if from < to {
        if t < from {
            return 0.0;
        }
        if t > to {
            return 1.0;
        }
    } else {
        if t < to {
            return 1.0;
        }
        if t > from {
            return 0.0;
        }
    }
    (t - from) / (to - from)
}

/// C# `Math.Sign(float)` as a float.
fn sign(v: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

// ---- UpdateFrame (885) ----------------------------------------------------------------------------------------------

const F_SWITCH: u16 = 1;
const F_STATE: u16 = 2;

pub fn update_frame(state: &mut PlayerState, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let vel = (state.args.floats[0], state.args.floats[1]);
    loop {
        match state.phase {
            0 => {
                let st = state.args.ints[0];
                state.locals[0] = st;
                let mut m = state.statics.mount;
                let row = m.row().map_err(m_err)?;
                let r = &state.record;
                if m.frame_state != st {
                    if m.type_ == 56 && ((m.frame_state == 5 && (r.dash <= 0 || r.dash_delay >= 0)) || (m.frame_state != 5 && r.dash > 0 && r.dash_delay < 0)) {
                        m.frame_counter = 0.0;
                    }
                    m.frame_state = st;
                    let keep = (m.type_ == 48 && (st == 1 || st == 2))
                        || (m.type_ == 56 && (st == 1 || st == 4 || st == 2))
                        || (m.type_ == 61 && (st == 1 || st == 4 || st == 2))
                        || (m.type_ == 55 && (st == 1 || st == 5 || st == 4 || (st == 2 && r.sliding != 0)));
                    if !keep {
                        m.frame_counter = 0.0;
                    }
                }
                if st != 0 {
                    m.idle_time = 0;
                }
                if r.is_display_doll_or_inanimate != 0 {
                    m.idle_time = 0;
                }
                if vel.1 == 0.0 {
                    m.walking_grace_time_left = row.walking_grace_time_max;
                } else if m.walking_grace_time_left > 0 {
                    m.walking_grace_time_left -= 1;
                }
                if r.just_jumped != 0 || (r.control_down != 0 && r.velocity_y > 0.0) {
                    m.walking_grace_time_left = 0;
                }
                state.statics.mount = m;
                state.phase = F_SWITCH;
                if row.emits_light {
                    return yield_at(state, F_SWITCH, fx(MOUNT_FX_FRAME_LIGHT, 0, 0, (0.0, 0.0)));
                }
            }
            F_SWITCH => {
                state.phase = F_STATE;
                if let Some(c) = frame_type_switch(state, vel)? {
                    return yield_at(state, F_STATE, c);
                }
            }
            F_STATE => {
                frame_state_switch(state, vel, rng)?;
                let mut m = state.statics.mount;
                let r = &state.record;
                if (62..=65).contains(&{ m.type_ }) && r.dash_delay < 0 && r.dash_delay >= -5 {
                    m.frame = 5;
                }
                state.statics.mount = m;
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// The `switch (_type)` before the state switch; returns the effect CALL of the case, if any (yielded after the case's
/// state changes: no case's later state reads what its effect does).
fn frame_type_switch(state: &mut PlayerState, vel: (f32, f32)) -> Result<Option<PlayerCommand>, i32> {
    // A registered hook replaces the type's case (platform step 0b).
    if let Some(h) = super::mount::mount_hooks(state.statics.mount.type_).and_then(|h| h.update_frame) {
        return h(state, vel);
    }
    let mut st = state.locals[0];
    let mut m = state.statics.mount;
    let facts = state.facts;
    let max_y = state.input.max_tiles_y;
    let r = &mut state.record;
    let mut out = None;
    match m.type_ {
        61 => {
            out = Some(fx(MOUNT_FX_FRAME_FAIRY_LIGHT, 0, 0, vel));
            if m.frame_state == 4 {
                st = 2;
                m.frame_state = 2;
            }
        }
        55 => {
            if r.sliding != 0 {
                st = 1;
                m.frame_state = 1;
            } else {
                match st {
                    4 => {
                        st = 2;
                        m.frame_state = 2;
                    }
                    1 | 5 => {
                        if r.velocity_x.abs() > 4.0 {
                            st = 5;
                            m.frame_state = 5;
                        }
                    }
                    _ => {}
                }
            }
        }
        56 => {
            if r.dash > 0 && r.dash_delay < 0 {
                st = 5;
                m.frame_state = 5;
            } else if st != 0 && st != 1 {
                st = 2;
                m.frame_state = 2;
            }
        }
        52 => {
            if st == 4 {
                st = 2;
            }
        }
        54 => {
            // UpdateFrame_Velociraptor.
            if m.spec_kind != super::mount::SPEC_SELECTIVE_FLYING {
                return Err(PLAYER_ERR_MOUNT);
            }
            let allowed = m.fly_allowed_to_fly != 0;
            if st == 4 {
                st = if allowed { 3 } else { 2 };
            }
            let flying = st == 2 || st == 3;
            let num2 = if r.wings > 0 { r.wings } else { r.wings_logic };
            // ShouldDrawWingsThatAreAlwaysAnimated(ignoreMounts: true).
            let always = || r.velocity_y != 0.0 && r.grappling[0] <= -1 && (r.wet == 0 || !super::u11_liquid::should_float_in_water(r, &facts));
            if flying && allowed && ((num2 > 0 && !wing_always_animated(num2)) || always()) {
                st = 3;
            } else if st == 3 {
                st = 2;
            }
        }
        17 => {
            // UpdateFrame_GolfCart: the frame part here, the wheel dust and the light in the op.
            if st != 2 {
                if m.frame_extra_counter != 0.0 || m.frame_extra != 0 {
                    if m.frame_extra_counter == -1.0 {
                        m.frame_extra_counter = 0.0;
                        m.frame_extra = 1;
                    }
                    m.frame_extra_counter += 1.0;
                    if m.frame_extra_counter >= 6.0 {
                        m.frame_extra_counter = 0.0;
                        if m.frame_extra > 0 {
                            m.frame_extra -= 1;
                        }
                    }
                } else {
                    m.frame_extra = 0;
                    m.frame_extra_counter = 0.0;
                }
            } else if vel.1 >= 0.0 {
                if m.frame_extra < 1 {
                    m.frame_extra = 1;
                }
                if m.frame_extra == 2 {
                    m.frame_extra_counter = -1.0;
                } else {
                    m.frame_extra_counter += 1.0;
                    if m.frame_extra_counter >= 6.0 {
                        m.frame_extra_counter = 0.0;
                        if m.frame_extra < 2 {
                            m.frame_extra += 1;
                        }
                    }
                }
            }
            out = Some(fx(MOUNT_FX_FRAME_GOLF, st, 0, vel));
        }
        5 => {
            if st != 2 {
                m.frame_extra = 0;
                m.frame_extra_counter = 0.0;
            }
        }
        7 => st = 2,
        49 => {
            if st != 4 && r.wet != 0 {
                st = 4;
                m.frame_state = 4;
            }
            let mut num4 = r.velocity_y * 0.05;
            if r.direction < 0 {
                num4 *= -1.0;
            }
            r.full_rotation = num4;
            r.full_rotation_origin_x = (r.width / 2) as f32;
            r.full_rotation_origin_y = (r.height / 2) as f32;
        }
        43 => {
            if r.velocity_y == 0.0 {
                r.is_performing_pogostick_tricks = 0;
            }
            if r.is_performing_pogostick_tricks != 0 {
                r.full_rotation += r.direction as f32 * (std::f32::consts::PI * 2.0) / 30.0;
            } else {
                let rs = m.run_speed().map_err(m_err)?;
                r.full_rotation = sign(r.velocity_x) * lerp_value_clamped(0.0, rs - 0.2, r.velocity_x.abs()) * 0.4;
            }
            r.full_rotation_origin_x = (r.width / 2) as f32;
            r.full_rotation_origin_y = r.height as f32 * 0.8;
        }
        9 => {
            if m.aiming == 0 {
                m.frame_extra_counter += 1.0;
                if m.frame_extra_counter >= 12.0 {
                    m.frame_extra_counter = 0.0;
                    m.frame_extra += 1;
                    if m.frame_extra >= 6 {
                        m.frame_extra = 0;
                    }
                }
            }
        }
        46 => {
            if st != 0 {
                st = 1;
            }
            if m.aiming == 0 {
                if st == 0 {
                    m.frame_extra = 12;
                    m.frame_extra_counter = 0.0;
                } else {
                    if m.frame_extra < 12 {
                        m.frame_extra = 12;
                    }
                    m.frame_extra_counter += vel.0.abs();
                    if m.frame_extra_counter >= 8.0 {
                        m.frame_extra_counter = 0.0;
                        m.frame_extra += 1;
                        if m.frame_extra >= 24 {
                            m.frame_extra = 12;
                        }
                    }
                }
            } else {
                if m.frame_extra < 24 {
                    m.frame_extra = 24;
                }
                m.frame_extra_counter += 1.0;
                if m.frame_extra_counter >= 3.0 {
                    m.frame_extra_counter = 0.0;
                    m.frame_extra += 1;
                    if m.frame_extra >= 27 {
                        m.frame_extra = 24;
                    }
                }
            }
        }
        8 => {
            if st == 0 || st == 1 {
                let mut px = r.position_x;
                let py = r.position_y + r.height as f32;
                let mut num10 = (px / 16.0) as i32;
                let mut num11 = 0.0f32;
                let mut num12 = r.width as f32;
                while num12 > 0.0 {
                    let mut num13 = ((num10 + 1) * 16) as f32 - px;
                    if num13 > num12 {
                        num13 = num12;
                    }
                    num11 += crate::collision_remaining::get_tile_rotation(px, py, max_y).map_err(|_| PLAYER_ERR_GRID)? * num13;
                    num12 -= num13;
                    px += num13;
                    num10 += 1;
                }
                let num14 = num11 / r.width as f32 - r.full_rotation;
                let num16 = std::f32::consts::PI / 20.0;
                let mut num15 = 0.0f32;
                if num14 < 0.0 {
                    num15 = if !(num14 > 0.0 - num16) { 0.0 - num16 } else { num14 };
                } else if num14 > 0.0 {
                    num15 = if !(num14 < num16) { num16 } else { num14 };
                }
                if num15 != 0.0 {
                    let q = std::f32::consts::PI / 4.0;
                    r.full_rotation += num15;
                    if r.full_rotation > q {
                        r.full_rotation = q;
                    }
                    if r.full_rotation < -q {
                        r.full_rotation = -q;
                    }
                }
            }
        }
        10 | 40 | 41 | 42 | 47 => {
            let flag7 = vel.0.abs() > m.dash_speed().map_err(m_err)? - m.run_speed().map_err(m_err)? / 2.0;
            let mut bits = 0;
            if st == 1 {
                let mut flag8 = false;
                if flag7 {
                    st = 5;
                    if m.frame_extra < 6 {
                        flag8 = true;
                    }
                    m.frame_extra += 1;
                } else {
                    m.frame_extra = 0;
                }
                if (m.type_ == 10 || m.type_ == 47) && flag8 {
                    bits |= 1;
                }
            }
            if m.type_ == 10 && flag7 {
                bits |= 2;
            }
            if m.type_ == 47 && flag7 && vel.1 == 0.0 {
                bits |= 4;
            }
            if bits != 0 {
                out = Some(fx(MOUNT_FX_FRAME_GOAT, bits, 0, vel));
            }
        }
        44 => {
            st = 1;
            let flag3 = vel.0.abs() > m.dash_speed().map_err(m_err)? - m.run_speed().map_err(m_err)? / 4.0;
            let ring = spec_bool_flip(&mut m, flag3)?;
            let mut num7 = m.run_speed().map_err(m_err)? as i32 - vel.0.abs() as i32;
            if num7 <= 0 {
                num7 = 1;
            }
            out = Some(fx(MOUNT_FX_FRAME_BLAZE, ring as i32, num7, vel));
        }
        45 => {
            let flag5 = vel.0.abs() > m.dash_speed().map_err(m_err)? * 0.9;
            let ring = spec_bool_flip(&mut m, flag5)?;
            if ring || flag5 {
                out = Some(fx(MOUNT_FX_FRAME_FLAME, ring as i32, flag5 as i32, vel));
            }
        }
        48 => st = 1,
        39 => {
            m.frame_extra_counter += 1.0;
            if m.frame_extra_counter > 6.0 {
                m.frame_extra_counter = 0.0;
                m.frame_extra += 1;
                if m.frame_extra > 5 {
                    m.frame_extra = 0;
                }
            }
        }
        50 => {
            if r.velocity_y == 0.0 {
                m.frame_extra_counter = 0.0;
                m.frame_extra = 3;
            } else {
                m.frame_extra_counter += 1.0;
                if m.fly_time > 0 {
                    m.frame_extra_counter += 1.0;
                }
                if m.frame_extra_counter > 7.0 {
                    m.frame_extra_counter = 0.0;
                    m.frame_extra += 1;
                    if m.frame_extra > 3 {
                        m.frame_extra = 0;
                    }
                }
            }
        }
        14 => {
            let flag2 = vel.0.abs() > m.run_speed().map_err(m_err)? / 2.0;
            let num = sign(r.velocity_x);
            if !flag2 {
                r.basilisk_charge = 0.0;
            } else {
                r.basilisk_charge = clamp(r.basilisk_charge + 1.0 / 180.0, 0.0, 1.0);
            }
            let mut bits = 0;
            if flag2 && vel.1 == 0.0 {
                bits |= 1;
            }
            if num == r.direction as f32 {
                bits |= 2;
            }
            out = Some(fx(MOUNT_FX_FRAME_BASILISK, bits, 0, vel));
        }
        _ => {}
    }
    state.locals[0] = st;
    state.statics.mount = m;
    Ok(out)
}

/// The boxed bool of mounts 44 and 45 (`_mountSpecificData`, null read as false): set to `on`; true when it turned on.
fn spec_bool_flip(m: &mut mount_record::MountRecord, on: bool) -> Result<bool, i32> {
    if m.spec_kind == super::mount::SPEC_NONE {
        m.set_specific(SPEC_BOOL);
        m.spec_bool = 0;
    } else if m.spec_kind != SPEC_BOOL {
        return Err(PLAYER_ERR_MOUNT);
    }
    let was = m.spec_bool != 0;
    if was && !on {
        m.spec_bool = 0;
    } else if !was && on {
        m.spec_bool = 1;
        return Ok(true);
    }
    Ok(false)
}

/// The `switch (state)`.
fn frame_state_switch(state: &mut PlayerState, vel: (f32, f32), rng: &mut UnifiedRandom) -> Result<(), i32> {
    let st = state.locals[0];
    let mut m = state.statics.mount;
    let row = m.row().map_err(m_err)?;
    let r = &state.record;
    match st {
        0 => {
            if row.idle_frame_count != 0 {
                if m.type_ == 5 {
                    if m.fatigue != 0.0 {
                        if m.idle_time == 0 {
                            m.idle_time_next = m.idle_time + 1;
                        }
                    } else {
                        m.idle_time = 0;
                        m.idle_time_next = 2;
                    }
                } else if m.idle_time == 0 {
                    m.idle_time_next = rng.next_range(900, 1500).map_err(rng_err)?;
                    if m.type_ == 17 {
                        m.idle_time_next = rng.next_range(120, 300).map_err(rng_err)?;
                    }
                    if m.type_ == 2 {
                        m.idle_time_next = rng.next_range(600, 900).map_err(rng_err)?;
                    }
                    if m.type_ == 55 {
                        m.idle_time_next = rng.next_range(120, 420).map_err(rng_err)?;
                    }
                    if (62..=65).contains(&{ m.type_ }) {
                        m.idle_time_next = rng.next_range(900, 1500).map_err(rng_err)?;
                    }
                }
                m.idle_time += 1;
            }
            m.frame_counter += 1.0;
            if row.idle_frame_count != 0 && m.idle_time >= m.idle_time_next {
                let mut num33 = row.idle_frame_delay as f32;
                if m.type_ == 5 {
                    num33 *= 2.0 - 1.0 * m.fatigue / m.fatigue_max;
                }
                let count = row.idle_frame_count;
                if m.type_ == 55 {
                    let n = IDLE_FRAMES_RAT.len();
                    let num34 = ((m.idle_time as f32 - m.idle_time_next as f32) / num33 / count as f32 * n as f32) as i32;
                    if num34 >= n as i32 {
                        m.frame_counter = 0.0;
                        m.frame = row.standing_frame_start;
                        m.idle_time = 0;
                    } else {
                        m.frame = row.idle_frame_start + IDLE_FRAMES_RAT[num34 as usize];
                    }
                    state.statics.mount = m;
                    return Ok(());
                }
                let num35 = ((m.idle_time - m.idle_time_next) as f32 / num33) as i32;
                if num35 >= count {
                    if row.idle_frame_loop {
                        m.idle_time = m.idle_time_next;
                        m.frame = row.idle_frame_start;
                        if (62..=65).contains(&{ m.type_ }) && rng.next_max(20).map_err(rng_err)? == 0 {
                            m.frame_counter = 0.0;
                            m.frame = row.standing_frame_start;
                            m.idle_time = 0;
                        }
                    } else {
                        m.frame_counter = 0.0;
                        m.frame = row.standing_frame_start;
                        m.idle_time = 0;
                    }
                } else {
                    m.frame = row.idle_frame_start + num35;
                    let out_of = m.frame < row.idle_frame_start || m.frame >= row.idle_frame_start + row.idle_frame_count;
                    if out_of {
                        m.frame = if row.idle_frame_loop { row.idle_frame_start } else { row.standing_frame_start };
                    }
                }
                if m.type_ == 5 {
                    m.frame_extra = m.frame;
                }
                if m.type_ == 17 {
                    m.frame_extra = m.frame;
                    m.frame = 0;
                }
            } else {
                if m.frame_counter > row.standing_frame_delay as f32 {
                    m.frame_counter -= row.standing_frame_delay as f32;
                    m.frame += 1;
                }
                if m.frame < row.standing_frame_start || m.frame >= row.standing_frame_start + row.standing_frame_count {
                    m.frame = row.standing_frame_start;
                }
            }
        }
        1 => {
            let num25 = match m.type_ {
                9 | 46 => {
                    if m.flip_draw == 0 {
                        vel.0.abs()
                    } else {
                        0.0 - vel.0.abs()
                    }
                }
                44 => 1f32.max(vel.0.abs() * 0.25),
                48 => 0.5f32.max(vlen(vel.0, vel.1) * 0.125),
                50 => vel.0.abs() * 0.5,
                55 => {
                    if r.sliding == 0 {
                        vel.0.abs()
                    } else {
                        vlen(vel.0, vel.1)
                    }
                }
                56 => clamp(vlen(vel.0, vel.1) * 0.5, 1.0, 2.0),
                _ => vel.0.abs(),
            };
            advance_cycle(&mut m, num25, row.running_frame_delay, row.running_frame_start, row.running_frame_count);
        }
        3 => {
            let mut num31 = 1.0f32;
            if m.type_ == 56 || m.type_ == 61 {
                num31 = clamp(vlen(vel.0, vel.1) * 0.5, 1.0, 2.0);
            }
            m.frame_counter += num31;
            let mut num32 = row.flying_frame_delay;
            if m.type_ == 54 && m.fly_time > 0 {
                num32 -= 2;
            }
            if m.frame_counter > num32 as f32 {
                m.frame_counter -= num32 as f32;
                m.frame += 1;
            }
            if m.frame < row.flying_frame_start || m.frame >= row.flying_frame_start + row.flying_frame_count {
                m.frame = row.flying_frame_start;
            }
        }
        2 => {
            let mut num26 = 1.0f32;
            if m.type_ == 56 || m.type_ == 61 {
                num26 = clamp(vlen(vel.0, vel.1) * 0.5, 1.0, 2.0);
            }
            let frame = m.frame;
            m.frame_counter += num26;
            if m.frame_counter > row.in_air_frame_delay as f32 {
                m.frame_counter -= row.in_air_frame_delay as f32;
                m.frame += 1;
            }
            let last = row.in_air_frame_start + row.in_air_frame_count - 1;
            if m.frame < row.in_air_frame_start || m.frame >= row.in_air_frame_start + row.in_air_frame_count {
                m.frame = row.in_air_frame_start;
            }
            if (62..=65).contains(&{ m.type_ }) {
                let num27 = row.in_air_frame_delay - 1;
                if frame < 4 {
                    m.frame_counter = num27 as f32;
                }
                let num27 = 6;
                if m.frame_counter < num27 as f32 {
                    m.frame = 5;
                } else {
                    m.frame_counter = num27 as f32;
                }
            }
            match m.type_ {
                4 => m.frame = if vel.1 < 0.0 { 3 } else { 6 },
                52 | 55 => {
                    if vel.1 < 0.0 {
                        m.frame = row.in_air_frame_start;
                    }
                    if m.frame == last {
                        m.frame_counter = 0.0;
                    }
                }
                54 => {
                    if r.grappling[0] >= 0 {
                        if vlen(vel.0, vel.1) > 0.01 {
                            if m.frame == last {
                                m.frame_counter = 0.0;
                            }
                        } else {
                            m.frame = 7;
                        }
                    } else if vel.1 < 0.0 {
                        if m.frame == last {
                            m.frame_counter = 0.0;
                        }
                    } else {
                        m.frame = 7;
                    }
                }
                5 => {
                    let num28 = m.fatigue / m.fatigue_max;
                    m.frame_extra_counter += 6.0 - 4.0 * num28;
                    if m.frame_extra_counter > row.flying_frame_delay as f32 {
                        m.frame_extra += 1;
                        m.frame_extra_counter -= row.flying_frame_delay as f32;
                    }
                    if m.frame_extra < row.flying_frame_start || m.frame_extra >= row.flying_frame_start + row.flying_frame_count {
                        m.frame_extra = row.flying_frame_start;
                    }
                }
                23 => {
                    let num29 = vlen(r.velocity_x, r.velocity_y);
                    if num29 < 1.0 {
                        m.frame = 0;
                        m.frame_counter = 0.0;
                    } else if num29 > 5.0 {
                        m.frame_counter += 1.0;
                    }
                }
                _ => {}
            }
        }
        4 => {
            let num30 = ((vel.0.abs() + vel.1.abs()) / 2.0) as i32;
            m.frame_counter += num30 as f32;
            if m.frame_counter > row.swim_frame_delay as f32 {
                m.frame_counter -= row.swim_frame_delay as f32;
                m.frame += 1;
            }
            if m.frame < row.swim_frame_start || m.frame >= row.swim_frame_start + row.swim_frame_count {
                m.frame = row.swim_frame_start;
            }
            if m.type_ == 37 && vel.0 == 0.0 {
                m.frame = 4;
            }
        }
        5 => {
            let num25 = if m.type_ != 9 {
                vel.0.abs()
            } else if m.flip_draw == 0 {
                vel.0.abs()
            } else {
                0.0 - vel.0.abs()
            };
            advance_cycle(&mut m, num25, row.dashing_frame_delay, row.dashing_frame_start, row.dashing_frame_count);
        }
        _ => {}
    }
    state.statics.mount = m;
    Ok(())
}

/// The running / dashing frame cycle: forwards for a speed >= 0, backwards below.
fn advance_cycle(m: &mut mount_record::MountRecord, speed: f32, delay: i32, start: i32, count: i32) {
    m.frame_counter += speed;
    if speed >= 0.0 {
        if m.frame_counter > delay as f32 {
            m.frame_counter -= delay as f32;
            m.frame += 1;
        }
        if m.frame < start || m.frame >= start + count {
            m.frame = start;
        }
    } else {
        if m.frame_counter < 0.0 {
            m.frame_counter += delay as f32;
            m.frame -= 1;
        }
        if m.frame < start || m.frame >= start + count {
            m.frame = start + count - 1;
        }
    }
}

// ---- UpdateEffects (886) --------------------------------------------------------------------------------------------

const E_SWITCH: u16 = 1;
const E_FISHRON: u16 = 2;
const E_FISHRON_REST: u16 = 3;
const E_LASER: u16 = 4;
const E_LASER_NEXT: u16 = 5;
const E_SCUTLIX: u16 = 6;
const E_SCUTLIX_USE: u16 = 7;
const E_SCUTLIX_CHARGE: u16 = 8;
const E_DONE: u16 = 9;

/// A host answer's eight ints (a bit set over the NPC slots).
fn mask(host: Option<&PlayerHostResult>) -> Result<[i32; 8], i32> {
    Ok(ans(host)?.ints)
}

// locals: [1] the Fishron wind; [2] the laser's next NPC; extra[0..8] the laser's NPC mask; locals_f[0..2] the laser's
// mech point, locals_f[2..4] the Scutlix target.
pub fn update_effects(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    use super::u55_mount_ability::{laser_next, minecart_mech_point, op, scutlix_target};
    let mut host = host;
    loop {
        match state.phase {
            0 => {
                let mut m = state.statics.mount;
                state.record.auto_jump = m.row().map_err(m_err)?.constant_jump as u8;
                let r = &state.record;
                m.should_super_cart = (is_cart_type(m.type_) && r.unlocked_super_cart != 0 && r.enabled_super_cart != 0) as u8;
                state.statics.mount = m;
                state.phase = E_SWITCH;
                // CastSuperCartLaser: the owner's, while moving.
                if m.should_super_cart != 0 && state.record.who_am_i == state.input.my_player && state.record.velocity_x != 0.0 {
                    return yield_at(state, E_LASER, fx(MOUNT_FX_LASER_MASK, 0, 0, (0.0, 0.0)));
                }
            }
            E_LASER => {
                let mk = mask(host.take())?;
                let mut e = state.extra;
                e[..8].copy_from_slice(&mk);
                state.extra = e;
                let p = minecart_mech_point(&state.record, 20, -19);
                state.locals_f[0] = p.0;
                state.locals_f[1] = p.1;
                state.locals[2] = 0;
                state.phase = E_LASER_NEXT;
            }
            E_LASER_NEXT => {
                let mut mk = [0i32; 8];
                let e = state.extra;
                mk.copy_from_slice(&e[..8]);
                let point = (state.locals_f[0], state.locals_f[1]);
                match laser_next(state, ctx, &mk, state.locals[2], point, rng)? {
                    Some((i, p2, v)) => {
                        state.locals_f[0] = p2.0;
                        state.locals_f[1] = p2.1;
                        state.locals[2] = i + 1;
                        return yield_at(state, E_LASER_NEXT, op(MOUNT_FX_LASER_HIT, i, 0, [p2.0, p2.1, v.0, v.1]));
                    }
                    None => state.phase = E_SWITCH,
                }
            }
            E_SCUTLIX => {
                let mk = mask(host.take())?;
                let mut m = state.statics.mount;
                match scutlix_target(state, ctx, &mk)? {
                    Some(v) => {
                        let flag4 = if m.type_ == 46 { m.ability_cooldown % 10 == 0 } else { m.ability_cooldown == 0 };
                        state.locals_f[2] = v.0;
                        state.locals_f[3] = v.1;
                        let next = if flag4 && state.record.who_am_i == state.input.my_player { E_SCUTLIX_USE } else { E_SCUTLIX_CHARGE };
                        return yield_at(state, next, op(MOUNT_FX_CALL_AIM, 0, 0, [v.0, v.1, 0.0, 0.0]));
                    }
                    None => {
                        m.ability_charging = 0;
                        m.reset_head_position();
                        state.statics.mount = m;
                        return finish(state, done());
                    }
                }
            }
            E_SCUTLIX_USE => {
                let mut m = state.statics.mount;
                if m.ability_cooldown == 0 {
                    m.stop_ability_charge().map_err(m_err)?;
                }
                state.statics.mount = m;
                let v = (state.locals_f[2], state.locals_f[3]);
                return yield_at(state, E_DONE, op(MOUNT_FX_CALL_USE, 0, 0, [v.0, v.1, 0.0, 0.0]));
            }
            E_SCUTLIX_CHARGE => {
                let mut m = state.statics.mount;
                m.ability_charging = 1;
                state.statics.mount = m;
                return finish(state, done());
            }
            E_SWITCH => {
                let m = state.statics.mount;
                if m.should_super_cart != 0 {
                    let num = 1.0 + state.record.velocity_x.abs() / m.run_speed().map_err(m_err)? * 2.5;
                    state.record.stat_defense += (2.0 * num) as i32;
                }
                match effects_switch(state)? {
                    Some(c) => return Ok(c),
                    None => continue,
                }
            }
            E_FISHRON => {
                // The InAPlaceWithWind answer (only asked while it rains).
                let wind = host.take().map_or(false, |h| h.int_value != 0);
                state.locals[1] = wind as i32;
                let r = &state.record;
                let special = !(r.stat_life >= r.stat_life_max2 / 2
                    && (r.wet == 0 || r.lava_wet != 0 || r.honey_wet != 0)
                    && r.dripping == 0
                    && !(r.mount_fishron_special_counter > 0.0))
                    || wind;
                state.phase = E_FISHRON_REST;
                if special {
                    let r = &mut state.record;
                    r.melee_damage += 0.15;
                    r.ranged_damage += 0.15;
                    r.magic_damage += 0.15;
                    r.minion_damage += 0.15;
                    return yield_at(state, E_FISHRON_REST, fx(MOUNT_FX_EFFECT_FISHRON_LIGHT, 0, 0, (0.0, 0.0)));
                }
            }
            E_FISHRON_REST => {
                let raining = state.input.has(PLAYER_WORLD_RAINING);
                let wind = state.locals[1] != 0;
                let r = &mut state.record;
                if r.stat_life <= r.stat_life_max2 / 2 {
                    r.mount_fishron_special_counter = 60.0;
                }
                if r.wet != 0 || (raining && wind) {
                    r.mount_fishron_special_counter = 420.0;
                }
                return finish(state, done());
            }
            E_DONE => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// The `switch (_type)` of UpdateEffects.
/// None: go on at `state.phase` (the Fishron special without a wind question).
fn effects_switch(state: &mut PlayerState) -> Result<Option<PlayerCommand>, i32> {
    // A registered hook replaces the type's case (platform step 0b); its command, if any, ends the entry.
    if let Some(h) = super::mount::mount_hooks(state.statics.mount.type_).and_then(|h| h.update_effects) {
        return match h(state)? {
            Some(c) => yield_at(state, E_DONE, c).map(Some),
            None => finish(state, done()).map(Some),
        };
    }
    let m = state.statics.mount;
    let facts = state.facts;
    let raining = state.input.has(PLAYER_WORLD_RAINING);
    let r = &mut state.record;
    let op = |state: &mut PlayerState, op: i32, a: i32| yield_at(state, E_DONE, fx(op, a, 0, (0.0, 0.0))).map(Some);
    let fast = |r: &PlayerRecord| -> Result<bool, i32> { Ok(r.velocity_x.abs() > m.dash_speed().map_err(m_err)? - m.run_speed().map_err(m_err)? / 2.0) };
    match m.type_ {
        62..=65 => {
            r.melee_damage += 0.1;
            r.ranged_damage += 0.1;
            r.magic_damage += 0.1;
            r.minion_damage += 0.1;
        }
        23 => return op(state, MOUNT_FX_EFFECT_WITCH_BROOM, 0),
        25..=31 => {
            let dust = [86, 87, 88, 89, 90, 91, 262][(m.type_ - 25) as usize];
            return op(state, MOUNT_FX_EFFECT_GEM_MINECART, dust);
        }
        9 | 46 => {
            if m.type_ == 46 {
                r.has_jump_option_santank = 1;
            }
            // The targeting over the chaseable NPCs (E_SCUTLIX).
            return yield_at(state, E_SCUTLIX, fx(MOUNT_FX_CHASE_MASK, 0, 0, (0.0, 0.0))).map(Some);
        }
        10 => {
            r.has_jump_option_unicorn = 1;
            if fast(r)? {
                r.no_knockback = 1;
            }
            if r.item_animation > 0 && facts.held_type == 1260 {
                return op(state, MOUNT_FX_EFFECT_UNICORN_ACHIEVEMENT, 0);
            }
        }
        47 => {
            r.has_jump_option_wall_of_flesh_goat = 1;
            if fast(r)? {
                r.no_knockback = 1;
            }
        }
        14 => {
            r.has_jump_option_basilisk = 1;
            if fast(r)? {
                r.no_knockback = 1;
            }
        }
        40..=42 => {
            if fast(r)? {
                r.no_knockback = 1;
            }
        }
        12 => {
            // MountFishronSpecial reads WorldGen.InAPlaceWithWind only while it rains (the host answers, E_FISHRON).
            state.locals[1] = 0;
            if raining {
                return yield_at(state, E_FISHRON, fx(MOUNT_FX_EFFECT_WIND, 0, 0, (0.0, 0.0))).map(Some);
            }
            state.phase = E_FISHRON;
            return Ok(None);
        }
        8 => {
            if r.owned_projectile_counts[453] < 1 {
                let mut m = m;
                m.ability_active = 0;
                state.statics.mount = m;
            }
        }
        11 => {
            if state.input.net_mode != 2 {
                return op(state, MOUNT_FX_EFFECT_SPARKLE_TRAIL, 0);
            }
        }
        22 => {
            r.lava_max += 420;
            return op(state, MOUNT_FX_EFFECT_LAVA_TRAIL, 0);
        }
        16 => r.ignore_water = 1,
        24 => return op(state, MOUNT_FX_EFFECT_LIGHT_LINE, 0),
        36 => return op(state, MOUNT_FX_EFFECT_STEAM, 303),
        32 => return op(state, MOUNT_FX_EFFECT_EXHAUST, 31),
        34 => return op(state, MOUNT_FX_EFFECT_CONFETTI, 0),
        37 => {
            r.can_float_in_water = 1;
            r.acc_flipper = 1;
        }
        55 | 56 => {
            r.is_allowed_to_hold_items = 0;
            r.no_items = 1;
        }
        61 => {
            r.is_allowed_to_hold_items = 0;
            r.no_items = 1;
            return op(state, MOUNT_FX_EFFECT_FAIRY, 0);
        }
        57..=60 => return op(state, MOUNT_FX_EFFECT_ROLLER_SKATES, 0),
        _ => {}
    }
    finish(state, done()).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::mount_record::MountRecord;
    use crate::player::tests::{resume, tables_empty};

    fn drive(entry: i32, st: i32, vel: (f32, f32), mount: MountRecord, record: PlayerRecord) -> (Box<PlayerState>, Vec<PlayerCommand>) {
        let (ps, ns, js) = tables_empty();
        let mut args = PlayerCommand { kind: entry as u16, ..PlayerCommand::default() };
        args.ints[0] = st;
        args.floats[0] = vel.0;
        args.floats[1] = vel.1;
        let statics = PlayerStatics { mount, ..PlayerStatics::default() };
        let input = PlayerWorldInput { my_player: 255, net_mode: 2, max_tiles_x: 64, max_tiles_y: 128, ..PlayerWorldInput::default() };
        let mut state = Box::new(PlayerState::default());
        let mut command = PlayerCommand::default();
        let status = trs_player_update_start(&args, &record, &PlayerFacts::default(), &statics, &input, &PlayerRng::default(), ps.as_ptr(), 255, ns.as_ptr(), 200, js.as_ptr(), 1000, std::ptr::null_mut(), 0, &mut *state, &mut command);
        assert_eq!(status, 0);
        let mut out = vec![command];
        while command.kind != PLAYER_CMD_DONE {
            let (status, next, c) = resume(&state, PlayerHostResult::default());
            assert_eq!(status, 0);
            state = next;
            command = c;
            out.push(c);
        }
        (state, out)
    }

    fn on(t: i32) -> MountRecord {
        let mut m = MountRecord::default();
        m.active = 1;
        m.type_ = t;
        m.data_type = t;
        m
    }

    #[test]
    fn running_cycles_the_running_frames() {
        // Bunny (0): running frames 6..12, delay 12; a speed of 5 per call steps a frame every 3 calls.
        let mut m = on(0);
        m.frame_state = 1;
        m.frame = 6;
        for _ in 0..3 {
            let (s, _) = drive(PLAYER_ENTRY_MOUNT_UPDATE_FRAME, 1, (5.0, 0.0), m, PlayerRecord::default());
            m = s.statics.mount;
        }
        assert_eq!(({ m.frame }, { m.frame_counter }, { m.walking_grace_time_left }), (7, 3.0, 0));
        // A state change resets the counter; standing goes back to the standing frame and starts the idle timer.
        let (s, _) = drive(PLAYER_ENTRY_MOUNT_UPDATE_FRAME, 0, (0.0, 0.0), m, PlayerRecord::default());
        let m = s.statics.mount;
        assert_eq!(({ m.frame_state }, { m.frame }, { m.idle_time }), (0, 0, 1));
        assert!((900..1500).contains(&{ m.idle_time_next }));
    }

    #[test]
    fn a_registered_hook_replaces_the_types_vanilla_case() {
        // Type 40 (a vanilla type no other test drives): vanilla's case sets no_knockback when fast; the hook instead
        // sets no_items and sends nothing.
        fn effects(state: &mut PlayerState) -> Result<Option<PlayerCommand>, i32> {
            state.record.no_items = 1;
            Ok(None)
        }
        let hooks = super::super::mount::MountHooks { update_effects: Some(effects), ..Default::default() };
        super::super::mount::register_mount_hooks(40, hooks);
        let r = PlayerRecord { velocity_x: 30.0, ..PlayerRecord::default() };
        let (s, out) = drive(PLAYER_ENTRY_MOUNT_UPDATE_EFFECTS, 0, (0.0, 0.0), on(40), r);
        assert_eq!(({ s.record.no_items }, { s.record.no_knockback }, out.len()), (1, 0, 1));
        assert!(super::super::mount::mount_hooks(41).is_none());
    }

    #[test]
    fn effects_set_the_player_flags_and_yield_the_host_blocks() {
        let (s, out) = drive(PLAYER_ENTRY_MOUNT_UPDATE_EFFECTS, 0, (0.0, 0.0), on(37), PlayerRecord::default());
        assert_eq!(({ s.record.can_float_in_water }, { s.record.acc_flipper }, out.len()), (1, 1, 1));
        let (s, out) = drive(PLAYER_ENTRY_MOUNT_UPDATE_EFFECTS, 0, (0.0, 0.0), on(61), PlayerRecord::default());
        assert_eq!(({ s.record.no_items }, { out[0].ints }[1]), (1, MOUNT_FX_EFFECT_FAIRY));
        // Fishron (12) at low life: the damage boost and the light, no wind question when it is not raining.
        let r = PlayerRecord { stat_life: 10, stat_life_max2: 100, ..PlayerRecord::default() };
        let (s, out) = drive(PLAYER_ENTRY_MOUNT_UPDATE_EFFECTS, 0, (0.0, 0.0), on(12), r);
        assert_eq!(({ out[0].ints }[1], { s.record.mount_fishron_special_counter }), (MOUNT_FX_EFFECT_FISHRON_LIGHT, 60.0));
        assert!({ s.record.melee_damage } > 0.1);
    }
}
