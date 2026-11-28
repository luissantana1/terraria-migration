//! NPC AI style 120, `NPC.AI_120_HallowBoss`, the Empress of Light (pristine NPC.cs 46513; `_IsInPhase2` 46374,
//! `_IsGenuinelyEnraged` 46383, `_DoMagicEffect` 46392, `_DashTo` 47518), as a phase machine over the shared pump.
//!
//! Native: the phase / enrage flags, the projectile damages (from the NPC's `difficulty`, which the host answers), the
//! attack selection, every movement (SimpleFlyMovement, DashTo, the dash lerps), the aim of every volley and the
//! `Main.rand` draws outside dust. Host (NpcStyle120.cs): presentation 12000..=12004 (sounds, DoMagicEffect, the two
//! dust blocks, the light), services 12000..=12003 (difficulty + ShouldEmpressBeEnraged, and the three
//! `Boss_CanShootExtraAt` loops, which need `playerInteraction` and spawn the extra-player copies). Main-target
//! projectiles are SPAWN_PROJECTILE commands.
//!
//! Locals that survive a yield: extra[0] the start flags (bit 0 phase 2, bit 1 expert-or-enraged, bit 2 both, bit 3
//! enraged), extra[1] `flag5` (fade in), extra[2] `flag6` (vulnerable), extra[3..=7] the damages num6, num7, num8, num9,
//! num10; scratch_f[0..=2] per-attack values (volley loop variables, the aim kept for the extra-player loop),
//! scratch_f[3] `num16` (the contact damage multiplier).

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_SOUND: i32 = npc_family_id(120, 0); // SoundEngine.PlaySound(SoundID.Item<i1>, Center)
pub const P_MAGIC: i32 = npc_family_id(120, 1); // AI_120_HallowBoss_DoMagicEffect((f0, f1), i1, f2) (draws in C#)
pub const P_SPAWN_DUST: i32 = npc_family_id(120, 2); // the attack-0 summon dust (2 x dust 267 + clone)
pub const P_FADE_DUST: i32 = npc_family_id(120, 3); // the attack-13 despawn dust (5 x dust 267 + clone)
pub const P_LIGHT: i32 = npc_family_id(120, 4); // Lighting.AddLight(Center, Vector3.One * Opacity)

pub const S_START: i32 = npc_family_id(120, 0); // float = difficulty, bool = NPC.ShouldEmpressBeEnraged()
pub const S_EXTRA_873: i32 = npc_family_id(120, 1); // extra 873 bolts: (f0, f1) pos, (f2, f3) vel, f4 ai1, i1 dmg, i2 rotation
pub const S_EXTRA_919_SWEEP: i32 = npc_family_id(120, 2); // attack 4 extra lances: (f0, f1) dir, f2 dist, f3 ai1, i1 dmg, i2 rot
pub const S_EXTRA_919_CHASE: i32 = npc_family_id(120, 3); // attack 11 extra lances: f0 ai1, i1 dmg, i2 rot

const PI: f32 = std::f32::consts::PI;

const PH_START: u16 = 0;
const PH_SETUP: u16 = 1;
const PH_TAIL: u16 = 200;
const PH_END: u16 = 201;

#[derive(Clone, Copy)]
struct Flags {
    phase2: bool,
    hard: bool, // flag2: expert, or enraged
    both: bool, // flag3
    enraged: bool,
    num6: i32,
    num7: i32,
    num8: i32,
    num9: i32,
    num10: i32,
    num17: i32,
}

const NUM: f32 = 0.5; // fly acceleration
const NUM2: f32 = 12.0; // fly speed
const NUM3: f32 = 40.0; // fly dead zone
const NUM4: f32 = 6400.0; // give-up distance
const NUM5: i32 = 40; // attack 3 sun damage

fn flags(state: &NpcAiState) -> Flags {
    let b = state.extra[0];
    let phase2 = b & 1 != 0;
    let hard = b & 2 != 0;
    Flags {
        phase2,
        hard,
        both: b & 4 != 0,
        enraged: b & 8 != 0,
        num6: state.extra[3],
        num7: state.extra[4],
        num8: state.extra[5],
        num9: state.extra[6],
        num10: state.extra[7],
        num17: if phase2 { 15 } else { 0 } + if hard { 5 } else { 0 },
    }
}

fn is_in_phase2(r: &NpcRecord) -> bool {
    r.ai[3] == 1.0 || r.ai[3] == 3.0
}
fn is_genuinely_enraged(r: &NpcRecord) -> bool {
    r.ai[3] == 2.0 || r.ai[3] == 3.0
}

/// `GetTargetData()`: (centre, velocity), or the default target's zeros when invalid.
fn tdata(r: &NpcRecord, ctx: &NpcContext) -> (bool, f32, f32, f32, f32) {
    match target_data(r, ctx) {
        Some(t) => {
            let (x, y) = t.center();
            (true, x, y, t.vx, t.vy)
        }
        None => (false, 0.0, 0.0, 0.0, 0.0),
    }
}

/// `targetData.Invalid ? Center : targetData.Center`.
fn anchor(r: &NpcRecord, ctx: &NpcContext) -> (f32, f32) {
    let (valid, x, y, _, _) = tdata(r, ctx);
    if valid {
        (x, y)
    } else {
        r.center()
    }
}

/// `NPC.SimpleFlyMovement`.
fn simple_fly(r: &mut NpcRecord, dx: f32, dy: f32, move_speed: f32) {
    if r.velocity_x < dx {
        r.velocity_x += move_speed;
        if r.velocity_x < 0.0 && dx > 0.0 {
            r.velocity_x += move_speed;
        }
    } else if r.velocity_x > dx {
        r.velocity_x -= move_speed;
        if r.velocity_x > 0.0 && dx < 0.0 {
            r.velocity_x -= move_speed;
        }
    }
    if r.velocity_y < dy {
        r.velocity_y += move_speed;
        if r.velocity_y < 0.0 && dy > 0.0 {
            r.velocity_y += move_speed;
        }
    } else if r.velocity_y > dy {
        r.velocity_y -= move_speed;
        if r.velocity_y > 0.0 && dy < 0.0 {
            r.velocity_y -= move_speed;
        }
    }
}

/// `DirectionTo(dest).SafeNormalize(Vector2.Zero)`.
fn dir_to(r: &NpcRecord, x: f32, y: f32) -> (f32, f32) {
    let (cx, cy) = r.center();
    let (nx, ny) = normalize(x - cx, y - cy);
    safe_normalize(nx, ny, 0.0, 0.0)
}

/// `if (Distance(anchor + offset) > num3) SimpleFlyMovement(DirectionTo(...).SafeNormalize(Zero) * num2 [* mul], accel)`.
fn fly_near(r: &mut NpcRecord, ctx: &NpcContext, ox: f32, oy: f32, mul: Option<f32>, accel: f32) {
    let (ax, ay) = anchor(r, ctx);
    let (tx, ty) = (ax + ox, ay + oy);
    let (cx, cy) = r.center();
    if dist(cx, cy, tx, ty) > NUM3 {
        let (nx, ny) = dir_to(r, tx, ty);
        let (mut dx, mut dy) = (nx * NUM2, ny * NUM2);
        if let Some(m) = mul {
            dx *= m;
            dy *= m;
        }
        simple_fly(r, dx, dy, accel);
    }
}

/// `AI_120_HallowBoss_DashTo`.
fn dash_to(r: &mut NpcRecord, mut tx: f32, mut ty: f32) {
    tx += 0.0;
    ty += -300.0;
    let (cx, cy) = r.center();
    if dist(cx, cy, tx, ty) > 200.0 {
        let (nx, ny) = normalize(tx - cx, ty - cy);
        tx -= nx * 100.0;
        ty -= ny * 100.0;
    }
    let (vx, vy) = (tx - cx, ty - cy);
    let lerp_value = get_lerp_value(100.0, 600.0, len(vx, vy), true);
    let mut num = len(vx, vy);
    if num > 18.0 {
        num = 18.0;
    }
    let (sx, sy) = safe_normalize(vx, vy, 0.0, 0.0);
    let (ax, ay) = (sx * num, sy * num);
    let (bx, by) = div2(vx, vy, 6.0);
    r.velocity_x = lerp(ax, bx, lerp_value);
    r.velocity_y = lerp(ay, by, lerp_value);
}

fn magic(r: &NpcRecord, ox: f32, oy: f32, effect: i32, progress: f32) -> NpcCommand {
    let (cx, cy) = r.center();
    presentation(P_MAGIC, &[effect], &[cx + ox, cy + oy, progress])
}

/// The end of an attack: `ai[0] = 1; ai[1] = 0; netUpdate`.
fn back_to_selection(r: &mut NpcRecord) {
    r.ai[0] = 1.0;
    r.ai[1] = 0.0;
    r.net_update = 1;
}

/// The attack-4 / attack-11 lance placement around a target centre (attack 4 also backs off by 30 ticks of the
/// target's velocity): returns the spawn point and the aim rotation.
fn lance(c4x: f32, c4y: f32, tvx: f32, tvy: f32, dirx: f32, diry: f32, dist_: f32, back: bool) -> (f32, f32, f32) {
    let num87 = 90.0f32;
    let (v30x, v30y) = (c4x + tvx * num87, c4y + tvy * num87);
    let (mut v31x, mut v31y) = (c4x + dirx * dist_, c4y + diry * dist_);
    if back {
        v31x -= tvx * 30.0;
        v31y -= tvy * 30.0;
    }
    if dist(v31x, v31y, c4x, c4y) < dist_ {
        let (mut v32x, mut v32y) = (c4x - v31x, c4y - v31y);
        if v32x == 0.0 && v32y == 0.0 {
            (v32x, v32y) = (dirx, diry);
        }
        let (nx, ny) = normalize(v32x, v32y);
        v31x = c4x - nx * dist_;
        v31y = c4y - ny * dist_;
    }
    (v31x, v31y, to_rotation(v30x - v31x, v30y - v31y))
}

/// Attack 7's line geometry (no draws): (centre3, vector25, vector26, num74), or None when out of range.
fn case7_setup(r: &NpcRecord, ctx: &NpcContext, hard: bool) -> Option<(f32, f32, f32, f32, f32, f32, f32)> {
    let num71 = if hard { 40.0f32 } else { 60.0 };
    let num73 = r.ai[1] as i32 / num71 as i32;
    let mut num74 = 13.0f32;
    let mut num75 = 150.0f32;
    let mut num76 = num74 * num75;
    let (_, tx, ty, _, _) = tdata(r, ctx);
    let (mut c3x, mut c3y) = (tx, ty);
    let (cx, cy) = r.center();
    if !(dist(cx, cy, c3x, c3y) <= 3200.0) {
        return None;
    }
    let (mut v25x, mut v25y) = (0.0f32, 0.0f32);
    let (mut v26x, mut v26y) = (0.0f32, 1.0f32);
    let num77 = 0.4f32;
    let num78 = 1.4f32;
    let mut num79 = 1.0f32;
    if hard {
        num74 += 5.0;
        num75 += 50.0;
        num79 *= 1.0;
        num76 *= 0.5;
    }
    match num73 {
        0 => {
            c3x += (-num76) / 2.0 * num79;
            c3y += 0.0 * num79;
            (v25x, v25y) = (0.0, num76);
            (v26x, v26y) = (1.0, 0.0);
        }
        1 => {
            c3x += num76 / 2.0 * num79;
            c3y += num75 / 2.0 * num79;
            (v25x, v25y) = (0.0, num76);
            (v26x, v26y) = (-1.0, -0.0);
        }
        2 => {
            c3x += (-num76) * num77 * num79;
            c3y += (-num76) * num77 * num79;
            (v25x, v25y) = (num76 * num78, 0.0);
            (v26x, v26y) = (1.0, 1.0);
        }
        3 => {
            c3x += (num76 * num77 + num75 / 2.0) * num79;
            c3y += (-num76) * num77 * num79;
            (v25x, v25y) = ((-num76) * num78, 0.0);
            (v26x, v26y) = (-1.0, 1.0);
        }
        4 => {
            c3x += (-num76) * num77 * num79;
            c3y += num76 * num77 * num79;
            (v25x, v25y) = (num76 * num78, 0.0);
            (v26x, v26y) = normalize(tx - c3x, ty - c3y);
        }
        5 => {
            c3x += (num76 * num77 + num75 / 2.0) * num79;
            c3y += num76 * num77 * num79;
            (v25x, v25y) = ((-num76) * num78, 0.0);
            (v26x, v26y) = normalize(tx - c3x, ty - c3y);
        }
        _ => {}
    }
    Some((c3x, c3y, v25x, v25y, v26x, v26y, num74))
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn sound_cmd(item: i32) -> NpcCommand {
    presentation(P_SOUND, &[item], &[])
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let net_client = input.net_mode == 1;
    match state.phase {
        PH_START => return yield_cmd(state, PH_SETUP, service(S_START, &[], &[])),
        PH_SETUP => {
            let h = answer(host)?;
            let difficulty = h.float_value;
            let flag4 = h.bool_value != 0;
            let r = &mut state.record;
            let flag = is_in_phase2(r);
            let mut flag2 = input.expert_mode != 0;
            let flag3 = flag && flag2;
            if (r.life == r.life_max && flag4) && !is_genuinely_enraged(r) {
                r.ai[3] += 2.0;
            }
            let (mut num6, mut num7, mut num8, mut num9, mut num10) = (50, 70, 45, 45, 50);
            let (mut num11, mut num12, mut num13, mut num14, mut num15) = (30, 30, 30, 35, 65);
            if flag {
                num6 = 60;
                num8 = 50;
                num9 = 50;
                num10 = 60;
                num7 = 65;
                num11 = 35;
                num12 = 35;
                num13 = 35;
                num14 = 40;
                num15 = 30;
            }
            let t = get_lerp_value(1.0, 2.0, difficulty, true);
            let dmg = |n: i32, e: i32| lerp(n as f32, e as f32, t) as i32;
            num6 = dmg(num6, num11);
            num8 = dmg(num8, num12);
            num9 = dmg(num9, num13);
            num10 = dmg(num10, num14);
            num7 = dmg(num7, num15);
            if flag4 {
                num6 = 9999;
                num8 = 9999;
                num9 = 9999;
                num10 = 9999;
                num7 = 9999;
                flag2 = true;
            }
            state.extra = [flag as i32 | (flag2 as i32) << 1 | (flag3 as i32) << 2 | (flag4 as i32) << 3, 1, 1, num6, num7, num8, num9, num10];
            state.scratch_f = [0.0, 0.0, 0.0, 1.0];
            state.phase = match state.record.ai[0] as i32 {
                0 => 10,
                1 => 20,
                2 => 30,
                3 => 40,
                4 => 50,
                5 => 60,
                6 => 70,
                7 => 80,
                8 | 9 => 90,
                10 => 100,
                11 => 110,
                12 => 120,
                13 => 130,
                _ => PH_TAIL,
            };
        }
        // ---- attack 0: the summon ----
        10 => {
            let r = &mut state.record;
            if r.ai[1] == 0.0 {
                r.velocity_x = 0.0;
                r.velocity_y = 5.0;
                if !net_client {
                    let (cx, cy) = r.center();
                    return yield_cmd(state, 11, projectile(&input, cx + 0.0, cy + -80.0, 0.0, 0.0, 874, 0, 0.0, 0.0, 0.0, 0.0));
                }
            }
            state.phase = 11;
        }
        11 => {
            host.take();
            if state.record.ai[1] == 10.0 {
                return yield_cmd(state, 12, sound_cmd(161));
            }
            state.phase = 12;
        }
        12 => {
            host.take();
            let r = &mut state.record;
            r.velocity_x *= 0.95;
            r.velocity_y *= 0.95;
            if r.ai[1] > 10.0 && r.ai[1] < 150.0 {
                return yield_cmd(state, 13, presentation(P_SPAWN_DUST, &[], &[]));
            }
            state.phase = 13;
        }
        13 => {
            host.take();
            let enraged = flags(state).enraged;
            state.extra[1] = 0;
            state.extra[2] = 0;
            let r = &mut state.record;
            r.ai[1] += 1.0;
            set_opacity(r, clampf(r.ai[1] / 180.0, 0.0, 1.0));
            if r.ai[1] >= 180.0 {
                if enraged && !is_genuinely_enraged(r) {
                    r.ai[3] += 2.0;
                }
                r.ai[0] = 1.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
                target_closest(r, ctx, true)?;
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 1: dash over the target and pick the next attack ----
        20 => {
            let f = flags(state);
            let r = &mut state.record;
            let mut num34 = if f.phase2 { 20.0f32 } else { 45.0 };
            if input.get_good_world != 0 {
                num34 /= 2.0;
            }
            state.phase = PH_TAIL;
            if r.ai[1] <= 10.0 {
                if r.ai[1] == 0.0 {
                    target_closest(r, ctx, true)?;
                }
                let (valid, tx, ty, _, _) = tdata(r, ctx);
                if !valid {
                    r.ai[0] = 13.0;
                    r.ai[1] = 0.0;
                    r.ai[2] += 1.0;
                    (r.velocity_x, r.velocity_y) = div2(r.velocity_x, r.velocity_y, 4.0);
                    r.net_update = 1;
                    return Ok(None);
                }
                dash_to(r, tx, ty);
                r.net_update = 1;
            }
            if len(r.velocity_x, r.velocity_y) > 16.0 && r.ai[1] > 10.0 {
                (r.velocity_x, r.velocity_y) = div2(r.velocity_x, r.velocity_y, 2.0);
            }
            r.velocity_x *= 0.92;
            r.velocity_y *= 0.92;
            r.ai[1] += 1.0;
            if !(r.ai[1] >= num34) {
                return Ok(None);
            }
            let num35 = r.ai[2] as i32;
            let mut num36 = 2;
            let mut num37 = 0;
            let mut next = || {
                let v = num37;
                num37 += 1;
                v
            };
            let mut table: Vec<(i32, i32)> = Vec::with_capacity(11);
            if !f.phase2 {
                for v in [2, 8, 6, 8, 5, 2, 8, 4, 8, 5] {
                    table.push((next(), v));
                }
            }
            let mut num51 = -1;
            if f.phase2 {
                let a = next();
                let b = next();
                let c = next();
                if f.hard {
                    num51 = next();
                }
                let d = next();
                let e = next();
                let g = next();
                let h = next();
                let i = next();
                let j = next();
                table.extend([(a, 7), (b, 2), (c, 8), (d, 5), (e, 2), (g, 6), (g, 6), (h, 4), (i, 8), (num51, 11), (j, 12)]);
            }
            let total = num37;
            for (index, value) in table {
                if num35 % total == index {
                    num36 = value;
                }
            }
            if !f.phase2 && r.life as f32 / r.life_max as f32 <= 0.5 {
                num36 = 10;
            }
            target_closest(r, ctx, true)?;
            let (valid, tx, ty, _, _) = tdata(r, ctx);
            let mut flag12 = false;
            if is_genuinely_enraged(r) {
                if input.day_time == 0 {
                    flag12 = true;
                }
                if input.day_time != 0 && input.time >= 53400.0 {
                    flag12 = true;
                }
            }
            let (cx, cy) = r.center();
            if !valid || dist(cx, cy, tx, ty) > NUM4 || flag12 {
                num36 = 13;
            }
            if num36 == 8 && tx > cx {
                num36 = 9;
            }
            if f.hard && num36 != 5 && num36 != 12 {
                let (nx, ny) = normalize(cx - tx, cy - ty);
                let (sx, sy) = safe_normalize(nx, ny, 0.0, 0.0);
                let dir = if tx > cx { 1.0f32 } else { -1.0 };
                let (rx, ry) = rotated_by(sx, sy, (PI / 2.0 * dir) as f64);
                r.velocity_x = rx * 20.0;
                r.velocity_y = ry * 20.0;
            }
            r.ai[0] = num36 as f32;
            r.ai[1] = 0.0;
            r.ai[2] += 1.0;
            r.net_update = 1;
        }
        // ---- attack 2: the bolt spray ----
        30 => {
            if state.record.ai[1] == 0.0 {
                return yield_cmd(state, 31, sound_cmd(164));
            }
            state.phase = 31;
        }
        31 => {
            host.take();
            let r = &mut state.record;
            fly_near(r, ctx, -150.0, -250.0, None, NUM);
            if r.ai[1] < 60.0 {
                let p = get_lerp_value(0.0, 60.0, r.ai[1], true);
                let c = magic(r, -55.0, -30.0, 1, p);
                return yield_cmd(state, 32, c);
            }
            state.phase = 32;
        }
        32 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            let num91 = if f.hard { 2 } else { 3 };
            state.phase = 34;
            if (r.ai[1] as i32) % num91 == 0 && r.ai[1] < 60.0 {
                let ai3 = r.ai[1] / 60.0;
                let (mut vx, mut vy) = rotated_by(0.0, -6.0, (PI / 2.0 * next_float_direction(rng)) as f64);
                if f.both {
                    (vx, vy) = rotated_by(0.0, -10.0, (PI * 2.0 * next_float(rng)) as f64);
                }
                state.scratch_f[0] = vx;
                state.scratch_f[1] = vy;
                state.scratch_f[2] = ai3;
                if !net_client {
                    let (cx, cy) = r.center();
                    let c = projectile(&input, cx + -55.0, cy + -30.0, vx, vy, 873, f.num8, 0.0, r.target as f32, ai3, 0.0);
                    return yield_cmd(state, 33, c);
                }
            }
        }
        33 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            let num92 = (r.ai[1] / (if f.hard { 2.0 } else { 3.0 })) as i32;
            let (cx, cy) = r.center();
            let c = service(S_EXTRA_873, &[f.num8, num92 % 3], &[cx + -55.0, cy + -30.0, state.scratch_f[0], state.scratch_f[1], state.scratch_f[2]]);
            return yield_cmd(state, 34, c);
        }
        34 => {
            host.take();
            let f = flags(state);
            let r = &mut state.record;
            let num90 = 90.0 - f.num17 as f32;
            r.ai[1] += 1.0;
            if r.ai[1] >= 60.0 + num90 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 3: the sun ----
        40 => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            fly_near(r, ctx, 150.0, -250.0, None, NUM);
            if (r.ai[1] as i32) % 180 == 0 {
                let (_, tx, ty, _, _) = tdata(r, ctx);
                return yield_cmd(state, 41, projectile(&input, tx + 0.0, ty + -100.0, 0.0, 0.0, 874, NUM5, 0.0, 0.0, 0.0, 0.0));
            }
            state.phase = 41;
        }
        41 => {
            host.take();
            let r = &mut state.record;
            if r.ai[1] >= 120.0 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 4: the lance sweep ----
        50 => {
            if state.record.ai[1] == 0.0 {
                return yield_cmd(state, 51, sound_cmd(162));
            }
            state.phase = 51;
        }
        51 => {
            host.take();
            let r = &state.record;
            if r.ai[1] >= 6.0 && r.ai[1] < 54.0 {
                let p = get_lerp_value(0.0, 100.0, r.ai[1], true);
                let c = magic(r, -55.0, -20.0, 2, p);
                return yield_cmd(state, 52, c);
            }
            state.phase = 53;
        }
        52 => {
            host.take();
            let r = &state.record;
            let p = get_lerp_value(0.0, 100.0, r.ai[1], true);
            let c = magic(r, 55.0, -20.0, 4, p);
            return yield_cmd(state, 53, c);
        }
        53 => {
            host.take();
            let f = flags(state);
            let r = &mut state.record;
            fly_near(r, ctx, 0.0, -350.0, None, NUM);
            state.phase = 55;
            let num82 = if f.hard { 5 } else { 4 };
            if (r.ai[1] as i32) % 4 == 0 && r.ai[1] < 100.0 {
                let num85 = r.ai[1] as i32 / 4;
                let angle = PI / (num82 * 2) as f32 + num85 as f32 * (PI / num82 as f32) + 0.0;
                let (mut dx, mut dy) = rotated_by(1.0, 0.0, angle as f64);
                if !f.hard {
                    dx += if dx > 0.0 { 0.5 } else { -0.5 };
                }
                (dx, dy) = normalize(dx, dy);
                let num86 = if f.hard { 450.0f32 } else { 300.0 };
                let (_, tx, ty, tvx, tvy) = tdata(r, ctx);
                let (cx, cy) = r.center();
                if dist(cx, cy, tx, ty) > 2400.0 {
                    return Ok(None);
                }
                let (sx, sy) = safe_normalize(tvx, tvy, 0.0, 1.0);
                if sx * dx + sy * dy > 0.0 {
                    dx *= -1.0;
                    dy *= -1.0;
                }
                let (px, py, rot) = lance(tx, ty, tvx, tvy, dx, dy, num86, true);
                state.scratch_f[0] = dx;
                state.scratch_f[1] = dy;
                state.scratch_f[2] = num86;
                if !net_client {
                    let c = projectile(&input, px, py, 0.0, 0.0, 919, f.num6, 0.0, rot, r.ai[1] / 100.0, 0.0);
                    return yield_cmd(state, 54, c);
                }
            }
        }
        54 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            let num88 = (r.ai[1] / 4.0) as i32;
            let c = service(S_EXTRA_919_SWEEP, &[f.num6, num88 % 3], &[state.scratch_f[0], state.scratch_f[1], state.scratch_f[2], r.ai[1]]);
            return yield_cmd(state, 55, c);
        }
        55 => {
            host.take();
            let f = flags(state);
            let r = &mut state.record;
            let num81 = (20 - f.num17) as f32;
            r.ai[1] += 1.0;
            if r.ai[1] >= 100.0 + num81 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 5: the ring of bolts ----
        60 => {
            if state.record.ai[1] == 0.0 {
                return yield_cmd(state, 61, sound_cmd(163));
            }
            state.phase = 61;
        }
        61 => {
            host.take();
            let r = &state.record;
            if r.ai[1] < 42.0 {
                let p = get_lerp_value(0.0, 42.0, r.ai[1], true);
                let c = magic(r, 55.0, -30.0, 3, p);
                return yield_cmd(state, 62, c);
            }
            state.phase = 62;
        }
        62 => {
            host.take();
            let r = &mut state.record;
            fly_near(r, ctx, 0.0, -350.0, None, NUM);
            if (r.ai[1] as i32) % 42 == 0 && r.ai[1] < 42.0 {
                state.scratch_f[0] = 0.0;
                state.scratch_f[1] = PI * 2.0 * next_float(rng);
                state.phase = 63;
            } else {
                state.phase = 64;
            }
        }
        63 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            while state.scratch_f[0] < 1.0 {
                let num66 = state.scratch_f[0];
                state.scratch_f[0] += 1.0 / 13.0;
                let num64 = state.scratch_f[1];
                let (v21x, v21y) = rotated_by(0.0, 1.0, (PI / 2.0 + PI * 2.0 * num66 + num64) as f64);
                if !net_client {
                    let (cx, cy) = r.center();
                    let (v19x, v19y) = (cx + 55.0, cy + -30.0);
                    let (ox, oy) = rotated_by(v21x, v21y, -1.5707963705062866);
                    let c = projectile(&input, v19x + ox * 30.0, v19y + oy * 30.0, v21x * 8.0, v21y * 8.0, 872, f.num9, 0.0, 0.0, num66, 0.0);
                    return yield_cmd(state, 63, c);
                }
            }
            state.phase = 64;
        }
        64 => {
            let f = flags(state);
            let r = &mut state.record;
            let mut num63 = 30.0f32;
            num63 -= f.num17 as f32;
            r.ai[1] += 1.0;
            if r.ai[1] >= 42.0 + num63 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 6: the everlasting rainbow ----
        70 => {
            let r = &mut state.record;
            fly_near(r, ctx, -80.0, -500.0, Some(0.3), NUM * 0.7);
            if (r.ai[1] as i32) % 60 == 0 && r.ai[1] < 180.0 {
                state.scratch_f[0] = 0.0;
                state.phase = 71;
            } else {
                state.phase = 72;
            }
        }
        71 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            let num26 = r.ai[1] as i32 / 60;
            let (_, tx, _, _, _) = tdata(r, ctx);
            let num27 = if tx > r.center().0 { 1 } else { 0 };
            let num28 = if f.hard { 8.0f32 } else { 6.0 };
            let num29 = 1.0 / num28;
            while state.scratch_f[0] < 1.0 {
                let num30 = state.scratch_f[0];
                state.scratch_f[0] += num29;
                let num31 = (num30 + num29 * 0.5 + num26 as f32 * num29 * 0.5) % 1.0;
                let ai = PI * 2.0 * (num31 + num27 as f32);
                if !net_client {
                    let (cx, cy) = r.center();
                    let c = projectile(&input, cx + 0.0, cy + -100.0, 0.0, 0.0, 923, f.num10, 0.0, ai, r.who_am_i as f32, 0.0);
                    return yield_cmd(state, 71, c);
                }
            }
            state.phase = 72;
        }
        72 => {
            let f = flags(state);
            let r = &mut state.record;
            let num25 = (120 - f.num17) as f32;
            r.ai[1] += 1.0;
            if r.ai[1] >= 180.0 + num25 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 7: the lance walls ----
        80 => {
            let f = flags(state);
            let r = &mut state.record;
            let (num71, num72) = if f.hard { (40.0f32, 40.0 * 6.0) } else { (60.0, 60.0 * 4.0) };
            fly_near(r, ctx, 0.0, -350.0, Some(0.4), NUM);
            if (r.ai[1] as i32) as f32 % num71 == 0.0 && r.ai[1] < num72 {
                return yield_cmd(state, 81, sound_cmd(162));
            }
            state.phase = 83;
        }
        81 => {
            host.take();
            let _ = next_float(rng);
            let f = flags(state);
            if case7_setup(&state.record, ctx, f.hard).is_some() {
                state.scratch_f[0] = 0.0;
                state.phase = 82;
            } else {
                state.phase = 83;
            }
        }
        82 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            let (c3x, c3y, v25x, v25y, v26x, v26y, num74) = case7_setup(r, ctx, f.hard).ok_or(NPC_ERR_BAD_STATE)?;
            let (_, tx, ty, tvx, tvy) = tdata(r, ctx);
            while state.scratch_f[0] <= 1.0 {
                let num80 = state.scratch_f[0];
                state.scratch_f[0] += 1.0 / num74;
                let (ox, oy) = (c3x + v25x * (num80 - 0.5), c3y + v25y * (num80 - 0.5));
                let (mut v3x, mut v3y) = (v26x, v26y);
                if f.hard {
                    let (v27x, v27y) = (tvx * 20.0 * num80, tvy * 20.0 * num80);
                    let (vx, vy) = normalize(tx + v27x - ox, ty + v27y - oy);
                    let (lx, ly) = (lerp(v26x, vx, 0.75), lerp(v26y, vy, 0.75));
                    (v3x, v3y) = safe_normalize(lx, ly, 0.0, 1.0);
                }
                if !net_client {
                    let c = projectile(&input, ox, oy, 0.0, 0.0, 919, f.num7, 0.0, to_rotation(v3x, v3y), num80, 0.0);
                    return yield_cmd(state, 82, c);
                }
            }
            state.phase = 83;
        }
        83 => {
            host.take();
            let f = flags(state);
            let r = &mut state.record;
            let (mut num70, num72) = if f.hard { (40.0f32, 40.0 * 6.0) } else { (20.0, 60.0 * 4.0) };
            num70 -= f.num17 as f32;
            r.ai[1] += 1.0;
            if r.ai[1] >= num72 + num70 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attacks 8 / 9: the sun dance dash ----
        90 => {
            let r = &state.record;
            state.extra[2] = (!(r.ai[1] >= 6.0) || !(r.ai[1] <= 40.0)) as i32;
            let p = get_lerp_value(40.0, 90.0, r.ai[1], true);
            let c = magic(r, 0.0, 0.0, 5, p);
            return yield_cmd(state, 91, c);
        }
        91 => {
            host.take();
            let r = &mut state.record;
            let num33 = if r.ai[0] != 8.0 { 1 } else { -1 };
            if r.ai[1] <= 40.0 {
                if r.ai[1] == 20.0 {
                    return yield_cmd(state, 92, sound_cmd(160));
                }
                state.phase = 92;
            } else {
                if r.ai[1] <= 90.0 {
                    r.velocity_x = lerp(r.velocity_x, (num33 * 50) as f32, 0.05);
                    r.velocity_y = lerp(r.velocity_y, 0.0, 0.05);
                    if r.ai[1] == 90.0 {
                        r.velocity_x *= 0.7;
                        r.velocity_y *= 0.7;
                    }
                    state.scratch_f[3] *= 1.5;
                } else {
                    r.velocity_x *= 0.92;
                    r.velocity_y *= 0.92;
                }
                state.phase = 93;
            }
        }
        92 => {
            host.take();
            let r = &mut state.record;
            let num33 = if r.ai[0] != 8.0 { 1 } else { -1 };
            let (ax, ay) = anchor(r, ctx);
            let (dx, dy) = (ax + (num33 * -550) as f32, ay + 0.0);
            let (nx, ny) = dir_to(r, dx, dy);
            simple_fly(r, nx * NUM2, ny * NUM2, NUM * 2.0);
            if r.ai[1] == 40.0 {
                r.velocity_x *= 0.3;
                r.velocity_y *= 0.3;
            }
            state.phase = 93;
        }
        93 => {
            let f = flags(state);
            let r = &mut state.record;
            let num32 = (20 - f.num17) as f32;
            r.ai[1] += 1.0;
            if r.ai[1] >= 90.0 + num32 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 10: the phase-2 transition ----
        100 => {
            if state.record.ai[1] == 0.0 {
                return yield_cmd(state, 101, sound_cmd(161));
            }
            state.phase = 101;
        }
        101 => {
            host.take();
            let f = flags(state);
            let r = &mut state.record;
            let num94 = (20 - f.num17) as f32;
            state.extra[2] = (!(r.ai[1] >= 30.0) || !(r.ai[1] <= 170.0)) as i32;
            r.velocity_x *= 0.95;
            r.velocity_y *= 0.95;
            if r.ai[1] == 90.0 {
                if r.ai[3] == 0.0 {
                    r.ai[3] = 1.0;
                }
                if r.ai[3] == 2.0 {
                    r.ai[3] = 3.0;
                }
                let (_, tx, ty, _, _) = tdata(r, ctx);
                set_center(r, tx + 0.0, ty + -250.0);
                r.net_update = 1;
            }
            r.ai[1] += 1.0;
            if r.ai[1] >= 180.0 + num94 {
                r.ai[0] = 1.0;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.net_update = 1;
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 11: the chasing lances ----
        110 => {
            if state.record.ai[1] == 0.0 {
                return yield_cmd(state, 111, sound_cmd(162));
            }
            state.phase = 111;
        }
        111 => {
            host.take();
            let r = &state.record;
            if r.ai[1] >= 6.0 && r.ai[1] < 54.0 {
                let p = get_lerp_value(0.0, 100.0, r.ai[1], true);
                let c = magic(r, -55.0, -20.0, 2, p);
                return yield_cmd(state, 112, c);
            }
            state.phase = 113;
        }
        112 => {
            host.take();
            let r = &state.record;
            let p = get_lerp_value(0.0, 100.0, r.ai[1], true);
            let c = magic(r, 55.0, -20.0, 4, p);
            return yield_cmd(state, 113, c);
        }
        113 => {
            host.take();
            let f = flags(state);
            let r = &mut state.record;
            fly_near(r, ctx, 0.0, -350.0, None, NUM);
            state.phase = 115;
            if (r.ai[1] as i32) % 3 == 0 && r.ai[1] < 100.0 {
                let (_, tx, ty, tvx, tvy) = tdata(r, ctx);
                let (vx, vy) = safe_normalize(-tvx, -tvy, -0.0, -1.0);
                let num60 = 100.0f32;
                let (cx, cy) = r.center();
                if dist(cx, cy, tx, ty) > 2400.0 {
                    return Ok(None);
                }
                let (px, py, rot) = lance(tx, ty, tvx, tvy, vx, vy, num60, false);
                if !net_client {
                    let c = projectile(&input, px, py, 0.0, 0.0, 919, f.num6, 0.0, rot, r.ai[1] / 100.0, 0.0);
                    return yield_cmd(state, 114, c);
                }
            }
        }
        114 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            let num62 = (r.ai[1] / 3.0) as i32;
            let c = service(S_EXTRA_919_CHASE, &[f.num6, num62 % 3], &[r.ai[1]]);
            return yield_cmd(state, 115, c);
        }
        115 => {
            host.take();
            let f = flags(state);
            let r = &mut state.record;
            let num58 = (20 - f.num17) as f32;
            r.ai[1] += 1.0;
            if r.ai[1] >= 100.0 + num58 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 12: the spiral ----
        120 => {
            let r = &mut state.record;
            if r.ai[1] == 0.0 {
                r.velocity_x = 0.0;
                r.velocity_y = -12.0;
                return yield_cmd(state, 121, sound_cmd(165));
            }
            state.phase = 121;
        }
        121 => {
            host.take();
            let r = &mut state.record;
            r.velocity_x *= 0.95;
            r.velocity_y *= 0.95;
            let flag11 = r.ai[1] < 60.0 && r.ai[1] >= 10.0;
            if flag11 {
                let p = get_lerp_value(0.0, 60.0, r.ai[1], true);
                let c = magic(r, -55.0, -30.0, 1, p);
                return yield_cmd(state, 122, c);
            }
            state.phase = 122;
        }
        122 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            let flag11 = r.ai[1] < 60.0 && r.ai[1] >= 10.0;
            let num22 = if f.hard { 4 } else { 6 };
            let num23 = (r.ai[1] - 10.0) / 50.0;
            state.phase = 124;
            if (r.ai[1] as i32) % num22 == 0 && flag11 {
                let (vx, vy) = rotated_by(0.0, -20.0, (PI * 2.0 * num23) as f64);
                state.scratch_f[0] = vx;
                state.scratch_f[1] = vy;
                state.scratch_f[2] = num23;
                if !net_client {
                    let (cx, cy) = r.center();
                    let c = projectile(&input, cx + -55.0, cy + -30.0, vx, vy, 873, f.num8, 0.0, r.target as f32, num23, 0.0);
                    return yield_cmd(state, 123, c);
                }
            }
        }
        123 => {
            host.take();
            let f = flags(state);
            let r = &state.record;
            let num22 = if f.hard { 4.0f32 } else { 6.0 };
            let num24 = (r.ai[1] % num22) as i32;
            let (cx, cy) = r.center();
            let c = service(S_EXTRA_873, &[f.num8, num24 % 3], &[cx + -55.0, cy + -30.0, state.scratch_f[0], state.scratch_f[1], state.scratch_f[2]]);
            return yield_cmd(state, 124, c);
        }
        124 => {
            host.take();
            let f = flags(state);
            let r = &mut state.record;
            let num21 = 90.0 - f.num17 as f32;
            r.ai[1] += 1.0;
            if r.ai[1] >= 60.0 + num21 {
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        // ---- attack 13: give up and despawn ----
        130 => {
            let r = &mut state.record;
            if r.ai[1] == 0.0 {
                r.velocity_x = 0.0;
                r.velocity_y = -7.0;
                return yield_cmd(state, 131, sound_cmd(165));
            }
            state.phase = 131;
        }
        131 => {
            host.take();
            let r = &mut state.record;
            r.velocity_x *= 0.95;
            r.velocity_y *= 0.95;
            target_closest(r, ctx, true)?;
            let (valid, tx, ty, _, _) = tdata(r, ctx);
            state.extra[1] = 0;
            let mut flag7 = false;
            let mut flag8 = false;
            if is_genuinely_enraged(r) {
                if input.day_time == 0 {
                    flag8 = true;
                }
                if input.day_time != 0 && input.time >= 53400.0 {
                    flag8 = true;
                }
            }
            flag7 |= flag8;
            if !flag7 {
                let (cx, cy) = r.center();
                flag7 |= !valid || dist(cx, cy, tx, ty) > NUM4;
            }
            let dir = if flag7 { 1 } else { -1 };
            r.alpha = (r.alpha + dir * 5).clamp(0, 255);
            return yield_cmd(state, 132, presentation(P_FADE_DUST, &[], &[]));
        }
        132 => {
            host.take();
            let r = &mut state.record;
            let flag10 = r.alpha == 0 || r.alpha == 255;
            r.ai[1] += 1.0;
            if r.ai[1] >= 20.0 && flag10 {
                if r.alpha == 255 {
                    r.active = 0;
                    if !net_client {
                        let me = r.who_am_i;
                        return yield_cmd(state, PH_END, net_send(23, me));
                    }
                    return finish(state);
                }
                back_to_selection(r);
            }
            state.phase = PH_TAIL;
        }
        PH_TAIL => {
            host.take();
            let f = flags(state);
            let (flag5, flag6, num16) = (state.extra[1] != 0, state.extra[2] != 0, state.scratch_f[3]);
            let r = &mut state.record;
            r.dont_take_damage = (!flag6) as u8;
            r.damage = (r.def_damage as f32 * num16) as i32;
            if f.enraged {
                r.damage = 9999;
            }
            if f.phase2 {
                r.defense = (r.def_defense as f32 * 1.2) as i32;
            } else {
                r.defense = r.def_defense;
            }
            r.local_ai[0] += 1.0;
            if r.local_ai[0] >= 44.0 {
                r.local_ai[0] = 0.0;
            }
            if flag5 {
                r.alpha = (r.alpha - 5).clamp(0, 255);
            }
            return yield_cmd(state, PH_END, presentation(P_LIGHT, &[], &[]));
        }
        PH_END => {
            host.take();
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    fn host(c: &NpcCommand, _: &mut NpcRecord) -> (i32, f32, bool) {
        if c.kind == NPC_CMD_SERVICE && { c.ints }[0] == S_START {
            (0, 2.0, false)
        } else {
            (0, 0.0, false)
        }
    }

    fn empress(ai: [f32; 4]) -> NpcRecord {
        let mut r = npc(636, 120, 500.0, 300.0, 100, 100);
        r.ai = ai;
        r.def_damage = 80;
        r.def_defense = 50;
        r.life = 70000;
        r.life_max = 70000;
        r.who_am_i = 3;
        r
    }

    #[test]
    fn summon_spawns_the_marker_and_fades_in() {
        let w = world(600.0, 900.0);
        let (out, cmds) = run(120, empress([0.0; 4]), &w, 1, host).unwrap();
        let k = kinds(&cmds);
        assert_eq!(k[0], (NPC_CMD_SERVICE, S_START));
        assert_eq!(k[1].0, NPC_CMD_SPAWN_PROJECTILE);
        assert_eq!(*k.last().unwrap(), (NPC_CMD_PRESENTATION, P_LIGHT));
        assert_eq!({ out.ai[1] }, 1.0);
        assert_eq!({ out.dont_take_damage }, 1);
        assert_eq!({ out.velocity_y }, 5.0 * 0.95);
    }

    #[test]
    fn selection_dashes_then_picks_an_attack() {
        let w = world(600.0, 900.0);
        let (out, _) = run(120, empress([1.0, 0.0, 0.0, 0.0]), &w, 1, host).unwrap();
        assert_eq!({ out.ai[1] }, 1.0);
        assert!({ out.velocity_y } > 0.0 || { out.velocity_x } != 0.0, "dashing");
        let (out, _) = run(120, empress([1.0, 44.0, 1.0, 0.0]), &w, 1, host).unwrap();
        assert_eq!(({ out.ai[0] }, { out.ai[1] }, { out.ai[2] }), (8.0 + 1.0, 0.0, 2.0), "slot 1: dash attack, target to the right");
    }

    #[test]
    fn volleys_spawn_one_projectile_per_step() {
        let w = world(600.0, 900.0);
        // attack 5 at ai[1] == 0: sound, magic, then 13 bolts.
        let (_, cmds) = run(120, empress([5.0, 0.0, 0.0, 0.0]), &w, 1, host).unwrap();
        let shots = cmds.iter().filter(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).count();
        assert_eq!(shots, 13);
        // attack 6 at ai[1] == 0 (classic): 6 rainbows.
        let (_, cmds) = run(120, empress([6.0, 0.0, 0.0, 0.0]), &w, 1, host).unwrap();
        assert_eq!(cmds.iter().filter(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).count(), 6);
        // attack 7 at ai[1] == 0: 14 lances (0..=1 step 1/13).
        let (_, cmds) = run(120, empress([7.0, 0.0, 0.0, 0.0]), &w, 1, host).unwrap();
        assert!(cmds.iter().filter(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).count() >= 13);
        // attack 2 at ai[1] == 0: one bolt plus the extra-player service.
        let (_, cmds) = run(120, empress([2.0, 0.0, 0.0, 0.0]), &w, 1, host).unwrap();
        assert!(kinds(&cmds).contains(&(NPC_CMD_SERVICE, S_EXTRA_873)));
        // attack 4 at ai[1] == 0.
        let (_, cmds) = run(120, empress([4.0, 0.0, 0.0, 0.0]), &w, 1, host).unwrap();
        assert!(kinds(&cmds).contains(&(NPC_CMD_SERVICE, S_EXTRA_919_SWEEP)));
        for a in [3.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0] {
            for t in [0.0, 20.0, 40.0, 90.0] {
                run(120, empress([a, t, 0.0, 0.0]), &w, 1, host).unwrap();
            }
        }
    }

    #[test]
    fn despawns_when_the_target_is_gone() {
        let mut w = world(600.0, 900.0);
        w.players[0].dead = 1;
        let mut r = empress([13.0, 30.0, 0.0, 0.0]);
        r.alpha = 250;
        let (out, cmds) = run(120, r, &w, 1, host).unwrap();
        assert_eq!({ out.active }, 0);
        assert_eq!({ cmds.last().unwrap().kind }, NPC_CMD_NET_SEND);
    }
}
