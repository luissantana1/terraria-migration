//! NPC AI style 47, Golem's fists (pristine `NPC.AI_047_GolemFist`, NPC.cs ~19275), as a phase machine over the shared
//! pump (npc.rs).
//!
//! Native: the whole simulation and the `Main.rand` draw outside host calls. Host: one start service for the facts the
//! inputs lack (`NPC.golemBoss`, `GetMyBalance()` with the getGoodWorld and zone adjustments, and a fresh peer row of
//! the golem), the despawn strike, the getGoodWorld torch snuffing, the punch sound and the dust. C# side:
//! csharp/common/PortDiag/NpcStyle47.cs.
//!
//! Locals across yields: scratch_f[0] `num` (the balance), scratch_f[1] `num2` (distance to the socket),
//! extra[0] `golemBoss`.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: the charge dust (ai[0] == 1, ai[1] <= 15; draws in C#).
pub const P_CHARGE_DUST: i32 = npc_family_id(47, 0);
/// Presentation: `SoundEngine.PlaySound(SoundID.Item14, position)`.
pub const P_SOUND: i32 = npc_family_id(47, 1);
/// Presentation: the punch trail dust (draws in C#).
pub const P_TRAIL_DUST: i32 = npc_family_id(47, 2);
/// Service: int = `NPC.golemBoss`, float = the balance `num`; also refreshes the golem's peer row.
pub const S_INIT: i32 = npc_family_id(47, 0);
/// Service: the getGoodWorld torch snuffing loop over the fist's tiles.
pub const S_TORCHES: i32 = npc_family_id(47, 1);

const PH_INIT: u16 = 1;
const PH_PUNCH_A: u16 = 2;
const PH_PUNCH_B: u16 = 3;
const PH_PUNCH_C: u16 = 4;
const PH_DONE: u16 = 5;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => yld(state, PH_INIT, svc(S_INIT, &[], &[])),
        PH_INIT => {
            let h = answer(host)?;
            let (golem, num) = (h.int_value, h.float_value);
            state.extra[0] = golem;
            state.scratch_f[0] = num;
            if golem < 0 {
                let me = state.record.who_am_i;
                return yld(state, PH_DONE, strike_no_interaction(me, 9999, 0.0, 0));
            }
            let r = &mut state.record;
            if r.alpha > 0 {
                r.alpha -= 10;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
                r.ai[1] = 0.0;
            }
            let g = peer(ctx, golem);
            let (gcx, gcy) = g.center();
            let mut vx = gcx + g.velocity_x + 0.0;
            let vy = gcy + g.velocity_y + -9.0 * r.scale;
            vx += (if r.npc_type == 247 { -84 } else { 78 }) as f32 * r.scale;
            let (cx, cy) = r.center();
            let (dx, dy) = (vx - cx, vy - cy);
            let num2 = len(dx, dy);
            state.scratch_f[1] = num2;
            let golem_hurt = g.life < g.life_max;
            let a0 = r.ai[0];
            if a0 == 0.0 {
                r.no_tile_collide = 1;
                let mut speed = 14.0f32;
                if r.life < r.life_max / 2 {
                    speed += 3.0;
                }
                if r.life < r.life_max / 4 {
                    speed += 3.0;
                }
                if golem_hurt {
                    speed += 8.0;
                }
                speed *= (num + 3.0) / 4.0;
                if speed > 32.0 {
                    speed = 32.0;
                }
                if num2 < 12.0 + speed {
                    r.rotation = 0.0;
                    r.velocity_x = dx;
                    r.velocity_y = dy;
                    let n5 = num;
                    r.ai[1] += n5;
                    if r.life < r.life_max / 2 {
                        r.ai[1] += n5;
                    }
                    if r.life < r.life_max / 4 {
                        r.ai[1] += n5;
                    }
                    if golem_hurt {
                        r.ai[1] += 10.0 * n5;
                    }
                    if r.ai[1] >= 60.0 {
                        target_closest(r, ctx, true)?;
                        let (pcx, _) = player(ctx, r.target).center();
                        let (cx, _) = r.center();
                        if (r.npc_type == 247 && cx + 100.0 > pcx) || (r.npc_type == 248 && cx - 100.0 < pcx) {
                            r.ai[1] = 0.0;
                            r.ai[0] = 1.0;
                        } else {
                            r.ai[1] = 0.0;
                        }
                    }
                } else {
                    let k = speed / num2;
                    r.velocity_x = dx * k;
                    r.velocity_y = dy * k;
                    r.rotation = ((0.0 - r.velocity_y) as f64).atan2((0.0 - r.velocity_x) as f64) as f32;
                    if r.npc_type == 247 {
                        r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32;
                    }
                }
                done(state)
            } else if a0 == 1.0 {
                r.ai[1] += 1.0;
                set_center(r, vx, vy);
                r.rotation = 0.0;
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                if r.ai[1] <= 15.0 {
                    return yld(state, PH_DONE, pres(P_CHARGE_DUST, &[], &[]));
                }
                if r.ai[1] >= 30.0 {
                    r.no_tile_collide = 1;
                    r.collide_x = 0;
                    r.collide_y = 0;
                    r.ai[0] = 2.0;
                    r.ai[1] = 0.0;
                    let mut speed = 12.0f32;
                    if r.life < r.life_max / 2 {
                        speed += 4.0;
                    }
                    if r.life < r.life_max / 4 {
                        speed += 4.0;
                    }
                    if golem_hurt {
                        speed += 10.0;
                    }
                    speed *= (num + 3.0) / 4.0;
                    if speed > 48.0 {
                        speed = 48.0;
                    }
                    aim(r, ctx, speed);
                    r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32;
                    if r.npc_type == 247 {
                        r.rotation = ((0.0 - r.velocity_y) as f64).atan2((0.0 - r.velocity_x) as f64) as f32;
                    }
                }
                done(state)
            } else if a0 == 2.0 {
                if input.net_mode != 1 && input.get_good_world != 0 {
                    return yld(state, PH_PUNCH_A, svc(S_TORCHES, &[], &[]));
                }
                goto(state, PH_PUNCH_A)
            } else if a0 == 3.0 {
                r.no_tile_collide = 1;
                let acc = 0.4f32;
                let (cx, cy) = r.center();
                let (pcx, pcy) = player(ctx, r.target).center();
                let (mut tx, mut ty) = (pcx - cx, pcy - cy);
                let k = 12.0 / len(tx, ty);
                tx *= k;
                ty *= k;
                if r.velocity_x < tx {
                    r.velocity_x += acc;
                    if r.velocity_x < 0.0 && tx > 0.0 {
                        r.velocity_x += acc * 2.0;
                    }
                } else if r.velocity_x > tx {
                    r.velocity_x -= acc;
                    if r.velocity_x > 0.0 && tx < 0.0 {
                        r.velocity_x -= acc * 2.0;
                    }
                }
                if r.velocity_y < ty {
                    r.velocity_y += acc;
                    if r.velocity_y < 0.0 && ty > 0.0 {
                        r.velocity_y += acc * 2.0;
                    }
                } else if r.velocity_y > ty {
                    r.velocity_y -= acc;
                    if r.velocity_y > 0.0 && ty < 0.0 {
                        r.velocity_y -= acc * 2.0;
                    }
                }
                r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32;
                if r.npc_type == 247 {
                    r.rotation = ((0.0 - r.velocity_y) as f64).atan2((0.0 - r.velocity_x) as f64) as f32;
                }
                done(state)
            } else {
                done(state)
            }
        }
        PH_PUNCH_A => {
            state.record.ai[1] += 1.0;
            if state.record.ai[1] == 1.0 {
                return yld(state, PH_PUNCH_B, pres(P_SOUND, &[], &[]));
            }
            goto(state, PH_PUNCH_B)
        }
        PH_PUNCH_B => {
            if next_max(rng, 2)? == 0 {
                return yld(state, PH_PUNCH_C, pres(P_TRAIL_DUST, &[], &[]));
            }
            goto(state, PH_PUNCH_C)
        }
        PH_PUNCH_C => {
            let num2 = state.scratch_f[1];
            let r = &mut state.record;
            let (cx, cy) = r.center();
            let (pcx, pcy) = player(ctx, r.target).center();
            if r.velocity_x.abs() > r.velocity_y.abs() {
                if r.velocity_x > 0.0 && cx > pcx {
                    r.no_tile_collide = 0;
                }
                if r.velocity_x < 0.0 && cx < pcx {
                    r.no_tile_collide = 0;
                }
            } else {
                if r.velocity_y > 0.0 && cy > pcy {
                    r.no_tile_collide = 0;
                }
                if r.velocity_y < 0.0 && cy < pcy {
                    r.no_tile_collide = 0;
                }
            }
            if num2 > 700.0 || r.collide_x != 0 || r.collide_y != 0 {
                r.no_tile_collide = 1;
                r.ai[0] = 0.0;
            }
            done(state)
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn aim(r: &mut NpcRecord, ctx: &NpcContext, speed: f32) {
    let (cx, cy) = r.center();
    let (pcx, pcy) = player(ctx, r.target).center();
    let (dx, dy) = (pcx - cx, pcy - cy);
    let k = speed / len(dx, dy);
    r.velocity_x = dx * k;
    r.velocity_y = dy * k;
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    fn golem_tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let (ps, mut ns) = kit_tables();
        ns[3] = NpcPeer { active: 1, npc_type: 245, position_x: 1000.0, position_y: 1000.0, width: 196, height: 222, life: 100, life_max: 100, ..ns[3] };
        (ps, ns)
    }

    fn init(golem: i32) -> impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult {
        move |c, _| if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_INIT { NpcHostResult { int_value: golem, float_value: 1.0, ..NpcHostResult::default() } } else { NpcHostResult::default() }
    }

    #[test]
    fn fist_without_golem_strikes_itself() {
        let (ps, ns) = golem_tables();
        let (_, cs) = run(47, record(47, 247), NpcAiInput::default(), &ps, &ns, 1, advance, init(-1));
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_INIT), (NPC_CMD_STRIKE_NPC, 5)]);
    }

    #[test]
    fn idle_fist_returns_to_its_socket() {
        let (ps, ns) = golem_tables();
        let (r, cs) = run(47, record(47, 247), NpcAiInput::default(), &ps, &ns, 2, advance, init(3));
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_INIT)]);
        assert!(len(r.velocity_x, r.velocity_y) > 0.0);
    }

    #[test]
    fn punch_counts_and_sounds() {
        let (ps, ns) = golem_tables();
        let mut r = record(47, 248);
        r.ai[0] = 2.0;
        let (r, cs) = run(47, r, NpcAiInput::default(), &ps, &ns, 3, advance, init(3));
        assert_eq!({ cs[1].ints }[0], P_SOUND);
        assert_eq!({ r.ai }[1], 1.0);
    }
}
