//! NPC AI style 65, `NPC.AI_065_Butterflies` (pristine NPC.cs 45415), as a phase machine over the shared pump.
//!
//! Native: the variant roll, the wander targets and their draws, the ground / ceiling column scans, the drift and the
//! Hell / Prismatic Lacewing fade logic. Host (NpcStyle65.cs): presentation 6500..=6503 (lights and dust), services
//! 6500 (`Main.player[target].ZoneHallow`) and 6501 (the flee-from-hostiles loop, which needs every NPC's damage and
//! hitbox and writes the velocity).
//!
//! Locals that survive a yield: scratch_f[0] / scratch_f[1] the wander velocity (`num`, `num2`), extra[0] `num4`
//! (the 661 fade cap).

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_661_LIGHT: i32 = npc_family_id(65, 0); // type 661 rainbow AddLight(Center)
pub const P_661_DUST: i32 = npc_family_id(65, 1); // type 661 fade dust 267 + clone (draws in C#)
pub const P_LIGHT: i32 = npc_family_id(65, 2); // Lighting.AddLight(i1, i2, f0, f1, f2)
pub const P_653_DUST: i32 = npc_family_id(65, 3); // type 653 dust 6, velocity * 0

pub const S_ZONE_HALLOW: i32 = npc_family_id(65, 0); // bool = Main.player[target].ZoneHallow
pub const S_FLEE: i32 = npc_family_id(65, 1); // the hostile-NPC avoidance loop (writes velocity)

const PH_START: u16 = 0;
const PH_661: u16 = 1;
const PH_661_FADE: u16 = 2;
const PH_661_DUST: u16 = 3;
const PH_SIM: u16 = 4;
const PH_TAIL: u16 = 5;
const PH_653_DUST: u16 = 6;
const PH_653_END: u16 = 7;
const PH_END: u16 = 8;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let net_client = input.net_mode == 1;
    let ty = state.record.npc_type;
    match state.phase {
        PH_START => {
            state.scratch_f[0] = state.record.ai[0];
            state.scratch_f[1] = state.record.ai[1];
            if ty == 661 {
                return yield_cmd(state, PH_661, presentation(P_661_LIGHT, &[], &[]));
            }
            state.phase = PH_SIM;
        }
        PH_661 => {
            host.take();
            let r = &state.record;
            state.extra[0] = 50;
            state.extra[1] = 0;
            let t = target_data(r, ctx);
            let (cx, cy) = r.center();
            if t.map_or(true, |t| {
                let (tx, ty) = t.center();
                dist(tx, ty, cx, cy) >= 300.0
            }) {
                state.extra[1] = 1;
            }
            if input.remix_world == 0 && t.is_some_and(|t| t.is_player) {
                return yield_cmd(state, PH_661_FADE, service(S_ZONE_HALLOW, &[], &[]));
            }
            state.phase = PH_661_FADE;
        }
        PH_661_FADE => {
            if let Some(h) = host.take() {
                if h.bool_value == 0 {
                    state.extra[0] = 60;
                    state.extra[1] = 1;
                }
            }
            let num3 = 60;
            let num4 = state.extra[0];
            let flag = state.extra[1] != 0;
            let r = &mut state.record;
            r.ai[2] = clampf(r.ai[2] + if flag { 1.0 } else { -1.0 }, 0.0, num4 as f32);
            if r.ai[2] >= num3 as f32 {
                r.active = 0;
                if !net_client {
                    let me = r.who_am_i;
                    return yield_cmd(state, PH_END, net_send(23, me));
                }
                return finish(state);
            }
            let o = get_lerp_value(num3 as f32, num4 as f32 / 2.0, r.ai[2], true);
            set_opacity(r, o);
            if r.ai[2] > 0.0 && next_max(rng, 5)? == 0 {
                return yield_cmd(state, PH_661_DUST, presentation(P_661_DUST, &[], &[]));
            }
            state.phase = PH_661_DUST;
        }
        PH_661_DUST => {
            host.take();
            let num4 = state.extra[0];
            let r = &mut state.record;
            r.dont_take_damage = (r.ai[2] >= (num4 / 2) as f32) as u8;
            state.phase = PH_SIM;
        }
        PH_SIM => {
            host.take();
            let mut num = state.scratch_f[0];
            let mut num2 = state.scratch_f[1];
            {
                let r = &mut state.record;
                if !net_client {
                    if r.ai[2] == 0.0 && ty != 661 {
                        let mut num16 = next_max(rng, 100)?;
                        num16 = if num16 != 0 {
                            if num16 < 3 {
                                1
                            } else if num16 < 9 {
                                2
                            } else if num16 < 19 {
                                7
                            } else if num16 < 34 {
                                3
                            } else if num16 < 53 {
                                6
                            } else if num16 >= 75 {
                                0
                            } else {
                                4
                            }
                        } else {
                            5
                        };
                        r.ai[2] = (1 + num16) as f32;
                    }
                    if r.ai[3] == 0.0 {
                        r.ai[3] = next_range(rng, 75, 111)? as f32 * 0.01;
                    }
                    r.local_ai[0] -= 1.0;
                    if r.local_ai[0] <= 0.0 {
                        r.local_ai[0] = next_range(rng, 90, 240)? as f32;
                        target_closest(r, ctx, true)?;
                        let p = player(ctx, r.target)?;
                        let num17 = (r.center().0 - p.center().0).abs();
                        if num17 > 700.0 && r.local_ai[3] == 0.0 {
                            let mut num18 = next_range(rng, 50, 151)? as f32 * 0.01;
                            if num17 > 1000.0 {
                                num18 = next_range(rng, 150, 201)? as f32 * 0.01;
                            } else if num17 > 850.0 {
                                num18 = next_range(rng, 100, 151)? as f32 * 0.01;
                            }
                            let num19 = r.direction * next_range(rng, 100, 251)?;
                            let mut num20 = next_range(rng, -50, 51)?;
                            if r.position_y > p.position_y - 100.0 {
                                num20 -= next_range(rng, 100, 251)?;
                            }
                            let num21 = num18 / ((num19 * num19 + num20 * num20) as f64).sqrt() as f32;
                            num = num19 as f32 * num21;
                            num2 = num20 as f32 * num21;
                        } else {
                            r.local_ai[3] = 1.0;
                            let num22 = next_range(rng, 26, 301)? as f32 * 0.01;
                            let num23 = next_range(rng, -100, 101)?;
                            let num24 = next_range(rng, -100, 101)?;
                            let num25 = num22 / ((num23 * num23 + num24 * num24) as f64).sqrt() as f32;
                            num = num23 as f32 * num25;
                            num2 = num24 as f32 * num25;
                        }
                        r.net_update = 1;
                    }
                }
                r.scale = r.ai[3];
                let num26 = 60.0f32;
                r.velocity_x = (r.velocity_x * (num26 - 1.0) + num) / num26;
                r.velocity_y = (r.velocity_y * (num26 - 1.0) + num2) / num26;
                if r.velocity_y > 0.0 {
                    let (cx, cy) = r.center();
                    let num28 = cx as i32 / 16;
                    let num29 = cy as i32 / 16;
                    for j in num29..num29 + 3 {
                        if solid_or_liquid(&input, num28, j)? {
                            num2 *= -1.0;
                            if r.velocity_y > 0.0 {
                                r.velocity_y *= 0.9;
                            }
                        }
                    }
                }
                if r.velocity_y < 0.0 {
                    let (cx, cy) = r.center();
                    let num31 = cx as i32 / 16;
                    let num32 = cy as i32 / 16;
                    let mut flag2 = false;
                    for k in num32..num32 + 30 {
                        if cell(&input, num31, k)?.is_some_and(|c| c.nactive && c.solid) {
                            flag2 = true;
                        }
                    }
                    if !flag2 {
                        num2 *= -1.0;
                        if r.velocity_y < 0.0 {
                            r.velocity_y *= 0.9;
                        }
                    }
                }
            }
            state.scratch_f[0] = num;
            state.scratch_f[1] = num2;
            let r = &mut state.record;
            if r.local_ai[1] > 0.0 {
                r.local_ai[1] -= 1.0;
                state.phase = PH_TAIL;
            } else {
                r.local_ai[1] = if ty == 661 { 10.0 } else { 15.0 };
                return yield_cmd(state, PH_TAIL, service(S_FLEE, &[], &[]));
            }
        }
        PH_TAIL => {
            host.take();
            let mut num = state.scratch_f[0];
            let num2 = state.scratch_f[1];
            let r = &mut state.record;
            if r.collide_x != 0 {
                num = if !(r.velocity_x < 0.0) { -num.abs() } else { num.abs() };
                r.velocity_x *= -0.2;
            }
            if r.velocity_x < 0.0 {
                r.direction = -1;
            }
            if r.velocity_x > 0.0 {
                r.direction = 1;
            }
            r.ai[0] = num;
            r.ai[1] = num2;
            if ty == 356 {
                r.catch_item = (1994.0 + r.ai[2] - 1.0) as i16;
            }
            if ty == 653 {
                r.position_x += r.net_offset_x;
                r.position_y += r.net_offset_y;
                let (cx, cy) = r.center();
                return yield_cmd(state, PH_653_DUST, presentation(P_LIGHT, &[cx as i32 / 16, cy as i32 / 16], &[0.6, 0.3, 0.1]));
            }
            return finish(state);
        }
        PH_653_DUST => {
            host.take();
            if next_max(rng, 60)? == 0 {
                return yield_cmd(state, PH_653_END, presentation(P_653_DUST, &[], &[]));
            }
            state.phase = PH_653_END;
        }
        PH_653_END => {
            host.take();
            let r = &mut state.record;
            r.position_x -= r.net_offset_x;
            r.position_y -= r.net_offset_y;
            return finish(state);
        }
        PH_END => {
            host.take();
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn rolls_a_variant_and_wanders() {
        let _g = grid(|_, y| y >= 40);
        let w = world(300.0, 500.0);
        let r = npc(356, 65, 280.0, 500.0, 10, 10);
        let (out, cmds) = run(65, r, &w, 7, quiet).unwrap();
        assert_eq!(kinds(&cmds), vec![(NPC_CMD_SERVICE, S_FLEE)]);
        assert!({ out.ai[2] } >= 1.0 && { out.ai[2] } <= 8.0);
        assert!({ out.ai[3] } >= 0.75 && { out.ai[3] } < 1.11);
        assert_eq!({ out.scale }, { out.ai[3] });
        assert_eq!({ out.catch_item }, (1994.0 + out.ai[2] - 1.0) as i16);
        assert!({ out.local_ai[0] } >= 90.0);
        assert_eq!({ out.local_ai[3] }, 1.0, "near the player: free wander");
    }

    #[test]
    fn lacewing_fades_outside_the_hallow() {
        let _g = grid(|_, _| false);
        let w = world(300.0, 500.0);
        let mut r = npc(661, 65, 280.0, 500.0, 10, 10);
        r.ai[2] = 59.0;
        r.ai[3] = 1.0;
        let (out, cmds) = run(65, r, &w, 7, quiet).unwrap();
        assert_eq!(kinds(&cmds), vec![(NPC_CMD_PRESENTATION, P_661_LIGHT), (NPC_CMD_SERVICE, S_ZONE_HALLOW), (NPC_CMD_NET_SEND, 23)]);
        assert_eq!({ out.active }, 0);
    }
}
