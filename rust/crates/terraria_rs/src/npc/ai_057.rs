//! NPC AI style 57: Everscream (344) and Santa-NK1 (325) (pristine NPC.cs 33048).
//!
//! Phases:
//!   0  flags, TargetClosest at night, speed by life; types 344/325 light themselves (presentation 5700) -> 1.
//!   1  the attack state machine. Everscream's state 1 dust (`Main.rand.Next(5) == 0`, presentation 5701, its draws
//!      in C#) -> 2. A shot is the last host call of the state (its timer reset has no draw and is applied first), so
//!      it yields SPAWN_PROJECTILE -> 3.
//!   2  Everscream state 1 after the dust: the shot -> 3.
//!   3  the movement tail; done.
//!
//! Ids:
//!   presentation 5700  `Lighting.AddLight(Bottom + (0, -30), ...)` with the colour of type i1.
//!   presentation 5701  the Everscream dust 245 (its NextVector2Square draws in C#).
//! Scratch: scratch_f[0] = num891 (speed), extra[0] = flag62 (hold still).

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(57, 0);
pub const P_DUST: i32 = npc_family_id(57, 1);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let r = &mut state.record;
            let mut num891 = 2.0f32;
            r.no_gravity = 1;
            r.no_tile_collide = 1;
            if input.day_time == 0 {
                target_closest(r, ctx, true)?;
            }
            if (r.life as f64) < r.life_max as f64 * 0.75 {
                num891 = 3.0;
            }
            if (r.life as f64) < r.life_max as f64 * 0.5 {
                num891 = 4.0;
            }
            state.scratch_f[0] = num891;
            state.extra[0] = 0;
            let t = state.record.npc_type;
            if t == 344 || t == 325 {
                return wait(state, 1, pres(P_LIGHT, &[t], &[]));
            }
            goto(state, 1)
        }
        1 => {
            if host.is_some() {
                answer(host)?;
            }
            let r = &mut state.record;
            if input.day_time != 0 {
                if r.time_left > 10 {
                    r.time_left = 10;
                }
                r.despawn_encouraged = 1;
                state.scratch_f[0] = 8.0;
                return goto(state, 3);
            }
            if r.ai[0] == 0.0 {
                r.ai[1] += 1.0;
                if (r.life as f64) < r.life_max as f64 * 0.5 {
                    r.ai[1] += 1.0;
                }
                if (r.life as f64) < r.life_max as f64 * 0.25 {
                    r.ai[1] += 1.0;
                }
                if r.ai[1] >= 300.0 && input.net_mode != 1 {
                    r.ai[1] = 0.0;
                    if (r.life as f64) < r.life_max as f64 * 0.25 && r.npc_type != 344 {
                        r.ai[0] = draw_range(rng, 3, 5)? as f32;
                    } else {
                        r.ai[0] = draw_range(rng, 1, 3)? as f32;
                    }
                    r.net_update = 1;
                }
                return goto(state, 3);
            }
            if r.ai[0] == 1.0 && r.npc_type == 344 {
                if draw_max(rng, 5)? == 0 {
                    return wait(state, 2, pres(P_DUST, &[], &[]));
                }
                return goto(state, 2);
            }
            let shot = attack(state, ctx, rng)?;
            shot_or_tail(state, shot)
        }
        2 => {
            if host.is_some() {
                answer(host)?;
            }
            let shot = attack(state, ctx, rng)?;
            shot_or_tail(state, shot)
        }
        3 => {
            if host.is_some() {
                answer(host)?;
            }
            tail(state, ctx)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn shot_or_tail(state: &mut NpcAiState, shot: Option<NpcCommand>) -> Result<Option<NpcCommand>, i32> {
    match shot {
        Some(c) => wait(state, 3, c),
        None => goto(state, 3),
    }
}

/// States 1..4 (and Everscream's state 1 after its dust): the timer, the reset and at most one shot.
fn attack(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let me = state.input.my_player;
    let r = &mut state.record;
    let p = player_at(ctx, r.target);
    let ppx = p.position_x + p.width as f32 * 0.5;
    let mut shot = None;
    if r.ai[0] == 1.0 {
        state.extra[0] = 1;
        r.ai[1] += 1.0;
        if r.npc_type == 344 {
            if r.ai[1] % 5.0 == 0.0 {
                let vx0 = r.position_x + 20.0 + draw_max(rng, r.width - 40)? as f32;
                let vy0 = r.position_y + 20.0 + draw_max(rng, r.height - 40)? as f32;
                let mut num893 = ppx - vx0;
                let mut num894 = p.position_y - vy0;
                num893 += draw_range(rng, -50, 51)? as f32;
                num894 += draw_range(rng, -50, 51)? as f32;
                num894 -= num893.abs() * (draw_range(rng, 0, 21)? as f32 * 0.01);
                let mut num895 = len(num893, num894);
                num895 = 12.5 / num895;
                num893 *= num895;
                num894 *= num895;
                num893 *= 1.0 + draw_range(rng, -20, 21)? as f32 * 0.02;
                num894 *= 1.0 + draw_range(rng, -20, 21)? as f32 * 0.02;
                let ai0 = draw_range(rng, 0, 31)? as f32;
                shot = Some(projectile(vx0, vy0, num893, num894, 345, 43, 0.0, me, ai0, 0.0));
            }
            if r.ai[1] >= 180.0 {
                r.ai[1] = 0.0;
                r.ai[0] = 0.0;
            }
        } else {
            if r.ai[1] % 15.0 == 0.0 {
                let vx0 = r.position_x + r.width as f32 * 0.5;
                let vy0 = r.position_y + r.height as f32 * 0.5 + 30.0;
                let mut num898 = ppx - vx0;
                let mut num899 = p.position_y - vy0;
                let mut num900 = len(num898, num899);
                num900 = 10.0 / num900;
                num898 *= num900;
                num899 *= num900;
                num898 *= 1.0 + draw_range(rng, -20, 21)? as f32 * 0.01;
                num899 *= 1.0 + draw_range(rng, -20, 21)? as f32 * 0.01;
                shot = Some(projectile(vx0, vy0, num898, num899, 325, 50, 0.0, me, 0.0, 0.0));
            }
            if r.ai[1] >= 120.0 {
                r.ai[1] = 0.0;
                r.ai[0] = 0.0;
            }
        }
    } else if r.ai[0] == 2.0 {
        state.extra[0] = 1;
        r.ai[1] += 1.0;
        if r.npc_type == 344 {
            if r.ai[1] > 60.0 && r.ai[1] < 240.0 && r.ai[1] % 15.0 == 0.0 {
                let mut num903 = 4.5f32;
                let vx0 = r.position_x + 20.0 + draw_max(rng, r.width - 40)? as f32;
                let vy0 = r.position_y + 60.0 + draw_max(rng, r.height - 80)? as f32;
                let mut num904 = ppx - vx0;
                let mut num905 = p.position_y - vy0;
                num905 -= num904.abs() * 0.3;
                num903 += num904.abs() * 0.004;
                num904 += draw_range(rng, -50, 51)? as f32;
                num905 -= draw_range(rng, 50, 201)? as f32;
                let mut num906 = len(num904, num905);
                num906 = num903 / num906;
                num904 *= num906;
                num905 *= num906;
                num904 *= 1.0 + draw_range(rng, -30, 31)? as f32 * 0.01;
                num905 *= 1.0 + draw_range(rng, -30, 31)? as f32 * 0.01;
                let ai1 = draw_max(rng, 2)? as f32;
                shot = Some(projectile(vx0, vy0, num904, num905, 346, 57, 0.0, me, 0.0, ai1));
            }
        } else if r.ai[1] > 60.0 && r.ai[1] < 240.0 && r.ai[1] % 8.0 == 0.0 {
            let mut num908 = 10.0f32;
            let vx0 = r.position_x + r.width as f32 * 0.5;
            let vy0 = r.position_y + r.height as f32 * 0.5 + 30.0;
            let mut num909 = ppx - vx0;
            let mut num910 = p.position_y - vy0;
            num910 -= num909.abs() * 0.3;
            num908 += num909.abs() * 0.004;
            if num908 > 14.0 {
                num908 = 14.0;
            }
            num909 += draw_range(rng, -50, 51)? as f32;
            num910 -= draw_range(rng, 50, 201)? as f32;
            let mut num911 = len(num909, num910);
            num911 = num908 / num911;
            num909 *= num911;
            num910 *= num911;
            num909 *= 1.0 + draw_range(rng, -30, 31)? as f32 * 0.01;
            num910 *= 1.0 + draw_range(rng, -30, 31)? as f32 * 0.01;
            let ty = draw_range(rng, 326, 329)?;
            shot = Some(projectile(vx0, vy0, num909, num910, ty, 40, 0.0, me, 0.0, 0.0));
        }
        if r.ai[1] >= 300.0 {
            r.ai[1] = 0.0;
            r.ai[0] = 0.0;
        }
    } else if r.ai[0] == 3.0 {
        state.scratch_f[0] = 4.0;
        r.ai[1] += 1.0;
        if r.ai[1] % 30.0 == 0.0 {
            let vx0 = r.position_x + r.width as f32 * 0.5;
            let vy0 = r.position_y + r.height as f32 * 0.5 + 30.0;
            let mut num913 = ppx - vx0;
            let mut num914 = p.position_y - vy0;
            let mut num915 = len(num913, num914);
            num915 = 16.0 / num915;
            num913 *= num915;
            num914 *= num915;
            num913 *= 1.0 + draw_range(rng, -20, 21)? as f32 * 0.001;
            num914 *= 1.0 + draw_range(rng, -20, 21)? as f32 * 0.001;
            shot = Some(projectile(vx0, vy0, num913, num914, 325, 75, 0.0, me, 0.0, 0.0));
        }
        if r.ai[1] >= 120.0 {
            r.ai[1] = 0.0;
            r.ai[0] = 0.0;
        }
    } else if r.ai[0] == 4.0 {
        state.scratch_f[0] = 4.0;
        r.ai[1] += 1.0;
        if r.ai[1] % 10.0 == 0.0 {
            let mut num918 = 12.0f32;
            let vx0 = r.position_x + r.width as f32 * 0.5;
            let vy0 = r.position_y + r.height as f32 * 0.5 + 30.0;
            let mut num919 = ppx - vx0;
            let mut num920 = p.position_y - vy0;
            num920 -= num919.abs() * 0.2;
            num918 += num919.abs() * 0.002;
            if num918 > 16.0 {
                num918 = 16.0;
            }
            num919 += draw_range(rng, -50, 51)? as f32;
            num920 -= draw_range(rng, 50, 201)? as f32;
            let mut num921 = len(num919, num920);
            num921 = num918 / num921;
            num919 *= num921;
            num920 *= num921;
            num919 *= 1.0 + draw_range(rng, -30, 31)? as f32 * 0.005;
            num920 *= 1.0 + draw_range(rng, -30, 31)? as f32 * 0.005;
            let ty = draw_range(rng, 326, 329)?;
            shot = Some(projectile(vx0, vy0, num919, num920, ty, 50, 0.0, me, 0.0, 0.0));
        }
        if r.ai[1] >= 240.0 {
            r.ai[1] = 0.0;
            r.ai[0] = 0.0;
        }
    }
    Ok(shot)
}

fn tail(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let input = state.input;
    let num891 = state.scratch_f[0];
    let mut flag62 = state.extra[0] != 0;
    let r = &mut state.record;
    let p = player_at(ctx, r.target);
    if (r.center().0 - p.center().0).abs() < 50.0 {
        flag62 = true;
    }
    if flag62 {
        r.velocity_x *= 0.9;
        if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
            r.velocity_x = 0.0;
        }
    } else {
        if r.direction > 0 {
            r.velocity_x = (r.velocity_x * 20.0 + num891) / 21.0;
        }
        if r.direction < 0 {
            r.velocity_x = (r.velocity_x * 20.0 - num891) / 21.0;
        }
    }
    let num923 = 80;
    let num924 = 20;
    let vx = r.center().0 - (num923 / 2) as f32;
    let vy = r.position_y + r.height as f32 - num924 as f32;
    let flag63 = r.position_x < p.position_x
        && r.position_x + r.width as f32 > p.position_x + p.width as f32
        && r.position_y + (r.height as f32) < p.position_y + p.height as f32 - 16.0;
    if flag63 {
        r.velocity_y += 0.5;
    } else if solid_collision(vx, vy, num923, num924, false, &input)? {
        if r.velocity_y > 0.0 {
            r.velocity_y = 0.0;
        }
        if (r.velocity_y as f64) > -0.2 {
            r.velocity_y -= 0.025;
        } else {
            r.velocity_y -= 0.2;
        }
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
    } else {
        if r.velocity_y < 0.0 {
            r.velocity_y = 0.0;
        }
        if (r.velocity_y as f64) < 0.1 {
            r.velocity_y += 0.025;
        } else {
            r.velocity_y += 0.5;
        }
    }
    if r.velocity_y > 10.0 {
        r.velocity_y = 10.0;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn santa_shoots_in_state_three() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = npc(57, 325);
            n.ai = [3.0, 29.0, 0.0, 0.0];
            let (r, cs) = run(advance, n, input(), &ps, &ns, 2, ok).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_LIGHT), (NPC_CMD_SPAWN_PROJECTILE, 325)]);
            assert_eq!({ r.ai }[1], 30.0);
            assert!({ cs[1].floats }[2] > 0.0, "aimed at the player to the right");
        });
    }

    #[test]
    fn everscream_dust_then_day_despawn() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = npc(57, 344);
            n.position_x = 100.0;
            n.width = 172;
            n.height = 196;
            n.ai = [1.0, 4.0, 0.0, 0.0];
            let (r, cs) = run(advance, n, input(), &ps, &ns, 9, ok).unwrap();
            assert!(cs.iter().any(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE && c.ints[0] == 345));
            assert_eq!({ r.ai }[1], 5.0);
            let mut day = input();
            day.day_time = 1;
            let (r, _) = run(advance, n, day, &ps, &ns, 9, ok).unwrap();
            assert_eq!(({ r.time_left }, { r.despawn_encouraged }), (10, 1));
        });
    }
}
