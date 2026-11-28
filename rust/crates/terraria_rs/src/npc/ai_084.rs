//! NPC AI style 84, `NPC.AI_084_LunaticCultist` (pristine NPC.cs 65223): the Lunatic Cultist (439) and its clones
//! (440). The cultist's own state machine runs natively; everything that touches other NPCs or projectiles beyond a
//! plain spawn (the clone volleys, the ritual, the clone shuffle, the summons) is a host service that runs the pristine
//! code for that spot, draws included.
//!
//! Phases:
//!   0  the idle mutter (`Next(1000)`, `Next(88, 92)` native, SOUND 29) -> 1.
//!   1  phase-2 defense; a clone asks service 8400 (refresh its parent's row) -> 2; the cultist hit during the ritual
//!      resets and runs service 8401 (kill clones, cancel the ritual) -> 6.
//!   2  clone: an orphan dies (`life = 0`, presentation 8400 HitEffect) -> 3; it mirrors the parent's ai[0..1];
//!      a clone hit during the ritual dies (presentation 8400) -> 4.
//!   3  `active = false`; done.
//!   4  `active = false`, SendData 23 -> 5.   5  service 8402 (the parent goes to ai[0] = 6) -> 6.
//!   6  the target check; a lost target runs service 8403 (despawn with the clones) -> 7.
//!   7  the spawn intro (SOUND 29/89) -> 8.   8  ai[0] == -1, the intro float (SOUND 29/105) -> 9.
//!   9  the attack switch: 0 pick (service 8404 the clone fan-out), 1 fan-out wait, 2 fireballs, 3 shadow bolts,
//!      4 lightning orb, 5 ritual, 6 stunned, 7 ancient lights, 8 ancient doom. Clone volleys are service 8405, the
//!      cultist's own shots service 8406 (damage scaled by difficulty in C#) -> 10 / 20.
//!   10 the own shot after a clone volley -> 20.
//!   11 ai[0] 5 at 30: service 8407 (the ritual) -> 12.   12 service 8408 (face the ritual projectile) -> 13.
//!   13 the ritual timer -> 20.
//!   20 the end-of-tick flags; done.
//!
//! Ids:
//!   presentation 8400  `HitEffect(i1, f0)`.
//!   service 8400       repack `Main.npc[i1]` into the context table (no answer).
//!   service 8401       the cultist hit during the ritual: kill up to 10 / 3 clones, set the ritual projectile ai[1] = -1.
//!   service 8402       `Main.npc[ai[3]]`: ai[0] = 6, ai[1] = 0, netUpdate.
//!   service 8403       the lost-target despawn (life = 0, HitEffect, active = false, SendData 28, the clones).
//!   service 8404       ai[0] 0, num13 == 0: move the cultist and its clones into the fan (i1 = the `player`
//!                      local's index, (f0, f1) = the `center` local).
//!   service 8405       the clone volley: i1 = shots per clone (1 or 5), i2 = 0 spread 30 deg / 1 spread 72 deg,
//!                      i3 = 1 fire (the netMode check), 0 only turn; i4 = the `player` local's index.
//!   service 8406       own projectile: (f0, f1) position, (f2, f3) velocity, i1 type, damage
//!                      `GetAttackDamage_ForProjectiles(f4, f5)`, ai0 = f6, ai1 = f7.
//!   service 8407       the ritual spawn (clones, positions, projectile 490, the cultist's new Center); i1 = the
//!                      `player` local's index.
//!   service 8408       face the ritual projectile (`(flag2 ? this : Main.npc[ai[3]]).ai[2]` key): localAI[2], direction.
//!   service 8409       ai[0] 7: the five ancient lights (522) with their velocities (draws in C#); i1 = the
//!                      `player` local's index, (f0, f1) = the `center` local.
//!   service 8410       ai[0] 8: the ancient doom placement loops (draws in C#).
//! Scratch: extra[0] flag3, extra[1] flag4, extra[2] the `player` local (its index: pristine does not re-read it
//! after the target check), scratch_f[0..2] `center`, scratch_f[2] num11 (ai[3] at the intro).

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_HIT_EFFECT: i32 = npc_family_id(84, 0);
pub const S_REFRESH: i32 = npc_family_id(84, 0);
pub const S_RITUAL_INTERRUPT: i32 = npc_family_id(84, 1);
pub const S_PARENT_HIT: i32 = npc_family_id(84, 2);
pub const S_GIVE_UP: i32 = npc_family_id(84, 3);
pub const S_FAN_OUT: i32 = npc_family_id(84, 4);
pub const S_CLONE_VOLLEY: i32 = npc_family_id(84, 5);
pub const S_OWN_SHOT: i32 = npc_family_id(84, 6);
pub const S_RITUAL: i32 = npc_family_id(84, 7);
pub const S_RITUAL_FACE: i32 = npc_family_id(84, 8);
pub const S_ANCIENT_LIGHTS: i32 = npc_family_id(84, 9);
pub const S_ANCIENT_DOOM: i32 = npc_family_id(84, 10);

const PH_SETUP: u16 = 1;
const PH_CLONE: u16 = 2;
const PH_CLONE_DEAD: u16 = 3;
const PH_CLONE_HIT: u16 = 4;
const PH_CLONE_HIT_PARENT: u16 = 5;
const PH_TARGET: u16 = 6;
const PH_INTRO: u16 = 7;
const PH_FLOAT: u16 = 8;
const PH_SWITCH: u16 = 9;
const PH_OWN_SHOT: u16 = 10;
const PH_RITUAL: u16 = 11;
const PH_RITUAL_FACE: u16 = 12;
const PH_RITUAL_TIMER: u16 = 13;
const PH_LIGHTS: u16 = 14;
const PH_END: u16 = 20;
const PH_DONE: u16 = 21;

/// The per-difficulty timings of the attack states.
struct Timings {
    num: i32,
    num2: i32,
    num3: i32,
    num4: i32,
    num5: i32,
    num6: i32,
    num7: i32,
    num8: i32,
}

fn timings(input: &NpcAiInput) -> Timings {
    let expert = input.expert_mode != 0;
    let ggw = input.get_good_world != 0;
    let mut t = Timings { num: 120, num2: 18, num3: 3, num4: 80, num5: 20, num6: 2, num7: 20, num8: 3 };
    if expert {
        t.num = 90;
    }
    if ggw {
        t.num -= 30;
    }
    if expert {
        t.num2 = 12;
        t.num3 = 4;
    }
    if ggw {
        t.num2 = 10;
        t.num3 = 5;
    }
    if expert {
        t.num4 = 40;
    }
    if ggw {
        t.num4 -= 20;
    }
    if expert {
        t.num5 = 30;
        t.num6 = 2;
    }
    t
}

fn half_life(r: &NpcRecord) -> bool {
    r.life <= r.life_max / 2
}

/// `Vector2.Normalize(v)`, then `HasNaNs` -> `(direction, 0)`.
fn normalize_or_dir(x: f32, y: f32, dir: i32) -> (f32, f32) {
    let (nx, ny) = xna_normalize(x, y);
    if nx.is_nan() || ny.is_nan() {
        (dir as f32, 0.0)
    } else {
        (nx, ny)
    }
}

fn own_shot(x: f32, y: f32, vx: f32, vy: f32, ty: i32, normal: f32, expert: f32, ai0: f32, ai1: f32) -> NpcCommand {
    svc(S_OWN_SHOT).i(1, ty).f(0, x).f(1, y).f(2, vx).f(3, vy).f(4, normal).f(5, expert).f(6, ai0).f(7, ai1)
}

fn reset_attack(r: &mut NpcRecord) {
    r.ai[0] = 0.0;
    r.ai[1] = 0.0;
    r.ai[3] += 1.0;
    r.velocity_x = 0.0;
    r.velocity_y = 0.0;
    r.net_update = 1;
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| {
        let input = state.input;
        let flag2 = state.record.npc_type == 439;
        match state.phase {
            0 => {
                let r = &state.record;
                if r.ai[0] != -1.0 && d_max(rng, 1000)? == 0 {
                    let style = d_range(rng, 88, 92)?;
                    let c = sound(29, r.position_x as i32, r.position_y as i32, style);
                    return yield_to(state, PH_SETUP, c);
                }
                go(state, PH_SETUP)
            }
            PH_SETUP => {
                state.extra[0] = 0;
                state.extra[1] = 0;
                let r = &mut state.record;
                if half_life(r) {
                    r.defense = (r.def_defense as f32 * 0.65) as i32;
                }
                if !flag2 {
                    let i = r.ai[3] as i32;
                    return yield_to(state, PH_CLONE, svc(S_REFRESH).i(1, i));
                }
                if r.ai[0] == 5.0 && r.ai[1] >= 120.0 && r.ai[1] < 420.0 && r.just_hit != 0 {
                    reset_attack(r);
                    return yield_to(state, PH_TARGET, svc(S_RITUAL_INTERRUPT));
                }
                go(state, PH_TARGET)
            }
            PH_CLONE => {
                let r = &mut state.record;
                let orphan = r.ai[3] < 0.0 || {
                    let p = npc_at(ctx, r.ai[3] as i32)?;
                    p.active == 0 || p.npc_type != 439
                };
                if orphan {
                    r.life = 0;
                    return yield_to(state, PH_CLONE_DEAD, pres(P_HIT_EFFECT).i(1, 0).f(0, 10.0));
                }
                let p = npc_at(ctx, r.ai[3] as i32)?;
                r.ai[0] = p.ai[0];
                r.ai[1] = p.ai[1];
                if r.ai[0] == 5.0 {
                    if r.just_hit != 0 {
                        r.life = 0;
                        return yield_to(state, PH_CLONE_HIT, pres(P_HIT_EFFECT).i(1, 0).f(0, 10.0));
                    }
                } else {
                    state.extra[0] = 1;
                    state.extra[1] = 1;
                }
                go(state, PH_TARGET)
            }
            PH_CLONE_DEAD => {
                state.record.active = 0;
                finish(state)
            }
            PH_CLONE_HIT => {
                state.record.active = 0;
                if input.net_mode != 1 {
                    let w = state.record.who_am_i;
                    return yield_to(state, PH_CLONE_HIT_PARENT, net_send(23, w, 0.0));
                }
                go(state, PH_CLONE_HIT_PARENT)
            }
            PH_CLONE_HIT_PARENT => yield_to(state, PH_TARGET, svc(S_PARENT_HIT)),
            PH_TARGET => {
                let r = &mut state.record;
                let (cx, cy) = r.center();
                state.scratch_f[0] = cx;
                state.scratch_f[1] = cy;
                let num10 = 5600.0f32;
                let bad = |p: &NpcPlayer| {
                    let (pcx, pcy) = p.center();
                    p.dead != 0 || p.active == 0 || len(pcx - cx, pcy - cy) > num10
                };
                let p = player_at(ctx, r.target)?;
                if r.target < 0 || r.target == 255 || bad(&p) {
                    target_closest(r, ctx, false)?;
                    r.net_update = 1;
                }
                let p = player_at(ctx, r.target)?;
                state.extra[2] = r.target;
                if bad(&p) {
                    return yield_to(state, PH_INTRO, svc(S_GIVE_UP));
                }
                go(state, PH_INTRO)
            }
            PH_INTRO => {
                let r = &mut state.record;
                state.scratch_f[2] = r.ai[3];
                if r.local_ai[0] == 0.0 {
                    let c = sound(29, r.position_x as i32, r.position_y as i32, 89);
                    r.local_ai[0] = 1.0;
                    r.alpha = 255;
                    r.rotation = 0.0;
                    if input.net_mode != 1 {
                        r.ai[0] = -1.0;
                        r.net_update = 1;
                    }
                    return yield_to(state, PH_FLOAT, c);
                }
                go(state, PH_FLOAT)
            }
            PH_FLOAT => {
                let r = &mut state.record;
                let mut c = None;
                if r.ai[0] == -1.0 {
                    r.alpha -= 5;
                    if r.alpha < 0 {
                        r.alpha = 0;
                    }
                    r.ai[1] += 1.0;
                    if r.ai[1] >= 420.0 {
                        r.ai[0] = 0.0;
                        r.ai[1] = 0.0;
                        r.net_update = 1;
                    } else if r.ai[1] > 360.0 {
                        r.velocity_x *= 0.95;
                        r.velocity_y *= 0.95;
                        if r.local_ai[2] != 13.0 {
                            c = Some(sound(29, r.position_x as i32, r.position_y as i32, 105));
                        }
                        r.local_ai[2] = 13.0;
                    } else if r.ai[1] > 300.0 {
                        r.velocity_x = -0.0;
                        r.velocity_y = -1.0;
                        r.local_ai[2] = 10.0;
                    } else if r.ai[1] > 120.0 {
                        r.local_ai[2] = 1.0;
                    } else {
                        r.local_ai[2] = 0.0;
                    }
                    state.extra[0] = 1;
                    state.extra[1] = 1;
                }
                match c {
                    Some(c) => yield_to(state, PH_SWITCH, c),
                    None => go(state, PH_SWITCH),
                }
            }
            PH_SWITCH => attack(state, ctx, rng),
            PH_OWN_SHOT => {
                // The cultist's own shot after the clone volley of ai[0] 2, 3 and 4 (the clones may have drawn).
                let r = &mut state.record;
                let a0 = r.ai[0];
                let p = player_at(ctx, state.extra[2])?;
                let (pcx, pcy) = p.center();
                let (cx, cy) = (state.scratch_f[0], state.scratch_f[1]);
                if a0 == 2.0 {
                    if input.net_mode != 1 {
                        let (vx, vy) = normalize_or_dir(pcx - cx + p.velocity_x * 20.0, pcy - cy + p.velocity_y * 20.0, r.direction);
                        let (ccx, ccy) = r.center();
                        let (x, y) = (ccx + (r.direction * 30) as f32, ccy + 12.0);
                        let c = own_shot(x, y, vx * 4.0, vy * 4.0, 464, 35.0, 25.0, 0.0, 1.0);
                        return yield_to(state, PH_RITUAL_TIMER, c);
                    }
                } else if a0 == 3.0 {
                    let num21 = sign(pcx - cx);
                    if num21 != 0 {
                        r.direction = num21;
                        r.sprite_direction = num21;
                    }
                    if input.net_mode != 1 {
                        let (vx, vy) = normalize_or_dir(pcx - cx + p.velocity_x * 20.0, pcy - cy + p.velocity_y * 20.0, r.direction);
                        let (ccx, ccy) = r.center();
                        let (x, y) = (ccx + (r.direction * 30) as f32, ccy + 12.0);
                        let s = 6.0 + rng.next_double() as f32 * 4.0;
                        let (sx, sy) = d_rotated_by_random(rng, vx * s, vy * s, 0.5235987901687622);
                        let c = own_shot(x, y, sx, sy, 467, 30.0, 20.0, 0.0, 0.0);
                        return yield_to(state, PH_RITUAL_TIMER, c);
                    }
                } else if a0 == 4.0 {
                    let t = timings(&input);
                    if (r.ai[1] - 20.0) as i32 % t.num4 == 0 {
                        let (ccx, ccy) = r.center();
                        let c = own_shot(ccx, ccy - 100.0, 0.0, 0.0, 465, 45.0, 30.0, 0.0, 0.0);
                        return yield_to(state, PH_RITUAL_TIMER, c);
                    }
                }
                go(state, PH_RITUAL_TIMER)
            }
            PH_LIGHTS => lights(state, ctx),
            PH_RITUAL => {
                let player = state.extra[2];
                yield_to(state, PH_RITUAL_FACE, svc(S_RITUAL).i(1, player))
            }
            PH_RITUAL_FACE => {
                state.extra[0] = 1;
                state.extra[1] = 1;
                state.record.alpha = 255;
                yield_to(state, PH_RITUAL_TIMER, svc(S_RITUAL_FACE))
            }
            PH_RITUAL_TIMER => {
                // The counter tail of the attack states 2, 3, 4 and 5 (the other states finish their own).
                let t = timings(&input);
                let r = &mut state.record;
                let a0 = r.ai[0];
                r.ai[1] += 1.0;
                if a0 == 2.0 {
                    if r.ai[1] >= (4 + t.num) as f32 {
                        reset_attack(r);
                    }
                } else if a0 == 3.0 {
                    if r.ai[1] >= (4 + t.num2 * t.num3) as f32 {
                        reset_attack(r);
                    }
                } else if a0 == 4.0 {
                    if r.ai[1] >= (20 + t.num4) as f32 {
                        reset_attack(r);
                    }
                } else if a0 == 5.0 {
                    if r.ai[1] >= 420.0 {
                        state.extra[1] = 1;
                        reset_attack(r);
                    }
                } else if a0 == 7.0 {
                    if r.ai[1] >= (4 + t.num5 * t.num6) as f32 {
                        reset_attack(r);
                    }
                } else if a0 == 8.0 && r.ai[1] >= (4 + t.num7 * t.num8) as f32 {
                    reset_attack(r);
                }
                go(state, PH_END)
            }
            PH_END => {
                let num11 = state.scratch_f[2];
                let r = &mut state.record;
                if !flag2 {
                    r.ai[3] = num11;
                }
                r.dont_take_damage = (state.extra[0] != 0) as u8;
                r.chaseable = (state.extra[1] == 0) as u8;
                finish(state)
            }
            PH_DONE => finish(state),
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

/// The ai[0] switch. States 2, 3, 4, 5, 7 and 8 end in `PH_RITUAL_TIMER` (their shared `ai[1]++` tail).
fn attack(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let t = timings(&input);
    let flag2 = state.record.npc_type == 439;
    let (cx, cy) = (state.scratch_f[0], state.scratch_f[1]);
    let player = state.extra[2];
    let r = &mut state.record;
    let a0 = r.ai[0];
    if a0 == 0.0 {
        if r.ai[1] == 0.0 {
            target_closest(r, ctx, false)?;
        }
        let p = player_at(ctx, player)?;
        let (pcx, _) = p.center();
        r.local_ai[2] = 10.0;
        let num12 = sign(pcx - cx);
        if num12 != 0 {
            r.direction = num12;
            r.sprite_direction = num12;
        }
        r.ai[1] += 1.0;
        if (r.ai[1] >= 40.0) & flag2 {
            let flag = half_life(r);
            let mut num13 = 0;
            let k = r.ai[3] as i32;
            if flag {
                match k {
                    0 | 2 | 4 | 6 | 8 | 10 | 12 => num13 = 0,
                    1 => num13 = 1,
                    3 | 7 => num13 = 5,
                    5 | 11 => num13 = 3,
                    9 => num13 = 2,
                    13 => {
                        num13 = 4;
                        r.ai[3] = -1.0;
                    }
                    _ => r.ai[3] = -1.0,
                }
            } else {
                match k {
                    0 | 2 | 4 | 6 | 8 | 10 => num13 = 0,
                    1 | 7 => num13 = 1,
                    3 | 9 => num13 = 2,
                    5 => num13 = 3,
                    11 => {
                        num13 = 4;
                        r.ai[3] = -1.0;
                    }
                    _ => r.ai[3] = -1.0,
                }
            }
            let mut max_value = 6;
            if r.life < r.life_max / 3 {
                max_value = 4;
            }
            if r.life < r.life_max / 4 {
                max_value = 3;
            }
            if ((input.expert_mode != 0) & flag) && d_max(rng, max_value)? == 0 && num13 != 0 && num13 != 4 && num13 != 5 && count_npcs(ctx, 523) < 10 {
                num13 = 6;
            }
            let fan = num13 == 0;
            match num13 {
                1 => {
                    r.ai[0] = 3.0;
                    r.ai[1] = 0.0;
                }
                2 => {
                    r.ai[0] = 2.0;
                    r.ai[1] = 0.0;
                }
                3 => {
                    r.ai[0] = 4.0;
                    r.ai[1] = 0.0;
                }
                4 => {
                    r.ai[0] = 5.0;
                    r.ai[1] = 0.0;
                }
                5 => {
                    r.ai[0] = 7.0;
                    r.ai[1] = 0.0;
                }
                6 => {
                    r.ai[0] = 8.0;
                    r.ai[1] = 0.0;
                }
                _ => {}
            }
            r.net_update = 1;
            if fan {
                // The fan-out runs before the switch in pristine; the switch does not touch what it reads (the
                // clones and this NPC's position/velocity), so it runs after it here.
                return yield_to(state, PH_END, svc(S_FAN_OUT).i(1, player).f(0, cx).f(1, cy));
            }
        }
        return go(state, PH_END);
    }
    if a0 == 1.0 {
        state.extra[0] = 1;
        r.local_ai[2] = 10.0;
        if (r.ai[1] as i32) as f32 % 2.0 != 0.0 && r.ai[1] != 1.0 {
            r.position_x -= r.velocity_x;
            r.position_y -= r.velocity_y;
        }
        r.ai[1] -= 1.0;
        if r.ai[1] <= 0.0 {
            reset_attack(r);
        }
        return go(state, PH_END);
    }
    if a0 == 2.0 {
        r.local_ai[2] = 11.0;
        if ((r.ai[1] >= 4.0) & flag2) && (r.ai[1] - 4.0) as i32 % t.num == 0 {
            if input.net_mode != 1 {
                return yield_to(state, PH_OWN_SHOT, svc(S_CLONE_VOLLEY).i(1, 1).i(2, 0).i(3, 1).i(4, player));
            }
            return go(state, PH_OWN_SHOT);
        }
        return go(state, PH_RITUAL_TIMER);
    }
    if a0 == 3.0 {
        r.local_ai[2] = 11.0;
        if ((r.ai[1] >= 4.0) & flag2) && (r.ai[1] - 4.0) as i32 % t.num2 == 0 {
            if (r.ai[1] - 4.0) as i32 / t.num2 == 2 && input.net_mode != 1 {
                return yield_to(state, PH_OWN_SHOT, svc(S_CLONE_VOLLEY).i(1, 1).i(2, 0).i(3, 1).i(4, player));
            }
            return go(state, PH_OWN_SHOT);
        }
        return go(state, PH_RITUAL_TIMER);
    }
    if a0 == 4.0 {
        r.local_ai[2] = if flag2 { 12.0 } else { 11.0 };
        if ((r.ai[1] == 20.0) & flag2) && input.net_mode != 1 {
            return yield_to(state, PH_OWN_SHOT, svc(S_CLONE_VOLLEY).i(1, 1).i(2, 0).i(3, 1).i(4, player));
        }
        return go(state, PH_RITUAL_TIMER);
    }
    if a0 == 5.0 {
        r.local_ai[2] = 10.0;
        let a1 = r.ai[1];
        if (0.0..30.0).contains(&a1) {
            state.extra[0] = 1;
            state.extra[1] = 1;
            let num26 = (a1 - 0.0) / 30.0;
            r.alpha = (num26 * 255.0) as i32;
        } else if (30.0..90.0).contains(&a1) {
            if (a1 == 30.0 && input.net_mode != 1) & flag2 {
                r.local_ai[1] += 1.0;
                return go(state, PH_RITUAL);
            }
            return go(state, PH_RITUAL_FACE);
        } else if (90.0..120.0).contains(&a1) {
            state.extra[0] = 1;
            state.extra[1] = 1;
            let num39 = (a1 - 90.0) / 30.0;
            r.alpha = 255 - (num39 * 255.0) as i32;
        } else if (120.0..420.0).contains(&a1) {
            state.extra[1] = 1;
            r.alpha = 0;
            return yield_to(state, PH_RITUAL_TIMER, svc(S_RITUAL_FACE));
        }
        return go(state, PH_RITUAL_TIMER);
    }
    if a0 == 6.0 {
        r.local_ai[2] = 13.0;
        r.ai[1] += 1.0;
        if r.ai[1] >= 120.0 {
            reset_attack(r);
        }
        return go(state, PH_END);
    }
    if a0 == 7.0 {
        r.local_ai[2] = 11.0;
        if ((r.ai[1] >= 4.0) & flag2) && (r.ai[1] - 4.0) as i32 % t.num5 == 0 {
            // The clone volley (five each), then the cultist turns and casts its own lights.
            let clones = (r.ai[1] - 4.0) as i32 / t.num5 == 2;
            let fire = (input.net_mode != 1) as i32;
            if clones {
                return yield_to(state, PH_LIGHTS, svc(S_CLONE_VOLLEY).i(1, 5).i(2, 1).i(3, fire).i(4, player));
            }
            return go(state, PH_LIGHTS);
        }
        return go(state, PH_RITUAL_TIMER);
    }
    if a0 == 8.0 {
        r.local_ai[2] = 13.0;
        if ((r.ai[1] >= 4.0) & flag2) && (r.ai[1] - 4.0) as i32 % t.num7 == 0 {
            let p = player_at(ctx, player)?;
            let (pcx, _) = p.center();
            let num51 = sign(pcx - cx);
            if num51 != 0 {
                r.direction = num51;
                r.sprite_direction = num51;
            }
            if input.net_mode != 1 {
                return yield_to(state, PH_RITUAL_TIMER, svc(S_ANCIENT_DOOM));
            }
        }
        return go(state, PH_RITUAL_TIMER);
    }
    let _ = cy;
    go(state, PH_END)
}

/// ai[0] 7 after the clone volley: turn, then the ancient lights (service 8409).
fn lights(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    let input = state.input;
    let (cx, cy) = (state.scratch_f[0], state.scratch_f[1]);
    let player = state.extra[2];
    let p = player_at(ctx, player)?;
    let r = &mut state.record;
    let (pcx, _) = p.center();
    let num44 = sign(pcx - cx);
    if num44 != 0 {
        r.direction = num44;
        r.sprite_direction = num44;
    }
    if input.net_mode != 1 {
        return yield_to(state, PH_RITUAL_TIMER, svc(S_ANCIENT_LIGHTS).i(1, player).f(0, cx).f(1, cy));
    }
    go(state, PH_RITUAL_TIMER)
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    fn cultist() -> NpcRecord {
        let mut r = npc(84, 439);
        r.target = 0;
        r.local_ai[0] = 1.0;
        r.life_max = 1000;
        r.life = 1000;
        r
    }

    #[test]
    fn intro_then_picks_an_attack() {
        let t = world();
        let mut r = npc(84, 439);
        r.target = 0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(cs.iter().any(|c| c.kind == NPC_CMD_SOUND && c.ints[3] == 89));
        assert_eq!(({ out.ai }[0], { out.ai }[1], { out.alpha }), (-1.0, 1.0, 250));
        assert_eq!(({ out.dont_take_damage }, { out.chaseable }), (1, 0));
        let mut r = cultist();
        r.ai = [0.0, 39.0, 0.0, 1.0];
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(cs.iter().all(|c| c.kind != NPC_CMD_SERVICE || c.ints[0] != S_FAN_OUT));
        assert_eq!(({ out.ai }[0], { out.ai }[1]), (3.0, 0.0), "ai[3] 1 picks the shadow bolts");
        let mut r = cultist();
        r.ai = [0.0, 39.0, 0.0, 0.0];
        let (_, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(ids(&cs).contains(&(NPC_CMD_SERVICE, S_FAN_OUT)));
    }

    #[test]
    fn attacks_fire_their_volleys() {
        let t = world();
        for (a0, a1, expect) in [(2.0f32, 4.0f32, 464), (3.0, 4.0, 467), (4.0, 20.0, 465)] {
            let mut r = cultist();
            r.ai = [a0, a1, 0.0, 2.0];
            let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
            let shot = cs.iter().find(|c| c.kind == NPC_CMD_SERVICE && c.ints[0] == S_OWN_SHOT).expect("own shot");
            assert_eq!({ shot.ints }[1], expect);
            assert_eq!({ out.ai }[1], a1 + 1.0);
        }
        // Ancient lights: the cultist turns and casts.
        let mut r = cultist();
        r.ai = [7.0, 4.0, 0.0, 2.0];
        let (_, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(ids(&cs).contains(&(NPC_CMD_SERVICE, S_ANCIENT_LIGHTS)));
        // The ritual at 30.
        let mut r = cultist();
        r.ai = [5.0, 30.0, 0.0, 2.0];
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_RITUAL), (NPC_CMD_SERVICE, S_RITUAL_FACE)]);
        assert_eq!(({ out.local_ai }[1], { out.alpha }, { out.ai }[1]), (1.0, 255, 31.0));
    }

    #[test]
    fn orphan_clone_dies() {
        let t = world();
        let mut r = npc(84, 440);
        r.ai[3] = 7.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH), (NPC_CMD_PRESENTATION, P_HIT_EFFECT)]);
        assert_eq!(({ out.life }, { out.active }), (0, 0));
    }
}
