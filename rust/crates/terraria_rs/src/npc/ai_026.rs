//! NPC AI style 26, `NPC.AI_026_Unicorns` (pristine NPC.cs 63111): unicorns, wolves, headless horsemen, hellhounds,
//! Scutlix-like runners (410 Starbase tank, 423 Nebula floater... the 26 family) and the tumbleweed 546.
//!
//! Native: the whole simulation (stuck counter, targeting, the run / brake / jump logic, the step-up and jump tile
//! probes on the native grid) and every draw outside host calls. Host: projectiles with scaled damage, dust/light, the
//! player zone flags and the world flags that are not inputs (pumpkin moon, wind).
//!
//! Locals that survive a yield: extra[0] = `flag` (423 starts its attack), extra[1] = `flag3`, extra[2] = loop counter,
//! scratch_f[0] = `num9` (distance to the target), scratch_f[1] = `num11`, scratch_f[2] = `num12`.

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 26 block).
pub const P_315_FX: i32 = npc_family_id(26, 0); // headless horseman: AddLight + the frame 4..7 fire dust (draws in C#)
pub const P_HIT_EFFECT: i32 = npc_family_id(26, 1); // HitEffect(i1, f0)
pub const P_423_CHARGE: i32 = npc_family_id(26, 2); // 423 charging dust (draws in C#)
pub const P_423_BURST: i32 = npc_family_id(26, 3); // 423 20-dust burst (draws in C#)
pub const P_423_RUN: i32 = npc_family_id(26, 4); // 423 running dust loop (draws in C#)
// Service ids.
pub const S_315_SHOT: i32 = npc_family_id(26, 0); // projectile 1001 at (f0, f1) velocity (f2, f3), ai0 = i1, damage scaled
pub const S_423_SHOT: i32 = npc_family_id(26, 1); // projectile 575 (pristine statement), damage scaled
pub const S_DESERT: i32 = npc_family_id(26, 2); // bool = Main.player[i1].ZoneDesert
pub const S_SANDSTORM: i32 = npc_family_id(26, 3); // bool = Main.player[i1].ZoneSandstorm, float = Main.windSpeedTarget
pub const S_PUMPKIN: i32 = npc_family_id(26, 4); // bool = Main.pumpkinMoon

const NUM: f32 = 30.0;

const PH_315_FX: u16 = 1;
const PH_STUCK: u16 = 2;
const PH_410_SHOTS: u16 = 3;
const PH_410_DEAD: u16 = 4;
const PH_423_SHOT: u16 = 5;
const PH_423_DRAW: u16 = 6;
const PH_546_DESERT: u16 = 7;
const PH_546_DESERT2: u16 = 8;
const PH_TARGET: u16 = 9;
const PH_PUMPKIN: u16 = 10;
const PH_RUN: u16 = 11;
const PH_RUN_546: u16 = 12;
const PH_TILES: u16 = 13;
const PH_423_DUST: u16 = 14;
const PH_TAIL: u16 = 15;
const PH_RUN_GENERIC: u16 = 16;
const PH_546_DESERT3: u16 = 17;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => {
            state.extra[0] = 0;
            let r = &mut state.record;
            let mut flag2 = false;
            if r.velocity_y == 0.0 && ((r.velocity_x > 0.0 && r.direction < 0) || (r.velocity_x < 0.0 && r.direction > 0)) {
                flag2 = true;
                r.ai[3] += 1.0;
            }
            state.extra[3] = flag2 as i32;
            if r.npc_type == 546 {
                let flag4 = r.velocity_y == 0.0;
                for (i, n) in ctx.npcs.iter().enumerate() {
                    if i as i32 != r.who_am_i && n.active != 0 && n.npc_type == r.npc_type && (r.position_x - n.position_x).abs() + (r.position_y - n.position_y).abs() < r.width as f32 {
                        if r.position_x < n.position_x {
                            r.velocity_x -= 0.05;
                        } else {
                            r.velocity_x += 0.05;
                        }
                        if r.position_y < n.position_y {
                            r.velocity_y -= 0.05;
                        } else {
                            r.velocity_y += 0.05;
                        }
                    }
                }
                if flag4 {
                    r.velocity_y = 0.0;
                }
            }
            if r.npc_type == 315 {
                let before = r.local_ai[0];
                r.local_ai[0] += 1.0;
                if before >= 480.0 {
                    r.local_ai[0] = 0.0;
                    let num4 = r.target;
                    if input.net_mode != 1 && num4 != 255 {
                        let angle = (std::f32::consts::PI * 2.0) * nfloat(rng);
                        let (ux, uy) = ((angle as f64).cos() as f32, (angle as f64).sin() as f32);
                        let radius = nfloat(rng);
                        let (ox, oy) = (ux * 40.0 * radius, uy * 40.0 * radius);
                        let dir = nfloat(rng) * 2.0 - 1.0;
                        let (cx, cy) = r.center();
                        let c = svc(S_315_SHOT, &[num4], &[cx + ox, cy + oy, r.velocity_x, dir * 3.0]);
                        return yld(state, PH_315_FX, c);
                    }
                }
                return goto(state, PH_315_FX);
            }
            goto(state, PH_STUCK)
        }
        PH_315_FX => yld(state, PH_STUCK, pres(P_315_FX, &[], &[])),
        PH_STUCK => {
            let flag2 = state.extra[3] != 0;
            let r = &mut state.record;
            let num2 = if r.npc_type == 546 { 4.0 } else { 10.0 };
            let mut flag3 = false;
            if (r.position_x == r.old_position_x || r.ai[3] >= NUM) || flag2 {
                r.ai[3] += 1.0;
                flag3 = true;
            } else if r.ai[3] > 0.0 {
                r.ai[3] -= 1.0;
            }
            if r.ai[3] > NUM * num2 {
                r.ai[3] = 0.0;
            }
            if r.just_hit != 0 {
                r.ai[3] = 0.0;
            }
            if r.ai[3] == NUM {
                r.net_update = 1;
            }
            let p = player(ctx, r.target);
            let vx = r.position_x + r.width as f32 * 0.5;
            let vy = r.position_y + r.height as f32 * 0.5;
            let num7 = p.position_x + p.width as f32 * 0.5 - vx;
            let num8 = p.position_y - vy;
            let num9 = len(num7, num8);
            if num9 < 200.0 && !flag3 {
                r.ai[3] = 0.0;
            }
            state.extra[1] = flag3 as i32;
            state.scratch_f[0] = num9;
            let r = &mut state.record;
            if r.npc_type == 410 {
                r.ai[1] += 1.0;
                let mut flag5 = r.ai[1] >= 240.0;
                if !flag5 && r.velocity_y == 0.0 {
                    let c = r.center();
                    for q in ctx.players.iter().take(255) {
                        if q.active != 0 && q.dead == 0 && dist(q.center(), c) < 800.0 && q.center().1 < c.1 && (q.center().0 - c.0).abs() < 20.0 {
                            flag5 = true;
                            break;
                        }
                    }
                }
                if flag5 && input.net_mode != 1 {
                    state.extra[2] = 0;
                    return goto(state, PH_410_SHOTS);
                }
                return goto(state, PH_546_DESERT);
            } else if r.npc_type == 423 {
                if r.ai[2] == 1.0 {
                    r.ai[1] += 1.0;
                    r.velocity_x *= 0.7;
                    if r.ai[1] < 30.0 {
                        return yld(state, PH_423_SHOT, pres(P_423_CHARGE, &[], &[]));
                    } else if r.ai[1] == 30.0 {
                        return yld(state, PH_423_SHOT, pres(P_423_BURST, &[], &[]));
                    }
                    return goto(state, PH_423_SHOT);
                }
                r.ai[1] += 1.0;
                let p = player(ctx, r.target);
                if r.confused == 0 && r.ai[1] >= 180.0 && num9 < 500.0 && r.velocity_y == 0.0 {
                    state.extra[0] = 1;
                    r.ai[1] = 0.0;
                    r.ai[2] = 1.0;
                    r.net_update = 1;
                } else if r.velocity_y == 0.0 && num9 < 100.0 && r.velocity_x.abs() > 3.0 && ((r.center().0 < p.center().0 && r.velocity_x > 0.0) || (r.center().0 > p.center().0 && r.velocity_x < 0.0)) {
                    r.velocity_y -= 4.0;
                }
            } else if r.npc_type == 155 || r.npc_type == 329 {
                let px = p.position_x + (p.width / 2) as f32;
                let mx = r.position_x + (r.width / 2) as f32;
                if r.velocity_y == 0.0 && num9 < 100.0 && r.velocity_x.abs() > 3.0 && ((mx < px && r.velocity_x > 0.0) || (mx > px && r.velocity_x < 0.0)) {
                    r.velocity_y -= 4.0;
                }
            } else if r.npc_type == 546 && r.velocity_y == 0.0 && r.velocity_x.abs() > 3.0 && ((r.center().0 < p.center().0 && r.velocity_x > 0.0) || (r.center().0 > p.center().0 && r.velocity_x < 0.0)) {
                r.velocity_y -= 4.0;
                let (cx, cy) = r.center();
                return yld(state, PH_546_DESERT, sound(3, cx as i32, cy as i32, 11));
            }
            goto(state, PH_546_DESERT)
        }
        PH_410_SHOTS => {
            let k = state.extra[2];
            if k < 3 {
                state.extra[2] = k + 1;
                let vx = (nfloat(rng) - 0.5) * 2.0;
                let vy = -4.0 - 10.0 * nfloat(rng);
                let (cx, cy) = state.record.center();
                let c = proj(&input, cx, cy, vx, vy, 538, 50, 0.0, 0.0, 0.0);
                return yld(state, PH_410_SHOTS, c);
            }
            state.record.life = 0;
            yld(state, PH_410_DEAD, pres(P_HIT_EFFECT, &[0], &[9999.0]))
        }
        PH_410_DEAD => {
            state.record.active = 0;
            done(state)
        }
        PH_423_SHOT => {
            let r = &mut state.record;
            if r.velocity_x > -0.5 && r.velocity_x < 0.5 {
                r.velocity_x = 0.0;
            }
            if r.ai[1] == 30.0 && input.net_mode != 1 {
                return yld(state, PH_423_DRAW, svc(S_423_SHOT, &[], &[]));
            }
            goto(state, PH_423_DRAW)
        }
        PH_423_DRAW => {
            let r = &mut state.record;
            if r.ai[1] >= 60.0 {
                r.ai[1] = -(nrange(rng, 320, 601)? as f32);
                r.ai[2] = 0.0;
            }
            goto(state, PH_546_DESERT)
        }
        PH_546_DESERT => {
            if state.record.npc_type == 546 {
                let t = state.record.target;
                return yld(state, PH_546_DESERT2, svc(S_DESERT, &[t], &[]));
            }
            goto(state, PH_TARGET)
        }
        PH_546_DESERT2 => {
            let h = answer(host)?;
            if h.bool_value == 0 {
                let r = &mut state.record;
                let num10 = r.direction;
                target_closest(r, ctx, true)?;
                state.extra[4] = num10;
                let t = r.target;
                return yld(state, PH_546_DESERT3, svc(S_DESERT, &[t], &[]));
            }
            goto(state, PH_TARGET)
        }
        PH_546_DESERT3 => {
            let h = answer(host)?;
            if h.bool_value == 0 {
                let r = &mut state.record;
                encourage_despawn(r, 10);
                r.ai[3] = NUM;
                r.direction = state.extra[4];
            }
            goto(state, PH_TARGET)
        }
        PH_TARGET => {
            let r = &mut state.record;
            if r.ai[3] < NUM {
                if r.npc_type == 329 || r.npc_type == 315 {
                    return yld(state, PH_PUMPKIN, svc(S_PUMPKIN, &[], &[]));
                }
                target_closest(r, ctx, true)?;
            } else {
                face_forward(r);
            }
            goto(state, PH_RUN)
        }
        PH_PUMPKIN => {
            let pumpkin = answer(host)?.bool_value != 0;
            let r = &mut state.record;
            if !pumpkin {
                encourage_despawn(r, 10);
            } else {
                target_closest(r, ctx, true)?;
            }
            goto(state, PH_RUN)
        }
        PH_RUN => {
            let flag = state.extra[0] != 0;
            state.scratch_f[1] = 6.0;
            state.scratch_f[2] = 0.07;
            let r = &state.record;
            if !flag && (r.velocity_y == 0.0 || r.wet != 0 || (r.velocity_x <= 0.0 && r.direction < 0) || (r.velocity_x >= 0.0 && r.direction > 0)) {
                if r.npc_type == 546 {
                    let t = r.target;
                    return yld(state, PH_RUN_546, svc(S_SANDSTORM, &[t], &[]));
                }
                run_types(state);
                return goto(state, PH_RUN_GENERIC);
            }
            goto(state, PH_TILES)
        }
        PH_RUN_546 => {
            let h = answer(host)?;
            let r = &mut state.record;
            if signf(r.velocity_x) != r.direction {
                r.velocity_x *= 0.92;
            }
            let wind = h.float_value;
            let mut num13 = lerp(0.6, 1.0, wind.abs()) * signf(wind) as f32;
            if h.bool_value == 0 {
                num13 = 0.0;
            }
            state.scratch_f[1] = 4.0 + num13 * r.direction as f32 * 3.0;
            state.scratch_f[2] = 0.05;
            goto(state, PH_RUN_GENERIC)
        }
        PH_RUN_GENERIC => {
            let (num11, num12) = (state.scratch_f[1], state.scratch_f[2]);
            let r = &mut state.record;
            if r.velocity_x < -num11 || r.velocity_x > num11 {
                if r.velocity_y == 0.0 {
                    r.velocity_x *= 0.8;
                    r.velocity_y *= 0.8;
                }
            } else if r.velocity_x < num11 && r.direction == 1 {
                r.velocity_x += num12;
                if r.velocity_x > num11 {
                    r.velocity_x = num11;
                }
            } else if r.velocity_x > -num11 && r.direction == -1 {
                r.velocity_x -= num12;
                if r.velocity_x < -num11 {
                    r.velocity_x = -num11;
                }
            }
            goto(state, PH_TILES)
        }
        PH_TILES => {
            step_up_probe(&mut state.record)?;
            jump_probe(&mut state.record)?;
            let r = &state.record;
            if r.npc_type == 423 && r.velocity_x.abs() >= state.scratch_f[1] * 0.95 {
                return yld(state, PH_423_DUST, pres(P_423_RUN, &[], &[]));
            }
            goto(state, PH_423_DUST)
        }
        PH_423_DUST => goto(state, PH_TAIL),
        PH_TAIL => {
            let r = &mut state.record;
            if r.npc_type == 546 {
                r.rotation += r.velocity_x * 0.05;
                r.sprite_direction = -r.direction;
            }
            done(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The `ai[3] >= num` arm: turn around when stuck.
fn face_forward(r: &mut NpcRecord) {
    if r.velocity_x == 0.0 {
        if r.velocity_y == 0.0 {
            r.ai[0] += 1.0;
            if r.ai[0] >= 2.0 {
                r.direction *= -1;
                r.sprite_direction = r.direction;
                r.ai[0] = 0.0;
            }
        }
    } else {
        r.ai[0] = 0.0;
    }
    r.direction_y = -1;
    if r.direction == 0 {
        r.direction = 1;
    }
}

/// The per-type part of the run block (all but 546), which may set num11 / num12.
fn run_types(state: &mut NpcAiState) {
    let r = &mut state.record;
    let (d, vx) = (r.direction, r.velocity_x);
    match r.npc_type {
        155 => {
            if vx > 0.0 && d < 0 {
                r.velocity_x *= 0.95;
            }
            if r.velocity_x < 0.0 && d > 0 {
                r.velocity_x *= 0.95;
            }
        }
        329 => {
            if r.velocity_x > 0.0 && d < 0 {
                r.velocity_x *= 0.9;
            }
            if r.velocity_x < 0.0 && d > 0 {
                r.velocity_x *= 0.9;
            }
            if d > 0 && r.velocity_x < 3.0 {
                r.velocity_x += 0.1;
            }
            if d < 0 && r.velocity_x > -3.0 {
                r.velocity_x -= 0.1;
            }
        }
        315 => {
            let num11 = 6.0f32;
            if r.velocity_x > 0.0 && d < 0 {
                r.velocity_x *= 0.95;
            }
            if r.velocity_x < 0.0 && d > 0 {
                r.velocity_x *= 0.95;
            }
            if r.velocity_x < -num11 || r.velocity_x > num11 {
                if r.velocity_y == 0.0 {
                    r.velocity_x *= 0.8;
                    r.velocity_y *= 0.8;
                }
            } else if r.velocity_x < num11 && d == 1 {
                r.velocity_x += 0.07;
                if r.velocity_x > num11 {
                    r.velocity_x = num11;
                }
            } else if r.velocity_x > -num11 && d == -1 {
                r.velocity_x -= 0.07;
                if r.velocity_x < -num11 {
                    r.velocity_x = -num11;
                }
            }
        }
        410 => {
            if signf(r.velocity_x) != d {
                r.velocity_x *= 0.9;
            }
            state.scratch_f[1] = 6.0;
            state.scratch_f[2] = 0.2;
        }
        423 => {
            if signf(r.velocity_x) != d {
                r.velocity_x *= 0.85;
            }
            state.scratch_f[1] = 10.0;
            state.scratch_f[2] = 0.2;
        }
        _ => {}
    }
}

/// The `velocity.Y >= 0` step-up block.
fn step_up_probe(r: &mut NpcRecord) -> Result<(), i32> {
    if r.velocity_y < 0.0 {
        return Ok(());
    }
    let num14 = signf(r.velocity_x);
    let v8x = r.position_x + r.velocity_x;
    let v8y = r.position_y;
    let num15 = ((v8x + (r.width / 2) as f32 + ((r.width / 2 + 1) * num14) as f32) / 16.0) as i32;
    let num16 = ((v8y + r.height as f32 - 1.0) / 16.0) as i32;
    let t0 = cell(num15, num16)?;
    let t1 = cell(num15, num16 - 1)?;
    let t2 = cell(num15, num16 - 2)?;
    let t3 = cell(num15, num16 - 3)?;
    let t4 = cell(num15, num16 - 4)?;
    let tb = cell(num15 - num14, num16 - 3)?;
    let open = |c: &Cell| !c.nactive || !c.solid || c.solid_top;
    if ((num15 * 16) as f32) < v8x + r.width as f32
        && ((num15 * 16 + 16) as f32) > v8x
        && ((t0.nactive && !t0.top_slope() && !t1.top_slope() && t0.solid && !t0.solid_top) || (t1.half && t1.nactive))
        && (!t1.nactive || !t1.solid || t1.solid_top || (t1.half && open(&t4)))
        && open(&t2)
        && open(&t3)
        && (!tb.nactive || !tb.solid)
    {
        let mut num17 = (num16 * 16) as f32;
        if t0.half {
            num17 += 8.0;
        }
        if t1.half {
            num17 -= 8.0;
        }
        if num17 < v8y + r.height as f32 {
            let num18 = v8y + r.height as f32 - num17;
            if (num18 as f64) <= 16.1 {
                r.gfx_off_y += r.position_y + r.height as f32 - num17;
                r.position_y = num17 - r.height as f32;
                r.step_speed = if num18 < 9.0 { 1.0 } else { 2.0 };
            }
        }
    }
    Ok(())
}

/// The `velocity.Y == 0` jump block.
fn jump_probe(r: &mut NpcRecord) -> Result<(), i32> {
    if r.velocity_y != 0.0 {
        return Ok(());
    }
    let num19 = (r.position_y - 7.0) as i32 / 16;
    let num20 = (r.position_x - 7.0) as i32 / 16;
    let num21 = (r.position_x + r.width as f32 + 7.0) as i32 / 16;
    for m in num20..=num21 {
        if cell(m, num19)?.solid_on() {
            return Ok(());
        }
    }
    let dir = r.direction;
    let num22 = ((r.position_x + (r.width / 2) as f32 + ((r.width / 2 + 2) * dir) as f32 + r.velocity_x * 5.0) / 16.0) as i32;
    let num23 = ((r.position_y + r.height as f32 - 15.0) / 16.0) as i32;
    let mut num24 = r.sprite_direction;
    if r.npc_type == 423 || r.npc_type == 410 || r.npc_type == 546 {
        num24 *= -1;
    }
    if (r.velocity_x < 0.0 && num24 == -1) || (r.velocity_x > 0.0 && num24 == 1) {
        let flag7 = r.npc_type == 410 || r.npc_type == 423;
        let num25 = 3.0f32;
        let c2 = cell(num22, num23 - 2)?;
        let c1 = cell(num22, num23 - 1)?;
        let c0 = cell(num22, num23)?;
        if c2.solid_on() {
            r.velocity_y = if cell(num22, num23 - 3)?.solid_on() { -8.5 } else { -7.5 };
            r.net_update = 1;
        } else if c1.nactive && !c1.top_slope() && c1.solid {
            r.velocity_y = -7.0;
            r.net_update = 1;
        } else if r.position_y + r.height as f32 - (num23 * 16) as f32 > 20.0 && c0.nactive && !c0.top_slope() && c0.solid {
            r.velocity_y = -6.0;
            r.net_update = 1;
        } else if (r.direction_y < 0 || r.velocity_x.abs() > num25)
            && (!flag7 || !cell(num22, num23 + 1)?.solid_on())
            && !cell(num22, num23 + 2)?.solid_on()
            && !cell(num22 + dir, num23 + 3)?.solid_on()
        {
            r.velocity_y = -8.0;
            r.net_update = 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn unicorn_runs_toward_the_player_without_a_grid_is_an_error_or_runs() {
        let _g = grid(300, 100, |_, y| y >= 70);
        let (ps, ns) = world(2000.0, 1000.0);
        let mut r = npc(26, 86, 1000.0, 1000.0, 40, 40);
        r.velocity_y = 1.0; // airborne: no tile probes
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(26, r, input, &ps, &ns, 3, ok);
        assert!(cs.is_empty());
        assert_eq!({ r2.direction }, 1);
        assert!({ r2.velocity_x } > 0.0);
    }

    #[test]
    fn horseman_queries_the_pumpkin_moon_and_despawns_without_it() {
        let _g = grid(300, 100, |_, y| y >= 70);
        let (ps, ns) = world(2000.0, 1000.0);
        let mut r = npc(26, 315, 1000.0, 1000.0, 40, 40);
        r.velocity_y = 1.0;
        r.local_ai[0] = 480.0;
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(26, r, input, &ps, &ns, 3, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_315_SHOT), (NPC_CMD_PRESENTATION, P_315_FX), (NPC_CMD_SERVICE, S_PUMPKIN)]);
        assert_eq!({ r2.local_ai }[0], 0.0);
        assert_eq!({ r2.despawn_encouraged }, 1);
    }
}
