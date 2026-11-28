//! NPC AI style 71, the Sharkron (pristine NPC.cs 35316, `aiStyle == 71`), as a phase machine over the shared pump.
//!
//! Native: the whole simulation (rise, the type 373 sway, the dive, the solid-collision checks). Host
//! (NpcStyle71.cs): the dive sound is a SOUND command (4, style 19); service 7100 is the death in a block
//! (DeathSound, life = 0, HitEffect, active = false).

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_DIE: i32 = npc_family_id(71, 0); // DeathSound at position, life = 0, HitEffect(), active = false

const PI: f32 = std::f32::consts::PI;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let r = &mut state.record;
            r.no_tile_collide = 1;
            let num1077 = 90.0f32;
            if r.target < 0 || r.target == 255 || player(ctx, r.target)?.dead != 0 {
                target_closest(r, ctx, false)?;
                r.direction = 1;
                r.net_update = 1;
            }
            if r.ai[0] == 0.0 {
                r.ai[1] += 1.0;
                r.no_gravity = 1;
                r.dont_take_damage = 1;
                r.velocity_y = r.ai[3];
                if r.npc_type == 373 {
                    let num1078 = PI / 30.0;
                    let num1079 = r.ai[2];
                    let dir = (-r.direction) as f32;
                    let mut num1080 = (((num1078 * r.local_ai[1]) as f64).cos() - 0.5) as f32 * num1079;
                    r.position_x -= num1080 * dir;
                    r.local_ai[1] += 1.0;
                    let c = ((num1078 * r.local_ai[1]) as f64).cos();
                    num1080 = (c - 0.5) as f32 * num1079;
                    r.position_x += num1080 * dir;
                    if (c - 0.5).abs() > 0.25 {
                        r.sprite_direction = if !(c - 0.5 >= 0.0) { 1 } else { -1 };
                    }
                    r.rotation = r.velocity_y * r.sprite_direction as f32 * 0.1;
                    if (r.rotation as f64) < -0.2 {
                        r.rotation = -0.2;
                    }
                    if (r.rotation as f64) > 0.2 {
                        r.rotation = 0.2;
                    }
                    r.alpha -= 6;
                    if r.alpha < 0 {
                        r.alpha = 0;
                    }
                }
                if r.ai[1] >= num1077 {
                    r.ai[0] = 1.0;
                    r.ai[1] = 0.0;
                    if !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                        r.ai[1] = 1.0;
                    }
                    let (cx, cy) = r.center();
                    return yield_cmd(state, 1, sound(4, cx as i32, cy as i32, 19));
                }
                return finish(state);
            }
            if r.ai[0] != 1.0 {
                return finish(state);
            }
            r.no_gravity = 1;
            if !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                if r.ai[1] < 1.0 {
                    r.ai[1] = 1.0;
                }
            } else {
                r.alpha -= 15;
                if r.alpha < 150 {
                    r.alpha = 150;
                }
            }
            if r.ai[1] >= 1.0 {
                r.alpha -= 60;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
                r.dont_take_damage = 0;
                r.ai[1] += 1.0;
                if solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                    return yield_cmd(state, 2, service(S_DIE, &[], &[]));
                }
            }
            if r.ai[1] >= 60.0 {
                r.no_gravity = 0;
            }
            r.rotation = to_rotation(r.velocity_x, r.velocity_y);
            if r.direction == -1 {
                r.rotation += PI;
            }
            finish(state)
        }
        1 => {
            host.take();
            let r = &mut state.record;
            target_closest(r, ctx, true)?;
            r.sprite_direction = r.direction;
            let p = player(ctx, r.target)?;
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            let (vx, vy) = normalize(px - cx, py - cy);
            r.velocity_x = vx * 16.0;
            r.velocity_y = vy * 16.0;
            r.rotation = to_rotation(r.velocity_x, r.velocity_y);
            if r.direction == -1 {
                r.rotation += PI;
            }
            r.net_update = 1;
            finish(state)
        }
        2 => {
            host.take();
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn rises_then_dives_at_the_player() {
        let _g = grid(|_, y| y >= 60);
        let w = world(300.0, 100.0);
        let mut r = npc(373, 71, 100.0, 300.0, 40, 40);
        r.ai[1] = 89.0;
        r.ai[2] = 4.0;
        r.ai[3] = -3.0;
        let (out, cmds) = run(71, r, &w, 1, quiet).unwrap();
        assert_eq!({ cmds[0].kind }, NPC_CMD_SOUND);
        assert_eq!({ out.ai[0] }, 1.0);
        assert!((len(out.velocity_x, out.velocity_y) - 16.0).abs() < 1e-3);
        assert!({ out.velocity_x } > 0.0);
    }

    #[test]
    fn dies_in_the_ground() {
        let _g = grid(|_, y| y >= 10);
        let w = world(300.0, 100.0);
        let mut r = npc(372, 71, 100.0, 300.0, 40, 40);
        r.ai[0] = 1.0;
        r.ai[1] = 5.0;
        let (_, cmds) = run(71, r, &w, 1, quiet).unwrap();
        assert_eq!(kinds(&cmds), vec![(NPC_CMD_SERVICE, S_DIE)]);
    }
}
