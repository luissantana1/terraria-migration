//! NPC AI style 46, Golem's head while attached (pristine `NPC.AI()` inline block, NPC.cs 31384), as a phase machine.
//!
//! Native: following the body (its peer row, refreshed by the start service), the fireball / laser timers and their
//! aim and draws. Host: `NPC.golemBoss` and the balance multiplier, the laser projectiles (timeLeft 300).
//!
//! Locals that survive a yield: scratch_f[0] = balance (`num720`), extra[0] = laser loop counter, scratch_f[1..3] =
//! the eye point (`vector84`).

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Service ids (style 46 block).
pub const S_START: i32 = npc_family_id(46, 0); // float = balance (+3 for the worthy), int = NPC.golemBoss (peer row refreshed)
pub const S_LASER: i32 = npc_family_id(46, 1); // projectile 259 (damage 28) at (f0, f1) velocity (f2, f3), timeLeft 300

const PH_MAIN: u16 = 1;
const PH_LASERS: u16 = 2;
const PH_TAIL: u16 = 3;
const PH_KILLED: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

/// Aim `speed` from (x, y) at the target's center: (vx, vy).
fn aim(p: &NpcPlayer, x: f32, y: f32, speed: f32) -> (f32, f32) {
    let mut dx = p.position_x + p.width as f32 * 0.5 - x;
    let mut dy = p.position_y + p.height as f32 * 0.5 - y;
    let mut d = len(dx, dy);
    d = speed / d;
    dx *= d;
    dy *= d;
    (dx, dy)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => yld(state, PH_MAIN, svc(S_START, &[], &[])),
        PH_MAIN => {
            let h = answer(host)?;
            let num720 = h.float_value;
            let golem = h.int_value;
            state.scratch_f[0] = num720;
            let r = &mut state.record;
            r.no_tile_collide = 1;
            if golem < 0 {
                let c = strike_self(r, 9999, 0.0, 0);
                return yld(state, PH_KILLED, c);
            }
            let g = ctx.npc(golem).ok_or(NPC_ERR_TABLE)?;
            let num721 = 100.0f32;
            let (cx, cy) = r.center();
            let (gx, gy) = g.center();
            let mut n722 = gx - cx;
            let mut n723 = gy - cy;
            n723 -= 57.0 * r.scale;
            n722 -= 3.0 * r.scale;
            let mut n724 = len(n722, n723);
            if n724 < num721 {
                r.rotation = 0.0;
                r.velocity_x = n722;
                r.velocity_y = n723;
            } else {
                n724 = num721 / n724;
                r.velocity_x = n722 * n724;
                r.velocity_y = n723 * n724;
                r.rotation = r.velocity_x * 0.1;
            }
            if r.alpha > 0 {
                r.alpha -= 10;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
                r.ai[1] = 30.0;
            }
            if r.ai[0] == 0.0 {
                r.ai[1] += 1.0;
                let num725 = 300;
                if r.ai[1] < 20.0 || r.ai[1] > (num725 - 20) as f32 {
                    r.ai[1] += 2.0 * (num720 - 1.0) / 3.0;
                    r.local_ai[0] = 1.0;
                } else {
                    r.ai[1] += 1.0 * (num720 - 1.0) / 2.0;
                    r.local_ai[0] = 0.0;
                }
                if r.ai[1] >= num725 as f32 {
                    target_closest(r, ctx, true)?;
                    r.ai[1] = 0.0;
                    let (cx, cy) = r.center();
                    let (vx83, vy83) = (cx, cy + 10.0 * r.scale);
                    let (vx, vy) = aim(&player(ctx, r.target), vx83, vy83, 8.0);
                    if input.net_mode != 1 {
                        let c = proj(&input, vx83, vy83, vx, vy, 258, 18, 0.0, 0.0, 0.0);
                        return yld(state, PH_TAIL, c);
                    }
                }
                return goto(state, PH_TAIL);
            } else if r.ai[0] == 1.0 {
                target_closest(r, ctx, true)?;
                let p = player(ctx, r.target);
                let (cx, cy) = r.center();
                let (mut v84x, v84y) = (cx, cy + 10.0 * r.scale);
                if p.center().0 < cx - r.width as f32 {
                    r.local_ai[1] = -1.0;
                    v84x -= 40.0 * r.scale;
                } else if p.center().0 > cx + r.width as f32 {
                    r.local_ai[1] = 1.0;
                    v84x += 40.0 * r.scale;
                } else {
                    r.local_ai[1] = 0.0;
                }
                let num733 = (num720 + 3.0) / 4.0;
                r.ai[1] += num733;
                if (r.life as f64) < r.life_max as f64 * 0.4 {
                    r.ai[1] += num733;
                }
                if (r.life as f64) < r.life_max as f64 * 0.2 {
                    r.ai[1] += num733;
                }
                let num734 = 300;
                r.local_ai[0] = if r.ai[1] < 20.0 || r.ai[1] > (num734 - 20) as f32 { 1.0 } else { 0.0 };
                if r.ai[1] >= num734 as f32 {
                    target_closest(r, ctx, true)?;
                    r.ai[1] = 0.0;
                    let (vx, vy) = aim(&player(ctx, r.target), v84x, v84y, 8.0);
                    if input.net_mode != 1 {
                        let c = proj(&input, v84x, v84y, vx, vy, 258, 24, 0.0, 0.0, 0.0);
                        return yld(state, PH_LASERS, c);
                    }
                }
                return goto(state, PH_LASERS);
            }
            goto(state, PH_TAIL)
        }
        PH_LASERS => {
            let num720 = state.scratch_f[0];
            let num733 = (num720 + 3.0) / 4.0;
            let r = &mut state.record;
            if state.extra[0] == 0 {
                r.ai[2] += num733;
                if r.life < r.life_max / 3 {
                    r.ai[2] += num733;
                }
                if r.life < r.life_max / 4 {
                    r.ai[2] += num733;
                }
                if r.life < r.life_max / 5 {
                    r.ai[2] += num733;
                }
                let p = player(ctx, r.target);
                let (cx, cy) = r.center();
                let (pcx, pcy) = p.center();
                if !can_hit_points(cx, cy, 1, 1, pcx, pcy, 1, 1)? {
                    r.ai[2] += 4.0;
                }
                if !(r.ai[2] > (60 + nmax(rng, 600)?) as f32) {
                    return goto(state, PH_TAIL);
                }
                r.ai[2] = 0.0;
                state.extra[0] = 1;
            }
            // One laser per pass: localAI[1] == 0 fires both eyes (k = 1, 2), otherwise the one eye (k = 1 only).
            let k = state.extra[0];
            let r = &state.record;
            let both = r.local_ai[1] == 0.0;
            if k > if both { 2 } else { 1 } {
                state.extra[0] = 0;
                return goto(state, PH_TAIL);
            }
            state.extra[0] = k + 1;
            let (cx, cy) = r.center();
            let (mut x, mut y) = (cx, cy - 22.0 * r.scale);
            let speed;
            if both {
                if k == 1 {
                    x -= 18.0 * r.scale;
                } else {
                    x += 18.0 * r.scale;
                }
                speed = 11.0;
            } else {
                if r.local_ai[1] == -1.0 {
                    x -= 30.0 * r.scale;
                } else if r.local_ai[1] == 1.0 {
                    x += 30.0 * r.scale;
                }
                speed = 12.0;
            }
            let (vx, vy) = aim(&player(ctx, r.target), x, y, speed);
            x += vx * 3.0;
            y += vy * 3.0;
            if input.net_mode != 1 {
                return yld(state, PH_LASERS, svc(S_LASER, &[], &[x, y, vx, vy]));
            }
            goto(state, PH_LASERS)
        }
        PH_TAIL => {
            let r = &mut state.record;
            r.ai[0] = if r.life < r.life_max / 2 { 1.0 } else { 0.0 };
            done(state)
        }
        PH_KILLED => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn follows_the_body_and_dies_without_one() {
        let (ps, mut ns) = world(1100.0, 1000.0);
        ns[3] = NpcPeer { active: 1, index: 3, npc_type: 245, position_x: 1000.0, position_y: 1200.0, width: 98, height: 92, ..NpcPeer::default() };
        let r = npc(46, 246, 1000.0, 1000.0, 46, 60);
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let (r2, cs) = run(46, r, input, &ps, &ns, 1, |_, _| NpcHostResult { float_value: 1.0, int_value: 3, ..NpcHostResult::default() });
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_START)]);
        assert!({ r2.velocity_y } > 0.0, "pulled down to the body");
        assert_eq!({ r2.ai }[1], 1.0);
        let (_, cs) = run(46, r, input, &ps, &ns, 1, |_, _| NpcHostResult { float_value: 1.0, int_value: -1, ..NpcHostResult::default() });
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_START), (NPC_CMD_STRIKE_NPC, 0)]);
    }
}
