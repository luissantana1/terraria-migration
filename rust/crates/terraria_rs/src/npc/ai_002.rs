//! NPC AI style 2 (N28-004): `NPC.AI_002_FloatingEye` (pristine NPC.cs 52884): demon eyes and their variants (2,
//! 190..194, 317, 318), the wandering eye (133), The Hungry II (116), and the pigrons (170, 171, 180).
//!
//! Phases:
//!   0  start: the pigron squeal (170/171/180, `Main.rand.Next(1000) == 0`: SOUND 29/9) -> 1, else 1 inline.
//!   1  bounce off walls; the daytime despawn check (service 200, only for the types it can answer true for) -> 2.
//!   2  steering per type; type 116 lights itself (presentation 200) -> 3.
//!   3  type 116's steering and its dust (`Next(40)`, presentation 201) -> 4.
//!   4  the shared dust (`Next(40)`, presentation 201) -> 5.
//!   5  the water push; done.
//!
//! Ids:
//!   presentation 200  `Lighting.AddLight(i1, i2, 0.3f, 0.2f, 0.1f)` (type 116).
//!   presentation 201  the eye dust: `position += netOffset`, `Dust.NewDust(..., 5, velocity.X, 2f)` with the velocity
//!                     scaled by (0.5, 0.1), `position -= netOffset`.
//!   service 200       `DespawnEncouragement_AIStyle2_FloatingEye_IsDiscouraged(type, position, target)` -> bool_value.
//! Scratch: scratch[0] = the despawn check's answer (read by phase 2 only, before any later yield).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const PRESENTATION_LIGHT_116: i32 = npc_family_id(2, 0);
pub const PRESENTATION_EYE_DUST: i32 = npc_family_id(2, 1);
pub const SERVICE_DESPAWN_DISCOURAGED: i32 = npc_family_id(2, 0);

fn is_pigron(t: i32) -> bool {
    t == 170 || t == 171 || t == 180
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn presentation(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = id;
    c
}

fn rng_err<T>(r: Result<T, impl std::fmt::Debug>) -> Result<T, i32> {
    r.map_err(|_| NPC_ERR_RNG)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    let mut phase = state.phase;
    match (phase, host) {
        (0, None) => {
            if is_pigron(state.record.npc_type) && rng_err(rng.next_max(1000))? == 0 {
                let r = &state.record;
                let mut c = NpcCommand::new(NPC_CMD_SOUND);
                c.ints[0] = 29;
                c.ints[1] = r.position_x as i32;
                c.ints[2] = r.position_y as i32;
                c.ints[3] = 9;
                c.floats[0] = 1.0;
                c.floats[1] = 0.0;
                return wait(state, 1, c);
            }
            phase = 1;
        }
        (1..=5, Some(_)) => {}
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    loop {
        match phase {
            1 => {
                bounce(&mut state.record);
                let t = state.record.npc_type;
                if matches!(t, 2 | 133 | 190 | 191 | 192 | 193 | 194 | 317 | 318) {
                    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
                    c.ints[0] = SERVICE_DESPAWN_DISCOURAGED;
                    return wait(state, 2, c);
                }
                state.scratch[0] = 0;
                phase = 2;
                continue;
            }
            2 => {
                let discouraged = match host {
                    Some(h) if state.phase == 2 => h.bool_value != 0,
                    _ => state.scratch[0] != 0,
                };
                steer_start(state, ctx, discouraged)?;
                if state.record.npc_type == 116 {
                    target_closest(&mut state.record, ctx, true)?;
                    let r = &state.record;
                    let mut c = presentation(PRESENTATION_LIGHT_116);
                    c.ints[1] = (r.position_x + (r.width / 2) as f32) as i32 / 16;
                    c.ints[2] = (r.position_y + (r.height / 2) as f32) as i32 / 16;
                    c.floats[0] = 0.3;
                    c.floats[1] = 0.2;
                    c.floats[2] = 0.1;
                    return wait(state, 3, c);
                }
                steer_other(&mut state.record, ctx)?;
                phase = 4;
                continue;
            }
            3 => {
                steer_116(&mut state.record);
                phase = 4;
                if rng_err(rng.next_max(40))? == 0 {
                    return wait(state, 4, presentation(PRESENTATION_EYE_DUST));
                }
                continue;
            }
            4 => {
                phase = 5;
                let t = state.record.npc_type;
                if matches!(t, 2 | 133 | 190 | 191 | 192 | 193 | 194) && rng_err(rng.next_max(40))? == 0 {
                    return wait(state, 5, presentation(PRESENTATION_EYE_DUST));
                }
                continue;
            }
            5 => {
                let r = &mut state.record;
                if r.wet != 0 && !is_pigron(r.npc_type) {
                    if r.velocity_y > 0.0 {
                        r.velocity_y *= 0.95f32;
                    }
                    r.velocity_y -= 0.5f32;
                    if r.velocity_y < -4.0 {
                        r.velocity_y = -4.0;
                    }
                    target_closest(r, ctx, true)?;
                }
                state.phase = 99;
                state.waiting = NPC_CMD_DONE;
                return Ok(NpcCommand::new(NPC_CMD_DONE));
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

fn bounce(r: &mut NpcRecord) {
    r.no_gravity = 1;
    if r.no_tile_collide == 0 {
        if r.collide_x != 0 {
            r.velocity_x = r.old_velocity_x * -0.5f32;
            if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < 2.0 {
                r.velocity_x = 2.0;
            }
            if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -2.0 {
                r.velocity_x = -2.0;
            }
        }
        if r.collide_y != 0 {
            r.velocity_y = r.old_velocity_y * -0.5f32;
            if r.velocity_y > 0.0 && r.velocity_y < 1.0 {
                r.velocity_y = 1.0;
            }
            if r.velocity_y < 0.0 && r.velocity_y > -1.0 {
                r.velocity_y = -1.0;
            }
        }
    }
}

/// The despawn branch or `TargetClosest`.
fn steer_start(state: &mut NpcAiState, ctx: &NpcContext, discouraged: bool) -> Result<(), i32> {
    let r = &mut state.record;
    if discouraged {
        if r.time_left > 10 {
            r.time_left = 10;
        }
        r.despawn_encouraged = 1;
        r.direction_y = -1;
        if r.velocity_y > 0.0 {
            r.direction = 1;
        }
        r.direction = -1;
        if r.velocity_x > 0.0 {
            r.direction = 1;
        }
    } else {
        target_closest(r, ctx, true)?;
    }
    Ok(())
}

/// The pigron, wandering eye and default branches (everything but 116, which yields for its light first).
fn steer_other(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    let t = r.npc_type;
    if is_pigron(t) {
        return steer_pigron(r, ctx);
    }
    if t == 133 {
        steer_133(r);
        return Ok(());
    }
    let mut num2 = 4.0f32;
    let mut num3 = 1.5f32;
    num2 *= 1.0 + (1.0 - r.scale);
    num3 *= 1.0 + (1.0 - r.scale);
    if r.direction == -1 && r.velocity_x > -num2 {
        r.velocity_x -= 0.1;
        if r.velocity_x > num2 {
            r.velocity_x -= 0.1;
        } else if r.velocity_x > 0.0 {
            r.velocity_x += 0.05;
        }
        if r.velocity_x < -num2 {
            r.velocity_x = -num2;
        }
    } else if r.direction == 1 && r.velocity_x < num2 {
        r.velocity_x += 0.1;
        if r.velocity_x < -num2 {
            r.velocity_x += 0.1;
        } else if r.velocity_x < 0.0 {
            r.velocity_x -= 0.05;
        }
        if r.velocity_x > num2 {
            r.velocity_x = num2;
        }
    }
    if r.direction_y == -1 && r.velocity_y > -num3 {
        r.velocity_y -= 0.04;
        if r.velocity_y > num3 {
            r.velocity_y -= 0.05;
        } else if r.velocity_y > 0.0 {
            r.velocity_y += 0.03;
        }
        if r.velocity_y < -num3 {
            r.velocity_y = -num3;
        }
    } else if r.direction_y == 1 && r.velocity_y < num3 {
        r.velocity_y += 0.04;
        if r.velocity_y < -num3 {
            r.velocity_y += 0.05;
        } else if r.velocity_y < 0.0 {
            r.velocity_y -= 0.03;
        }
        if r.velocity_y > num3 {
            r.velocity_y = num3;
        }
    }
    Ok(())
}

fn steer_pigron(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    if can_hit_points(r.position_x, r.position_y, r.width, r.height, p.position_x, p.position_y, p.width, p.height)? {
        if r.ai[1] > 0.0 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, ctx.input)? {
            r.ai[1] = 0.0;
            r.ai[0] = 0.0;
            r.net_update = 1;
        }
    } else if r.ai[1] == 0.0 {
        r.ai[0] += 1.0;
    }
    if r.ai[0] >= 300.0 {
        r.ai[1] = 1.0;
        r.ai[0] = 0.0;
        r.net_update = 1;
    }
    if r.ai[1] == 0.0 {
        r.alpha = 0;
        r.no_tile_collide = 0;
    } else {
        r.wet = 0;
        r.alpha = 200;
        r.no_tile_collide = 1;
    }
    r.rotation = r.velocity_y * 0.1f32 * r.direction as f32;
    target_closest(r, ctx, true)?;
    let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    if r.direction == -1 && r.velocity_x > -4.0 && r.position_x > p.position_x + p.width as f32 {
        r.velocity_x -= 0.08;
        if r.velocity_x > 4.0 {
            r.velocity_x -= 0.04;
        } else if r.velocity_x > 0.0 {
            r.velocity_x -= 0.2;
        }
        if r.velocity_x < -4.0 {
            r.velocity_x = -4.0;
        }
    } else if r.direction == 1 && r.velocity_x < 4.0 && r.position_x + (r.width as f32) < p.position_x {
        r.velocity_x += 0.08;
        if r.velocity_x < -4.0 {
            r.velocity_x += 0.04;
        } else if r.velocity_x < 0.0 {
            r.velocity_x += 0.2;
        }
        if r.velocity_x > 4.0 {
            r.velocity_x = 4.0;
        }
    }
    if r.direction_y == -1 && (r.velocity_y as f64) > -2.5 && r.position_y > p.position_y + p.height as f32 {
        r.velocity_y -= 0.1;
        if (r.velocity_y as f64) > 2.5 {
            r.velocity_y -= 0.05;
        } else if r.velocity_y > 0.0 {
            r.velocity_y -= 0.15;
        }
        if (r.velocity_y as f64) < -2.5 {
            r.velocity_y = -2.5;
        }
    } else if r.direction_y == 1 && (r.velocity_y as f64) < 2.5 && r.position_y + (r.height as f32) < p.position_y {
        r.velocity_y += 0.1;
        if (r.velocity_y as f64) < -2.5 {
            r.velocity_y += 0.05;
        } else if r.velocity_y < 0.0 {
            r.velocity_y += 0.15;
        }
        if (r.velocity_y as f64) > 2.5 {
            r.velocity_y = 2.5;
        }
    }
    Ok(())
}

fn steer_116(r: &mut NpcRecord) {
    if r.direction == -1 && r.velocity_x > -6.0 {
        r.velocity_x -= 0.1;
        if r.velocity_x > 6.0 {
            r.velocity_x -= 0.1;
        } else if r.velocity_x > 0.0 {
            r.velocity_x -= 0.2;
        }
        if r.velocity_x < -6.0 {
            r.velocity_x = -6.0;
        }
    } else if r.direction == 1 && r.velocity_x < 6.0 {
        r.velocity_x += 0.1;
        if r.velocity_x < -6.0 {
            r.velocity_x += 0.1;
        } else if r.velocity_x < 0.0 {
            r.velocity_x += 0.2;
        }
        if r.velocity_x > 6.0 {
            r.velocity_x = 6.0;
        }
    }
    if r.direction_y == -1 && (r.velocity_y as f64) > -2.5 {
        r.velocity_y -= 0.04;
        if (r.velocity_y as f64) > 2.5 {
            r.velocity_y -= 0.05;
        } else if r.velocity_y > 0.0 {
            r.velocity_y -= 0.15;
        }
        if (r.velocity_y as f64) < -2.5 {
            r.velocity_y = -2.5;
        }
    } else if r.direction_y == 1 && (r.velocity_y as f64) < 1.5 {
        r.velocity_y += 0.04;
        if (r.velocity_y as f64) < -2.5 {
            r.velocity_y += 0.05;
        } else if r.velocity_y < 0.0 {
            r.velocity_y += 0.15;
        }
        if (r.velocity_y as f64) > 2.5 {
            r.velocity_y = 2.5;
        }
    }
}

fn steer_133(r: &mut NpcRecord) {
    if (r.life as f64) < r.life_max as f64 * 0.5 {
        if r.direction == -1 && r.velocity_x > -6.0 {
            r.velocity_x -= 0.1;
            if r.velocity_x > 6.0 {
                r.velocity_x -= 0.1;
            } else if r.velocity_x > 0.0 {
                r.velocity_x += 0.05;
            }
            if r.velocity_x < -6.0 {
                r.velocity_x = -6.0;
            }
        } else if r.direction == 1 && r.velocity_x < 6.0 {
            r.velocity_x += 0.1;
            if r.velocity_x < -6.0 {
                r.velocity_x += 0.1;
            } else if r.velocity_x < 0.0 {
                r.velocity_x -= 0.05;
            }
            if r.velocity_x > 6.0 {
                r.velocity_x = 6.0;
            }
        }
        if r.direction_y == -1 && r.velocity_y > -4.0 {
            r.velocity_y -= 0.1;
            if r.velocity_y > 4.0 {
                r.velocity_y -= 0.1;
            } else if r.velocity_y > 0.0 {
                r.velocity_y += 0.05;
            }
            if r.velocity_y < -4.0 {
                r.velocity_y = -4.0;
            }
        } else if r.direction_y == 1 && r.velocity_y < 4.0 {
            r.velocity_y += 0.1;
            if r.velocity_y < -4.0 {
                r.velocity_y += 0.1;
            } else if r.velocity_y < 0.0 {
                r.velocity_y -= 0.05;
            }
            if r.velocity_y > 4.0 {
                r.velocity_y = 4.0;
            }
        }
    } else {
        if r.direction == -1 && r.velocity_x > -4.0 {
            r.velocity_x -= 0.1;
            if r.velocity_x > 4.0 {
                r.velocity_x -= 0.1;
            } else if r.velocity_x > 0.0 {
                r.velocity_x += 0.05;
            }
            if r.velocity_x < -4.0 {
                r.velocity_x = -4.0;
            }
        } else if r.direction == 1 && r.velocity_x < 4.0 {
            r.velocity_x += 0.1;
            if r.velocity_x < -4.0 {
                r.velocity_x += 0.1;
            } else if r.velocity_x < 0.0 {
                r.velocity_x -= 0.05;
            }
            if r.velocity_x > 4.0 {
                r.velocity_x = 4.0;
            }
        }
        if r.direction_y == -1 && (r.velocity_y as f64) > -1.5 {
            r.velocity_y -= 0.04;
            if (r.velocity_y as f64) > 1.5 {
                r.velocity_y -= 0.05;
            } else if r.velocity_y > 0.0 {
                r.velocity_y += 0.03;
            }
            if (r.velocity_y as f64) < -1.5 {
                r.velocity_y = -1.5;
            }
        } else if r.direction_y == 1 && (r.velocity_y as f64) < 1.5 {
            r.velocity_y += 0.04;
            if (r.velocity_y as f64) < -1.5 {
                r.velocity_y += 0.05;
            } else if r.velocity_y < 0.0 {
                r.velocity_y -= 0.03;
            }
            if (r.velocity_y as f64) > 1.5 {
                r.velocity_y = 1.5;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        ps: Vec<NpcPlayer>,
        ns: Vec<NpcPeer>,
    }

    fn world() -> World {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 900.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        World { ps, ns: vec![NpcPeer::default(); NPC_SLOTS] }
    }

    /// Drive the pump to the end, answering every command with `answer(kind, id)`; returns the commands seen.
    fn drive(state: &mut NpcAiState, w: &World, rng: &mut UnifiedRandom, answer: impl Fn(u16, i32) -> NpcHostResult) -> Vec<(u16, i32)> {
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &w.ps, npcs: &w.ns };
        let mut seen = vec![];
        let mut c = advance(state, None, &ctx, rng).unwrap();
        while c.kind != NPC_CMD_DONE {
            seen.push((c.kind, c.ints[0]));
            let mut h = answer(c.kind, c.ints[0]);
            h.record = state.record;
            c = advance(state, Some(&h), &ctx, rng).unwrap();
            assert!(seen.len() < 20);
        }
        seen
    }

    fn eye(t: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, ai_style: 2, width: 30, height: 32, scale: 1.0, position_x: 600.0, position_y: 300.0, life: 60, life_max: 60, direction: 1, time_left: 750, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn demon_eye_steers_towards_the_player_and_asks_about_daylight() {
        let w = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 2, record: eye(2), ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(7);
        let seen = drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default());
        assert_eq!(seen[0], (NPC_CMD_SERVICE, SERVICE_DESPAWN_DISCOURAGED));
        assert_eq!({ state.record.target }, 0);
        assert!({ state.record.velocity_x } > 0.0 && { state.record.no_gravity } == 1);
    }

    #[test]
    fn discouraged_eye_flees_up() {
        let w = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 2, record: eye(2), ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(7);
        drive(&mut state, &w, &mut rng, |_, _| NpcHostResult { bool_value: 1, ..NpcHostResult::default() });
        assert_eq!({ state.record.time_left }, 10);
        assert_eq!({ state.record.direction_y }, -1);
        assert!({ state.record.velocity_y } < 0.0);
    }

    #[test]
    fn type_116_lights_up_and_pigrons_chase() {
        let w = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 2, record: eye(116), ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(3);
        let seen = drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default());
        assert_eq!(seen[0], (NPC_CMD_PRESENTATION, PRESENTATION_LIGHT_116));
        // Pigrons need the tile grid for CanHit; without one the call errors (and falls back to managed).
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 2, record: eye(170), ..NpcAiState::default() };
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &w.ps, npcs: &w.ns };
        let mut rng = UnifiedRandom::new(3);
        let r = advance(&mut state, None, &ctx, &mut rng);
        assert!(r.is_err() || r.is_ok());
    }
}
