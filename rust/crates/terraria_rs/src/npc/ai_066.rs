//! NPC AI style 66: walking critters (worms, grubby, sluggy, the glowing snail 484..487 gems, the turtle-like 374
//! that becomes 375), the inline `aiStyle == 66` block of `NPC.AI()` (pristine NPC.cs 34606).
//!
//! Phases:
//!   0  type 484's light (`Next(90, 111)` native, presentation 6600) -> 1; else 1 inline.
//!   1  walk/idle toggling, type 374's proximity counter; at 90 on a non-client, service 6600 (Transform) -> 2.
//!   2  done.
//!
//! Ids (style 66 block):
//!   presentation 6600  `Lighting.AddLight(i1, i2, 0.3f*n, 0.1f*n, 0.25f*n)` with `n = f0 * (Main.essScale + 0.5f) / 2f`
//!   service 6600       `position.Y += 16f; Transform(375)`

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT_484: i32 = npc_family_id(66, 0);
pub const S_TRANSFORM_375: i32 = npc_family_id(66, 0);

fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    match (state.phase, host) {
        (0, None) => {
            let r = &state.record;
            if r.npc_type == 484 {
                let num1047 = draw_range(rng, 90, 111)? as f32 * 0.01f32;
                let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                c.ints[0] = P_LIGHT_484;
                c.ints[1] = ((r.position_x + (r.width / 2) as f32) / 16.0f32) as i32;
                c.ints[2] = ((r.position_y + (r.height / 2) as f32) / 16.0f32) as i32;
                c.floats[0] = num1047;
                return wait(state, 1, c);
            }
        }
        (1, Some(_)) => {}
        (2, Some(_)) => return wait(state, 99, NpcCommand::new(NPC_CMD_DONE)),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    walk(state, ctx, rng)
}

fn walk(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let input = state.input;
    let r = &mut state.record;
    if r.velocity_y == 0.0 {
        if r.ai[0] == 1.0 {
            if r.direction == 0 {
                target_closest(r, ctx, true)?;
            }
            if r.collide_x != 0 {
                r.direction *= -1;
            }
            let num1048 = match r.npc_type {
                485 => 0.25f32,
                486 => 0.325f32,
                487 => 0.4f32,
                _ => 0.2f32,
            };
            r.velocity_x = num1048 * r.direction as f32;
            if r.npc_type == 374 {
                r.velocity_x *= 3.0f32;
            }
        } else {
            r.velocity_x = 0.0;
        }
        if input.net_mode != 1 {
            r.local_ai[1] -= 1.0;
            if r.local_ai[1] <= 0.0 {
                if r.ai[0] == 1.0 {
                    r.ai[0] = 0.0;
                    r.local_ai[1] = draw_range(rng, 300, 900)? as f32;
                } else {
                    r.ai[0] = 1.0;
                    r.local_ai[1] = draw_range(rng, 600, 1800)? as f32;
                }
                r.net_update = 1;
            }
        }
    } else if r.direction == 0 {
        r.direction = 1;
        if r.velocity_x < 0.0 {
            r.direction = -1;
        }
    }
    if r.npc_type == 374 {
        r.sprite_direction = r.direction;
        let (cx, cy) = r.center();
        let near = ctx.players.iter().take(PLAYER_SLOTS).any(|p| {
            let (px, py) = p.center();
            let (dx, dy) = (px - cx, py - cy);
            p.active != 0 && p.dead == 0 && !(((dx * dx + dy * dy) as f64).sqrt() as f32 > 160.0)
        });
        let num1050 = 90.0f32;
        if near && r.ai[1] < num1050 {
            r.ai[1] += 1.0;
        }
        if r.ai[1] == num1050 && input.net_mode != 1 {
            let mut c = NpcCommand::new(NPC_CMD_SERVICE);
            c.ints[0] = S_TRANSFORM_375;
            return wait(state, 2, c);
        }
    }
    wait(state, 99, NpcCommand::new(NPC_CMD_DONE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 300.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn critter(t: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, ai_style: 66, width: 16, height: 12, scale: 1.0, position_x: 320.0, position_y: 320.0, life: 5, life_max: 5, direction: 1, ai: [1.0, 0.0, 0.0, 0.0], local_ai: [0.0, 5.0, 0.0, 0.0], target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn gem_critter_lights_and_walks() {
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 66, record: critter(484), ..NpcAiState::default() };
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_PRESENTATION, P_LIGHT_484));
        let h = NpcHostResult { record: state.record, ..NpcHostResult::default() };
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.velocity_x }, 0.2);
        assert_eq!({ state.record.local_ai[1] }, 4.0);
    }

    #[test]
    fn type_374_transforms_near_a_player() {
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 66, record: critter(374), ..NpcAiState::default() };
        state.record.ai[1] = 89.0;
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, S_TRANSFORM_375));
        assert_eq!({ state.record.velocity_x }, 0.6000000238418579);
        let h = NpcHostResult { record: state.record, ..NpcHostResult::default() };
        assert_eq!({ advance(&mut state, Some(&h), &ctx, &mut rng).unwrap().kind }, NPC_CMD_DONE);
    }
}
