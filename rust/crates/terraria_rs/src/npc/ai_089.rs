//! NPC AI style 89: the mothron egg (pristine NPC.cs 38764).
//!
//! Phases:
//!   0  roll and timer; at the hatch time service 8900 (`Transform(479)`) -> 1, else 1 inline.
//!   1  the hop near hatching; done.
//!
//! Ids: service 8900 `Transform(i1)`.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_TRANSFORM: i32 = npc_family_id(89, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn hatch_time(input: &NpcAiInput) -> i32 {
    if input.expert_mode != 0 {
        600
    } else {
        900
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, _ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let num1330 = hatch_time(&input);
    match state.phase {
        0 => {
            let r = &mut state.record;
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.9;
                r.rotation += r.velocity_x * 0.02;
            } else {
                r.velocity_x *= 0.99;
                r.rotation += r.velocity_x * 0.04;
            }
            if r.just_hit != 0 {
                r.ai[0] -= draw_range(rng, 10, 21)? as f32;
                if input.expert_mode == 0 {
                    r.ai[0] -= draw_range(rng, 10, 21)? as f32;
                }
            }
            r.ai[0] += 1.0;
            if r.ai[0] >= num1330 as f32 {
                return wait(state, 1, svc(S_TRANSFORM, &[479], &[]));
            }
            goto(state, 2)
        }
        1 | 2 => {
            if state.phase == 1 {
                answer(host)?;
            }
            let r = &mut state.record;
            if input.net_mode != 1 && r.velocity_y == 0.0 && (r.velocity_x.abs() as f64) < 0.2 && (r.ai[0] as f64) >= num1330 as f64 * 0.75 {
                let mut num1331 = r.ai[0] - num1330 as f32 * 0.75;
                num1331 /= num1330 as f32 * 0.25;
                if (draw_range(rng, -10, 120)? as f32) < num1331 * 100.0 {
                    r.velocity_y -= draw_range(rng, 20, 40)? as f32 * 0.025;
                    r.velocity_x += draw_range(rng, -20, 20)? as f32 * 0.025;
                    let m = 1.0 + num1331 * 2.0;
                    r.velocity_x *= m;
                    r.velocity_y *= m;
                    r.net_update = 1;
                }
            }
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
    fn counts_up_and_transforms() {
        let (ps, ns) = world();
        let mut n = npc(89, 478);
        n.ai[0] = 10.0;
        let (r, cs) = run(advance, n, input(), &ps, &ns, 1, ok).unwrap();
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], 11.0);
        n.ai[0] = 899.0;
        let (r, cs) = run(advance, n, input(), &ps, &ns, 1, |_, rec| {
            rec.npc_type = 479;
            NpcHostResult::default()
        })
        .unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_TRANSFORM)]);
        assert_eq!({ r.npc_type }, 479);
    }
}
