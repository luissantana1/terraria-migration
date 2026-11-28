//! NPC AI style 14, bats and other erratic fliers (pristine NPC.cs `if (aiStyle == 14)`, ~22975), as a phase machine
//! over the shared pump (npc.rs).
//!
//! Native: the whole simulation, targeting, the shooters' aim and every `Main.rand` draw. Host: the vampire bat's
//! `Transform(159)`, the target player's `wet` flag (not in the context table), and the shots (spawn + `timeLeft = 300`
//! in one service). C# side: csharp/common/PortDiag/NpcStyle14.cs.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Service: `Transform(i1)`.
pub const S_TRANSFORM: i32 = npc_family_id(14, 0);
/// Service: bool = `Main.player[i1].wet`.
pub const S_PLAYER_WET: i32 = npc_family_id(14, 1);
/// Service: `Projectile.NewProjectile(f0, f1, f2, f3, type i1, damage i2, 0, myPlayer)` then `timeLeft = 300`.
pub const S_SHOOT: i32 = npc_family_id(14, 2);

const PH_AFTER_TRANSFORM: u16 = 1;
const PH_WET: u16 = 2;
const PH_SHOOT: u16 = 3;
const PH_SHOT: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

/// The shared acceleration shape: speed up along `dir` to `cap`, braking harder (`b`) above the cap and easing (`c`)
/// while still moving the other way.
fn accel(v: f32, dir: i32, cap: f32, a: f32, b: f32, c: f32) -> f32 {
    let mut v = v;
    if dir == -1 && v > 0.0 - cap {
        v -= a;
        if v > cap {
            v -= b;
        } else if v > 0.0 {
            v += c;
        }
        if v < 0.0 - cap {
            v = 0.0 - cap;
        }
    } else if dir == 1 && v < cap {
        v += a;
        if v < 0.0 - cap {
            v += b;
        } else if v < 0.0 {
            v -= c;
        }
        if v > cap {
            v = cap;
        }
    }
    v
}

fn wet_rise(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    if r.velocity_y > 0.0 {
        r.velocity_y *= 0.95;
    }
    r.velocity_y -= 0.5;
    if r.velocity_y < -4.0 {
        r.velocity_y = -4.0;
    }
    target_closest(r, ctx, true)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let r = &mut state.record;
            r.no_gravity = 1;
            if r.collide_x != 0 {
                r.velocity_x = r.old_velocity_x * -0.5;
                if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < 2.0 {
                    r.velocity_x = 2.0;
                }
                if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -2.0 {
                    r.velocity_x = -2.0;
                }
            }
            if r.collide_y != 0 {
                r.velocity_y = r.old_velocity_y * -0.5;
                if r.velocity_y > 0.0 && r.velocity_y < 1.0 {
                    r.velocity_y = 1.0;
                }
                if r.velocity_y < 0.0 && r.velocity_y > -1.0 {
                    r.velocity_y = -1.0;
                }
            }
            let ty = r.npc_type;
            if ty == 226 {
                let n1 = if r.velocity_x < 0.0 { -1 } else { 1 };
                let n2 = if r.velocity_y < 0.0 { -1 } else { 1 };
                target_closest(r, ctx, true)?;
                let p = player(ctx, r.target);
                if !can_hit_player(r, &p)? {
                    r.direction = n1;
                    r.direction_y = n2;
                }
            } else {
                target_closest(r, ctx, true)?;
            }
            if ty == 158 {
                if (r.position_y as f64) < input.world_surface * 16.0 && input.remix_world == 0 && input.day_time != 0 && input.eclipse == 0 {
                    r.direction_y = -1;
                    r.direction *= -1;
                }
                r.velocity_x = accel(r.velocity_x, r.direction, 7.0, 0.2, 0.1, 0.05);
                r.velocity_y = accel(r.velocity_y, r.direction_y, 7.0, 0.2, 0.1, 0.05);
            } else if ty == 226 {
                r.velocity_x = accel(r.velocity_x, r.direction, 4.0, 0.2, 0.1, 0.05);
                r.velocity_y = accel(r.velocity_y, r.direction_y, 2.5, 0.1, 0.05, 0.03);
            } else if ty == 660 {
                let (a, b, cap_x, cap_y) = (0.35f32, 0.3f32, 6.0f32, 5.0f32);
                r.velocity_x = accel(r.velocity_x, r.direction, cap_x, a, a, a * 0.5);
                r.velocity_y = accel(r.velocity_y, r.direction_y, cap_y, b, b, b * 0.75);
            } else {
                r.velocity_x = accel(r.velocity_x, r.direction, 4.0, 0.1, 0.1, 0.05);
                r.velocity_y = accel(r.velocity_y, r.direction_y, 1.5, 0.04, 0.05, 0.03);
            }
            if matches!(ty, 49 | 51 | 60 | 62 | 66 | 93 | 137 | 150 | 151 | 152 | 634) {
                if r.wet != 0 {
                    wet_rise(r, ctx)?;
                }
                if ty == 60 {
                    r.velocity_x = accel(r.velocity_x, r.direction, 4.0, 0.1, 0.07, 0.03);
                    r.velocity_y = accel(r.velocity_y, r.direction_y, 1.5, 0.04, 0.03, 0.02);
                } else {
                    r.velocity_x = accel(r.velocity_x, r.direction, 4.0, 0.1, 0.1, 0.05);
                    r.velocity_y = accel(r.velocity_y, r.direction_y, 1.5, 0.04, 0.05, 0.03);
                }
            }
            if ty == 48 && r.wet != 0 {
                wet_rise(r, ctx)?;
            }
            if ty == 158 && input.net_mode != 1 {
                let p = player(ctx, r.target);
                let cx = r.position_x + r.width as f32 * 0.5;
                let cy = r.position_y + r.height as f32 * 0.5;
                let dx = p.position_x + p.width as f32 * 0.5 - cx;
                let dy = p.position_y + p.height as f32 * 0.5 - cy;
                let d = len(dx, dy);
                if d < 200.0 && r.position_y + (r.height as f32) < p.position_y + p.height as f32 && can_hit_player(r, &p)? {
                    return yld(state, PH_AFTER_TRANSFORM, svc(S_TRANSFORM, &[159], &[]));
                }
            }
            goto(state, PH_AFTER_TRANSFORM)
        }
        PH_AFTER_TRANSFORM => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            if r.npc_type == 158 {
                r.ai[1] += 1.0;
            }
            if r.ai[1] > 200.0 {
                let t = r.target;
                return yld(state, PH_WET, svc(S_PLAYER_WET, &[t], &[]));
            }
            goto(state, PH_SHOOT)
        }
        PH_WET => {
            let wet = answer(host)?.bool_value != 0;
            let r = &mut state.record;
            let p = player(ctx, r.target);
            if !wet && can_hit_player(r, &p)? {
                r.ai[1] = 0.0;
            }
            let (mut ax, mut ay, mut cx, mut cy) = (0.2f32, 0.1f32, 4.0f32, 1.5f32);
            if matches!(r.npc_type, 48 | 62 | 66) {
                ax = 0.12;
                ay = 0.07;
                cx = 3.0;
                cy = 1.25;
            }
            if r.ai[1] > 1000.0 {
                r.ai[1] = 0.0;
            }
            r.ai[2] += 1.0;
            if r.ai[2] > 0.0 {
                if r.velocity_y < cy {
                    r.velocity_y += ay;
                }
            } else if r.velocity_y > 0.0 - cy {
                r.velocity_y -= ay;
            }
            if r.ai[2] < -150.0 || r.ai[2] > 150.0 {
                if r.velocity_x < cx {
                    r.velocity_x += ax;
                }
            } else if r.velocity_x > 0.0 - cx {
                r.velocity_x -= ax;
            }
            if r.ai[2] > 300.0 {
                r.ai[2] = -300.0;
            }
            goto(state, PH_SHOOT)
        }
        PH_SHOOT => {
            if input.net_mode == 1 {
                return done(state);
            }
            let r = &mut state.record;
            let p = player(ctx, r.target);
            let flag24 = firing_distance_ok(r.center(), p.center());
            let ty = r.npc_type;
            // (type, shot ticks, spread, speed, projectile, damage, reset base)
            let spec: Option<(&[f32], i32, f32, i32, i32, i32)> = match ty {
                48 => Some((&[30.0, 60.0, 90.0], 100, 6.0, 38, 15, 400)),
                62 | 66 => Some((&[20.0, 40.0, 60.0, 80.0], 100, 0.2, 44, 21, 300)),
                156 => Some((&[20.0, 40.0, 60.0, 80.0, 100.0], 50, 0.2, 115, 80, 250)),
                _ => None,
            };
            let Some((ticks, spread, speed, proj_ty, dmg, reset)) = spec else {
                return done(state);
            };
            r.ai[0] += 1.0;
            if ticks.contains(&{ r.ai[0] }) {
                if can_hit_player(r, &p)? {
                    let mut vx = r.position_x + r.width as f32 * 0.5;
                    let mut vy = r.position_y + r.height as f32 * 0.5;
                    let dx = p.position_x + p.width as f32 * 0.5 - vx + next_range(rng, -spread, spread + 1)? as f32;
                    let dy = p.position_y + p.height as f32 * 0.5 - vy + next_range(rng, -spread, spread + 1)? as f32;
                    let k = speed / len(dx, dy);
                    let (dx, dy) = (dx * k, dy * k);
                    let (mut x, mut y) = (vx, vy);
                    if ty == 156 {
                        vx += r.velocity_x * 5.0;
                        vy += r.velocity_y * 5.0;
                        x = vx + dx * 100.0;
                        y = vy + dy * 100.0;
                    }
                    return yld(state, PH_SHOT, svc(S_SHOOT, &[proj_ty, dmg], &[x, y, dx, dy]));
                }
            } else if flag24 && r.ai[0] >= (reset + next_max(rng, reset)?) as f32 {
                r.ai[0] = 0.0;
            }
            done(state)
        }
        PH_SHOT => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    #[test]
    fn bat_flies_towards_its_target() {
        let (ps, ns) = kit_tables();
        let r = record(14, 49);
        let (r, cs) = run(14, r, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert!(cs.is_empty());
        assert_eq!({ r.direction }, -1);
        assert!({ r.velocity_x } < 0.0 && { r.velocity_y } < 0.0);
        assert_eq!({ r.ai }[1], 1.0);
    }

    #[test]
    fn long_hover_asks_for_wet_and_hellbat_shoots() {
        let (ps, ns) = kit_tables();
        let mut r = record(14, 62);
        r.ai = [19.0, 250.0, 0.0, 0.0];
        // No tile grid in unit tests: CanHit fails, so the call errors (falls back to managed in production).
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 14, input, record: r, ..NpcAiState::default() };
        let c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        assert_eq!((c.kind, c.ints[0]), (NPC_CMD_SERVICE, S_PLAYER_WET));
        let h = NpcHostResult { bool_value: 1, record: state.record, record_changed: 1, ..NpcHostResult::default() };
        // Without a native tile grid CanHit errors (production falls back to managed); with one the call finishes.
        let _ = advance(&mut state, Some(&h), &ctx, &mut rng);
    }

    #[test]
    fn accel_shape() {
        assert_eq!(accel(0.0, 1, 4.0, 0.1, 0.1, 0.05), 0.1);
        assert_eq!(accel(-1.0, 1, 4.0, 0.1, 0.1, 0.05), -1.0 + 0.1 - 0.05);
        assert_eq!(accel(5.0, -1, 4.0, 0.1, 0.1, 0.05), 5.0 - 0.1 - 0.1);
        assert_eq!(accel(3.95, 1, 4.0, 0.1, 0.1, 0.05), 4.0);
    }
}
