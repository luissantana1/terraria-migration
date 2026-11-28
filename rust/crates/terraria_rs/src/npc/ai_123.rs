//! NPC AI style 123, Deerclops (`NPC.AI_123_Deerclops` and its helpers, pristine NPC.cs 44510..45233), as a phase
//! machine.
//!
//! Native: targeting (`GetTargetData`, `TargetClosest`), the despawn bookkeeping, the attack state machine, the
//! run-away / go-home decisions and `AI_123_Deerclops_Movement` (SolidCollision on the native grid), plus the
//! `NextFloat` draw of the enrage dust. Host: `NPC.deerclopsBoss` and `Main.dayRate`, sounds and camera punches, the
//! spike / rubble / shadow-hand projectile helpers (their tile scans and draws in C#), the frost-breath debuff, the
//! player facts the record lacks (ZoneSnow, the frozen-debuff immunity), `NetUpdateIgnoreSpamLimit` (netSpam is not in
//! the record) and the death.
//!
//! Locals that survive a yield: extra[0] = haltMovement, extra[1] = goHome, extra[2] = Main.dayRate.

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 123 block).
pub const P_ENRAGE_DUST: i32 = npc_family_id(123, 0); // i1 dust 109 puffs (the count of the native NextFloat loop)
pub const P_NET: i32 = npc_family_id(123, 1); // NetUpdateIgnoreSpamLimit()
pub const P_SCREAM: i32 = npc_family_id(123, 2); // SoundEngine.PlaySound(SoundID.DeerclopsScream, Center)
pub const P_RUBBLE_SOUND: i32 = npc_family_id(123, 3); // DeerclopsRubbleAttack + the upward camera punch (netMode != 2)
pub const P_PUNCH: i32 = npc_family_id(123, 4); // netMode != 2: a random-direction camera punch (its NextFloat in C#)
pub const P_FROST: i32 = npc_family_id(123, 5); // ai[0] 3: camera punch + frozen debuff on the local player (netMode != 2)
pub const P_HIT_EFFECT: i32 = npc_family_id(123, 6); // HitEffect()
// Service ids.
pub const S_START: i32 = npc_family_id(123, 0); // NPC.deerclopsBoss = whoAmI; int = Main.dayRate
pub const S_HANDS: i32 = npc_family_id(123, 1); // SpawnPassiveShadowHands(f0 = lifePercent, 10)
pub const S_SNOW: i32 = npc_family_id(123, 2); // bool = Main.player[i1].ZoneSnow
pub const S_FREEZABLE: i32 = npc_family_id(123, 3); // bool = !buffImmune[32] && FindBuffIndex(32) == -1 for Main.player[i1]
pub const S_SPIKES_FORWARD: i32 = npc_family_id(123, 4); // AI_123_Deerclops_MakeSpikesForward(1, ...)
pub const S_SPIKES_BOTH: i32 = npc_family_id(123, 5); // AI_123_Deerclops_MakeSpikesBothSides(1, ...)
pub const S_RUBBLE: i32 = npc_family_id(123, 6); // the ai[0] 2 ShootRubbleUp loop for the current ai[1]
pub const S_SHADOWS: i32 = npc_family_id(123, 7); // ai[0] 5: six insanity shadow hands at the target (damage 15)

const PH_INIT: u16 = 1;
const PH_HOME: u16 = 2;
const PH_TIME: u16 = 3;
const PH_SWITCH: u16 = 4;
const PH_RUN_SNOW: u16 = 5; // case 6 with the ZoneSnow answer
const PH_RUN_TAIL: u16 = 6;
const PH_CHASE_FREEZE: u16 = 7; // case 0 with the freezable answer
const PH_NET_MOVE: u16 = 8; // NetUpdateIgnoreSpamLimit, then the movement
const PH_MOVE: u16 = 9;
const PH_SPIKES: u16 = 10; // cases 1 / 4 after the scream
const PH_SPIKES_END: u16 = 11;
const PH_RUBBLE: u16 = 12; // case 2 after the first scream
const PH_RUBBLE_2: u16 = 13;
const PH_RUBBLE_3: u16 = 14;
const PH_RUBBLE_END: u16 = 15;
const PH_ROAR: u16 = 16; // cases 3, 5, 7, 8 after the ai[1] == 30 scream
const PH_ROAR_2: u16 = 17;
const PH_ROAR_END: u16 = 18;
const PH_DEAD: u16 = 19;
const PH_DEAD_SENT: u16 = 20;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn net_then_move(state: &mut NpcAiState) -> Step {
    yld(state, PH_MOVE, pres(P_NET, &[], &[]))
}

/// The common `ai[1] >= limit` reset to the chase.
fn reset_after(state: &mut NpcAiState, limit: f32) -> Step {
    let r = &mut state.record;
    if state.input.net_mode != 1 && r.ai[1] >= limit {
        r.ai[0] = 0.0;
        r.ai[1] = 0.0;
        return net_then_move(state);
    }
    goto(state, PH_MOVE)
}

/// `ShouldRunAway` for a non-player target (`None` asks the host for ZoneSnow).
fn run_away_quick(aim: &Aim, ctx: &NpcContext, r: &NpcRecord, is_chasing: bool) -> Option<bool> {
    if aim.player {
        let p = player(ctx, r.target);
        let far = dist(r.center(), p.center()) >= 2400.0;
        if p.dead != 0 || far {
            return Some(true);
        }
        if is_chasing {
            return Some(false);
        }
        let other = ((r.home_tile_x * 16) as f32, (r.home_tile_y * 16) as f32);
        if dist(p.center(), other) <= 480.0 {
            return Some(false);
        }
        return None;
    }
    Some(!aim.valid)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let phase = state.phase;
    match phase {
        0 => yld(state, PH_INIT, svc(S_START, &[], &[])),
        PH_INIT => {
            state.extra[2] = answer(host)?.int_value;
            state.extra[0] = 0;
            state.extra[1] = 0;
            let aim = target_data(&state.record, ctx);
            let r = &mut state.record;
            let flag = dist(r.center(), aim.center()) >= 450.0;
            r.local_ai[3] = clampf(r.local_ai[3] + if flag { 1.0 } else { -1.0 }, 0.0, 30.0);
            r.dont_take_damage = (r.local_ai[3] >= 30.0) as u8;
            let num2 = remap(r.local_ai[3], 0.0, 30.0, 0.0, 1.0);
            if num2 > 0.0 {
                let mut num3 = nfloat(rng) * num2 * 3.0;
                let mut n = 0;
                while num3 > 0.0 {
                    num3 -= 1.0;
                    n += 1;
                }
                if n > 0 {
                    return yld(state, PH_HOME, pres(P_ENRAGE_DUST, &[n], &[]));
                }
            }
            goto(state, PH_HOME)
        }
        PH_HOME => {
            let r = &mut state.record;
            if r.home_tile_x == -1 && r.home_tile_y == -1 {
                let (bx, by) = to_tile(r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32);
                r.home_tile_x = bx;
                r.home_tile_y = by;
                r.ai[2] = bx as f32;
                r.ai[3] = by as f32;
                r.time_left = 86400;
                return yld(state, PH_TIME, pres(P_NET, &[], &[]));
            }
            goto(state, PH_TIME)
        }
        PH_TIME => {
            let day_rate = state.extra[2];
            let r = &mut state.record;
            r.time_left -= day_rate;
            if r.time_left < 0 {
                r.time_left = 0;
            }
            r.home_tile_x = r.ai[2] as i32;
            r.home_tile_y = r.ai[3] as i32;
            if !expert {
                r.local_ai[2] = 0.0;
            }
            if expert && input.net_mode != 1 {
                let life_percent = r.life as f32 / r.life_max as f32;
                return yld(state, PH_SWITCH, svc(S_HANDS, &[], &[life_percent]));
            }
            goto(state, PH_SWITCH)
        }
        PH_SWITCH => {
            let mode = state.record.ai[0] as i32;
            match mode {
                -1 => {
                    state.record.local_ai[3] = -10.0;
                    goto(state, PH_MOVE)
                }
                6 => {
                    target_closest(&mut state.record, ctx, false)?;
                    if input.net_mode != 1 {
                        let aim = target_data(&state.record, ctx);
                        match run_away_quick(&aim, ctx, &state.record, false) {
                            Some(run) => return run_away_decided(state, run),
                            None => {
                                let t = state.record.target;
                                return yld(state, PH_RUN_SNOW, svc(S_SNOW, &[t], &[]));
                            }
                        }
                    }
                    goto(state, PH_RUN_TAIL)
                }
                0 => chase(state, ctx),
                1 | 4 => {
                    let r = &mut state.record;
                    if r.ai[1] == 0.0 {
                        return yld(state, PH_SPIKES, pres(P_SCREAM, &[], &[]));
                    }
                    goto(state, PH_SPIKES)
                }
                2 => {
                    if state.record.ai[1] == 0.0 {
                        return yld(state, PH_RUBBLE, pres(P_SCREAM, &[], &[]));
                    }
                    goto(state, PH_RUBBLE)
                }
                3 | 5 | 7 | 8 => {
                    if state.record.ai[1] == 30.0 {
                        return yld(state, PH_ROAR, pres(P_SCREAM, &[], &[]));
                    }
                    goto(state, PH_ROAR)
                }
                _ => goto(state, PH_MOVE),
            }
        }
        PH_RUN_SNOW => {
            let snow = answer(host)?.bool_value != 0;
            // isChasing is false here: run when the target left the snow (and is not near home).
            run_away_decided(state, !snow)
        }
        PH_RUN_TAIL => {
            let r = &mut state.record;
            if r.direction != r.old_direction {
                r.net_update = 1;
            }
            state.extra[1] = 1;
            r.ai[1] += 1.0;
            let other = ((r.home_tile_x * 16) as f32, (r.home_tile_y * 16) as f32);
            let flag2 = r.position_y > other.1 + 1600.0;
            let flag3 = dist(r.center(), other) < 1020.0;
            let num4 = r.ai[1] % 600.0;
            if flag3 && num4 < 420.0 {
                state.extra[0] = 1;
            }
            let mut flag4 = false;
            if flag2 && r.ai[1] >= 300.0 {
                flag4 = true;
            }
            if !flag3 && r.ai[1] >= 1500.0 {
                flag4 = true;
            }
            if input.net_mode != 1 && flag4 {
                r.ai[0] = 7.0;
                r.ai[1] = 0.0;
                r.local_ai[1] = 0.0;
                return net_then_move(state);
            }
            goto(state, PH_MOVE)
        }
        PH_CHASE_FREEZE => {
            let freezable = answer(host)?.bool_value != 0;
            if freezable && input.net_mode != 1 {
                let r = &mut state.record;
                r.velocity_x = 0.0;
                r.ai[0] = 3.0;
                r.ai[1] = 0.0;
                r.local_ai[1] = 0.0;
                return net_then_move(state);
            }
            goto(state, PH_MOVE)
        }
        PH_NET_MOVE => net_then_move(state),
        PH_SPIKES => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            state.extra[0] = 1;
            let both = r.ai[0] as i32 == 4;
            if both {
                target_closest(r, ctx, true)?;
            }
            let start = if both { 56.0 } else { 36.0 };
            if r.ai[1] >= start {
                let id = if both { S_SPIKES_BOTH } else { S_SPIKES_FORWARD };
                return yld(state, PH_SPIKES_END, svc(id, &[], &[]));
            }
            goto(state, PH_SPIKES_END)
        }
        PH_SPIKES_END => {
            let limit = if state.record.ai[0] as i32 == 4 { 90.0 } else { 80.0 };
            reset_after(state, limit)
        }
        PH_RUBBLE => {
            let num11 = 32.0f32;
            let r = &mut state.record;
            r.ai[1] += 1.0;
            state.extra[0] = 1;
            if r.ai[1] == num11 - 20.0 {
                return yld(state, PH_RUBBLE_2, pres(P_SCREAM, &[], &[]));
            }
            goto(state, PH_RUBBLE_2)
        }
        PH_RUBBLE_2 => {
            if state.record.ai[1] == 32.0 {
                return yld(state, PH_RUBBLE_3, pres(P_RUBBLE_SOUND, &[], &[]));
            }
            goto(state, PH_RUBBLE_3)
        }
        PH_RUBBLE_3 => {
            if input.net_mode != 1 && state.record.ai[1] >= 32.0 {
                return yld(state, PH_RUBBLE_END, svc(S_RUBBLE, &[], &[]));
            }
            goto(state, PH_RUBBLE_END)
        }
        PH_RUBBLE_END => reset_after(state, 60.0),
        PH_ROAR => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            state.extra[0] = 1;
            let mode = r.ai[0] as i32;
            let tick = r.ai[1] as i32 % 4 == 0 && r.ai[1] >= 28.0;
            if mode == 3 && tick {
                return yld(state, PH_ROAR_2, pres(P_FROST, &[], &[]));
            }
            if mode != 3 && input.net_mode != 2 && tick {
                return yld(state, PH_ROAR_2, pres(P_PUNCH, &[], &[]));
            }
            goto(state, PH_ROAR_2)
        }
        PH_ROAR_2 => {
            let r = &mut state.record;
            match r.ai[0] as i32 {
                3 => {
                    if r.ai[1] == 30.0 {
                        target_closest(r, ctx, true)?;
                    }
                    reset_after(state, 60.0)
                }
                7 => {
                    if r.ai[1] == 40.0 {
                        target_closest(r, ctx, true)?;
                        if input.net_mode != 1 {
                            // NetUpdateIgnoreSpamLimit, then Bottom = home (no effect on the spam counter).
                            r.position_x = (r.home_tile_x * 16) as f32 - r.width as f32 / 2.0;
                            r.position_y = (r.home_tile_y * 16) as f32 - r.height as f32;
                            return yld(state, PH_ROAR_END, pres(P_NET, &[], &[]));
                        }
                    }
                    goto(state, PH_ROAR_END)
                }
                8 => {
                    if r.ai[1] >= 40.0 {
                        r.life = -1;
                        return yld(state, PH_DEAD, pres(P_HIT_EFFECT, &[], &[]));
                    }
                    goto(state, PH_MOVE)
                }
                5 => {
                    if r.ai[1] == 30.0 {
                        target_closest(r, ctx, true)?;
                        if input.net_mode != 1 {
                            return yld(state, PH_ROAR_END, svc(S_SHADOWS, &[], &[]));
                        }
                    }
                    goto(state, PH_ROAR_END)
                }
                _ => goto(state, PH_MOVE),
            }
        }
        PH_ROAR_END => reset_after(state, 60.0),
        PH_DEAD => {
            state.record.active = 0;
            if input.net_mode != 1 {
                let w = state.record.who_am_i;
                return yld(state, PH_DEAD_SENT, net_send(28, w, -1.0));
            }
            done(state)
        }
        PH_DEAD_SENT => done(state),
        PH_MOVE => {
            movement(state, ctx)?;
            done(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// Case 6 after `ShouldRunAway(isChasing: false)` is known.
fn run_away_decided(state: &mut NpcAiState, run: bool) -> Step {
    let r = &mut state.record;
    if !run {
        r.ai[0] = 0.0;
        r.ai[1] = 0.0;
        r.local_ai[1] = 0.0;
        return net_then_move(state);
    }
    if r.time_left <= 0 {
        r.ai[0] = 8.0;
        r.ai[1] = 0.0;
        r.local_ai[1] = 0.0;
        return net_then_move(state);
    }
    goto(state, PH_RUN_TAIL)
}

/// Case 0: chase and pick an attack.
fn chase(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    let net_mode = state.input.net_mode;
    target_closest(&mut state.record, ctx, true)?;
    let aim = target_data(&state.record, ctx);
    let r = &mut state.record;
    if net_mode != 1 && run_away_quick(&aim, ctx, r, true) == Some(true) {
        r.ai[0] = 6.0;
        r.ai[1] = 0.0;
        r.local_ai[1] = 0.0;
        return net_then_move(state);
    }
    r.ai[1] += 1.0;
    let v = (r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32 - 32.0);
    let (hx, hy, hw, hh) = aim.hitbox();
    let mut v2 = v;
    if v2.0 < hx as f32 {
        v2.0 = hx as f32;
    }
    if v2.0 > (hx + hw) as f32 {
        v2.0 = (hx + hw) as f32;
    }
    if v2.1 < hy as f32 {
        v2.1 = hy as f32;
    }
    if v2.1 > (hy + hh) as f32 {
        v2.1 = (hy + hh) as f32;
    }
    let v3 = (v2.0 - v.0, v2.1 - v.1);
    let num7 = 0.6f32;
    let flag5 = v3.0.abs() >= v3.1.abs() * num7 || len(v3.0, v3.1) < 48.0;
    let flag6 = v3.1 <= (100 + aim.h) as f32 && v3.1 >= -200.0;
    let flag7 = (v3.0.abs() < 120.0 && flag6) && r.velocity_y == 0.0 && r.local_ai[1] >= 2.0;
    let server = net_mode != 1;
    let set = |r: &mut NpcRecord, mode: f32, bump: bool| {
        r.velocity_x = 0.0;
        r.ai[0] = mode;
        r.ai[1] = 0.0;
        if bump {
            r.local_ai[1] += 1.0;
        } else {
            r.local_ai[1] = 0.0;
        }
    };
    if server && flag7 {
        set(r, 4.0, false);
        return net_then_move(state);
    }
    let flag8 = (v3.0.abs() < 120.0 && flag6) && r.velocity_y == 0.0 && flag5;
    if server && flag8 {
        set(r, 1.0, true);
        return net_then_move(state);
    }
    let flag9 = r.ai[1] >= 240.0;
    let flag10 = (r.velocity_y == 0.0 && r.velocity_x != 0.0) && flag9;
    if server && flag10 {
        set(r, 2.0, false);
        return net_then_move(state);
    }
    let flag11 = r.ai[1] >= 90.0;
    let flag12 = (r.velocity_y == 0.0 && r.velocity_x == 0.0) && flag11;
    if server && flag12 {
        set(r, 5.0, false);
        return net_then_move(state);
    }
    let flag13 = r.ai[1] >= 120.0;
    if server && aim.player && r.velocity_y == 0.0 && flag13 && v3.0.abs() > 100.0 {
        let t = r.target;
        return yld(state, PH_CHASE_FREEZE, svc(S_FREEZABLE, &[t], &[]));
    }
    goto(state, PH_MOVE)
}

/// `AI_123_Deerclops_Movement(haltMovement, goHome)`.
fn movement(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let input = state.input;
    let halt = state.extra[0] != 0;
    let go_home = state.extra[1] != 0;
    let aim = target_data(&state.record, ctx);
    let r = &mut state.record;
    let num = r.life as f32 / r.life_max as f32;
    let num2 = 1.0 - num;
    let mut num3 = 3.5 + 1.0 * num2;
    let num4 = 4.0f32;
    let num5 = -0.4f32;
    let min = -8.0f32;
    let num6 = 0.4f32;
    let (mut rx, mut ry, mut rw, mut rh) = aim.hitbox();
    if go_home {
        rx = r.home_tile_x * 16;
        ry = r.home_tile_y * 16;
        rw = 16;
        rh = 16;
        let rc = ((rx + rw / 2) as f32, (ry + rh / 2) as f32);
        if dist(r.center(), rc) < 240.0 {
            rx = (r.center().0 + (160 * r.direction) as f32) as i32;
        }
    }
    let mut num7 = (rx + rw / 2) as f32 - r.center().0;
    let num8 = num7.abs();
    if go_home && num7 != 0.0 {
        r.direction = signf(num7);
        r.sprite_direction = r.direction;
    }
    let flag = num8 < 80.0;
    let mut flag2 = flag || halt;
    if r.ai[0] == -1.0 {
        num7 = 5.0;
        num3 = 5.35;
        flag2 = false;
    }
    if flag2 {
        r.velocity_x *= 0.9;
        if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
            r.velocity_x = 0.0;
        }
    } else {
        let num9 = signf(num7);
        r.velocity_x = lerp(r.velocity_x, num9 as f32 * num3, 1.0 / num4);
    }
    let num10 = 40;
    let num11 = 20;
    let vx = r.center().0 - (num10 / 2) as f32;
    let vy = r.position_y + r.height as f32 - num11 as f32 + 0.0;
    let num13 = vx < rx as f32 && vx + (r.width as f32) > (rx + rw) as f32;
    let flag3 = vy + (num11 as f32) < (ry + rh - 16) as f32;
    let flag4 = r.ai[0] == 7.0;
    let accept_top = r.position_y + r.height as f32 >= ry as f32 && !flag4;
    let flag5 = solid_collision(vx, vy, num10, num11, accept_top, &input)?;
    let flag6 = solid_collision(vx, vy, num10, num11 - 4, accept_top, &input)?;
    let flag7 = !solid_collision(vx + (num10 * r.direction) as f32, vy, 16, 80, accept_top, &input)?;
    let num14 = 8.0f32;
    if flag5 || flag6 {
        r.local_ai[0] = 0.0;
    }
    if flag4 {
        r.velocity_y = -0.1;
    }
    if (num13 || flag) && flag3 {
        r.velocity_y = clampf(r.velocity_y + num6 * 2.0, 0.001, 16.0);
    } else if flag5 && !flag6 {
        r.velocity_y = 0.0;
    } else if flag5 {
        r.velocity_y = clampf(r.velocity_y + num5, min, 0.0);
    } else if r.velocity_y == 0.0 && flag7 {
        r.velocity_y = -num14;
        r.local_ai[0] = 1.0;
    } else {
        r.velocity_y = clampf(r.velocity_y + num6, -num14, 16.0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    fn answers(c: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        NpcHostResult { int_value: if c.ints[0] == S_START { 1 } else { 0 }, ..NpcHostResult::default() }
    }

    #[test]
    fn first_tick_sets_home_and_walks() {
        let _g = grid(300, 100, |_, y| y >= 70);
        let (ps, ns) = world(2000.0, 1078.0);
        let r = npc(123, 668, 1500.0, 1120.0 - 110.0, 50, 110);
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(123, r, input, &ps, &ns, 1, answers);
        let ks = kinds(&cs);
        assert_eq!(ks[0], (NPC_CMD_SERVICE, S_START));
        assert!(ks.contains(&(NPC_CMD_PRESENTATION, P_NET)));
        assert_eq!(({ r2.home_tile_x }, { r2.home_tile_y }), (95, 70));
        assert_eq!({ r2.time_left }, 86399);
        assert_eq!({ r2.ai }[1], 1.0);
        assert!({ r2.velocity_x } > 0.0, "walks toward the player");
    }

    #[test]
    fn spike_attack_asks_the_host_after_the_windup() {
        let _g = grid(300, 100, |_, y| y >= 70);
        let (ps, ns) = world(1560.0, 1078.0);
        let mut r = npc(123, 668, 1500.0, 1120.0 - 110.0, 50, 110);
        r.home_tile_x = 95;
        r.home_tile_y = 70;
        r.ai = [1.0, 40.0, 95.0, 70.0];
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(123, r, input, &ps, &ns, 1, answers);
        assert!(kinds(&cs).contains(&(NPC_CMD_SERVICE, S_SPIKES_FORWARD)));
        assert_eq!({ r2.ai }[1], 41.0);
    }
}
