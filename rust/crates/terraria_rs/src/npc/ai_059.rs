//! NPC AI style 59 (pristine NPC.cs 33516, inline in `AI()`): the Pumpking's scythe hands (type 328 family), attached
//! to their aiStyle 58 body `Main.npc[ai[1]]`.
//!
//! Phases:
//!   0  repack the body's peer row (service 5900; the table is from the start of the tick) -> 1.
//!   1  body gone: velocity, then (not a client) `life = -1` and the death service 5901 -> done. Otherwise the
//!      flaming scythe shot (SPAWN_PROJECTILE 329) when the body's ai[3] == 2 -> 2.
//!   2  daytime fall, or the swing / grab state machine (ai[2] 0..5) against the body and the target.
//!
//! Ids: service 5900 `PackPeer(Main.npc[i1])`; service 5901 `HitEffect(); checkDead(); active = false;` and
//! `SendData(28)` on a server.

use super::ai_006::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_REFRESH_PEER: i32 = npc_family_id(59, 0);
pub const S_DIE: i32 = npc_family_id(59, 1);

const PH_START: u16 = 0;
const PH_MAIN: u16 = 1;
const PH_MOVE: u16 = 2;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn body_index(r: &NpcRecord) -> i32 {
    r.ai[1].clamp(0.0, (NPC_SLOTS - 1) as f32) as i32
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            let i = body_index(&state.record);
            yield_cmd(state, PH_MAIN, service(S_REFRESH_PEER, &[i], &[]))
        }
        PH_MAIN => {
            let n = *ctx.npc(body_index(&state.record)).ok_or(NPC_ERR_TABLE)?;
            let r = &mut state.record;
            let num937 = r.ai[0] as i32;
            r.sprite_direction = -num937;
            if n.active == 0 || n.ai_style != 58 {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
                if input.net_mode != 1 {
                    r.life = -1;
                    return yield_cmd(state, PH_FINISH, service(S_DIE, &[], &[]));
                }
                return finish(state);
            }
            if input.net_mode != 1 && n.ai[3] == 2.0 {
                r.local_ai[1] += 1.0;
                if r.local_ai[1] > 90.0 {
                    r.local_ai[1] = 0.0;
                    let num938 = 0.01f32;
                    let (cx, cy) = r.center();
                    let (vx, vy) = (cx, cy + 30.0);
                    let p = target_player(r, ctx)?;
                    let mut num939 = p.center().0 - vx;
                    let mut num940 = p.position_y - vy;
                    let mut num941 = len(num939, num940).max(1.0);
                    num941 = num938 / num941;
                    num939 *= num941;
                    num940 *= num941;
                    let c = projectile(cx, cy, num939, num940, 329, 60, 0.0, input.my_player, [r.rotation, r.sprite_direction as f32, 0.0]);
                    return yield_cmd(state, PH_MOVE, c);
                }
            }
            goto(state, PH_MOVE)
        }
        PH_MOVE => {
            let n = *ctx.npc(body_index(&state.record)).ok_or(NPC_ERR_TABLE)?;
            movement(state, ctx, &n)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn movement(state: &mut NpcAiState, ctx: &NpcContext, n: &NpcPeer) -> Result<(), i32> {
    let input = state.input;
    let r = &mut state.record;
    let num937 = r.ai[0] as i32;
    let (ncx, ncy) = n.center();
    let n_top_y = n.position_y;
    if input.day_time != 0 {
        r.velocity_y += 0.3;
        r.velocity_x *= 0.9;
    } else if r.ai[2] == 0.0 || r.ai[2] == 3.0 {
        if n.ai[1] == 2.0 {
            encourage_despawn(r, 10);
        }
        r.ai[3] += 1.0;
        if r.ai[3] >= 180.0 {
            r.ai[2] += 1.0;
            r.ai[3] = 0.0;
            r.net_update = 1;
        }
        let (cx, cy) = r.center();
        let p = target_player(r, ctx)?;
        let (pcx, pcy) = p.center();
        let mut num943 = (pcx + ncx) / 2.0;
        let mut num944 = (pcy + ncy) / 2.0;
        num943 += (-170 * num937) as f32 - cx;
        num944 += 90.0 - cy;
        let num945 = (pcx - ncx).abs() + (pcy - ncy).abs();
        if num945 > 700.0 {
            num943 = ncx - (170 * num937) as f32 - cx;
            num944 = ncy + 90.0 - cy;
        }
        let mut num946 = len(num943, num944).max(1.0);
        let num947 = if num946 > 1000.0 {
            21
        } else if num946 > 800.0 {
            18
        } else if num946 > 600.0 {
            15
        } else if num946 > 400.0 {
            12
        } else if num946 > 200.0 {
            9
        } else {
            6
        };
        if num937 < 0 && cx > ncx {
            num943 -= 4.0;
        }
        if num937 > 0 && cx < ncx {
            num943 += 4.0;
        }
        num946 = num947 as f32 / num946;
        r.velocity_x = (r.velocity_x * 14.0 + num943 * num946) / 15.0;
        r.velocity_y = (r.velocity_y * 14.0 + num944 * num946) / 15.0;
        num946 = len(num943, num944).max(1.0);
        if num946 > 20.0 {
            r.rotation = atan2(num944, num943) + 1.57;
        }
    } else if r.ai[2] == 1.0 {
        let (cx, cy) = r.center();
        let num948 = ncx - (200 * num937) as f32 - cx;
        let num949 = n_top_y + 230.0 - cy;
        r.rotation = atan2(num949, num948) + 1.57;
        r.velocity_x *= 0.95;
        r.velocity_y -= 0.3;
        if r.velocity_y < -14.0 {
            r.velocity_y = -14.0;
        }
        if r.position_y < n_top_y - 200.0 {
            target_closest(r, ctx, true)?;
            r.ai[2] = 2.0;
            let (cx, cy) = r.center();
            let (pcx, pcy) = target_player(r, ctx)?.center();
            let num948 = pcx - cx;
            let num949 = pcy - cy;
            let mut num950 = len(num948, num949).max(1.0);
            num950 = 18.0 / num950;
            r.velocity_x = num948 * num950;
            r.velocity_y = num949 * num950;
            r.net_update = 1;
        }
    } else if r.ai[2] == 2.0 {
        let (cx, cy) = r.center();
        let num951 = (cx - ncx).abs() + (cy - ncy).abs();
        let p = target_player(r, ctx)?;
        if r.position_y > p.position_y || r.velocity_y < 0.0 || num951 > 800.0 {
            r.ai[2] = 3.0;
            r.net_update = 1;
        }
    } else if r.ai[2] == 4.0 {
        let (cx, cy) = r.center();
        let num952 = ncx - (200 * num937) as f32 - cx;
        let num953 = n_top_y + 230.0 - cy;
        r.rotation = atan2(num953, num952) + 1.57;
        r.velocity_y *= 0.95;
        r.velocity_x += 0.3 * (-num937) as f32;
        if r.velocity_x < -14.0 {
            r.velocity_x = -14.0;
        }
        if r.velocity_x > 14.0 {
            r.velocity_x = 14.0;
        }
        if cx < ncx - 500.0 || cx > ncx + 500.0 {
            target_closest(r, ctx, true)?;
            r.ai[2] = 5.0;
            let (cx, cy) = r.center();
            let (pcx, pcy) = target_player(r, ctx)?.center();
            let num952 = pcx - cx;
            let num953 = pcy - cy;
            let mut num954 = len(num952, num953).max(1.0);
            num954 = 17.0 / num954;
            r.velocity_x = num952 * num954;
            r.velocity_y = num953 * num954;
            r.net_update = 1;
        }
    } else if r.ai[2] == 5.0 {
        let (cx, cy) = r.center();
        let num955 = (cx - ncx).abs() + (cy - ncy).abs();
        let pcx = target_player(r, ctx)?.center().0;
        if (r.velocity_x > 0.0 && cx > pcx) || (r.velocity_x < 0.0 && cx < pcx) || num955 > 800.0 {
            r.ai[2] = 0.0;
            r.net_update = 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_006::kit::test_support::*;
    use super::*;

    fn hand() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 328, ai_style: 59, who_am_i: 6, position_x: 3900.0, position_y: 900.0, width: 30, height: 30, target: 0, life: 100, life_max: 100, time_left: 750, ai: [-1.0, 3.0, 0.0, 0.0], ..NpcRecord::default() }
    }

    #[test]
    fn hand_swings_toward_the_body_and_target() {
        let (ps, mut ns) = test_tables();
        ns[3] = NpcPeer { active: 1, index: 3, ai_style: 58, npc_type: 327, position_x: 3800.0, position_y: 800.0, width: 100, height: 100, ..NpcPeer::default() };
        let (r, cs) = run(59, hand(), NpcAiInput::default(), &ps, &ns, 1, ok).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH_PEER)]);
        assert_eq!({ cs[0].ints }[1], 3);
        assert_eq!({ r.ai }[3], 1.0);
        assert_eq!({ r.sprite_direction }, 1);
        assert!({ r.velocity_x } != 0.0 && { r.rotation } != 0.0);
    }

    #[test]
    fn orphan_hand_dies_and_body_attack_fires() {
        let (ps, mut ns) = test_tables();
        let (r, cs) = run(59, hand(), NpcAiInput::default(), &ps, &ns, 1, ok).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH_PEER), (NPC_CMD_SERVICE, S_DIE)]);
        assert_eq!({ r.life }, -1);
        ns[3] = NpcPeer { active: 1, index: 3, ai_style: 58, position_x: 3800.0, position_y: 800.0, width: 100, height: 100, ai: [0.0, 0.0, 0.0, 2.0], ..NpcPeer::default() };
        let mut h = hand();
        h.local_ai[1] = 90.0;
        let (_, cs) = run(59, h, NpcAiInput::default(), &ps, &ns, 1, ok).unwrap();
        assert_eq!({ cs[1].kind }, NPC_CMD_SPAWN_PROJECTILE);
        assert_eq!({ cs[1].ints }[0], 329);
    }
}
