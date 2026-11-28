//! NPC AI style 115, `NPC.AI_115_LadyBugs` (pristine NPC.cs 48158).
//!
//! Phases:
//!   0  the non-client re-roll (all draws native, TargetClosest), `scale = ai[1]`; flying (ai[2] == 0) asks service
//!      11500 for `Main.windSpeedTarget` -> 1; walking runs natively (tile probes on the native grid) and finishes.
//!   1  the flying branch with the wind, then the direction; done.
//!
//! Ids: service 11500 -> float_value = `Main.windSpeedTarget`.
//! Tiles: `Main.tile[x, y]` probes read the native grid (`projectile_golf_cell`); a cell outside the grid reads as a
//! null tile (pristine would throw there). With no grid the call errors and falls back to managed.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_WIND: i32 = npc_family_id(115, 0);

const TWO_PI: f32 = std::f32::consts::PI * 2.0;

fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}
fn next_float_direction(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32 * 2.0 - 1.0
}

/// `Entity.Distance(v)`: `Vector2.Distance(Center, v)`.
fn distance(r: &NpcRecord, x: f32, y: f32) -> f32 {
    let (cx, cy) = r.center();
    let (dx, dy) = (cx - x, cy - y);
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}
/// `Entity.AngleTo(v)`.
fn angle_to(r: &NpcRecord, x: f32, y: f32) -> f32 {
    let (cx, cy) = r.center();
    ((y - cy) as f64).atan2((x - cx) as f64) as f32
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Main.tile[x, y]` as (nactive && tileSolid, liquid); None for a null tile or a cell outside the grid.
fn cell(x: i32, y: i32) -> Result<Option<(bool, u8)>, i32> {
    Ok(crate::tile_grid::projectile_golf_cell(x, y)?.map(|c| (c.nactive && c.solid, c.liquid)))
}

/// TargetClosest, then the angle roll: `NextFloat() * mul + add`, or aim at a far player.
fn reroll(r: &mut NpcRecord, ctx: &NpcContext, rng: &mut UnifiedRandom, mul: f32, add: f32) -> Result<(), i32> {
    target_closest(r, ctx, true)?;
    r.ai[0] = next_float(rng) * mul + add;
    let (px, py) = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?.center();
    if distance(r, px, py) > 700.0 {
        r.ai[0] = angle_to(r, px, py) + next_float_direction(rng) * 0.3f32;
    }
    r.net_update = 1;
    Ok(())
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
            fly(&mut state.record, h.float_value)?;
            face(&mut state.record);
            return done(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let r = &mut state.record;
    if state.input.net_mode != 1 {
        if r.ai[1] == 0.0 {
            r.ai[1] = next_float(rng) * 0.2f32 + 0.7f32;
            r.net_update = 1;
        }
        r.local_ai[0] -= 1.0;
        if r.local_ai[0] <= 0.0 {
            r.local_ai[0] = rng.next_range(60, 181).map_err(|_| NPC_ERR_RNG)? as f32;
            if rng.next_max(5).map_err(|_| NPC_ERR_RNG)? == 0 {
                if r.ai[2] == 0.0 {
                    r.ai[2] = 1.0;
                    r.ai[0] = 0.0;
                    r.net_update = 1;
                } else if r.ai[2] == 1.0 {
                    r.ai[2] = 0.0;
                    // Pristine: TargetClosest(); ai[2] = 0; then the roll. ai[2] is not read by TargetClosest.
                    reroll(r, ctx, rng, TWO_PI, 0.0)?;
                }
            }
            reroll(r, ctx, rng, TWO_PI, 0.0)?;
        }
    }
    r.scale = r.ai[1];
    if r.ai[2] == 0.0 {
        let mut c = NpcCommand::new(NPC_CMD_SERVICE);
        c.ints[0] = S_WIND;
        state.phase = 1;
        state.waiting = c.kind;
        return Ok(c);
    }
    if walk(r, ctx, rng)? {
        // The liquid hop returns before the direction update.
        return done(state);
    }
    face(r);
    done(state)
}

fn face(r: &mut NpcRecord) {
    r.direction = if r.velocity_x > 0.0 { 1 } else { -1 };
}

fn fly(r: &mut NpcRecord, wind: f32) -> Result<(), i32> {
    let a = r.ai[0];
    let mut vx = (a as f64).cos() as f32 * 1.0f32;
    let vy = (a as f64).sin() as f32 * 1.0f32;
    vx += wind * 0.8f32;
    r.velocity_x = lerp(r.velocity_x, vx, 0.0125f32);
    r.velocity_y = lerp(r.velocity_y, vy, 0.0125f32);
    if r.velocity_y > 0.0 {
        let num = 4;
        let (cx, cy) = r.center();
        let x = cx as i32 / 16;
        let y0 = cy as i32 / 16;
        for i in y0..y0 + num {
            if let Some((solid, liquid)) = cell(x, i)? {
                if solid || liquid > 0 {
                    r.ai[0] = 0.0 - r.ai[0];
                    if r.velocity_y > 0.0 {
                        r.velocity_y *= 0.9f32;
                    }
                }
            }
        }
    }
    if r.velocity_y < 0.0 {
        let num4 = 30;
        let mut flag = false;
        let (cx, cy) = r.center();
        let x = cx as i32 / 16;
        let y0 = cy as i32 / 16;
        for j in y0..y0 + num4 {
            if let Some((solid, liquid)) = cell(x, j)? {
                if solid || liquid > 0 {
                    flag = true;
                }
            }
        }
        if !flag {
            r.ai[0] = 0.0 - r.ai[0];
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.9f32;
            }
        }
    }
    if r.collide_x != 0 {
        r.ai[0] = 0.0 - r.ai[0] + std::f32::consts::PI;
        r.velocity_x *= -0.2f32;
    }
    Ok(())
}

/// The walking branch; true when the liquid hop returned early.
fn walk(r: &mut NpcRecord, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<bool, i32> {
    if r.velocity_y > 0.0 {
        let num7 = 4;
        let (cx, cy) = r.center();
        let x = cx as i32 / 16 + r.direction;
        let y0 = cy as i32 / 16;
        for k in y0..y0 + num7 {
            if let Some((_, liquid)) = cell(x, k)? {
                if liquid > 0 {
                    r.velocity_y = -1.0;
                    r.ai[2] = 0.0;
                    // Pristine: TargetClosest(); velocity.Y = -1; ai[2] = 0; then the roll (neither field is read by
                    // TargetClosest).
                    reroll(r, ctx, rng, std::f32::consts::PI / 4.0, -(std::f32::consts::PI / 2.0))?;
                    return Ok(true);
                }
            }
        }
    }
    if r.velocity_y != 0.0 {
        r.velocity_x *= 0.98f32;
        r.velocity_y = lerp(r.velocity_y, 2.0, 0.005f32);
    } else {
        let d = r.direction as f32;
        r.velocity_x = lerp(r.velocity_x, 1.0 * d, 0.05f32);
        r.velocity_y = lerp(r.velocity_y, 0.0 * d, 0.05f32);
        r.velocity_y += 0.2f32;
        if r.collide_x != 0 {
            r.direction *= -1;
            r.velocity_x *= -0.2f32;
            r.net_update = 1;
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 300.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    #[test]
    fn rolls_scale_and_asks_for_wind() {
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 115, ..NpcAiState::default() };
        state.record = NpcRecord { active: 1, width: 10, height: 10, position_x: 200.0, position_y: 200.0, target: 255, old_target: 255, ..NpcRecord::default() };
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(11);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_SERVICE);
        assert_eq!({ c.ints }[0], S_WIND);
        let s = { state.record.scale };
        assert!((0.7..=0.9).contains(&s));
        assert!({ state.record.local_ai }[0] >= 60.0);
        assert_eq!({ state.record.target }, 0);
        // Resuming runs the flight; without a tile grid the probe errors (falls back to managed) unless vy == 0.
        let h = NpcHostResult { float_value: 0.0, record: state.record, record_changed: 1, ..NpcHostResult::default() };
        let mut s2 = state;
        let _ = advance(&mut s2, Some(&h), &ctx, &mut rng);
    }

    #[test]
    fn walking_on_ground_accelerates_along_direction() {
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 115, ..NpcAiState::default() };
        state.record = NpcRecord { active: 1, width: 10, height: 10, position_x: 200.0, position_y: 200.0, direction: 1, target: 0, ..NpcRecord::default() };
        state.record.ai = [1.0, 0.8, 1.0, 0.0];
        state.record.local_ai[0] = 50.0;
        let input = NpcAiInput { net_mode: 0, ..NpcAiInput::default() };
        state.input = input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(11);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert!({ state.record.velocity_x } > 0.0);
        assert!(({ state.record.velocity_y } - 0.2).abs() < 1e-6);
        assert_eq!({ state.record.direction }, 1);
        assert_eq!({ state.record.scale }, 0.8);
    }
}
