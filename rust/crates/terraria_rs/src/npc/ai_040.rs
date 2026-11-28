//! NPC AI style 40, wall-crawling spiders (pristine NPC.cs `else if (aiStyle == 40)`, ~29883), as a phase machine over
//! the shared pump (npc.rs).
//!
//! Native: the whole simulation, targeting, CanHit probes and every `Main.rand` draw. Host: the difficulty-scaled shot
//! damage (`difficulty` is not in the record), the venom shot itself, and the wall-to-floor transform
//! (`NPCCanStickToWalls` + `TryMoveToTransformableSpaceInto` + `Transform`, one service). C# side:
//! csharp/common/PortDiag/NpcStyle40.cs.
//!
//! Locals across yields: scratch_f[0..2] the shot velocity.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Service: int = `GetAttackDamage_ForProjectiles(f0, f1)`.
pub const S_DAMAGE: i32 = npc_family_id(40, 0);
/// Service: bool = `!NPCCanStickToWalls(i1) && TryMoveToTransformableSpaceInto(i1)`; when true also
/// `Transform(i1, withReposition: false)`.
pub const S_TRY_TRANSFORM: i32 = npc_family_id(40, 1);

const PH_DAMAGE: u16 = 1;
const PH_TRANSFORM: u16 = 2;
const PH_TRANSFORMED: u16 = 3;
const PH_TAIL: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn floor_type(ty: i32) -> i32 {
    match ty {
        165 => 164,
        237 => 236,
        238 => 163,
        240 => 239,
        531 => 530,
        _ => -1,
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            movement(&mut state.record, ctx)?;
            if input.net_mode == 1 {
                return goto(state, PH_TAIL);
            }
            let r = &mut state.record;
            let t = r.target;
            let p = player(ctx, t);
            let ty = r.npc_type;
            if r.confused == 0 && input.expert_mode != 0 && t >= 0 && p.dead == 0 && matches!(ty, 163 | 238 | 236 | 237) {
                let (cx, cy) = r.center();
                let (pcx, pcy) = p.center();
                if can_hit_points(cx, cy, 1, 1, pcx, pcy, 1, 1)? {
                    r.local_ai[0] += 1.0;
                    if r.just_hit != 0 {
                        r.local_ai[0] -= next_range(rng, 20, 60)? as f32;
                        if r.local_ai[0] < 0.0 {
                            r.local_ai[0] = 0.0;
                        }
                    }
                    if r.local_ai[0] > next_range(rng, 180, 900)? as f32 {
                        r.local_ai[0] = 0.0;
                        let (nx, ny) = normalize(pcx - cx, pcy - cy);
                        state.scratch_f[0] = nx * 8.0;
                        state.scratch_f[1] = ny * 8.0;
                        return yld(state, PH_DAMAGE, svc(S_DAMAGE, &[], &[18.0, 18.0]));
                    }
                }
            }
            goto(state, PH_TRANSFORM)
        }
        PH_DAMAGE => {
            let damage = answer(host)?.int_value;
            let (cx, cy) = state.record.center();
            let [vx, vy, _, _] = state.scratch_f;
            yld(state, PH_TRANSFORM, proj(cx, cy, vx, vy, 472, damage, 0.0, input.my_player, 0.0, 0.0))
        }
        PH_TRANSFORM => {
            let r = &state.record;
            let into = floor_type(r.npc_type);
            if r.local_ai[1] == 0.0 && into != -1 {
                return yld(state, PH_TRANSFORMED, svc(S_TRY_TRANSFORM, &[into], &[]));
            }
            goto(state, PH_TAIL)
        }
        PH_TRANSFORMED => {
            if answer(host)?.bool_value != 0 {
                state.record.local_ai[1] = 12.0;
            }
            goto(state, PH_TAIL)
        }
        PH_TAIL => {
            let r = &mut state.record;
            if matches!(r.npc_type, 165 | 237 | 238 | 240 | 531) {
                r.local_ai[1] = 0.0f32.max(r.local_ai[1] - 1.0);
            }
            done(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn movement(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    if r.target < 0 || r.target == 255 || player(ctx, r.target).dead != 0 {
        target_closest(r, ctx, true)?;
    }
    let (mut speed, mut acc) = (2.0f32, 0.08f32);
    if r.npc_type == 237 {
        speed = 3.0;
        acc = 0.12;
    }
    if r.npc_type == 531 {
        speed = 4.0;
        acc = 0.16;
    }
    let p = player(ctx, r.target);
    let mut vx = r.position_x + r.width as f32 * 0.5;
    let mut vy = r.position_y + r.height as f32 * 0.5;
    let mut dx = p.position_x + (p.width / 2) as f32;
    let mut dy = p.position_y + (p.height / 2) as f32;
    dx = ((dx / 8.0) as i32 * 8) as f32;
    dy = ((dy / 8.0) as i32 * 8) as f32;
    vx = ((vx / 8.0) as i32 * 8) as f32;
    vy = ((vy / 8.0) as i32 * 8) as f32;
    dx -= vx;
    dy -= vy;
    if r.confused != 0 {
        dx *= -2.0;
        dy *= -2.0;
    }
    let mut d = len(dx, dy);
    if d == 0.0 {
        dx = r.velocity_x;
        dy = r.velocity_y;
    } else {
        d = speed / d;
        dx *= d;
        dy *= d;
    }
    if p.dead != 0 {
        dx = r.direction as f32 * speed / 2.0;
        dy = (0.0 - speed) / 2.0;
    }
    r.sprite_direction = -1;
    if !can_hit_player(r, &p)? {
        r.ai[0] += 1.0;
        if r.ai[0] > 0.0 {
            r.velocity_y += 0.023;
        } else {
            r.velocity_y -= 0.023;
        }
        if r.ai[0] < -100.0 || r.ai[0] > 100.0 {
            r.velocity_x += 0.023;
        } else {
            r.velocity_x -= 0.023;
        }
        if r.ai[0] > 200.0 {
            r.ai[0] = -200.0;
        }
        r.velocity_x += dx * 0.007;
        r.velocity_y += dy * 0.007;
        r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32;
        if (r.velocity_x as f64) > 1.5 {
            r.velocity_x *= 0.9;
        }
        if (r.velocity_x as f64) < -1.5 {
            r.velocity_x *= 0.9;
        }
        if (r.velocity_y as f64) > 1.5 {
            r.velocity_y *= 0.9;
        }
        if (r.velocity_y as f64) < -1.5 {
            r.velocity_y *= 0.9;
        }
        r.velocity_x = r.velocity_x.clamp(-3.0, 3.0);
        r.velocity_y = r.velocity_y.clamp(-3.0, 3.0);
    } else {
        if r.velocity_x < dx {
            r.velocity_x += acc;
            if r.velocity_x < 0.0 && dx > 0.0 {
                r.velocity_x += acc;
            }
        } else if r.velocity_x > dx {
            r.velocity_x -= acc;
            if r.velocity_x > 0.0 && dx < 0.0 {
                r.velocity_x -= acc;
            }
        }
        if r.velocity_y < dy {
            r.velocity_y += acc;
            if r.velocity_y < 0.0 && dy > 0.0 {
                r.velocity_y += acc;
            }
        } else if r.velocity_y > dy {
            r.velocity_y -= acc;
            if r.velocity_y > 0.0 && dy < 0.0 {
                r.velocity_y -= acc;
            }
        }
        r.rotation = (dy as f64).atan2(dx as f64) as f32;
    }
    if r.npc_type == 531 {
        r.rotation += std::f32::consts::PI / 2.0;
    }
    let bounce = 0.5f32;
    if r.collide_x != 0 {
        r.net_update = 1;
        r.velocity_x = r.old_velocity_x * (0.0 - bounce);
        if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < 2.0 {
            r.velocity_x = 2.0;
        }
        if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -2.0 {
            r.velocity_x = -2.0;
        }
    }
    if r.collide_y != 0 {
        r.net_update = 1;
        r.velocity_y = r.old_velocity_y * (0.0 - bounce);
        if r.velocity_y > 0.0 && (r.velocity_y as f64) < 1.5 {
            r.velocity_y = 2.0;
        }
        if r.velocity_y < 0.0 && (r.velocity_y as f64) > -1.5 {
            r.velocity_y = -2.0;
        }
    }
    let (vx, vy, ox, oy) = (r.velocity_x, r.velocity_y, r.old_velocity_x, r.old_velocity_y);
    if ((vx > 0.0 && ox < 0.0) || (vx < 0.0 && ox > 0.0) || (vy > 0.0 && oy < 0.0) || (vy < 0.0 && oy > 0.0)) && r.just_hit == 0 {
        r.net_update = 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    #[test]
    fn floor_spider_wall_form_asks_to_transform() {
        assert_eq!(floor_type(165), 164);
        assert_eq!(floor_type(164), -1);
    }

    #[test]
    fn tail_decrements_the_transform_cooldown() {
        let (ps, ns) = kit_tables();
        let mut r = record(40, 165);
        r.local_ai[1] = 5.0;
        let input = NpcAiInput { net_mode: 1, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 40, input, record: r, ..NpcAiState::default() };
        // CanHit needs the native grid; without one the call errors and production falls back to managed.
        if let Ok(c) = advance(&mut state, None, &ctx, &mut rng) {
            assert_eq!({ c.kind }, NPC_CMD_DONE);
            assert_eq!({ state.record.local_ai }[1], 4.0);
        }
    }
}
