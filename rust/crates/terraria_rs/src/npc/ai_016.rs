//! NPC AI style 16: swimmers (fish, sharks, piranhas, arapaima, the flying fish variants 615/688/692; the
//! `aiStyle == 16` block of `NPC.AI()`, pristine NPC.cs 23631).
//!
//! Phases:
//!   0  TargetClosest when facing nowhere; the type 688 float and the type 615 leap/rest states (both end the call;
//!      type 615's water rest may play SOUND 45 -> 9); in water the chasers retarget and ask the target's `wet`
//!      (service 1600) -> 1, else 1 inline; out of water the flop (server: draws, then service 1601) -> 3.
//!   1  in water: the slope push, the bounces, type 102's light (presentation 1600) -> 2, else 2 inline.
//!   2  the swim (chase or patrol); the rotation; done.
//!   3  after the flop: gravity, `ai[0] = 1`, the rotation; done.
//!   9  done.
//!
//! Ids:
//!   service 1600       bool = `Main.player[i1].wet`.
//!   service 1601       `NetUpdateIgnoreSpamLimit()`.
//!   presentation 1600  `Lighting.AddLight(i1, i2, 0.07f, 0.04f, 0.025f)`.
//! Scratch: extra[0] = flag25 (chasing the target).

use super::*;

pub(in crate::npc) mod kit;
use kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_PLAYER_WET: i32 = npc_family_id(16, 0);
pub const S_NET_UPDATE_NO_SPAM: i32 = npc_family_id(16, 1);
pub const P_LIGHT: i32 = npc_family_id(16, 0);

const PI: f32 = std::f32::consts::PI;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn clamp_tilt(r: &mut NpcRecord) {
    if r.rotation < PI * -2.0 / 5.0 {
        r.rotation = PI * -2.0 / 5.0;
    }
    if r.rotation > PI * 2.0 / 5.0 {
        r.rotation = PI * 2.0 / 5.0;
    }
}

fn top_tile(r: &NpcRecord) -> (i32, i32) {
    let (tx, ty) = top(r);
    ((tx as i32) >> 4, (ty as i32) >> 4)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let r = &mut state.record;
            if r.direction == 0 {
                target_closest(r, ctx, true)?;
            }
            if r.npc_type == 688 {
                if input.net_mode != 1 {
                    if r.just_hit != 0 && r.ai[2] == 0.0 {
                        r.ai[2] = 1.0;
                        r.local_ai[0] = 180.0;
                        r.net_update = 1;
                    } else {
                        r.local_ai[0] -= 1.0;
                        if r.local_ai[0] <= 0.0 {
                            r.local_ai[0] = 120.0;
                            if r.ai[2] == 1.0 {
                                r.ai[2] = 0.0;
                            }
                            if r.just_hit != 0 {
                                r.ai[2] = 1.0;
                            }
                            r.net_update = 1;
                        }
                    }
                }
                if r.ai[2] == 1.0 {
                    r.velocity_x *= 0.98;
                    r.velocity_y *= 0.98;
                    let (x, y) = top_tile(r);
                    let (ok, line) = water_line(&input, x, y)?;
                    if ok {
                        let num265 = top(r).1 - 5.0;
                        if r.center().1 > line {
                            r.velocity_y -= 0.4;
                            if r.velocity_y < -2.0 {
                                r.velocity_y = -2.0;
                            }
                            if num265 + r.velocity_y < line {
                                r.velocity_y = line - num265;
                            }
                        } else {
                            r.velocity_y = r.velocity_y.min(line - num265);
                            if (num265 - line).abs() < 2.0 {
                                r.velocity_y = 0.0;
                            }
                        }
                    } else if r.wet != 0 {
                        r.velocity_y -= 0.3;
                        if r.velocity_y < -10.0 {
                            r.velocity_y = -10.0;
                        }
                    } else {
                        r.velocity_y += 0.3;
                        if r.velocity_y > 10.0 {
                            r.velocity_y = 10.0;
                        }
                    }
                    return finish(state);
                }
            }
            if r.npc_type == 615 {
                if r.ai[2] == 0.0 {
                    let num266 = draw_range(rng, 300, 1200)?;
                    r.ai[3] += 1.0;
                    if r.ai[3] >= num266 as f32 {
                        r.ai[2] = draw_range(rng, 1, 3)? as f32;
                        if r.ai[2] == 1.0
                            && !crate::tile_grid::projectile_can_hit_line(r.position_x, r.position_y, r.width, r.height, r.position_x, r.position_y - 128.0, r.width, r.height, input.max_tiles_x, input.max_tiles_y)?
                        {
                            r.ai[2] = 2.0;
                        }
                        if r.ai[2] == 2.0 {
                            target_closest(r, ctx, true)?;
                        }
                        r.ai[3] = 0.0;
                        r.net_update = 1;
                    }
                }
                if r.ai[2] == 1.0 {
                    if r.collide_y != 0 || r.collide_x != 0 {
                        r.ai[2] = 0.0;
                        r.ai[3] = 0.0;
                        r.net_update = 1;
                    } else if r.wet != 0 {
                        r.velocity_y -= 0.4;
                        if r.velocity_y < -6.0 {
                            r.velocity_y = -6.0;
                        }
                        r.rotation = r.velocity_y * r.direction as f32 * 0.3;
                        clamp_tilt(r);
                        if r.ai[3] == 1.0 {
                            r.ai[2] = 0.0;
                            r.ai[3] = 0.0;
                            r.net_update = 1;
                        }
                    } else {
                        r.rotation += r.direction as f32 * 0.2;
                        r.ai[3] = 1.0;
                        r.velocity_y += 0.3;
                        if r.velocity_y > 10.0 {
                            r.velocity_y = 10.0;
                        }
                    }
                    return finish(state);
                }
                if r.ai[2] == 2.0 {
                    if r.collide_y != 0 || r.collide_x != 0 {
                        r.ai[2] = 0.0;
                        r.ai[3] = 0.0;
                        r.net_update = 1;
                    } else if r.wet != 0 {
                        r.velocity_y -= 0.4;
                        if r.velocity_y < -6.0 {
                            r.velocity_y = -6.0;
                        }
                        r.rotation = r.velocity_y * r.direction as f32 * 0.3;
                        clamp_tilt(r);
                        let (x, y) = top_tile(r);
                        let (ok, line) = water_line(&input, x, y)?;
                        if ok {
                            let y = line + 0.0 - r.position_y;
                            r.velocity_y = y.clamp(-2.0, 0.5);
                            r.rotation = -PI / 5.0 * r.direction as f32;
                            r.velocity_x *= 0.95;
                            if r.ai[3] == 0.0 {
                                r.net_update = 1;
                            }
                            r.ai[3] += 1.0;
                            if r.ai[3] >= 300.0 {
                                r.ai[2] = 0.0;
                                r.ai[3] = 0.0;
                                r.net_update = 1;
                                r.velocity_y = 4.0;
                            }
                            if r.ai[3] == 60.0 && draw_max(rng, 2)? == 0 {
                                let c = sound(45, r.position_x as i32, r.position_y as i32, 1);
                                return wait(state, 9, c);
                            }
                        }
                    } else {
                        r.ai[2] = 0.0;
                        r.ai[3] = 0.0;
                        r.net_update = 1;
                        r.velocity_y += 0.3;
                        if r.velocity_y > 10.0 {
                            r.velocity_y = 10.0;
                        }
                    }
                    return finish(state);
                }
            }
            if r.wet != 0 {
                state.extra[0] = 0;
                if !matches!(r.npc_type, 55 | 592 | 607 | 615 | 688) {
                    target_closest(r, ctx, false)?;
                    let t = r.target;
                    return wait(state, 1, svc(S_PLAYER_WET, &[t], &[]));
                }
                return goto(state, 1);
            }
            if r.velocity_y == 0.0 {
                if r.npc_type == 65 || r.npc_type == 692 {
                    r.velocity_x *= 0.94;
                    if r.velocity_x > -0.2 && r.velocity_x < 0.2 {
                        r.velocity_x = 0.0;
                    }
                } else if input.net_mode != 1 {
                    r.velocity_y = draw_range(rng, -50, -20)? as f32 * 0.1;
                    r.velocity_x = draw_range(rng, -20, 20)? as f32 * 0.1;
                    r.direction = if draw_max(rng, 2)? == 0 { 1 } else { -1 };
                    return wait(state, 3, svc(S_NET_UPDATE_NO_SPAM, &[], &[]));
                }
            }
            goto(state, 3)
        }
        1 => {
            if let Some(h) = host.take() {
                let r = &state.record;
                let p = player_at(ctx, r.target);
                if h.bool_value != 0 && p.dead == 0 && can_hit(r.position_x, r.position_y, r.width, r.height, p.position_x, p.position_y, p.width, p.height)? {
                    state.extra[0] = 1;
                }
            }
            let flag25 = state.extra[0] != 0;
            let r = &mut state.record;
            let num267 = r.center().0 as i32 / 16;
            let num268 = (r.position_y + r.height as f32) as i32 / 16;
            let slope_of = |x: i32, y: i32| -> Result<i32, i32> { Ok(crate::tile_grid::projectile_tile_cell(x, y)?.map_or(0, |c| c.2 as i32)) };
            let s0 = slope_of(num267, num268)?;
            let s1 = if s0 == 1 || s0 == 2 { 0 } else { slope_of(num267, num268 + 1)? };
            for s in [s0, s1] {
                // topSlope: slope 1 or 2; leftSlope: slope 1 or 3.
                if s == 1 || s == 2 {
                    if s == 1 {
                        r.direction = -1;
                        r.velocity_x = r.velocity_x.abs() * -1.0;
                    } else {
                        r.direction = 1;
                        r.velocity_x = r.velocity_x.abs();
                    }
                    break;
                }
            }
            if !flag25 {
                if r.collide_x != 0 {
                    r.velocity_x *= -1.0;
                    r.direction *= -1;
                    r.net_update = 1;
                }
                if r.collide_y != 0 {
                    r.net_update = 1;
                    if r.velocity_y > 0.0 {
                        r.velocity_y = r.velocity_y.abs() * -1.0;
                        r.direction_y = -1;
                        r.ai[0] = -1.0;
                    } else if r.velocity_y < 0.0 {
                        r.velocity_y = r.velocity_y.abs();
                        r.direction_y = 1;
                        r.ai[0] = 1.0;
                    }
                }
            }
            if r.npc_type == 102 {
                let x = (r.position_x + (r.width / 2) as f32 + (r.direction * (r.width + 8)) as f32) as i32 / 16;
                let y = (r.position_y + 2.0) as i32 / 16;
                return wait(state, 2, pres(P_LIGHT, &[x, y], &[]));
            }
            goto(state, 2)
        }
        2 => {
            *host = None;
            swim(state, ctx)?;
            rotation(state, ctx);
            finish(state)
        }
        3 => {
            *host = None;
            let r = &mut state.record;
            r.velocity_y += 0.3;
            if r.velocity_y > 10.0 {
                r.velocity_y = 10.0;
            }
            r.ai[0] = 1.0;
            rotation(state, ctx);
            finish(state)
        }
        9 => {
            answer(host)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn swim(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let flag25 = state.extra[0] != 0;
    let r = &mut state.record;
    if flag25 {
        if r.ai[0] != 0.0 {
            r.ai[0] = 0.0;
            r.net_update = 1;
        }
        target_closest(r, ctx, true)?;
        let (dx, dy) = (r.direction as f32, r.direction_y as f32);
        if r.npc_type == 157 {
            if r.velocity_x > 0.0 && r.direction < 0 {
                r.velocity_x *= 0.95;
            }
            if r.velocity_x < 0.0 && r.direction > 0 {
                r.velocity_x *= 0.95;
            }
            r.velocity_x += dx * 0.25;
            r.velocity_y += dy * 0.2;
            if r.velocity_x > 8.0 {
                r.velocity_x = 7.0;
            }
            if r.velocity_x < -8.0 {
                r.velocity_x = -7.0;
            }
            if r.velocity_y > 5.0 {
                r.velocity_y = 4.0;
            }
            if r.velocity_y < -5.0 {
                r.velocity_y = -4.0;
            }
        } else if matches!(r.npc_type, 65 | 102 | 692) {
            r.velocity_x += dx * 0.15;
            r.velocity_y += dy * 0.15;
            r.velocity_x = r.velocity_x.clamp(-5.0, 5.0);
            r.velocity_y = r.velocity_y.clamp(-3.0, 3.0);
        } else {
            r.velocity_x += dx * 0.1;
            r.velocity_y += dy * 0.1;
            r.velocity_x = r.velocity_x.clamp(-3.0, 3.0);
            r.velocity_y = r.velocity_y.clamp(-2.0, 2.0);
        }
        return Ok(());
    }
    if r.ai[0] == 0.0 {
        r.ai[0] = 1.0;
        r.net_update = 1;
    }
    if r.npc_type == 157 {
        let p = player_at(ctx, r.target);
        r.direction_y = if p.position_y > r.position_y { 1 } else { -1 };
        r.velocity_x += r.direction as f32 * 0.2;
        if r.velocity_x < -2.0 || r.velocity_x > 2.0 {
            r.velocity_x *= 0.95;
        }
        if r.ai[0] == -1.0 {
            let mut num269 = -0.6f32;
            if r.direction_y < 0 {
                num269 = -1.0;
            }
            if r.direction_y > 0 {
                num269 = -0.2;
            }
            r.velocity_y -= 0.02;
            if r.velocity_y < num269 {
                r.ai[0] = 1.0;
            }
        } else {
            let mut num270 = 0.6f32;
            if r.direction_y < 0 {
                num270 = 0.2;
            }
            if r.direction_y > 0 {
                num270 = 1.0;
            }
            r.velocity_y += 0.02;
            if r.velocity_y > num270 {
                r.ai[0] = -1.0;
            }
        }
    } else {
        r.velocity_x += r.direction as f32 * 0.1;
        let num271 = if r.npc_type == 615 { 3.0f32 } else { 1.0 };
        if r.velocity_x < -num271 || r.velocity_x > num271 {
            r.velocity_x *= 0.95;
        }
        if r.ai[0] == -1.0 {
            r.velocity_y -= 0.01;
            if r.velocity_y < -0.3 {
                r.ai[0] = 1.0;
            }
        } else {
            r.velocity_y += 0.01;
            if r.velocity_y > 0.3 {
                r.ai[0] = -1.0;
            }
        }
    }
    let num272 = (r.position_x + (r.width / 2) as f32) as i32 / 16;
    let num273 = (r.position_y + (r.height / 2) as f32) as i32 / 16;
    if tile_liquid(num272, num273 - 1)? > 128 {
        let active = |x: i32, y: i32| -> Result<bool, i32> { Ok(crate::tile_grid::projectile_tile_active_type(x, y)?.0) };
        if active(num272, num273 + 1)? || active(num272, num273 + 2)? {
            r.ai[0] = -1.0;
        }
    }
    if r.npc_type != 157 && (r.velocity_y > 0.4 || r.velocity_y < -0.4) {
        r.velocity_y *= 0.95;
    }
    Ok(())
}

fn rotation(state: &mut NpcAiState, ctx: &NpcContext) {
    let r = &mut state.record;
    if r.npc_type == 692 && r.ai[0] == 0.0 {
        let p = player_at(ctx, r.target);
        let (cx, cy) = r.center();
        let (px, py) = p.center();
        let (nx, ny) = safe_normalize(cx - px, cy - py);
        r.rotation = to_rotation(nx, ny);
        if r.sprite_direction == -1 {
            r.rotation += PI;
        }
        r.rotation = wrap_angle(r.rotation);
        r.rotation = r.rotation.clamp(-0.3, 0.3);
    } else {
        r.rotation = r.velocity_y * r.direction as f32 * 0.1;
        r.rotation = r.rotation.clamp(-0.2, 0.2);
    }
}

#[cfg(test)]
mod tests {
    use super::kit::testing::*;
    use super::*;

    #[test]
    fn fish_out_of_water_flops() {
        with_grid(|| {
            let (ps, ns) = world();
            let (r, cs) = run(advance, npc(16, 55), input(), &ps, &ns, 1, ok).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_NET_UPDATE_NO_SPAM)]);
            assert!({ r.velocity_y } < 0.0);
            assert_eq!({ r.ai }[0], 1.0);
        });
    }

    #[test]
    fn piranha_in_water_chases_a_wet_player() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = npc(16, 58);
            n.wet = 1;
            let (r, cs) = run(advance, n, input(), &ps, &ns, 1, |_, _| NpcHostResult { bool_value: 1, ..NpcHostResult::default() }).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_PLAYER_WET)]);
            assert_eq!({ r.ai }[0], 0.0, "chasing");
            assert!({ r.velocity_x } > 0.0);
            let (r, _) = run(advance, n, input(), &ps, &ns, 1, ok).unwrap();
            assert_eq!({ r.ai }[0], 1.0, "patrolling");
        });
    }
}
