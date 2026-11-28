//! NPC AI style 90, the Mothron-spawn family (pristine NPC.cs 38807, `aiStyle == 90`), as a phase machine over the
//! shared pump.
//!
//! Native: targeting, the chase / return / swoop modes and the solid-collision probes. Host (NpcStyle90.cs): service
//! 9000 (knockback scaled by difficulty) and service 9001, the separation loop, which writes other NPCs' velocities.

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_KNOCKBACK: i32 = npc_family_id(90, 0); // float = GetKnockbackMultiplier_ScaledByDifficulty(f0)
pub const S_SEPARATE: i32 = npc_family_id(90, 1); // the same-type push loop (this NPC and the others)

const PH_START: u16 = 0;
const PH_TOP: u16 = 1;
const PH_MAIN: u16 = 2;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn player_center(ctx: &NpcContext, r: &NpcRecord) -> Result<(f32, f32, bool, bool), i32> {
    let p = player(ctx, r.target)?;
    let (x, y) = p.center();
    Ok((x, y, p.active != 0, p.dead != 0))
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            state.record.no_tile_collide = 0;
            yield_cmd(state, PH_TOP, service(S_KNOCKBACK, &[], &[0.4]))
        }
        PH_TOP => {
            let h = answer(host)?;
            let r = &mut state.record;
            r.knock_back_resist = h.float_value;
            r.no_gravity = 1;
            r.rotation = (r.rotation * 9.0 + r.velocity_x * 0.1) / 10.0;
            if input.eclipse == 0 {
                encourage_despawn(r, 5);
                r.velocity_y -= 0.2;
                if r.velocity_y < -8.0 {
                    r.velocity_y = -8.0;
                }
                r.no_tile_collide = 1;
                return finish(state);
            }
            if r.ai[0] == 0.0 || r.ai[0] == 1.0 {
                return yield_cmd(state, PH_MAIN, service(S_SEPARATE, &[], &[]));
            }
            state.phase = PH_MAIN;
            Ok(None)
        }
        PH_MAIN => {
            host.take();
            let r = &mut state.record;
            let bad = r.target < 0 || {
                let (_, _, active, dead) = player_center(ctx, r)?;
                dead || !active
            };
            if bad {
                target_closest(r, ctx, true)?;
                let (px, py, _, dead) = player_center(ctx, r)?;
                let (cx, cy) = r.center();
                if dead || len(px - cx, py - cy) > 3000.0 {
                    r.ai[0] = -1.0;
                }
            } else {
                let (px, py, _, _) = player_center(ctx, r)?;
                let (cx, cy) = r.center();
                if r.ai[0] > 1.0 && len(px - cx, py - cy) > 1000.0 {
                    r.ai[0] = 1.0;
                }
            }
            if r.ai[0] == -1.0 {
                (r.velocity_x, r.velocity_y) = div2(r.velocity_x * 9.0 + 0.0, r.velocity_y * 9.0 + -8.0, 10.0);
                r.no_tile_collide = 1;
                r.dont_take_damage = 1;
            } else if r.ai[0] == 0.0 {
                target_closest(r, ctx, true)?;
                r.sprite_direction = r.direction;
                if r.collide_x != 0 {
                    r.velocity_x *= -r.old_velocity_x * 0.5;
                    r.velocity_x = r.velocity_x.clamp(-4.0, 4.0);
                }
                if r.collide_y != 0 {
                    r.velocity_y *= -r.old_velocity_y * 0.5;
                    r.velocity_y = r.velocity_y.clamp(-4.0, 4.0);
                }
                let (px, py, _, _) = player_center(ctx, r)?;
                let (cx, cy) = r.center();
                let (mut vx, mut vy) = (px - cx, py - cy);
                let l = len(vx, vy);
                if l > 800.0 {
                    r.ai = [1.0, 0.0, 0.0, 0.0];
                } else if l > 200.0 {
                    let num1333 = 5.5 + l / 100.0 + r.ai[1] / 15.0;
                    let num1334 = 40.0f32;
                    (vx, vy) = normalize(vx, vy);
                    vx *= num1333;
                    vy *= num1333;
                    (r.velocity_x, r.velocity_y) = div2(r.velocity_x * (num1334 - 1.0) + vx, r.velocity_y * (num1334 - 1.0) + vy, num1334);
                } else if len(r.velocity_x, r.velocity_y) > 2.0 {
                    r.velocity_x *= 0.95;
                    r.velocity_y *= 0.95;
                } else if len(r.velocity_x, r.velocity_y) < 1.0 {
                    r.velocity_x *= 1.05;
                    r.velocity_y *= 1.05;
                }
                r.ai[1] += 1.0;
                if r.ai[1] >= 90.0 {
                    r.ai[1] = 0.0;
                    r.ai[0] = 2.0;
                }
            } else if r.ai[0] == 1.0 {
                r.collide_x = 0;
                r.collide_y = 0;
                r.no_tile_collide = 1;
                r.knock_back_resist = 0.0;
                let bad = r.target < 0 || {
                    let (_, _, active, dead) = player_center(ctx, r)?;
                    !active || dead
                };
                if bad {
                    target_closest(r, ctx, true)?;
                }
                if r.velocity_x < 0.0 {
                    r.direction = -1;
                } else if r.velocity_x > 0.0 {
                    r.direction = 1;
                }
                r.sprite_direction = r.direction;
                r.rotation = (r.rotation * 9.0 + r.velocity_x * 0.08) / 10.0;
                let (px, py, _, _) = player_center(ctx, r)?;
                let (cx, cy) = r.center();
                let (mut vx, mut vy) = (px - cx, py - cy);
                if len(vx, vy) < 300.0 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                    r.ai = [0.0; 4];
                }
                r.ai[2] += 1.0 / 60.0;
                let num1335 = 5.5 + r.ai[2] + len(vx, vy) / 150.0;
                let num1336 = 35.0f32;
                (vx, vy) = normalize(vx, vy);
                vx *= num1335;
                vy *= num1335;
                (r.velocity_x, r.velocity_y) = div2(r.velocity_x * (num1336 - 1.0) + vx, r.velocity_y * (num1336 - 1.0) + vy, num1336);
            } else if r.ai[0] == 2.0 {
                if r.velocity_x < 0.0 {
                    r.direction = -1;
                } else if r.velocity_x > 0.0 {
                    r.direction = 1;
                }
                r.sprite_direction = r.direction;
                r.rotation = (r.rotation * 7.0 + r.velocity_x * 0.1) / 8.0;
                r.knock_back_resist = 0.0;
                r.no_tile_collide = 1;
                let (px, py, _, _) = player_center(ctx, r)?;
                let (cx, cy) = r.center();
                let (mut vx, mut vy) = (px - cx, py - cy);
                vy -= 8.0;
                let num1337 = 9.0f32;
                let num1338 = 8.0f32;
                (vx, vy) = normalize(vx, vy);
                vx *= num1337;
                vy *= num1337;
                (r.velocity_x, r.velocity_y) = div2(r.velocity_x * (num1338 - 1.0) + vx, r.velocity_y * (num1338 - 1.0) + vy, num1338);
                r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
                r.sprite_direction = r.direction;
                r.ai[1] += 1.0;
                if r.ai[1] > 10.0 {
                    r.velocity_x = vx;
                    r.velocity_y = vy;
                    r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
                    r.ai[0] = 2.1;
                    r.ai[1] = 0.0;
                }
            } else {
                if r.ai[0] != 2.1 {
                    return finish(state);
                }
                if r.velocity_x < 0.0 {
                    r.direction = -1;
                } else if r.velocity_x > 0.0 {
                    r.direction = 1;
                }
                r.sprite_direction = r.direction;
                r.velocity_x *= 1.01;
                r.velocity_y *= 1.01;
                r.knock_back_resist = 0.0;
                r.no_tile_collide = 1;
                r.ai[1] += 1.0;
                let num1339 = 45;
                if r.ai[1] > num1339 as f32 {
                    if !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                        r.ai[0] = 0.0;
                        r.ai[1] = 0.0;
                        r.ai[2] = 0.0;
                    } else if r.ai[1] > (num1339 * 2) as f32 {
                        r.ai[0] = 1.0;
                        r.ai[1] = 0.0;
                        r.ai[2] = 0.0;
                    }
                }
            }
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn despawns_without_an_eclipse_and_chases_during_one() {
        let _g = grid(|_, _| false);
        let mut w = world(600.0, 300.0);
        let r = npc(478, 90, 100.0, 300.0, 30, 30);
        let (out, cmds) = run(90, r, &w, 1, quiet).unwrap();
        assert_eq!(kinds(&cmds), vec![(NPC_CMD_SERVICE, S_KNOCKBACK)]);
        assert!({ out.velocity_y } < 0.0);
        assert_eq!({ out.time_left }, 5);
        w.input.eclipse = 1;
        let (out, cmds) = run(90, r, &w, 1, quiet).unwrap();
        assert_eq!(kinds(&cmds), vec![(NPC_CMD_SERVICE, S_KNOCKBACK), (NPC_CMD_SERVICE, S_SEPARATE)]);
        assert!({ out.velocity_x } > 0.0, "chases the player to the right");
        assert_eq!({ out.ai[1] }, 1.0);
    }
}
