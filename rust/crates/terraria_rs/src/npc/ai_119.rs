//! NPC AI style 119, `NPC.AI_119_Dandelion` (pristine NPC.cs 47558): the dandelion (type 628), which shoots seeds
//! downwind at players.
//!
//! Phases:
//!   0  service 11900 (the windy-day despawn clamp, `TargetClosestDownwindFromNPC(600)` and the target probe) -> 1.
//!   1  the attack state machine natively; at localAI[1] == 40 the seed loop -> 2.
//!   2  one loop test (`i < 1 + Main.rand.Next(3)`, drawn per test as in pristine); a seed (SPAWN_PROJECTILE 836)
//!      -> 3, or the end of the loop (netUpdate); done.
//!   3  i++ -> 2.
//!
//! Ids:
//!   service 11900  float = `num` (target hitbox centre X - Center.X, 0 without a player target), bool = `flag`.
//! Scratch: extra[0] = loop index, scratch_f[0] = num.

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_DOWNWIND: i32 = npc_family_id(119, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, _ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, host| {
        let input = state.input;
        match state.phase {
            0 => yield_to(state, 1, svc(S_DOWNWIND)),
            1 => {
                let h = take(host)?;
                let num = h.float_value;
                let num2 = num.abs();
                let flag = h.bool_value != 0;
                let r = &mut state.record;
                if r.ai[0] == 1.0 {
                    r.local_ai[0] = 0.0;
                    if num2 < 500.0 {
                        r.local_ai[0] = 1.0;
                    }
                    if input.net_mode == 1 {
                        return finish(state);
                    }
                    if !flag {
                        r.ai[0] = 0.0;
                        r.net_update = 1;
                    } else {
                        if r.local_ai[0] != 1.0 {
                            return finish(state);
                        }
                        r.local_ai[1] += 1.0;
                        if r.local_ai[1] > 80.0 {
                            r.ai[0] = 0.0;
                            r.net_update = 1;
                        } else {
                            if r.local_ai[1] != 40.0 {
                                return finish(state);
                            }
                            state.extra[0] = 0;
                            state.scratch_f[0] = num;
                            return go(state, 2);
                        }
                    }
                } else if r.ai[0] == 0.0 {
                    r.local_ai[0] = 0.0;
                    r.local_ai[1] = 0.0;
                    if (input.net_mode != 1) & flag {
                        r.ai[0] = 1.0;
                        r.net_update = 1;
                    }
                }
                finish(state)
            }
            2 => {
                let i = state.extra[0];
                if i < 1 + d_max(rng, 3)? {
                    let num = state.scratch_f[0];
                    let num3 = if num > 0.0 { 1 } else { -1 };
                    let vx = (num3 * d_range(rng, -2, 10)?) as f32;
                    let vy = (10 + d_range(rng, -6, 6)?) as f32;
                    let mut v2x = 2.0 * num3 as f32;
                    let mut v2y = -2.0f32;
                    v2x += vx * 0.25;
                    v2y += vy * 0.25;
                    if v2y > -3.0 {
                        v2y = -3.0;
                    }
                    let r = &state.record;
                    let (cx, cy) = r.center();
                    let mut v3x = cx + vx;
                    let v3y = cy + vy;
                    v3x += (num3 * 6) as f32;
                    let c = proj(v3x, v3y, v2x, v2y, 836, 7, 1.0, input.my_player).f(5, 0.0).f(6, r.target as f32);
                    return yield_to(state, 3, c);
                }
                state.record.net_update = 1;
                finish(state)
            }
            3 => {
                state.extra[0] += 1;
                go(state, 2)
            }
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn shoots_one_to_three_seeds_at_forty() {
        let t = world();
        let mut r = npc(119, 628);
        r.ai[0] = 1.0;
        r.local_ai[1] = 39.0;
        r.target = 0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 9, |c, _| {
            if c.kind == NPC_CMD_SERVICE {
                NpcHostResult { float_value: 200.0, bool_value: 1, ..NpcHostResult::default() }
            } else {
                NpcHostResult::default()
            }
        });
        assert_eq!(ids(&cs)[0], (NPC_CMD_SERVICE, S_DOWNWIND));
        let shots = cs.iter().filter(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).count();
        assert!((1..=3).contains(&shots));
        assert!(cs[1..].iter().all(|c| c.ints[0] == 836 && c.floats[3] <= -3.0 && c.floats[2] > 0.0));
        assert_eq!({ out.local_ai }[1], 40.0);
        assert_eq!({ out.net_update }, 1);
    }
}
