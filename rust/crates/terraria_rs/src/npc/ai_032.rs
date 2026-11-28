//! NPC AI style 32, Skeletron Prime's head (pristine `NPC.AI()` inline block, NPC.cs 27818), as a phase machine.
//!
//! Native: targeting and all movement. Host: the mech-queen bookkeeping (`NPC.mechQueen`, `IsMechQueenUp`,
//! `npcsFoundForCheckActive[135]`), spawning the four arms, the roar, and the mech-queen despawn hand-off.
//!
//! Locals that survive a yield: extra[0] = IsMechQueenUp, extra[1] = npcsFoundForCheckActive[135], extra[2] = the
//! `player9` index.

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Service ids (style 32 block).
pub const S_MECH: i32 = npc_family_id(32, 0); // i1 = 1: NPC.mechQueen = whoAmI; bool = IsMechQueenUp, int = found[135]
pub const S_SPAWN_ARMS: i32 = npc_family_id(32, 1); // the four NewNPC arms (128..131) with their ai / target / netUpdate
pub const S_MECH_DESPAWN: i32 = npc_family_id(32, 2); // ai[1] == 3 with the mech queen: despawn the twins, transform 134

const PH_SPAWN: u16 = 1;
const PH_TARGET: u16 = 2;
const PH_BRANCH: u16 = 3;
const PH_SPIN: u16 = 4;
const PH_DESPAWN: u16 = 5;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn far(r: &NpcRecord, p: &NpcPlayer) -> bool {
    p.dead != 0 || (r.position_x - p.position_x).abs() > 6000.0 || (r.position_y - p.position_y).abs() > 6000.0
}

fn rot_mech(r: &mut NpcRecord, mech: bool, spin: bool) {
    if mech {
        r.rotation = angle_lerp(r.rotation, r.velocity_x / 15.0 * 0.5, 0.75);
    } else if spin {
        r.rotation += r.direction as f32 * 0.3;
    } else {
        r.rotation = r.velocity_x / 15.0;
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            r.damage = r.def_damage;
            r.defense = r.def_defense;
            let set = (r.ai[3] != 0.0) as i32;
            yld(state, PH_SPAWN, svc(S_MECH, &[set], &[]))
        }
        PH_SPAWN => {
            let h = answer(host)?;
            state.extra[0] = h.bool_value as i32;
            state.extra[1] = h.int_value;
            let r = &mut state.record;
            r.reflects_projectiles = 0;
            if r.ai[0] == 0.0 && input.net_mode != 1 {
                target_closest(r, ctx, true)?;
                r.ai[0] = 1.0;
                return yld(state, PH_TARGET, svc(S_SPAWN_ARMS, &[], &[]));
            }
            goto(state, PH_TARGET)
        }
        PH_TARGET => {
            let r = &mut state.record;
            if far(r, &player(ctx, r.target)) {
                target_closest(r, ctx, true)?;
                if far(r, &player(ctx, r.target)) {
                    r.ai[1] = 3.0;
                }
            }
            state.extra[2] = r.target;
            let r = &mut state.record;
            if is_it_day(&input) && r.ai[1] != 3.0 && r.ai[1] != 2.0 {
                r.ai[1] = 2.0;
                let c = sound(15, r.position_x as i32, r.position_y as i32, 0);
                return yld(state, PH_BRANCH, c);
            }
            goto(state, PH_BRANCH)
        }
        PH_BRANCH => {
            let mech = state.extra[0] != 0;
            let p = player(ctx, state.extra[2]);
            let r = &mut state.record;
            if r.ai[1] == 0.0 {
                r.ai[2] += 1.0;
                if r.ai[2] >= 600.0 {
                    r.ai[2] = 0.0;
                    r.ai[1] = 1.0;
                    target_closest(r, ctx, true)?;
                    r.net_update = 1;
                }
                rot_mech(r, mech, false);
                let (mut n509, mut n510, mut n511, mut n512) = (0.1f32, 2.0f32, 0.1f32, 8.0f32);
                let (mut n513, mut n514) = (200, 500);
                let mut n515 = 0.0f32;
                let n516 = if !(p.center().0 < r.center().0) { 1 } else { -1 };
                if mech {
                    n515 = -450.0 * n516 as f32;
                    n513 = 300;
                    n514 = 350;
                }
                if input.expert_mode != 0 {
                    n509 = 0.03;
                    n510 = 4.0;
                    n511 = 0.07;
                    n512 = 9.5;
                }
                if r.position_y > p.position_y - n513 as f32 {
                    if r.velocity_y > 0.0 {
                        r.velocity_y *= 0.98;
                    }
                    r.velocity_y -= n509;
                    if r.velocity_y > n510 {
                        r.velocity_y = n510;
                    }
                } else if r.position_y < p.position_y - n514 as f32 {
                    if r.velocity_y < 0.0 {
                        r.velocity_y *= 0.98;
                    }
                    r.velocity_y += n509;
                    if r.velocity_y < -n510 {
                        r.velocity_y = -n510;
                    }
                }
                let pcx = p.center().0;
                if r.center().0 > pcx + 100.0 + n515 {
                    if r.velocity_x > 0.0 {
                        r.velocity_x *= 0.98;
                    }
                    r.velocity_x -= n511;
                    if r.velocity_x > n512 {
                        r.velocity_x = n512;
                    }
                }
                if r.center().0 < pcx - 100.0 + n515 {
                    if r.velocity_x < 0.0 {
                        r.velocity_x *= 0.98;
                    }
                    r.velocity_x += n511;
                    if r.velocity_x < -n512 {
                        r.velocity_x = -n512;
                    }
                }
                done(state)
            } else if r.ai[1] == 1.0 {
                r.defense *= 2;
                r.damage *= 2;
                r.ai[2] += 1.0;
                if r.ai[2] == 2.0 {
                    let c = sound(15, r.position_x as i32, r.position_y as i32, 0);
                    return yld(state, PH_SPIN, c);
                }
                goto(state, PH_SPIN)
            } else if r.ai[1] == 2.0 {
                r.damage = 9999;
                r.defense = 9999;
                rot_mech(r, mech, true);
                let (cx, cy) = r.center();
                let (pcx, pcy) = p.center();
                let n523 = pcx - cx;
                let n524 = pcy - cy;
                let mut n525 = len(n523, n524);
                if n525 <= 0.0 {
                    n525 = 1.0;
                }
                let mut n526 = 10.0f32;
                n526 += n525 / 100.0;
                if n526 < 8.0 {
                    n526 = 8.0;
                }
                if n526 > 32.0 {
                    n526 = 32.0;
                }
                n525 = n526 / n525;
                r.velocity_x = n523 * n525;
                r.velocity_y = n524 * n525;
                done(state)
            } else if r.ai[1] == 3.0 {
                if mech {
                    return yld(state, PH_DESPAWN, svc(S_MECH_DESPAWN, &[], &[]));
                }
                encourage_despawn(r, 500);
                r.velocity_y += 0.1;
                if r.velocity_y < 0.0 {
                    r.velocity_y *= 0.95;
                }
                r.velocity_x *= 0.95;
                done(state)
            } else {
                done(state)
            }
        }
        PH_SPIN => {
            let mech = state.extra[0] != 0;
            let found135 = state.extra[1] != 0;
            let r = &mut state.record;
            if r.ai[2] >= 400.0 {
                r.ai[2] = 0.0;
                r.ai[1] = 0.0;
            }
            rot_mech(r, mech, true);
            let p = player(ctx, state.extra[2]);
            let (cx, cy) = r.center();
            let (pcx, pcy) = p.center();
            let n517 = pcx - cx;
            let n518 = pcy - cy;
            let mut n519 = len(n517, n518);
            if n519 <= 0.0 {
                n519 = 1.0;
            }
            let mut n520 = 2.0f32;
            if input.expert_mode != 0 {
                n520 = 6.0;
                if n519 > 150.0 {
                    n520 *= 1.05;
                }
                for limit in [200.0f32, 250.0, 300.0, 350.0, 400.0, 450.0, 500.0, 550.0, 600.0] {
                    if n519 > limit {
                        n520 *= 1.1;
                    }
                }
            }
            if mech {
                n520 *= if found135 { 0.6 } else { 0.75 };
            }
            n519 = n520 / n519;
            r.velocity_x = n517 * n519;
            r.velocity_y = n518 * n519;
            if mech {
                let mut n522 = dist(r.center(), p.center());
                if n522 < 0.1 {
                    n522 = 0.0;
                }
                if n522 < n520 {
                    let (nx, ny) = safe_normalize(r.velocity_x, r.velocity_y, 0.0, 0.0);
                    r.velocity_x = nx * n522;
                    r.velocity_y = ny * n522;
                }
            }
            done(state)
        }
        PH_DESPAWN => {
            let r = &mut state.record;
            r.velocity_y += 0.1;
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.95;
            }
            r.velocity_x *= 0.95;
            if r.velocity_y > 13.0 {
                r.velocity_y = 13.0;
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
    fn first_tick_spawns_arms_then_hovers() {
        let (ps, ns) = world(1000.0, 1000.0);
        let r = npc(32, 127, 1000.0, 1000.0, 80, 102);
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let (r2, cs) = run(32, r, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_MECH), (NPC_CMD_SERVICE, S_SPAWN_ARMS)]);
        assert_eq!({ r2.ai }[0], 1.0);
        assert!({ r2.velocity_y } < 0.0);
    }

    #[test]
    fn day_turns_it_deadly() {
        let (ps, ns) = world(1300.0, 1000.0);
        let mut r = npc(32, 127, 1000.0, 1000.0, 80, 102);
        r.ai[0] = 1.0;
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, day_time: 1, ..NpcAiInput::default() };
        let (r2, cs) = run(32, r, input, &ps, &ns, 1, ok);
        assert_eq!(cs.len(), 2);
        assert_eq!({ r2.damage }, 9999);
        assert!({ r2.velocity_x } >= 8.0);
    }
}
