//! NPC AI style 99 (pristine NPC.cs 40356, the inline `aiStyle == 99` block): falling NPCs that burst a few ticks
//! after landing; type 519 also trails fire dust.
//!
//! Phases:
//!   0  landing, the burst countdown and the fall natively. On the fifth burst tick presentation 9900 (HitEffect)
//!      -> 1; type 519 in flight: presentation 9901 (its dust, every draw in C#) -> 2.
//!   1  `active = false`; done.
//!   2  done.
//!
//! Ids:
//!   presentation 9900  `HitEffect(i1, f0)` (here `HitEffect(0, 9999.0)`).
//!   presentation 9901  type 519's dust: i1 = 1 also the 13-dust first-tick burst (localAI[0] was 0), then the
//!                      three `Main.rand.Next(3) < 2` dusts (draws in C#).

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_HIT_EFFECT: i32 = npc_family_id(99, 0);
pub const P_DUST_519: i32 = npc_family_id(99, 1);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, _ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| match state.phase {
        0 => {
            let r = &mut state.record;
            if r.velocity_y == 0.0 && r.ai[0] == 0.0 {
                r.ai[0] = 1.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
                return finish(state);
            }
            if r.ai[0] == 1.0 {
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.position_x = r.old_position_x;
                r.position_y = r.old_position_y;
                r.ai[1] += 1.0;
                if r.ai[1] >= 5.0 {
                    return yield_to(state, 1, pres(P_HIT_EFFECT).i(1, 0).f(0, 9999.0));
                }
                return finish(state);
            }
            r.velocity_y += 0.2;
            if r.velocity_y > 12.0 {
                r.velocity_y = 12.0;
            }
            r.rotation = to_rotation(r.velocity_x, r.velocity_y) - std::f32::consts::PI / 2.0;
            if r.npc_type != 519 {
                return finish(state);
            }
            let first = r.local_ai[0] == 0.0;
            if first {
                r.local_ai[0] = 1.0;
            }
            yield_to(state, 2, pres(P_DUST_519).i(1, first as i32))
        }
        1 => {
            state.record.active = 0;
            finish(state)
        }
        2 => finish(state),
        _ => Err(NPC_ERR_BAD_STATE),
    })
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn falls_lands_and_bursts() {
        let t = world();
        let mut r = npc(99, 519);
        r.velocity_y = 3.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_DUST_519)]);
        assert_eq!({ cs[0].ints }[1], 1);
        assert!(({ out.velocity_y } - 3.2).abs() < 1e-6);
        assert_eq!({ out.local_ai }[0], 1.0);
        let mut r = out;
        r.velocity_y = 0.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(cs.is_empty());
        assert_eq!({ out.ai }[0], 1.0);
        let mut r = out;
        r.ai[1] = 4.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_HIT_EFFECT)]);
        assert_eq!({ out.active }, 0);
    }
}
