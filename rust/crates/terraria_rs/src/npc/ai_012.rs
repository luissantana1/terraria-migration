//! NPC AI style 12, Skeletron's hands (pristine NPC.cs `if (aiStyle == 12)`, ~22407), as a phase machine over the
//! shared pump (npc.rs).
//!
//! Native: the whole simulation. Host: the head's peer row is refreshed first (the head usually updated earlier in the
//! tick, so the per-tick table is a tick behind), and `HitEffect` when the head is gone. C# side:
//! csharp/common/PortDiag/NpcStyle12.cs.
//!
//! This file also hosts `kit` (npc/ai_012/kit.rs), the plumbing shared by the same porter's styles.

use super::*;

pub(crate) mod kit;
use kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: `HitEffect()`.
pub const P_HIT_EFFECT: i32 = npc_family_id(12, 0);
/// Service: repack the peer row of NPC i1 from `Main.npc` (no answer).
pub const S_REFRESH_PEER: i32 = npc_family_id(12, 0);

const PH_REFRESHED: u16 = 1;
const PH_KILLED: u16 = 2;
const PH_MAIN: u16 = 3;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

/// `NPC.RedHatSkeletronAdjustmentsEnabled`.
fn red_hat(r: &NpcRecord) -> bool {
    let (t, ai3, lai3) = (r.npc_type, r.ai[3], r.local_ai[3]);
    (t == 35 && ai3 == 1.0) || (t == 36 && lai3 == 1.0) || (t == 32 && lai3 == 1.0) || (t == 33 && ai3 == 1.0)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            let r = &mut state.record;
            r.sprite_direction = -(r.ai[0] as i32);
            let head = r.ai[1] as i32;
            yld(state, PH_REFRESHED, svc(S_REFRESH_PEER, &[head], &[]))
        }
        PH_REFRESHED => {
            let head = peer(ctx, state.record.ai[1] as i32);
            if head.active == 0 || head.ai_style != 11 {
                let r = &mut state.record;
                r.ai[2] += 10.0;
                if r.ai[2] > 50.0 || state.input.net_mode != 2 {
                    r.life = -1;
                    return yld(state, PH_KILLED, pres(P_HIT_EFFECT, &[], &[]));
                }
            } else {
                state.record.local_ai[3] = head.ai[3];
            }
            goto(state, PH_MAIN)
        }
        PH_KILLED => {
            state.record.active = 0;
            goto(state, PH_MAIN)
        }
        PH_MAIN => {
            main(state, ctx)?;
            done(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// Approach `(tx, ty)`-relative bands: the velocity nudges of the idle and expert-idle blocks.
fn nudge_y(r: &mut NpcRecord, above: bool, below: bool, accel: f32, cap: f32) {
    if above {
        if r.velocity_y > 0.0 {
            r.velocity_y *= 0.96;
        }
        r.velocity_y -= accel;
        if r.velocity_y > cap {
            r.velocity_y = cap;
        }
    } else if below {
        if r.velocity_y < 0.0 {
            r.velocity_y *= 0.96;
        }
        r.velocity_y += accel;
        if r.velocity_y < -cap {
            r.velocity_y = -cap;
        }
    }
}

fn nudge_x(r: &mut NpcRecord, head: &NpcPeer, offset: f32, accel: f32) {
    let hx = head.position_x + (head.width / 2) as f32 - offset * r.ai[0];
    if r.position_x + (r.width / 2) as f32 > hx {
        if r.velocity_x > 0.0 {
            r.velocity_x *= 0.96;
        }
        r.velocity_x -= accel;
        if r.velocity_x > 8.0 {
            r.velocity_x = 8.0;
        }
    }
    let hx = head.position_x + (head.width / 2) as f32 - offset * r.ai[0];
    if r.position_x + ((r.width / 2) as f32) < hx {
        if r.velocity_x < 0.0 {
            r.velocity_x *= 0.96;
        }
        r.velocity_x += accel;
        if r.velocity_x < -8.0 {
            r.velocity_x = -8.0;
        }
    }
}

/// The idle-position rotation: `atan2` towards the rest point below the head, + 1.57.
fn rest_rotation(r: &mut NpcRecord, head: &NpcPeer) {
    let cx = r.position_x + r.width as f32 * 0.5;
    let cy = r.position_y + r.height as f32 * 0.5;
    let dx = head.position_x + (head.width / 2) as f32 - 200.0 * r.ai[0] - cx;
    let dy = head.position_y + 230.0 - cy;
    r.rotation = ((dy as f64).atan2(dx as f64) as f32) + 1.57;
}

/// Aim at the target's centre with `speed / length`.
fn lunge(r: &mut NpcRecord, ctx: &NpcContext, speed: f32) {
    let p = player(ctx, r.target);
    let cx = r.position_x + r.width as f32 * 0.5;
    let cy = r.position_y + r.height as f32 * 0.5;
    let dx = p.position_x + (p.width / 2) as f32 - cx;
    let dy = p.position_y + (p.height / 2) as f32 - cy;
    let l = len(dx, dy).max(0.01);
    let k = speed / l;
    r.velocity_x = dx * k;
    r.velocity_y = dy * k;
    r.net_update = 1;
}

fn main(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let r = &mut state.record;
    let flag22 = red_hat(r);
    if flag22 {
        r.damage = (r.def_damage as f32 * 1.3) as i32;
    }
    let head = peer(ctx, r.ai[1] as i32);
    let a2 = r.ai[2];
    if a2 == 0.0 || a2 == 3.0 {
        if head.ai[1] == 3.0 {
            encourage_despawn(r, 10);
        }
        if head.ai[1] != 0.0 && !flag22 {
            let hy = head.position_y - 100.0;
            nudge_y(r, r.position_y > hy, r.position_y < hy, 0.07, 6.0);
            nudge_x(r, &head, 120.0, 0.1);
        } else {
            r.ai[3] += 1.0;
            if flag22 {
                r.ai[3] += 1.0;
            }
            if expert {
                r.ai[3] += 0.5;
            }
            if r.ai[3] >= 300.0 {
                r.ai[2] += 1.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            let hy = head.position_y + 230.0;
            if expert {
                nudge_y(r, r.position_y > hy, r.position_y < hy, 0.04, 3.0);
                nudge_x(r, &head, 200.0, 0.07);
            }
            nudge_y(r, r.position_y > hy, r.position_y < hy, 0.04, 3.0);
            nudge_x(r, &head, 200.0, 0.07);
        }
        rest_rotation(r, &head);
    } else if a2 == 1.0 {
        rest_rotation(r, &head);
        r.velocity_x *= 0.95;
        r.velocity_y -= 0.1;
        if flag22 {
            let cap = 15.0f32;
            r.velocity_y -= 0.09;
            if r.velocity_y < 0.0 - cap {
                r.velocity_y = 0.0 - cap;
            }
        } else if expert {
            r.velocity_y -= 0.06;
            if r.velocity_y < -13.0 {
                r.velocity_y = -13.0;
            }
        } else if r.velocity_y < -8.0 {
            r.velocity_y = -8.0;
        }
        if r.position_y < head.position_y - 200.0 {
            target_closest(r, ctx, true)?;
            r.ai[2] = 2.0;
            lunge(r, ctx, if flag22 { 24.0 } else if !expert { 18.0 } else { 21.0 });
        }
    } else if a2 == 2.0 {
        let p = player(ctx, r.target);
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let dot = r.velocity_x * (pcx - cx) + r.velocity_y * (pcy - cy);
        if r.position_y > p.position_y || dot <= 0.0 || len(cx - p.position_x, cy - p.position_y) > 2000.0 || r.velocity_y < 0.0 {
            r.ai[2] = 3.0;
        }
    } else if a2 == 4.0 {
        rest_rotation(r, &head);
        r.velocity_y *= 0.95;
        r.velocity_x += 0.1 * (0.0 - r.ai[0]);
        if flag22 {
            let cap = 15.0f32;
            r.velocity_x += 0.1 * (0.0 - r.ai[0]);
            if r.velocity_x < 0.0 - cap {
                r.velocity_x = 0.0 - cap;
            } else if r.velocity_x > cap {
                r.velocity_x = cap;
            }
        } else if expert {
            r.velocity_x += 0.07 * (0.0 - r.ai[0]);
            if r.velocity_x < -12.0 {
                r.velocity_x = -12.0;
            } else if r.velocity_x > 12.0 {
                r.velocity_x = 12.0;
            }
        } else if r.velocity_x < -8.0 {
            r.velocity_x = -8.0;
        } else if r.velocity_x > 8.0 {
            r.velocity_x = 8.0;
        }
        let mx = r.position_x + (r.width / 2) as f32;
        let hx = head.position_x + (head.width / 2) as f32;
        if mx < hx - 500.0 || mx > hx + 500.0 {
            target_closest(r, ctx, true)?;
            r.ai[2] = 5.0;
            lunge(r, ctx, if flag22 { 25.0 } else if !expert { 17.0 } else { 22.0 });
        }
    } else if a2 == 5.0 {
        let p = player(ctx, r.target);
        let mx = r.position_x + (r.width / 2) as f32;
        let px = p.position_x + (p.width / 2) as f32;
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let dot = r.velocity_x * (pcx - cx) + r.velocity_y * (pcy - cy);
        if (r.velocity_x > 0.0 && mx > px) || (r.velocity_x < 0.0 && mx < px) || dot <= 0.0 || len(cx - p.position_x, cy - p.position_y) > 2000.0 {
            r.ai[2] = 0.0;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::kit::test_support::*;
    use super::*;

    fn hand() -> NpcRecord {
        let mut r = record(12, 36);
        r.ai = [-1.0, 7.0, 0.0, 0.0];
        r
    }

    #[test]
    fn idle_hand_follows_the_head_and_counts() {
        let (ps, mut ns) = kit_tables();
        ns[7] = NpcPeer { active: 1, ai_style: 11, npc_type: 35, position_x: 1000.0, position_y: 700.0, width: 80, height: 102, ..ns[7] };
        let input = NpcAiInput::default();
        let (r, cs) = run(12, hand(), input, &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH_PEER)]);
        assert_eq!({ cs[0].ints }[1], 7);
        assert_eq!({ r.ai }[3], 1.0);
        assert_eq!({ r.sprite_direction }, 1);
        assert!({ r.velocity_y } < 0.0, "below the rest point: rises");
        assert!({ r.rotation } != 0.0);
    }

    #[test]
    fn orphan_hand_dies_with_hit_effect() {
        let (ps, ns) = kit_tables();
        let input = NpcAiInput::default();
        let (r, cs) = run(12, hand(), input, &ps, &ns, 2, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH_PEER), (NPC_CMD_PRESENTATION, P_HIT_EFFECT)]);
        assert_eq!(({ r.active }, { r.life }), (0, -1));
    }

    #[test]
    fn swipe_lunges_at_the_target() {
        let (ps, mut ns) = kit_tables();
        ns[7] = NpcPeer { active: 1, ai_style: 11, position_x: 1000.0, position_y: 1300.0, width: 80, height: 102, ..ns[7] };
        let mut h = hand();
        h.ai[2] = 1.0;
        let (r, _) = run(12, h, NpcAiInput::default(), &ps, &ns, 3, advance, ok);
        assert_eq!({ r.ai }[2], 2.0);
        let v = len(r.velocity_x, r.velocity_y);
        assert!((v - 18.0).abs() < 0.01, "speed {v}");
    }
}
