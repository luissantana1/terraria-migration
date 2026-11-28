//! NPC AI style 113: `NPC.AI_113_WindyBalloon` (pristine NPC.cs 48467), the windy balloon carrying a slime.
//!
//! Phases:
//!   0  first tick (server/single): TargetClosest, `ai[2]`, SPAWN_NPC (the slime, type 1) -> 1; else 2.
//!   1  the slime variant rolls (`Next(180)`, `Next(10)`, `Next(3)`), service 11301 sets the slime up -> 20.
//!   20 `ai[3]`, `ai[1]` = the slime's scale -> 2.
//!   2  resize around the centre; service 11300 (the slime's peer row, its `wet`, `Main.windSpeedTarget`) -> 3.
//!   3  `AI_113_WindyBalloon_GetSlaveNPC` on the refreshed peer row, then:
//!      with a slime: the pop (service 11302 shifts the slime -> 4) or the drift and the tile probe, ending with
//!      service 11303 (the slime follows the balloon) -> done;
//!      without: the wind drift, the pop on a collision -> 4.
//!   4  TargetClosest(false), turn, `life = -1`, service 11304 (`HitEffect()`) -> 5.
//!   5  `active = false`, the death sound (presentation 11300) -> done.
//!
//! Ids:
//!   service 11300      i1 = slave index: repack Main.npc[i1] (0..200) into the peer table; bool = its `wet`, float =
//!                      `Main.windSpeedTarget`.
//!   service 11301      i1 = slave index, i2 = SetDefaults net id (0 none): `ai[0] = -999`, `netUpdate`; float = scale.
//!   service 11302      i1 = slave index, f0: `Main.npc[i1].position.X -= f0`.
//!   service 11303      i1 = slave index: `Center = (f0, f1)`, `velocity = (f2, f3)`.
//!   service 11304      `HitEffect()`.
//!   presentation 11300 `SoundEngine.PlaySound(DeathSound, position)`.
//! Scratch: scratch_f[0] = windSpeedTarget, scratch[0] = the slave's wet.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_SLAVE_INFO: i32 = npc_family_id(113, 0);
pub const S_SLAVE_SETUP: i32 = npc_family_id(113, 1);
pub const S_SLAVE_SHIFT: i32 = npc_family_id(113, 2);
pub const S_SLAVE_PLACE: i32 = npc_family_id(113, 3);
pub const S_HIT_EFFECT: i32 = npc_family_id(113, 4);
pub const P_DEATH_SOUND: i32 = npc_family_id(113, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let r = &mut state.record;
            if r.local_ai[0] == 0.0 && input.net_mode != 1 {
                target_closest(r, ctx, true)?;
                r.local_ai[0] = 1.0;
                r.ai[2] = (draw_max(rng, 7)? + 1) as f32;
                let c = spawn_npc(r.position_x as i32, r.position_y as i32, 1, 0, [0.0; 4], 255);
                return wait(state, 1, c);
            }
            goto(state, 2)
        }
        1 => {
            let num = answer(host)?.int_value;
            state.scratch[1] = num;
            let variant = if draw_max(rng, 180)? == 0 {
                -4
            } else if draw_max(rng, 10)? == 0 {
                -7
            } else if draw_max(rng, 3)? == 0 {
                -3
            } else {
                0
            };
            wait(state, 20, svc(S_SLAVE_SETUP, &[num, variant], &[]))
        }
        20 => {
            let h = answer(host)?;
            let r = &mut state.record;
            r.ai[3] = state.scratch[1] as f32;
            r.net_update = 1;
            r.ai[1] = h.float_value;
            goto(state, 2)
        }
        2 => {
            let r = &mut state.record;
            let (cx, cy) = r.center();
            r.position_x = cx;
            r.position_y = cy;
            r.width = (20.0 * r.ai[1]) as i32;
            r.height = (20.0 * r.ai[1]) as i32;
            r.scale = r.ai[1];
            let (px, py) = (r.position_x, r.position_y);
            set_center(r, px, py);
            let idx = r.ai[3] as i32;
            wait(state, 3, svc(S_SLAVE_INFO, &[idx], &[]))
        }
        3 => {
            let h = answer(host)?;
            state.scratch_f[0] = h.float_value;
            state.scratch[0] = h.bool_value as i32;
            let slave = slave(&mut state.record, ctx);
            state.record.rotation = state.record.velocity_x * 0.05;
            match slave {
                Some(idx) => with_slave(state, ctx, idx),
                None => {
                    let wind = state.scratch_f[0];
                    let r = &mut state.record;
                    r.velocity_y = (r.velocity_y - 0.2).clamp(-8.0, 8.0);
                    r.velocity_x = (r.velocity_x + wind * 0.3).clamp(-4.0, 4.0);
                    if r.collide_x != 0 || r.collide_y != 0 {
                        let num11 = r.old_velocity_x + (r.direction * 8) as f32;
                        r.position_x -= num11;
                        return goto(state, 4);
                    }
                    finish(state)
                }
            }
        }
        4 => {
            *host = None;
            let r = &mut state.record;
            target_closest(r, ctx, false)?;
            r.direction *= -1;
            r.velocity_x = (r.direction * 2) as f32;
            r.life = -1;
            wait(state, 5, svc(S_HIT_EFFECT, &[], &[]))
        }
        5 => {
            answer(host)?;
            let r = &mut state.record;
            r.active = 0;
            r.net_update = 1;
            wait(state, 6, pres(P_DEATH_SOUND, &[], &[]))
        }
        6 | 7 => {
            answer(host)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `AI_113_WindyBalloon_GetSlaveNPC` on the peer table.
fn slave(r: &mut NpcRecord, ctx: &NpcContext) -> Option<i32> {
    let num = r.ai[3] as i32;
    if (0..NPC_SLOTS as i32).contains(&num) {
        let n = ctx.npc(num)?;
        if n.active == 0 || n.npc_type != 1 || n.ai[0] != -999.0 {
            r.ai[3] = -1.0;
            r.net_update = 1;
            return None;
        }
        return Some(num);
    }
    None
}

fn with_slave(state: &mut NpcAiState, ctx: &NpcContext, idx: i32) -> Result<Option<NpcCommand>, i32> {
    let wind = state.scratch_f[0];
    let slave_wet = state.scratch[0] != 0;
    let r = &mut state.record;
    let target = target_data(r, ctx);
    let mut num2 = f32::INFINITY;
    let mut num3 = 0;
    if let Some(t) = target {
        let (tx, ty) = target_center(t);
        let (bx, by) = bottom(r);
        let (zx, zy) = (tx - bx, ty - by);
        if zy < 0.0 {
            num3 = zy as i32 / -16;
        }
        num2 = len(zx, zy);
        let sign = if zx > 0.0 {
            1
        } else if zx < 0.0 {
            -1
        } else {
            0
        };
        if r.direction != sign {
            num3 = 0;
        }
    }
    if r.wet != 0 || slave_wet || r.collide_x != 0 || (r.collide_y != 0 && r.old_velocity_y < 0.0) {
        let num4 = r.old_velocity_x + (r.direction * 8) as f32;
        r.position_x -= num4;
        return wait(state, 4, svc(S_SLAVE_SHIFT, &[idx], &[num4]));
    }
    if r.collide_y != 0 {
        r.velocity_y = if r.old_velocity_y > 0.0 { 1.0 } else { -1.0 };
        target_closest(r, ctx, false)?;
    }
    let num5 = 2.0 + wind.abs() * 2.0;
    let vsign = if r.velocity_x > 0.0 {
        1
    } else if r.velocity_x < 0.0 {
        -1
    } else {
        0
    };
    if vsign != r.direction || r.velocity_x.abs() < num5 {
        r.velocity_x += r.direction as f32 * 0.01;
        if r.velocity_x * (r.direction as f32) < 0.0 {
            if r.velocity_x.abs() > num5 {
                r.velocity_x += r.direction as f32 * 0.1;
            } else {
                r.velocity_x += r.direction as f32 * 0.05;
            }
        } else if r.velocity_x.abs() > num5 {
            r.velocity_x = r.direction as f32 * num5;
        }
    }
    let num6 = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32 + r.direction;
    let num7 = ((r.position_y + r.height as f32) / 16.0) as i32;
    let mut flag = true;
    let num8 = 8 + num3;
    let mut flag2 = false;
    for i in num7..num7 + num8 {
        let cell = crate::tile_grid::projectile_golf_cell(num6, i)?;
        let hit = cell.is_some_and(|c| (c.nactive && c.solid) || c.liquid > 0);
        if hit {
            if i < num7 + 5 + num3 {
                flag2 = true;
            }
            flag = false;
            break;
        }
    }
    let p = player_at(ctx, r.target);
    if num2 < 400.0 && can_hit(r.position_x, r.position_y, r.width, r.height, p.position_x, p.position_y, p.width, p.height)? {
        let num9 = 2.0f32;
        let num10 = 0.035f32;
        let me = r.center().1 + (r.height / 4) as f32;
        let them = p.position_y + (p.height / 4) as f32;
        if me > them && r.velocity_y > -num9 {
            r.velocity_y -= num10;
            if r.velocity_y > 0.0 {
                r.velocity_y -= num10;
            }
        } else if me < them && r.velocity_y < num9 {
            r.velocity_y += num10;
            if r.velocity_y < 0.0 {
                r.velocity_y += num10;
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
    let (bx, by) = bottom(r);
    let sx = bx + 0.0 + 0.0;
    let sy = by + -8.0 + 56.0 * r.ai[1];
    let (vx, vy) = (r.velocity_x, r.velocity_y);
    wait(state, 7, svc(S_SLAVE_PLACE, &[idx], &[sx, sy, vx, vy]))
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn spawns_its_slime_then_drifts_with_it() {
        with_grid(|| {
            let (ps, mut ns) = world();
            let n = npc(113, 597);
            let (r, cs) = run(advance, n, input(), &ps, &ns, 1, |c, _| NpcHostResult {
                int_value: if c.kind == NPC_CMD_SPAWN_NPC { 9 } else { 0 },
                float_value: if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_SLAVE_SETUP { 1.0 } else { 0.0 },
                ..NpcHostResult::default()
            })
            .unwrap();
            assert_eq!(ids(&cs)[..3], [(NPC_CMD_SPAWN_NPC, 400), (NPC_CMD_SERVICE, S_SLAVE_SETUP), (NPC_CMD_SERVICE, S_SLAVE_INFO)]);
            assert_eq!(({ r.ai }[3], { r.width }), (-1.0, 20), "no slime in the peer table yet: dropped");
            ns[9] = NpcPeer { active: 1, npc_type: 1, ai: [-999.0, 0.0, 0.0, 0.0], ..ns[9] };
            let mut again = r;
            again.ai[3] = 9.0;
            let (_, cs) = run(advance, again, input(), &ps, &ns, 1, ok).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_SLAVE_INFO), (NPC_CMD_SERVICE, S_SLAVE_PLACE)]);
        });
    }
}
