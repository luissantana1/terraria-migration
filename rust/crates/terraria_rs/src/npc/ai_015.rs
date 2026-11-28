//! NPC AI style 15, `NPC.AI_015_KingSlime` (pristine NPC.cs 43608; `AI_015_KingSlime_FindTeleportSpot` 43574), as a
//! phase machine over the shared pump (npc.rs).
//!
//! Native: targeting, the despawn / teleport state machine, the CanHitLine probe, the hop logic, the scale resize and
//! every `Main.rand` draw outside host calls (there are none: all of King Slime's draws are inside dust, gore, the
//! teleport-spot search and the minion spawn loop, which the host runs in pristine order).
//! Host (csharp/common/PortDiag/NpcStyle15.cs): presentation 1500..=1503, services 1500..=1501.
//!
//! Locals that survive a yield: scratch_f[0] `num` (teleport scale), scratch_f[1] `num2` (getGoodWorld scale),
//! extra[0] `flag` (first tick), extra[1] `flag2` (teleporting), extra[2] `flag3` (hidden).
//!
//! Also home of [`kit`], the helpers shared by this port batch (styles 15, 22, 28, 29, 37, 65, 71, 74, 90, 109, 116,
//! 120, 122, 124).

pub(super) mod kit;

use self::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 15 block).
pub const P_GORE: i32 = npc_family_id(15, 0); // Gore.NewGore(Center + (-40, -height / 2), velocity, 734)
pub const P_TELEPORT_DUST: i32 = npc_family_id(15, 1); // 10 dust 4 around the body; i1 = 0 velocity * 0.5, 1 velocity * 2
pub const P_TRAIL_DUST: i32 = npc_family_id(15, 2); // the per-tick dust 4 (scale * 1.2)

// Service ids.
pub const S_TELEPORT_SPOT: i32 = npc_family_id(15, 0); // AI_015_KingSlime_FindTeleportSpot(i1 antiCheese) into localAI[1..2]
pub const S_SPAWN_MINIONS: i32 = npc_family_id(15, 1); // the minion spawn loop (Next(1, 4) slimes, SetDefaults, SendData)

const PH_START: u16 = 0;
const PH_LINE: u16 = 1;
const PH_TELEPORT_OUT: u16 = 2;
const PH_TAIL: u16 = 3;
const PH_SCALE: u16 = 4;
const PH_END: u16 = 5;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let net_client = input.net_mode == 1;
    match state.phase {
        PH_START => {
            let mut num2 = 1.0f32;
            {
                let r = &mut state.record;
                let mut num3 = 2.0f32;
                if input.get_good_world != 0 {
                    num3 -= 1.0 - r.life as f32 / r.life_max as f32;
                    num2 *= num3;
                }
                r.ai_action = 0;
                if r.ai[3] == 0.0 && r.life > 0 {
                    r.ai[3] = r.life_max as f32;
                }
            }
            state.scratch_f[0] = 1.0;
            state.scratch_f[1] = num2;
            state.extra[0] = 0;
            state.extra[1] = 0;
            state.extra[2] = 0;
            if state.record.local_ai[3] == 0.0 {
                state.record.local_ai[3] = 1.0;
                state.extra[0] = 1;
                if !net_client {
                    state.record.ai[0] = -100.0;
                    target_closest(&mut state.record, ctx, true)?;
                    state.record.net_update = 1;
                }
            }
            let num4 = 3000.0f32;
            let far = |r: &NpcRecord| -> Result<bool, i32> {
                let p = player(ctx, r.target)?;
                let (cx, cy) = r.center();
                let (px, py) = p.center();
                Ok(p.dead != 0 || dist(cx, cy, px, py) > num4)
            };
            if far(&state.record)? {
                target_closest(&mut state.record, ctx, true)?;
                if far(&state.record)? {
                    let r = &mut state.record;
                    encourage_despawn(r, 10);
                    let p = player(ctx, r.target)?;
                    r.direction = if p.center().0 < r.center().0 { 1 } else { -1 };
                    if !net_client && r.ai[1] != 5.0 {
                        r.net_update = 1;
                        r.ai[2] = 0.0;
                        r.ai[0] = 0.0;
                        r.ai[1] = 5.0;
                        r.local_ai[1] = (input.max_tiles_x * 16) as f32;
                        r.local_ai[2] = (input.max_tiles_y * 16) as f32;
                    }
                }
            }
            let dead = player(ctx, state.record.target)?.dead != 0;
            let r = &mut state.record;
            if !dead && r.time_left > 10 && r.ai[2] >= 300.0 && r.ai[1] < 5.0 && r.velocity_y == 0.0 {
                r.ai[2] = 0.0;
                r.ai[0] = 0.0;
                r.ai[1] = 5.0;
                if !net_client {
                    target_closest(r, ctx, false)?;
                    let p = player(ctx, r.target)?;
                    let (cx, cy) = r.center();
                    let (px, py) = p.center();
                    let mut anti_cheese = false;
                    if r.local_ai[0] >= 360.0 || len(px - cx, py - cy) > 2000.0 {
                        if r.local_ai[0] >= 360.0 {
                            r.local_ai[0] = 360.0;
                        }
                        anti_cheese = true;
                    }
                    return yield_cmd(state, PH_LINE, service(S_TELEPORT_SPOT, &[anti_cheese as i32], &[]));
                }
            }
            state.phase = PH_LINE;
        }
        PH_LINE => {
            host.take();
            let p = *player(ctx, state.record.target)?;
            let r = &mut state.record;
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            let (_, ty) = top(r);
            let pbottom = p.position_y + p.height as f32;
            if !can_hit_line(&input, cx, cy, 0, 0, px, py, 0, 0)? || (ty - pbottom).abs() > 160.0 {
                r.ai[2] += 1.0;
                if !net_client {
                    r.local_ai[0] += 1.0;
                }
            } else if !net_client {
                r.local_ai[0] -= 1.0;
                if r.local_ai[0] < 0.0 {
                    r.local_ai[0] = 0.0;
                }
            }
            if r.time_left < 10 && (r.ai[0] != 0.0 || r.ai[1] != 0.0) {
                r.ai[0] = 0.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
                state.extra[1] = 0;
            }
            if r.ai[1] == 5.0 {
                state.extra[1] = 1;
                r.ai_action = 1;
                r.ai[0] += 1.0;
                let num = clampf((60.0 - r.ai[0]) / 60.0, 0.0, 1.0);
                state.scratch_f[0] = 0.5 + num * 0.5;
                if r.ai[0] >= 60.0 {
                    state.extra[2] = 1;
                }
                if r.ai[0] == 60.0 {
                    return yield_cmd(state, PH_TELEPORT_OUT, presentation(P_GORE, &[], &[]));
                }
                state.phase = PH_TELEPORT_OUT;
            } else if r.ai[1] == 6.0 {
                state.extra[1] = 1;
                r.ai_action = 0;
                r.ai[0] += 1.0;
                let num = clampf(r.ai[0] / 30.0, 0.0, 1.0);
                state.scratch_f[0] = 0.5 + num * 0.5;
                if r.ai[0] >= 30.0 && !net_client {
                    r.ai[1] = 0.0;
                    r.ai[0] = 0.0;
                    r.net_update = 1;
                    target_closest(r, ctx, true)?;
                }
                if net_client && r.ai[0] >= 60.0 {
                    r.ai[1] = 0.0;
                    r.ai[0] = 0.0;
                    target_closest(r, ctx, true)?;
                }
                return yield_cmd(state, PH_TAIL, presentation(P_TELEPORT_DUST, &[1], &[]));
            } else {
                state.phase = PH_TAIL;
            }
        }
        PH_TELEPORT_OUT => {
            host.take();
            let r = &mut state.record;
            if r.ai[0] >= 60.0 && !net_client {
                let (bx, by) = (r.local_ai[1], r.local_ai[2]);
                r.position_x = bx - r.width as f32 / 2.0;
                r.position_y = by - r.height as f32;
                r.ai[1] = 6.0;
                r.ai[0] = 0.0;
                r.net_update = 1;
            }
            if net_client && r.ai[0] >= 120.0 {
                r.ai[1] = 6.0;
                r.ai[0] = 0.0;
            }
            if state.extra[2] == 0 {
                return yield_cmd(state, PH_TAIL, presentation(P_TELEPORT_DUST, &[0], &[]));
            }
            state.phase = PH_TAIL;
        }
        PH_TAIL => {
            host.take();
            let flag2 = state.extra[1] != 0;
            let flag3 = state.extra[2] as u8;
            let r = &mut state.record;
            r.dont_take_damage = flag3;
            r.hide = flag3;
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.8;
                if r.velocity_x > -0.1 && r.velocity_x < 0.1 {
                    r.velocity_x = 0.0;
                }
                if !flag2 {
                    r.ai[0] += 2.0;
                    let (life, life_max) = (r.life as f32, r.life_max as f32);
                    if life < life_max * 0.8 {
                        r.ai[0] += 1.0;
                    }
                    if life < life_max * 0.6 {
                        r.ai[0] += 1.0;
                    }
                    if life < life_max * 0.4 {
                        r.ai[0] += 2.0;
                    }
                    if life < life_max * 0.2 {
                        r.ai[0] += 3.0;
                    }
                    if life < life_max * 0.1 {
                        r.ai[0] += 4.0;
                    }
                    if r.ai[0] >= 0.0 {
                        r.net_update = 1;
                        target_closest(r, ctx, true)?;
                        let dir = r.direction as f32;
                        if r.ai[1] == 3.0 {
                            r.velocity_y = -13.0;
                            r.velocity_x += 3.5 * dir;
                            r.ai[0] = -200.0;
                            r.ai[1] = 0.0;
                        } else if r.ai[1] == 2.0 {
                            r.velocity_y = -6.0;
                            r.velocity_x += 4.5 * dir;
                            r.ai[0] = -120.0;
                            r.ai[1] += 1.0;
                        } else {
                            r.velocity_y = -8.0;
                            r.velocity_x += 4.0 * dir;
                            r.ai[0] = -120.0;
                            r.ai[1] += 1.0;
                        }
                    } else if r.ai[0] >= -30.0 {
                        r.ai_action = 1;
                    }
                }
            } else if r.target < 255 {
                let num7 = if input.get_good_world != 0 { 6.0f32 } else { 3.0 };
                let dir = r.direction;
                if (dir == 1 && r.velocity_x < num7) || (dir == -1 && r.velocity_x > -num7) {
                    if (dir == -1 && r.velocity_x < 0.1) || (dir == 1 && r.velocity_x > -0.1) {
                        r.velocity_x += 0.2 * dir as f32;
                    } else {
                        r.velocity_x *= 0.93;
                    }
                }
            }
            return yield_cmd(state, PH_SCALE, presentation(P_TRAIL_DUST, &[], &[]));
        }
        PH_SCALE => {
            host.take();
            let (num, num2, flag) = (state.scratch_f[0], state.scratch_f[1], state.extra[0] != 0);
            let r = &mut state.record;
            if r.life <= 0 {
                return finish(state);
            }
            let mut num9 = r.life as f32 / r.life_max as f32;
            num9 = num9 * 0.5 + 0.75;
            num9 *= num;
            num9 *= num2;
            if num9 != r.scale || flag {
                r.position_x += (r.width / 2) as f32;
                r.position_y += r.height as f32;
                r.scale = num9;
                r.width = (98.0 * r.scale) as i32;
                r.height = (92.0 * r.scale) as i32;
                r.position_x -= (r.width / 2) as f32;
                r.position_y -= r.height as f32;
            }
            if net_client {
                return finish(state);
            }
            let num10 = (r.life_max as f32 * 0.05) as i32;
            if !(((r.life + num10) as f32) < r.ai[3]) {
                return finish(state);
            }
            r.ai[3] = r.life as f32;
            return yield_cmd(state, PH_END, service(S_SPAWN_MINIONS, &[], &[]));
        }
        PH_END => {
            host.take();
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::kit::testing::*;
    use super::*;

    #[test]
    fn hops_toward_the_player_and_trails_dust() {
        let _g = grid(|_, y| y >= 40);
        let w = world(300.0, 500.0);
        let mut r = npc(50, 15, 100.0, 548.0, 98, 92);
        r.local_ai[3] = 1.0;
        r.ai[0] = -2.0;
        r.scale = 1.25;
        let (out, cmds) = run(15, r, &w, 3, quiet).unwrap();
        assert!(kinds(&cmds).contains(&(NPC_CMD_PRESENTATION, P_TRAIL_DUST)));
        assert!({ out.velocity_y } < 0.0, "jumped");
        assert_eq!({ out.ai[1] }, 1.0);
        assert_eq!({ out.direction }, 1);
    }

    #[test]
    fn teleport_and_minions() {
        let _g = grid(|_, y| y >= 40);
        let w = world(300.0, 500.0);
        let mut r = npc(50, 15, 100.0, 548.0, 98, 92);
        r.local_ai[3] = 1.0;
        r.ai[2] = 300.0;
        r.ai[3] = 100.0;
        r.life = 50;
        r.scale = 1.0;
        let (out, cmds) = run(15, r, &w, 3, |c, rec| {
            if c.kind == NPC_CMD_SERVICE && { c.ints }[0] == S_TELEPORT_SPOT {
                rec.local_ai[1] = 300.0;
                rec.local_ai[2] = 540.0;
            }
            (0, 0.0, false)
        })
        .unwrap();
        let k = kinds(&cmds);
        assert_eq!(k[0], (NPC_CMD_SERVICE, S_TELEPORT_SPOT));
        assert!(k.contains(&(NPC_CMD_SERVICE, S_SPAWN_MINIONS)));
        assert_eq!({ out.ai[1] }, 5.0);
        assert_eq!({ out.ai[3] }, 50.0);
        assert!({ out.scale } < 1.0);
        // 60 ticks later the teleport lands at the spot.
        let mut r2 = out;
        r2.ai[0] = 59.0;
        let (out2, _) = run(15, r2, &w, 4, quiet).unwrap();
        assert_eq!({ out2.ai[1] }, 6.0);
        assert!(({ out2.position_x } + out2.width as f32 / 2.0 - 300.0).abs() <= 1.0);
    }
}
