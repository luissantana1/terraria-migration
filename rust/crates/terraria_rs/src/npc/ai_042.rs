//! NPC AI style 42 (pristine NPC.cs 30381, the inline `aiStyle == 42` block): the lost girl (type 195), who turns into
//! a nymph (196) when a player comes close or she is disturbed.
//!
//! Phases:
//!   0  TargetClosest and the wake check natively; at the end of the countdown service 4200 (Transform) -> 1.
//!   1  done.
//!
//! Ids:
//!   service 4200  `Transform(196)` (the record is repacked after it).

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_TRANSFORM: i32 = npc_family_id(42, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| match state.phase {
        0 => {
            let r = &mut state.record;
            target_closest(r, ctx, true)?;
            if r.ai[0] == 0.0 {
                if r.target >= 0 {
                    let p = player_at(ctx, r.target)?;
                    let vx = r.position_x + r.width as f32 * 0.5;
                    let vy = r.position_y + r.height as f32 * 0.5;
                    let num654 = p.position_x + p.width as f32 * 0.5 - vx;
                    let num655 = p.position_y - vy;
                    let num656 = len(num654, num655);
                    if num656 < 200.0 && can_hit_player(r, &p)? {
                        r.ai[0] = 1.0;
                    }
                }
                if r.velocity_x != 0.0 || r.velocity_y < 0.0 || r.velocity_y > 2.0 || r.life != r.life_max {
                    r.ai[0] = 1.0;
                }
            } else {
                r.ai[0] += 1.0;
                if r.ai[0] >= 21.0 {
                    r.ai[0] = 21.0;
                    return yield_to(state, 1, svc(S_TRANSFORM).i(1, 196));
                }
            }
            finish(state)
        }
        1 => finish(state),
        _ => Err(NPC_ERR_BAD_STATE),
    })
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn hurt_girl_wakes_and_transforms_after_the_countdown() {
        let t = world();
        let mut r = npc(42, 195);
        r.life = 50;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(cs.is_empty());
        assert_eq!({ out.ai }[0], 1.0);
        let mut r = out;
        r.ai[0] = 20.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_TRANSFORM)]);
        assert_eq!({ out.ai }[0], 21.0);
    }
}
