//! NPC AI style 58 (pristine NPC.cs 33357, the inline `aiStyle == 58` block): the Pumpking (type 327): hovering,
//! dashing and the projectile spread (326..328).
//!
//! Phases:
//!   0  frame counters; type 327 lights itself (presentation 5800) -> 1.
//!   1  the attack timer: `Main.rand.Next(3)` re-roll or the scythe (all draws native, SPAWN_PROJECTILE) -> 2.
//!   2  first tick on a non-client: TargetClosest, then service 5800 (spawn the two hands) -> 3.
//!   3  retarget, despawn and the movement modes natively; done.
//!
//! Ids:
//!   presentation 5800  `Lighting.AddLight(Center, 0.4f, 0.4f, 0.2f)`.
//!   service 5800       the two `NewNPC(..., 328, whoAmI)` hands with their ai/target writes (pristine order).

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(58, 0);
pub const S_SPAWN_HANDS: i32 = npc_family_id(58, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| {
        let input = state.input;
        match state.phase {
            0 => {
                let r = &mut state.record;
                r.local_ai[0] += 1.0;
                if r.local_ai[0] > 6.0 {
                    r.local_ai[0] = 0.0;
                    r.local_ai[1] += 1.0;
                    if r.local_ai[1] > 4.0 {
                        r.local_ai[1] = 0.0;
                    }
                }
                if r.npc_type == 327 {
                    return yield_to(state, 1, pres(P_LIGHT));
                }
                go(state, 1)
            }
            1 => {
                let r = &mut state.record;
                if input.net_mode != 1 {
                    r.local_ai[2] += 1.0;
                    if r.local_ai[2] > 300.0 {
                        r.local_ai[2] = 0.0;
                        r.ai[3] = d_max(rng, 3)? as f32;
                        r.net_update = 1;
                    } else if r.ai[3] == 0.0 && r.local_ai[2] % 30.0 == 0.0 && r.local_ai[2] > 30.0 {
                        let num925 = 5;
                        let (cx, cy) = r.center();
                        let (vx, vy) = (cx, cy + 30.0);
                        if !crate::tile_grid::projectile_worldgen_solid_tile(vx as i32 / 16, vy as i32 / 16)? {
                            let p = player_at(ctx, r.target)?;
                            let (pcx, _) = p.center();
                            let mut num926 = pcx - vx;
                            let mut num927 = p.position_y - vy;
                            num926 += d_range(rng, -50, 51)? as f32;
                            num927 += d_range(rng, 50, 201)? as f32;
                            num927 *= 0.2;
                            let mut num928 = len(num926, num927);
                            num928 = num925 as f32 / num928;
                            num926 *= num928;
                            num927 *= num928;
                            num926 *= 1.0 + d_range(rng, -30, 31)? as f32 * 0.01;
                            num927 *= 1.0 + d_range(rng, -30, 31)? as f32 * 0.01;
                            let ty = d_range(rng, 326, 329)?;
                            return yield_to(state, 2, proj(vx, vy, num926, num927, ty, 40, 0.0, input.my_player));
                        }
                    }
                }
                go(state, 2)
            }
            2 => {
                let r = &mut state.record;
                if r.ai[0] == 0.0 && input.net_mode != 1 {
                    target_closest(r, ctx, true)?;
                    r.ai[0] = 1.0;
                    r.net_update = 1;
                    return yield_to(state, 3, svc(S_SPAWN_HANDS));
                }
                go(state, 3)
            }
            3 => {
                movement(&mut state.record, &input, ctx)?;
                finish(state)
            }
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

fn far(r: &NpcRecord, p: &NpcPlayer) -> bool {
    p.dead != 0 || (r.position_x - p.position_x).abs() > 2000.0 || (r.position_y - p.position_y).abs() > 2000.0
}

fn movement(r: &mut NpcRecord, input: &NpcAiInput, ctx: &NpcContext) -> Result<(), i32> {
    if far(r, &player_at(ctx, r.target)?) {
        target_closest(r, ctx, true)?;
        if far(r, &player_at(ctx, r.target)?) {
            if r.ai[1] != 2.0 {
                r.net_update = 1;
            }
            r.ai[1] = 2.0;
        }
    }
    if input.day_time != 0 {
        r.velocity_y += 0.3;
        r.velocity_x *= 0.9;
    } else if r.ai[1] == 0.0 {
        r.ai[2] += 1.0;
        if r.ai[2] >= 300.0 {
            if r.ai[3] != 1.0 {
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.net_update = 1;
            } else {
                r.ai[1] = 1.0;
                r.ai[2] = 0.0;
                target_closest(r, ctx, true)?;
                r.net_update = 1;
            }
        }
        let p = player_at(ctx, r.target)?;
        let (cx, cy) = r.center();
        let (pcx, pcy) = p.center();
        let num930 = pcx - cx;
        let num931 = pcy - 200.0 - cy;
        let mut num932 = len(num930, num931);
        let mut num933 = 6;
        if r.ai[3] == 1.0 {
            if num932 > 900.0 {
                num933 = 12;
            } else if num932 > 600.0 {
                num933 = 10;
            } else if num932 > 300.0 {
                num933 = 8;
            }
        }
        if num932 > 50.0 {
            num932 = num933 as f32 / num932;
            r.velocity_x = (r.velocity_x * 14.0 + num930 * num932) / 15.0;
            r.velocity_y = (r.velocity_y * 14.0 + num931 * num932) / 15.0;
        }
    } else if r.ai[1] == 1.0 {
        r.ai[2] += 1.0;
        if r.ai[2] >= 600.0 || r.ai[3] != 1.0 {
            r.ai[1] = 0.0;
            r.ai[2] = 0.0;
            r.net_update = 1;
        }
        let p = player_at(ctx, r.target)?;
        let (cx, cy) = r.center();
        let (pcx, pcy) = p.center();
        let num934 = pcx - cx;
        let num935 = pcy - cy;
        let mut num936 = len(num934, num935);
        num936 = 16.0 / num936;
        r.velocity_x = (r.velocity_x * 49.0 + num934 * num936) / 50.0;
        r.velocity_y = (r.velocity_y * 49.0 + num935 * num936) / 50.0;
    } else if r.ai[1] == 2.0 {
        r.velocity_y += 0.1;
        if r.velocity_y < 0.0 {
            r.velocity_y *= 0.95;
        }
        r.velocity_x *= 0.95;
        encourage_despawn(r, 500);
    }
    r.rotation = r.velocity_x * -0.02;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn first_tick_spawns_hands_then_hovers() {
        let t = world();
        let r = npc(58, 327);
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 3, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_LIGHT), (NPC_CMD_SERVICE, S_SPAWN_HANDS)]);
        assert_eq!({ out.ai }[0], 1.0);
        assert_eq!({ out.target }, 0);
        assert!({ out.velocity_x } > 0.0, "drifts toward the player");
        let mut r = out;
        r.local_ai[2] = 300.0;
        let (out, _) = run(advance, r, NpcAiInput::default(), &t, 3, ok);
        assert_eq!({ out.local_ai }[2], 0.0);
        assert!(({ out.ai }[3]) < 3.0);
    }
}
