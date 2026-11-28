//! NPC AI style 30 (pristine NPC.cs 26579, the `aiStyle == 30` block of `AI()`): Retinazer (125), with the Mechdusa
//! (mech queen) formation.
//!
//! Phases:
//!   0  target check, the turn toward the target, `Next(5)` -> eye dust (presentation 3000) -> 1, else 1 inline.
//!   1  world facts (service 3000; it also runs the twins' DiscourageDespawn loop) -> 2.
//!   2  day / dead despawn (done), else the stage: stage 0 (hover + lasers, dash) -> service 3001 for a shot -> 3,
//!      else done; stages 1/2 (the transformation spin): presentation 3001 when a stage ends -> 4, else 4 inline;
//!      stage 3: damage / defense, HitSound (presentation 3002) -> 6.
//!   3  stage 0 shot: the spread draws, SPAWN_PROJECTILE 83 -> 31.  31: the stage 0 life check; done.
//!   4  the spin dust (presentation 3003) -> 5.  5: the spin drag; done.
//!   6  stage 3: hover + laser (service 3001 -> 7 -> SPAWN_PROJECTILE 100 -> 8 -> done) or the side strafe + laser
//!      (service 3001 -> 9 -> SPAWN_PROJECTILE 100 -> 10 -> the strafe timer; done).
//! Ids:
//!   presentation 3000  `Dust.NewDust(..., 5, velocity.X, 2f)` with velocity scaled by (0.5, 0.1).
//!   presentation 3001  stage end: SOUND 3, 2x gores 143/7/6, 20 dust 5, SOUND 15/0 (draws in C#).
//!   presentation 3002  `HitSound = SoundID.NPCHit4`.
//!   presentation 3003  the per-tick spin dust 5 with its two `Next(-30, 31)` (draws in C#).
//!   service 3000       i1 = dead2: runs the DiscourageDespawn loop when netMode != 1, !IsItDay, !dead2, timeLeft < 10;
//!                      bool bit0 = IsMechQueenUp, bit1 = npcsFoundForCheckActive[135]; with the mech queen up the
//!                      formation point (vector36): int = its X as float bits, float = its Y.
//!   service 3001       int = GetAttackDamage_ForProjectiles(f0, f1).
//! Locals over yields: extra[0] dead2, extra[1] the service 3000 bits, scratch_f[0] num427, scratch_f[1..3] vector36.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_EYE_DUST: i32 = npc_family_id(30, 0);
pub const P_STAGE_END: i32 = npc_family_id(30, 1);
pub const P_HIT4: i32 = npc_family_id(30, 2);
pub const P_SPIN_DUST: i32 = npc_family_id(30, 3);
pub const S_FACTS: i32 = npc_family_id(30, 0);
pub const S_DAMAGE: i32 = npc_family_id(30, 1);

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

fn cmd(kind: u16, id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    c
}

fn damage(normal: f32, expert: f32) -> NpcCommand {
    let mut c = cmd(NPC_CMD_SERVICE, S_DAMAGE);
    c.floats[0] = normal;
    c.floats[1] = expert;
    c
}

fn projectile(state: &NpcAiState, x: f32, y: f32, vx: f32, vy: f32, ty: i32, dmg: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c.floats[4] = 0.0;
    c.ints[0] = ty;
    c.ints[1] = dmg;
    c.ints[2] = state.input.my_player;
    c
}

fn sqrt32(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn draw(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

/// The per-axis velocity chase used three times (step `a`, double step when crossing zero).
fn chase(mut v: f32, target: f32, a: f32) -> f32 {
    if v < target {
        v += a;
        if v < 0.0 && target > 0.0 {
            v += a;
        }
    } else if v > target {
        v -= a;
        if v > 0.0 && target < 0.0 {
            v -= a;
        }
    }
    v
}

fn below(life: i32, life_max: i32, f: f64) -> bool {
    (life as f64) < life_max as f64 * f
}

fn player(ctx: &NpcContext, t: i32) -> Result<NpcPlayer, i32> {
    ctx.player(t).copied().ok_or(NPC_ERR_TABLE)
}

fn center_half(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 * 0.5, r.position_y + r.height as f32 * 0.5)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    loop {
        if let Some(c) = step(state, &mut host, ctx, rng)? {
            return Ok(c);
        }
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    match state.phase {
        0 => {
            let r = &mut state.record;
            let t = r.target;
            let need = t < 0 || t == 255 || {
                let p = player(ctx, t)?;
                p.dead != 0 || p.active == 0
            };
            if need {
                target_closest(r, ctx, true)?;
            }
            let p = player(ctx, r.target)?;
            state.extra[0] = (p.dead != 0) as i32;
            let num425 = r.position_x + (r.width / 2) as f32 - p.position_x - (p.width / 2) as f32;
            let num426 = r.position_y + r.height as f32 - 59.0 - p.position_y - (p.height / 2) as f32;
            let mut num427 = to_rotation(num425, num426) + 1.57;
            if num427 < 0.0 {
                num427 += 6.283;
            } else if num427 as f64 > 6.283 {
                num427 -= 6.283;
            }
            let num428 = 0.1f32;
            if r.rotation < num427 {
                if (num427 - r.rotation) as f64 > 3.1415 {
                    r.rotation -= num428;
                } else {
                    r.rotation += num428;
                }
            } else if r.rotation > num427 {
                if (r.rotation - num427) as f64 > 3.1415 {
                    r.rotation += num428;
                } else {
                    r.rotation -= num428;
                }
            }
            if r.rotation > num427 - num428 && r.rotation < num427 + num428 {
                r.rotation = num427;
            }
            if r.rotation < 0.0 {
                r.rotation += 6.283;
            } else if r.rotation as f64 > 6.283 {
                r.rotation -= 6.283;
            }
            if r.rotation > num427 - num428 && r.rotation < num427 + num428 {
                r.rotation = num427;
            }
            state.scratch_f[0] = num427;
            if draw(rng, 0, 5)? == 0 {
                return wait(state, 1, cmd(NPC_CMD_PRESENTATION, P_EYE_DUST));
            }
            state.phase = 1;
        }
        1 => {
            host.take();
            let mut c = cmd(NPC_CMD_SERVICE, S_FACTS);
            c.ints[1] = state.extra[0];
            return wait(state, 2, c);
        }
        2 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let bits = h.bool_value as i32;
            state.extra[1] = bits;
            let mech = bits & 1 != 0;
            if mech {
                state.scratch_f[1] = f32::from_bits(h.int_value as u32);
                state.scratch_f[2] = h.float_value;
            } else {
                state.scratch_f[1] = 0.0;
                state.scratch_f[2] = 0.0;
            }
            let dead2 = state.extra[0] != 0;
            let is_day = input.remix_world == 0 && input.day_time != 0;
            let r = &mut state.record;
            r.reflects_projectiles = 0;
            if is_day | dead2 {
                r.velocity_y -= 0.04;
                if r.time_left > 10 {
                    r.time_left = 10;
                }
                r.despawn_encouraged = 1;
                return finish(state);
            }
            if r.ai[0] == 0.0 {
                return stage0(state, ctx);
            }
            if r.ai[0] == 1.0 || r.ai[0] == 2.0 {
                if mech {
                    r.reflects_projectiles = 1;
                }
                if r.ai[0] == 1.0 {
                    r.ai[2] += 0.005;
                    if r.ai[2] as f64 > 0.5 {
                        r.ai[2] = 0.5;
                    }
                } else {
                    r.ai[2] -= 0.005;
                    if r.ai[2] < 0.0 {
                        r.ai[2] = 0.0;
                    }
                }
                r.rotation += r.ai[2];
                r.ai[1] += 1.0;
                if r.ai[1] >= 100.0 {
                    r.ai[0] += 1.0;
                    r.ai[1] = 0.0;
                    if r.ai[0] == 3.0 {
                        r.ai[2] = 0.0;
                    } else {
                        return wait(state, 4, cmd(NPC_CMD_PRESENTATION, P_STAGE_END));
                    }
                }
                state.phase = 4;
                return Ok(None);
            }
            r.damage = (r.def_damage as f64 * 1.5) as i32;
            r.defense = r.def_defense + 10;
            return wait(state, 6, cmd(NPC_CMD_PRESENTATION, P_HIT4));
        }
        3 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let r = &state.record;
            let p = player(ctx, r.target)?;
            let (mut vx, mut vy) = center_half(r);
            let mut num435 = p.position_x + (p.width / 2) as f32 - vx;
            let mut num436 = p.position_y + (p.height / 2) as f32 - vy;
            let num442 = if expert { 10.5f32 } else { 9.0 };
            let mut num437 = sqrt32(num435, num436);
            num437 = num442 / num437;
            num435 *= num437;
            num436 *= num437;
            num435 += draw(rng, -40, 41)? as f32 * 0.08;
            num436 += draw(rng, -40, 41)? as f32 * 0.08;
            vx += num435 * 15.0;
            vy += num436 * 15.0;
            let c = projectile(state, vx, vy, num435, num436, 83, h.int_value);
            return wait(state, 31, c);
        }
        31 => {
            host.take();
            stage0_tail(&mut state.record);
            return finish(state);
        }
        4 => {
            host.take();
            return wait(state, 5, cmd(NPC_CMD_PRESENTATION, P_SPIN_DUST));
        }
        5 => {
            host.take();
            let r = &mut state.record;
            r.velocity_x *= 0.98;
            r.velocity_y *= 0.98;
            if r.velocity_x as f64 > -0.1 && (r.velocity_x as f64) < 0.1 {
                r.velocity_x = 0.0;
            }
            if r.velocity_y as f64 > -0.1 && (r.velocity_y as f64) < 0.1 {
                r.velocity_y = 0.0;
            }
            return finish(state);
        }
        6 => {
            host.take();
            if state.record.ai[1] == 0.0 {
                return stage3_hover(state, ctx);
            }
            return stage3_strafe(state, ctx);
        }
        7 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let r = &state.record;
            let p = player(ctx, r.target)?;
            let (mut vx, mut vy) = center_half(r);
            let mut num453 = p.position_x + (p.width / 2) as f32 - vx;
            let mut num454 = p.position_y + (p.height / 2) as f32 - vy;
            let num457 = if expert { 10.0f32 } else { 8.5 };
            let mut num455 = sqrt32(num453, num454);
            num455 = num457 / num455;
            num453 *= num455;
            num454 *= num455;
            vx += num453 * 15.0;
            vy += num454 * 15.0;
            let c = projectile(state, vx, vy, num453, num454, 100, h.int_value);
            return wait(state, 8, c);
        }
        8 => {
            host.take();
            return finish(state);
        }
        9 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let r = &state.record;
            let p = player(ctx, r.target)?;
            let (mut vx, mut vy) = center_half(r);
            let mut num463 = p.position_x + (p.width / 2) as f32 - vx;
            let mut num464 = p.position_y + (p.height / 2) as f32 - vy;
            let num466 = 9.0f32;
            let mut num465 = sqrt32(num463, num464);
            num465 = num466 / num465;
            num463 *= num465;
            num464 *= num465;
            vx += num463 * 15.0;
            vy += num464 * 15.0;
            let c = projectile(state, vx, vy, num463, num464, 100, h.int_value);
            return wait(state, 10, c);
        }
        10 => {
            host.take();
            strafe_tail(state, ctx)?;
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

fn stage0_tail(r: &mut NpcRecord) {
    if below(r.life, r.life_max, 0.4) {
        r.ai[0] = 1.0;
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
        r.net_update = 1;
    }
}

fn stage0(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let ggw = input.get_good_world != 0;
    let mech = state.extra[1] & 1 != 0;
    let found135 = state.extra[1] & 2 != 0;
    let (v36x, v36y) = (state.scratch_f[1], state.scratch_f[2]);
    let num427 = state.scratch_f[0];
    let r = &mut state.record;
    let p = player(ctx, r.target)?;
    if r.ai[1] == 0.0 {
        let mut num432 = 7.0f32;
        let mut num433 = 0.1f32;
        if expert {
            num432 = 8.25;
            num433 = 0.115;
        }
        if ggw {
            num432 *= 1.15;
            num433 *= 1.15;
        }
        let mut num434 = 1;
        if r.position_x + ((r.width / 2) as f32) < p.position_x + p.width as f32 {
            num434 = -1;
        }
        let (v38x, v38y) = center_half(r);
        let mut num435 = p.position_x + (p.width / 2) as f32 + (num434 * 300) as f32 - v38x;
        let mut num436 = p.position_y + (p.height / 2) as f32 - 300.0 - v38y;
        if mech {
            num432 = 14.0;
            num435 = v36x;
            num436 = v36y;
            num435 -= v38x;
            num436 -= v38y;
        }
        let mut num437 = sqrt32(num435, num436);
        let num438 = num437;
        if mech {
            if num437 > num432 {
                num437 = num432 / num437;
                num435 *= num437;
                num436 *= num437;
            }
            let num439 = 60.0f32;
            r.velocity_x = (r.velocity_x * (num439 - 1.0) + num435) / num439;
            r.velocity_y = (r.velocity_y * (num439 - 1.0) + num436) / num439;
        } else {
            num437 = num432 / num437;
            num435 *= num437;
            num436 *= num437;
            r.velocity_x = chase(r.velocity_x, num435, num433);
            r.velocity_y = chase(r.velocity_y, num436, num433);
        }
        let mut num440 = 600;
        let mut num441 = 60;
        if mech {
            num440 = 1200;
            num441 = if !found135 { 90 } else { 120 };
        }
        r.ai[2] += 1.0;
        if r.ai[2] >= num440 as f32 {
            r.ai[1] = 1.0;
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            r.target = 255;
            r.net_update = 1;
        } else if r.position_y + (r.height as f32) < p.position_y && num438 < 400.0 {
            if p.dead == 0 {
                r.ai[3] += 1.0;
                for f in [0.9, 0.8, 0.7, 0.6] {
                    if expert && below(r.life, r.life_max, f) {
                        r.ai[3] += 0.3;
                    }
                }
                if ggw {
                    r.ai[3] += 0.5;
                }
            }
            if r.ai[3] >= num441 as f32 {
                r.ai[3] = 0.0;
                if input.net_mode != 1 {
                    return wait(state, 3, damage(20.0, 19.0));
                }
            }
        }
    } else if r.ai[1] == 1.0 {
        r.rotation = num427;
        let mut num445 = 12.0f32;
        if expert {
            num445 = 15.0;
        }
        if ggw {
            num445 += 2.0;
        }
        let (vx, vy) = center_half(r);
        let num446 = p.position_x + (p.width / 2) as f32 - vx;
        let num447 = p.position_y + (p.height / 2) as f32 - vy;
        let mut num448 = sqrt32(num446, num447);
        num448 = num445 / num448;
        r.velocity_x = num446 * num448;
        r.velocity_y = num447 * num448;
        r.ai[1] = 2.0;
    } else if r.ai[1] == 2.0 {
        r.ai[2] += 1.0;
        if r.ai[2] >= 25.0 {
            r.velocity_x *= 0.96;
            r.velocity_y *= 0.96;
            if r.velocity_x as f64 > -0.1 && (r.velocity_x as f64) < 0.1 {
                r.velocity_x = 0.0;
            }
            if r.velocity_y as f64 > -0.1 && (r.velocity_y as f64) < 0.1 {
                r.velocity_y = 0.0;
            }
        } else {
            r.rotation = to_rotation(r.velocity_x, r.velocity_y) - 1.57;
        }
        if r.ai[2] >= 70.0 {
            r.ai[3] += 1.0;
            r.ai[2] = 0.0;
            r.target = 255;
            r.rotation = num427;
            if r.ai[3] >= 4.0 {
                r.ai[1] = 0.0;
                r.ai[3] = 0.0;
            } else {
                r.ai[1] = 1.0;
            }
        }
    }
    stage0_tail(r);
    finish(state)
}

fn stage3_hover(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let mech = state.extra[1] & 1 != 0;
    let (v36x, v36y) = (state.scratch_f[1], state.scratch_f[2]);
    let r = &mut state.record;
    let p = player(ctx, r.target)?;
    let mut num451 = 8.0f32;
    let mut num452 = 0.15f32;
    if expert {
        num451 = 9.5;
        num452 = 0.175;
    }
    if input.get_good_world != 0 {
        num451 *= 1.15;
        num452 *= 1.15;
    }
    let (v40x, v40y) = center_half(r);
    let mut num453 = p.position_x + (p.width / 2) as f32 - v40x;
    let mut num454 = p.position_y + (p.height / 2) as f32 - 300.0 - v40y;
    if mech {
        num451 = 14.0;
        num453 = v36x;
        num454 = v36y;
        num453 -= v40x;
        num454 -= v40y;
    }
    let mut num455 = sqrt32(num453, num454);
    if mech {
        if num455 > num451 {
            num455 = num451 / num455;
            num453 *= num455;
            num454 *= num455;
        }
        r.velocity_x = (r.velocity_x * 4.0 + num453) / 5.0;
        r.velocity_y = (r.velocity_y * 4.0 + num454) / 5.0;
    } else {
        num455 = num451 / num455;
        num453 *= num455;
        num454 *= num455;
        r.velocity_x = chase(r.velocity_x, num453, num452);
        r.velocity_y = chase(r.velocity_y, num454, num452);
    }
    let num456 = if mech { 1200 } else { 300 };
    r.ai[2] += 1.0;
    if r.ai[2] >= num456 as f32 {
        r.ai[1] = 1.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
        target_closest(r, ctx, true)?;
        r.net_update = 1;
    }
    let p = player(ctx, r.target)?;
    let (v40x, v40y) = center_half(r);
    let num453 = p.position_x + (p.width / 2) as f32 - v40x;
    let num454 = p.position_y + (p.height / 2) as f32 - v40y;
    r.rotation = to_rotation(num453, num454) - 1.57;
    if input.net_mode == 1 {
        return finish(state);
    }
    r.local_ai[1] += 1.0;
    if below(r.life, r.life_max, 0.75) {
        r.local_ai[1] += 1.0;
    }
    if below(r.life, r.life_max, 0.5) {
        r.local_ai[1] += 1.0;
    }
    if below(r.life, r.life_max, 0.25) {
        r.local_ai[1] += 1.0;
    }
    if below(r.life, r.life_max, 0.1) {
        r.local_ai[1] += 2.0;
    }
    if r.local_ai[1] > 180.0 && can_hit_player(r, &p)? {
        r.local_ai[1] = 0.0;
        return wait(state, 7, damage(25.0, 23.0));
    }
    finish(state)
}

fn stage3_strafe(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let r = &mut state.record;
    let p = player(ctx, r.target)?;
    let mut num460 = 1;
    if r.position_x + ((r.width / 2) as f32) < p.position_x + p.width as f32 {
        num460 = -1;
    }
    let mut num461 = 8.0f32;
    let mut num462 = 0.2f32;
    if expert {
        num461 = 9.5;
        num462 = 0.25;
    }
    if input.get_good_world != 0 {
        num461 *= 1.15;
        num462 *= 1.15;
    }
    let (vx, vy) = center_half(r);
    let mut num463 = p.position_x + (p.width / 2) as f32 + (num460 * 340) as f32 - vx;
    let mut num464 = p.position_y + (p.height / 2) as f32 - vy;
    let mut num465 = sqrt32(num463, num464);
    num465 = num461 / num465;
    num463 *= num465;
    num464 *= num465;
    r.velocity_x = chase(r.velocity_x, num463, num462);
    r.velocity_y = chase(r.velocity_y, num464, num462);
    let (vx, vy) = center_half(r);
    let num463 = p.position_x + (p.width / 2) as f32 - vx;
    let num464 = p.position_y + (p.height / 2) as f32 - vy;
    r.rotation = to_rotation(num463, num464) - 1.57;
    if input.net_mode != 1 {
        r.local_ai[1] += 1.0;
        if below(r.life, r.life_max, 0.75) {
            r.local_ai[1] += 0.5;
        }
        if below(r.life, r.life_max, 0.5) {
            r.local_ai[1] += 0.75;
        }
        if below(r.life, r.life_max, 0.25) {
            r.local_ai[1] += 1.0;
        }
        if below(r.life, r.life_max, 0.1) {
            r.local_ai[1] += 1.5;
        }
        if expert {
            r.local_ai[1] += 1.5;
        }
        if r.local_ai[1] > 60.0 && can_hit_player(r, &p)? {
            r.local_ai[1] = 0.0;
            return wait(state, 9, damage(18.0, 17.0));
        }
    }
    strafe_tail(state, ctx)?;
    finish(state)
}

fn strafe_tail(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let r = &mut state.record;
    r.ai[2] += 1.0;
    if r.ai[2] >= 180.0 {
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
        target_closest(r, ctx, true)?;
        r.net_update = 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run one call; `host` answers each command. Stops at a pump error (no tile grid in unit tests).
    fn run(record: NpcRecord, input: NpcAiInput, seed: i32, host: impl Fn(&NpcCommand) -> NpcHostResult) -> (NpcRecord, Vec<NpcCommand>, Result<(), i32>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1000.0, position_y: 1500.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 30, input, record, ..NpcAiState::default() };
        let mut out = vec![];
        let mut c = match advance(&mut state, None, &ctx, &mut rng) {
            Ok(c) => c,
            Err(e) => return (state.record, out, Err(e)),
        };
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 16);
            c = match advance(&mut state, Some(&host(&c)), &ctx, &mut rng) {
                Ok(c) => c,
                Err(e) => return (state.record, out, Err(e)),
            };
        }
        (state.record, out, Ok(()))
    }

    fn eye() -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: 125,
            ai_style: 30,
            position_x: 1300.0,
            position_y: 1000.0,
            width: 100,
            height: 110,
            direction: 1,
            target: 255,
            old_target: 255,
            life: 20000,
            life_max: 20000,
            def_damage: 50,
            def_defense: 10,
            time_left: 750,
            ..NpcRecord::default()
        }
    }

    fn plain(_: &NpcCommand) -> NpcHostResult {
        NpcHostResult::default()
    }

    #[test]
    fn day_despawns() {
        let (r, cs, end) = run(eye(), NpcAiInput { day_time: 1, ..NpcAiInput::default() }, 1, plain);
        end.unwrap();
        assert!(cs.iter().any(|c| c.kind == NPC_CMD_SERVICE && c.ints[0] == S_FACTS));
        assert_eq!(({ r.velocity_y }, { r.time_left }, { r.despawn_encouraged }), (-0.04, 10, 1));
    }

    #[test]
    fn stage0_hovers_and_fires_on_the_counter() {
        let mut s = eye();
        s.target = 0;
        s.ai = [0.0, 0.0, 0.0, 59.5];
        s.position_y = 1300.0; // above the player, under 400 px from the hover point
        let (r, cs, end) = run(s, NpcAiInput::default(), 3, |c| NpcHostResult { int_value: if c.ints[0] == S_DAMAGE && c.kind == NPC_CMD_SERVICE { 40 } else { 0 }, ..NpcHostResult::default() });
        end.unwrap();
        let shot = cs.iter().find(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).expect("laser");
        assert_eq!(({ shot.ints }[0], { shot.ints }[1]), (83, 40));
        assert_eq!({ r.ai }[3], 0.0);
        assert_eq!({ r.ai }[2], 1.0);
    }

    #[test]
    fn stage0_drops_to_the_transformation_under_40_percent() {
        let mut s = eye();
        s.target = 0;
        s.life = 7000;
        let (r, _, end) = run(s, NpcAiInput::default(), 4, plain);
        end.unwrap();
        assert_eq!({ r.ai }[0], 1.0);
    }

    #[test]
    fn spin_stage_end_shows_the_gores() {
        let mut s = eye();
        s.target = 0;
        s.ai = [1.0, 99.0, 0.0, 0.0];
        let (r, cs, end) = run(s, NpcAiInput::default(), 5, plain);
        end.unwrap();
        assert!(cs.iter().any(|c| c.kind == NPC_CMD_PRESENTATION && c.ints[0] == P_STAGE_END));
        assert!(cs.iter().any(|c| c.kind == NPC_CMD_PRESENTATION && c.ints[0] == P_SPIN_DUST));
        assert_eq!({ r.ai }[0], 2.0);
    }

    #[test]
    fn stage3_sets_damage_and_strafes() {
        let mut s = eye();
        s.target = 0;
        s.ai = [3.0, 1.0, 0.0, 0.0];
        let (r, cs, _) = run(s, NpcAiInput::default(), 6, plain);
        assert!(cs.iter().any(|c| c.kind == NPC_CMD_PRESENTATION && c.ints[0] == P_HIT4));
        assert_eq!(({ r.damage }, { r.defense }), (75, 20));
    }

    #[test]
    fn mech_queen_formation_point_is_used() {
        let mut s = eye();
        s.target = 0;
        let fx: f32 = 1350.0;
        let (r, _, end) = run(s, NpcAiInput::default(), 7, move |c| {
            if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_FACTS {
                NpcHostResult { bool_value: 1, int_value: fx.to_bits() as i32, float_value: 1055.0, ..NpcHostResult::default() }
            } else {
                NpcHostResult::default()
            }
        });
        end.unwrap();
        // vector36 is at the centre: no pull.
        assert_eq!(({ r.velocity_x }, { r.velocity_y }), (0.0, 0.0));
    }
}
