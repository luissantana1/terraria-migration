//! NPC AI style 49, the angry nimbus (pristine NPC.cs `else if (aiStyle == 49)`, ~31853), as a phase machine over the
//! shared pump (npc.rs).
//!
//! Native: everything but the rain projectile spawn (a SPAWN_PROJECTILE command). No presentation or service ids.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

const PH_DONE: u16 = 1;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            let input = state.input;
            let r = &mut state.record;
            r.no_gravity = 1;
            target_closest(r, ctx, true)?;
            let (speed, acc) = (4.0f32, 0.25f32);
            let p = player(ctx, r.target);
            let (cx, cy) = r.center();
            let (pcx, pcy) = p.center();
            let mut dx = pcx - cx;
            let mut dy = pcy - cy - 200.0;
            let mut d = len(dx, dy);
            if d < 20.0 {
                dx = r.velocity_x;
                dy = r.velocity_y;
            } else {
                d = speed / d;
                dx *= d;
                dy *= d;
            }
            if r.velocity_x < dx {
                r.velocity_x += acc;
                if r.velocity_x < 0.0 && dx > 0.0 {
                    r.velocity_x += acc * 2.0;
                }
            } else if r.velocity_x > dx {
                r.velocity_x -= acc;
                if r.velocity_x > 0.0 && dx < 0.0 {
                    r.velocity_x -= acc * 2.0;
                }
            }
            if r.velocity_y < dy {
                r.velocity_y += acc;
                if r.velocity_y < 0.0 && dy > 0.0 {
                    r.velocity_y += acc * 2.0;
                }
            } else if r.velocity_y > dy {
                r.velocity_y -= acc;
                if r.velocity_y > 0.0 && dy < 0.0 {
                    r.velocity_y -= acc * 2.0;
                }
            }
            if r.position_x + r.width as f32 > p.position_x
                && r.position_x < p.position_x + p.width as f32
                && r.position_y + (r.height as f32) < p.position_y
                && can_hit_player(r, &p)?
                && input.net_mode != 1
            {
                r.ai[0] += 1.0;
                if r.ai[0] > 8.0 {
                    r.ai[0] = 0.0;
                    let x = (r.position_x + 10.0 + next_max(rng, r.width - 20)? as f32) as i32;
                    let y = (r.position_y + r.height as f32 + 4.0) as i32;
                    return yld(state, PH_DONE, proj(x as f32, y as f32, 0.0, 5.0, 264, 20, 0.0, input.my_player, 0.0, 0.0));
                }
            }
            done(state)
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    #[test]
    fn nimbus_drifts_above_the_player() {
        let (ps, ns) = kit_tables();
        let (r, cs) = run(49, record(49, 250), NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert!(cs.is_empty());
        assert_eq!({ r.velocity_x }, -0.25);
        assert_eq!({ r.velocity_y }, -0.25);
        assert_eq!({ r.no_gravity }, 1);
    }
}
