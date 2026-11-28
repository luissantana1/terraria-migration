//! NPC AI style 28, the Wall of Flesh eye (pristine NPC.cs 26223, `aiStyle == 28`), as a phase machine over the
//! shared pump.
//!
//! Native: following the wall, the aim, the laser timers and the volley. Host (NpcStyle28.cs): service 2800 answers
//! `Main.wofNPCIndex` and refreshes that NPC's context row (the wall has usually moved this tick already), service 2801
//! answers the draw area (int = `Main.wofDrawAreaTop`, float = `Main.wofDrawAreaBottom`). The laser is a
//! SPAWN_PROJECTILE command.
//!
//! Locals that survive a yield: extra[0] the wall's index.

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_WOF: i32 = npc_family_id(28, 0); // int = Main.wofNPCIndex; refreshes that NPC's peer row
pub const S_WOF_AREA: i32 = npc_family_id(28, 1); // int = Main.wofDrawAreaTop, float = Main.wofDrawAreaBottom

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => yield_cmd(state, 1, service(S_WOF, &[], &[])),
        1 => {
            let idx = answer(host)?.int_value;
            if idx < 0 {
                state.record.active = 0;
                return finish(state);
            }
            state.extra[0] = idx;
            yield_cmd(state, 2, service(S_WOF_AREA, &[], &[]))
        }
        2 => {
            let h = answer(host)?;
            let (area_top, area_bottom) = (h.int_value, h.float_value as i32);
            let idx = state.extra[0];
            let wof = *ctx.npc(idx).ok_or(NPC_ERR_TABLE)?;
            let r = &mut state.record;
            r.real_life = idx;
            if wof.life > 0 {
                r.life = wof.life;
            }
            target_closest(r, ctx, true)?;
            r.position_x = wof.position_x;
            r.direction = wof.direction;
            r.sprite_direction = r.direction;
            let mut num404 = ((area_bottom + area_top) / 2) as f32;
            num404 = if !(r.ai[0] > 0.0) { (num404 + area_bottom as f32) / 2.0 } else { (num404 + area_top as f32) / 2.0 };
            num404 -= (r.height / 2) as f32;
            if r.position_y > num404 + 1.0 {
                r.velocity_y = -1.0;
            } else if r.position_y < num404 - 1.0 {
                r.velocity_y = 1.0;
            } else {
                r.velocity_y = 0.0;
                r.position_y = num404;
            }
            if r.velocity_y > 5.0 {
                r.velocity_y = 5.0;
            }
            if r.velocity_y < -5.0 {
                r.velocity_y = -5.0;
            }
            let p = *player(ctx, r.target)?;
            let vx = r.position_x + r.width as f32 * 0.5;
            let vy = r.position_y + r.height as f32 * 0.5;
            let mut num405 = p.position_x + (p.width / 2) as f32 - vx;
            let mut num406 = p.position_y + (p.height / 2) as f32 - vy;
            let num407 = ((num405 * num405 + num406 * num406) as f64).sqrt() as f32;
            num405 *= num407;
            num406 *= num407;
            let mut flag42 = true;
            let pcx = p.position_x + (p.width / 2) as f32;
            let ncx = r.position_x + (r.width / 2) as f32;
            if r.direction > 0 {
                if pcx > ncx {
                    r.rotation = ((-num406) as f64).atan2((-num405) as f64) as f32 + 3.14;
                } else {
                    r.rotation = 0.0;
                    flag42 = false;
                }
            } else if pcx < ncx {
                r.rotation = (num406 as f64).atan2(num405 as f64) as f32 + 3.14;
            } else {
                r.rotation = 0.0;
                flag42 = false;
            }
            if input.net_mode == 1 {
                return finish(state);
            }
            let (wl, wm) = (wof.life as f64, wof.life_max as f64);
            let mut num409 = 4;
            r.local_ai[1] += 1.0;
            if wl < wm * 0.75 {
                r.local_ai[1] += 1.0;
                num409 += 1;
            }
            if wl < wm * 0.5 {
                r.local_ai[1] += 1.0;
                num409 += 1;
            }
            if wl < wm * 0.25 {
                r.local_ai[1] += 1.0;
                num409 += 2;
            }
            if wl < wm * 0.1 {
                r.local_ai[1] += 2.0;
                num409 += 3;
            }
            if input.expert_mode != 0 {
                r.local_ai[1] += 0.5;
                num409 += 1;
                if wl < wm * 0.1 {
                    r.local_ai[1] += 2.0;
                    num409 += 3;
                }
            }
            if r.local_ai[2] == 0.0 {
                if r.local_ai[1] > 600.0 {
                    r.local_ai[2] = 1.0;
                    r.local_ai[1] = 0.0;
                }
                return finish(state);
            }
            if !(r.local_ai[1] > 45.0) || !can_hit_player(r, &p)? {
                return finish(state);
            }
            r.local_ai[1] = 0.0;
            r.local_ai[2] += 1.0;
            if r.local_ai[2] >= num409 as f32 {
                r.local_ai[2] = 0.0;
            }
            if !flag42 {
                return finish(state);
            }
            let mut num410 = 9.0f32;
            let mut num411 = 11;
            if wl < wm * 0.5 {
                num411 += 1;
                num410 += 1.0;
            }
            if wl < wm * 0.25 {
                num411 += 1;
                num410 += 1.0;
            }
            if wl < wm * 0.1 {
                num411 += 2;
                num410 += 2.0;
            }
            let mut vx = r.position_x + r.width as f32 * 0.5;
            let mut vy = r.position_y + r.height as f32 * 0.5;
            let mut dx = p.position_x + p.width as f32 * 0.5 - vx;
            let mut dy = p.position_y + p.height as f32 * 0.5 - vy;
            let mut l = ((dx * dx + dy * dy) as f64).sqrt() as f32;
            l = num410 / l;
            dx *= l;
            dy *= l;
            vx += dx;
            vy += dy;
            yield_cmd(state, 3, projectile(&input, vx, vy, dx, dy, 83, num411, 0.0, 0.0, 0.0, 0.0))
        }
        3 => {
            host.take();
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn follows_the_wall_and_fires() {
        let _g = grid(|_, _| false);
        let mut w = world(600.0, 300.0);
        w.npcs[5] = NpcPeer { active: 1, npc_type: 113, position_x: 200.0, position_y: 100.0, width: 100, height: 400, direction: 1, life: 1000, life_max: 8000, ..w.npcs[5] };
        let mut r = npc(114, 28, 0.0, 300.0, 100, 110);
        r.local_ai[2] = 1.0;
        r.local_ai[1] = 45.0;
        let (out, cmds) = run(28, r, &w, 1, |c, _| match { c.ints }[0] {
            S_WOF => (5, 0.0, false),
            S_WOF_AREA => (100, 500.0, false),
            _ => (0, 0.0, false),
        })
        .unwrap();
        assert_eq!(({ out.position_x }, { out.real_life }, { out.life }), (200.0, 5, 1000));
        assert_eq!({ cmds[2].kind }, NPC_CMD_SPAWN_PROJECTILE);
        assert_eq!({ cmds[2].ints }[0..2], [83, 13]);
    }

    #[test]
    fn dies_without_a_wall() {
        let w = world(600.0, 300.0);
        let r = npc(114, 28, 0.0, 300.0, 100, 110);
        let (out, _) = run(28, r, &w, 1, |_, _| (-1, 0.0, false)).unwrap();
        assert_eq!({ out.active }, 0);
    }
}
