//! NPC AI style 34: Skeletron Prime's vice (pristine NPC.cs, the `aiStyle == 34` block of `AI()`, line 28442), type
//! 130. It follows its head `Main.npc[(int)ai[1]]`, which the per-tick peer table may hold stale, so the host repacks
//! that row first.
//!
//! Phases:
//!   0  `spriteDirection = -(int)ai[0]`; refresh the head's peer row (service 3400) -> 1.
//!   1  the leash distance; a dead/missing head: ai[2] += 10 and, past 50 or off-server, `life = -1` and the host's
//!      `HitEffect()` (service 3401) -> 2.
//!   2  `active = false` (when killed), then the ai[2] state arms (99 return, 0/3 hover or chase, 1/2 swing up and
//!      dive, 4/5 sweep); done.
//!
//! Ids (style 34 block):
//!   service 3400  `PackPeer(Main.npc[i1])` into the peer table (fresh head position, velocity, ai, active, aiStyle).
//!   service 3401  `npc.HitEffect()` (draws in C#).
//!
//! Locals across yields: extra[0] = the kill flag.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_REFRESH_PEER: i32 = npc_family_id(34, 0);
pub const S_HIT_EFFECT: i32 = npc_family_id(34, 1);

const PH_START: u16 = 0;
const PH_LEASH: u16 = 1;
const PH_BODY: u16 = 2;
const PH_DONE: u16 = 99;

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn atan2(y: f32, x: f32) -> f32 {
    (y as f64).atan2(x as f64) as f32
}

fn yield_service(state: &mut NpcAiState, resume: u16, id: i32, i1: i32) -> Result<NpcCommand, i32> {
    state.phase = resume;
    state.waiting = NPC_CMD_SERVICE;
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    Ok(c)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = rng;
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            r.sprite_direction = -(r.ai[0] as i32);
            let head = r.ai[1] as i32;
            return yield_service(state, PH_LEASH, S_REFRESH_PEER, head);
        }
        PH_LEASH => {
            let input = state.input;
            let r = &mut state.record;
            let head = *ctx.npc(r.ai[1] as i32).ok_or(NPC_ERR_TABLE)?;
            let vx = r.position_x + r.width as f32 * 0.5;
            let vy = r.position_y + r.height as f32 * 0.5;
            let dx = head.position_x + (head.width / 2) as f32 - 200.0 * r.ai[0] - vx;
            let dy = head.position_y + 230.0 - vy;
            let d = len(dx, dy);
            if r.ai[2] != 99.0 {
                if d > 800.0 {
                    r.ai[2] = 99.0;
                }
            } else if d < 400.0 {
                r.ai[2] = 0.0;
            }
            state.extra[0] = 0;
            if head.active == 0 || head.ai_style != 32 {
                r.ai[2] += 10.0;
                if r.ai[2] > 50.0 || input.net_mode != 2 {
                    r.life = -1;
                    state.extra[0] = 1;
                    return yield_service(state, PH_BODY, S_HIT_EFFECT, 0);
                }
            }
            body(state, ctx, &head)?;
        }
        PH_BODY => {
            if state.extra[0] != 0 {
                state.record.active = 0;
            }
            let head = *ctx.npc(state.record.ai[1] as i32).ok_or(NPC_ERR_TABLE)?;
            body(state, ctx, &head)?;
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn body(state: &mut NpcAiState, ctx: &NpcContext, head: &NpcPeer) -> Result<(), i32> {
    let r = &mut state.record;
    let head_cx = head.position_x + (head.width / 2) as f32;
    let my_cx = r.position_x + (r.width / 2) as f32;
    let ai2 = r.ai[2];
    if ai2 == 99.0 {
        if r.position_y > head.position_y {
            if r.velocity_y > 0.0 {
                r.velocity_y *= 0.96;
            }
            r.velocity_y -= 0.1;
            if r.velocity_y > 8.0 {
                r.velocity_y = 8.0;
            }
        } else if r.position_y < head.position_y {
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.96;
            }
            r.velocity_y += 0.1;
            if r.velocity_y < -8.0 {
                r.velocity_y = -8.0;
            }
        }
        if my_cx > head_cx {
            if r.velocity_x > 0.0 {
                r.velocity_x *= 0.96;
            }
            r.velocity_x -= 0.5;
            if r.velocity_x > 12.0 {
                r.velocity_x = 12.0;
            }
        }
        let my_cx = r.position_x + (r.width / 2) as f32;
        if my_cx < head_cx {
            if r.velocity_x < 0.0 {
                r.velocity_x *= 0.96;
            }
            r.velocity_x += 0.5;
            if r.velocity_x < -12.0 {
                r.velocity_x = -12.0;
            }
        }
    } else if ai2 == 0.0 || ai2 == 3.0 {
        if head.ai[1] == 3.0 {
            if r.time_left > 10 {
                r.time_left = 10;
            }
            r.despawn_encouraged = 1;
        }
        if head.ai[1] != 0.0 {
            target_closest(r, ctx, true)?;
            target_closest(r, ctx, true)?;
            let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            if p.dead != 0 {
                r.velocity_y += 0.1;
                if r.velocity_y > 16.0 {
                    r.velocity_y = 16.0;
                }
            } else {
                let vx = r.position_x + r.width as f32 * 0.5;
                let vy = r.position_y + r.height as f32 * 0.5;
                let mut dx = p.position_x + (p.width / 2) as f32 - vx;
                let mut dy = p.position_y + (p.height / 2) as f32 - vy;
                let d = 12.0 / len(dx, dy);
                dx *= d;
                dy *= d;
                r.rotation = atan2(dy, dx) - 1.57;
                if r.velocity_x.abs() + r.velocity_y.abs() < 2.0 {
                    r.rotation = atan2(dy, dx) - 1.57;
                    r.velocity_x = dx;
                    r.velocity_y = dy;
                    r.net_update = 1;
                } else {
                    r.velocity_x *= 0.97;
                    r.velocity_y *= 0.97;
                }
                r.ai[3] += 1.0;
                if r.ai[3] >= 600.0 {
                    r.ai[2] = 0.0;
                    r.ai[3] = 0.0;
                    r.net_update = 1;
                }
            }
        } else {
            r.ai[3] += 1.0;
            if r.ai[3] >= 600.0 {
                r.ai[2] += 1.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            if r.position_y > head.position_y + 300.0 {
                if r.velocity_y > 0.0 {
                    r.velocity_y *= 0.96;
                }
                r.velocity_y -= 0.1;
                if r.velocity_y > 3.0 {
                    r.velocity_y = 3.0;
                }
            } else if r.position_y < head.position_y + 230.0 {
                if r.velocity_y < 0.0 {
                    r.velocity_y *= 0.96;
                }
                r.velocity_y += 0.1;
                if r.velocity_y < -3.0 {
                    r.velocity_y = -3.0;
                }
            }
            let my_cx = r.position_x + (r.width / 2) as f32;
            if my_cx > head_cx + 250.0 {
                if r.velocity_x > 0.0 {
                    r.velocity_x *= 0.94;
                }
                r.velocity_x -= 0.3;
                if r.velocity_x > 9.0 {
                    r.velocity_x = 9.0;
                }
            }
            if my_cx < head_cx {
                if r.velocity_x < 0.0 {
                    r.velocity_x *= 0.94;
                }
                r.velocity_x += 0.2;
                if r.velocity_x < -8.0 {
                    r.velocity_x = -8.0;
                }
            }
        }
        let vx = r.position_x + r.width as f32 * 0.5;
        let vy = r.position_y + r.height as f32 * 0.5;
        let dx = head_cx - 200.0 * r.ai[0] - vx;
        let dy = head.position_y + 230.0 - vy;
        r.rotation = atan2(dy, dx) + 1.57;
    } else if ai2 == 1.0 {
        if r.velocity_y > 0.0 {
            r.velocity_y *= 0.9;
        }
        let vx = r.position_x + r.width as f32 * 0.5;
        let vy = r.position_y + r.height as f32 * 0.5;
        let dx = head_cx - 280.0 * r.ai[0] - vx;
        let dy = head.position_y + 230.0 - vy;
        r.rotation = atan2(dy, dx) + 1.57;
        r.velocity_x = (r.velocity_x * 5.0 + head.velocity_x) / 6.0;
        r.velocity_x += 0.5;
        r.velocity_y -= 0.5;
        if r.velocity_y < -9.0 {
            r.velocity_y = -9.0;
        }
        if r.position_y < head.position_y - 280.0 {
            target_closest(r, ctx, true)?;
            r.ai[2] = 2.0;
            let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let vx = r.position_x + r.width as f32 * 0.5;
            let vy = r.position_y + r.height as f32 * 0.5;
            let dx = p.position_x + (p.width / 2) as f32 - vx;
            let dy = p.position_y + (p.height / 2) as f32 - vy;
            let d = 20.0 / len(dx, dy);
            r.velocity_x = dx * d;
            r.velocity_y = dy * d;
            r.net_update = 1;
        }
    } else if ai2 == 2.0 {
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        if r.position_y > p.position_y || r.velocity_y < 0.0 {
            if r.ai[3] >= 4.0 {
                r.ai[2] = 3.0;
                r.ai[3] = 0.0;
            } else {
                r.ai[2] = 1.0;
                r.ai[3] += 1.0;
            }
        }
    } else if ai2 == 4.0 {
        let vx = r.position_x + r.width as f32 * 0.5;
        let vy = r.position_y + r.height as f32 * 0.5;
        let dx = head_cx - 200.0 * r.ai[0] - vx;
        let dy = head.position_y + 230.0 - vy;
        r.rotation = atan2(dy, dx) + 1.57;
        r.velocity_y = (r.velocity_y * 5.0 + head.velocity_y) / 6.0;
        r.velocity_x += 0.5;
        if r.velocity_x > 12.0 {
            r.velocity_x = 12.0;
        }
        let my_cx = r.position_x + (r.width / 2) as f32;
        if my_cx < head_cx - 500.0 || my_cx > head_cx + 500.0 {
            target_closest(r, ctx, true)?;
            r.ai[2] = 5.0;
            let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let vx = r.position_x + r.width as f32 * 0.5;
            let vy = r.position_y + r.height as f32 * 0.5;
            let dx = p.position_x + (p.width / 2) as f32 - vx;
            let dy = p.position_y + (p.height / 2) as f32 - vy;
            let d = 17.0 / len(dx, dy);
            r.velocity_x = dx * d;
            r.velocity_y = dy * d;
            r.net_update = 1;
        }
    } else if ai2 == 5.0 {
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        if r.position_x + ((r.width / 2) as f32) < p.position_x + (p.width / 2) as f32 - 100.0 {
            if r.ai[3] >= 4.0 {
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
            } else {
                r.ai[2] = 4.0;
                r.ai[3] += 1.0;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables(head: NpcPeer) -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 1000.0, position_y: 2000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        ns[5] = head;
        (ps, ns)
    }

    fn vice() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 130, ai_style: 34, position_x: 800.0, position_y: 1200.0, width: 52, height: 52, ai: [-1.0, 5.0, 0.0, 0.0], target: 0, life: 9000, life_max: 9000, time_left: 750, ..NpcRecord::default() }
    }

    fn head(ai1: f32) -> NpcPeer {
        NpcPeer { active: 1, index: 5, npc_type: 127, ai_style: 32, position_x: 1000.0, position_y: 1000.0, width: 80, height: 102, ai: [0.0, ai1, 0.0, 0.0], ..NpcPeer::default() }
    }

    fn run(record: NpcRecord, peer: NpcPeer, input: NpcAiInput) -> (NpcRecord, Vec<i32>) {
        let (ps, ns) = tables(peer);
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 34, input, record, ..NpcAiState::default() };
        let mut ids = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        while c.kind != NPC_CMD_DONE {
            ids.push({ c.ints }[0]);
            assert!(ids.len() < 8);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).unwrap();
        }
        (state.record, ids)
    }

    #[test]
    fn idle_vice_hovers_beside_the_head() {
        let (r, ids) = run(vice(), head(0.0), NpcAiInput::default());
        assert_eq!(ids, vec![S_REFRESH_PEER]);
        assert_eq!({ r.sprite_direction }, 1);
        assert_eq!({ r.ai }[3], 1.0);
        assert_eq!({ r.velocity_y }, 0.1, "above head + 230: sinks toward it");
        assert!({ r.velocity_x } > 0.0);
    }

    #[test]
    fn spinning_head_sends_the_vice_at_the_player() {
        let (r, _) = run(vice(), head(1.0), NpcAiInput::default());
        let speed = len(r.velocity_x, r.velocity_y);
        assert!((speed - 12.0).abs() < 1e-3);
        assert_eq!({ r.net_update }, 1);
    }

    #[test]
    fn missing_head_kills_the_vice_through_hit_effect() {
        let mut h = head(0.0);
        h.active = 0;
        let (r, ids) = run(vice(), h, NpcAiInput::default());
        assert_eq!(ids, vec![S_REFRESH_PEER, S_HIT_EFFECT]);
        assert_eq!(({ r.life }, { r.active }), (-1, 0));
    }
}
