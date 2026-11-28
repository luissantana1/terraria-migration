//! NPC AI style 102 (pristine NPC.cs 40583, inline in `AI()`): the sand elemental (541) and the other floaters of the
//! style: hover over the ground, turn when stuck, and for 541 the sandnado summon cycle.
//!
//! Phases:
//!   0  type 541: speeds from life, `position += netOffset`, the hover dust (presentation 10200) -> 1; others -> 3.
//!   1  541: `position -= netOffset`, the ai[0] attack timer; at ai[0] == 54 (not a client) the summon block runs in
//!      the host (service 10200) -> 2.
//!   2  541: the summon trail dust while 0 < ai[0] < 114 (presentation 10201) -> 3.
//!   3  541 attack start, the stuck check / TargetClosest, the ground probes (native tile grid) and the hover and
//!      drift movement; done.
//!
//! Ids: presentation 10200 the 541 hover dust (two `Main.rand.Next(2)` gated dusts 268; draws in C#, position already
//! shifted by netOffset); presentation 10201 the Catmull-Rom trail dust 269 toward every active projectile 658;
//! service 10200 the whole `ai[0] == 54` block (target spot, `Collision.ExpandVertically`,
//! `CanSpawnSandstormHostile`, up to 3 projectiles 658, or `ai[0] = -200`; draws in C#).
//!
//! Locals across yields: scratch[0] bit0 flag117, bit1 flag118.

use super::ai_006::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_HOVER_DUST: i32 = npc_family_id(102, 0);
pub const P_TRAIL_DUST: i32 = npc_family_id(102, 1);
pub const S_SUMMON: i32 = npc_family_id(102, 0);

const PH_START: u16 = 0;
const PH_541: u16 = 1;
const PH_541_TRAIL: u16 = 2;
const PH_MOVE: u16 = 3;

const F117: i32 = 1;
const F118: i32 = 2;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

/// (num1461, num1462, num1464, num1466, num1467, flag116): the per-type parameters.
struct Params {
    num1461: i32,
    num1462: f32,
    num1464: f32,
    num1466: f32,
    num1467: f32,
    flag116: bool,
}

fn params(r: &NpcRecord) -> Params {
    let mut p = Params { num1461: 0, num1462: 0.2, num1464: -0.2, num1466: 2.0, num1467: 0.1, flag116: true };
    if r.npc_type == 541 {
        p.flag116 = false;
        p.num1461 = 3;
        p.num1464 = -0.1;
        p.num1462 = 0.1;
        let num1471 = r.life as f32 / r.life_max as f32;
        p.num1466 += (1.0 - num1471) * 2.0;
        p.num1467 += (1.0 - num1471) * 0.02;
    }
    p
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            state.scratch[0] = F118;
            let r = &mut state.record;
            if r.npc_type != 541 {
                return goto(state, PH_MOVE);
            }
            r.rotation = r.velocity_x * 0.04;
            r.sprite_direction = if r.direction > 0 { 1 } else { -1 };
            let num1471 = r.life as f32 / r.life_max as f32;
            if num1471 < 0.5 {
                r.knock_back_resist = 0.0;
            }
            r.position_x += r.net_offset_x;
            r.position_y += r.net_offset_y;
            yield_cmd(state, PH_541, presentation(P_HOVER_DUST, &[], &[]))
        }
        PH_541 => {
            let r = &mut state.record;
            r.position_x -= r.net_offset_x;
            r.position_y -= r.net_offset_y;
            r.local_ai[2] = 0.0;
            if r.ai[0] < 0.0 {
                r.ai[0] = (r.ai[0] + 1.0).min(0.0);
            }
            if r.ai[0] > 0.0 {
                state.scratch[0] = F117;
                let r = &mut state.record;
                r.ai[0] += 1.0;
                if r.ai[0] >= 135.0 {
                    r.ai[0] = -300.0;
                    r.net_update = 1;
                }
                if r.ai[0] == 54.0 && input.net_mode != 1 {
                    return yield_cmd(state, PH_541_TRAIL, service(S_SUMMON, &[], &[]));
                }
                return goto(state, PH_541_TRAIL);
            }
            goto(state, PH_MOVE)
        }
        PH_541_TRAIL => {
            let a = state.record.ai[0];
            if a < 114.0 && a > 0.0 {
                return yield_cmd(state, PH_MOVE, presentation(P_TRAIL_DUST, &[], &[]));
            }
            goto(state, PH_MOVE)
        }
        PH_MOVE => {
            movement(state, ctx)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `(tile.nactive() && Main.tileSolid[tile.type]) || tile.liquid > 0`; a null tile is created empty by pristine
/// (outside the grid it would throw; read as empty here).
fn blocked(x: i32, y: i32) -> Result<bool, i32> {
    Ok(match tile(x, y)? {
        Some(c) => (c.nactive && c.solid) || c.liquid > 0,
        None => false,
    })
}

fn movement(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let mut flag117 = state.scratch[0] & F117 != 0;
    let flag118 = state.scratch[0] & F118 != 0;
    let r = &mut state.record;
    if r.npc_type == 541 && r.ai[0] == 0.0 {
        r.ai[0] = 1.0;
        r.net_update = 1;
        flag117 = true;
    }
    let p = params(r);
    let (num1459, num1460) = (4, 3);
    let (num1463, num1465, num1468, num1469, num1470) = (2.0f32, -4.0f32, 1.0f32, 0.04f32, 0.96f32);
    let mut flag112 = false;
    let mut flag114 = true;
    let mut flag115 = false;
    if r.just_hit != 0 {
        r.local_ai[2] = 0.0;
    }
    // !flag113 (always false in pristine).
    if r.local_ai[2] >= 0.0 {
        let mut num1481 = 16.0f32;
        let mut flag120 = false;
        let mut flag121 = false;
        if r.position_x > r.local_ai[0] - num1481 && r.position_x < r.local_ai[0] + num1481 {
            flag120 = true;
        } else if (r.velocity_x < 0.0 && r.direction > 0) || (r.velocity_x > 0.0 && r.direction < 0) {
            flag120 = true;
            num1481 += 24.0;
        }
        if r.position_y > r.local_ai[1] - num1481 && r.position_y < r.local_ai[1] + num1481 {
            flag121 = true;
        }
        if flag120 & flag121 {
            r.local_ai[2] += 1.0;
            if r.local_ai[2] >= 30.0 && num1481 == 16.0 {
                flag112 = true;
            }
            if r.local_ai[2] >= 60.0 {
                r.local_ai[2] = -180.0;
                r.direction *= -1;
                r.velocity_x *= -1.0;
                r.collide_x = 0;
            }
        } else {
            r.local_ai[0] = r.position_x;
            r.local_ai[1] = r.position_y;
            r.local_ai[2] = 0.0;
        }
        if flag118 {
            target_closest(r, ctx, true)?;
        }
    } else {
        r.local_ai[2] += 1.0;
        let pcx = target_player(r, ctx)?.center().0;
        r.direction = if pcx > r.center().0 { 1 } else { -1 };
    }
    let num1482 = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32 + r.direction * 2;
    let num1483 = ((r.position_y + r.height as f32) / 16.0) as i32;
    let num1484 = (r.position_y + r.height as f32) as i32 / 16;
    let num1485 = (r.position_x + r.width as f32 / 2.0) as i32 / 16;
    if flag117 {
        r.velocity_x *= num1470;
        r.velocity_y *= num1470;
        return Ok(());
    }
    for y in num1483..num1483 + num1459 {
        if blocked(num1482, y)? {
            if y <= num1483 + 1 {
                flag115 = true;
            }
            flag114 = false;
            break;
        }
    }
    for y in num1484..num1484 + p.num1461 {
        if blocked(num1485, y)? {
            flag115 = true;
            flag114 = false;
            break;
        }
    }
    if p.flag116 {
        for y in num1483 - num1460..num1483 {
            if blocked(num1482, y)? {
                flag115 = false;
                flag112 = true;
                break;
            }
        }
    }
    if flag112 {
        flag115 = false;
        flag114 = true;
    }
    if flag114 {
        r.velocity_y += p.num1462;
        if r.velocity_y > num1463 {
            r.velocity_y = num1463;
        }
    } else {
        if (r.direction_y < 0 && r.velocity_y > 0.0) | flag115 {
            r.velocity_y += p.num1464;
        }
        if r.velocity_y < num1465 {
            r.velocity_y = num1465;
        }
    }
    if r.collide_x != 0 {
        r.velocity_x = r.old_velocity_x * -0.4;
        if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < 1.0 {
            r.velocity_x = 1.0;
        }
        if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -1.0 {
            r.velocity_x = -1.0;
        }
    }
    if r.collide_y != 0 {
        r.velocity_y = r.old_velocity_y * -0.25;
        if r.velocity_y > 0.0 && r.velocity_y < 1.0 {
            r.velocity_y = 1.0;
        }
        if r.velocity_y < 0.0 && r.velocity_y > -1.0 {
            r.velocity_y = -1.0;
        }
    }
    let (n66, n67) = (p.num1466, p.num1467);
    if r.direction == -1 && r.velocity_x > -n66 {
        r.velocity_x -= n67;
        if r.velocity_x > n66 {
            r.velocity_x -= n67;
        } else if r.velocity_x > 0.0 {
            r.velocity_x += n67 / 2.0;
        }
        if r.velocity_x < -n66 {
            r.velocity_x = -n66;
        }
    } else if r.direction == 1 && r.velocity_x < n66 {
        r.velocity_x += n67;
        if r.velocity_x < -n66 {
            r.velocity_x += n67;
        } else if r.velocity_x < 0.0 {
            r.velocity_x -= n67 / 2.0;
        }
        if r.velocity_x > n66 {
            r.velocity_x = n66;
        }
    }
    if r.direction_y == -1 && r.velocity_y > -num1468 {
        r.velocity_y -= num1469;
        if r.velocity_y > num1468 {
            r.velocity_y -= num1469 * 1.25;
        } else if r.velocity_y > 0.0 {
            r.velocity_y += num1469 * 0.75;
        }
        if r.velocity_y < -num1468 {
            r.velocity_y = -n66;
        }
    } else if r.direction_y == 1 && r.velocity_y < num1468 {
        r.velocity_y += num1469;
        if r.velocity_y < -num1468 {
            r.velocity_y += num1469 * 1.25;
        } else if r.velocity_y < 0.0 {
            r.velocity_y -= num1469 * 0.75;
        }
        if r.velocity_y > num1468 {
            r.velocity_y = num1468;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_006::kit::test_support::*;
    use super::*;

    fn elemental() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 541, ai_style: 102, position_x: 3000.0, position_y: 900.0, width: 40, height: 60, direction: 1, target: 0, life: 100, life_max: 100, ..NpcRecord::default() }
    }

    #[test]
    fn sand_elemental_summons_at_54_and_starts_attacking() {
        let (ps, ns) = test_tables();
        let mut e = elemental();
        e.ai[0] = 53.0;
        let (r, cs) = run(102, e, NpcAiInput::default(), &ps, &ns, 1, ok).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_HOVER_DUST), (NPC_CMD_SERVICE, S_SUMMON), (NPC_CMD_PRESENTATION, P_TRAIL_DUST)]);
        assert_eq!({ r.ai }[0], 54.0);
        // flag117: only the 0.96 damping.
        let (r, cs) = run(102, elemental(), NpcAiInput::default(), &ps, &ns, 1, ok).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_HOVER_DUST)]);
        assert_eq!({ r.ai }[0], 1.0);
    }
}
