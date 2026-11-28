//! Style 3, pristine NPC.cs 59526..60523: the 159 transform, the expert spitters, the wall-stick transforms, 243, 251,
//! 386, 389, the ranged block (110, 111, 206, 214..216, 290..293, 350, 379..382, 409, 411, 424, 426, 449..452, 468,
//! 481, 498..506, 520) and 109.
//!
//! Locals over yields in the ranged block: extra[1] bits (1 flag17, 2 flag18, 4 flag19, 8 flag21, 16 flag22),
//! extra[2] num160, extra[3] num161, extra[4] num162, extra[5] num164, extra[6] the 292/424 loop index;
//! scratch[0] num170 (damage), scratch[1] num171 (projectile type); scratch_f[0..1] num166/num168, scratch_f[2..3] the
//! chaser position. 109: scratch[0] the spawned NPC.

use super::util::*;
use super::*;

pub(crate) const PH_START: u16 = 3000;
const PH_159_DONE: u16 = 3001;
const PH_NET: u16 = 3010;
const PH_SPIT_DONE: u16 = 3011;
const PH_STICK: u16 = 3012;
const PH_STICK_DONE: u16 = 3013;
const PH_STICK_DEC: u16 = 3014;
const PH_243: u16 = 3020;
const PH_243_FACTS: u16 = 3021;
const PH_243_SHOT: u16 = 3022;
const PH_251: u16 = 3030;
const PH_251_FACTS: u16 = 3031;
const PH_251_SHOT: u16 = 3032;
const PH_386: u16 = 3040;
const PH_386_SPAWNED: u16 = 3041;
const PH_389: u16 = 3050;
const PH_389_SHOT: u16 = 3051;
const PH_RANGED: u16 = 3100;
const PH_SHOT_DAMAGE: u16 = 3101;
const PH_SHOT_SPAWN: u16 = 3102;
const PH_SHOT_LOOP: u16 = 3103;
const PH_SHOT_LOOP_DONE: u16 = 3104;
const PH_SHOT_DONE: u16 = 3105;
const PH_SHOT_SPAWNED: u16 = 3110;
const PH_RANGED_POST: u16 = 3106;
const PH_RANGED_AIM: u16 = 3107;
const PH_RANGED_AIM_FACTS: u16 = 3108;
const PH_RANGED_WALK: u16 = 3109;
const PH_109: u16 = 3200;
const PH_109_BOMB: u16 = 3201;
const PH_109_SPAWN: u16 = 3202;
const PH_109_SENT: u16 = 3203;

const NEXT: u16 = super::tail::PH_START;

const R17: i32 = 1;
const R18: i32 = 2;
const R19: i32 = 4;
const R21: i32 = 8;
const R22: i32 = 16;

fn ranged_type(t: i32) -> bool {
    matches!(t, 110 | 111 | 206 | 214 | 215 | 216 | 290 | 291 | 292 | 293 | 350 | 379 | 380 | 381 | 382 | 468 | 481 | 411 | 409 | 424 | 426 | 520)
        || (449..=452).contains(&t)
        || (498..=506).contains(&t)
}

fn rbit(state: &NpcAiState, bit: i32) -> bool {
    state.extra[1] & bit != 0
}

fn set_rbit(state: &mut NpcAiState, bit: i32, on: bool) {
    if on {
        state.extra[1] |= bit;
    } else {
        state.extra[1] &= !bit;
    }
}

/// `ai[2]` from the shot direction (the 1..5 aim frames).
fn aim_frame(nx: f32, ny: f32) -> f32 {
    if ny.abs() > nx.abs() * 2.0 {
        if ny > 0.0 {
            1.0
        } else {
            5.0
        }
    } else if nx.abs() > ny.abs() * 2.0 {
        3.0
    } else if ny > 0.0 {
        2.0
    } else {
        4.0
    }
}

pub(crate) fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        PH_START => {
            let r = &state.record;
            if r.npc_type == 159 && input.net_mode != 1 {
                let p = tp(ctx, r.target)?;
                let vx = r.position_x + r.width as f32 * 0.5;
                let vy = r.position_y + r.height as f32 * 0.5;
                let num134 = p.position_x + p.width as f32 * 0.5 - vx;
                let num135 = p.position_y + p.height as f32 * 0.5 - vy;
                if len(num134, num135) > 300.0 {
                    return Ok(Flow::Yield(PH_159_DONE, svc(S_TRANSFORM, 158, 1)));
                }
            }
            Ok(Flow::Go(PH_NET))
        }
        PH_159_DONE | PH_SPIT_DONE => {
            take(host)?;
            Ok(Flow::Go(if state.phase == PH_159_DONE { PH_NET } else { PH_STICK }))
        }
        PH_NET => {
            if input.net_mode == 1 {
                return Ok(Flow::Go(PH_243));
            }
            let t = state.record.npc_type;
            if state.record.confused == 0 && input.expert_mode != 0 && state.record.target >= 0 && matches!(t, 163 | 238 | 236 | 237) {
                let p = tp(ctx, state.record.target)?;
                if can_hit_centers(&state.record, &p, 1)? {
                    state.record.local_ai[0] += 1.0;
                    if state.record.just_hit != 0 {
                        let d = nrange(rng, 20, 60)?;
                        let r = &mut state.record;
                        r.local_ai[0] -= d as f32;
                        if r.local_ai[0] < 0.0 {
                            r.local_ai[0] = 0.0;
                        }
                    }
                    let threshold = nrange(rng, 180, 900)?;
                    let r = &mut state.record;
                    if r.local_ai[0] > threshold as f32 {
                        r.local_ai[0] = 0.0;
                        let (cx, cy) = r.center();
                        let (px, py) = p.center();
                        let (nx, ny) = xna_normalize(px - cx, py - cy);
                        // GetAttackDamage_ForProjectiles(18f, 18f) remaps between equal values: 18 at every difficulty.
                        let c = projectile(state, cx, cy, nx * 8.0, ny * 8.0, 472, 18, 0.0, 0.0, 0.0);
                        return Ok(Flow::Yield(PH_SPIT_DONE, c));
                    }
                }
            }
            Ok(Flow::Go(PH_STICK))
        }
        PH_STICK => {
            let r = &state.record;
            if r.confused == 0 && r.velocity_y == 0.0 {
                let num136 = match r.npc_type {
                    164 => 165,
                    236 => 237,
                    163 => 238,
                    239 => 240,
                    530 => 531,
                    _ => -1,
                };
                if r.local_ai[1] == 0.0 && num136 != -1 {
                    return Ok(Flow::Yield(PH_STICK_DONE, svc(S_WALL_STICK, num136, 0)));
                }
            }
            Ok(Flow::Go(PH_STICK_DEC))
        }
        PH_STICK_DONE => {
            take(host)?;
            Ok(Flow::Go(PH_STICK_DEC))
        }
        PH_STICK_DEC => {
            let r = &mut state.record;
            if matches!(r.npc_type, 164 | 236 | 163 | 239 | 530) {
                r.local_ai[1] = (r.local_ai[1] - 1.0).max(0.0);
            }
            Ok(Flow::Go(PH_243))
        }
        PH_243 => {
            if state.record.npc_type != 243 {
                return Ok(Flow::Go(PH_251));
            }
            if state.record.just_hit != 0 && nmax(rng, 3)? == 0 {
                let d = nmax(rng, 30)?;
                state.record.ai[2] -= d as f32;
            }
            {
                let r = &mut state.record;
                if r.ai[2] < 0.0 {
                    r.ai[2] = 0.0;
                }
                if r.confused != 0 {
                    r.ai[2] = 0.0;
                }
                r.ai[2] += 1.0;
            }
            let mut num137 = nrange(rng, 30, 900)? as f32;
            let r = &state.record;
            num137 *= r.life as f32 / r.life_max as f32;
            num137 += 30.0;
            let p = tp(ctx, r.target)?;
            if input.net_mode != 1 && r.ai[2] >= num137 && r.velocity_y == 0.0 && p.dead == 0 {
                return Ok(Flow::Yield(PH_243_FACTS, svc(S_PLAYER_FACTS, r.target, 0)));
            }
            Ok(Flow::Go(PH_251))
        }
        PH_243_FACTS => {
            let facts = take(host)?.int_value;
            let r = &state.record;
            let p = tp(ctx, r.target)?;
            if facts & FACT_FROZEN == 0 && facing(r, &p) && can_hit_player(r, &p)? {
                let mut v33x = r.position_x + r.width as f32 * 0.5;
                let mut v33y = r.position_y + 20.0;
                v33x += (10 * r.direction) as f32;
                let (px, py) = p.center();
                let mut num138 = px - v33x;
                let mut num139 = py - v33y;
                num138 += nrange(rng, -40, 41)? as f32;
                num139 += nrange(rng, -40, 41)? as f32;
                let mut num140 = len(num138, num139);
                state.record.net_update = 1;
                num140 = 15.0 / num140;
                num138 *= num140;
                num139 *= num140;
                v33x += num138 * 3.0;
                v33y += num139 * 3.0;
                let c = projectile(state, v33x, v33y, num138, num139, 257, 32, 0.0, 0.0, 0.0);
                return Ok(Flow::Yield(PH_243_SHOT, c));
            }
            Ok(Flow::Go(PH_251))
        }
        PH_243_SHOT => {
            take(host)?;
            state.record.ai[2] = 0.0;
            Ok(Flow::Go(PH_251))
        }
        PH_251 => {
            if state.record.npc_type != 251 {
                return Ok(Flow::Go(PH_386));
            }
            if state.record.just_hit != 0 {
                let d = nmax(rng, 30)?;
                state.record.ai[2] -= d as f32;
            }
            {
                let r = &mut state.record;
                if r.ai[2] < 0.0 {
                    r.ai[2] = 0.0;
                }
                if r.confused != 0 {
                    r.ai[2] = 0.0;
                }
                r.ai[2] += 1.0;
            }
            let mut num143 = nrange(rng, 60, 1800)? as f32;
            let r = &state.record;
            num143 *= r.life as f32 / r.life_max as f32;
            num143 += 15.0;
            let p = tp(ctx, r.target)?;
            if input.net_mode != 1 && r.ai[2] >= num143 && r.velocity_y == 0.0 && p.dead == 0 {
                return Ok(Flow::Yield(PH_251_FACTS, svc(S_PLAYER_FACTS, r.target, 0)));
            }
            Ok(Flow::Go(PH_386))
        }
        PH_251_FACTS => {
            let facts = take(host)?.int_value;
            if facts & FACT_FROZEN != 0 {
                return Ok(Flow::Go(PH_386));
            }
            let r = &state.record;
            let p = tp(ctx, r.target)?;
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            let flag14 = global_firing_distance_check(cx, cy, px, py);
            if facing(r, &p) && flag14 && can_hit_player(r, &p)? {
                let mut v34x = r.position_x + r.width as f32 * 0.5;
                let mut v34y = r.position_y + 12.0;
                v34x += (6 * r.direction) as f32;
                let mut num144 = p.position_x + p.width as f32 * 0.5 - v34x;
                let mut num145 = p.position_y + p.height as f32 * 0.5 - v34y;
                num144 += nrange(rng, -40, 41)? as f32;
                num145 += nrange(rng, -30, 0)? as f32;
                let mut num146 = len(num144, num145);
                num146 = 15.0 / num146;
                num144 *= num146;
                num145 *= num146;
                v34x += num144 * 3.0;
                v34y += num145 * 3.0;
                let c = projectile(state, v34x, v34y, num144, num145, 83, 30, 0.0, 0.0, 0.0);
                return Ok(Flow::Yield(PH_251_SHOT, c));
            }
            let r = &mut state.record;
            r.ai[2] = 0.0;
            r.net_update = 1;
            Ok(Flow::Go(PH_386))
        }
        PH_251_SHOT => {
            take(host)?;
            let r = &mut state.record;
            r.ai[2] = 0.0;
            r.net_update = 1;
            Ok(Flow::Go(PH_386))
        }
        PH_386 => {
            if state.record.npc_type != 386 {
                return Ok(Flow::Go(PH_389));
            }
            if state.record.confused != 0 {
                state.record.ai[2] = -60.0;
                return Ok(Flow::Go(PH_389));
            }
            let c387 = count_npcs(ctx, 387);
            let c386 = count_npcs(ctx, 386);
            let r = &mut state.record;
            if r.ai[2] < 60.0 {
                r.ai[2] += 1.0;
            }
            if r.ai[2] > 0.0 && c387 >= 4 * c386 {
                r.ai[2] = 0.0;
            }
            if r.just_hit != 0 {
                r.ai[2] = -30.0;
            }
            if r.ai[2] == 30.0 && input.net_mode != 1 {
                return Ok(Flow::Yield(PH_386_SPAWNED, svc(S_386_SPAWN, 0, 0)));
            }
            if r.ai[2] == 60.0 {
                r.ai[2] = -120.0;
            }
            Ok(Flow::Go(PH_389))
        }
        PH_386_SPAWNED => {
            take(host)?;
            let r = &mut state.record;
            if r.ai[2] == 60.0 {
                r.ai[2] = -120.0;
            }
            Ok(Flow::Go(PH_389))
        }
        PH_389 => {
            if state.record.npc_type != 389 {
                return Ok(Flow::Go(PH_RANGED));
            }
            if state.record.confused != 0 {
                state.record.ai[2] = -60.0;
                return Ok(Flow::Go(PH_RANGED));
            }
            {
                let r = &mut state.record;
                if r.ai[2] < 20.0 {
                    r.ai[2] += 1.0;
                }
                if r.just_hit != 0 {
                    r.ai[2] = -30.0;
                }
            }
            if state.record.ai[2] == 20.0 && input.net_mode != 1 {
                let v = nmax(rng, 3)?;
                let r = &mut state.record;
                r.ai[2] = (-10 + v * -10) as f32;
                let (cx, cy) = r.center();
                let vx = (r.direction * 6) as f32;
                let c = projectile(state, cx, cy + 8.0, vx, 0.0, 437, 25, 1.0, 0.0, 0.0);
                return Ok(Flow::Yield(PH_389_SHOT, c));
            }
            Ok(Flow::Go(PH_RANGED))
        }
        PH_389_SHOT => {
            take(host)?;
            Ok(Flow::Go(PH_RANGED))
        }
        PH_RANGED => {
            if !ranged_type(state.record.npc_type) {
                return Ok(Flow::Go(PH_109));
            }
            ranged_setup(state, ctx, rng)
        }
        PH_SHOT_DAMAGE => {
            state.scratch[0] = take(host)?.int_value;
            Ok(Flow::Go(PH_SHOT_SPAWN))
        }
        PH_SHOT_SPAWN => {
            if input.net_mode == 1 {
                return Ok(Flow::Go(PH_SHOT_DONE));
            }
            let t = state.record.npc_type;
            let (n166, n168) = (state.scratch_f[0], state.scratch_f[1]);
            let (chx, chy) = (state.scratch_f[2], state.scratch_f[3]);
            let (num170, num171) = (state.scratch[0], state.scratch[1]);
            match t {
                292 | 424 => {
                    state.extra[6] = 0;
                    Ok(Flow::Go(PH_SHOT_LOOP))
                }
                411 => {
                    let who = state.record.who_am_i as f32;
                    Ok(Flow::Yield(PH_SHOT_SPAWNED, projectile(state, chx, chy, n166, n168, num171, num170, 0.0, 0.0, who)))
                }
                409 => Ok(Flow::Yield(PH_SHOT_SPAWNED, svc_f(S_409_SPAWN, n166, n168))),
                _ => Ok(Flow::Yield(PH_SHOT_SPAWNED, projectile(state, chx, chy, n166, n168, num171, num170, 0.0, 0.0, 0.0))),
            }
        }
        PH_SHOT_LOOP => {
            let i = state.extra[6];
            if i >= 4 {
                return Ok(Flow::Go(PH_SHOT_DONE));
            }
            let (num170, num171) = (state.scratch[0], state.scratch[1]);
            if state.record.npc_type == 292 {
                let p = tp(ctx, state.record.target)?;
                let (chx, chy) = (state.scratch_f[2], state.scratch_f[3]);
                let mut n166 = p.position_x + p.width as f32 * 0.5 - chx;
                let mut n168 = p.position_y + p.height as f32 * 0.5 - chy;
                let mut num169 = len(n166, n168);
                num169 = 12.0 / num169;
                n166 += nrange(rng, -40, 41)? as f32;
                n168 += nrange(rng, -40, 41)? as f32;
                n166 *= num169;
                n168 *= num169;
                state.scratch_f[0] = n166;
                state.scratch_f[1] = n168;
                let c = projectile(state, chx, chy, n166, n168, num171, num170, 0.0, 0.0, 0.0);
                return Ok(Flow::Yield(PH_SHOT_LOOP_DONE, c));
            }
            let r = &state.record;
            let (cx, cy) = r.center();
            let x = cx - (r.sprite_direction * 4) as f32;
            let vx = (-3 + 2 * i) as f32 * 0.15;
            let vy = (-nrange(rng, 0, 3)?) as f32 * 0.2 - 0.1;
            let who = state.record.who_am_i as f32;
            let c = projectile(state, x, cy + 6.0, vx, vy, num171, num170, 0.0, 0.0, who);
            Ok(Flow::Yield(PH_SHOT_LOOP_DONE, c))
        }
        PH_SHOT_LOOP_DONE => {
            take(host)?;
            state.extra[6] += 1;
            Ok(Flow::Go(PH_SHOT_LOOP))
        }
        PH_SHOT_SPAWNED => {
            take(host)?;
            Ok(Flow::Go(PH_SHOT_DONE))
        }
        PH_SHOT_DONE => {
            let (n166, n168) = (state.scratch_f[0], state.scratch_f[1]);
            state.record.ai[2] = aim_frame(n166, n168);
            Ok(Flow::Go(PH_RANGED_POST))
        }
        PH_RANGED_POST => {
            let flag17 = rbit(state, R17);
            let flag18 = rbit(state, R18);
            let (num160, num161) = (state.extra[2], state.extra[3]);
            let r = &mut state.record;
            if (r.velocity_y != 0.0 && !flag18) || r.ai[1] <= 0.0 {
                r.ai[2] = 0.0;
                r.ai[1] = 0.0;
            } else if !flag17 || (num160 != -1 && r.ai[1] >= num160 as f32 && r.ai[1] < (num160 + num161) as f32 && (!flag18 || r.velocity_y == 0.0)) {
                r.velocity_x *= 0.9;
                r.sprite_direction = r.direction;
            }
            Ok(Flow::Go(PH_RANGED_AIM))
        }
        PH_RANGED_AIM => {
            let flag17 = rbit(state, R17);
            let flag18 = rbit(state, R18);
            let r = &state.record;
            if r.npc_type == 468 && input.eclipse == 0 {
                set_rbit(state, R17, true);
                return Ok(Flow::Go(PH_RANGED_WALK));
            }
            let p = tp(ctx, r.target)?;
            if (r.ai[2] <= 0.0 || flag17) && (r.velocity_y == 0.0 || flag18) && r.ai[1] <= 0.0 && p.dead == 0 {
                let flag22 = if r.npc_type == 520 {
                    let (tx, ty) = top(r);
                    can_hit_line(&input, tx, ty + 20.0, 0, 0, p.position_x, p.position_y, p.width, p.height)?
                } else {
                    can_hit_player(r, &p)?
                };
                if flag22 && p.item_animation == 0 {
                    // Player.stealth is not in the context table.
                    return Ok(Flow::Yield(PH_RANGED_AIM_FACTS, svc(S_PLAYER_FACTS, r.target, 0)));
                }
                set_rbit(state, R22, flag22);
                return ranged_aim(state, ctx, rng);
            }
            Ok(Flow::Go(PH_RANGED_WALK))
        }
        PH_RANGED_AIM_FACTS => {
            let facts = take(host)?.int_value;
            set_rbit(state, R22, facts & FACT_STEALTH_ZERO == 0);
            ranged_aim(state, ctx, rng)
        }
        PH_RANGED_WALK => ranged_walk(state, ctx),
        PH_109 => {
            let r = &state.record;
            if r.npc_type == 109 && input.net_mode != 1 && tp(ctx, r.target)?.dead == 0 {
                let p = tp(ctx, r.target)?;
                let r = &mut state.record;
                if r.just_hit != 0 {
                    r.ai[2] = 0.0;
                }
                r.ai[2] += 1.0;
                if r.ai[2] > 60.0 {
                    let v38x = r.position_x + r.width as f32 * 0.5 - (r.direction * 24) as f32;
                    let v38y = r.position_y + 4.0;
                    let (cx, cy) = r.center();
                    let (px, py) = p.center();
                    if !global_firing_distance_check(cx, cy, px, py) {
                        r.ai[2] = 0.0;
                    } else if nmax(rng, 5)? != 0 || count_npcs(ctx, 378) > 0 {
                        let dir = state.record.direction;
                        let num184 = nrange(rng, 3, 8)? * dir;
                        let num185 = nrange(rng, -8, -5)?;
                        let mut c = svc(S_109_BOMB, 0, 0);
                        c.floats[0] = v38x;
                        c.floats[1] = v38y;
                        c.floats[2] = num184 as f32;
                        c.floats[3] = num185 as f32;
                        return Ok(Flow::Yield(PH_109_BOMB, c));
                    } else {
                        state.record.ai[2] = -120.0;
                        return Ok(Flow::Yield(PH_109_SPAWN, spawn_npc(v38x as i32, v38y as i32, 378, 0, 255)));
                    }
                }
            }
            Ok(Flow::Go(NEXT))
        }
        PH_109_BOMB => {
            take(host)?;
            state.record.ai[2] = 0.0;
            Ok(Flow::Go(NEXT))
        }
        PH_109_SPAWN => {
            let number = take(host)?.int_value;
            let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
            c.ints[0] = 23;
            c.ints[1] = -1;
            c.ints[2] = -1;
            c.ints[3] = number;
            Ok(Flow::Yield(PH_109_SENT, c))
        }
        PH_109_SENT => {
            take(host)?;
            Ok(Flow::Go(NEXT))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The ranged block up to the shot (59758..59898 and the shot computation).
fn ranged_setup(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let t = state.record.npc_type;
    let mut flag17 = t == 381 || t == 382 || t == 520;
    let flag18 = t == 426;
    let mut flag19 = true;
    let mut num160 = -1;
    let mut num161 = -1;
    if t == 411 {
        flag17 = true;
        num160 = 120;
        num161 = 120;
        if state.record.ai[1] <= 220.0 {
            flag19 = false;
        }
    }
    let r = &mut state.record;
    if r.ai[1] > 0.0 {
        r.ai[1] -= 1.0;
    }
    let mut flag20 = false;
    if r.just_hit != 0 {
        flag20 = r.ai[2] > 0.0;
        r.ai[1] = 30.0;
        r.ai[2] = 0.0;
        r.net_update = 1;
    }
    let mut num162 = match t {
        379 | 380 | 381 | 382 => 80,
        520 => 15,
        350 => 110,
        291 => 200,
        292 => 120,
        293 => 90,
        111 => 180,
        206 => 50,
        481 => 100,
        214 => 50,
        215 => 90,
        290 => 30,
        411 => 330,
        409 => 60,
        424 => 180,
        426 => 60,
        _ => 70,
    };
    let mut flag21 = false;
    if t == 216 {
        if r.local_ai[2] >= 20.0 {
            flag21 = true;
            if flag20 {
                r.local_ai[3] += 1.0;
            }
            let num163 = r.local_ai[3] as i32;
            num162 = 60.max(180 - num163 * 20);
        } else {
            num162 = 9;
        }
    }
    let mut num164 = num162 / 2;
    if t == 424 || t == 426 {
        num164 = num162 - 1;
    }
    if t == 411 {
        num164 = 220;
    }
    if r.confused != 0 {
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
    }
    state.extra[1] = (flag17 as i32 * R17) | (flag18 as i32 * R18) | (flag19 as i32 * R19) | (flag21 as i32 * R21);
    state.extra[2] = num160;
    state.extra[3] = num161;
    state.extra[4] = num162;
    state.extra[5] = num164;
    if state.record.ai[2] > 0.0 {
        if flag19 {
            target_closest(&mut state.record, ctx, true)?;
        }
        if state.record.ai[1] == num164 as f32 {
            return ranged_shot(state, ctx, rng);
        }
        return Ok(Flow::Go(PH_RANGED_POST));
    }
    Ok(Flow::Go(PH_RANGED_AIM))
}

/// `if (ai[1] == num164)`: the shot (59898..60232), up to the spawn.
fn ranged_shot(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let t = state.record.npc_type;
    let flag21 = rbit(state, R21);
    if t == 216 {
        state.record.local_ai[2] += 1.0;
    }
    let mut num165 = 11.0f32;
    match t {
        111 => num165 = 9.0,
        206 => num165 = 7.0,
        290 => num165 = 9.0,
        293 => num165 = 4.0,
        216 => num165 = if flag21 { 15.0 } else { 9.0 },
        214 => num165 = 10.0,
        215 => num165 = 14.0,
        382 => num165 = 7.0,
        520 => num165 = 8.0,
        409 => num165 = 4.0,
        481 => num165 = 8.0,
        468 => num165 = 7.5,
        411 => num165 = 1.0,
        _ => {}
    }
    if (449..=452).contains(&t) || (498..=506).contains(&t) {
        num165 = 7.0;
    }
    let r = &mut state.record;
    let mut chx = r.position_x + r.width as f32 * 0.5;
    let mut chy = r.position_y + r.height as f32 * 0.5;
    if t == 481 {
        chy -= 14.0;
    }
    if t == 206 {
        chy -= 10.0;
    }
    if t == 290 {
        chy -= 10.0;
    }
    if t == 381 || t == 382 {
        chy += 6.0;
    }
    if t == 520 {
        chy = r.position_y + 20.0;
    }
    if (498..=506).contains(&t) {
        chy -= 8.0;
    }
    if t == 426 {
        chx += (r.sprite_direction * 2) as f32;
        chy += -12.0;
        num165 = 7.0;
    }
    let p = tp(ctx, r.target)?;
    let mut num166 = p.position_x + p.width as f32 * 0.5 - chx;
    let mut num167 = num166.abs() * 0.1;
    if t == 291 || t == 292 {
        num167 = 0.0;
    }
    if t == 215 {
        num167 = num166.abs() * 0.08;
    }
    if t == 214 || (t == 216 && !flag21) {
        num167 = 0.0;
    }
    if t == 381 || t == 382 || t == 520 {
        num167 = 0.0;
    }
    if (449..=452).contains(&t) {
        num167 = num166.abs() * nrange(rng, 10, 50)? as f32 * 0.01;
    }
    if t == 468 {
        num167 = num166.abs() * nrange(rng, 10, 50)? as f32 * 0.01;
    }
    if t == 481 {
        num167 = num166.abs() * nrange(rng, -10, 11)? as f32 * 0.0035;
    }
    if (498..=506).contains(&t) {
        num167 = num166.abs() * nrange(rng, 1, 11)? as f32 * 0.0025;
    }
    let mut num168 = p.position_y + p.height as f32 * 0.5 - chy - num167;
    if t == 291 {
        num166 += nrange(rng, -40, 41)? as f32 * 0.2;
        num168 += nrange(rng, -40, 41)? as f32 * 0.2;
    } else if t == 381 || t == 382 || t == 520 {
        num166 += nrange(rng, -100, 101)? as f32 * 0.4;
        num168 += nrange(rng, -100, 101)? as f32 * 0.4;
        num166 *= nrange(rng, 85, 116)? as f32 * 0.01;
        num168 *= nrange(rng, 85, 116)? as f32 * 0.01;
        if t == 520 {
            num166 += nrange(rng, -100, 101)? as f32 * 0.6;
            num168 += nrange(rng, -100, 101)? as f32 * 0.6;
            num166 *= nrange(rng, 85, 116)? as f32 * 0.015;
            num168 *= nrange(rng, 85, 116)? as f32 * 0.015;
        }
    } else if t == 481 {
        num166 += nrange(rng, -40, 41)? as f32 * 0.4;
        num168 += nrange(rng, -40, 41)? as f32 * 0.4;
    } else if (498..=506).contains(&t) {
        num166 += nrange(rng, -40, 41)? as f32 * 0.3;
        num168 += nrange(rng, -40, 41)? as f32 * 0.3;
    } else if t == 426 {
        num166 += nrange(rng, -30, 31)? as f32 * 0.3;
        num168 += nrange(rng, -30, 31)? as f32 * 0.3;
    } else if t == 214 {
        num166 += nrange(rng, -45, 46)? as f32;
        num168 += nrange(rng, -45, 46)? as f32;
    } else if t == 216 {
        if !flag21 {
            num166 += nrange(rng, -50, 51)? as f32;
            num168 += nrange(rng, -50, 51)? as f32;
        }
    } else if t != 292 {
        num166 += nrange(rng, -40, 41)? as f32;
        num168 += nrange(rng, -40, 41)? as f32;
    }
    let mut num169 = len(num166, num168);
    state.record.net_update = 1;
    num169 = num165 / num169;
    num166 *= num169;
    num168 *= num169;
    let mut num170 = 35;
    let mut num171 = 82;
    if t == 111 {
        num170 = 11;
    }
    if t == 206 {
        num170 = 37;
    }
    if t == 379 || t == 380 {
        num170 = 40;
    }
    if t == 350 {
        num170 = 45;
    }
    if t == 468 {
        num170 = 50;
    }
    if t == 111 {
        num171 = 81;
    }
    if t == 379 || t == 380 {
        num171 = 81;
    }
    if t == 381 {
        num171 = 436;
        num170 = 24;
    }
    if t == 382 {
        num171 = 438;
        num170 = 30;
    }
    if t == 520 {
        num171 = 592;
        num170 = 35;
    }
    if (449..=452).contains(&t) {
        num171 = 471;
        num170 = 15;
    }
    if (498..=506).contains(&t) {
        num171 = 572;
        num170 = 14;
    }
    if t == 481 {
        num171 = 508;
        num170 = 18;
    }
    if t == 206 {
        num171 = 177;
    }
    if t == 468 {
        num171 = 501;
    }
    // GetAttackDamage_ForProjectiles needs the NPC's difficulty: asked of the host after the draws (it draws nothing).
    let mut damage_args: Option<(f32, f32)> = None;
    if t == 411 {
        num171 = 537;
        damage_args = Some((60.0, 45.0));
    }
    if t == 424 {
        num171 = 573;
        damage_args = Some((60.0, 45.0));
    }
    if t == 426 {
        num171 = 581;
        damage_args = Some((60.0, 45.0));
    }
    if t == 291 {
        num171 = 302;
        num170 = 100;
    }
    if t == 290 {
        num171 = 300;
        num170 = 60;
    }
    if t == 293 {
        num171 = 303;
        num170 = 60;
    }
    if t == 214 {
        num171 = 180;
        num170 = 25;
    }
    if t == 215 {
        num171 = 82;
        num170 = 35;
    }
    if t == 292 {
        num170 = 50;
        num171 = 180;
    }
    if t == 216 {
        num171 = 180;
        num170 = 30;
        if flag21 {
            num170 = 100;
            num171 = 240;
            let r = &mut state.record;
            r.local_ai[2] = 0.0;
            r.local_ai[3] = 0.0;
        }
    }
    if t == 426 {
        let (rx, ry, rw, rh) = (p.position_x as i32, p.position_y as i32, p.width, p.height);
        let vx = rx as f32 + nfloat(rng) * rw as f32;
        let vy = ry as f32 + nfloat(rng) * rh as f32;
        if let Some((time, cvx, cvy)) = chase_results(chx, chy, num165, vx, vy, p.velocity_x, p.velocity_y) {
            let (fx, fy) = factor_acceleration(cvx, cvy, time, 0.0, 0.1, 15);
            num166 = fx;
            num168 = fy;
        }
    }
    chx += num166;
    chy += num168;
    if t == 214 {
        chx += num166 * 1.5;
        chy += num168 * 1.5;
    }
    if t == 290 {
        damage_args = Some((num170 as f32, num170 as f32 * 0.75));
    }
    if (381..=392).contains(&t) {
        damage_args = Some((num170 as f32, num170 as f32 * 0.8));
    }
    state.scratch[0] = num170;
    state.scratch[1] = num171;
    state.scratch_f[0] = num166;
    state.scratch_f[1] = num168;
    state.scratch_f[2] = chx;
    state.scratch_f[3] = chy;
    if let Some((a, b)) = damage_args {
        return Ok(Flow::Yield(PH_SHOT_DAMAGE, svc_f(S_ATTACK_DAMAGE, a, b)));
    }
    Ok(Flow::Go(PH_SHOT_SPAWN))
}

/// The aim (60325..60405) once `flag22` is known.
fn ranged_aim(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    if !rbit(state, R22) {
        return Ok(Flow::Go(PH_RANGED_WALK));
    }
    let t = state.record.npc_type;
    let num162 = state.extra[4];
    let r = &state.record;
    let p = tp(ctx, r.target)?;
    let num175 = 10.0f32;
    let v37x = r.position_x + r.width as f32 * 0.5;
    let v37y = r.position_y + r.height as f32 * 0.5;
    let mut num176 = p.position_x + p.width as f32 * 0.5 - v37x;
    let num177 = num176.abs() * 0.1;
    let mut num178 = p.position_y + p.height as f32 * 0.5 - v37y - num177;
    num176 += nrange(rng, -40, 41)? as f32;
    num178 += nrange(rng, -40, 41)? as f32;
    let mut num179 = len(num176, num178);
    let mut num180 = 700.0f32;
    if t == 214 {
        num180 = 500.0;
    }
    if t == 215 {
        num180 = 650.0;
    }
    if (498..=506).contains(&t) {
        num180 = 190.0;
    }
    if (449..=452).contains(&t) {
        num180 = 200.0;
    }
    if t == 481 {
        num180 = 400.0;
    }
    if t == 468 {
        num180 = 400.0;
    }
    if num179 < num180 {
        let r = &mut state.record;
        r.net_update = 1;
        r.velocity_x *= 0.5;
        num179 = num175 / num179;
        num176 *= num179;
        num178 *= num179;
        r.ai[2] = 3.0;
        r.ai[1] = num162 as f32;
        r.ai[2] = aim_frame(num176, num178);
    }
    Ok(Flow::Go(PH_RANGED_WALK))
}

/// The ranged block's walk (60406..60491).
fn ranged_walk(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    let input = state.input;
    let flag17 = rbit(state, R17);
    let (num160, num161) = (state.extra[2], state.extra[3]);
    let t = state.record.npc_type;
    let r = &mut state.record;
    if r.ai[2] <= 0.0 || (flag17 && (num160 == -1 || !(r.ai[1] >= num160 as f32) || !(r.ai[1] < (num160 + num161) as f32))) {
        let (mut num181, mut num182, mut num183) = (1.0f32, 0.07f32, 0.8f32);
        if t == 214 {
            num181 = 2.0;
            num182 = 0.09;
        } else if t == 215 {
            num181 = 1.5;
            num182 = 0.08;
        } else if t == 381 || t == 382 {
            num181 = 2.0;
            num182 = 0.5;
        } else if t == 520 {
            num181 = 4.0;
            num182 = 1.0;
            num183 = 0.7;
        } else if t == 411 || t == 409 {
            num181 = 2.0;
            num182 = 0.5;
        } else if t == 426 {
            num181 = 4.0;
            num182 = 0.6;
            num183 = 0.95;
        }
        let mut flag23 = false;
        let p = tp(ctx, r.target)?;
        let (cx, cy) = r.center();
        let (px, py) = p.center();
        if (t == 381 || t == 382) && len(cx - px, cy - py) < 300.0 && can_hit_line(&input, cx, cy, 0, 0, px, py, 0, 0)? {
            flag23 = true;
            r.ai[3] = 0.0;
        }
        if t == 520 && len(cx - px, cy - py) < 400.0 && can_hit_line(&input, cx, cy, 0, 0, px, py, 0, 0)? {
            flag23 = true;
            r.ai[3] = 0.0;
        }
        if r.velocity_x < -num181 || r.velocity_x > num181 || flag23 {
            if r.velocity_y == 0.0 {
                r.velocity_x *= num183;
                r.velocity_y *= num183;
            }
        } else if r.velocity_x < num181 && r.direction == 1 {
            r.velocity_x += num182;
            if r.velocity_x > num181 {
                r.velocity_x = num181;
            }
        } else if r.velocity_x > -num181 && r.direction == -1 {
            r.velocity_x -= num182;
            if r.velocity_x < -num181 {
                r.velocity_x = -num181;
            }
        }
    }
    if t == 520 {
        r.local_ai[2] += 1.0;
        if r.local_ai[2] >= 6.0 {
            r.local_ai[2] = 0.0;
            let p = tp(ctx, r.target)?;
            let (px, py) = p.center();
            let (tx, ty) = top(r);
            let (dx, dy) = xna_normalize(px - tx, py - (ty + 20.0));
            r.local_ai[3] = to_rotation(dx, dy);
        }
    }
    Ok(Flow::Go(PH_109))
}
