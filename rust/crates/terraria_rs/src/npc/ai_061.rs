//! NPC AI style 61, Everscream (pristine `NPC.AI()` inline block, NPC.cs 34013), as a phase machine.
//!
//! Native: targeting, the volley timers, all aim draws, the hover-over-ground movement (SolidCollision on the native
//! grid). Host: the light and the projectiles (plain SPAWN_PROJECTILE commands).
//!
//! Locals that survive a yield: extra[0] = `flag64` (stop), extra[1] = `flag65` (target in range), scratch_f[0] = `num980` (speed).

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation (style 61 block): `Lighting.AddLight(Center, 0.3, 0.26, 0.05)` when the center tile is not solid.
pub const P_LIGHT: i32 = npc_family_id(61, 0);

const PH_LIGHT: u16 = 1;
const PH_SERVER: u16 = 3;
const PH_GIFT: u16 = 4;
const PH_SPREAD: u16 = 5;
const PH_MOVE: u16 = 6;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn lt(r: &NpcRecord, k: f64) -> bool {
    (r.life as f64) < r.life_max as f64 * k
}

/// The three idle timers (`num987`, `num988`, `num989`), scaled by life.
fn timers(r: &NpcRecord) -> (i32, i32, i32) {
    let base = [600.0f64, 1200.0, 2700.0];
    let k = if lt(r, 0.25) {
        0.5
    } else if lt(r, 0.5) {
        0.75
    } else if lt(r, 0.75) {
        0.9
    } else {
        return (600, 1200, 2700);
    };
    ((base[0] * k) as i32, (base[1] * k) as i32, (base[2] * k) as i32)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            let mut num980 = 2.0f32;
            r.no_gravity = 1;
            r.no_tile_collide = 1;
            if input.day_time == 0 {
                target_closest(r, ctx, true)?;
            }
            let p = player(ctx, r.target);
            let flag65 = p.active != 0 && p.dead == 0 && dist(r.center(), p.center()) <= 2000.0;
            if lt(r, 0.75) {
                num980 = 3.0;
            }
            if lt(r, 0.5) {
                num980 = 4.0;
            }
            if lt(r, 0.25) {
                num980 = 5.0;
            }
            state.extra[0] = 0;
            state.extra[1] = flag65 as i32;
            state.scratch_f[0] = num980;
            yld(state, PH_LIGHT, pres(P_LIGHT, &[], &[]))
        }
        PH_LIGHT => {
            let flag65 = state.extra[1] != 0;
            let r = &mut state.record;
            if input.day_time != 0 {
                encourage_despawn(r, 10);
                state.scratch_f[0] = 8.0;
                if r.velocity_x == 0.0 {
                    r.velocity_x = 0.1;
                }
            } else if r.ai[0] == 0.0 {
                r.ai[1] += 1.0;
                if r.ai[1] >= 300.0 && input.net_mode != 1 {
                    target_closest(r, ctx, true)?;
                    r.ai[1] = 0.0;
                    r.ai[0] = 1.0;
                    r.net_update = 1;
                }
            } else if r.ai[0] == 1.0 {
                r.ai[1] += 1.0;
                state.extra[0] = 1;
                if flag65 {
                    let num981 = if lt(r, 0.25) {
                        8
                    } else if lt(r, 0.5) {
                        11
                    } else if lt(r, 0.75) {
                        14
                    } else {
                        16
                    };
                    if r.ai[1] % num981 as f32 == 0.0 {
                        let p = player(ctx, r.target);
                        let (cx, cy) = r.center();
                        let v115x = cx + (r.direction * 50) as f32;
                        let v115y = cy + nrange(rng, 15, 36)? as f32;
                        let mut n982 = p.position_x + p.width as f32 * 0.5 - v115x;
                        let mut n983 = p.center().1 - v115y;
                        n982 += nrange(rng, -40, 41)? as f32;
                        n983 += nrange(rng, -40, 41)? as f32;
                        let mut n984 = len(n982, n983);
                        n984 = 15.0 / n984;
                        n982 *= n984;
                        n983 *= n984;
                        n982 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.015;
                        n983 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.015;
                        if r.ai[1] > 240.0 {
                            r.ai[0] = 0.0;
                            r.ai[1] = 0.0;
                        }
                        let c = proj(&input, v115x, v115y, n982, n983, 180, 36, 0.0, 0.0, 0.0);
                        return yld(state, PH_SERVER, c);
                    }
                }
                if r.ai[1] > 240.0 {
                    r.ai[0] = 0.0;
                    r.ai[1] = 0.0;
                }
            }
            goto(state, PH_SERVER)
        }
        PH_SERVER => {
            if input.net_mode == 1 {
                return goto(state, PH_MOVE);
            }
            let r = &state.record;
            let (num987, num988, _) = timers(r);
            if nmax(rng, num987)? == 0 {
                let (cx, cy) = r.center();
                let v116x = cx - (r.direction * 24) as f32;
                let v116y = cy - 64.0;
                let mut n990 = (nrange(rng, 1, 100)? * r.direction) as f32;
                let mut n991 = 1.0f32;
                let mut n992 = len(n990, n991);
                n992 = 1.0 / n992;
                n990 *= n992;
                n991 *= n992;
                let c = proj(&input, v116x, v116y, n990, n991, 352, 80, 0.0, 0.0, 0.0);
                let _ = num988;
                return yld(state, PH_GIFT, c);
            }
            goto(state, PH_GIFT)
        }
        PH_GIFT => {
            let flag65 = state.extra[1] != 0;
            let r = &mut state.record;
            let (_, num988, _) = timers(r);
            if nmax(rng, num988)? == 0 {
                r.local_ai[1] = 1.0;
            }
            if r.local_ai[1] >= 1.0 {
                r.local_ai[1] += 1.0;
                let num995 = 12.0f32;
                let mut cmd_out = None;
                if flag65 && r.local_ai[1] % num995 == 0.0 {
                    let p = player(ctx, r.target);
                    let (cx, cy) = r.center();
                    let v117x = cx - (r.direction * 24) as f32;
                    let v117y = cy - 64.0;
                    let mut n996 = p.position_x + p.width as f32 * 0.5 - v117x;
                    let mut n997 = p.center().1 - v117y;
                    n996 += nrange(rng, -50, 51)? as f32;
                    n997 += nrange(rng, -50, 51)? as f32;
                    let mut n998 = len(n996, n997);
                    n998 = 12.5 / n998;
                    n996 *= n998;
                    n997 *= n998;
                    n996 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.015;
                    n997 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.015;
                    cmd_out = Some(proj(&input, v117x, v117y, n996, n997, 350, 42, 0.0, 0.0, 0.0));
                }
                if r.local_ai[1] >= 100.0 {
                    r.local_ai[1] = 0.0;
                }
                if let Some(c) = cmd_out {
                    return yld(state, PH_SPREAD, c);
                }
            }
            goto(state, PH_SPREAD)
        }
        PH_SPREAD => {
            let r = &mut state.record;
            let (_, _, num989) = timers(r);
            if nmax(rng, num989)? == 0 {
                r.local_ai[2] = 2.0;
            }
            if r.local_ai[2] > 0.0 {
                r.local_ai[2] += 1.0;
                let mut cmd_out = None;
                if r.local_ai[2] % 9.0 == 0.0 {
                    let (cx, cy) = r.center();
                    let v118x = cx - (r.direction * 24) as f32;
                    let v118y = cy - 64.0;
                    let mut n1002 = nrange(rng, -100, 101)? as f32;
                    let mut n1003 = -300.0f32;
                    let mut n1004 = len(n1002, n1003);
                    n1004 = 11.0 / n1004;
                    n1002 *= n1004;
                    n1003 *= n1004;
                    n1002 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.01;
                    n1003 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.01;
                    cmd_out = Some(proj(&input, v118x, v118y, n1002, n1003, 351, 50, 0.0, 0.0, 0.0));
                }
                if r.local_ai[2] >= 100.0 {
                    r.local_ai[2] = 0.0;
                }
                if let Some(c) = cmd_out {
                    return yld(state, PH_MOVE, c);
                }
            }
            goto(state, PH_MOVE)
        }
        PH_MOVE => {
            let num980 = state.scratch_f[0];
            let mut flag64 = state.extra[0] != 0;
            let r = &mut state.record;
            let p = player(ctx, r.target);
            if (r.center().0 - p.center().0).abs() < 50.0 {
                flag64 = true;
            }
            if flag64 {
                r.velocity_x *= 0.9;
                if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
                    r.velocity_x = 0.0;
                }
            } else {
                if r.direction > 0 {
                    r.velocity_x = (r.velocity_x * 20.0 + num980) / 21.0;
                }
                if r.direction < 0 {
                    r.velocity_x = (r.velocity_x * 20.0 - num980) / 21.0;
                }
            }
            let num1007 = 80;
            let num1008 = 20;
            let v119x = r.center().0 - (num1007 / 2) as f32;
            let v119y = r.position_y + r.height as f32 - num1008 as f32;
            let flag66 = r.position_x < p.position_x && r.position_x + r.width as f32 > p.position_x + p.width as f32 && r.position_y + (r.height as f32) < p.position_y + p.height as f32 - 16.0;
            if flag66 {
                r.velocity_y += 0.5;
            } else if solid_collision(v119x, v119y, num1007, num1008, false, &input)? {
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
            done(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn night_walk_over_ground() {
        let _g = grid(300, 100, |_, y| y >= 70);
        let (ps, ns) = world(2000.0, 1000.0);
        let r = npc(61, 344, 1500.0, 900.0, 172, 130);
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(61, r, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs)[0], (NPC_CMD_PRESENTATION, P_LIGHT));
        assert_eq!({ r2.ai }[1], 1.0);
        assert!({ r2.velocity_x } > 0.0);
    }
}
