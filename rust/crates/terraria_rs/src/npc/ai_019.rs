//! NPC AI style 19, the antlion (pristine NPC.cs `if (aiStyle == 19)`, ~24547), as a phase machine over the shared pump
//! (npc.rs).
//!
//! Native: targeting, aim, the sand-tile and ground probes (native tile grid) and the `Main.rand` draws outside host
//! calls. Host: the Item5 sound, the shot (spawn + its field writes + SendData 27 in one service) and the sand dust.
//! C# side: csharp/common/PortDiag/NpcStyle19.cs.
//!
//! Locals across yields: extra[0] `flag28`, scratch_f[0..2] the aim, scratch_f[2..4] `center8`.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: `SoundEngine.PlaySound(SoundID.Item5, position)`.
pub const P_SOUND: i32 = npc_family_id(19, 0);
/// Presentation: the burrow sand dust (its inner draws in C#).
pub const P_DUST: i32 = npc_family_id(19, 1);
/// Service: the shot: projectile 31 (damage 10) at f0, f1 with velocity f2, f3; `ai[0] = 2`, `timeLeft = 300`,
/// `friendly = false`, SendData 27.
pub const S_SHOOT: i32 = npc_family_id(19, 0);

const PH_SOUNDED: u16 = 1;
const PH_FIRE: u16 = 2;
const PH_GROUND: u16 = 3;
const PH_DUSTED: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

const SPEED: f32 = 12.0;

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let r = &mut state.record;
            target_closest(r, ctx, true)?;
            let p = player(ctx, r.target);
            let (cx, cy) = r.center();
            let (pcx, _) = p.center();
            let mut dx = pcx - cx;
            let mut dy = p.position_y - cy;
            let k = SPEED / len(dx, dy);
            dx *= k;
            dy *= k;
            let mut flag28 = false;
            if r.direction_y < 0 {
                r.rotation = ((dy as f64).atan2(dx as f64) + 1.57) as f32;
                flag28 = !((r.rotation as f64) < -1.2) && !((r.rotation as f64) > 1.2);
                if p.active == 0 || p.dead != 0 {
                    flag28 = false;
                }
                if r.rotation < -0.8 {
                    r.rotation = -0.8;
                } else if r.rotation > 0.8 {
                    r.rotation = 0.8;
                }
                if r.velocity_x != 0.0 {
                    r.velocity_x *= 0.9;
                    // Pristine's `> -0.1 || < 0.1` is always true.
                    if r.velocity_x > -0.1 || r.velocity_x < 0.1 {
                        r.velocity_x = 0.0;
                        r.net_update = 1;
                    }
                }
            }
            state.extra[0] = flag28 as i32;
            state.scratch_f = [dx, dy, cx, cy];
            if state.record.ai[0] > 0.0 {
                if input.net_mode != 2 && state.record.ai[0] == 200.0 {
                    return yld(state, PH_SOUNDED, pres(P_SOUND, &[], &[]));
                }
                return goto(state, PH_SOUNDED);
            }
            goto(state, PH_FIRE)
        }
        PH_SOUNDED => {
            state.record.ai[0] -= 1.0;
            goto(state, PH_FIRE)
        }
        PH_FIRE => {
            let r = &mut state.record;
            if input.net_mode != 1 && r.ai[0] == 0.0 {
                let (cx, cy) = r.center();
                let tx = (cx / 16.0) as i32;
                let ty = ((r.position_y + r.height as f32 + 8.0) / 16.0) as i32;
                let [dx, dy, c8x, c8y] = state.scratch_f;
                if state.extra[0] != 0 {
                    let p = player(ctx, r.target);
                    if firing_distance_ok((cx, cy), p.center()) && can_hit_player(r, &p)? {
                        r.ai[0] = 200.0;
                        r.net_update = 1;
                        return yld(state, PH_GROUND, svc(S_SHOOT, &[], &[c8x, c8y, dx, dy]));
                    }
                } else if tx >= 0 && tx < input.max_tiles_x && ty >= 0 && ty < input.max_tiles_y {
                    let (_, tile_type) = crate::tile_grid::projectile_tile_active_type(tx, ty)?;
                    if tile_type == 421 || tile_type == 422 {
                        let a = r.rotation - 1.57;
                        let (ux, uy) = ((a as f64).cos() as f32, (a as f64).sin() as f32);
                        r.ai[0] = 200.0;
                        r.net_update = 1;
                        return yld(state, PH_GROUND, svc(S_SHOOT, &[], &[c8x, c8y, ux * SPEED, uy * SPEED]));
                    }
                }
            }
            goto(state, PH_GROUND)
        }
        PH_GROUND => {
            let r = &mut state.record;
            let x0 = r.position_x as i32 / 16;
            let x1 = (r.position_x + (r.width / 2) as f32) as i32 / 16;
            let x2 = (r.position_x + r.width as f32) as i32 / 16;
            let y = (r.position_y + r.height as f32) as i32 / 16;
            let inside = |x: i32| x >= 0 && x < input.max_tiles_x && y >= 0 && y < input.max_tiles_y;
            if !(inside(x0) && inside(x1) && inside(x2)) {
                // Pristine's try/catch: an index outside Main.tile ends the AI.
                return done(state);
            }
            let solid = |x: i32| -> Result<bool, i32> {
                let (nactive, _, solid, _, _) = crate::tile_grid::projectile_hook_tile(x, y)?;
                Ok(nactive && solid)
            };
            if solid(x0)? || solid(x1)? || solid(x2)? {
                r.no_gravity = 1;
                r.no_tile_collide = 1;
                r.velocity_y = -0.2;
                return done(state);
            }
            r.no_gravity = 0;
            r.no_tile_collide = 0;
            if next_max(rng, 2)? == 0 {
                return yld(state, PH_DUSTED, pres(P_DUST, &[], &[]));
            }
            done(state)
        }
        PH_DUSTED => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    #[test]
    fn antlion_cooldown_ticks_down_with_sound_at_200() {
        let (ps, ns) = kit_tables();
        let mut r = record(19, 69);
        r.ai[0] = 200.0;
        r.position_y = 1100.0; // below the player: directionY -1
        let input = NpcAiInput { max_tiles_x: 0, max_tiles_y: 0, ..NpcAiInput::default() };
        let (r, cs) = run(19, r, input, &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_SOUND)]);
        assert_eq!({ r.ai }[0], 199.0);
        assert!({ r.rotation }.abs() <= 0.8);
    }
}
