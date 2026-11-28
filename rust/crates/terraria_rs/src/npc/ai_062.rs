//! NPC AI style 62, the Elf Copter (pristine `NPC.AI()` inline block, NPC.cs 34271): hover at range and fire bursts.
//! Native: everything; the shot is a plain SPAWN_PROJECTILE command.

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

const PH_DONE: u16 = 1;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            target_closest(r, ctx, true)?;
            r.rotation = r.velocity_x.abs() * r.direction as f32 * 0.1;
            r.sprite_direction = r.direction;
            let mut num1009 = 7.0f32;
            let (cx, cy) = r.center();
            let v120x = cx + (r.direction * 20) as f32;
            let v120y = cy + 6.0;
            let p = player(ctx, r.target);
            let mut n1010 = p.position_x + p.width as f32 * 0.5 - v120x;
            let mut n1011 = p.position_y - v120y;
            let mut n1012 = len(n1010, n1011);
            let mut n1013 = num1009 / n1012;
            n1010 *= n1013;
            n1011 *= n1013;
            let (pcx, pcy) = p.center();
            let flag67 = can_hit_points(cx, cy, 1, 1, pcx, pcy, 1, 1)?;
            if input.day_time != 0 {
                let k = 60.0f32;
                r.velocity_x = (r.velocity_x * (k - 1.0) - n1010) / k;
                r.velocity_y = (r.velocity_y * (k - 1.0) - n1011) / k;
                encourage_despawn(r, 10);
                return done(state);
            }
            if n1012 > 600.0 || !flag67 {
                let k = 60.0f32;
                r.velocity_x = (r.velocity_x * (k - 1.0) + n1010) / k;
                r.velocity_y = (r.velocity_y * (k - 1.0) + n1011) / k;
                return done(state);
            }
            r.velocity_x *= 0.98;
            r.velocity_y *= 0.98;
            if r.velocity_x.abs() < 1.0 && r.velocity_y.abs() < 1.0 && input.net_mode != 1 {
                r.local_ai[0] += 1.0;
                if r.local_ai[0] >= 15.0 {
                    r.local_ai[0] = 0.0;
                    n1010 = p.position_x + p.width as f32 * 0.5 - v120x;
                    n1011 = pcy - v120y;
                    n1010 += nrange(rng, -35, 36)? as f32;
                    n1011 += nrange(rng, -35, 36)? as f32;
                    n1010 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.015;
                    n1011 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.015;
                    n1012 = len(n1010, n1011);
                    num1009 = 10.0;
                    n1013 = num1009 / n1012;
                    n1010 *= n1013;
                    n1011 *= n1013;
                    n1010 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.0125;
                    n1011 *= 1.0 + nrange(rng, -20, 21)? as f32 * 0.0125;
                    let c = proj(&input, v120x, v120y, n1010, n1011, 180, 32, 0.0, 0.0, 0.0);
                    return yld(state, PH_DONE, c);
                }
            }
            done(state)
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn far_target_closes_in() {
        // Its own empty grid (held for the test): the style's collision reads the native grid, and another test's
        // smaller grid (or none) made this test order-dependent (it failed when run alone).
        let _grid = super::super::ai_118::tests::grid_tiles(200, 200, |_, _| crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() });
        let (ps, ns) = world(2000.0, 1000.0);
        let r = npc(62, 347, 1000.0, 1000.0, 40, 40);
        let input = NpcAiInput { max_tiles_x: 200, max_tiles_y: 200, ..NpcAiInput::default() };
        let (r2, cs) = run(62, r, input, &ps, &ns, 1, ok);
        assert!(cs.is_empty());
        assert!({ r2.velocity_x } > 0.0);
        assert_eq!({ r2.sprite_direction }, 1);
    }
}
