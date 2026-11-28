//! NPC AI style 78, `NPC.AI_078_MoonLordHands` (pristine NPC.cs 42040): the Moon Lord's hands (397).
//!
//! The trailing `switch (num18)` of the pristine method is dead code (`num18` is always 0, no case 0) and is not
//! ported. `MoonLordAttacksArray` is a readonly table built once by `InitializeMoonLordAttacks`; it is embedded here.
//!
//! Phases:
//!   0  start: the core lookup (service 7800) -> 1.
//!   1  the core answer; `frameCounter == 19 && !dontTakeDamage` -> PopAllAttachedProjectiles (service 7801) -> 2,
//!      else 2 inline.
//!   2  the attack table and the attack body; at most one host command per tick: the 452 bolt (ai[0] == 1, a native
//!      NextDouble then SPAWN_PROJECTILE), the 454 sphere (ai[0] == 2, SPAWN_PROJECTILE), the sphere launch
//!      (ai[0] == 2 at 292, service 7802), the eye sound (ai[0] == 3, SOUND 4/6) or the 462 bolt (ai[0] == 3,
//!      SPAWN_PROJECTILE) -> 3; else 3 inline.
//!   3  the clamp box around the core and the frame counter; done.
//!
//! Ids:
//!   service 7800  the core `Main.npc[(int)ai[3]]`: when it is not active or not type 398, `life = 0; HitEffect();
//!                 active = false` here; answers its Center (float_value = X, int_value = the bits of Y).
//!   service 7801  `PopAllAttachedProjectilesAndTakeDamageForThem()`.
//!   service 7802  the sphere launch: `Player.FindClosest`, then every active 454 of this hand with ai[0] != -1 gets
//!                 ai[0] = -1, the aimed velocity, netUpdate and SendData(27).
//! Locals that survive a yield: scratch_f[0..2] the core centre.

use super::*;
use std::f32::consts::PI;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_CORE: i32 = npc_family_id(78, 0);
pub const S_POP_ATTACHED: i32 = npc_family_id(78, 1);
pub const S_LAUNCH_SPHERES: i32 = npc_family_id(78, 2);

/// `MoonLordAttacksArray[i, j, k]` as built by `InitializeMoonLordAttacks` ([i][0] = attack, [i][1] = duration).
const ATTACKS: [[[i32; 5]; 2]; 3] = [
    [[0, 1, 2, 0, 3], [50, 70, 330, 60, 90]],
    [[1, 0, 3, 0, 2], [70, 50, 90, 60, 330]],
    [[3, 0, 2, 3, 1], [180, 30, 435, 180, 375]],
];

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn projectile(my_player: i32, x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, kb: f32, ai0: f32, ai1: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c.floats[4] = kb;
    c.floats[5] = ai0;
    c.floats[6] = ai1;
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = my_player;
    c
}

fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn wrap_angle(mut angle: f32) -> f32 {
    angle %= std::f32::consts::TAU;
    if angle <= -PI {
        angle += std::f32::consts::TAU;
    } else if angle > PI {
        angle -= std::f32::consts::TAU;
    }
    angle
}

/// `Utils.AngleLerp`.
fn angle_lerp(cur: f32, target: f32, amount: f32) -> f32 {
    let lerp = |a: f32, b: f32| a + (b - a) * amount;
    let angle = if target < cur {
        let n = target + PI * 2.0;
        if n - cur > cur - target {
            lerp(cur, target)
        } else {
            lerp(cur, n)
        }
    } else if !(target > cur) {
        return cur;
    } else {
        let n = target - PI * 2.0;
        if target - cur > cur - n {
            lerp(cur, n)
        } else {
            lerp(cur, target)
        }
    };
    wrap_angle(angle)
}

fn to_rotation_vector2(f: f32) -> (f32, f32) {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `MathHelper.SmoothStep` (FNA: clamp, then Hermite in double with zero tangents).
fn smooth_step(v1: f32, v2: f32, amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    if amount == 0.0 {
        return v1;
    }
    if amount == 1.0 {
        return v2;
    }
    let (a, b, s) = (v1 as f64, v2 as f64, amount as f64);
    ((2.0 * a - 2.0 * b) * (s * s * s) + (3.0 * b - 3.0 * a) * (s * s) + a) as f32
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.Vector2FromElipse`.
fn vector2_from_elipse(ax: f32, ay: f32, ex: f32, ey: f32) -> (f32, f32) {
    if ex == 0.0 && ey == 0.0 {
        return (0.0, 0.0);
    }
    if ax == 0.0 && ay == 0.0 {
        return (0.0, 0.0);
    }
    let (ax, ay) = xna_normalize(ax, ay);
    let (nx, ny) = xna_normalize(ex, ey);
    let (vx, vy) = (1.0 / nx, 1.0 / ny);
    let (ax, ay) = xna_normalize(ax * vx, ay * vy);
    (fna_div(ax * ex, 2.0), fna_div(ay * ey, 2.0))
}

/// `velocity = Vector2.SmoothStep(velocity, dir * Math.Min(cap, len), 0.2f)` toward `(dx, dy)` when it is not zero.
fn smooth_toward(r: &mut NpcRecord, dx: f32, dy: f32, cap: f32, amount: f32) {
    if dx != 0.0 || dy != 0.0 {
        let (nx, ny) = xna_normalize(dx, dy);
        let m = cap.min(length(dx, dy));
        r.velocity_x = smooth_step(r.velocity_x, nx * m, amount);
        r.velocity_y = smooth_step(r.velocity_y, ny * m, amount);
    }
}

/// `velocity = Vector2.Lerp(velocity, dir * Math.Min(cap, len), amount)` toward `(dx, dy)` when it is not zero.
fn lerp_toward(r: &mut NpcRecord, dx: f32, dy: f32, cap: f32, amount: f32) {
    if dx != 0.0 || dy != 0.0 {
        let (nx, ny) = xna_normalize(dx, dy);
        let m = cap.min(length(dx, dy));
        r.velocity_x = lerp(r.velocity_x, nx * m, amount);
        r.velocity_y = lerp(r.velocity_y, ny * m, amount);
    }
}

/// The hover toward `core + (350 * num, -100)` of attacks -2 and 0.
fn hover(r: &mut NpcRecord, core: (f32, f32), num: f32) {
    let (cx, cy) = r.center();
    let (mut vx, mut vy) = (core.0 + 350.0 * num - cx, core.1 + -100.0 - cy);
    if length(vx, vy) > 20.0 {
        let (nx, ny) = xna_normalize(vx, vy);
        vx = nx * 6.0;
        vy = ny * 6.0;
        let (ox, oy) = (r.velocity_x, r.velocity_y);
        if vx != 0.0 || vy != 0.0 {
            // SimpleFlyMovement(vector, 0.3f)
            let speed = 0.3f32;
            if r.velocity_x < vx {
                r.velocity_x += speed;
                if r.velocity_x < 0.0 && vx > 0.0 {
                    r.velocity_x += speed;
                }
            } else if r.velocity_x > vx {
                r.velocity_x -= speed;
                if r.velocity_x > 0.0 && vx < 0.0 {
                    r.velocity_x -= speed;
                }
            }
            if r.velocity_y < vy {
                r.velocity_y += speed;
                if r.velocity_y < 0.0 && vy > 0.0 {
                    r.velocity_y += speed;
                }
            } else if r.velocity_y > vy {
                r.velocity_y -= speed;
                if r.velocity_y > 0.0 && vy < 0.0 {
                    r.velocity_y -= speed;
                }
            }
        }
        r.velocity_x = lerp(ox, r.velocity_x, 0.5);
        r.velocity_y = lerp(oy, r.velocity_y, 0.5);
    }
}

/// `localAI[0]` on the ellipse sweep: `new Vector2(cos(a) * 30, sin(a) * 66).ToRotation()`.
fn sweep_angle(num2: f32, period: f32) -> f32 {
    let a = PI * 2.0 * (num2 % period) / period - PI / 2.0;
    to_rotation((a as f64).cos() as f32 * 30.0, (a as f64).sin() as f32 * 66.0)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let mut host = host.copied();
    loop {
        if let Some(c) = step(state, &mut host, ctx, rng)? {
            return Ok(c);
        }
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => return wait(state, 1, service(S_CORE)),
        1 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            state.scratch_f[0] = h.float_value;
            state.scratch_f[1] = f32::from_bits(h.int_value as u32);
            let r = &mut state.record;
            let flag = r.ai[2] == 0.0;
            let num = -(if flag { 1.0f32 } else { -1.0 });
            r.sprite_direction = num as i32;
            if r.frame_counter == 19.0 && r.dont_take_damage == 0 {
                return wait(state, 2, service(S_POP_ATTACHED));
            }
            state.phase = 2;
        }
        2 => {
            host.take();
            return attack(state, ctx, rng, &input);
        }
        3 => {
            host.take();
            tail(state);
            state.phase = 99;
            state.waiting = NPC_CMD_DONE;
            return Ok(Some(NpcCommand::new(NPC_CMD_DONE)));
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

/// From `dontTakeDamage = frameCounter >= 21.0` to the end of the attack bodies. Leaves `num4` in scratch[0].
fn attack(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, input: &NpcAiInput) -> Result<Option<NpcCommand>, i32> {
    let core = (state.scratch_f[0], state.scratch_f[1]);
    let flag = state.record.ai[2] == 0.0;
    let num = -(if flag { 1.0f32 } else { -1.0 });
    let (ellipse_x, ellipse_y) = (30.0f32, 66.0f32);
    let mut num2 = 0.0f32;
    let mut num3 = 0.0f32;
    let mut num4 = 0;
    let mut command: Option<NpcCommand> = None;
    {
        let r = &mut state.record;
        r.dont_take_damage = (r.frame_counter >= 21.0) as u8;
        if r.ai[0] != -2.0 {
            let num5 = r.ai[0];
            r.ai[1] += 1.0;
            let num6 = if !flag { 1 } else { 0 };
            let mut i = 0usize;
            let mut num7 = 0i32;
            while i < 5 {
                num3 = ATTACKS[num6][1][i] as f32;
                if !(num3 + num7 as f32 <= r.ai[1]) {
                    break;
                }
                num7 += num3 as i32;
                i += 1;
            }
            if i == 5 {
                i = 0;
                r.ai[1] = 0.0;
                num3 = ATTACKS[num6][1][i] as f32;
                num7 = 0;
            }
            r.ai[0] = ATTACKS[num6][0][i] as f32;
            num2 = ((r.ai[1] as i32) - num7) as f32;
            if r.ai[0] != num5 {
                r.net_update = 1;
            }
        }
    }
    let ai0 = state.record.ai[0];
    if ai0 == -2.0 {
        let r = &mut state.record;
        r.damage = 0;
        num4 = 0;
        r.dont_take_damage = 1;
        r.ai[1] += 1.0;
        if r.ai[1] >= 32.0 {
            r.ai[1] = 0.0;
        }
        if r.ai[1] < 0.0 {
            r.ai[1] = 0.0;
        }
        hover(r, core, num);
    } else if ai0 == 0.0 {
        let r = &mut state.record;
        num4 = 3;
        r.local_ai[1] -= 0.05;
        if r.local_ai[1] < 0.0 {
            r.local_ai[1] = 0.0;
        }
        hover(r, core, num);
    } else if ai0 == 1.0 {
        num4 = 0;
        let (num8, num9) = (7i32, 4i32);
        let period = (num8 * num9) as f32;
        let r = &mut state.record;
        if num2 >= (num8 * num9 * 2) as f32 {
            r.local_ai[1] -= 0.07;
            if r.local_ai[1] < 0.0 {
                r.local_ai[1] = 0.0;
            }
        } else if num2 >= period {
            r.local_ai[1] += 0.05;
            if r.local_ai[1] > 0.75 {
                r.local_ai[1] = 0.75;
            }
            r.local_ai[0] = sweep_angle(num2, period);
            if num2 % num9 as f32 == 0.0 && input.net_mode != 1 {
                let (v4x, v4y) = (1.0 * (0.0 - num), 3.0f32);
                let (ax, ay) = to_rotation_vector2(r.local_ai[0]);
                let (v5x, v5y) = vector2_from_elipse(ax, ay, ellipse_x * r.local_ai[1], ellipse_y * r.local_ai[1]);
                let (nx, ny) = xna_normalize(v5x, v5y);
                let elen = length(ellipse_x, ellipse_y);
                let (cx, cy) = r.center();
                let (v6x, v6y) = (cx + nx * elen * 0.4 + v4x, cy + ny * elen * 0.4 + v4y);
                let (v7x, v7y) = (nx * 8.0, ny * 8.0);
                let d = rng.next_double() as f32;
                let ai = (PI * 2.0 * d - PI) / 30.0 + PI / 180.0 * num;
                command = Some(projectile(input.my_player, v6x, v6y, v7x, v7y, 452, 30, 0.0, 0.0, ai));
            }
        } else {
            r.local_ai[1] += 0.02;
            if r.local_ai[1] > 0.75 {
                r.local_ai[1] = 0.75;
            }
            r.local_ai[0] = sweep_angle(num2, period);
        }
    } else if ai0 == 2.0 {
        let r = &mut state.record;
        r.local_ai[1] -= 0.05;
        if r.local_ai[1] < 0.0 {
            r.local_ai[1] = 0.0;
        }
        let (v8x, v8y) = ((220.0 * num + core.0) + num * 100.0, (-60.0 + core.1) + -50.0);
        let (v9x, v9y) = (400.0 * num, -60.0f32);
        let (cx, cy) = r.center();
        if num2 < 30.0 {
            smooth_toward(r, v8x - cx, v8y - cy, 8.0, 0.2);
        } else if num2 < 210.0 {
            num4 = 1;
            let num12 = num2 as i32 - 30;
            if num12 % 30 == 0 && input.net_mode != 1 {
                let num13 = num12 / 30;
                let mut vx = 5.0 * num;
                let mut vy = -8.0f32;
                vx += (num13 as f32 - 3.5) * num * 3.0;
                vy += (num13 as f32 - 4.5) * 1.0;
                vx *= 1.2;
                vy *= 1.2;
                command = Some(projectile(input.my_player, cx, cy, vx, vy, 454, 40, 1.0, 0.0, r.who_am_i as f32));
            }
            let t = (num2 - 30.0) / 180.0;
            let (sx, sy) = (smooth_step(v8x, v8x + v9x, t), smooth_step(v8y, v8y + v9y, t));
            lerp_toward(r, sx - cx, sy - cy, 20.0, 0.5);
        } else if num2 < 282.0 {
            num4 = 0;
            r.velocity_x *= 0.9;
            r.velocity_y *= 0.9;
        } else if num2 < 287.0 {
            num4 = 1;
            r.velocity_x *= 0.9;
            r.velocity_y *= 0.9;
        } else if num2 < 292.0 {
            num4 = 2;
            r.velocity_x *= 0.9;
            r.velocity_y *= 0.9;
        } else if num2 < 300.0 {
            num4 = 3;
            if num2 == 292.0 && input.net_mode != 1 {
                command = Some(service(S_LAUNCH_SPHERES));
            }
            let t = 1.0 - (num2 - 270.0) / 30.0;
            let (sx, sy) = (smooth_step(v8x, v8x + v9x, t), smooth_step(v8y, v8y + v9y, t));
            lerp_toward(r, sx - cx, sy - cy, 14.0, 0.1);
        } else {
            num4 = 3;
            smooth_toward(r, v8x - cx, v8y - cy, 8.0, 0.2);
        }
    } else if ai0 == 3.0 {
        if num2 == 0.0 {
            target_closest(&mut state.record, ctx, false)?;
            state.record.net_update = 1;
        }
        let p = ctx.player(state.record.target).ok_or(NPC_ERR_TABLE)?;
        let r = &mut state.record;
        let num15 = 20.0f32;
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let (vx, vy) = (pcx + p.velocity_x * num15 - cx, pcy + p.velocity_y * num15 - cy);
        let num16 = 5;
        if num2 < num3 - 14.0 - num16 as f32 {
            r.local_ai[0] = angle_lerp(r.local_ai[0], to_rotation(vx, vy), 0.5);
            r.local_ai[1] += 0.05;
        }
        if r.local_ai[1] > 1.0 {
            r.local_ai[1] = 1.0;
        }
        if num2 == num3 - 35.0 {
            let mut c = NpcCommand::new(NPC_CMD_SOUND);
            c.ints[0] = 4;
            c.ints[1] = r.position_x as i32;
            c.ints[2] = r.position_y as i32;
            c.ints[3] = 6;
            c.floats[0] = 1.0;
            command = Some(c);
        }
        if (num2 == num3 - 14.0 || num2 == num3 - 7.0 || num2 == num3) && input.net_mode != 1 {
            let (ax, ay) = to_rotation_vector2(r.local_ai[0]);
            let (v20x, v20y) = vector2_from_elipse(ax, ay, ellipse_x * r.local_ai[1], ellipse_y * r.local_ai[1]);
            let (v21x, v21y) = (ax * 8.0, ay * 8.0);
            if command.is_some() {
                return Err(NPC_ERR_BAD_STATE); // unreachable: the sound and the bolt are 21 ticks apart
            }
            command = Some(projectile(input.my_player, cx + v20x, cy + v20y, v21x, v21y, 462, 30, 0.0, 0.0, 0.0));
        }
    }
    state.scratch[0] = num4;
    match command {
        Some(c) => wait(state, 3, c),
        None => {
            state.phase = 3;
            Ok(None)
        }
    }
}

/// `flag2` (always true): clamp the hand into its box around the core; then the frame counter.
fn tail(state: &mut NpcAiState) {
    let core = (state.scratch_f[0], state.scratch_f[1]);
    let num4 = state.scratch[0];
    let r = &mut state.record;
    let num = -(if r.ai[2] == 0.0 { 1.0f32 } else { -1.0 });
    let mut min_x = (220.0 * num + core.0) + num * 110.0;
    let mut min_y = (-60.0 + core.1) + -150.0;
    let mut max_x = min_x + num * 370.0;
    let mut max_y = min_y + 150.0;
    if min_x > max_x {
        std::mem::swap(&mut min_x, &mut max_x);
    }
    if min_y > max_y {
        std::mem::swap(&mut min_y, &mut max_y);
    }
    let (cx, cy) = r.center();
    let (px, py) = (cx + r.velocity_x, cy + r.velocity_y);
    let clamp = |v: f32, lo: f32, hi: f32| {
        let v = if v > hi { hi } else { v };
        if v < lo {
            lo
        } else {
            v
        }
    };
    let (qx, qy) = (clamp(px, min_x, max_x), clamp(py, min_y, max_y));
    if qx != px || qy != py {
        r.position_x = (qx - r.velocity_x) - r.width as f32 / 2.0;
        r.position_y = (qy - r.velocity_y) - r.height as f32 / 2.0;
    }
    let num17 = num4 * 7;
    if num17 as f64 > r.frame_counter {
        r.frame_counter += 1.0;
    }
    if (num17 as f64) < r.frame_counter {
        r.frame_counter -= 1.0;
    }
    if r.frame_counter < 0.0 {
        r.frame_counter = 0.0;
    }
    if r.frame_counter > 21.0 {
        r.frame_counter = 21.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORE: (f32, f32) = (2000.0, 1000.0);

    fn run(record: NpcRecord, input: NpcAiInput, seed: i32) -> (NpcRecord, Vec<NpcCommand>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 2000.0, position_y: 1300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 78, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 16);
            let h = if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_CORE {
                NpcHostResult { float_value: CORE.0, int_value: CORE.1.to_bits() as i32, ..NpcHostResult::default() }
            } else {
                NpcHostResult::default()
            };
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn hand(left: bool) -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: 397,
            ai_style: 78,
            who_am_i: 7,
            position_x: 1600.0,
            position_y: 900.0,
            width: 46,
            height: 66,
            ai: [0.0, 0.0, if left { 0.0 } else { 1.0 }, 3.0],
            life: 100,
            life_max: 100,
            damage: 80,
            ..NpcRecord::default()
        }
    }

    #[test]
    fn idle_hover_moves_toward_the_core_and_opens_the_hand() {
        let (r, cs) = run(hand(true), NpcAiInput::default(), 1);
        assert_eq!(cs.len(), 1);
        assert_eq!({ r.ai }[0], 0.0);
        assert_eq!({ r.ai }[1], 1.0);
        assert_eq!({ r.sprite_direction }, -1);
        assert_eq!({ r.frame_counter }, 1.0, "num4 = 3 -> frameCounter climbs toward 21");
        assert!(r.velocity_x != 0.0);
    }

    #[test]
    fn bolt_sweep_spawns_452_with_a_native_draw() {
        let mut h = hand(true);
        h.ai[0] = 1.0;
        h.ai[1] = 50.0 + 28.0 - 1.0; // num2 = 28 after the increment
        h.local_ai[1] = 0.5;
        let (r, cs) = run(h, NpcAiInput::default(), 3);
        let spawn = cs.iter().find(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).expect("452");
        assert_eq!({ spawn.ints }[0], 452);
        assert!({ spawn.floats }[6].is_finite());
        assert_eq!({ r.ai }[0], 1.0);
    }

    #[test]
    fn sphere_phase_and_launch() {
        let mut h = hand(true);
        h.ai[0] = 2.0;
        h.ai[1] = 120.0 + 30.0 - 1.0; // num2 = 30
        let (_, cs) = run(h, NpcAiInput::default(), 4);
        let spawn = cs.iter().find(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).expect("454");
        assert_eq!(({ spawn.ints }[0], { spawn.floats }[6]), (454, 7.0));
        let mut h = hand(true);
        h.ai[0] = 2.0;
        h.ai[1] = 120.0 + 292.0 - 1.0;
        let (_, cs) = run(h, NpcAiInput::default(), 4);
        assert!(cs.iter().any(|c| c.kind == NPC_CMD_SERVICE && c.ints[0] == S_LAUNCH_SPHERES));
    }

    #[test]
    fn eye_targets_sounds_and_clamps() {
        let mut h = hand(false);
        h.ai[0] = 3.0;
        h.ai[1] = 120.0 + 55.0 - 1.0; // right hand: attack 3 (90 ticks) starts at 120; num2 = 55 = 90 - 35
        h.local_ai[1] = 0.5;
        let (r, cs) = run(h, NpcAiInput::default(), 5);
        assert!(cs.iter().any(|c| c.kind == NPC_CMD_SOUND && c.ints[0] == 4 && c.ints[3] == 6));
        assert_eq!({ r.target }, 0);
        // The clamp box keeps the hand within the core's reach.
        let (cx, _) = r.center();
        assert!(cx >= CORE.0 + 330.0 - 1.0);
    }

    #[test]
    fn frame_19_pops_attached_projectiles() {
        let mut h = hand(true);
        h.frame_counter = 19.0;
        let (_, cs) = run(h, NpcAiInput::default(), 6);
        assert!(cs.iter().any(|c| c.kind == NPC_CMD_SERVICE && c.ints[0] == S_POP_ATTACHED));
    }
}
