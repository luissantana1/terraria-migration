//! NPC AI style 111, `NPC.AI_111_DD2LightningBug` (pristine NPC.cs 67045): the Old One's Army lightning bug (type 578
//! gets the tier-3 settings, dust and spawn fade-in).
//!
//! Phases:
//!   0  service 11100 (`NPCUtils.TargetClosestOldOnesInvasion`) -> 1.
//!   1  type 578: `position += netOffset`, `Next(15)` -> presentation 11100 -> 2.
//!   2  `Next(80)` -> presentation 11101 -> 3.
//!   3  `position -= netOffset`; the spawn fade-in: localAI[1] == 30 presentation 11102 (sound) -> 4.
//!   4  the fade-in dust (presentation 11103, every draw in C#) -> 5.
//!   5  separation, aim, the shot (draws native, SPAWN_PROJECTILE) -> 6.
//!   6  the climb check; done.
//!
//! Ids:
//!   presentation 11100  the 578 body dust 272 (`Dust.NewDustDirect`, draws in C#).
//!   presentation 11101  the 578 spark pair (draws in C#).
//!   presentation 11102  `SoundEngine.PlayTrackedSound(SoundID.DD2_EtherianPortalSpawnEnemy, Center)`.
//!   presentation 11103  the fade-in dust loop: i1 = count, i2 = maxValue, f0 = size factor (draws in C#).
//!   service 11100       `NPCUtils.TargetClosestOldOnesInvasion(this)` (record repacked).
//! Scratch: scratch_f[0..2] = `center` (the shot origin), extra[0] = flag3/flag2 (type 578).

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_BODY_DUST: i32 = npc_family_id(111, 0);
pub const P_SPARKS: i32 = npc_family_id(111, 1);
pub const P_SPAWN_SOUND: i32 = npc_family_id(111, 2);
pub const P_FADE_DUST: i32 = npc_family_id(111, 3);
pub const S_TARGET: i32 = npc_family_id(111, 0);

struct Params {
    num: f32,
    num2: f32,
    num3: f32,
    num4: f32,
    num5: f32,
    num6: i32,
    num7: i32,
    num8: f32,
    num9: i32,
    num10: i32,
    num11: f32,
    num12: f32,
    flag2: bool,
    flag3: bool,
    num13: f32,
}

fn params(ty: i32) -> Params {
    let mut p = Params { num: 7.0, num2: 60.0, num3: 60.0, num4: 1.0, num5: 0.96, num6: 30, num7: 20, num8: 200.0, num9: 40, num10: 438, num11: 10.0, num12: 100.0, flag2: false, flag3: false, num13: 0.05 };
    if ty == 578 {
        p.num = 4.0;
        p.num2 = 20.0;
        p.num3 = 20.0;
        p.flag3 = true;
        p.flag2 = true;
        p.num13 = 0.1;
        p.num10 = 682;
        p.num9 = 50;
        p.num11 = 10.0;
        p.num12 = 50.0;
        p.num6 = 5;
        p.num7 = 30;
    }
    p
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| {
        let input = state.input;
        let p = params(state.record.npc_type);
        match state.phase {
            0 => {
                let (cx, cy) = state.record.center();
                state.scratch_f[0] = cx;
                state.scratch_f[1] = cy;
                yield_to(state, 1, svc(S_TARGET))
            }
            1 => {
                let r = &mut state.record;
                if r.npc_type != 578 {
                    return go(state, 5);
                }
                state.scratch_f[0] += (-r.sprite_direction * 20) as f32;
                state.scratch_f[1] += 10.0;
                add_net_offset(r);
                if d_max(rng, 15)? == 0 {
                    return yield_to(state, 2, pres(P_BODY_DUST));
                }
                go(state, 2)
            }
            2 => {
                if d_max(rng, 80)? == 0 {
                    return yield_to(state, 3, pres(P_SPARKS));
                }
                go(state, 3)
            }
            3 => {
                let r = &mut state.record;
                sub_net_offset(r);
                if p.flag3 {
                    if r.local_ai[1] == 0.0 {
                        r.alpha = 255;
                    }
                    if r.local_ai[1] == 30.0 {
                        return yield_to(state, 4, pres(P_SPAWN_SOUND));
                    }
                }
                go(state, 4)
            }
            4 => {
                let r = &mut state.record;
                if p.flag3 && r.local_ai[1] < 60.0 {
                    r.local_ai[1] += 1.0;
                    r.alpha -= 5;
                    if r.alpha < 0 {
                        r.alpha = 0;
                    }
                    let num15 = r.local_ai[1] as i32 / 10;
                    let mut num16 = len(r.width as f32, r.height as f32) / 2.0;
                    num16 /= 20.0;
                    let max_value = if r.npc_type == 576 || r.npc_type == 577 { 1 } else { 5 };
                    if num15 > 0 {
                        return yield_to(state, 5, pres(P_FADE_DUST).i(1, num15).i(2, max_value).f(0, num16));
                    }
                }
                go(state, 5)
            }
            5 => {
                let (vx3, vy3) = (state.scratch_f[0], state.scratch_f[1]);
                let td = target_data(&state.record, ctx)?;
                let r = &mut state.record;
                if p.flag2 {
                    for (j, n) in ctx.npcs.iter().enumerate() {
                        if j as i32 != r.who_am_i && n.active != 0 && n.npc_type == r.npc_type && (r.position_x - n.position_x).abs() + (r.position_y - n.position_y).abs() < r.width as f32 {
                            if r.position_x < n.position_x {
                                r.velocity_x -= p.num13;
                            } else {
                                r.velocity_x += p.num13;
                            }
                            if r.position_y < n.position_y {
                                r.velocity_y -= p.num13;
                            } else {
                                r.velocity_y += p.num13;
                            }
                        }
                    }
                }
                r.rotation = r.velocity_x.abs() * r.direction as f32 * 0.1;
                r.sprite_direction = r.direction;
                let (tcx, tcy) = td.center();
                let (v4x, v4y) = (tcx - vx3, tcy - vy3);
                let (nx, ny) = safe_normalize(v4x, v4y, 0.0, 1.0);
                let (mut v5x, mut v5y) = (nx * p.num, ny * p.num);
                let (cx, cy) = r.center();
                let flag4 = can_hit_points(cx, cy, 1, 1, tcx, tcy, 1, 1)?;
                if r.local_ai[0] < 0.0 {
                    r.local_ai[0] += 1.0;
                }
                // `flag` is always true in pristine, so the despawn branch never runs.
                if len(v4x, v4y) > p.num8 || !flag4 {
                    r.velocity_x = fna_div(r.velocity_x * (p.num3 - 1.0) + v5x, p.num3);
                    r.velocity_y = fna_div(r.velocity_y * (p.num3 - 1.0) + v5y, p.num3);
                } else if v4y < p.num12 {
                    r.velocity_y -= 0.03;
                } else if r.local_ai[0] >= 0.0 {
                    r.velocity_x *= p.num5;
                    r.velocity_y *= p.num5;
                    if len(r.velocity_x, r.velocity_y) < p.num4 && input.net_mode != 1 {
                        r.local_ai[0] += 1.0;
                        if r.local_ai[0] >= p.num6 as f32 {
                            r.local_ai[0] = -p.num7 as f32;
                            let d = if v5x > 0.0 { 1 } else { -1 };
                            r.sprite_direction = d;
                            r.direction = d;
                            let (rx, ry) = d_vector2(rng, -25.0, 25.0);
                            v5x = v4x + rx;
                            v5y = v4y + ry;
                            v5x *= 1.0 + d_range(rng, -20, 21)? as f32 * 0.005;
                            v5y *= 1.0 + d_range(rng, -20, 21)? as f32 * 0.005;
                            let (nx, ny) = safe_normalize(v5x, v5y, 0.0, 1.0);
                            v5x = nx * p.num11;
                            v5y = ny * p.num11;
                            v5x *= 1.0 + d_range(rng, -20, 21)? as f32 * (1.0 / 160.0);
                            v5y *= 1.0 + d_range(rng, -20, 21)? as f32 * (1.0 / 160.0);
                            let _ = p.num2;
                            return yield_to(state, 6, proj(vx3, vy3, v5x, v5y, p.num10, p.num9, 0.0, input.my_player));
                        }
                    }
                }
                go(state, 6)
            }
            6 => {
                let td = target_data(&state.record, ctx)?;
                let r = &mut state.record;
                let (cx, cy) = r.center();
                let mut flag5 = td.center().1 < cy;
                if !flag5 {
                    let (x, y) = ((cx / 16.0) as i32, (cy / 16.0) as i32);
                    if in_world(&input, x, y, 2) {
                        let t = tile(x, y)?;
                        if t.active && crate::tile_grid::projectile_worldgen_solid_tile(x, y)? {
                            flag5 = true;
                        }
                    }
                }
                if flag5 {
                    r.velocity_y -= 0.2;
                    if r.velocity_y < -10.0 {
                        r.velocity_y = -10.0;
                    }
                }
                finish(state)
            }
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn spawn_fade_runs_the_presentation_chain_and_climbs() {
        let t = world();
        let mut r = npc(111, 578);
        r.local_ai[1] = 30.0;
        r.alpha = 100;
        r.target = 0;
        let (out, cs) = with_grid(|| run(advance, r, grid_input(), &t, 4, ok));
        let got = ids(&cs);
        assert_eq!(got[0], (NPC_CMD_SERVICE, S_TARGET));
        assert!(got.contains(&(NPC_CMD_PRESENTATION, P_SPAWN_SOUND)));
        assert!(got.contains(&(NPC_CMD_PRESENTATION, P_FADE_DUST)));
        assert_eq!({ out.local_ai }[1], 31.0);
        assert_eq!({ out.alpha }, 95);
        // The target (player 0 at y 900) is above the bug: it climbs.
        assert!({ out.velocity_y } < 0.0);
    }
}
