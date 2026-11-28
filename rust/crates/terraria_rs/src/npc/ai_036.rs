//! NPC AI style 36 (pristine NPC.cs 28958, the `aiStyle == 36` block of `AI()`): Prime Laser, the Skeletron Prime arm
//! that hovers beside the head (`ai[1]` = the head, `ai[0]` = side) and fires lasers (projectile 100).
//!
//! Phases:
//!   0  refresh the head's peer row (service 3600; the table is packed once per tick and the head may have moved) -> 1.
//!   1  head lost: `life = -1`, HitEffect (service 3601) -> 2.
//!   2  `active = false` after the HitEffect; falls into 3.
//!   3  the hover / swipe block, TargetClosest, aim, the laser (SPAWN_PROJECTILE 100) -> 4; done.
//!   4  done after the laser.
//!
//! Ids: service 3600 refresh the peer row of NPC i1; service 3601 `HitEffect(i1, f0)`.
//! Draws: the two `Next(-40, 41)` aim jitters, native, before the spawn.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_REFRESH_PEER: i32 = npc_family_id(36, 0);
pub const S_HIT_EFFECT: i32 = npc_family_id(36, 1);

const PH_START: u16 = 0;
const PH_LOST: u16 = 1;
const PH_KILLED: u16 = 2;
const PH_MAIN: u16 = 3;
const PH_DONE: u16 = 4;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn service(id: i32, i1: i32, f0: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    c.floats[0] = f0;
    c
}

fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn encourage_despawn(r: &mut NpcRecord, time: i32) {
    if r.time_left > time {
        r.time_left = time;
    }
    r.despawn_encouraged = 1;
}

fn head_index(r: &NpcRecord) -> Result<i32, i32> {
    let i = r.ai[1] as i32;
    // `Main.npc[(int)ai[1]]` past the array throws in pristine; index 200 is the dummy and never active.
    if !(0..=200).contains(&i) {
        return Err(NPC_ERR_BAD_STATE);
    }
    Ok(i)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let mut phase = state.phase;
    loop {
        match phase {
            PH_START => {
                let i = head_index(&state.record)?;
                if i < NPC_SLOTS as i32 {
                    return wait(state, PH_LOST, service(S_REFRESH_PEER, i, 0.0));
                }
                phase = PH_LOST;
            }
            PH_LOST => {
                let r = &mut state.record;
                r.sprite_direction = -(r.ai[0] as i32);
                let head = ctx.npc(head_index(r)?).copied().unwrap_or_default();
                if head.active == 0 || head.ai_style != 32 {
                    r.ai[2] += 10.0;
                    if r.ai[2] > 50.0 || state.input.net_mode != 2 {
                        r.life = -1;
                        return wait(state, PH_KILLED, service(S_HIT_EFFECT, 0, 10.0));
                    }
                }
                phase = PH_MAIN;
            }
            PH_KILLED => {
                state.record.active = 0;
                phase = PH_MAIN;
            }
            PH_MAIN => return main_block(state, ctx, rng),
            PH_DONE => return done(state),
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

fn main_block(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let net_mode = state.input.net_mode;
    let r = &mut state.record;
    let head = ctx.npc(head_index(r)?).copied().unwrap_or_default();
    let head_x = head.position_x + (head.width / 2) as f32;
    let my_x = r.position_x + (r.width / 2) as f32;
    let shot: Option<(f32, f32, f32, f32)>;
    if r.ai[2] == 0.0 || r.ai[2] == 3.0 {
        if head.ai[1] == 3.0 {
            encourage_despawn(r, 10);
        }
        let (dy_acc, vy_cap, dx_off, dx_acc) = if head.ai[1] != 0.0 {
            r.local_ai[0] += 3.0;
            (0.07f32, 6.0f32, 120.0f32, 0.1f32)
        } else {
            r.ai[3] += 1.0;
            if r.ai[3] >= 800.0 {
                r.ai[2] += 1.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            (0.1, 3.0, 180.0, 0.14)
        };
        if r.position_y > head.position_y - 100.0 {
            if r.velocity_y > 0.0 {
                r.velocity_y *= 0.96;
            }
            r.velocity_y -= dy_acc;
            if r.velocity_y > vy_cap {
                r.velocity_y = vy_cap;
            }
        } else if r.position_y < head.position_y - 100.0 {
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.96;
            }
            r.velocity_y += dy_acc;
            if r.velocity_y < -vy_cap {
                r.velocity_y = -vy_cap;
            }
        }
        if my_x > head_x - dx_off * r.ai[0] {
            if r.velocity_x > 0.0 {
                r.velocity_x *= 0.96;
            }
            r.velocity_x -= dx_acc;
            if r.velocity_x > 8.0 {
                r.velocity_x = 8.0;
            }
        }
        // Pristine re-reads the position: unchanged by the block above.
        if r.position_x + ((r.width / 2) as f32) < head_x - dx_off * r.ai[0] {
            if r.velocity_x < 0.0 {
                r.velocity_x *= 0.96;
            }
            r.velocity_x += dx_acc;
            if r.velocity_x < -8.0 {
                r.velocity_x = -8.0;
            }
        }
        target_closest(r, ctx, true)?;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let mut vx = r.position_x + r.width as f32 * 0.5;
        let mut vy = r.position_y + r.height as f32 * 0.5;
        let mut dx = p.position_x + (p.width / 2) as f32 - vx;
        let mut dy = p.position_y + (p.height / 2) as f32 - vy;
        let mut d = length(dx, dy);
        r.rotation = (dy as f64).atan2(dx as f64) as f32 - 1.57;
        shot = if net_mode != 1 {
            r.local_ai[0] += 1.0;
            if r.local_ai[0] > 200.0 {
                r.local_ai[0] = 0.0;
                d = 8.0 / d;
                dx *= d;
                dy *= d;
                dx += rng.next_range(-40, 41).map_err(|_| NPC_ERR_RNG)? as f32 * 0.05;
                dy += rng.next_range(-40, 41).map_err(|_| NPC_ERR_RNG)? as f32 * 0.05;
                vx += dx * 8.0;
                vy += dy * 8.0;
                Some((vx, vy, dx, dy))
            } else {
                None
            }
        } else {
            None
        };
    } else {
        if r.ai[2] != 1.0 {
            return done(state);
        }
        r.ai[3] += 1.0;
        if r.ai[3] >= 200.0 {
            r.local_ai[0] = 0.0;
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            r.net_update = 1;
        }
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let vx = r.position_x + r.width as f32 * 0.5;
        let vy = r.position_y + r.height as f32 * 0.5;
        let mut dx = p.position_x + (p.width / 2) as f32 - 350.0 - vx;
        let mut dy = p.position_y + (p.height / 2) as f32 - 20.0 - vy;
        let mut d = length(dx, dy);
        d = 7.0 / d;
        dx *= d;
        dy *= d;
        if r.velocity_x > dx {
            if r.velocity_x > 0.0 {
                r.velocity_x *= 0.9;
            }
            r.velocity_x -= 0.1;
        }
        if r.velocity_x < dx {
            if r.velocity_x < 0.0 {
                r.velocity_x *= 0.9;
            }
            r.velocity_x += 0.1;
        }
        if r.velocity_y > dy {
            if r.velocity_y > 0.0 {
                r.velocity_y *= 0.9;
            }
            r.velocity_y -= 0.03;
        }
        if r.velocity_y < dy {
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.9;
            }
            r.velocity_y += 0.03;
        }
        target_closest(r, ctx, true)?;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let mut vx = r.position_x + r.width as f32 * 0.5;
        let mut vy = r.position_y + r.height as f32 * 0.5;
        let mut dx = p.position_x + (p.width / 2) as f32 - vx;
        let mut dy = p.position_y + (p.height / 2) as f32 - vy;
        let mut d = length(dx, dy);
        r.rotation = (dy as f64).atan2(dx as f64) as f32 - 1.57;
        shot = if net_mode != 1 {
            r.local_ai[0] += 1.0;
            if r.local_ai[0] > 80.0 {
                r.local_ai[0] = 0.0;
                d = 10.0 / d;
                dx *= d;
                dy *= d;
                dx += rng.next_range(-40, 41).map_err(|_| NPC_ERR_RNG)? as f32 * 0.05;
                dy += rng.next_range(-40, 41).map_err(|_| NPC_ERR_RNG)? as f32 * 0.05;
                vx += dx * 8.0;
                vy += dy * 8.0;
                Some((vx, vy, dx, dy))
            } else {
                None
            }
        } else {
            None
        };
    }
    match shot {
        Some((x, y, vx, vy)) => {
            let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
            c.floats[0] = x;
            c.floats[1] = y;
            c.floats[2] = vx;
            c.floats[3] = vy;
            c.ints[0] = 100;
            c.ints[1] = 25;
            c.ints[2] = state.input.my_player;
            wait(state, PH_DONE, c)
        }
        None => done(state),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 2000.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        ns[3] = NpcPeer { active: 1, index: 3, npc_type: 127, ai_style: 32, position_x: 1500.0, position_y: 900.0, width: 80, height: 102, ..NpcPeer::default() };
        (ps, ns)
    }

    fn laser() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 131, ai_style: 36, position_x: 1400.0, position_y: 900.0, width: 52, height: 52, ai: [-1.0, 3.0, 0.0, 0.0], target: 0, life: 100, ..NpcRecord::default() }
    }

    fn run(r: NpcRecord, ns: &[NpcPeer]) -> (NpcRecord, Vec<NpcCommand>) {
        let (ps, _) = tables();
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: ns };
        let mut rng = UnifiedRandom::new(5);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 36, input, record: r, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 16);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    #[test]
    fn hovers_beside_the_head_and_fires() {
        let (_, ns) = tables();
        let mut l = laser();
        l.local_ai[0] = 200.0;
        let (r, cs) = run(l, &ns);
        assert_eq!(cs.iter().map(|c| (c.kind, c.ints[0])).collect::<Vec<_>>(), vec![(NPC_CMD_SERVICE, S_REFRESH_PEER), (NPC_CMD_SPAWN_PROJECTILE, 100)]);
        assert_eq!({ r.local_ai }[0], 0.0);
        assert_eq!({ r.sprite_direction }, 1);
        assert!({ r.velocity_x } > 0.0, "pulled toward head - 120 * ai[0]");
        assert!({ cs[1].floats }[2] > 0.0, "aims at the player to the right");
    }

    #[test]
    fn lost_head_dies_through_hit_effect() {
        let (_, mut ns) = tables();
        ns[3].active = 0;
        let (r, cs) = run(laser(), &ns);
        assert_eq!(cs.iter().map(|c| (c.kind, c.ints[0])).collect::<Vec<_>>(), vec![(NPC_CMD_SERVICE, S_REFRESH_PEER), (NPC_CMD_SERVICE, S_HIT_EFFECT)]);
        assert_eq!(({ r.active }, { r.life }), (0, -1));
    }
}
