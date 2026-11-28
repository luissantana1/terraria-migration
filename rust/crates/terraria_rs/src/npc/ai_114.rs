//! NPC AI style 114, `NPC.AI_114_Dragonflies` (pristine NPC.cs 48294).
//!
//! Phases:
//!   0  the one-time home roll, the hover/dart state machine (draws native, tile probes on the native grid), direction,
//!      wet, the localAI[1] countdown; every 15 ticks service 11400 (the flee scan) -> 1, else done.
//!   1  no threat and a non-client close to home: service 11401 (the perch search) -> 2, else done.
//!   2  done.
//!
//! Ids:
//!   service 11400  the pristine flee block in C# (`Main.npc` damage/friendly/Hitbox and `Main.player` Hitbox
//!                  distances; the peer table has no `damage`): writes velocity, ai[0..3] and netUpdate when something
//!                  is near. bool_value = something was near (`num6 > 0`).
//!   service 11401  the pristine perch block in C# from `int maxValue = 30` on: the cattail tile check, `Next(maxValue)`,
//!                  FindCattailTop, the WorldGen.SolidTile column scan and `Next(3, 6)`; writes ai[2], ai[3], netUpdate.
//! Tiles: `Main.tile[x, y]` probes read the native grid (`projectile_golf_cell`); a cell outside the grid reads as a
//! null tile (pristine would throw there). With no grid the call errors and falls back to managed.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_FLEE: i32 = npc_family_id(114, 0);
pub const S_PERCH: i32 = npc_family_id(114, 1);

fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}
/// `NextVector2Unit()`: `(0f + 2π * NextFloat()).ToRotationVector2()`.
fn next_unit(rng: &mut UnifiedRandom) -> (f32, f32) {
    let a = 0.0f32 + std::f32::consts::PI * 2.0 * next_float(rng);
    ((a as f64).cos() as f32, (a as f64).sin() as f32)
}
/// `NextVector2Circular(w, h)`: `Unit * (w, h) * NextFloat()`.
fn next_circular(rng: &mut UnifiedRandom, w: f32, h: f32) -> (f32, f32) {
    let (ux, uy) = next_unit(rng);
    let f = next_float(rng);
    (ux * w * f, uy * h * f)
}
fn next_circular_edge(rng: &mut UnifiedRandom, w: f32, h: f32) -> (f32, f32) {
    let (ux, uy) = next_unit(rng);
    (ux * w, uy * h)
}
/// `(NextVector2Circular(5, 3) + NextVector2CircularEdge(5, 3)) * 0.4f`.
fn wander(rng: &mut UnifiedRandom) -> (f32, f32) {
    let (ax, ay) = next_circular(rng, 5.0, 3.0);
    let (bx, by) = next_circular_edge(rng, 5.0, 3.0);
    ((ax + bx) * 0.4f32, (ay + by) * 0.4f32)
}

fn distance(r: &NpcRecord, x: f32, y: f32) -> f32 {
    let (cx, cy) = r.center();
    let (dx, dy) = (cx - x, cy - y);
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}
/// `DirectionTo(v)`: `Vector2.Normalize(v - Center)`.
fn direction_to(r: &NpcRecord, x: f32, y: f32) -> (f32, f32) {
    let (cx, cy) = r.center();
    xna_normalize(x - cx, y - cy)
}

/// `Main.tile[x, y]` as (nactive && tileSolid, liquid); None for a null tile or a cell outside the grid.
fn cell(x: i32, y: i32) -> Result<Option<(bool, u8)>, i32> {
    Ok(crate::tile_grid::projectile_golf_cell(x, y)?.map(|c| (c.nactive && c.solid, c.liquid)))
}

fn wait(state: &mut NpcAiState, phase: u16, id: i32) -> Result<NpcCommand, i32> {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, _ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match (state.phase, host) {
        (0, None) => {}
        (1, Some(h)) => {
            if h.bool_value != 0 {
                return done(state);
            }
            let r = &state.record;
            let (cx, cy) = r.center();
            let (dx, dy) = (r.ai[2] - cx, r.ai[3] - cy);
            let len = ((dx * dx + dy * dy) as f64).sqrt() as f32;
            if state.input.net_mode == 1 || !(len < 16.0) {
                return done(state);
            }
            return wait(state, 2, S_PERCH);
        }
        (2, Some(_)) => return done(state),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let net_mode = state.input.net_mode;
    let r = &mut state.record;
    if r.local_ai[0] == 0.0 && net_mode != 1 {
        r.local_ai[0] = 1.0;
        let (cx, cy) = r.center();
        r.ai[2] = cx;
        r.ai[3] = cy;
        let (vx, vy) = wander(rng);
        r.velocity_x = vx;
        r.velocity_y = vy;
        r.ai[1] = 0.0;
        r.ai[0] = 1.0;
        r.net_update = 1;
    }
    match r.ai[0] as i32 {
        0 => {
            r.velocity_x *= 0.94f32;
            r.velocity_y *= 0.94f32;
            if net_mode != 1 {
                r.ai[1] += 1.0;
                let bound = (60 + rng.next_max(60).map_err(|_| NPC_ERR_RNG)?) as f32;
                if r.ai[1] >= bound {
                    let (hx, hy) = (r.ai[2], r.ai[3]);
                    if distance(r, hx, hy) > 96.0 {
                        let (nx, ny) = direction_to(r, hx, hy);
                        r.velocity_x = nx * 3.0;
                        r.velocity_y = ny * 3.0;
                    } else if distance(r, hx, hy) > 16.0 {
                        let (nx, ny) = direction_to(r, hx, hy);
                        let (ox, oy) = next_circular(rng, 1.0, 0.5);
                        r.velocity_x = nx * 1.0 + ox;
                        r.velocity_y = ny * 1.0 + oy;
                    } else {
                        let (vx, vy) = wander(rng);
                        r.velocity_x = vx;
                        r.velocity_y = vy;
                    }
                    r.ai[1] = 0.0;
                    r.ai[0] = 1.0;
                    r.net_update = 1;
                }
            }
        }
        1 => {
            let mut num = 4.0f32;
            if distance(r, r.ai[2], r.ai[3]) > 112.0 {
                num = 200.0;
            }
            r.ai[1] += 1.0;
            if r.ai[1] >= num {
                r.ai[1] = 0.0;
                r.ai[0] = 0.0;
                r.net_update = 1;
            }
            let (cx, cy) = r.center();
            let x = cx as i32 / 16;
            let y0 = cy as i32 / 16;
            for i in y0..y0 + 3 {
                if let Some((solid, liquid)) = cell(x, i)? {
                    if solid || liquid > 0 {
                        if r.velocity_y > 0.0 {
                            r.velocity_y *= 0.9f32;
                        }
                        r.velocity_y -= 0.2f32;
                    }
                }
            }
            if r.velocity_y < 0.0 {
                let mut flag = false;
                for j in y0..y0 + 30 {
                    if let Some((solid, _)) = cell(x, j)? {
                        if solid {
                            flag = true;
                            break;
                        }
                    }
                }
                if !flag && r.velocity_y < 0.0 {
                    r.velocity_y *= 0.9f32;
                }
            }
        }
        _ => {}
    }
    if r.velocity_x != 0.0 {
        r.direction = if r.velocity_x > 0.0 { 1 } else { -1 };
    }
    if r.wet != 0 {
        r.velocity_y = -3.0;
    }
    if r.local_ai[1] > 0.0 {
        r.local_ai[1] -= 1.0;
        return done(state);
    }
    r.local_ai[1] = 15.0;
    wait(state, 1, S_FLEE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        (vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS])
    }

    #[test]
    fn first_tick_rolls_home_and_asks_for_the_flee_scan() {
        let (ps, ns) = tables();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 114, ..NpcAiState::default() };
        state.record = NpcRecord { active: 1, width: 10, height: 10, position_x: 100.0, position_y: 100.0, ..NpcRecord::default() };
        // ai[0] = 1 after the roll; the tile probe needs a grid, so start in state 0 by pre-setting localAI[0].
        state.record.local_ai[0] = 1.0;
        state.record.ai = [0.0, 0.0, 105.0, 105.0];
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(3);
        state.record.velocity_x = 1.0;
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!({ c.ints }[0], S_FLEE);
        assert_eq!({ state.record.local_ai }[1], 15.0);
        assert!(({ state.record.velocity_x } - 0.94).abs() < 1e-6);
        assert_eq!({ state.record.ai }[1], 1.0);
        // Nothing near; at home: the perch search.
        let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.ints }[0], S_PERCH);
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
    }

    #[test]
    fn wander_roll_is_bounded() {
        let mut rng = UnifiedRandom::new(9);
        for _ in 0..100 {
            let (x, y) = wander(&mut rng);
            assert!(x.abs() <= 4.0 + 1e-4 && y.abs() <= 2.4 + 1e-4);
        }
        let (ps, ns) = tables();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 114, ..NpcAiState::default() };
        state.record = NpcRecord { active: 1, width: 10, height: 10, local_ai: [1.0, 5.0, 0.0, 0.0], ..NpcRecord::default() };
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.local_ai }[1], 4.0);
    }
}
