//! NPC AI style 96 (pristine NPC.cs 39852): hover 250 px above the target and drop a projectile 539 every 70 ticks.
//!
//! Phases:
//!   0  TargetClosest, the desired velocity, SimpleFlyMovement, rotation, the ai[0] counter; at 70 on a non-client the
//!      `RotatedByRandom` re-roll (native draws) and SPAWN_PROJECTILE 539 -> 1, else done.
//!   1  done.
//! No presentation or service ids.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// `NPC.SimpleFlyMovement`.
pub(super) fn simple_fly_movement(r: &mut NpcRecord, dx: f32, dy: f32, move_speed: f32) {
    if r.velocity_x < dx {
        r.velocity_x += move_speed;
        if r.velocity_x < 0.0 && dx > 0.0 {
            r.velocity_x += move_speed;
        }
    } else if r.velocity_x > dx {
        r.velocity_x -= move_speed;
        if r.velocity_x > 0.0 && dx < 0.0 {
            r.velocity_x -= move_speed;
        }
    }
    if r.velocity_y < dy {
        r.velocity_y += move_speed;
        if r.velocity_y < 0.0 && dy > 0.0 {
            r.velocity_y += move_speed;
        }
    } else if r.velocity_y > dy {
        r.velocity_y -= move_speed;
        if r.velocity_y > 0.0 && dy < 0.0 {
            r.velocity_y -= move_speed;
        }
    }
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {}
        (1, Some(h)) => {
            if h.status != 0 {
                return Err(NPC_ERR_BAD_HOST);
            }
            return done(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let num1403 = 5.0f32;
    let move_speed = 0.15f32;
    let r = &mut state.record;
    target_closest(r, ctx, true)?;
    let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    let (pcx, pcy) = p.center();
    let (cx, cy) = r.center();
    let mut dx = (pcx - cx) + 0.0f32;
    let mut dy = (pcy - cy) + -250.0f32;
    let len = ((dx * dx + dy * dy) as f64).sqrt() as f32;
    if len < 20.0 {
        dx = r.velocity_x;
        dy = r.velocity_y;
    } else {
        let k = if len < 40.0 {
            num1403 * 0.35f32
        } else if len < 80.0 {
            num1403 * 0.65f32
        } else {
            num1403
        };
        let (nx, ny) = xna_normalize(dx, dy);
        dx = nx * k;
        dy = ny * k;
    }
    simple_fly_movement(r, dx, dy, move_speed);
    r.rotation = r.velocity_x * 0.1f32;
    r.ai[0] += 1.0;
    if !(r.ai[0] >= 70.0) {
        return done(state);
    }
    r.ai[0] = 0.0;
    if state.input.net_mode == 1 {
        return done(state);
    }
    let (mut vx, mut vy) = (0.0f32, 0.0f32);
    let mut guard = 0;
    while vx.abs() < 1.5 {
        guard += 1;
        if guard > 100_000 {
            return Err(NPC_ERR_BAD_STATE);
        }
        let radians = rng.next_double() * 1.5707963705062866 - rng.next_double() * 1.5707963705062866;
        let (x, y) = rotated_by(0.0, 1.0, radians);
        vx = x * 5.0;
        vy = y * 3.0;
    }
    let r = &state.record;
    let (cx, cy) = r.center();
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = cx;
    c.floats[1] = cy;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c.floats[4] = 0.0;
    c.floats[5] = 0.0;
    c.floats[6] = r.who_am_i as f32;
    c.ints[0] = 539;
    c.ints[1] = 60;
    c.ints[2] = state.input.my_player;
    state.phase = 1;
    state.waiting = c.kind;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ai0: f32, rng: &mut UnifiedRandom) -> (NpcAiState, NpcCommand) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1000.0, position_y: 600.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 96, ..NpcAiState::default() };
        state.record = NpcRecord { active: 1, who_am_i: 7, width: 40, height: 40, position_x: 500.0, position_y: 500.0, target: 255, old_target: 255, ..NpcRecord::default() };
        state.record.ai[0] = ai0;
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let c = advance(&mut state, None, &ctx, rng).unwrap();
        (state, c)
    }

    #[test]
    fn flies_towards_the_spot_above_the_player() {
        let mut rng = UnifiedRandom::new(5);
        let (state, c) = run(0.0, &mut rng);
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.target }, 0);
        assert!({ state.record.velocity_x } > 0.0);
        assert!({ state.record.velocity_y } < 0.0);
        assert_eq!({ state.record.ai }[0], 1.0);
    }

    #[test]
    fn drops_a_bomb_every_70_ticks() {
        let mut rng = UnifiedRandom::new(5);
        let (mut state, c) = run(69.0, &mut rng);
        assert_eq!({ c.kind }, NPC_CMD_SPAWN_PROJECTILE);
        assert_eq!({ c.ints }[0], 539);
        assert!({ c.floats }[2].abs() >= 1.5);
        assert_eq!({ c.floats }[6], 7.0);
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
    }
}
