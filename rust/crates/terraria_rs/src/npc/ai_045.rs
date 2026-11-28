//! NPC AI style 45, Golem's body (`NPC.AI_045_Golem`, pristine NPC.cs 19551), as a phase machine.
//!
//! Native: targeting, the hop / jump / air-steer state machine, the noTileCollide release probe. Host: `NPC.golemBoss`
//! and the balance multiplier (`GetMyBalance`, zone checks), spawning the head and fists, the part census, the
//! for-the-worthy torch breaking, the vent dust and the landing effects.
//!
//! Locals that survive a yield: scratch_f[0] = balance (`num`), extra[0] = part bits (1 = head 246, 2 = fist 247,
//! 4 = fist 248).

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 45 block).
pub const P_VENT_DUST: i32 = npc_family_id(45, 0); // the two vent dust blocks, i1 = part bits (draws in C#)
pub const P_LAND: i32 = npc_family_id(45, 1); // SoundID.Item14 + the landing dust and gore loop (draws in C#)
// Service ids.
pub const S_START: i32 = npc_family_id(45, 0); // NPC.golemBoss = whoAmI; float = the balance multiplier `num`
pub const S_SPAWN_PARTS: i32 = npc_family_id(45, 1); // NewNPC 247, 248, 246 around the center
pub const S_PARTS: i32 = npc_family_id(45, 2); // int = part bits over Main.npc (246, 247, 248 active)
pub const S_TORCHES: i32 = npc_family_id(45, 3); // for-the-worthy: deactivate torches under the body (+ SendTileSquare)

const PH_SPAWN: u16 = 1;
const PH_TARGET: u16 = 2;
const PH_PARTS: u16 = 3;
const PH_DUST: u16 = 4;
const PH_MOVE: u16 = 5;
const PH_TAIL: u16 = 6;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => yld(state, PH_SPAWN, svc(S_START, &[], &[])),
        PH_SPAWN => {
            state.scratch_f[0] = answer(host)?.float_value;
            let r = &mut state.record;
            if r.local_ai[0] == 0.0 {
                r.local_ai[0] = 1.0;
                if input.net_mode != 1 {
                    return yld(state, PH_TARGET, svc(S_SPAWN_PARTS, &[], &[]));
                }
            }
            goto(state, PH_TARGET)
        }
        PH_TARGET => {
            let r = &mut state.record;
            if r.target >= 0 && player(ctx, r.target).dead != 0 {
                target_closest(r, ctx, true)?;
                if player(ctx, r.target).dead != 0 {
                    r.no_tile_collide = 1;
                }
            }
            if r.alpha > 0 {
                r.alpha -= 10;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
                r.ai[1] = 0.0;
            }
            r.dont_take_damage = 0;
            yld(state, PH_PARTS, svc(S_PARTS, &[], &[]))
        }
        PH_PARTS => {
            let bits = answer(host)?.int_value;
            state.extra[0] = bits;
            let r = &mut state.record;
            r.dont_take_damage = (bits & 1 != 0) as u8;
            if input.net_mode != 1 && input.get_good_world != 0 && r.velocity_y > 0.0 {
                return yld(state, PH_DUST, svc(S_TORCHES, &[], &[]));
            }
            goto(state, PH_DUST)
        }
        PH_DUST => {
            let bits = state.extra[0];
            if input.get_good_world == 0 && (bits & 2 == 0 || bits & 4 == 0) {
                return yld(state, PH_MOVE, pres(P_VENT_DUST, &[bits], &[]));
            }
            goto(state, PH_MOVE)
        }
        PH_MOVE => {
            let bits = state.extra[0];
            let (flag, flag2, flag3) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
            let num = state.scratch_f[0];
            let r = &mut state.record;
            let p = player(ctx, r.target);
            if r.no_tile_collide != 0 && p.dead == 0 {
                let (pcx, pcy) = p.center();
                if r.velocity_y > 0.0 && r.position_y + r.height as f32 > p.position_y {
                    r.no_tile_collide = 0;
                } else if can_hit_points(r.position_x, r.position_y, r.width, r.height, pcx, pcy, 1, 1)? && !crate::tile_grid::projectile_solid_tiles_box(r.position_x, r.position_y, r.width, r.height)? {
                    r.no_tile_collide = 0;
                }
            }
            if r.ai[0] == 0.0 {
                if r.velocity_y == 0.0 {
                    r.velocity_x *= 0.8;
                    let mut num4 = 1.0f32;
                    if r.ai[1] > 0.0 {
                        if !flag2 {
                            num4 += 2.0;
                        }
                        if !flag3 {
                            num4 += 2.0;
                        }
                        if !flag {
                            num4 += 2.0;
                        }
                        if r.life < r.life_max {
                            num4 += 1.0;
                        }
                        if r.life < r.life_max / 2 {
                            num4 += 4.0;
                        }
                        if r.life < r.life_max / 3 {
                            num4 += 8.0;
                        }
                        num4 *= num;
                        if input.get_good_world != 0 {
                            num4 += 100.0;
                        }
                    }
                    r.ai[1] += num4;
                    if r.ai[1] >= 300.0 {
                        r.ai[1] = -20.0;
                        r.frame_counter = 0.0;
                    } else if r.ai[1] == -1.0 {
                        r.no_tile_collide = 1;
                        target_closest(r, ctx, true)?;
                        r.velocity_x = (4 * r.direction) as f32;
                        if r.life < r.life_max {
                            r.velocity_y = -12.1 * (num + 9.0) / 10.0;
                            if (r.velocity_y as f64) < -19.1 {
                                r.velocity_y = -19.1;
                            }
                        } else {
                            r.velocity_y = -12.1;
                        }
                        r.ai[0] = 1.0;
                        r.ai[1] = 0.0;
                    }
                }
            } else if r.ai[0] == 1.0 {
                if r.velocity_y == 0.0 {
                    r.ai[0] = 0.0;
                    return yld(state, PH_TAIL, pres(P_LAND, &[], &[]));
                }
                target_closest(r, ctx, true)?;
                let p = player(ctx, r.target);
                if r.position_x < p.position_x && r.position_x + r.width as f32 > p.position_x + p.width as f32 {
                    r.velocity_x *= 0.9;
                    if r.position_y + (r.height as f32) < p.position_y {
                        r.velocity_y += 0.2 * (num + 1.0) / 2.0;
                    }
                } else {
                    if r.direction < 0 {
                        r.velocity_x -= 0.2;
                    } else if r.direction > 0 {
                        r.velocity_x += 0.2;
                    }
                    let mut num7 = 3.0f32;
                    if r.life < r.life_max {
                        num7 += 1.0;
                    }
                    if r.life < r.life_max / 2 {
                        num7 += 1.0;
                    }
                    if r.life < r.life_max / 4 {
                        num7 += 1.0;
                    }
                    num7 *= (num + 1.0) / 2.0;
                    if r.velocity_x < -num7 {
                        r.velocity_x = -num7;
                    }
                    if r.velocity_x > num7 {
                        r.velocity_x = num7;
                    }
                }
            }
            goto(state, PH_TAIL)
        }
        PH_TAIL => {
            let r = &mut state.record;
            if r.target <= 0 || r.target == 255 || player(ctx, r.target).dead != 0 {
                target_closest(r, ctx, true)?;
            }
            let num8 = 3000.0f32;
            let manhattan = |r: &NpcRecord, p: &NpcPlayer| (r.center().0 - p.center().0).abs() + (r.center().1 - p.center().1).abs();
            if manhattan(r, &player(ctx, r.target)) > num8 {
                target_closest(r, ctx, true)?;
                if manhattan(r, &player(ctx, r.target)) > num8 {
                    r.active = 0;
                }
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
    fn grounded_golem_charges_its_hop() {
        let (ps, ns) = world(1100.0, 1000.0);
        let mut r = npc(45, 245, 1000.0, 1000.0, 98, 92);
        r.local_ai[0] = 1.0;
        r.ai[1] = 10.0;
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let (r2, cs) = run(45, r, input, &ps, &ns, 1, |c, _| NpcHostResult { float_value: if c.ints[0] == S_START { 1.0 } else { 0.0 }, int_value: if c.ints[0] == S_PARTS { 7 } else { 0 }, ..NpcHostResult::default() });
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_START), (NPC_CMD_SERVICE, S_PARTS)]);
        assert_eq!({ r2.ai }[1], 11.0, "all parts alive and full life: +1");
        assert_eq!({ r2.dont_take_damage }, 1, "the head shields the body");
    }
}
