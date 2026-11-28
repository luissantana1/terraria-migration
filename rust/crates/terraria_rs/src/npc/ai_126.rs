//! NPC AI style 126, `NPC.AI_126_StatueMimic` (pristine NPC.cs 43932), as a phase machine over the shared pump.
//!
//! Phases:
//!   0  start: `noTileCollide` clears `wet`. `ai[0] == 0` (dormant): timeLeft, TargetClosest, `direction =
//!      oldDirection`; clients stop here; the one-time statue style roll (service 12600) -> 1, else 2.
//!   1  `ai[1]` = the rolled style -> 2.
//!   2  dormant: wake up when the target is close and visible, else every 10 ticks ask service 12601 to relocate
//!      out of sight (the whole search, with its draws, runs in C#) -> done.
//!  10  awake: immortal/dontTakeDamage off; the scare sound once (presentation 12600) -> 11.
//!  11  landing probe (SolidCollision, jump sound presentation 12601 -> 12) or the ground timer (jump sound at
//!      ai[2] == 20 -> 13, else 13 inline).
//!  13  ground timer arithmetic -> 12.
//!  12  above-the-player check (flag3), the laugh (presentation 12602) when the target is dead -> 14.
//!  14  jump, or fall handling; `velocity.Y += gravity` asks service 12602 -> 15.
//!  15  the rest of the fall handling -> done.
//!
//! Ids (style 126 block):
//!   presentation 12600  `SoundEngine.PlaySound(SoundID.StatueMimicScare, Center)`.
//!   presentation 12601  `SoundEngine.PlaySound(SoundID.StatueMimicJump, Center)`.
//!   presentation 12602  `SoundEngine.PlaySound(SoundID.StatueMimicLaugh, Center)`.
//!   service 12600       int_value = `WorldGen.GetRandomStatueStyleForStatueMimics()`.
//!   service 12601       the relocation: `CanAnyPlayerSeeThisTile` check, then the 10-try search (draws in C#), writes
//!                       position / direction / netUpdate.
//!   service 12602       float_value = `NPC.gravity`.
//! Locals that survive a yield: extra[0] = flag2 (jump), extra[1] = flag3 (above the player).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_SCARE: i32 = npc_family_id(126, 0);
pub const P_JUMP: i32 = npc_family_id(126, 1);
pub const P_LAUGH: i32 = npc_family_id(126, 2);
pub const S_STATUE_STYLE: i32 = npc_family_id(126, 0);
pub const S_RELOCATE: i32 = npc_family_id(126, 1);
pub const S_GRAVITY: i32 = npc_family_id(126, 2);

const PH_DONE: u16 = 99;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn command(kind: u16, id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    c
}

fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn target<'a>(r: &NpcRecord, ctx: &NpcContext<'a>) -> Result<&'a NpcPlayer, i32> {
    ctx.player(r.target).ok_or(NPC_ERR_TABLE)
}

fn bottom_y(r: &NpcRecord) -> f32 {
    r.position_y + r.height as f32
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    loop {
        if let Some(c) = step(state, &mut host, ctx)? {
            return Ok(c);
        }
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let net_mode = state.input.net_mode;
    match state.phase {
        0 => {
            let r = &mut state.record;
            if r.no_tile_collide != 0 {
                r.wet = 0;
            }
            if r.ai[0] != 0.0 {
                state.phase = 10;
                return Ok(None);
            }
            r.time_left = 60;
            target_closest(r, ctx, true)?;
            r.direction = r.old_direction;
            if net_mode == 1 {
                return finish(state);
            }
            if r.local_ai[1] == 0.0 {
                r.local_ai[1] = 1.0;
                return wait(state, 1, command(NPC_CMD_SERVICE, S_STATUE_STYLE));
            }
            state.phase = 2;
            Ok(None)
        }
        1 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let r = &mut state.record;
            r.ai[1] = h.int_value as f32;
            r.net_update = 1;
            state.phase = 2;
            Ok(None)
        }
        2 => {
            let r = &mut state.record;
            r.local_ai[0] += 1.0;
            let p = target(r, ctx)?;
            let (cx, cy) = r.center();
            let (pcx, pcy) = p.center();
            if p.dead == 0 && len(cx - pcx, cy - pcy) < 96.0 {
                if can_hit_player(r, p)? {
                    r.ai[0] = 1.0;
                    r.net_update = 1;
                }
            } else if r.local_ai[0] >= 10.0 {
                r.local_ai[0] = 0.0;
                return wait(state, 3, command(NPC_CMD_SERVICE, S_RELOCATE));
            }
            finish(state)
        }
        3 => {
            host.take();
            finish(state)
        }
        10 => {
            let r = &mut state.record;
            r.immortal = 0;
            r.dont_take_damage = 0;
            state.extra[0] = 0;
            if r.local_ai[2] == 0.0 {
                r.local_ai[2] = 1.0;
                return wait(state, 11, command(NPC_CMD_PRESENTATION, P_SCARE));
            }
            state.phase = 11;
            Ok(None)
        }
        11 => {
            host.take();
            let p = *target(&state.record, ctx)?;
            let r = &mut state.record;
            if r.velocity_y > 0.0 && r.position_y > p.position_y + p.height as f32 {
                if solid_collision(r.position_x, r.position_y, r.width, r.height, false, ctx.input)? {
                    state.extra[0] = 1;
                    return wait(state, 12, command(NPC_CMD_PRESENTATION, P_JUMP));
                }
                state.phase = 12;
            } else if r.velocity_y == 0.0 {
                if r.ai[2] == 20.0 {
                    return wait(state, 13, command(NPC_CMD_PRESENTATION, P_JUMP));
                }
                state.phase = 13;
            } else {
                state.phase = 12;
            }
            Ok(None)
        }
        13 => {
            host.take();
            let r = &mut state.record;
            r.velocity_x = 0.0;
            r.ai[2] -= 1.0;
            if r.ai[2] <= 0.0 {
                r.ai[2] = 20.0;
                state.extra[0] = 1;
                r.net_update = 1;
            }
            state.phase = 12;
            Ok(None)
        }
        12 => {
            host.take();
            let p = *target(&state.record, ctx)?;
            let r = &mut state.record;
            let mut flag3 = false;
            if r.position_x + r.width as f32 >= p.position_x && r.position_x <= p.position_x + p.width as f32 {
                if bottom_y(r) < p.position_y {
                    r.velocity_x *= 0.75;
                    if r.velocity_y < 0.0 {
                        r.velocity_y *= 0.75;
                    }
                }
                flag3 = true;
            }
            let mut laugh = false;
            if p.dead != 0 {
                if r.ai[3] == 0.0 {
                    laugh = true;
                    r.ai[3] = 300.0;
                }
                if r.ai[3] > 200.0 {
                    flag3 = true;
                    r.ai[3] -= 1.0;
                }
            } else if r.ai[3] > 0.0 {
                r.ai[3] -= 1.0;
            }
            state.extra[1] = flag3 as i32;
            if laugh {
                // The laugh plays before `ai[3] = 300`; the sound reads only the centre, so the order is unobservable.
                return wait(state, 14, command(NPC_CMD_PRESENTATION, P_LAUGH));
            }
            state.phase = 14;
            Ok(None)
        }
        14 => {
            host.take();
            let flag2 = state.extra[0] != 0;
            let flag3 = state.extra[1] != 0;
            if flag2 {
                let r = &mut state.record;
                r.no_tile_collide = 1;
                target_closest(r, ctx, true)?;
                let p = target(r, ctx)?;
                let mut num10 = (bottom_y(r) - (p.position_y + p.height as f32)) / 40.0;
                num10 = if p.dead == 0 { num10.clamp(0.0, 10.0) } else { 0.0 };
                r.velocity_y = -9.01 - num10;
                let mut num11 = (r.center().0 - p.center().0).abs() / 50.0;
                if num11 > 12.0 {
                    num11 = 12.0;
                }
                r.velocity_x = (4.0 + num11) * r.direction as f32;
                r.net_update = 1;
                return finish(state);
            }
            let p = *target(&state.record, ctx)?;
            let r = &mut state.record;
            if r.velocity_y == 0.0 {
                return finish(state);
            }
            let p_bottom = p.position_y + p.height as f32;
            if p.dead != 0 && flag3 && bottom_y(r) < p_bottom {
                r.velocity_y = 16.0;
            } else if flag3 && bottom_y(r) < p.position_y {
                r.velocity_y = 16.0;
            } else {
                if r.velocity_y > 0.0 {
                    return wait(state, 15, command(NPC_CMD_SERVICE, S_GRAVITY));
                }
                steer_dead_check(r, &p);
            }
            fall_tail(r, &p, flag3, ctx)?;
            finish(state)
        }
        15 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let flag3 = state.extra[1] != 0;
            let p = *target(&state.record, ctx)?;
            let r = &mut state.record;
            r.velocity_y += h.float_value;
            steer_dead_check(r, &p);
            fall_tail(r, &p, flag3, ctx)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn steer_dead_check(r: &mut NpcRecord, p: &NpcPlayer) {
    if p.dead == 0 {
        let cx = r.center().0;
        let pcx = p.center().0;
        if r.direction > 0 && cx > pcx {
            r.velocity_x *= 0.96;
            r.velocity_y *= 0.96;
        }
        let cx = r.center().0;
        if r.direction < 0 && cx < pcx {
            r.velocity_x *= 0.96;
            r.velocity_y *= 0.96;
        }
    }
}

fn fall_tail(r: &mut NpcRecord, p: &NpcPlayer, flag3: bool, ctx: &NpcContext) -> Result<(), i32> {
    if r.velocity_y < 0.0 {
        r.no_tile_collide = 1;
    } else if flag3 && bottom_y(r) < p.position_y {
        r.no_tile_collide = 1;
    } else if !solid_collision(r.position_x, r.position_y, r.width, r.height, false, ctx.input)? {
        r.no_tile_collide = 0;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(dead: bool) -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, dead: dead as u8, position_x: 900.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn mimic() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 480, ai_style: 126, width: 24, height: 44, scale: 1.0, position_x: 600.0, position_y: 300.0, life: 100, life_max: 100, direction: 1, old_direction: -1, target: 0, ..NpcRecord::default() }
    }

    fn drive(state: &mut NpcAiState, dead: bool) -> Result<Vec<(u16, i32)>, i32> {
        let (ps, ns) = world(dead);
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut seen = vec![];
        let mut c = advance(state, None, &ctx, &mut rng)?;
        while c.kind != NPC_CMD_DONE {
            seen.push((c.kind, c.ints[0]));
            let h = match (c.kind, c.ints[0]) {
                (NPC_CMD_SERVICE, S_STATUE_STYLE) => NpcHostResult { int_value: 17, ..NpcHostResult::default() },
                (NPC_CMD_SERVICE, S_GRAVITY) => NpcHostResult { float_value: 0.3, ..NpcHostResult::default() },
                _ => NpcHostResult::default(),
            };
            let h = NpcHostResult { record: state.record, ..h };
            c = advance(state, Some(&h), &ctx, &mut rng)?;
            assert!(seen.len() < 20);
        }
        Ok(seen)
    }

    #[test]
    fn dormant_mimic_rolls_its_style_and_relocates() {
        let mut r = mimic();
        r.local_ai[0] = 9.0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 126, record: r, ..NpcAiState::default() };
        let seen = drive(&mut state, false).unwrap();
        assert_eq!(seen, vec![(NPC_CMD_SERVICE, S_STATUE_STYLE), (NPC_CMD_SERVICE, S_RELOCATE)]);
        let r = state.record;
        assert_eq!(({ r.ai }[1], { r.local_ai }[0], { r.local_ai }[1], { r.time_left }, { r.direction }), (17.0, 0.0, 1.0, 60, -1));
    }

    #[test]
    fn awake_mimic_jumps_at_the_player() {
        let mut r = mimic();
        r.ai[0] = 1.0;
        r.ai[2] = 1.0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 126, record: r, ..NpcAiState::default() };
        let seen = drive(&mut state, false).unwrap();
        assert_eq!(seen, vec![(NPC_CMD_PRESENTATION, P_SCARE)]);
        let r = state.record;
        assert_eq!({ r.ai }[2], 20.0);
        assert!({ r.velocity_y } <= -9.01 && { r.velocity_x } > 4.0);
        assert_eq!({ r.no_tile_collide }, 1);
    }

    #[test]
    fn mimic_laughs_at_a_dead_target_and_falls() {
        let mut r = mimic();
        r.ai[0] = 1.0;
        r.local_ai[2] = 1.0;
        r.velocity_y = -2.0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 126, record: r, ..NpcAiState::default() };
        let seen = drive(&mut state, true).unwrap();
        assert_eq!(seen, vec![(NPC_CMD_PRESENTATION, P_LAUGH)]);
        let r = state.record;
        assert_eq!({ r.ai }[3], 299.0);
        assert_eq!({ r.no_tile_collide }, 1);
    }
}
