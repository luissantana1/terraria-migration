//! NPC AI style 22, the hovering casters (pristine NPC.cs 24813, `aiStyle == 22`: wraiths, pixies, ghosts, the
//! Floaty Gross 122, the Moss Hornet's cousins 75 / 169 / 268, 253, 316, 330, 490), as a phase machine over the shared
//! pump.
//!
//! Native: the stuck detection, targeting, the per-type aim and fire timers (with the RotatedByRandom draws), the
//! ground-distance column scans, and the hover / bounce / cruise arithmetic. Host (NpcStyle22.cs): presentation
//! 2200..=2203 (light, dust, the 316 fade sound), service 2200 (`Main.pumpkinMoon`); projectiles and the type 75 sound
//! are SPAWN_PROJECTILE / SOUND commands.
//!
//! Locals that survive a yield: extra[0] `flag30`, extra[1] `flag31`, extra[2] `num312` (scan depth), extra[3]
//! `flag36` (firing distance), extra[4] `num310` (scan column), extra[5] `num311` (scan row), extra[6] pumpkin moon.
//! The netOffset blocks keep the offset position in the record across their yields, as pristine does.

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(22, 0); // Lighting.AddLight(i1, i2, f0, f1, f2)
pub const P_DUST75: i32 = npc_family_id(22, 1); // type 75 dust 55 (alpha 200, npc color), velocity * 0.3
pub const P_DUST169: i32 = npc_family_id(22, 2); // type 169 dust 92 (alpha 200), velocity * 0.3, noGravity
pub const P_DEATH55: i32 = npc_family_id(22, 3); // SoundEngine.PlaySound(SoundID.NPCDeath55, i1, i2)

pub const S_PUMPKIN_MOON: i32 = npc_family_id(22, 0); // bool = Main.pumpkinMoon

const PH_START: u16 = 0;
const PH_FLAGS: u16 = 1;
const PH_316_FADE: u16 = 2;
const PH_PRELUDE: u16 = 3;
const PH_122_A: u16 = 10;
const PH_122_B: u16 = 11;
const PH_75_A: u16 = 20;
const PH_75_B: u16 = 21;
const PH_169_A: u16 = 30;
const PH_169_B: u16 = 31;
const PH_169_C: u16 = 32;
const PH_SCAN: u16 = 40;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn offset(r: &mut NpcRecord, sign: f32) {
    if sign > 0.0 {
        r.position_x += r.net_offset_x;
        r.position_y += r.net_offset_y;
    } else {
        r.position_x -= r.net_offset_x;
        r.position_y -= r.net_offset_y;
    }
}

/// `(position.X + width * 0.5f, position.Y + height * 0.5f)` and the aim at the target's integer-half centre.
fn aim(r: &NpcRecord, p: &NpcPlayer, speed: f32) -> (f32, f32, f32, f32) {
    let vx = r.position_x + r.width as f32 * 0.5;
    let vy = r.position_y + r.height as f32 * 0.5;
    let mut dx = p.position_x + (p.width / 2) as f32 - vx;
    let mut dy = p.position_y + (p.height / 2) as f32 - vy;
    let mut l = ((dx * dx + dy * dy) as f64).sqrt() as f32;
    l = speed / l;
    dx *= l;
    dy *= l;
    (vx, vy, dx, dy)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let net_client = input.net_mode == 1;
    let ty = state.record.npc_type;
    match state.phase {
        PH_START => {
            state.extra = [0; 8];
            if ty == 330 {
                return yield_cmd(state, PH_FLAGS, service(S_PUMPKIN_MOON, &[], &[]));
            }
            state.phase = PH_FLAGS;
        }
        PH_FLAGS => {
            if let Some(h) = host.take() {
                state.extra[6] = (h.bool_value != 0) as i32;
            }
            let mut flag31 = false;
            if ty == 330 && state.extra[6] == 0 {
                flag31 = true;
            }
            if ty == 253 && input.eclipse == 0 {
                flag31 = true;
            }
            if ty == 490 && input.day_time != 0 {
                flag31 = true;
            }
            state.extra[1] = flag31 as i32;
            let r = &mut state.record;
            if r.just_hit != 0 {
                r.ai[2] = 0.0;
            }
            if ty == 316 {
                let far = |r: &NpcRecord| -> Result<bool, i32> {
                    let p = player(ctx, r.target)?;
                    let (cx, cy) = r.center();
                    let (px, py) = p.center();
                    Ok(p.dead != 0 || dist(cx, cy, px, py) > 3000.0)
                };
                if far(r)? {
                    if r.ai[3] == 1.0 {
                        if r.local_ai[3] == 0.0 {
                            r.local_ai[3] = 1.0;
                            let (cx, cy) = r.center();
                            return yield_cmd(state, PH_316_FADE, presentation(P_DEATH55, &[cx as i32, cy as i32], &[]));
                        }
                        state.phase = PH_316_FADE;
                        return Ok(None);
                    }
                    target_closest(r, ctx, true)?;
                    if far(r)? {
                        encourage_despawn(r, 10);
                        state.extra[0] = 1;
                        state.extra[1] = 1;
                    }
                }
            }
            state.phase = PH_PRELUDE;
        }
        PH_316_FADE => {
            host.take();
            state.extra[1] = 1;
            let r = &mut state.record;
            let o = opacity(r) - 0.025;
            set_opacity(r, o);
            if opacity(r) <= 0.0 {
                r.active = 0;
                r.net_update = 1;
            }
            state.phase = PH_PRELUDE;
        }
        PH_PRELUDE => {
            let flag31 = state.extra[1] != 0;
            let r = &mut state.record;
            if flag31 {
                if r.velocity_x == 0.0 {
                    r.velocity_x = next_range(rng, -1, 2)? as f32 * 1.5;
                    r.net_update = 1;
                }
            } else if r.ai[2] >= 0.0 {
                let mut num309 = 16;
                let mut flag32 = false;
                let mut flag33 = false;
                if r.position_x > r.ai[0] - num309 as f32 && r.position_x < r.ai[0] + num309 as f32 {
                    flag32 = true;
                } else if (r.velocity_x < 0.0 && r.direction > 0) || (r.velocity_x > 0.0 && r.direction < 0) {
                    flag32 = true;
                }
                num309 += 24;
                if r.position_y > r.ai[1] - num309 as f32 && r.position_y < r.ai[1] + num309 as f32 {
                    flag33 = true;
                }
                if flag32 && flag33 {
                    r.ai[2] += 1.0;
                    if r.ai[2] >= 30.0 && num309 == 16 {
                        state.extra[0] = 1;
                    }
                    if r.ai[2] >= 60.0 {
                        r.ai[2] = -200.0;
                        r.direction *= -1;
                        r.velocity_x *= -1.0;
                        r.collide_x = 0;
                        r.net_update = 1;
                    }
                } else {
                    r.ai[0] = r.position_x;
                    r.ai[1] = r.position_y;
                    r.ai[2] = 0.0;
                    r.net_update = 1;
                }
                target_closest(r, ctx, true)?;
            } else if ty == 253 {
                target_closest(r, ctx, true)?;
                r.ai[2] += 2.0;
            } else {
                if ty == 330 {
                    r.ai[2] += 0.1;
                } else {
                    r.ai[2] += 1.0;
                }
                let p = player(ctx, r.target)?;
                r.direction = if p.center().0 > r.center().0 { -1 } else { 1 };
            }
            let (cx, cy) = r.center();
            state.extra[4] = (cx / 16.0) as i32 + r.direction * 2;
            state.extra[5] = ((r.position_y + r.height as f32) / 16.0) as i32;
            state.extra[2] = 3;
            let p = player(ctx, r.target)?;
            let (px, py) = p.center();
            state.extra[3] = global_firing_distance_check(cx, cy, px, py) as i32;
            match ty {
                122 => {
                    offset(r, 1.0);
                    let (cx, cy) = r.center();
                    return yield_cmd(state, PH_122_A, presentation(P_LIGHT, &[cx as i32 / 16, cy as i32 / 16], &[0.4, 0.0, 0.25]));
                }
                75 => {
                    state.extra[2] = 4;
                    offset(r, 1.0);
                    if next_max(rng, 6)? == 0 {
                        return yield_cmd(state, PH_75_A, presentation(P_DUST75, &[], &[]));
                    }
                    state.phase = PH_75_A;
                }
                169 => {
                    offset(r, 1.0);
                    let lx = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32;
                    let ly = ((r.position_y + (r.height / 2) as f32) / 16.0) as i32;
                    return yield_cmd(state, PH_169_A, presentation(P_LIGHT, &[lx, ly], &[0.0, 0.6, 0.75]));
                }
                268 => {
                    r.rotation = r.velocity_x * 0.1;
                    state.extra[2] = if !(p.center().1 < r.center().1) { 6 } else { 12 };
                    if !net_client && r.confused == 0 {
                        r.ai[3] += 1.0;
                        if r.just_hit != 0 {
                            r.ai[3] = -45.0;
                            r.local_ai[1] = 0.0;
                        }
                        if !net_client && r.ai[3] >= (60 + next_max(rng, 60)?) as f32 {
                            r.ai[3] = 0.0;
                            if state.extra[3] != 0 && can_hit_player(r, p)? {
                                let num332 = 10.0f32;
                                let vx = r.position_x + r.width as f32 * 0.5 - 4.0;
                                let vy = r.position_y + r.height as f32 * 0.7;
                                let mut dx = p.position_x + (p.width / 2) as f32 - vx;
                                let num334 = dx.abs() * 0.1;
                                let mut dy = p.position_y + (p.height / 2) as f32 - vy - num334;
                                dx += next_range(rng, -10, 11)? as f32;
                                dy += next_range(rng, -30, 21)? as f32;
                                let mut l = ((dx * dx + dy * dy) as f64).sqrt() as f32;
                                l = num332 / l;
                                dx *= l;
                                dy *= l;
                                return yield_cmd(state, PH_SCAN, projectile(&input, vx, vy, dx, dy, 288, 40, 0.0, 0.0, 0.0, 0.0));
                            }
                        }
                    }
                    state.phase = PH_SCAN;
                }
                _ => state.phase = PH_SCAN,
            }
        }
        PH_122_A => {
            host.take();
            let p = *player(ctx, state.record.target)?;
            let r = &mut state.record;
            offset(r, -1.0);
            if r.just_hit != 0 {
                r.ai[3] = 0.0;
                r.local_ai[1] = 0.0;
            }
            state.phase = PH_122_B;
            if !net_client && r.ai[3] == 32.0 && !input.no_aggro(r.target as usize) {
                let (vx, vy, dx, dy) = aim(r, &p, 7.0);
                let max = (0.0125f32 * (std::f32::consts::PI * 2.0)) as f64;
                let a = rng.next_double() * max;
                let b = rng.next_double() * max;
                let (dx, dy) = rotated_by(dx, dy, a - b);
                return yield_cmd(state, PH_122_B, projectile(&input, vx, vy, dx, dy, 84, 25, 0.0, 0.0, 0.0, 0.0));
            }
        }
        PH_122_B => {
            host.take();
            let p = *player(ctx, state.record.target)?;
            let flag36 = state.extra[3] != 0;
            let r = &mut state.record;
            state.extra[2] = 8;
            if r.ai[3] > 0.0 {
                r.ai[3] += 1.0;
                if r.ai[3] >= 64.0 {
                    r.ai[3] = 0.0;
                }
            }
            if !net_client && r.ai[3] == 0.0 {
                r.local_ai[1] += 1.0;
                if r.local_ai[1] > 120.0 {
                    r.local_ai[1] = 0.0;
                    if flag36 && can_hit_player(r, &p)? && !input.no_aggro(r.target as usize) {
                        r.ai[3] = 1.0;
                        r.net_update = 1;
                    }
                }
            }
            state.phase = PH_SCAN;
        }
        PH_75_A => {
            host.take();
            if next_max(rng, 40)? == 0 {
                let r = &state.record;
                return yield_cmd(state, PH_75_B, sound(27, r.position_x as i32, r.position_y as i32, 1));
            }
            state.phase = PH_75_B;
        }
        PH_75_B => {
            host.take();
            offset(&mut state.record, -1.0);
            state.phase = PH_SCAN;
        }
        PH_169_A => {
            host.take();
            state.record.alpha = 30;
            if next_max(rng, 3)? == 0 {
                return yield_cmd(state, PH_169_B, presentation(P_DUST169, &[], &[]));
            }
            state.phase = PH_169_B;
        }
        PH_169_B => {
            host.take();
            let p = *player(ctx, state.record.target)?;
            let r = &mut state.record;
            offset(r, -1.0);
            if r.just_hit != 0 {
                r.ai[3] = 0.0;
                r.local_ai[1] = 0.0;
            }
            let (vx, vy, dx, dy) = aim(r, &p, 5.0);
            r.direction = if dx > 0.0 { 1 } else { -1 };
            r.sprite_direction = r.direction;
            r.rotation = if r.direction < 0 { ((-dy) as f64).atan2((-dx) as f64) as f32 } else { (dy as f64).atan2(dx as f64) as f32 };
            state.phase = PH_169_C;
            if !net_client && r.ai[3] == 16.0 {
                return yield_cmd(state, PH_169_C, projectile(&input, vx, vy, dx, dy, 128, 45, 0.0, 0.0, 0.0, 0.0));
            }
        }
        PH_169_C => {
            host.take();
            let p = *player(ctx, state.record.target)?;
            let r = &mut state.record;
            state.extra[2] = 10;
            if r.ai[3] > 0.0 {
                r.ai[3] += 1.0;
                if r.ai[3] >= 64.0 {
                    r.ai[3] = 0.0;
                }
            }
            if !net_client && r.ai[3] == 0.0 {
                r.local_ai[1] += 1.0;
                if r.local_ai[1] > 120.0 && can_hit_player(r, &p)? {
                    r.local_ai[1] = 0.0;
                    r.ai[3] = 1.0;
                    r.net_update = 1;
                }
            }
            state.phase = PH_SCAN;
        }
        PH_SCAN => {
            host.take();
            scan_and_move(state, ctx)?;
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

/// From the type 490 depth to the end of the style: all native.
fn scan_and_move(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let input = state.input;
    let ty = state.record.npc_type;
    let mut flag30 = state.extra[0] != 0;
    let flag31 = state.extra[1] != 0;
    let mut num312 = state.extra[2];
    let num310 = state.extra[4];
    let num311 = state.extra[5];
    let p = *player(ctx, state.record.target)?;
    let r = &mut state.record;
    let mut flag34 = true;
    let mut flag35 = false;
    if ty == 490 {
        num312 = 4;
        if r.target >= 0 {
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            let mut num341 = len(px - cx, py - cy);
            num341 /= 70.0;
            if num341 > 8.0 {
                num341 = 8.0;
            }
            num312 += num341 as i32;
        }
    }
    if r.position_y + r.height as f32 > p.position_y {
        if ty == 330 {
            flag34 = false;
        } else {
            for k in num311..num311 + num312 {
                if solid_or_liquid(&input, num310, k)? {
                    if k <= num311 + 1 {
                        flag35 = true;
                    }
                    flag34 = false;
                    break;
                }
            }
        }
    }
    if r.target >= 0 && input.no_aggro(r.target as usize) {
        let mut flag37 = false;
        for k in num311..num311 + num312 - 2 {
            if solid_or_liquid(&input, num310, k)? {
                flag37 = true;
                break;
            }
        }
        r.direction_y = if !flag37 { 1 } else { -1 };
    }
    if ty == 169 || ty == 268 {
        for k in num311 - 3..num311 {
            let c = cell(&input, num310, k)?;
            let hit = match c {
                Some(c) => (c.nactive && c.solid && !is_platform(num310, k)?) || c.liquid > 0,
                None => false,
            };
            if hit {
                flag35 = false;
                flag30 = true;
                break;
            }
        }
    }
    if flag30 {
        flag35 = false;
        flag34 = true;
        if ty == 268 {
            r.velocity_y += 2.0;
        }
    }
    if flag34 {
        if ty == 75 || ty == 169 {
            r.velocity_y += 0.2;
            if r.velocity_y > 2.0 {
                r.velocity_y = 2.0;
            }
        } else if ty == 490 {
            r.velocity_y += 0.03;
            if r.velocity_y > 0.75 {
                r.velocity_y = 0.75;
            }
        } else {
            r.velocity_y += 0.1;
            if ty == 316 && flag31 {
                r.velocity_y -= 0.05;
                if r.velocity_y > 6.0 {
                    r.velocity_y = 6.0;
                }
            } else if r.velocity_y > 3.0 {
                r.velocity_y = 3.0;
            }
        }
    } else {
        if ty == 75 || ty == 169 {
            if (r.direction_y < 0 && r.velocity_y > 0.0) || flag35 {
                r.velocity_y -= 0.2;
            }
        } else if ty == 490 {
            if (r.direction_y < 0 && r.velocity_y > 0.0) || flag35 {
                r.velocity_y -= 0.075;
            }
            if r.velocity_y < -0.75 {
                r.velocity_y = -0.75;
            }
        } else if r.direction_y < 0 && r.velocity_y > 0.0 {
            r.velocity_y -= 0.1;
        }
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
    }
    if ty == 75 && r.wet != 0 {
        r.velocity_y -= 0.2;
        if r.velocity_y < -2.0 {
            r.velocity_y = -2.0;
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
    let mut num345 = 2.0f32;
    if ty == 75 {
        num345 = 3.0;
    }
    if ty == 253 {
        num345 = 4.0;
    }
    if ty == 490 {
        num345 = 1.5;
    }
    if ty == 330 {
        r.alpha = 0;
        num345 = 4.0;
        if !flag31 {
            target_closest(r, ctx, true)?;
        } else {
            encourage_despawn(r, 10);
        }
        if r.direction < 0 && r.velocity_x > 0.0 {
            r.velocity_x *= 0.9;
        }
        if r.direction > 0 && r.velocity_x < 0.0 {
            r.velocity_x *= 0.9;
        }
    }
    if r.direction == -1 && r.velocity_x > -num345 {
        r.velocity_x -= 0.1;
        if r.velocity_x > num345 {
            r.velocity_x -= 0.1;
        } else if r.velocity_x > 0.0 {
            r.velocity_x += 0.05;
        }
        if r.velocity_x < -num345 {
            r.velocity_x = -num345;
        }
    } else if r.direction == 1 && r.velocity_x < num345 {
        r.velocity_x += 0.1;
        if r.velocity_x < -num345 {
            r.velocity_x += 0.1;
        } else if r.velocity_x < 0.0 {
            r.velocity_x -= 0.05;
        }
        if r.velocity_x > num345 {
            r.velocity_x = num345;
        }
    }
    num345 = if ty != 490 { 1.5 } else { 1.0 };
    if r.direction_y == -1 && r.velocity_y > -num345 {
        r.velocity_y -= 0.04;
        if r.velocity_y > num345 {
            r.velocity_y -= 0.05;
        } else if r.velocity_y > 0.0 {
            r.velocity_y += 0.03;
        }
        if r.velocity_y < -num345 {
            r.velocity_y = -num345;
        }
    } else if r.direction_y == 1 && r.velocity_y < num345 {
        r.velocity_y += 0.04;
        if r.velocity_y < -num345 {
            r.velocity_y += 0.05;
        } else if r.velocity_y < 0.0 {
            r.velocity_y -= 0.03;
        }
        if r.velocity_y > num345 {
            r.velocity_y = num345;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn floats_toward_the_player_and_hovers_over_ground() {
        let _g = grid(|_, y| y >= 30);
        let w = world(500.0, 400.0);
        let r = npc(82, 22, 300.0, 420.0, 24, 44);
        let (out, cmds) = run(22, r, &w, 1, quiet).unwrap();
        assert!(cmds.is_empty());
        assert_eq!({ out.direction }, 1);
        assert!({ out.velocity_x } > 0.0);
        assert!({ out.velocity_y } < 0.0, "ground within 3 tiles below: rise");
        assert_eq!(({ out.ai[0] }, { out.ai[1] }), (300.0, 420.0));
    }

    #[test]
    fn type_122_fires_on_its_timer() {
        let _g = grid(|_, y| y >= 60);
        let w = world(500.0, 400.0);
        let mut r = npc(122, 22, 300.0, 400.0, 30, 30);
        r.ai[3] = 32.0;
        let (out, cmds) = run(22, r, &w, 1, quiet).unwrap();
        let k = kinds(&cmds);
        assert_eq!(k[0], (NPC_CMD_PRESENTATION, P_LIGHT));
        assert_eq!({ cmds[1].kind }, NPC_CMD_SPAWN_PROJECTILE);
        assert_eq!({ cmds[1].ints }[0..2], [84, 25]);
        let (vx, vy) = ({ cmds[1].floats }[2], { cmds[1].floats }[3]);
        assert!((len(vx, vy) - 7.0).abs() < 1e-3);
        assert_eq!({ out.ai[3] }, 33.0);
    }

    #[test]
    fn type_75_and_169_keep_the_position_through_the_offset() {
        let _g = grid(|_, y| y >= 60);
        let w = world(500.0, 400.0);
        for ty in [75, 169, 268] {
            let mut r = npc(ty, 22, 300.0, 400.0, 30, 30);
            r.net_offset_x = 3.0;
            let (out, _) = run(22, r, &w, 4, quiet).unwrap();
            assert_eq!({ out.position_x }, 300.0, "type {ty}");
        }
    }
}
