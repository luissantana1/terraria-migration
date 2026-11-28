//! NPC AI style 80, the Martian Probe (pristine `NPC.AI()` inline block, NPC.cs 36920), as a phase machine.
//!
//! Native: patrol, the ground scan (WorldGen.SolidTile on the native grid), spotting and fleeing. Host: starting the
//! Martian invasion and the light.

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation (style 80 block): `Lighting.AddLight(Center, (i1 ? Red : SkyBlue) * 0.65)`.
pub const P_LIGHT: i32 = npc_family_id(80, 0);
/// Service: `Main.StartInvasion(4)`.
pub const S_INVASION: i32 = npc_family_id(80, 0);

const PH_LIGHT: u16 = 1;
const PH_DONE: u16 = 2;
const PH_INVADED: u16 = 3;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            if r.ai[0] == 0.0 {
                if r.direction == 0 {
                    target_closest(r, ctx, true)?;
                    r.net_update = 1;
                }
                if r.collide_x != 0 {
                    r.direction = -r.direction;
                    r.net_update = 1;
                }
                r.velocity_x = 3.0 * r.direction as f32;
                let (cx, cy) = r.center();
                let (px, py) = to_tile(cx, cy);
                let mut num1208 = 30;
                if in_world(&input, px, py, 30) {
                    for k in 0..30 {
                        if solid_tile(px, py + k)? {
                            num1208 = k;
                            break;
                        }
                    }
                }
                if num1208 < 15 {
                    r.velocity_y = (r.velocity_y - 0.05).max(-3.5);
                } else if num1208 < 20 {
                    r.velocity_y *= 0.95;
                } else {
                    r.velocity_y = (r.velocity_y + 0.05).min(1.5);
                }
                let (num1210, distance) = find_closest_player(r, ctx);
                // Pristine returns here (no light) when nobody is around.
                if num1210 == -1 || player(ctx, num1210).dead != 0 {
                    return done(state);
                }
                if distance < 352.0 && player(ctx, num1210).center().1 > r.center().1 {
                    r.ai[0] = 1.0;
                    r.ai[1] = 0.0;
                    r.net_update = 1;
                }
            } else if r.ai[0] == 1.0 {
                r.ai[1] += 1.0;
                r.velocity_x *= 0.95;
                r.velocity_y *= 0.95;
                if r.ai[1] >= 60.0 {
                    r.ai[1] = 0.0;
                    r.ai[0] = 2.0;
                    let (num1211, _) = find_closest_player(r, ctx);
                    r.ai[3] = if num1211 != -1 {
                        if player(ctx, num1211).center().0 > r.center().0 {
                            -1.0
                        } else {
                            1.0
                        }
                    } else {
                        1.0
                    };
                    r.net_update = 1;
                }
            } else if r.ai[0] == 2.0 {
                r.no_tile_collide = 1;
                r.ai[1] += 1.0;
                r.velocity_y = (r.velocity_y - 0.1).max(-10.0);
                r.velocity_x = (r.velocity_x + r.ai[3] * 0.05).min(4.0);
                if (r.position_y < -(r.height as f32) || r.ai[1] >= 180.0) && input.net_mode != 1 {
                    return yld(state, PH_INVADED, svc(S_INVASION, &[], &[]));
                }
            }
            goto(state, PH_LIGHT)
        }
        PH_LIGHT => {
            let red = (state.record.ai[0] == 2.0) as i32;
            yld(state, PH_DONE, pres(P_LIGHT, &[red], &[]))
        }
        PH_INVADED => {
            state.record.active = 0;
            state.record.net_update = 1;
            goto(state, PH_LIGHT)
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn patrols_and_spots_a_player_below() {
        let _g = grid(300, 100, |_, y| y >= 90);
        let (ps, ns) = world(1510.0, 1000.0);
        let r = npc(80, 399, 1500.0, 800.0, 20, 20);
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(80, r, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_PRESENTATION, P_LIGHT)]);
        assert_eq!({ r2.ai }[0], 1.0);
        assert_eq!({ r2.velocity_x }, 3.0);
    }
}
