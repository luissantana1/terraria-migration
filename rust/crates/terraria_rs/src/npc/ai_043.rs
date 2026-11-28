//! NPC AI style 43, the Queen Bee (pristine `NPC.AI()` inline block, NPC.cs 30412), as a phase machine.
//!
//! Native: targeting, the charge / hover / bee-spawn / stinger state machine and its draws. Host: the jungle zone flag of
//! the target, the sounds, the bee spawn (210/211, configured as in pristine) and the stinger projectile (timeLeft 300).
//!
//! Locals that survive a yield: scratch_f[0] = `num658` (enrage), scratch_f[1..3] = the mouth point (`vector77` /
//! `vector79`), scratch_f[3] = `num680`.

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 43 block).
pub const P_STINGER_SOUND: i32 = npc_family_id(43, 0); // SoundEngine.PlaySound(SoundID.Item17, position)
// Service ids.
pub const S_JUNGLE: i32 = npc_family_id(43, 0); // bool = Main.player[i1].ZoneJungle
pub const S_BEE: i32 = npc_family_id(43, 1); // NewNPC(i2 = type) at (i1, i3) aimed at the target, pristine setup
pub const S_STINGER: i32 = npc_family_id(43, 2); // projectile 719 (damage 11) at (f0, f1) velocity (f2, f3), timeLeft 300

const PH_MAIN: u16 = 1;
const PH_BEE_SOUND: u16 = 2;
const PH_BEE_DONE: u16 = 3;
const PH_STING_SOUND: u16 = 4;
const PH_STING_DONE: u16 = 5;
const PH_FINISH: u16 = 6;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn lt(r: &NpcRecord, k: f64) -> bool {
    (r.life as f64) < r.life_max as f64 * k
}

/// The four-way `velocity += / -= accel` homing used by phases 1..3 (`twice` doubles the reverse boost).
fn home(r: &mut NpcRecord, dx: f32, dy: f32, accel: f32, boost: f32) {
    if r.velocity_x < dx {
        r.velocity_x += accel;
        if r.velocity_x < 0.0 && dx > 0.0 {
            r.velocity_x += boost;
        }
    } else if r.velocity_x > dx {
        r.velocity_x -= accel;
        if r.velocity_x > 0.0 && dx < 0.0 {
            r.velocity_x -= boost;
        }
    }
    if r.velocity_y < dy {
        r.velocity_y += accel;
        if r.velocity_y < 0.0 && dy > 0.0 {
            r.velocity_y += boost;
        }
    } else if r.velocity_y > dy {
        r.velocity_y -= accel;
        if r.velocity_y > 0.0 && dy < 0.0 {
            r.velocity_y -= boost;
        }
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            if expert {
                let num657 = (20.0 * (1.0 - r.life as f32 / r.life_max as f32)) as i32;
                r.defense = r.def_defense + num657;
            }
            let p = player(ctx, r.target);
            if r.target < 0 || r.target == 255 || p.dead != 0 || p.active == 0 {
                target_closest(r, ctx, true)?;
            }
            let t = r.target;
            yld(state, PH_MAIN, svc(S_JUNGLE, &[t], &[]))
        }
        PH_MAIN => {
            let jungle = answer(host)?.bool_value != 0;
            let r = &mut state.record;
            let p = player(ctx, r.target);
            let dead4 = p.dead != 0;
            let mut num658 = 0.0f32;
            if ((r.position_y / 16.0) as f64) < input.world_surface {
                num658 += 1.0;
            }
            if !jungle {
                num658 += 1.0;
            }
            if input.get_good_world != 0 {
                num658 += 0.5;
            }
            state.scratch_f[0] = num658;
            let num659 = dist(r.center(), p.center());
            if r.ai[0] != 5.0 {
                if r.time_left < 60 {
                    r.time_left = 60;
                }
                if num659 > 3000.0 {
                    r.ai[0] = 4.0;
                    r.net_update = 1;
                }
            }
            if dead4 {
                r.ai[0] = 5.0;
                r.net_update = 1;
            }
            if r.ai[0] == 5.0 {
                r.velocity_y *= 0.98;
                r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
                r.sprite_direction = r.direction;
                if r.position_x < (input.max_tiles_x * 8) as f32 {
                    if r.velocity_x > 0.0 {
                        r.velocity_x *= 0.98;
                    } else {
                        r.local_ai[0] = 1.0;
                    }
                    r.velocity_x -= 0.08;
                } else {
                    if r.velocity_x < 0.0 {
                        r.velocity_x *= 0.98;
                    } else {
                        r.local_ai[0] = 1.0;
                    }
                    r.velocity_x += 0.08;
                }
                encourage_despawn(r, 10);
                done(state)
            } else if r.ai[0] == -1.0 {
                if input.net_mode == 1 {
                    return done(state);
                }
                let num660 = r.ai[1];
                let mut num661;
                loop {
                    num661 = nmax(rng, 3)?;
                    num661 = match num661 {
                        1 => 2,
                        2 => 3,
                        v => v,
                    };
                    if num661 as f32 != num660 {
                        break;
                    }
                }
                r.ai[0] = num661 as f32;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.net_update = 1;
                done(state)
            } else if r.ai[0] == 0.0 {
                phase_dash(state, ctx, num658)
            } else if r.ai[0] == 2.0 {
                target_closest(r, ctx, true)?;
                r.sprite_direction = r.direction;
                let p = player(ctx, r.target);
                let num673 = 12.0f32;
                let num674 = if expert { 0.1 } else { 0.07 };
                let vx = r.position_x + r.width as f32 * 0.5;
                let vy = r.position_y + r.height as f32 * 0.5;
                let n675 = p.position_x + (p.width / 2) as f32 - vx;
                let n676 = p.position_y + (p.height / 2) as f32 - 200.0 - vy;
                let n677 = len(n675, n676);
                if n677 < 200.0 {
                    r.ai[0] = 1.0;
                    r.ai[1] = 0.0;
                    r.net_update = 1;
                    return done(state);
                }
                let _ = num673 / n677;
                home(r, n675, n676, num674, num674);
                done(state)
            } else if r.ai[0] == 1.0 {
                r.local_ai[0] = 0.0;
                target_closest(r, ctx, true)?;
                let p = player(ctx, r.target);
                let v77x = r.position_x + (r.width / 2) as f32 + (nmax(rng, 20)? * r.direction) as f32;
                let v77y = r.position_y + r.height as f32 * 0.8;
                let vx = r.position_x + r.width as f32 * 0.5;
                let vy = r.position_y + r.height as f32 * 0.5;
                let n678 = p.position_x + (p.width / 2) as f32 - vx;
                let n679 = p.position_y + (p.height / 2) as f32 - vy;
                let n680 = len(n678, n679);
                r.ai[1] += 1.0;
                if expert {
                    let c = r.center();
                    let mut num681 = 0;
                    for q in ctx.players.iter().take(255) {
                        if q.active != 0 && q.dead == 0 && dist(c, q.center()) < 1000.0 {
                            num681 += 1;
                        }
                    }
                    r.ai[1] += (num681 / 2) as f32;
                    for k in [0.75, 0.5, 0.25, 0.1] {
                        if lt(r, k) {
                            r.ai[1] += 0.25;
                        }
                    }
                }
                let mut flag52 = false;
                let num683 = (40.0 - 18.0 * num658) as i32;
                if r.ai[1] > num683 as f32 {
                    r.ai[1] = 0.0;
                    r.ai[2] += 1.0;
                    flag52 = true;
                }
                state.scratch_f[1] = v77x;
                state.scratch_f[2] = v77y;
                state.scratch_f[3] = n680;
                if can_hit_points(v77x, v77y, 1, 1, p.position_x, p.position_y, p.width, p.height)? && flag52 {
                    let r = &state.record;
                    let c = sound(3, r.position_x as i32, r.position_y as i32, 1);
                    return yld(state, PH_BEE_SOUND, c);
                }
                goto(state, PH_BEE_DONE)
            } else if r.ai[0] == 3.0 {
                let mut num688 = 4.0f32;
                let mut num689 = 0.05f32;
                if expert {
                    num689 = 0.075;
                    num688 = 6.0;
                }
                num689 += 0.2 * num658;
                num688 += 6.0 * num658;
                let _ = num688;
                let p = player(ctx, r.target);
                let v79x = r.position_x + (r.width / 2) as f32 + (nmax(rng, 20)? * r.direction) as f32;
                let v79y = r.position_y + r.height as f32 * 0.8;
                r.ai[1] += 1.0;
                let mut num693 = 40;
                if expert {
                    num693 = if lt(r, 0.1) {
                        15
                    } else if r.life < r.life_max / 3 {
                        25
                    } else if r.life >= r.life_max / 2 {
                        35
                    } else {
                        30
                    };
                }
                num693 -= (5.0 * num658) as i32;
                state.scratch_f[1] = v79x;
                state.scratch_f[2] = v79y;
                state.extra[0] = num693;
                state.scratch_f[3] = num689;
                if r.ai[1] % num693 as f32 == (num693 - 1) as f32 && r.position_y + (r.height as f32) < p.position_y && can_hit_points(v79x, v79y, 1, 1, p.position_x, p.position_y, p.width, p.height)? {
                    return yld(state, PH_STING_SOUND, pres(P_STINGER_SOUND, &[], &[]));
                }
                goto(state, PH_STING_DONE)
            } else if r.ai[0] == 4.0 {
                r.local_ai[0] = 1.0;
                let num704 = 14.0f32;
                let num705 = 14.0f32;
                let (pcx, pcy) = p.center();
                let (cx, cy) = r.center();
                let (nx, ny) = normalize(pcx - cx, pcy - cy);
                let (v81x, v81y) = (nx * num704, ny * num704);
                let (vx, vy) = vdiv(r.velocity_x * num705 + v81x, r.velocity_y * num705 + v81y, num705 + 1.0);
                r.velocity_x = vx;
                r.velocity_y = vy;
                r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
                r.sprite_direction = r.direction;
                if num659 < 2000.0 {
                    r.ai[0] = -1.0;
                    r.local_ai[0] = 0.0;
                }
                done(state)
            } else {
                done(state)
            }
        }
        PH_BEE_SOUND => {
            if input.net_mode != 1 {
                let num684 = nrange(rng, 210, 212)?;
                let (x, y) = (state.scratch_f[1] as i32, state.scratch_f[2] as i32);
                return yld(state, PH_BEE_DONE, svc(S_BEE, &[x, num684, y], &[]));
            }
            goto(state, PH_BEE_DONE)
        }
        PH_BEE_DONE => {
            let (v77x, v77y, mut n680) = (state.scratch_f[1], state.scratch_f[2], state.scratch_f[3]);
            let r = &mut state.record;
            let p = player(ctx, r.target);
            if n680 > 400.0 || !can_hit_points(v77x, v77y - 30.0, 1, 1, p.position_x, p.position_y, p.width, p.height)? {
                let num686 = 14.0f32;
                let num687 = 0.1f32;
                let n678 = p.position_x + (p.width / 2) as f32 - v77x;
                let n679 = p.position_y + (p.height / 2) as f32 - v77y;
                n680 = len(n678, n679);
                let _ = num686 / n680;
                home(r, n678, n679, num687, num687);
            } else {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
            }
            r.sprite_direction = r.direction;
            if r.ai[2] > 5.0 {
                r.ai[0] = -1.0;
                r.ai[1] = 1.0;
                r.net_update = 1;
            }
            done(state)
        }
        PH_STING_SOUND => {
            if input.net_mode != 1 {
                let num658 = state.scratch_f[0];
                let (v79x, v79y) = (state.scratch_f[1], state.scratch_f[2]);
                let r = &state.record;
                let p = player(ctx, r.target);
                let mut num694 = 8.0f32;
                if expert {
                    num694 += 2.0;
                }
                if expert && lt(r, 0.1) {
                    num694 += 3.0;
                }
                num694 += 7.0 * num658;
                let mut num695 = (80.0 - 39.0 * num658) as i32;
                let mut num696 = (40.0 - 19.0 * num658) as i32;
                if num695 < 1 {
                    num695 = 1;
                }
                if num696 < 1 {
                    num696 = 1;
                }
                let mut n697 = p.position_x + p.width as f32 * 0.5 - v79x + nrange(rng, -num695, num695 + 1)? as f32;
                let mut n698 = p.position_y + p.height as f32 * 0.5 - v79y + nrange(rng, -num696, num696 + 1)? as f32;
                let mut n699 = len(n697, n698);
                n699 = num694 / n699;
                n697 *= n699;
                n698 *= n699;
                return yld(state, PH_STING_DONE, svc(S_STINGER, &[], &[v79x, v79y, n697, n698]));
            }
            goto(state, PH_STING_DONE)
        }
        PH_STING_DONE => {
            let num658 = state.scratch_f[0];
            let (v79x, v79y) = (state.scratch_f[1], state.scratch_f[2]);
            let num693 = state.extra[0];
            let mut num689 = state.scratch_f[3];
            let r = &mut state.record;
            let p = player(ctx, r.target);
            let mut num688 = if expert { 6.0f32 } else { 4.0f32 };
            num688 += 6.0 * num658;
            let vx = r.position_x + r.width as f32 * 0.5;
            let vy = r.position_y + r.height as f32 * 0.5;
            let mut n690 = p.position_x + (p.width / 2) as f32 - vx;
            let mut n691 = p.position_y + (p.height / 2) as f32 - 300.0 - vy;
            let mut n692 = len(n690, n691);
            if !can_hit_points(v79x, v79y - 30.0, 1, 1, p.position_x, p.position_y, p.width, p.height)? {
                num688 = 14.0;
                num689 = 0.1;
                if num658 > 0.0 {
                    num689 = 0.5;
                }
                n690 = p.position_x + (p.width / 2) as f32 - v79x;
                n691 = p.position_y + (p.height / 2) as f32 - v79y;
                n692 = len(n690, n691);
                let _ = num688 / n692;
                home(r, n690, n691, num689, num689);
            } else if n692 > 100.0 {
                target_closest(r, ctx, true)?;
                r.sprite_direction = r.direction;
                let _ = num688 / n692;
                home(r, n690, n691, num689, num689 * 2.0);
            }
            let mut num703 = 20.0f32;
            num703 -= 5.0 * num658;
            if r.ai[1] > num693 as f32 * num703 {
                r.ai[0] = -1.0;
                r.ai[1] = 3.0;
                r.net_update = 1;
            }
            done(state)
        }
        PH_FINISH => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `ai[0] == 0`: the horizontal dash rounds.
fn phase_dash(state: &mut NpcAiState, ctx: &NpcContext, num658: f32) -> Step {
    let expert = state.input.expert_mode != 0;
    let r = &mut state.record;
    let mut num662 = 2;
    if expert {
        if r.life < r.life_max / 2 {
            num662 += 1;
        }
        if r.life < r.life_max / 3 {
            num662 += 1;
        }
        if r.life < r.life_max / 5 {
            num662 += 1;
        }
    }
    num662 += (1.0 * num658) as i32;
    if r.ai[1] > (2 * num662) as f32 && r.ai[1] % 2.0 == 0.0 {
        r.ai[0] = -1.0;
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.net_update = 1;
        return done(state);
    }
    if r.ai[1] % 2.0 == 0.0 {
        target_closest(r, ctx, true)?;
        let p = player(ctx, r.target);
        let mut num663 = 20.0f32;
        num663 += 20.0 * num658;
        if (r.center().1 - p.center().1).abs() < num663 {
            r.local_ai[0] = 1.0;
            r.ai[1] += 1.0;
            r.ai[2] = 0.0;
            r.net_update = 1;
            let mut num664 = 12.0f32;
            if expert {
                num664 = 16.0;
                for k in [0.75, 0.5, 0.25, 0.1] {
                    if lt(r, k) {
                        num664 += 2.0;
                    }
                }
            }
            num664 += 7.0 * num658;
            let vx = r.position_x + r.width as f32 * 0.5;
            let vy = r.position_y + r.height as f32 * 0.5;
            let n665 = p.position_x + (p.width / 2) as f32 - vx;
            let n666 = p.position_y + (p.height / 2) as f32 - vy;
            let mut n667 = len(n665, n666);
            n667 = num664 / n667;
            r.velocity_x = n665 * n667;
            r.velocity_y = n666 * n667;
            r.sprite_direction = r.direction;
            let c = sound(29, r.position_x as i32, r.position_y as i32, 125);
            return yld(state, PH_FINISH, c);
        }
        r.local_ai[0] = 0.0;
        let mut num668 = 12.0f32;
        let mut num669 = 0.15f32;
        if expert {
            if lt(r, 0.75) {
                num668 += 1.0;
                num669 += 0.05;
            }
            if lt(r, 0.5) {
                num668 += 1.0;
                num669 += 0.05;
            }
            if lt(r, 0.25) {
                num668 += 2.0;
                num669 += 0.05;
            }
            if lt(r, 0.1) {
                num668 += 2.0;
                num669 += 0.1;
            }
        }
        num668 += 3.0 * num658;
        num669 += 0.5 * num658;
        if r.position_y + ((r.height / 2) as f32) < p.position_y + (p.height / 2) as f32 {
            r.velocity_y += num669;
        } else {
            r.velocity_y -= num669;
        }
        if r.velocity_y < -num668 {
            r.velocity_y = -num668;
        }
        if r.velocity_y > num668 {
            r.velocity_y = num668;
        }
        let dx = (r.position_x + (r.width / 2) as f32 - (p.position_x + (p.width / 2) as f32)).abs();
        if dx > 600.0 {
            r.velocity_x += 0.15 * r.direction as f32;
        } else if dx < 300.0 {
            r.velocity_x -= 0.15 * r.direction as f32;
        } else {
            r.velocity_x *= 0.8;
        }
        if r.velocity_x < -16.0 {
            r.velocity_x = -16.0;
        }
        if r.velocity_x > 16.0 {
            r.velocity_x = 16.0;
        }
        r.sprite_direction = r.direction;
        return done(state);
    }
    r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
    r.sprite_direction = r.direction;
    let mut num670 = 600;
    if expert {
        if lt(r, 0.1) {
            num670 = 300;
        } else if lt(r, 0.25) {
            num670 = 450;
        } else if lt(r, 0.5) {
            num670 = 500;
        } else if lt(r, 0.75) {
            num670 = 550;
        }
    }
    let p = player(ctx, r.target);
    let mut num671 = 1;
    if r.position_x + ((r.width / 2) as f32) < p.position_x + (p.width / 2) as f32 {
        num671 = -1;
    }
    num670 -= (100.0 * num658) as i32;
    let mut flag51 = false;
    if r.direction == num671 && (r.center().0 - p.center().0).abs() > num670 as f32 {
        r.ai[2] = 1.0;
        flag51 = true;
    }
    if (r.center().1 - p.center().1).abs() > num670 as f32 * 1.5 {
        r.ai[2] = 1.0;
        flag51 = true;
    }
    if num658 > 0.0 && flag51 {
        r.velocity_x *= 0.5;
        r.velocity_y *= 0.5;
    }
    if r.ai[2] == 1.0 {
        target_closest(r, ctx, true)?;
        r.sprite_direction = r.direction;
        r.local_ai[0] = 0.0;
        r.velocity_x *= 0.9;
        r.velocity_y *= 0.9;
        let mut num672 = 0.1f32;
        if expert {
            if r.life < r.life_max / 2 {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
                num672 += 0.05;
            }
            if r.life < r.life_max / 3 {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
                num672 += 0.05;
            }
            if r.life < r.life_max / 5 {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
                num672 += 0.05;
            }
        }
        if num658 > 0.0 {
            r.velocity_x *= 0.7;
            r.velocity_y *= 0.7;
        }
        if r.velocity_x.abs() + r.velocity_y.abs() < num672 {
            r.ai[2] = 0.0;
            r.ai[1] += 1.0;
            r.net_update = 1;
        }
    } else {
        r.local_ai[0] = 1.0;
    }
    done(state)
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn picks_a_new_attack_and_dashes() {
        let (ps, ns) = world(1400.0, 1000.0);
        let mut r = npc(43, 222, 1000.0, 1000.0, 66, 66);
        r.ai[0] = -1.0;
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, world_surface: 10.0, ..NpcAiInput::default() };
        let (r2, cs) = run(43, r, input, &ps, &ns, 5, |_, _| NpcHostResult { bool_value: 1, ..NpcHostResult::default() });
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_JUNGLE)]);
        assert!([0.0, 2.0, 3.0].contains(&{ r2.ai }[0]));
        let mut r3 = r2;
        r3.ai = [0.0, 0.0, 0.0, 0.0];
        let (r4, cs) = run(43, r3, input, &ps, &ns, 5, |_, _| NpcHostResult { bool_value: 1, ..NpcHostResult::default() });
        assert_eq!(cs.len(), 2, "jungle query + the dash roar");
        assert_eq!({ r4.ai }[1], 1.0);
        assert!({ r4.velocity_x } > 10.0);
    }
}
