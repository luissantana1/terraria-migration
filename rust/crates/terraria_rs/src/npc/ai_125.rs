//! NPC AI style 125, `NPC.AI_125_ClumsySlimeBalloon` (pristine NPC.cs 44181): the clumsy balloon slime drifting
//! with the wind, popping on water or a wall.
//!
//! Phases:
//!   0  ask `Main.windSpeedTarget` (service 12500) -> 1.
//!   1  first-tick target, the target data, the pop (service 12501 -> done), drift, the ground probe, the climb.
//!
//! Ids: service 12500 float = `Main.windSpeedTarget`; service 12501 the pop after the native setup (`life = -1`):
//! `HitEffect(); active = false; netUpdate = true; SoundEngine.PlaySound(DeathSound, position)`.

use super::ai_006::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_WIND_TARGET: i32 = npc_family_id(125, 0);
pub const S_POP: i32 = npc_family_id(125, 1);

const PH_START: u16 = 0;
const PH_MAIN: u16 = 1;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        PH_START => yield_cmd(state, PH_MAIN, service(S_WIND_TARGET, &[], &[])),
        PH_MAIN => {
            let wind = answer(host)?.float_value;
            main(state, ctx, wind)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `Math.Sign(float)`.
fn sign(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

fn main(state: &mut NpcAiState, ctx: &NpcContext, wind: f32) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let r = &mut state.record;
    if r.local_ai[0] == 0.0 && input.net_mode != 1 {
        target_closest(r, ctx, true)?;
        r.local_ai[0] = 1.0;
        r.net_update = 1;
    }
    r.sprite_direction = r.direction;
    r.rotation = r.velocity_x * 0.05;
    let t = target_data(r, ctx)?;
    let mut num = f32::INFINITY;
    let mut num2 = 0;
    if !t.invalid() {
        let (tcx, tcy) = t.center();
        let (bx, by) = (r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32);
        let (zx, zy) = (tcx - bx, tcy - by);
        if zy < 0.0 {
            num2 = zy as i32 / -16;
        }
        num = len(zx, zy);
        if r.direction != sign(zx) {
            num2 = 0;
        }
    }
    if r.wet != 0 || r.collide_x != 0 || (r.collide_y != 0 && r.old_velocity_y < 0.0) {
        let num3 = r.old_velocity_x + (r.direction * 8) as f32;
        r.position_x -= num3;
        target_closest(r, ctx, false)?;
        r.direction *= -1;
        r.velocity_x = (r.direction * 2) as f32;
        r.life = -1;
        return yield_cmd(state, PH_FINISH, service(S_POP, &[], &[]));
    }
    if r.collide_y != 0 {
        r.velocity_y = if r.old_velocity_y > 0.0 { 1.0 } else { -1.0 };
        target_closest(r, ctx, false)?;
    }
    let num4 = 3.0 + wind.abs() * 2.0;
    let dir = r.direction as f32;
    if sign(r.velocity_x) != r.direction || r.velocity_x.abs() < num4 {
        r.velocity_x += dir * 0.04;
        if r.velocity_x * dir < 0.0 {
            if r.velocity_x.abs() > num4 {
                r.velocity_x += dir * 0.15;
            } else {
                r.velocity_x += dir * 0.1;
            }
        } else if r.velocity_x.abs() > num4 {
            r.velocity_x = dir * num4;
        }
    }
    let num5 = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32 + r.direction;
    let num6 = ((r.position_y + r.height as f32) / 16.0) as i32;
    let mut flag = true;
    let num7 = 8 + num2;
    let mut flag2 = false;
    for i in num6..num6 + num7 {
        // A null tile is created empty by pristine; outside the grid it would throw (read as empty here).
        let hit = match tile(num5, i)? {
            Some(c) => (c.nactive && c.solid) || c.liquid > 0,
            None => false,
        };
        if hit {
            if i < num6 + 5 + num2 {
                flag2 = true;
            }
            flag = false;
            break;
        }
    }
    let p = target_player(r, ctx)?;
    if num < 400.0 && can_hit_player(r, p)? {
        let num8 = 2.0f32;
        let num9 = 0.035f32;
        let lhs = r.center().1 + (r.height / 4) as f32;
        let rhs = p.position_y + (p.height / 4) as f32;
        if lhs > rhs && r.velocity_y > -num8 {
            r.velocity_y -= num9;
            if r.velocity_y > 0.0 {
                r.velocity_y -= num9;
            }
        } else if lhs < rhs && r.velocity_y < num8 {
            r.velocity_y += num9;
            if r.velocity_y < 0.0 {
                r.velocity_y += num9;
            }
        }
    } else {
        if flag {
            r.velocity_y += 0.05;
        } else {
            r.velocity_y -= 0.1;
        }
        if flag2 {
            r.velocity_y -= 0.2;
        }
        if r.velocity_y > 2.0 {
            r.velocity_y = 2.0;
        }
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
    }
    finish(state)
}

#[cfg(test)]
mod tests {
    use super::super::ai_006::kit::test_support::*;
    use super::*;

    #[test]
    fn wet_balloon_pops() {
        let (ps, ns) = test_tables();
        let b = NpcRecord { active: 1, npc_type: 638, ai_style: 125, position_x: 100.0, position_y: 100.0, width: 20, height: 30, direction: 1, wet: 1, target: 0, local_ai: [1.0, 0.0, 0.0, 0.0], life: 5, life_max: 5, ..NpcRecord::default() };
        let (r, cs) = run(125, b, NpcAiInput::default(), &ps, &ns, 1, ok).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_WIND_TARGET), (NPC_CMD_SERVICE, S_POP)]);
        assert_eq!({ r.life }, -1);
        assert_eq!({ r.position_x }, 92.0);
        assert_eq!({ r.velocity_x }, -2.0, "turned around");
    }
}
