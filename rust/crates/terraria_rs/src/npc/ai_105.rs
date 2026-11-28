//! NPC AI style 105, the Eternia Crystal (pristine NPC.cs `else if (aiStyle == 105)`, ~41170), as a phase machine over
//! the shared pump (npc.rs).
//!
//! Native: the timers, the bob/rise and fade. Host: the light, the arena setup (CheckArenaScore, the two stands, the
//! arena hitbox), and the win and loss sequences: their one-time starts (sound/report, resetting the stands, the
//! effect projectile) and their per-tick host tails (death-drama light, the swirl dusts with their draws, and at tick
//! 600 the invasion stop, `life = 0` and `checkDead`). The native writes of a tick come before its host tail, which
//! reads only the centre and the timer. C# side: csharp/common/PortDiag/NpcStyle105.cs.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: `Lighting.AddLight(Center, 1.3, 0.5, 1.5)`.
pub const P_LIGHT: i32 = npc_family_id(105, 0);
/// Service: the arena setup (two NPC 549 stands, `DD2Event.FindArenaHitbox`).
pub const S_ARENA: i32 = npc_family_id(105, 0);
/// Service: the win start (`ai[0] == 3`): tracked sound, stands reset, projectile 713.
pub const S_WIN_START: i32 = npc_family_id(105, 1);
/// Service: the win tick's host tail (light, end at 600, the dusts).
pub const S_WIN_TICK: i32 = npc_family_id(105, 2);
/// Service: the loss start (`ai[0] == 0`): stands reset, `ReportLoss`, projectile 672.
pub const S_LOSS_START: i32 = npc_family_id(105, 3);
/// Service: the loss tick's host tail (light, the dusts, end at 600 with the filters).
pub const S_LOSS_TICK: i32 = npc_family_id(105, 4);

const PH_BODY: u16 = 1;
const PH_WIN: u16 = 2;
const PH_LOSS: u16 = 3;
const PH_DONE: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, _ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            if state.record.alpha == 0 {
                return yld(state, PH_BODY, pres(P_LIGHT, &[], &[]));
            }
            goto(state, PH_BODY)
        }
        PH_BODY => {
            let r = &mut state.record;
            if r.ai[1] == 0.0 {
                if r.ai[0] > 0.0 {
                    r.ai[0] -= 1.0;
                }
                if r.ai[0] == 0.0 {
                    r.ai[0] = 180.0;
                    r.net_update = 1;
                    if r.local_ai[0] == 0.0 && input.net_mode != 1 {
                        r.local_ai[0] = 1.0;
                        return yld(state, PH_DONE, svc(S_ARENA, &[], &[]));
                    }
                }
                done(state)
            } else if r.ai[1] == 2.0 {
                r.dont_take_damage_from_hostiles = 1;
                r.life = r.life_max;
                if r.ai[0] == 3.0 {
                    return yld(state, PH_WIN, svc(S_WIN_START, &[], &[]));
                }
                goto(state, PH_WIN)
            } else if r.ai[1] == 1.0 {
                r.dont_take_damage_from_hostiles = 1;
                r.life = r.life_max;
                if r.ai[0] == 0.0 {
                    return yld(state, PH_LOSS, svc(S_LOSS_START, &[], &[]));
                }
                goto(state, PH_LOSS)
            } else {
                done(state)
            }
        }
        PH_WIN => {
            let r = &mut state.record;
            r.ai[0] += 1.0;
            r.no_gravity = 1;
            if r.ai[0] <= 120.0 {
                let t = r.ai[0] / 120.0;
                r.velocity_y = (((t * std::f32::consts::TAU) as f64).cos() as f32) * 0.25 - 0.25;
            } else {
                r.velocity_y = 0.0;
            }
            yld(state, PH_DONE, svc(S_WIN_TICK, &[], &[]))
        }
        PH_LOSS => {
            let r = &mut state.record;
            r.ai[0] += 1.0;
            let rise = 96.0f32;
            if r.ai[0] < rise {
                r.velocity_y = lerp(0.0, -1.0, r.ai[0] / rise);
            }
            if r.ai[0] >= rise {
                r.alpha += 50;
                if r.alpha > 255 {
                    r.alpha = 255;
                }
            }
            yld(state, PH_DONE, svc(S_LOSS_TICK, &[], &[]))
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
    fn crystal_idles_then_sets_up_the_arena() {
        let (ps, ns) = kit_tables();
        let mut r = record(105, 548);
        r.ai[0] = 1.0;
        let (out, cs) = run(105, r, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_LIGHT), (NPC_CMD_SERVICE, S_ARENA)]);
        assert_eq!(({ out.ai }[0], { out.local_ai }[0]), (180.0, 1.0));
    }

    #[test]
    fn crystal_win_bobs() {
        let (ps, ns) = kit_tables();
        let mut r = record(105, 548);
        r.ai = [3.0, 2.0, 0.0, 0.0];
        r.alpha = 255;
        let (out, cs) = run(105, r, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_WIN_START), (NPC_CMD_SERVICE, S_WIN_TICK)]);
        assert_eq!({ out.ai }[0], 4.0);
        assert!({ out.velocity_y } < 0.0);
    }
}
