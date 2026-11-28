//! NPC AI style 75 (pristine NPC.cs 35872, inline in `AI()`): riders and mounted parts -- the Scutlix gunner (390 on
//! 391), the Martian drone rider (416 on 415), the Martian Saucer's core (392), turrets (393) and cannons (394) on its
//! body (395), and the pirate ship cannons (492 on 491).
//!
//! The mount is another NPC: its peer row is repacked by the host before it is read (service 7500), and the fields the
//! peer table does not carry come back from services 7500/7501. Writes to the mount or to the saucer's children run in
//! the host (service 7503).
//!
//! Phases:
//!   0  390/416 first tick: spawn the mount (SPAWN_NPC) -> 1 (ai[0] = new index).
//!   2  repack the mount (service 7500: timeLeft, scale, spriteDirection) -> 3.
//!   3  mount alive and of the right type: its rotation and gfxOffY (service 7501) -> 4; otherwise 390/416
//!      Transform (service 7506) or `life = 0` + HitEffect (service 7505) then `active = false`; done.
//!   4  the attach offset; the saucer core asks its children (service 7502) -> 5.
//!   5  the core's mount commands (service 7503, not a client) -> 7.
//!   7  attach to the mount, then per type: 390 aim / shot (SPAWN_PROJECTILE 438), 492 aim / shot (240), 394 and 393
//!      volleys (damage service 7504 -> 8 / 10, shots 448 / 449, sounds 7500 / 7501), 392 -> 12.
//!   12..18  392: the deathray (447), the four spray emitters (450) and their dust (presentation 7502).
//!
//! Presentation 7500 `SoundID.Item39` at Center; 7501 `SoundID.Item12` at Center; 7502 the core's emitter dust i1
//! (0..3; draws in C#).
//! Services: 7500 repack `Main.npc[i1]`, int = timeLeft, float = scale, bool = spriteDirection + 1; 7501 float =
//! rotation, int = bits of gfxOffY; 7502 int bit k = `Main.npc[(int)localAI[k]]` active and of type 393 (k < 2) or
//! 394; 7503 i1 = mount, i2 bit0 = mark the live children `netUpdate`, bit1 = set the mount's ai to (i3, 0, 0, 0) +
//! netUpdate, then repack the mount; 7504 int = `GetAttackDamage_ForProjectiles(f0, f1)`; 7505 `HitEffect()`; 7506
//! `Transform(i1)`.

use super::ai_006::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_ITEM39: i32 = npc_family_id(75, 0);
pub const P_ITEM12: i32 = npc_family_id(75, 1);
pub const P_CORE_DUST: i32 = npc_family_id(75, 2);
pub const S_MOUNT: i32 = npc_family_id(75, 0);
pub const S_MOUNT_POSE: i32 = npc_family_id(75, 1);
pub const S_CHILDREN: i32 = npc_family_id(75, 2);
pub const S_MOUNT_WRITE: i32 = npc_family_id(75, 3);
pub const S_DAMAGE: i32 = npc_family_id(75, 4);
pub const S_HIT_EFFECT: i32 = npc_family_id(75, 5);
pub const S_TRANSFORM: i32 = npc_family_id(75, 6);

const PH_START: u16 = 0;
const PH_SPAWNED: u16 = 1;
const PH_MOUNT: u16 = 2;
const PH_MOUNT_ANS: u16 = 3;
const PH_POSE_ANS: u16 = 4;
const PH_CHILDREN_ANS: u16 = 5;
const PH_COMMON: u16 = 7;
const PH_394_SHOT: u16 = 8;
const PH_SOUND39: u16 = 9;
const PH_393_SHOT: u16 = 10;
const PH_SOUND12: u16 = 11;
const PH_392_A: u16 = 12;
const PH_392_A_SHOT: u16 = 13;
const PH_392_B: u16 = 15;
const PH_392_EMIT: u16 = 16;
const PH_392_EMIT_DMG: u16 = 17;
const PH_392_DUST: u16 = 18;
const PH_ORPHAN_HIT: u16 = 20;

const PI_OVER_4_D: f64 = 0.7853981852531433;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn mount_type(t: i32) -> Option<i32> {
    match t {
        390 => Some(391),
        416 => Some(415),
        392..=394 => Some(395),
        492 => Some(491),
        _ => None,
    }
}

/// `Main.npc[ai[0]]`. Index 200 (`NewNPC` found no free slot) is pristine's inactive dummy NPC, so the rider is orphaned.
fn mount(state: &NpcAiState, ctx: &NpcContext) -> Result<NpcPeer, i32> {
    let i = state.record.ai[0] as i32;
    match ctx.npc(i) {
        Some(n) => Ok(*n),
        None if i == 200 => Ok(NpcPeer::default()),
        None => Err(NPC_ERR_TABLE),
    }
}

/// Saved mount fields: scratch[1] timeLeft, scratch[2] spriteDirection, scratch_f[0] scale, [1] rotation, [2] gfxOffY.
fn m_time_left(s: &NpcAiState) -> i32 {
    s.scratch[1]
}
fn m_sprite_dir(s: &NpcAiState) -> i32 {
    s.scratch[2]
}

fn next_double(rng: &mut UnifiedRandom) -> f64 {
    rng.next_double()
}

/// `!= 1 && != -1 && != -2` on the mount's ai[0] (flag83/84/86).
fn mount_attacking(n: &NpcPeer) -> bool {
    n.active != 0 && n.npc_type == 395 && n.ai[0] != 1.0 && n.ai[0] != -1.0 && n.ai[0] != -2.0
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            let t = r.npc_type;
            if (t == 390 || t == 416) && r.local_ai[0] == 0.0 && input.net_mode != 1 {
                r.local_ai[0] = 1.0;
                let (cx, cy) = r.center();
                let w = r.who_am_i;
                let ty = if t == 390 { 391 } else { 415 };
                return yield_cmd(state, PH_SPAWNED, spawn_npc(cx as i32, cy as i32, ty, w, [0.0; 4], 255));
            }
            goto(state, PH_MOUNT)
        }
        PH_SPAWNED => {
            let h = answer(host)?;
            let r = &mut state.record;
            r.ai[0] = h.int_value as f32;
            r.net_update = 1;
            goto(state, PH_MOUNT)
        }
        PH_MOUNT => {
            if mount_type(state.record.npc_type).is_none() {
                return orphan(state);
            }
            let i = state.record.ai[0] as i32;
            yield_cmd(state, PH_MOUNT_ANS, service(S_MOUNT, &[i], &[]))
        }
        PH_MOUNT_ANS => {
            let h = answer(host)?;
            state.scratch[1] = h.int_value;
            state.scratch[2] = h.bool_value as i32 - 1;
            state.scratch_f[0] = h.float_value;
            let n = mount(state, ctx)?;
            let want = mount_type(state.record.npc_type).ok_or(NPC_ERR_BAD_STATE)?;
            if n.active == 0 || n.npc_type != want {
                return orphan(state);
            }
            let i = state.record.ai[0] as i32;
            yield_cmd(state, PH_POSE_ANS, service(S_MOUNT_POSE, &[i], &[]))
        }
        PH_POSE_ANS => {
            let h = answer(host)?;
            state.scratch_f[1] = h.float_value;
            state.scratch_f[2] = bits_f(h.int_value);
            let r = &mut state.record;
            discourage_despawn(r, 60);
            if r.npc_type == 392 {
                r.rotation = state.scratch_f[1];
                let l = r.local_ai;
                let ids = [l[0] as i32, l[1] as i32, l[2] as i32, l[3] as i32];
                return yield_cmd(state, PH_CHILDREN_ANS, service(S_CHILDREN, &ids, &[]));
            }
            goto(state, PH_COMMON)
        }
        PH_CHILDREN_ANS => {
            let bits = answer(host)?.int_value;
            state.extra[2] = bits;
            if input.net_mode == 1 {
                return goto(state, PH_COMMON);
            }
            let n = mount(state, ctx)?;
            let mut flag82 = !(n.ai[0] >= 1.0 || n.ai[0] < 0.0);
            if flag82 && bits & 0xf != 0 {
                flag82 = false;
            }
            let mut what = 0;
            if n.ai[3] % 200.0 == 0.0 && n.ai[0] != 1.0 {
                what |= 1;
                state.record.net_update = 1;
            }
            let mode = if input.expert_mode != 0 { 1 } else { 3 };
            if flag82 {
                what |= 2;
            }
            if what != 0 {
                let i = state.record.ai[0] as i32;
                return yield_cmd(state, PH_COMMON, service(S_MOUNT_WRITE, &[i, what, mode], &[]));
            }
            goto(state, PH_COMMON)
        }
        PH_COMMON => common(state, ctx, rng),
        PH_394_SHOT => {
            let damage = answer(host)?.int_value;
            let r = &state.record;
            let num1121 = if r.ai[1] == 1.0 { 1 } else { -1 } as f32;
            let (sx, sy) = rotated_by(num1121 * 1.0, num1121 * 0.0, (next_double(rng) - 0.5) * PI_OVER_4_D);
            let (sx, sy) = (sx * 8.0, sy * 8.0);
            let (cx, cy) = r.center();
            let (px, py) = (num1121 * 1.0 * 36.0 + cx + 0.0 * 8.0, num1121 * 0.0 * 36.0 + cy + 1.0 * 8.0);
            yield_cmd(state, PH_SOUND39, projectile(px, py, sx, sy, 448, damage, 0.0, input.my_player, [0.0, 20.0, 0.0]))
        }
        PH_SOUND39 => yield_cmd(state, PH_FINISH, presentation(P_ITEM39, &[], &[])),
        PH_393_SHOT => {
            let damage = answer(host)?.int_value;
            let r = &state.record;
            let (vx, vy) = rot_vec(r.ai[2]);
            let (sx, sy) = rotated_by(vx, vy, (next_double(rng) - 0.5) * PI_OVER_4_D / 3.0);
            let (sx, sy) = (sx * 16.0, sy * 16.0);
            let (cx, cy) = r.center();
            yield_cmd(state, PH_SOUND12, projectile(cx + sx * 1.0, cy + sy * 1.0, sx, sy, 449, damage, 0.0, input.my_player, [0.0; 3]))
        }
        PH_SOUND12 => yield_cmd(state, PH_FINISH, presentation(P_ITEM12, &[], &[])),
        PH_392_A => {
            let n = mount(state, ctx)?;
            let flag86 = mount_attacking(&n);
            let a3 = state.record.ai[3];
            let (num1154, num1155) = (20.0f32, 240.0f32);
            if a3 >= num1154 && a3 < num1154 + num1155 && n.ai[0] == 0.0 && flag86 && a3 - num1154 == 0.0 {
                if input.net_mode != 1 {
                    return yield_cmd(state, PH_392_A_SHOT, service(S_DAMAGE, &[], &[50.0, 50.0]));
                }
                return yield_cmd(state, PH_392_B, presentation(P_ITEM12, &[], &[]));
            }
            goto(state, PH_392_B)
        }
        PH_392_A_SHOT => {
            let damage = answer(host)?.int_value;
            let r = &state.record;
            let (cx, cy) = r.center();
            let ai0 = (r.who_am_i + 1) as f32;
            state.phase = PH_392_B;
            let c = projectile(cx, cy, 0.0, 0.0, 447, damage, 0.0, input.my_player, [ai0, 0.0, 0.0]);
            // Then the sound: a second yield from the next phase.
            state.extra[0] = -1;
            yield_cmd(state, PH_392_B, c)
        }
        PH_392_B => {
            if state.extra[0] == -1 {
                // After the deathray shot: its sound first.
                state.extra[0] = 0;
                return yield_cmd(state, PH_392_B, presentation(P_ITEM12, &[], &[]));
            }
            let n = mount(state, ctx)?;
            let a3 = state.record.ai[3];
            let mut flag87 = false;
            let (mut max4, mut max5) = (1000, 1000);
            if n.ai[0] == 2.0 {
                flag87 = true;
                max5 = 120;
                max4 = 120;
            }
            if !flag87 {
                flag87 = a3 >= 280.0 && a3 < 280.0 + 120.0;
                if flag87 {
                    max5 = 90;
                    max4 = 60;
                }
            }
            if !flag87 {
                flag87 = a3 >= 440.0 && a3 < 440.0 + 140.0;
                if flag87 {
                    max5 = 60;
                    max4 = 90;
                }
            }
            let gate = mount_attacking(&n) && flag87;
            state.extra[0] = 0; // emitter index
            state.extra[1] = 0; // damage known
            state.extra[4] = 0; // emitter stage
            state.extra[5] = max4;
            state.extra[6] = max5;
            state.extra[7] = gate as i32;
            goto(state, PH_392_EMIT)
        }
        PH_392_EMIT => emit(state, rng, None),
        PH_392_EMIT_DMG => {
            let damage = answer(host)?.int_value;
            state.extra[1] = 1;
            state.extra[3] = damage;
            emit(state, rng, Some(damage))
        }
        PH_392_DUST => {
            // extra[0]: the dust emitter index (0..3).
            while state.extra[0] < 4 {
                let k = state.extra[0];
                state.extra[0] += 1;
                let alive = state.extra[2] & (1 << k) != 0;
                if !alive && draw_max(rng, 8)? == 0 {
                    return yield_cmd(state, PH_392_DUST, presentation(P_CORE_DUST, &[k], &[]));
                }
            }
            finish(state)
        }
        PH_ORPHAN_HIT => {
            state.record.active = 0;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `num1120 == -1`: 390 / 416 turn into their unmounted forms, everything else dies.
fn orphan(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    match state.record.npc_type {
        390 => yield_cmd(state, PH_FINISH, service(S_TRANSFORM, &[382], &[])),
        416 => yield_cmd(state, PH_FINISH, service(S_TRANSFORM, &[518], &[])),
        _ => {
            state.record.life = 0;
            yield_cmd(state, PH_ORPHAN_HIT, service(S_HIT_EFFECT, &[], &[]))
        }
    }
}

/// `NPC.DiscourageDespawn`.
fn discourage_despawn(r: &mut NpcRecord, t: i32) {
    if r.time_left < t {
        r.time_left = t;
    }
    r.despawn_encouraged = 0;
}

fn common(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let n = mount(state, ctx)?;
    let (scale, rot, gfx) = (state.scratch_f[0], state.scratch_f[1], state.scratch_f[2]);
    let sprite = m_sprite_dir(state);
    let time_left = m_time_left(state);
    let r = &mut state.record;
    let t = r.npc_type;
    let mut num1121 = 0;
    let (vx, vy) = match t {
        390 => (0.0 * -14.0, -14.0),
        416 => ((-sprite * 10) as f32, -30.0),
        392 => {
            let (x, y) = (0.0 * 2.0 * scale, 2.0 * scale);
            r.rotation = rot;
            rotated_by(x, y, rot as f64)
        }
        393 => {
            let s = if r.ai[1] == 1.0 { 1.0f32 } else { -1.0 };
            let (x, y) = ((0.0 * 29.0 + s * 60.0) * scale, 29.0 * scale);
            r.rotation = rot;
            rotated_by(x, y, rot as f64)
        }
        394 => {
            let s = if r.ai[1] == 1.0 { 1.0f32 } else { -1.0 };
            let (x, y) = ((0.0 * -13.0 + s * 49.0) * scale, (-13.0 + 0.0 * 49.0) * scale);
            r.rotation = rot;
            num1121 = if r.ai[1] == 1.0 { 1 } else { -1 };
            rotated_by(x, y, rot as f64)
        }
        _ => {
            // 492
            let side = if sprite != 1 { 1.0f32 } else { -1.0 };
            let (x, y) = ((-122.0 + 68.0 * r.ai[1]) * side * scale, -6.0 * scale);
            r.rotation = rot;
            rotated_by(x, y, rot as f64)
        }
    };
    r.velocity_x = 0.0;
    r.velocity_y = 0.0;
    let (ncx, ncy) = n.center();
    r.position_x = ncx;
    r.position_y = ncy;
    r.position_x -= (r.width / 2) as f32;
    r.position_y -= (r.height / 2) as f32;
    r.position_x += vx;
    r.position_y += vy;
    r.gfx_off_y = gfx;
    r.direction = n.direction;
    r.sprite_direction = if num1121 == 0 { sprite } else { num1121 };
    match t {
        390 => {
            r.time_left = time_left;
            r.velocity_x = n.velocity_x;
            r.velocity_y = n.velocity_y;
            r.target = n.target;
            if r.ai[1] < 60.0 {
                r.ai[1] += 1.0;
            }
            if r.just_hit != 0 {
                r.ai[1] = -30.0;
            }
            let p = target_player(r, ctx)?;
            if can_hit_player(r, p)? {
                let (pcx, pcy) = p.center();
                let (cx, cy) = r.center();
                let (dx, dy) = (pcx - cx, pcy - cy);
                let (nx, ny) = normalize(dx, dy);
                if len(dx, dy) < 700.0 {
                    if r.ai[1] == 60.0 && sign(dx) == r.direction {
                        r.ai[1] = -60.0;
                        let (ox, oy) = (cx - 0.0 * 4.0, cy - 1.0 * 4.0);
                        let (mut x, mut y) = (pcx - ox, pcy - oy);
                        x += draw_range(rng, -50, 51)? as f32;
                        y += draw_range(rng, -50, 51)? as f32;
                        x *= draw_range(rng, 80, 121)? as f32 * 0.01;
                        y *= draw_range(rng, 80, 121)? as f32 * 0.01;
                        (x, y) = normalize(x, y);
                        if x.is_nan() || y.is_nan() {
                            (x, y) = (-0.0, -1.0);
                        }
                        r.net_update = 1;
                        return yield_cmd(state, PH_FINISH, projectile(ox, oy, x * 7.0, y * 7.0, 438, 30, 0.0, input.my_player, [0.0; 3]));
                    }
                    let num1143 = r.ai[2];
                    r.velocity_x *= 0.5;
                    r.ai[2] = 3.0;
                    if ny.abs() > nx.abs() * 2.0 {
                        r.ai[2] = if ny > 0.0 { 1.0 } else { 5.0 };
                    } else if nx.abs() > ny.abs() * 2.0 {
                        r.ai[2] = 3.0;
                    } else if ny > 0.0 {
                        r.ai[2] = 2.0;
                    } else {
                        r.ai[2] = 4.0;
                    }
                    if r.ai[2] != num1143 {
                        r.net_update = 1;
                    }
                }
            }
            finish(state)
        }
        492 => {
            r.time_left = time_left;
            r.velocity_x = n.velocity_x;
            r.velocity_y = n.velocity_y;
            if r.ai[3] < 240.0 {
                r.ai[3] += 1.0;
            }
            if r.ai[3] == 2.0 {
                target_closest(r, ctx, false)?;
            }
            let p = target_player(r, ctx)?;
            if can_hit_player(r, p)? {
                let (pcx, pcy) = p.center();
                let (cx, cy) = r.center();
                if r.ai[3] >= 240.0 {
                    r.ai[3] = 0.0;
                    let (mut x, mut y) = normalize(pcx - cx, pcy - cy);
                    if x.is_nan() || y.is_nan() {
                        (x, y) = (0.0, 1.0);
                    }
                    x *= 14.0;
                    y *= 14.0;
                    x += 0.0 * -5.0;
                    y += 1.0 * -5.0;
                    r.net_update = 1;
                    if input.net_mode != 1 {
                        return yield_cmd(state, PH_FINISH, projectile(cx, cy, x, y, 240, 30, 0.0, input.my_player, [0.0; 3]));
                    }
                } else {
                    let num1144 = r.ai[2];
                    let mut d = [0.0f32; 8];
                    for (k, v) in d.iter_mut().enumerate() {
                        let (ux, uy) = rotated_by(0.0, 1.0, (k as f32 * (-PI / 4.0)) as f64);
                        *v = len(cx + ux * 50.0 - pcx, cy + uy * 50.0 - pcy);
                    }
                    let mut best = 0;
                    for k in 1..8 {
                        if d[best] > d[k] {
                            best = k;
                        }
                    }
                    r.ai[2] = (best + 1) as f32;
                    if r.sprite_direction == 1 {
                        r.ai[2] = 9.0 - r.ai[2];
                    }
                    if r.ai[2] != num1144 {
                        r.net_update = 1;
                    }
                }
            } else {
                if r.ai[2] != 0.0 {
                    r.net_update = 1;
                }
                r.ai[2] = 0.0;
            }
            finish(state)
        }
        394 => {
            let flag83 = mount_attacking(&n);
            r.time_left = time_left;
            r.ai[3] = n.ai[3];
            let (num1148, num1149) = (440.0f32, 140.0f32);
            if r.ai[3] >= num1148 && r.ai[3] < num1148 + num1149 {
                let num1150 = r.ai[3] - num1148;
                if flag83 && num1150 % 20.0 == 0.0 {
                    if input.net_mode != 1 {
                        return yield_cmd(state, PH_394_SHOT, service(S_DAMAGE, &[], &[50.0, 37.0]));
                    }
                    return goto(state, PH_SOUND39);
                }
            }
            finish(state)
        }
        393 => {
            let flag84 = mount_attacking(&n);
            r.time_left = time_left;
            r.ai[3] = n.ai[3];
            let (num1151, num1152) = (280.0f32, 140.0f32);
            let flag85 = r.ai[3] >= num1151 && r.ai[3] < num1151 + num1152;
            if !flag85 {
                target_closest(r, ctx, false)?;
                let (pcx, pcy) = target_player(r, ctx)?.center();
                let (cx, cy) = r.center();
                let (mut x, mut y) = (pcx - cx, pcy - cy);
                if y < 0.0 {
                    y = 0.0;
                }
                (x, y) = normalize(x, y);
                if x.is_nan() || y.is_nan() {
                    (x, y) = (0.0, 1.0);
                }
                r.ai[2] = atan2(y, x);
            }
            if flag85 {
                let num1153 = r.ai[3] - num1151;
                if flag84 && num1153 % 6.0 == 0.0 {
                    if input.net_mode != 1 {
                        return yield_cmd(state, PH_393_SHOT, service(S_DAMAGE, &[], &[35.0, 30.0]));
                    }
                    return goto(state, PH_SOUND12);
                }
            }
            finish(state)
        }
        _ => {
            // 392
            r.time_left = time_left;
            r.ai[3] = n.ai[3];
            goto(state, PH_392_A)
        }
    }
}

/// `Math.Sign(float)`.
fn sign(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// The core's four spray emitters (450): extra[0] emitter index, extra[1] damage known (extra[3]), extra[4] stage
/// (0 gate, 1 shot pending, 2 sound pending), extra[5]/[6] maxValue4/5, extra[7] the flag86 & flag87 gate.
fn emit(state: &mut NpcAiState, rng: &mut UnifiedRandom, fresh_damage: Option<i32>) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    loop {
        let k = state.extra[0];
        if k >= 4 {
            state.extra[0] = 0;
            return goto(state, PH_392_DUST);
        }
        match state.extra[4] {
            0 => {
                let alive = state.extra[2] & (1 << k) != 0;
                let max = if k < 2 { state.extra[5] } else { state.extra[6] };
                if state.extra[7] != 0 && !alive && draw_max(rng, max)? == 0 {
                    if input.net_mode != 1 {
                        state.extra[4] = 1;
                        if state.extra[1] == 0 {
                            return yield_cmd(state, PH_392_EMIT_DMG, service(S_DAMAGE, &[], &[30.0, 25.0]));
                        }
                        continue;
                    }
                    state.extra[4] = 2;
                    continue;
                }
                state.extra[0] += 1;
            }
            1 => {
                let damage = fresh_damage.unwrap_or(state.extra[3]);
                let side = if k % 2 == 0 { -1.0f32 } else { 1.0 };
                let (mul, sy, dmin, dmax, ymin, ymax) = if k < 2 { (3.0f32, 1.0f32, 50, 70, 30, 45) } else { (2.0, -1.0, 30, 60, -30, -10) };
                let sx = side * next_double(rng) as f32 * mul;
                let (sx, sy) = rotated_by(sx, sy, (next_double(rng) - 0.5) * PI_OVER_4_D);
                let (sx, sy) = (sx * 3.0, sy * 3.0);
                let (cx, cy) = state.record.center();
                let dx = draw_range(rng, dmin, dmax)? as f32;
                let dy = draw_range(rng, ymin, ymax)? as f32;
                let px = side * 1.0 * dx + cx + 0.0 * dy;
                let py = side * 0.0 * dx + cy + 1.0 * dy;
                state.extra[4] = 2;
                return yield_cmd(state, PH_392_EMIT, projectile(px, py, sx, sy, 450, damage, 0.0, input.my_player, [0.0; 3]));
            }
            _ => {
                state.extra[4] = 0;
                state.extra[0] += 1;
                return yield_cmd(state, PH_392_EMIT, presentation(P_ITEM39, &[], &[]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_006::kit::test_support::*;
    use super::*;

    fn part(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 75, who_am_i: 8, position_x: 3000.0, position_y: 900.0, width: 30, height: 30, target: 0, life: 100, life_max: 100, ai: [4.0, 1.0, 0.0, 0.0], time_left: 10, local_ai: [1.0, 0.0, 0.0, 0.0], ..NpcRecord::default() }
    }

    fn host(c: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        let mut h = NpcHostResult::default();
        if c.kind == NPC_CMD_SERVICE {
            match { c.ints }[0] {
                S_MOUNT => {
                    h.int_value = 500;
                    h.float_value = 1.0;
                    h.bool_value = 2;
                }
                S_MOUNT_POSE => h.int_value = f_bits(2.0),
                S_DAMAGE => h.int_value = 37,
                S_CHILDREN => h.int_value = 0,
                _ => {}
            }
        }
        h
    }

    #[test]
    fn orphan_parts_die_or_transform() {
        let (ps, ns) = test_tables();
        let (r, cs) = run(75, part(394), NpcAiInput::default(), &ps, &ns, 1, host).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_MOUNT), (NPC_CMD_SERVICE, S_HIT_EFFECT)]);
        assert_eq!(({ r.life }, { r.active }), (0, 0));
        let (_, cs) = run(75, part(390), NpcAiInput::default(), &ps, &ns, 1, host).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_MOUNT), (NPC_CMD_SERVICE, S_TRANSFORM)]);
    }

    #[test]
    fn cannon_rides_the_saucer_and_fires_in_its_window() {
        let (ps, mut ns) = test_tables();
        ns[4] = NpcPeer { active: 1, index: 4, npc_type: 395, position_x: 2900.0, position_y: 800.0, width: 200, height: 100, direction: 1, ai: [0.0, 0.0, 0.0, 460.0], ..NpcPeer::default() };
        let (r, cs) = run(75, part(394), NpcAiInput::default(), &ps, &ns, 1, host).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_MOUNT), (NPC_CMD_SERVICE, S_MOUNT_POSE), (NPC_CMD_SERVICE, S_DAMAGE), (NPC_CMD_SPAWN_PROJECTILE, 448), (NPC_CMD_PRESENTATION, P_ITEM39)]);
        assert_eq!({ r.ai }[3], 460.0);
        assert_eq!({ r.time_left }, 500);
        assert_eq!({ r.sprite_direction }, 1);
        // Attached: (centre of the mount) - half size + (49, -13), then gfxOffY.
        assert_eq!(({ r.position_x }, { r.position_y }), (3000.0 - 15.0 + 49.0, 850.0 - 15.0 - 13.0));
        assert_eq!({ r.gfx_off_y }, 2.0);
    }

    #[test]
    fn saucer_core_sprays_and_dusts() {
        let (ps, mut ns) = test_tables();
        ns[4] = NpcPeer { active: 1, index: 4, npc_type: 395, position_x: 2900.0, position_y: 800.0, width: 200, height: 100, ai: [2.0, 0.0, 0.0, 300.0], ..NpcPeer::default() };
        let (_, cs) = run(75, part(392), NpcAiInput::default(), &ps, &ns, 5, host).unwrap();
        assert_eq!(&ids(&cs)[..3], &[(NPC_CMD_SERVICE, S_MOUNT), (NPC_CMD_SERVICE, S_MOUNT_POSE), (NPC_CMD_SERVICE, S_CHILDREN)]);
        assert!(cs.iter().all(|c| c.kind != NPC_CMD_SPAWN_PROJECTILE || { c.ints }[0] == 450));
    }
}
