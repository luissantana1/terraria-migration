//! NPC AI style 98 (pristine NPC.cs 40045, inline in `AI()`): the Martian drone / Tesla turret flyer family (type 515
//! etc.: hovers over the ground, dives at the player, and in ai[0] == 2 drops type 516 every 30 ticks).
//!
//! Phases:
//!   0  start: everything up to the spawn of NPC 516 in the ai[0] == 2 branch (SPAWN_NPC, server/single only) -> 1;
//!      every other path finishes in this phase.
//!   1  after the spawn: the rest of the ai[0] == 2 branch (separation, facing); done.
//!
//! No presentation or service ids. Tile facts (`WorldGen.SolidTile2`, `WorldGen.SolidTile`, `Tile.liquid`) come from
//! the native grid; peers come from the per-tick context table. No locals survive the yield.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

const PH_START: u16 = 0;
const PH_AFTER_SPAWN: u16 = 1;
/// `WG_SOLID_TILE_2` in tile_grid.rs (private there).
const WG_SOLID_TILE_2: i32 = 1;

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// Same-type active peers (not self) within `radius` of the centre: subtract `normalize(d) * k` from the velocity.
fn separate(r: &mut NpcRecord, ctx: &NpcContext, radius: f32, k: f32, extra_x: bool) {
    let (cx, cy) = r.center();
    for (i, n) in ctx.npcs.iter().enumerate() {
        if n.active != 0 && n.npc_type == r.npc_type && i as i32 != r.who_am_i {
            let (nx, ny) = n.center();
            let (dx, dy) = (nx - cx, ny - cy);
            if len(dx, dy) < radius {
                let (ux, uy) = xna_normalize(dx, dy);
                let (vx, vy) = (ux * k, uy * k);
                r.velocity_x -= vx;
                r.velocity_y -= vy;
                if extra_x {
                    r.velocity_x -= vx * 1.0f32;
                }
            }
        }
    }
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match (state.phase, host) {
        (PH_START, None) => {}
        (PH_AFTER_SPAWN, Some(_)) => {
            after_spawn_tail(&mut state.record, ctx)?;
            return done(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let input = state.input;
    let r = &mut state.record;
    r.no_tile_collide = 0;
    if r.ai[0] == 0.0 {
        target_closest(r, ctx, true)?;
        r.ai[0] = 1.0;
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
    }
    let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    let (cx, cy) = r.center();
    let flag109 = can_hit_points(cx, cy, 1, 1, p.position_x, p.position_y, 1, 1)?;
    let mut flag110 = true;
    if !flag109 || p.dead != 0 {
        flag110 = false;
    } else {
        let (pcx, pcy) = p.center();
        let tx = (pcx / 16.0) as i32;
        let ty = (pcy / 16.0) as i32;
        for x in tx - 2..=tx + 2 {
            for y in ty..=ty + 25 {
                if crate::tile_grid::projectile_worldgen_solid(WG_SOLID_TILE_2, x, y)? {
                    flag110 = false;
                }
            }
        }
    }
    if r.ai[0] < 0.0 {
        let (pcx, pcy) = p.center();
        let (mut vx, mut vy) = (pcx - cx, pcy - cy);
        let num1421 = len(vx, vy);
        if r.ai[0] == -1.0 {
            (vx, vy) = xna_normalize(vx, vy);
            if vx.is_nan() || vy.is_nan() {
                (vx, vy) = (r.direction as f32, 0.0);
            }
            let mut num1422 = 8.0f32 + num1421 / 100.0;
            let mut num1423 = 12.0f32;
            let pl = len(p.velocity_x, p.velocity_y);
            if pl > num1423 {
                num1423 = pl;
            }
            if num1422 > num1423 {
                num1422 = num1423;
            }
            vx *= num1422;
            vy *= num1422;
            let num1424 = 10.0f32;
            r.velocity_x = fna_div(r.velocity_x * (num1424 - 1.0) + vx, num1424);
            r.velocity_y = fna_div(r.velocity_y * (num1424 - 1.0) + vy, num1424);
            separate(r, ctx, 40.0, 1.0, false);
            r.rotation += r.velocity_x * 0.03f32;
            if (r.rotation as f64) < -6.2831 {
                r.rotation += 6.2831f32;
            }
            if (r.rotation as f64) > 6.2831 {
                r.rotation -= 6.2831f32;
            }
            if r.velocity_x > 0.0 {
                r.direction = 1;
            } else if r.velocity_x < 0.0 {
                r.direction = -1;
            }
            r.sprite_direction = r.direction;
        }
        r.ai[1] += 1.0;
        if r.ai[1] >= 60.0 && !flag110 {
            r.ai[0] = 0.0;
        }
    } else if r.ai[0] == 2.0 {
        r.rotation *= 0.92f32;
        if (r.rotation.abs() as f64) < 0.02 {
            r.rotation = 0.0;
        }
        let num1426 = 300;
        let (pcx, _) = p.center();
        let num1427 = (cx - pcx).abs();
        if num1427 < num1426 as f32 && can_hit_points(cx, cy, 1, 1, p.position_x, p.position_y, 1, 1)? {
            r.velocity_x *= 0.96f32;
            r.velocity_y *= 0.96f32;
            r.ai[1] += 1.0;
            if r.ai[1] == 20.0 {
                if input.net_mode != 1 {
                    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
                    c.ints[0] = cx as i32;
                    c.ints[1] = cy as i32 + 26;
                    c.ints[2] = 516;
                    c.ints[3] = 0;
                    c.ints[4] = r.target;
                    c.ints[5] = 0;
                    state.phase = PH_AFTER_SPAWN;
                    state.waiting = c.kind;
                    return Ok(c);
                }
            } else if r.ai[1] >= 30.0 {
                r.ai[1] = 0.0;
            }
            separate(r, ctx, 100.0, 0.1, false);
        } else {
            r.ai[0] = 0.0;
        }
        face_player_x(r, &p);
    }
    if r.ai[0] != 1.0 {
        return done(state);
    }
    hover(r, ctx, &p, flag109, flag110)?;
    done(state)
}

fn face_player_x(r: &mut NpcRecord, p: &NpcPlayer) {
    let (pcx, _) = p.center();
    let (cx, _) = r.center();
    if pcx < cx {
        r.direction = -1;
    } else if pcx > cx {
        r.direction = 1;
    }
    r.sprite_direction = r.direction;
}

/// The ai[0] == 2 branch after the spawn: the separation loop and the facing.
fn after_spawn_tail(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    separate(r, ctx, 100.0, 0.1, false);
    let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    face_player_x(r, &p);
    Ok(())
}

/// The ai[0] == 1 hover.
fn hover(r: &mut NpcRecord, ctx: &NpcContext, p: &NpcPlayer, flag109: bool, flag110: bool) -> Result<(), i32> {
    r.rotation *= 0.92f32;
    if (r.rotation.abs() as f64) < 0.02 {
        r.rotation = 0.0;
    }
    if flag110 {
        r.ai[0] = -1.0;
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
    }
    let num1430 = 300;
    separate(r, ctx, 50.0, 0.1, true);
    let num1432 = 800;
    let (cx, _) = r.center();
    let (pcx, _) = p.center();
    let num1433 = (cx - pcx).abs();
    if (num1433 < num1430 as f32) & flag109 {
        r.ai[0] = 2.0;
        r.ai[1] = 0.0;
    } else {
        if r.collide_x != 0 {
            r.velocity_x *= -0.5f32;
            r.ai[1] = 60.0;
            r.direction *= -1;
        }
        if r.ai[1] > 0.0 {
            r.ai[1] -= 1.0;
        } else if flag109 || num1433 > num1432 as f32 {
            r.direction = if cx > pcx { -1 } else { 1 };
        }
        let num1434 = 2.0f32;
        let num1435 = 0.1f32;
        if r.velocity_x > num1434 || r.velocity_x < -num1434 {
            if r.velocity_x.abs() < num1434 + num1435 * 2.0 {
                r.velocity_x = if r.velocity_x < 0.0 { -num1434 } else { num1434 };
            } else {
                r.velocity_x *= 0.99f32;
            }
        } else {
            r.velocity_x += r.direction as f32 * num1435;
        }
        r.sprite_direction = r.direction;
    }
    if r.collide_y != 0 {
        r.ai[2] = 60.0;
        r.direction_y *= -1;
        r.velocity_y *= -0.5f32;
    }
    if r.ai[2] > 0.0 {
        r.ai[2] -= 1.0;
    } else {
        let (cx, cy) = r.center();
        let num1436 = (cy / 16.0) as i32;
        let num1437 = ((cx - 8.0) / 16.0) as i32;
        let num1438 = 30;
        let num1439 = 15;
        let mut num1440 = 0;
        for y in num1436..num1436 + num1438 {
            for x in num1437..=num1437 + 1 {
                // A null tile throws on `.liquid` in pristine; the grid answers 0 for it.
                if crate::tile_grid::projectile_worldgen_solid_tile(x, y)? || crate::tile_grid::projectile_tile_liquid(x, y)?.1 > 0 {
                    num1440 = y - num1436;
                    break;
                }
            }
            if num1440 != 0 {
                break;
            }
        }
        if num1440 == 0 {
            r.direction_y = 1;
        } else if num1440 < num1439 {
            r.direction_y = -1;
        }
    }
    let num1443 = 2.0f32;
    let num1444 = 0.1f32;
    if r.velocity_y > num1443 || r.velocity_y < -num1443 {
        if r.velocity_y.abs() < num1443 + num1444 * 2.0 {
            r.velocity_y = if r.velocity_y < 0.0 { -num1443 } else { num1443 };
        } else {
            r.velocity_y *= 0.99f32;
        }
    } else {
        r.velocity_y += r.direction_y as f32 * num1444;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 900.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        ns[1] = NpcPeer { active: 1, npc_type: 515, width: 30, height: 30, position_x: 610.0, position_y: 300.0, ..NpcPeer::default() };
        (ps, ns)
    }

    fn drone() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 515, ai_style: 98, width: 30, height: 30, scale: 1.0, position_x: 600.0, position_y: 300.0, direction: 1, direction_y: 1, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn separation_pushes_away_from_a_close_peer() {
        let (ps, ns) = world();
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut r = drone();
        separate(&mut r, &ctx, 50.0, 0.1, true);
        assert!({ r.velocity_x } < -0.15, "x pushed twice");
    }

    #[test]
    fn spawn_resume_runs_the_tail_and_finishes() {
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 98, record: drone(), phase: PH_AFTER_SPAWN, ..NpcAiState::default() };
        state.record.target = 0;
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.sprite_direction }, 1, "player to the right");
        // A start without the native grid errors (falls back to managed) rather than panicking.
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 98, record: drone(), ..NpcAiState::default() };
        let _ = advance(&mut state, None, &ctx, &mut rng);
        // Resuming the start phase is refused.
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 98, record: drone(), ..NpcAiState::default() };
        assert_eq!(advance(&mut state, Some(&h), &ctx, &mut rng), Err(NPC_ERR_BAD_STATE));
    }
}
