//! NPC AI style 20: the spike ball (`aiStyle == 20` in `NPC.AI()`, pristine NPC.cs 24683). Pure native: one call, no
//! host command; the only draw is `Main.rand.Next(15)` on the first tick.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    if state.phase != 0 {
        return Err(NPC_ERR_BAD_STATE);
    }
    let input = state.input;
    let r = &mut state.record;
    if r.ai[0] == 0.0 {
        if input.net_mode != 1 {
            target_closest(r, ctx, true)?;
            r.direction *= -1;
            r.direction_y *= -1;
            r.position_y += (r.height / 2 + 8) as f32;
            r.ai[1] = r.position_x + (r.width / 2) as f32;
            r.ai[2] = r.position_y + (r.height / 2) as f32;
            if r.direction == 0 {
                r.direction = 1;
            }
            if r.direction_y == 0 {
                r.direction_y = 1;
            }
            r.ai[3] = 1.0 + draw_max(rng, 15)? as f32 * 0.1;
            r.velocity_y = (r.direction_y * 6) as f32 * r.ai[3];
            r.ai[0] += 1.0;
            r.net_update = 1;
        } else {
            r.ai[1] = r.position_x + (r.width / 2) as f32;
            r.ai[2] = r.position_y + (r.height / 2) as f32;
        }
        return finish(state);
    }
    let num304 = 6.0 * r.ai[3];
    let num305 = 0.2 * r.ai[3];
    let num306 = num304 / num305 / 2.0;
    if r.ai[0] >= 1.0 && r.ai[0] < (num306 as i32) as f32 {
        r.velocity_y = r.direction_y as f32 * num304;
        r.ai[0] += 1.0;
        return finish(state);
    }
    if r.ai[0] >= (num306 as i32) as f32 {
        r.velocity_y = 0.0;
        r.direction_y *= -1;
        r.velocity_x = num304 * r.direction as f32;
        r.ai[0] = -1.0;
        return finish(state);
    }
    if r.direction_y > 0 {
        if r.velocity_y >= num304 {
            r.direction_y *= -1;
            r.velocity_y = num304;
        }
    } else if r.direction_y < 0 && r.velocity_y <= -num304 {
        r.direction_y *= -1;
        r.velocity_y = -num304;
    }
    if r.direction > 0 {
        if r.velocity_x >= num304 {
            r.direction *= -1;
            r.velocity_x = num304;
        }
    } else if r.direction < 0 && r.velocity_x <= -num304 {
        r.direction *= -1;
        r.velocity_x = -num304;
    }
    r.velocity_x += num305 * r.direction as f32;
    r.velocity_y += num305 * r.direction_y as f32;
    finish(state)
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn first_tick_launches_then_swings() {
        let (ps, ns) = world();
        let (r, cs) = run(advance, npc(20, 25), input(), &ps, &ns, 3, ok).unwrap();
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], 1.0);
        assert!({ r.ai }[3] >= 1.0 && { r.ai }[3] <= 2.4);
        assert_eq!({ r.direction }, -1, "faces away from the player");
        let (r2, _) = run(advance, r, input(), &ps, &ns, 4, ok).unwrap();
        assert_eq!({ r2.ai }[0], 2.0);
        let mut swing = r2;
        swing.ai[0] = -1.0;
        let (r3, _) = run(advance, swing, input(), &ps, &ns, 4, ok).unwrap();
        assert_ne!({ r3.velocity_x }, { swing.velocity_x });
    }
}
