//! NPC AI style 48: Golem's free head (pristine NPC.cs 31611).
//!
//! Phases:
//!   0  service 4800 (balance, the target's temple/jungle zone, `NPC.golemBoss` with its peer row repacked) -> 1.
//!   1  tile collide switch; no golem: STRIKE_NPC (StrikeNPCNoInteraction(9999, 0, 0)) -> done; steering and the eye
//!      beam timer; the beam (SPAWN_PROJECTILE 258, server/single only) -> 2.
//!   2  the laser timer (`Main.rand.Next(4800)`); the two lasers are service 4801 each (extra[2] = 0, 1) -> 3.
//!   3  the next laser or the dust -> 4.
//!   4  `position -= netOffset`; done.
//!
//! Ids:
//!   service 4800       float = `GetMyBalance()`, bool = target `ZoneLihzhardTemple || ZoneJungle`, int = `NPC.golemBoss`
//!                      (its peer row repacked when 0..200).
//!   service 4801       `Projectile.NewProjectile(..., f0, f1, f2, f3, i1, i2, 0f, Main.myPlayer)` then that projectile's
//!                      `timeLeft = 300` (server/single only).
//!   presentation 4800  the two dust 228 puffs (`Main.rand.Next(2)` side in i1, the rest of the draws in C#).
//! Scratch: scratch_f[0] = num755 (balance), extra[0] = golemBoss, extra[1] = flag55, extra[2] = the laser loop.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_INFO: i32 = npc_family_id(48, 0);
pub const S_LASER: i32 = npc_family_id(48, 1);
pub const P_DUST: i32 = npc_family_id(48, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => wait(state, 1, svc(S_INFO, &[], &[])),
        1 => {
            let h = answer(host)?;
            let mut num755 = h.float_value;
            if input.get_good_world != 0 {
                num755 += 3.0;
            }
            let zone = h.bool_value != 0;
            let golem = h.int_value;
            let r = &mut state.record;
            let p = player_at(ctx, r.target);
            if !zone || (p.center().1 as f64) < input.world_surface * 16.0 {
                num755 *= 2.0;
            }
            state.scratch_f[0] = num755;
            state.extra[0] = golem;
            let mut flag54 = false;
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            if !can_hit(cx, cy, 1, 1, px, py, 1, 1)? {
                r.no_tile_collide = 1;
                flag54 = true;
            } else if r.no_tile_collide != 0 && crate::tile_grid::projectile_solid_tiles_box(r.position_x, r.position_y, r.width, r.height)? {
                r.no_tile_collide = 0;
            }
            if golem < 0 {
                let c = strike_self(r, 9999, 0.0, 0);
                return wait(state, 5, c);
            }
            target_closest(r, ctx, true)?;
            let g = peer_at(ctx, golem)?;
            let p = player_at(ctx, r.target);
            let num756 = 7.0f32;
            let num757 = 0.05f32;
            let (vx, vy) = r.center();
            let (px, py) = p.center();
            let mut num758 = px - vx;
            let mut num759 = py - vy - 300.0;
            let mut num760 = len(num758, num759);
            num760 = num756 / num760;
            num758 *= num760;
            num759 *= num760;
            if r.velocity_x < num758 {
                r.velocity_x += num757;
                if r.velocity_x < 0.0 && num758 > 0.0 {
                    r.velocity_x += num757;
                }
            } else if r.velocity_x > num758 {
                r.velocity_x -= num757;
                if r.velocity_x > 0.0 && num758 < 0.0 {
                    r.velocity_x -= num757;
                }
            }
            if r.velocity_y < num759 {
                r.velocity_y += num757;
                if r.velocity_y < 0.0 && num759 > 0.0 {
                    r.velocity_y += num757;
                }
            } else if r.velocity_y > num759 {
                r.velocity_y -= num757;
                if r.velocity_y > 0.0 && num759 < 0.0 {
                    r.velocity_y -= num757;
                }
            }
            let num761 = (num755 + 4.0) / 5.0;
            r.ai[1] += num761;
            for f in [0.8, 0.6, 0.2, 0.1] {
                if (g.life as f64) < g.life_max as f64 * f {
                    r.ai[1] += num761;
                }
            }
            let num762 = 300;
            if r.ai[1] < 20.0 || r.ai[1] > (num762 - 20) as f32 {
                r.local_ai[0] = 1.0;
            } else {
                r.local_ai[0] = 0.0;
            }
            if flag54 {
                r.ai[1] = 20.0;
            }
            if r.ai[1] >= num762 as f32 {
                target_closest(r, ctx, true)?;
                r.ai[1] = 0.0;
                let p = player_at(ctx, r.target);
                let v86x = r.center().0;
                let v86y = r.center().1 - 10.0 * r.scale;
                let num763 = 8.0f32;
                let mut num766 = p.position_x + p.width as f32 * 0.5 - v86x;
                let mut num767 = p.position_y + p.height as f32 * 0.5 - v86y;
                let mut num768 = len(num766, num767);
                num768 = num763 / num768;
                num766 *= num768;
                num767 *= num768;
                if input.net_mode != 1 {
                    return wait(state, 2, projectile(v86x, v86y, num766, num767, 258, 20, 0.0, input.my_player, 0.0, 0.0));
                }
            }
            goto(state, 2)
        }
        2 => {
            *host = None;
            let num770 = state.scratch_f[0];
            let golem = state.extra[0];
            let g = peer_at(ctx, golem)?;
            let r = &mut state.record;
            r.ai[2] += num770;
            if (g.life as f64) < g.life_max as f64 / 1.25 {
                r.ai[2] += num770;
            }
            if (g.life as f64) < g.life_max as f64 / 1.5 {
                r.ai[2] += num770;
            }
            for d in [2, 3, 4, 5, 6] {
                if g.life < g.life_max / d {
                    r.ai[2] += num770;
                }
            }
            let p = player_at(ctx, r.target);
            let (gx, gy) = g.center();
            let (px, py) = p.center();
            let flag55 = !can_hit(gx, gy, 1, 1, px, py, 1, 1)?;
            if flag55 {
                r.ai[2] += num770 * 10.0;
            }
            state.extra[1] = flag55 as i32;
            if r.ai[2] > (100 + draw_max(rng, 4800)?) as f32 {
                r.ai[2] = 0.0;
                state.extra[2] = 0;
                return goto(state, 3);
            }
            goto(state, 4)
        }
        3 => {
            *host = None;
            let i = state.extra[2];
            if i >= 2 {
                return goto(state, 4);
            }
            state.extra[2] = i + 1;
            let flag55 = state.extra[1] != 0;
            let g = peer_at(ctx, state.extra[0])?;
            let r = &state.record;
            let p = player_at(ctx, r.target);
            let mut v87x = r.center().0;
            let v87y0 = r.center().1 - 50.0 * r.scale;
            if i == 0 {
                v87x -= 14.0 * r.scale;
            } else {
                v87x += 14.0 * r.scale;
            }
            let mut v87y = v87y0;
            let mut num772 = 11.0f32;
            let mut num773 = 24;
            for f in [0.5, 0.4, 0.3, 0.2, 0.1] {
                if (g.life as f64) < g.life_max as f64 * f {
                    num773 += 1;
                    num772 += 0.25;
                }
            }
            let mut num775 = p.position_x + p.width as f32 * 0.5;
            let mut num776 = p.position_y + p.height as f32 * 0.5;
            if flag55 {
                num773 = (num773 as f64 * 1.5) as i32;
                num772 *= 2.5;
                num775 += p.velocity_x * next_float(rng) * 50.0;
                num776 += p.velocity_y * next_float(rng) * 50.0;
            }
            num775 -= v87x;
            num776 -= v87y;
            let mut num777 = len(num775, num776);
            num777 = num772 / num777;
            num775 *= num777;
            num776 *= num777;
            v87x += num775 * 3.0;
            v87y += num776 * 3.0;
            if state.input.net_mode != 1 {
                return wait(state, 3, svc(S_LASER, &[259, num773], &[v87x, v87y, num775, num776]));
            }
            goto(state, 3)
        }
        4 => {
            *host = None;
            if input.get_good_world != 0 {
                return finish(state);
            }
            let r = &mut state.record;
            r.position_x += r.net_offset_x;
            r.position_y += r.net_offset_y;
            let side = draw_max(rng, 2)? * 2 - 1;
            wait(state, 6, pres(P_DUST, &[side], &[]))
        }
        6 => {
            answer(host)?;
            let r = &mut state.record;
            r.position_x -= r.net_offset_x;
            r.position_y -= r.net_offset_y;
            finish(state)
        }
        5 => {
            answer(host)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn head_fires_the_beam_and_puffs_dust() {
        with_grid(|| {
            let (ps, mut ns) = world();
            ns[1] = NpcPeer { active: 1, npc_type: 245, position_x: 300.0, position_y: 500.0, width: 100, height: 100, life: 10, life_max: 100, ..ns[1] };
            let mut n = npc(48, 246);
            n.ai[1] = 299.0;
            let (r, cs) = run(advance, n, input(), &ps, &ns, 1, |_, _| NpcHostResult { int_value: 1, float_value: 1.0, bool_value: 1, ..NpcHostResult::default() }).unwrap();
            let k = ids(&cs);
            assert_eq!(k[0], (NPC_CMD_SERVICE, S_INFO));
            assert_eq!(k[1], (NPC_CMD_SPAWN_PROJECTILE, 258));
            assert_eq!(*k.last().unwrap(), (NPC_CMD_PRESENTATION, P_DUST));
            assert_eq!({ r.ai }[1], 0.0);
        });
    }

    #[test]
    fn no_golem_strikes_itself() {
        with_grid(|| {
            let (ps, ns) = world();
            let (_, cs) = run(advance, npc(48, 246), input(), &ps, &ns, 1, |_, _| NpcHostResult { int_value: -1, float_value: 1.0, ..NpcHostResult::default() }).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_INFO), (NPC_CMD_STRIKE_NPC, 5)]);
        });
    }
}
