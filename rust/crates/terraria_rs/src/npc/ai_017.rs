//! NPC AI style 17 (pristine NPC.cs 24161, the inline `aiStyle == 17` block): the vulture (type 61), which perches
//! until a player comes close or it is hurt, then flies at the player.
//!
//! Phases:
//!   0  everything natively (no host calls); done.

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| match state.phase {
        0 => {
            let input = state.input;
            body(&mut state.record, &input, ctx)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    })
}

fn body(r: &mut NpcRecord, input: &NpcAiInput, ctx: &NpcContext) -> Result<(), i32> {
    r.no_gravity = 1;
    if r.ai[0] == 0.0 {
        r.no_gravity = 0;
        target_closest(r, ctx, true)?;
        if input.net_mode != 1 {
            if r.velocity_x != 0.0 || r.velocity_y < 0.0 || (r.velocity_y as f64) > 0.3 {
                r.ai[0] = 1.0;
                r.net_update = 1;
            } else {
                let p = player_at(ctx, r.target)?;
                let rect = (p.position_x as i32, p.position_y as i32, p.width, p.height);
                let me = (r.position_x as i32 - 100, r.position_y as i32 - 100, r.width + 200, r.height + 200);
                if intersects(me, rect) || r.life < r.life_max {
                    r.ai[0] = 1.0;
                    r.velocity_y -= 6.0;
                    r.net_update = 1;
                }
            }
        }
    } else if player_at(ctx, r.target)?.dead == 0 {
        if r.collide_x != 0 {
            r.velocity_x = r.old_velocity_x * -0.5;
            if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < 2.0 {
                r.velocity_x = 2.0;
            }
            if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -2.0 {
                r.velocity_x = -2.0;
            }
        }
        if r.collide_y != 0 {
            r.velocity_y = r.old_velocity_y * -0.5;
            if r.velocity_y > 0.0 && r.velocity_y < 1.0 {
                r.velocity_y = 1.0;
            }
            if r.velocity_y < 0.0 && r.velocity_y > -1.0 {
                r.velocity_y = -1.0;
            }
        }
        target_closest(r, ctx, true)?;
        if r.direction == -1 && r.velocity_x > -3.0 {
            r.velocity_x -= 0.1;
            if r.velocity_x > 3.0 {
                r.velocity_x -= 0.1;
            } else if r.velocity_x > 0.0 {
                r.velocity_x -= 0.05;
            }
            if r.velocity_x < -3.0 {
                r.velocity_x = -3.0;
            }
        } else if r.direction == 1 && r.velocity_x < 3.0 {
            r.velocity_x += 0.1;
            if r.velocity_x < -3.0 {
                r.velocity_x += 0.1;
            } else if r.velocity_x < 0.0 {
                r.velocity_x += 0.05;
            }
            if r.velocity_x > 3.0 {
                r.velocity_x = 3.0;
            }
        }
        let p = player_at(ctx, r.target)?;
        let num274 = (r.position_x + (r.width / 2) as f32 - (p.position_x + (p.width / 2) as f32)).abs();
        let mut num275 = p.position_y - (r.height / 2) as f32;
        if num274 > 50.0 {
            num275 -= 100.0;
        }
        if r.position_y < num275 {
            r.velocity_y += 0.05;
            if r.velocity_y < 0.0 {
                r.velocity_y += 0.01;
            }
        } else {
            r.velocity_y -= 0.05;
            if r.velocity_y > 0.0 {
                r.velocity_y -= 0.01;
            }
        }
        if r.velocity_y < -3.0 {
            r.velocity_y = -3.0;
        }
        if r.velocity_y > 3.0 {
            r.velocity_y = 3.0;
        }
    }
    if r.wet != 0 {
        if r.velocity_y > 0.0 {
            r.velocity_y *= 0.95;
        }
        r.velocity_y -= 0.5;
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
        target_closest(r, ctx, true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn perched_vulture_wakes_when_close_then_flies() {
        let t = world();
        let mut r = npc(17, 61);
        r.position_x = 1150.0;
        r.position_y = 880.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(cs.is_empty());
        assert_eq!({ out.ai }[0], 1.0);
        assert_eq!({ out.velocity_y }, -6.0);
        assert_eq!({ out.target }, 0);
        let (out2, _) = run(advance, out, NpcAiInput::default(), &t, 1, ok);
        assert!(({ out2.velocity_x } - 0.1).abs() < 1e-6, "accelerates toward the player");
        let far = npc(17, 61);
        let (out3, _) = run(advance, far, NpcAiInput::default(), &t, 1, ok);
        assert_eq!({ out3.ai }[0], 0.0, "stays perched");
    }
}
