//! NPC AI style 76, the Martian Saucer core (pristine `NPC.AI()` inline block, NPC.cs 36456), as a phase machine.
//!
//! Native: targeting, the attack-cycle state machine, the ground scans (native grid), the deathray sweep. Host:
//! spawning the turrets / cannons / body (pristine setup), the deathray projectile and its sound.
//!
//! Locals that survive a yield: none (the deathray yields at the end of its arm and the tail only reads the record).

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 76 block).
pub const P_RAY_SOUND: i32 = npc_family_id(76, 0); // SoundEngine.PlaySound(SoundID.Item12, Center)
// Service ids.
pub const S_SPAWN: i32 = npc_family_id(76, 0); // the type 395 part spawn: 2 x 393, 2 x 394, 392, linked as in pristine

const PH_MAIN: u16 = 1;
const PH_RAY_SOUND: u16 = 2;
const PH_TAIL: u16 = 3;
const PH_KILLED: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn stage(ai3: f32) -> i32 {
    if ai3 >= 580.0 {
        0
    } else if ai3 >= 440.0 {
        5
    } else if ai3 >= 420.0 {
        4
    } else if ai3 >= 280.0 {
        3
    } else if ai3 >= 260.0 {
        2
    } else if ai3 >= 20.0 {
        1
    } else {
        0
    }
}

/// The ground scan under the center: 1 when standing in a solid block, else the free tiles below (up to 150).
fn ground(r: &NpcRecord, input: &NpcAiInput) -> Result<i32, i32> {
    let x = r.center().0 as i32 / 16;
    let y = (r.position_y + r.height as f32) as i32 / 16;
    if cell(x, y)?.solid_block() {
        return Ok(1);
    }
    let mut n = 0;
    while n < 150 && y + n < input.max_tiles_y {
        if cell(x, y + n)?.solid_block() {
            n -= 1;
            break;
        }
        n += 1;
    }
    Ok(n)
}

/// Rise over low ground: `velocity.Y` toward -4 (limited by the clearance) when closer than `limit`, else damp by `damp`.
fn hover(r: &mut NpcRecord, input: &NpcAiInput, limit: f32, damp: f32) -> Result<(), i32> {
    let num = (ground(r, input)? * 16) as f32;
    if num < limit {
        let mut target = -4.0f32;
        if -target > num {
            target = -num;
        }
        r.velocity_y = lerp(r.velocity_y, target, 0.05);
    } else {
        r.velocity_y *= damp;
    }
    Ok(())
}

fn approach(r: &mut NpcRecord, dx: f32, dy: f32, speed: f32) {
    let (nx, ny) = normalize(dx, dy);
    let (vx, vy) = vlerp((r.velocity_x, r.velocity_y), (nx * speed, ny * speed), 0.1);
    r.velocity_x = vx;
    r.velocity_y = vy;
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            if r.local_ai[3] == 0.0 && input.net_mode != 1 && r.npc_type == 395 {
                r.local_ai[3] = 1.0;
                return yld(state, PH_MAIN, svc(S_SPAWN, &[], &[]));
            }
            goto(state, PH_MAIN)
        }
        PH_MAIN => {
            let r = &mut state.record;
            if r.ai[0] == 3.0 {
                let c = strike_self(r, 9999, 0.0, 0);
                return yld(state, PH_KILLED, c);
            }
            let center = r.center();
            let num1170 = 5600.0f32;
            let mut p = player(ctx, r.target);
            if r.target < 0 || r.target == 255 || p.dead != 0 || p.active == 0 || dist(p.center(), center) > num1170 {
                target_closest(r, ctx, true)?;
                p = player(ctx, r.target);
                r.net_update = 1;
            }
            if (p.dead != 0 || p.active == 0 || dist(p.center(), center) > num1170) && r.ai[0] != 1.0 {
                if r.ai[0] == 0.0 {
                    r.ai[0] = -1.0;
                }
                if r.ai[0] == 2.0 {
                    r.ai[0] = -2.0;
                }
                r.net_update = 1;
            }
            let pc = p.center();
            if r.ai[0] == -1.0 || r.ai[0] == -2.0 {
                r.velocity_y -= 0.4;
                encourage_despawn(r, 10);
                if p.dead == 0 {
                    r.time_left = 300;
                    if r.ai[0] == -2.0 {
                        r.ai[0] = 2.0;
                    }
                    if r.ai[0] == 0.0 {
                        r.ai[0] = 0.0;
                    }
                    r.ai[1] = 0.0;
                    r.ai[2] = 0.0;
                    r.ai[3] = 0.0;
                    r.net_update = 1;
                }
            } else if r.ai[0] == 0.0 {
                let prev = stage(r.ai[3]);
                r.ai[3] += 1.0;
                if r.ai[3] >= 600.0 {
                    r.ai[3] = 0.0;
                }
                let num1171 = stage(r.ai[3]);
                if num1171 != prev {
                    if num1171 == 0 {
                        r.ai[2] = 0.0;
                    }
                    if num1171 == 1 {
                        r.ai[2] = if signf(pc.0 - center.0) == 1 { 1.0 } else { -1.0 };
                    }
                    if num1171 == 2 {
                        r.ai[2] = 0.0;
                    }
                    r.net_update = 1;
                }
                if num1171 == 0 {
                    if r.ai[2] == 0.0 {
                        r.ai[2] = (-600 * signf(center.0 - pc.0)) as f32;
                    }
                    let dx = pc.0 + r.ai[2] - center.0;
                    let dy = pc.1 + -250.0 - center.1;
                    if len(dx, dy) < 50.0 {
                        r.ai[3] = 19.0;
                    } else {
                        approach(r, dx, dy, 16.0);
                    }
                }
                if num1171 == 1 {
                    hover(r, &input, 250.0, 0.95)?;
                    r.velocity_x = 3.5 * r.ai[2];
                }
                match num1171 {
                    2 => {
                        if r.ai[2] == 0.0 {
                            r.ai[2] = (300 * signf(center.0 - pc.0)) as f32;
                        }
                        let dx = pc.0 + r.ai[2] - center.0;
                        let mut dy = pc.1 + -170.0 - center.1;
                        let num1192 = (ground(r, &input)? * 16) as f32;
                        let num1193 = 170.0f32;
                        if num1192 < num1193 {
                            dy -= num1193 - num1192;
                        }
                        if len(dx, dy) < 70.0 {
                            r.ai[3] = 279.0;
                        } else {
                            approach(r, dx, dy, 20.0);
                        }
                    }
                    3 => {
                        let num1180 = 0.85f32;
                        hover(r, &input, 170.0, num1180)?;
                        r.velocity_x *= num1180;
                    }
                    _ => {}
                }
                match num1171 {
                    4 => {
                        let dx = pc.0 + 0.0 - center.0;
                        let dy = pc.1 + -250.0 - center.1;
                        if len(dx, dy) < 50.0 {
                            r.ai[3] = 439.0;
                        } else {
                            approach(r, dx, dy, 16.0);
                        }
                    }
                    5 => {
                        r.velocity_x *= 0.85;
                        r.velocity_y *= 0.85;
                    }
                    _ => {}
                }
            } else if r.ai[0] == 1.0 {
                r.dont_take_damage = 0;
                r.velocity_x *= 0.96;
                r.velocity_y *= 0.96;
                let num1194 = 150.0f32;
                r.ai[1] += 1.0;
                let two_pi = std::f32::consts::PI * 2.0;
                let wobble = |a: f32| rotated_by(0.0, 1.0, a as f64).1;
                if r.ai[1] >= num1194 {
                    r.ai[0] = 2.0;
                    r.ai[1] = 0.0;
                    r.rotation = 0.0;
                    r.net_update = 1;
                } else if r.ai[1] < 40.0 {
                    r.rotation = wobble(r.ai[1] / 40.0 * two_pi) * 0.2;
                } else if r.ai[1] < 80.0 {
                    r.rotation = wobble(r.ai[1] / 20.0 * two_pi) * 0.3;
                } else if r.ai[1] < 120.0 {
                    r.rotation = wobble(r.ai[1] / 10.0 * two_pi) * 0.4;
                } else {
                    r.rotation = (r.ai[1] - 120.0) / 30.0 * two_pi;
                }
            } else if r.ai[0] == 2.0 {
                let num1196 = 3600.0f32;
                let num1197 = 120.0f32;
                let num1198 = 60.0f32;
                let prev = (r.ai[3] % num1197 >= num1198) as i32;
                r.ai[3] += 1.0;
                let num1199 = (r.ai[3] % num1197 >= num1198) as i32;
                let mut fire = false;
                if num1199 != prev {
                    if num1199 == 1 {
                        r.ai[2] = if signf(pc.0 - center.0) == 1 { 1.0 } else { -1.0 };
                        fire = true;
                    }
                    r.net_update = 1;
                }
                if r.ai[3] >= num1196 {
                    r.ai[0] = 2.0;
                    r.ai[1] = 0.0;
                    r.ai[2] = 0.0;
                    r.ai[3] = 0.0;
                    r.net_update = 1;
                } else if num1199 == 0 {
                    let dx = pc.0 + r.ai[2] * 350.0 - center.0;
                    let dy = pc.1 + -250.0 - center.1;
                    approach(r, dx, dy, 16.0);
                } else {
                    hover(r, &input, 250.0, 0.95)?;
                    r.velocity_x = 8.0 * r.ai[2];
                }
                r.rotation = 0.0;
                if fire {
                    // The ray and its sound run here, after the movement: neither reads the NPC's velocity.
                    if input.net_mode != 1 {
                        let (cx, cy) = r.center();
                        let c = proj(&input, cx, cy, 0.0, 0.0, 447, 80, 0.0, (r.who_am_i + 1) as f32, 0.0);
                        return yld(state, PH_RAY_SOUND, c);
                    }
                    return goto(state, PH_RAY_SOUND);
                }
            }
            goto(state, PH_TAIL)
        }
        PH_RAY_SOUND => yld(state, PH_TAIL, pres(P_RAY_SOUND, &[], &[])),
        PH_TAIL => {
            let r = &mut state.record;
            let max_x = (input.max_tiles_x * 16) as f32;
            let max_y = (input.max_tiles_y * 16) as f32;
            let out = r.position_y < -100.0 || r.position_x < -100.0 || r.position_y > (input.max_tiles_y * 16 + 100) as f32 || r.position_x > (input.max_tiles_x * 16 + 100) as f32;
            if out {
                r.position_x = clampf(r.position_x, -100.0, 100.0 + max_x);
                r.position_y = clampf(r.position_y, -100.0, 100.0 + max_y);
                r.active = 0;
                r.net_update = 1;
            }
            done(state)
        }
        PH_KILLED => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn first_tick_spawns_parts_then_sweeps() {
        let _g = grid(300, 100, |_, y| y >= 90);
        let (ps, ns) = world(2000.0, 1000.0);
        let r = npc(76, 395, 1500.0, 700.0, 100, 50);
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(76, r, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_SPAWN)]);
        assert_eq!({ r2.ai }[3], 1.0);
        assert_eq!({ r2.local_ai }[3], 1.0);
        assert!({ r2.velocity_x } != 0.0);
    }

    #[test]
    fn deathray_fires_on_the_cycle_edge() {
        let _g = grid(300, 100, |_, y| y >= 90);
        let (ps, ns) = world(2000.0, 1000.0);
        let mut r = npc(76, 395, 1500.0, 700.0, 100, 50);
        r.local_ai[3] = 1.0;
        r.ai = [2.0, 0.0, 0.0, 59.0];
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(76, r, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SPAWN_PROJECTILE, 447), (NPC_CMD_PRESENTATION, P_RAY_SOUND)]);
        assert_eq!({ r2.ai }[2], 1.0);
        assert_eq!({ r2.velocity_x }, 8.0);
    }
}
