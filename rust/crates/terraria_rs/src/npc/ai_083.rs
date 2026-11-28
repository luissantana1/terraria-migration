//! NPC AI style 83, the Lunatic Cultist ritual (pristine NPC.cs `else if (aiStyle == 83)`, ~37150): the ritual
//! controller (type 437) and the devotees (type 438), as a phase machine over the shared pump (npc.rs).
//!
//! Native: the counters, the devotees' facing and damping. Host: the controller is mostly world work, so its blocks
//! are services run in C# in pristine order (the floor check and the four spawns, waking the archers, the tablet check
//! with its draw, spawn and `TabletDestroyed`, the death burst and the periodic sparks with their draws), plus the
//! light and `HitEffect`. The devotee refreshes its controller's peer row and raises the alarm (`localAI[0] = 1` on the
//! controller) through a service. C# side: csharp/common/PortDiag/NpcStyle83.cs.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: `HitEffect()`.
pub const P_HIT_EFFECT: i32 = npc_family_id(83, 0);
/// Presentation: the controller's light.
pub const P_LIGHT: i32 = npc_family_id(83, 1);
/// Service: `CultistRitual.CheckFloor` and the four spawns; bool = false when the floor failed (the controller then
/// died: life 0, HitEffect, inactive).
pub const S_SETUP: i32 = npc_family_id(83, 0);
/// Service: the `localAI[0] == 1` wake-up of the archers and devotees (`localAI[0] = 2` is written natively first).
pub const S_WAKE: i32 = npc_family_id(83, 1);
/// Service: the `ai[0] != -1` check of the four helpers; when all are gone, the tablet phase (draw, tile scan, NPC 439,
/// `TabletDestroyed`).
pub const S_TABLETS: i32 = npc_family_id(83, 2);
/// Service: the `ai[3] > 300` end: `HitEffect(0, 9999)`, inactive, and on servers/singleplayer the projectile burst.
pub const S_END: i32 = npc_family_id(83, 3);
/// Service: one periodic spark projectile (draws in C#).
pub const S_SPARK: i32 = npc_family_id(83, 4);
/// Service: repack the peer row of NPC i1.
pub const S_REFRESH_PEER: i32 = npc_family_id(83, 5);
/// Service: `if (Main.npc[i1].localAI[0] == 0) Main.npc[i1].localAI[0] = 1`.
pub const S_ALARM: i32 = npc_family_id(83, 6);

const PH_437_SETUP: u16 = 1;
const PH_437_WAKE: u16 = 2;
const PH_437_TABLETS: u16 = 3;
const PH_437_END: u16 = 4;
const PH_437_LIGHT: u16 = 5;
const PH_438_MAIN: u16 = 10;
const PH_438_ALARM: u16 = 11;
const PH_438_TAIL: u16 = 12;
const PH_KILLED: u16 = 13;
const PH_DONE: u16 = 14;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let client = input.net_mode == 1;
    match state.phase {
        0 => match state.record.npc_type {
            437 => {
                let r = &mut state.record;
                if r.local_ai[3] == 0.0 && !client {
                    r.local_ai[3] = 1.0;
                    r.net_update = 1;
                    return yld(state, PH_437_SETUP, svc(S_SETUP, &[], &[]));
                }
                goto(state, PH_437_WAKE)
            }
            438 => {
                let r = &mut state.record;
                r.velocity_x *= 0.93;
                if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
                    r.velocity_x = 0.0;
                }
                let leader = (0.0 - r.ai[3] - 1.0) as i32;
                if leader == -1 {
                    r.life = 0;
                    return yld(state, PH_KILLED, pres(P_HIT_EFFECT, &[], &[]));
                }
                yld(state, PH_438_MAIN, svc(S_REFRESH_PEER, &[leader], &[]))
            }
            _ => done(state),
        },
        PH_437_SETUP => {
            if answer(host)?.bool_value == 0 {
                return done(state);
            }
            goto(state, PH_437_WAKE)
        }
        PH_437_WAKE => {
            let r = &mut state.record;
            if r.local_ai[0] == 1.0 && !client {
                r.local_ai[0] = 2.0;
                return yld(state, PH_437_TABLETS, svc(S_WAKE, &[], &[]));
            }
            goto(state, PH_437_TABLETS)
        }
        PH_437_TABLETS => {
            if state.record.ai[0] != -1.0 && !client {
                return yld(state, PH_437_END, svc(S_TABLETS, &[], &[]));
            }
            goto(state, PH_437_END)
        }
        PH_437_END => {
            let r = &mut state.record;
            if r.ai[0] == -1.0 {
                r.ai[3] += 1.0;
                if r.ai[3] > 300.0 {
                    r.life = 0;
                    return yld(state, PH_437_LIGHT, svc(S_END, &[], &[]));
                } else if r.ai[3] % 10.0 == 1.0 && r.ai[3] > 120.0 && !client {
                    return yld(state, PH_437_LIGHT, svc(S_SPARK, &[], &[]));
                }
            }
            goto(state, PH_437_LIGHT)
        }
        PH_437_LIGHT => yld(state, PH_DONE, pres(P_LIGHT, &[], &[])),
        PH_438_MAIN => {
            let r = &mut state.record;
            let leader = (0.0 - r.ai[3] - 1.0) as i32;
            let (lcx, _) = peer(ctx, leader).center();
            let (cx, _) = r.center();
            let d = lcx - cx;
            let sign = if d > 0.0 {
                1
            } else if d < 0.0 {
                -1
            } else {
                0
            };
            if sign != r.direction {
                r.velocity_x = 0.0;
                r.sprite_direction = sign;
                r.direction = sign;
                r.net_update = 1;
            }
            if r.just_hit != 0 && !client {
                return yld(state, PH_438_TAIL, svc(S_ALARM, &[leader], &[]));
            }
            goto(state, PH_438_TAIL)
        }
        PH_438_TAIL => {
            let r = &mut state.record;
            r.ai[0] += 1.0;
            if r.ai[0] >= 300.0 {
                r.ai[0] = 0.0;
                r.net_update = 1;
            }
            done(state)
        }
        PH_KILLED => {
            state.record.active = 0;
            done(state)
        }
        PH_DONE | PH_438_ALARM => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    #[test]
    fn controller_setup_then_light() {
        let (ps, ns) = kit_tables();
        let r = record(83, 437);
        let (r, cs) = run(83, r, NpcAiInput::default(), &ps, &ns, 1, advance, |c, _| NpcHostResult { bool_value: (c.ints[0] == S_SETUP) as u8, ..NpcHostResult::default() });
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_SETUP), (NPC_CMD_SERVICE, S_TABLETS), (NPC_CMD_PRESENTATION, P_LIGHT)]);
        assert_eq!({ r.local_ai }[3], 1.0);
    }

    #[test]
    fn devotee_faces_its_leader_and_counts() {
        let (ps, mut ns) = kit_tables();
        ns[4] = NpcPeer { active: 1, npc_type: 437, position_x: 900.0, position_y: 1000.0, width: 40, height: 40, ..ns[4] };
        let mut r = record(83, 438);
        r.ai[3] = -5.0;
        r.just_hit = 1;
        let (r, cs) = run(83, r, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH_PEER), (NPC_CMD_SERVICE, S_ALARM)]);
        assert_eq!(({ r.direction }, { r.sprite_direction }), (-1, -1));
        assert_eq!({ r.ai }[0], 1.0);
    }
}
