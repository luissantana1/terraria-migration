//! NPC AI style 37, `NPC.AI_037_Destroyer` (pristine NPC.cs 50343), as a phase machine over the shared pump.
//!
//! Native: the mech-queen chain count (context table), targeting, the segment fade-in, the probe laser timer and aim
//! with its draws, the tile-overlap scan, the head's dig / fly movement and the segment follow. Host
//! (NpcStyle37.cs): presentation 3700..=3701 (fade dust, light), services 3700..=3705 (the previous segment's alpha and
//! life with `IsMechQueenUp`, the segment death, the body spawn loop, the probe laser with its damage and lifetime, the
//! daylight despawn of every Destroyer NPC, and the Mechdusa head anchoring). The dig sound is a SOUND command.
//!
//! Locals that survive a yield: extra[0] the chain count `num`, extra[1] `flag2` (in tiles / dig mode), extra[2]
//! `IsMechQueenUp`, extra[3] the previous segment's alpha, extra[4] the fade applies, scratch_f[0] / scratch_f[1] the
//! head's target vector (`num21`, `num22`), scratch_f[2] `num18` (top speed), scratch_f[3] the previous segment's life.

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_FADE_DUST: i32 = npc_family_id(37, 0); // 2 dust 182 while fading in
pub const P_LIGHT: i32 = npc_family_id(37, 1); // Lighting.AddLight(i1, i2, 0.3, 0.1, 0.05)

pub const S_INFO: i32 = npc_family_id(37, 0); // int = Main.npc[i1].alpha, float = its life, bool = NPC.IsMechQueenUp
pub const S_KILL_SEGMENT: i32 = npc_family_id(37, 1); // HitEffect(); checkDead();
pub const S_SPAWN_BODY: i32 = npc_family_id(37, 2); // the head's segment spawn loop (links ai[0] / ai[1], SendData)
pub const S_LASER: i32 = npc_family_id(37, 3); // probe laser 100 at (f0, f1) with velocity (f2, f3), damage, timeLeft 300
pub const S_DEACTIVATE_ALL: i32 = npc_family_id(37, 4); // every NPC with this aiStyle: active = false
pub const S_MECH_QUEEN: i32 = npc_family_id(37, 5); // the IsMechQueenUp head anchoring block

const PH_START: u16 = 0;
const PH_INFO: u16 = 1;
const PH_FADE: u16 = 2;
const PH_SERVER: u16 = 3;
const PH_PROBE: u16 = 4;
const PH_TILES: u16 = 5;
const PH_LIGHT_DONE: u16 = 6;
const PH_MOVE: u16 = 7;
const PH_HEAD_AFTER_SOUND: u16 = 8;
const PH_TAIL: u16 = 9;
const PH_END: u16 = 10;
const PH_MECH_DONE: u16 = 11;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let net_client = input.net_mode == 1;
    let ty = state.record.npc_type;
    match state.phase {
        PH_START => {
            let prev = state.record.ai[1] as i32;
            yield_cmd(state, PH_INFO, service(S_INFO, &[prev], &[]))
        }
        PH_INFO => {
            let h = answer(host)?;
            let mech_queen = h.bool_value != 0;
            state.extra = [0; 8];
            state.extra[2] = mech_queen as i32;
            state.extra[3] = h.int_value;
            state.scratch_f[3] = h.float_value;
            let r = &mut state.record;
            let mut num = 0;
            let num2 = 10;
            if mech_queen && ty != 134 {
                let mut num3 = r.ai[1] as i32;
                while num3 > 0 && num3 < NPC_SLOTS as i32 {
                    let n = ctx.npc(num3).ok_or(NPC_ERR_TABLE)?;
                    if n.active != 0 && n.npc_type >= 134 && n.npc_type <= 136 {
                        num += 1;
                        if n.npc_type == 134 {
                            break;
                        }
                        if num >= num2 {
                            num = 0;
                            break;
                        }
                        num3 = n.ai[1] as i32;
                        continue;
                    }
                    num = 0;
                    break;
                }
            }
            state.extra[0] = num;
            if r.ai[3] > 0.0 {
                r.real_life = r.ai[3] as i32;
            }
            if r.target < 0 || r.target == 255 || player(ctx, r.target)?.dead != 0 {
                target_closest(r, ctx, true)?;
            }
            if (134..=136).contains(&ty) && (ty == 134 || state.extra[3] < 128) {
                state.extra[4] = 1;
                if r.alpha != 0 {
                    return yield_cmd(state, PH_FADE, presentation(P_FADE_DUST, &[], &[]));
                }
            }
            state.phase = PH_FADE;
            Ok(None)
        }
        PH_FADE => {
            host.take();
            let prev_life = state.scratch_f[3];
            let r = &mut state.record;
            if state.extra[4] != 0 {
                r.alpha -= 42;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
            }
            if ty > 134 && (r.ai[1] <= 0.0 || prev_life <= 0.0) {
                r.life = 0;
                return yield_cmd(state, PH_SERVER, service(S_KILL_SEGMENT, &[], &[]));
            }
            state.phase = PH_SERVER;
            Ok(None)
        }
        PH_SERVER => {
            host.take();
            if !net_client && state.record.ai[0] == 0.0 && ty == 134 {
                let r = &mut state.record;
                r.ai[3] = r.who_am_i as f32;
                r.real_life = r.who_am_i;
                return yield_cmd(state, PH_PROBE, service(S_SPAWN_BODY, &[], &[]));
            }
            state.phase = PH_PROBE;
            Ok(None)
        }
        PH_PROBE => {
            host.take();
            state.phase = PH_TILES;
            if !net_client && ty == 135 {
                let r = &mut state.record;
                r.local_ai[0] += next_max(rng, 4)? as f32;
                if r.local_ai[0] >= next_range(rng, 1400, 26000)? as f32 {
                    r.local_ai[0] = 0.0;
                    target_closest(r, ctx, true)?;
                    let p = *player(ctx, r.target)?;
                    if can_hit_player(r, &p)? {
                        let mut vx = r.position_x + r.width as f32 * 0.5;
                        let mut vy = r.position_y + (r.height / 2) as f32;
                        let mut num8 = p.position_x + p.width as f32 * 0.5 - vx + next_range(rng, -20, 21)? as f32;
                        let mut num9 = p.position_y + p.height as f32 * 0.5 - vy + next_range(rng, -20, 21)? as f32;
                        let mut num10 = ((num8 * num8 + num9 * num9) as f64).sqrt() as f32;
                        num10 = 8.0 / num10;
                        num8 *= num10;
                        num9 *= num10;
                        num8 += next_range(rng, -20, 21)? as f32 * 0.05;
                        num9 += next_range(rng, -20, 21)? as f32 * 0.05;
                        vx += num8 * 5.0;
                        vy += num9 * 5.0;
                        r.net_update = 1;
                        return yield_cmd(state, PH_TILES, service(S_LASER, &[], &[vx, vy, num8, num9]));
                    }
                }
            }
            Ok(None)
        }
        PH_TILES => {
            host.take();
            let r = &mut state.record;
            let mut num13 = (r.position_x / 16.0) as i32 - 1;
            let mut num14 = ((r.position_x + r.width as f32) / 16.0) as i32 + 2;
            let mut num15 = (r.position_y / 16.0) as i32 - 1;
            let mut num16 = ((r.position_y + r.height as f32) / 16.0) as i32 + 2;
            if num13 < 0 {
                num13 = 0;
            }
            if num14 > input.max_tiles_x {
                num14 = input.max_tiles_x;
            }
            if num15 < 0 {
                num15 = 0;
            }
            if num16 > input.max_tiles_y {
                num16 = input.max_tiles_y;
            }
            let mut flag2 = false;
            for k in num13..num14 {
                for l in num15..num16 {
                    let Some(c) = cell(&input, k, l)? else { continue };
                    if (c.nactive && (c.solid || (c.solid_top && c.frame_y == 0))) || c.liquid > 64 {
                        let (tx, ty_) = ((k * 16) as f32, (l * 16) as f32);
                        if r.position_x + r.width as f32 > tx && r.position_x < tx + 16.0 && r.position_y + r.height as f32 > ty_ && r.position_y < ty_ + 16.0 {
                            flag2 = true;
                            break;
                        }
                    }
                }
            }
            state.extra[1] = flag2 as i32;
            if !flag2 {
                if ty != 135 || r.ai[2] != 1.0 {
                    let lx = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32;
                    let ly = ((r.position_y + (r.height / 2) as f32) / 16.0) as i32;
                    return yield_cmd(state, PH_LIGHT_DONE, presentation(P_LIGHT, &[lx, ly], &[]));
                }
                state.phase = PH_LIGHT_DONE;
            } else {
                r.local_ai[1] = 0.0;
                state.phase = PH_MOVE;
            }
            Ok(None)
        }
        PH_LIGHT_DONE => {
            host.take();
            let p = *player(ctx, state.record.target)?;
            let r = &mut state.record;
            r.local_ai[1] = 1.0;
            if ty == 134 {
                let (rx, ry, rw, rh) = (r.position_x as i32, r.position_y as i32, r.width, r.height);
                let num17 = 1000;
                let mut flag3 = true;
                if r.position_y > p.position_y {
                    for m in ctx.players.iter().take(PLAYER_SLOTS) {
                        if m.active != 0 {
                            let (qx, qy, qw, qh) = (m.position_x as i32 - num17, m.position_y as i32 - num17, num17 * 2, num17 * 2);
                            if qx < rx + rw && rx < qx + qw && qy < ry + rh && ry < qy + qh {
                                flag3 = false;
                                break;
                            }
                        }
                    }
                    if flag3 {
                        state.extra[1] = 1;
                    }
                }
            }
            state.phase = PH_MOVE;
            Ok(None)
        }
        PH_MOVE => {
            host.take();
            let p = *player(ctx, state.record.target)?;
            let mut flag2 = state.extra[1] != 0;
            let r = &mut state.record;
            let mut num18 = 16.0f32;
            let day = input.remix_world == 0 && input.day_time != 0;
            let mut deactivate = false;
            if day || p.dead != 0 {
                flag2 = false;
                r.velocity_y += 1.0;
                if r.position_y as f64 > input.world_surface * 16.0 {
                    r.velocity_y += 1.0;
                    num18 = 32.0;
                }
                if r.position_y as f64 > input.rock_layer * 16.0 {
                    deactivate = true;
                }
            }
            state.extra[1] = flag2 as i32;
            state.scratch_f[2] = num18;
            if deactivate {
                return yield_cmd(state, PH_TAIL, service(S_DEACTIVATE_ALL, &[], &[]));
            }
            state.phase = PH_TAIL;
            Ok(None)
        }
        PH_TAIL => {
            host.take();
            let p = *player(ctx, state.record.target)?;
            let flag2 = state.extra[1] != 0;
            let num18 = state.scratch_f[2];
            let num = state.extra[0];
            let num2 = 10;
            let mut num19 = 0.1f32;
            if input.get_good_world != 0 {
                num19 *= 1.2;
            }
            let r = &mut state.record;
            let mut v3x = r.position_x + r.width as f32 * 0.5;
            let mut v3y = r.position_y + r.height as f32 * 0.5;
            let mut num21 = p.position_x + (p.width / 2) as f32;
            let mut num22 = p.position_y + (p.height / 2) as f32;
            num21 = ((num21 / 16.0) as i32 * 16) as f32;
            num22 = ((num22 / 16.0) as i32 * 16) as f32;
            v3x = ((v3x / 16.0) as i32 * 16) as f32;
            v3y = ((v3y / 16.0) as i32 * 16) as f32;
            num21 -= v3x;
            num22 -= v3y;
            let mut num23 = ((num21 * num21 + num22 * num22) as f64).sqrt() as f32;
            if r.ai[1] > 0.0 && r.ai[1] < (NPC_SLOTS + 1) as f32 {
                let prev = *ctx.npc(r.ai[1] as i32).ok_or(NPC_ERR_TABLE)?;
                let mut num24 = (44.0 * r.scale) as i32;
                let v3x = r.position_x + r.width as f32 * 0.5;
                let v3y = r.position_y + r.height as f32 * 0.5;
                num21 = prev.position_x + (prev.width / 2) as f32 - v3x;
                num22 = prev.position_y + (prev.height / 2) as f32 - v3y;
                if num > 0 {
                    let mut num25 = num24 as f32 - num24 as f32 * ((num as f32 - 1.0) * 0.1);
                    if num25 < 0.0 {
                        num25 = 0.0;
                    }
                    if num25 > num24 as f32 {
                        num25 = num24 as f32;
                    }
                    num22 = prev.position_y + (prev.height / 2) as f32 + num25 - v3y;
                }
                r.rotation = (num22 as f64).atan2(num21 as f64) as f32 + 1.57;
                num23 = ((num21 * num21 + num22 * num22) as f64).sqrt() as f32;
                if num > 0 {
                    num24 = num24 / num2 * num;
                }
                num23 = (num23 - num24 as f32) / num23;
                num21 *= num23;
                num22 *= num23;
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.position_x += num21;
                r.position_y += num22;
                num21 = prev.position_x + (prev.width / 2) as f32 - v3x;
                num22 = prev.position_y + (prev.height / 2) as f32 - v3y;
                r.rotation = (num22 as f64).atan2(num21 as f64) as f32 + 1.57;
                state.phase = PH_END;
                return Ok(None);
            }
            if !flag2 {
                target_closest(r, ctx, true)?;
                r.velocity_y += 0.15;
                if r.velocity_y > num18 {
                    r.velocity_y = num18;
                }
                if ((r.velocity_x.abs() + r.velocity_y.abs()) as f64) < num18 as f64 * 0.4 {
                    if r.velocity_x < 0.0 {
                        r.velocity_x -= num19 * 1.1;
                    } else {
                        r.velocity_x += num19 * 1.1;
                    }
                } else if r.velocity_y == num18 {
                    if r.velocity_x < num21 {
                        r.velocity_x += num19;
                    } else if r.velocity_x > num21 {
                        r.velocity_x -= num19;
                    }
                } else if r.velocity_y > 4.0 {
                    if r.velocity_x < 0.0 {
                        r.velocity_x += num19 * 0.9;
                    } else {
                        r.velocity_x -= num19 * 0.9;
                    }
                }
                head_rotation(r, flag2);
                state.phase = PH_END;
                return Ok(None);
            }
            state.scratch_f[0] = num21;
            state.scratch_f[1] = num22;
            if r.sound_delay == 0 {
                let mut num26 = num23 / 40.0;
                if num26 < 10.0 {
                    num26 = 10.0;
                }
                if num26 > 20.0 {
                    num26 = 20.0;
                }
                r.sound_delay = num26 as i32;
                let (sx, sy) = (r.position_x as i32, r.position_y as i32);
                return yield_cmd(state, PH_HEAD_AFTER_SOUND, sound(15, sx, sy, 1));
            }
            state.phase = PH_HEAD_AFTER_SOUND;
            Ok(None)
        }
        PH_HEAD_AFTER_SOUND => {
            host.take();
            let mut num21 = state.scratch_f[0];
            let mut num22 = state.scratch_f[1];
            let num18 = state.scratch_f[2];
            let mut num19 = 0.1f32;
            let mut num20 = 0.15f32;
            if input.get_good_world != 0 {
                num19 *= 1.2;
                num20 *= 1.2;
            }
            let r = &mut state.record;
            let num23 = ((num21 * num21 + num22 * num22) as f64).sqrt() as f32;
            let num27 = num21.abs();
            let num28 = num22.abs();
            let num29 = num18 / num23;
            num21 *= num29;
            num22 *= num29;
            let (vx, vy) = (r.velocity_x, r.velocity_y);
            if ((vx > 0.0 && num21 > 0.0) || (vx < 0.0 && num21 < 0.0)) && ((vy > 0.0 && num22 > 0.0) || (vy < 0.0 && num22 < 0.0)) {
                if r.velocity_x < num21 {
                    r.velocity_x += num20;
                } else if r.velocity_x > num21 {
                    r.velocity_x -= num20;
                }
                if r.velocity_y < num22 {
                    r.velocity_y += num20;
                } else if r.velocity_y > num22 {
                    r.velocity_y -= num20;
                }
            }
            let (vx, vy) = (r.velocity_x, r.velocity_y);
            if (vx > 0.0 && num21 > 0.0) || (vx < 0.0 && num21 < 0.0) || (vy > 0.0 && num22 > 0.0) || (vy < 0.0 && num22 < 0.0) {
                if r.velocity_x < num21 {
                    r.velocity_x += num19;
                } else if r.velocity_x > num21 {
                    r.velocity_x -= num19;
                }
                if r.velocity_y < num22 {
                    r.velocity_y += num19;
                } else if r.velocity_y > num22 {
                    r.velocity_y -= num19;
                }
                if (num22.abs() as f64) < num18 as f64 * 0.2 && ((r.velocity_x > 0.0 && num21 < 0.0) || (r.velocity_x < 0.0 && num21 > 0.0)) {
                    if r.velocity_y > 0.0 {
                        r.velocity_y += num19 * 2.0;
                    } else {
                        r.velocity_y -= num19 * 2.0;
                    }
                }
                if (num21.abs() as f64) < num18 as f64 * 0.2 && ((r.velocity_y > 0.0 && num22 < 0.0) || (r.velocity_y < 0.0 && num22 > 0.0)) {
                    if r.velocity_x > 0.0 {
                        r.velocity_x += num19 * 2.0;
                    } else {
                        r.velocity_x -= num19 * 2.0;
                    }
                }
            } else if num27 > num28 {
                if r.velocity_x < num21 {
                    r.velocity_x += num19 * 1.1;
                } else if r.velocity_x > num21 {
                    r.velocity_x -= num19 * 1.1;
                }
                if ((r.velocity_x.abs() + r.velocity_y.abs()) as f64) < num18 as f64 * 0.5 {
                    if r.velocity_y > 0.0 {
                        r.velocity_y += num19;
                    } else {
                        r.velocity_y -= num19;
                    }
                }
            } else {
                if r.velocity_y < num22 {
                    r.velocity_y += num19 * 1.1;
                } else if r.velocity_y > num22 {
                    r.velocity_y -= num19 * 1.1;
                }
                if ((r.velocity_x.abs() + r.velocity_y.abs()) as f64) < num18 as f64 * 0.5 {
                    if r.velocity_x > 0.0 {
                        r.velocity_x += num19;
                    } else {
                        r.velocity_x -= num19;
                    }
                }
            }
            head_rotation(r, true);
            state.phase = PH_END;
            Ok(None)
        }
        PH_END => {
            if state.extra[2] != 0 && ty == 134 {
                return yield_cmd(state, PH_MECH_DONE, service(S_MECH_QUEEN, &[], &[]));
            }
            finish(state)
        }
        PH_MECH_DONE => {
            host.take();
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The head's rotation and net-update bookkeeping at the end of the free-movement branch.
fn head_rotation(r: &mut NpcRecord, flag2: bool) {
    r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32 + 1.57;
    if r.npc_type == 134 {
        if flag2 {
            if r.local_ai[0] != 1.0 {
                r.net_update = 1;
            }
            r.local_ai[0] = 1.0;
        } else {
            if r.local_ai[0] != 0.0 {
                r.net_update = 1;
            }
            r.local_ai[0] = 0.0;
        }
        let (vx, vy, ovx, ovy) = (r.velocity_x, r.velocity_y, r.old_velocity_x, r.old_velocity_y);
        if ((vx > 0.0 && ovx < 0.0) || (vx < 0.0 && ovx > 0.0) || (vy > 0.0 && ovy < 0.0) || (vy < 0.0 && ovy > 0.0)) && r.just_hit == 0 {
            r.net_update = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    fn info(c: &NpcCommand, _: &mut NpcRecord) -> (i32, f32, bool) {
        if c.kind == NPC_CMD_SERVICE && { c.ints }[0] == S_INFO {
            (0, 100.0, false)
        } else {
            (0, 0.0, false)
        }
    }

    #[test]
    fn head_spawns_its_body_and_digs_toward_the_player() {
        let _g = grid(|_, y| y >= 20);
        let w = world(300.0, 200.0);
        let mut r = npc(134, 37, 300.0, 600.0, 38, 38);
        r.alpha = 255;
        r.who_am_i = 4;
        r.sound_delay = 0;
        let (out, cmds) = run(37, r, &w, 1, info).unwrap();
        let k = kinds(&cmds);
        assert_eq!(k[0], (NPC_CMD_SERVICE, S_INFO));
        assert!(k.contains(&(NPC_CMD_PRESENTATION, P_FADE_DUST)));
        assert!(k.contains(&(NPC_CMD_SERVICE, S_SPAWN_BODY)));
        assert!(k.iter().any(|(kind, _)| *kind == NPC_CMD_SOUND), "in tiles: dig sound");
        assert_eq!(({ out.alpha }, { out.real_life }, { out.local_ai[0] }), (213, 4, 1.0));
        assert!({ out.velocity_y } < 0.0, "digs up toward the player");
    }

    #[test]
    fn body_follows_the_previous_segment() {
        let _g = grid(|_, _| false);
        let mut w = world(300.0, 200.0);
        w.npcs[4] = NpcPeer { active: 1, npc_type: 134, position_x: 300.0, position_y: 300.0, width: 38, height: 38, ai: [5.0, 0.0, 0.0, 4.0], ..w.npcs[4] };
        let mut r = npc(135, 37, 300.0, 400.0, 38, 38);
        r.ai = [6.0, 4.0, 0.0, 4.0];
        r.who_am_i = 5;
        r.local_ai[0] = -1.0e9;
        let (out, _) = run(37, r, &w, 1, info).unwrap();
        // centres were 100 apart; the segment closes to 44 px (scale 1).
        let (cx, cy) = out.center();
        assert!((dist(cx, cy, 319.0, 319.0) - 44.0).abs() < 1e-3);
        assert_eq!(({ out.velocity_x }, { out.velocity_y }), (0.0, 0.0));
        assert_eq!({ out.real_life }, 4);
    }
}
