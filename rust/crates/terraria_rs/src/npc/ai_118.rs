//! NPC AI style 118, `NPC.AI_118_Seahorses` (pristine NPC.cs 47646): the seahorse swims along a heading kept in
//! `ai[0]` and re-rolled every 450..600 ticks, bouncing off walls and the water surface.
//!
//! Fully native: one phase, no host commands. `Collision.GetWaterLineIterate` reads the native tile grid (with no grid
//! the call errors and falls back to managed). Draws: `Next(450, 600)` then `NextFloat()`, in pristine order.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// `Collision.GetWaterLineIterate(X, Y, out waterLineHeight)`: the waterline height when the column holds liquid.
pub(super) fn water_line_iterate(x: i32, mut y: i32) -> Result<Option<f32>, i32> {
    // `Framing.GetTileSafely(X, Y).liquid`: an absent or out-of-range tile reads as liquid 0.
    while y > 0 && crate::tile_grid::projectile_tile_liquid(x, y)?.1 > 0 {
        y -= 1;
    }
    y += 1;
    // `Main.tile[X, Y]` / `Main.tile[X, Y - 1]` throw outside the array; the grid bounds stand in for it.
    let (present, liquid, _) = crate::tile_grid::projectile_tile_liquid(x, y)?;
    let _ = present;
    if liquid > 0 {
        let above = crate::tile_grid::projectile_tile_liquid(x, y - 1)?.1 as i32;
        let mut h = (y * 16) as f32;
        h -= (above / 16) as f32;
        return Ok(Some(h));
    }
    Ok(None)
}

fn to_rotation_vector2(f: f32) -> (f32, f32) {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}

fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, _ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_some() || state.phase != 0 {
        return Err(NPC_ERR_BAD_STATE);
    }
    let r = &mut state.record;
    r.no_gravity = r.wet;
    let (cx, cy) = r.center();
    let (tx, ty) = ((cx as i32) >> 4, (cy as i32) >> 4);
    if tx < 0 || ty < 0 || tx >= state.input.max_tiles_x || ty >= state.input.max_tiles_y {
        return Err(NPC_ERR_BAD_STATE);
    }
    let water_line = water_line_iterate(tx, ty)?.unwrap_or(0.0);
    let flag = water_line > 0.0 && r.position_y - water_line < 20.0;
    if r.wet == 0 {
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.95;
        }
        r.rotation += (r.velocity_x + r.velocity_y) / 2.0 * 0.05;
    } else {
        r.ai[1] -= 1.0;
        if r.ai[1] <= 0.0 {
            let (dx, dy) = to_rotation_vector2(r.ai[0]);
            r.velocity_x += dx * 0.06;
            r.velocity_y += dy * 0.06;
            let num = length(r.velocity_x, r.velocity_y);
            if num > 3.0 || num < -3.0 {
                r.velocity_x = 3.0f32.min((-3.0f32).max(r.velocity_x));
                r.ai[1] = rng.next_range(450, 600).map_err(|_| NPC_ERR_RNG)? as f32;
                r.ai[0] = rng.next_double() as f32 * (std::f32::consts::PI * 2.0);
                if flag && r.ai[0] > std::f32::consts::PI {
                    r.ai[0] -= std::f32::consts::PI;
                }
                r.net_update = 1;
            }
        } else {
            r.velocity_x *= 0.95;
            r.velocity_y *= 0.95;
        }
        r.rotation = r.velocity_x * 0.1;
    }
    let flag2 = r.collide_y != 0 && r.wet != 0 && (!flag || r.velocity_y < 0.0);
    if r.collide_x != 0 || flag2 {
        let (mut vx, mut vy) = to_rotation_vector2(r.ai[0]);
        if r.collide_x != 0 {
            vx *= -1.0;
        }
        if flag2 {
            vy *= -1.0;
        }
        r.ai[0] = to_rotation(vx, vy);
        let speed = length(r.velocity_x, r.velocity_y);
        let (dx, dy) = to_rotation_vector2(r.ai[0]);
        r.velocity_x = dx * speed;
        r.velocity_y = dy * speed;
        r.net_update = 1;
    }
    state.phase = 1;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A `w` x `h` native grid; `liquid(x, y)` gives each cell's liquid. Hold the returned guard while the grid is used.
    pub(in crate::npc) fn grid(w: i32, h: i32, liquid: impl Fn(usize, usize) -> u8) -> std::sync::MutexGuard<'static, ()> {
        grid_tiles(w, h, |x, y| crate::tile_grid::TileRecord { present: 1, liquid: liquid(x, y), ..crate::tile_grid::TileRecord::default() })
    }

    /// A `w` x `h` native grid with every cell from `tile(x, y)` and no solid rules.
    pub(in crate::npc) fn grid_tiles(w: i32, h: i32, tile: impl Fn(usize, usize) -> crate::tile_grid::TileRecord) -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(w, h, std::mem::size_of::<crate::tile_grid::TileRecord>() as i32, &mut tiles), 0);
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(zero.as_ptr(), zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(zero.as_ptr(), 1024, 18), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(zero.as_ptr(), 1024), 0);
        for x in 0..w as usize {
            for y in 0..h as usize {
                unsafe { *tiles.add(x * h as usize + y) = tile(x, y) }
            }
        }
        guard
    }

    fn run(r: NpcRecord, seed: i32) -> NpcRecord {
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 118, input, record: r, ..NpcAiState::default() };
        let c = advance(&mut state, None, &ctx, &mut rng).expect("run");
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        state.record
    }

    fn seahorse() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 626, ai_style: 118, position_x: 500.0, position_y: 600.0, width: 16, height: 16, ..NpcRecord::default() }
    }

    #[test]
    fn swims_and_rerolls_its_heading() {
        let _g = grid(64, 64, |_, y| if y >= 30 { 255 } else { 0 });
        let mut s = seahorse();
        s.wet = 1;
        s.ai = [0.0, 1.0, 0.0, 0.0];
        s.velocity_x = 2.99;
        let r = run(s, 3);
        assert_eq!({ r.no_gravity }, 1);
        assert!({ r.ai }[1] >= 450.0 && { r.ai }[1] < 600.0, "re-rolled timer");
        assert!({ r.velocity_x } <= 3.0);
        assert_eq!({ r.net_update }, 1);
        // The waterline is at y = 30 * 16 = 480; the seahorse at 600 is deeper than 20 px: no surface clamp.
        assert_eq!(water_line_iterate(31, 37).unwrap(), Some(480.0));
    }

    #[test]
    fn dry_seahorse_rolls_and_bounces() {
        let _g = grid(64, 64, |_, _| 0);
        let mut s = seahorse();
        s.velocity_x = 1.0;
        s.collide_x = 1;
        s.ai[0] = 0.0;
        let r = run(s, 4);
        assert_eq!({ r.no_gravity }, 0);
        assert!(({ r.ai }[0] - std::f32::consts::PI).abs() < 1e-5, "heading flipped");
        assert!(({ r.velocity_x } + 0.95).abs() < 1e-5);
    }
}
