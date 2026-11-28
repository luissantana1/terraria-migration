//! Style 3, pristine NPC.cs 58080..59525: the per-type walking speeds (one if/else chain), then the per-type extras
//! (lights, 415's hide scan, 258, 425, 427, 426, 185, 428).
//!
//! No locals survive a yield here beyond the extra[0] flags.

use super::util::*;
use super::*;

pub(crate) const PH_START: u16 = 2000;
const PH_GRAVITY: u16 = 2001;
const PH_EXTRAS: u16 = 2010;
const PH_LIGHT: u16 = 2011;
const PH_425_DUST: u16 = 2020;
const PH_425_SEPARATED: u16 = 2021;
const PH_425_TAIL: u16 = 2022;
const PH_425_BURST: u16 = 2023;
const PH_427_SEPARATED: u16 = 2030;
const PH_426_SEPARATED: u16 = 2040;
const PH_426_DUST: u16 = 2041;

const NEXT: u16 = super::attack::PH_START;

fn life_ratio(r: &NpcRecord) -> f32 {
    r.life as f32 / r.life_max as f32
}

/// The walk with a pre-brake (`if (velocity.Y == 0f && velocity.X < 0f) velocity.X *= pre;` before accelerating right,
/// mirrored for left).
fn walk_pre(r: &mut NpcRecord, max: f32, acc: f32, brake: f32, pre: f32) {
    if r.velocity_x < -max || r.velocity_x > max {
        if r.velocity_y == 0.0 {
            r.velocity_x *= brake;
            r.velocity_y *= brake;
        }
    } else if r.velocity_x < max && r.direction == 1 {
        if r.velocity_y == 0.0 && r.velocity_x < 0.0 {
            r.velocity_x *= pre;
        }
        r.velocity_x += acc;
        if r.velocity_x > max {
            r.velocity_x = max;
        }
    } else if r.velocity_x > -max && r.direction == -1 {
        if r.velocity_y == 0.0 && r.velocity_x > 0.0 {
            r.velocity_x *= pre;
        }
        r.velocity_x -= acc;
        if r.velocity_x < -max {
            r.velocity_x = -max;
        }
    }
}

fn group_b7(t: i32) -> bool {
    matches!(
        t,
        21 | 26 | 31 | 294 | 295 | 296 | 47 | 73 | 140 | 164 | 239 | 167 | 168 | 185 | 198 | 201 | 202 | 203 | 217 | 218 | 219 | 226 | 181 | 254 | 338 | 339 | 340 | 342
            | 385 | 389 | 462 | 463 | 466 | 464 | 469 | 470 | 480 | 482 | 425 | 429 | 586 | 631 | 635
    )
}

/// The types that skip the generic walk (they move in the ranged block).
fn generic_excluded(t: i32) -> bool {
    matches!(t, 110 | 111 | 206 | 214 | 215 | 216 | 290 | 291 | 292 | 293 | 350 | 379 | 380 | 381 | 382 | 468 | 481 | 411 | 409 | 424 | 426 | 520)
        || (449..=452).contains(&t)
        || (498..=506).contains(&t)
}

/// The speed chain (58080..59081). Returns whether it set `flag` (the 305..309 hop). `gravity` is only read by
/// 508/580/582.
fn speed_chain(r: &mut NpcRecord, ctx: &NpcContext, input: &NpcAiInput, gravity: f32) -> Result<bool, i32> {
    let t = r.npc_type;
    let mut jump = false;
    if t == 159 || t == 349 {
        if t == 159 && ((r.velocity_x > 0.0 && r.direction < 0) || (r.velocity_x < 0.0 && r.direction > 0)) {
            r.velocity_x *= 0.95;
        }
        walk_pre(r, 6.0, 0.07, 0.8, 0.99);
    } else if critter_that_can_turn_on_players(t) {
        let p = tp(ctx, r.target)?;
        if p.dead == 0 && r.velocity_y == 0.0 {
            let (cx, _) = r.center();
            let (px, _) = p.center();
            let num82 = (cx - px).abs();
            if num82 > 0.0 && num82 < 100.0 && ((r.velocity_x < 0.0 && px < cx) || (r.velocity_x > 0.0 && px > cx)) {
                r.velocity_y = -4.0;
                r.velocity_x += r.direction as f32 * 3.0;
            }
        }
        walk_pre(r, 3.5, 0.1, 0.8, 0.8);
    } else if t == 199 {
        walk_pre(r, 4.0, 0.1, 0.8, 0.8);
    } else if matches!(t, 120 | 166 | 213 | 258 | 528 | 529) {
        walk_pre(r, 3.0, 0.07, 0.8, 0.99);
    } else if matches!(t, 461 | 27 | 77 | 104 | 163 | 162 | 196 | 197 | 212 | 257 | 326 | 343 | 348 | 351 | 530 | 236) || (524..=527).contains(&t) {
        walk(r, 2.0, 0.07, 0.8);
    } else if t == 109 {
        walk(r, 2.0, 0.04, 0.8);
    } else if group_b7(t) {
        let mut num84 = 1.5f32;
        if t == 181 && input.remix_world != 0 {
            num84 = 3.75;
        } else if t == 294 {
            num84 = 2.0;
        } else if t == 295 {
            num84 = 1.75;
        } else if t == 296 {
            num84 = 1.25;
        } else if t == 201 {
            num84 = 1.1;
        } else if t == 202 {
            num84 = 0.9;
        } else if t == 203 {
            num84 = 1.2;
        } else if t == 338 {
            num84 = 1.75;
        } else if t == 339 {
            num84 = 1.25;
        } else if t == 340 {
            num84 = 2.0;
        } else if t == 385 {
            num84 = 1.8;
        } else if t == 389 {
            num84 = 2.25;
        } else if t == 462 {
            num84 = 4.0;
        } else if t == 463 {
            num84 = 0.75;
        } else if t == 466 {
            num84 = 3.75;
        } else if t == 469 {
            num84 = 3.25;
        } else if t == 480 {
            num84 = 1.5 + (1.0 - life_ratio(r)) * 2.0;
        } else if t == 425 {
            num84 = 6.0;
        } else if t == 429 {
            num84 = 4.0;
        } else if t == 631 {
            num84 = 0.9;
        } else if t == 586 {
            num84 = 1.5 + (1.0 - life_ratio(r)) * 3.5;
        }
        if matches!(t, 21 | 201 | 202 | 203 | 342 | 635) {
            num84 *= 1.0 + (1.0 - r.scale);
        }
        if r.velocity_x < -num84 || r.velocity_x > num84 {
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.8;
                r.velocity_y *= 0.8;
            }
        } else if r.velocity_x < num84 && r.direction == 1 {
            if t == 466 && r.velocity_x < -2.0 {
                r.velocity_x *= 0.9;
            }
            if t == 586 && r.velocity_y == 0.0 && r.velocity_x < -1.0 {
                r.velocity_x *= 0.9;
            }
            r.velocity_x += 0.07;
            if r.velocity_x > num84 {
                r.velocity_x = num84;
            }
        } else if r.velocity_x > -num84 && r.direction == -1 {
            if t == 466 && r.velocity_x > 2.0 {
                r.velocity_x *= 0.9;
            }
            if t == 586 && r.velocity_y == 0.0 && r.velocity_x > 1.0 {
                r.velocity_x *= 0.9;
            }
            r.velocity_x -= 0.07;
            if r.velocity_x < -num84 {
                r.velocity_x = -num84;
            }
        }
        if r.velocity_y == 0.0 && t == 462 && ((r.direction > 0 && r.velocity_x < 0.0) || (r.direction < 0 && r.velocity_x > 0.0)) {
            r.velocity_x *= 0.9;
        }
    } else if (269..=280).contains(&t) {
        let mut num85: f32 = match t {
            269 => 2.0,
            270 => 1.0,
            271 => 1.5,
            272 => 3.0,
            273 => 1.25,
            274 => 3.0,
            275 => 3.25,
            276 => 2.0,
            277 => 2.75,
            278 => 1.8,
            279 => 1.3,
            _ => 2.5,
        };
        num85 *= 1.0 + (1.0 - r.scale);
        walk(r, num85, 0.07, 0.8);
    } else if (305..=314).contains(&t) {
        let num86: f32 = match t {
            305 | 310 => 2.0,
            306 | 311 => 1.25,
            307 | 312 => 2.25,
            308 | 313 => 1.5,
            _ => 1.0,
        };
        if t < 310 {
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.85;
                if (r.velocity_x as f64) > -0.3 && (r.velocity_x as f64) < 0.3 {
                    jump = true;
                    r.velocity_y = -7.0;
                    r.velocity_x = num86 * r.direction as f32;
                }
            } else if r.sprite_direction == r.direction {
                r.velocity_x = (r.velocity_x * 10.0 + num86 * r.direction as f32) / 11.0;
            }
        } else {
            walk(r, num86, 0.07, 0.8);
        }
    } else if t == 67 || t == 220 || t == 428 {
        walk(r, 0.5, 0.03, 0.7);
    } else if matches!(t, 78 | 79 | 80 | 630) {
        let mut num87 = 1.0f32;
        let mut num88 = 0.05f32;
        if r.life < r.life_max / 2 {
            num87 = 2.0;
            num88 = 0.1;
        }
        if t == 79 || t == 630 {
            num87 *= 1.5;
        }
        walk(r, num87, num88, 0.7);
    } else if t == 287 {
        walk(r, 5.0, 0.2, 0.7);
    } else if t == 243 {
        let mut num91 = 1.0f32;
        let mut num92 = 0.07f32;
        num91 += (1.0 - life_ratio(r)) * 1.5;
        num92 += (1.0 - life_ratio(r)) * 0.15;
        walk(r, num91, num92, 0.7);
    } else if t == 251 {
        let mut num93 = 1.0f32;
        let mut num94 = 0.08f32;
        num93 += (1.0 - life_ratio(r)) * 2.0;
        num94 += (1.0 - life_ratio(r)) * 0.2;
        walk(r, num93, num94, 0.7);
    } else if t == 386 {
        if r.ai[2] > 0.0 {
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.8;
            }
        } else {
            walk(r, 1.5, 0.15, 0.7);
        }
    } else if t == 460 {
        let mut num97 = 3.0f32;
        let mut num98 = 0.1f32;
        let ax = r.velocity_x.abs();
        if ax > 2.0 {
            num98 *= 0.8;
        }
        if (ax as f64) > 2.5 {
            num98 *= 0.8;
        }
        if ax > 3.0 {
            num98 *= 0.8;
        }
        if (ax as f64) > 3.5 {
            num98 *= 0.8;
        }
        if ax > 4.0 {
            num98 *= 0.8;
        }
        if (ax as f64) > 4.5 {
            num98 *= 0.8;
        }
        if ax > 5.0 {
            num98 *= 0.8;
        }
        if (ax as f64) > 5.5 {
            num98 *= 0.8;
        }
        num97 += (1.0 - life_ratio(r)) * 3.0;
        if r.velocity_x < -num97 || r.velocity_x > num97 {
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.7;
                r.velocity_y *= 0.7;
            }
        } else if r.velocity_x < num97 && r.direction == 1 {
            if r.velocity_x < 0.0 {
                r.velocity_x *= 0.93;
            }
            r.velocity_x += num98;
            if r.velocity_x > num97 {
                r.velocity_x = num97;
            }
        } else if r.velocity_x > -num97 && r.direction == -1 {
            if r.velocity_x > 0.0 {
                r.velocity_x *= 0.93;
            }
            r.velocity_x -= num98;
            if r.velocity_x < -num97 {
                r.velocity_x = -num97;
            }
        }
    } else if t == 508 || t == 580 || t == 582 {
        let mut num99 = 2.5f32;
        let mut num100 = 10.0f32;
        let num101 = r.velocity_x.abs();
        if t == 582 {
            num99 = 2.25;
            num100 = 7.0;
            if num101 > 2.5 {
                num99 = 3.0;
                num100 += 75.0;
            } else if num101 > 2.0 {
                num99 = 2.75;
                num100 += 55.0;
            }
        } else if num101 > 2.75 {
            num99 = 3.5;
            num100 += 80.0;
        } else if (num101 as f64) > 2.25 {
            num99 = 3.0;
            num100 += 60.0;
        }
        if (r.velocity_y.abs() as f64) < 0.5 {
            if r.velocity_x > 0.0 && r.direction < 0 {
                r.velocity_x *= 0.95;
                r.velocity_y *= 0.95;
            }
            if r.velocity_x < 0.0 && r.direction > 0 {
                r.velocity_x *= 0.95;
                r.velocity_y *= 0.95;
            }
        }
        if r.velocity_y.abs() > gravity {
            let num102 = if t == 582 { 2.0 } else { 3.0 };
            num100 *= num102;
        }
        if r.velocity_x <= 0.0 && r.direction < 0 {
            r.velocity_x = (r.velocity_x * num100 - num99) / (num100 + 1.0);
        } else if r.velocity_x >= 0.0 && r.direction > 0 {
            r.velocity_x = (r.velocity_x * num100 + num99) / (num100 + 1.0);
        } else {
            let p = tp(ctx, r.target)?;
            let (cx, _) = r.center();
            if (cx - p.center().0).abs() > 20.0 && r.velocity_y.abs() <= gravity {
                r.velocity_x *= 0.99;
                r.velocity_x += r.direction as f32 * 0.025;
            }
        }
    } else if matches!(t, 391 | 427 | 415 | 419 | 518 | 532) {
        let (num103, num104, num105) = match t {
            427 => (6.0, 0.2, 0.8),
            415 => (4.0, 0.1, 0.95),
            419 => (6.0, 0.15, 0.85),
            518 => (5.0, 0.1, 0.95),
            532 => (5.0, 0.15, 0.98),
            _ => (5.0f32, 0.25f32, 0.7f32),
        };
        walk(r, num103, num104, num105);
    } else if (430..=436).contains(&t) || t == 494 || t == 495 || t == 591 {
        if r.ai[2] == 0.0 {
            r.damage = r.def_damage;
            let mut num106 = 1.0f32;
            num106 *= 1.0 + (1.0 - r.scale);
            walk(r, num106, 0.07, 0.8);
            let p = tp(ctx, r.target)?;
            if r.velocity_y == 0.0 && (!is_it_day(input) || r.position_y as f64 > input.world_surface * 16.0) && p.dead == 0 {
                let (cx, cy) = r.center();
                let (px, py) = p.center();
                let num107 = if (494..=495).contains(&t) { 42 } else { 50 };
                if len(cx - px, cy - py) < num107 as f32 && can_hit_centers(r, &p, 1)? {
                    r.velocity_x *= 0.7;
                    r.ai[2] = 1.0;
                }
            }
        } else {
            r.damage = (r.def_damage as f64 * 1.5) as i32;
            r.ai[3] = 1.0;
            r.velocity_x *= 0.9;
            if (r.velocity_x.abs() as f64) < 0.1 {
                r.velocity_x = 0.0;
            }
            r.ai[2] += 1.0;
            if r.ai[2] >= 20.0 || r.velocity_y != 0.0 || (is_it_day(input) && (r.position_y as f64) < input.world_surface * 16.0) {
                r.ai[2] = 0.0;
            }
        }
    } else if !generic_excluded(t) {
        let mut num108 = 1.0f32;
        match t {
            624 => num108 = 2.5,
            186 => num108 = 1.1,
            187 => num108 = 0.9,
            188 => num108 = 1.2,
            189 => num108 = 0.8,
            132 => num108 = 0.95,
            200 => num108 = 0.87,
            223 => num108 = 1.05,
            632 => num108 = 0.8,
            691 => num108 = 0.85,
            _ => {}
        }
        if t == 489 {
            let p = tp(ctx, r.target)?;
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            let mut num109 = len(px - cx, py - cy);
            num109 *= 0.0025;
            if (num109 as f64) > 1.5 {
                num109 = 1.5;
            }
            num108 = if input.expert_mode == 0 { 2.5 - num109 } else { 3.0 - num109 };
            num108 *= 0.8;
        }
        if matches!(t, 489 | 3 | 132 | 186 | 187 | 188 | 189 | 200 | 223 | 331 | 332) {
            num108 *= 1.0 + (1.0 - r.scale);
        }
        walk(r, num108, 0.07, 0.8);
    }
    Ok(jump)
}

/// `velocity += step` for every other active same-type NPC overlapping (|dx| + |dy| < width): asked of the host, which
/// has the positions of this tick (S_SEPARATE).
fn separate(step_size: f32) -> NpcCommand {
    svc_f(S_SEPARATE, step_size, 0.0)
}

pub(crate) fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        PH_START => {
            let t = state.record.npc_type;
            if t == 508 || t == 580 || t == 582 {
                return Ok(Flow::Yield(PH_GRAVITY, svc(S_GRAVITY, 0, 0)));
            }
            let jump = speed_chain(&mut state.record, ctx, &input, f32::NAN)?;
            if jump {
                set_flag(state, F_JUMP, true);
            }
            Ok(Flow::Go(PH_EXTRAS))
        }
        PH_GRAVITY => {
            let g = take(host)?.float_value;
            let jump = speed_chain(&mut state.record, ctx, &input, g)?;
            if jump {
                set_flag(state, F_JUMP, true);
            }
            Ok(Flow::Go(PH_EXTRAS))
        }
        PH_EXTRAS => {
            let t = state.record.npc_type;
            if (277..=280).contains(&t) || matches!(t, 520 | 525 | 526 | 527) {
                return Ok(Flow::Yield(PH_LIGHT, pres(P_LIGHT, t)));
            }
            match t {
                415 => {
                    let who = state.record.who_am_i as f32;
                    let hide = ctx.npcs.iter().any(|n| n.active != 0 && n.npc_type == 416 && n.ai[0] == who);
                    state.record.hide = hide as u8;
                    Ok(Flow::Go(NEXT))
                }
                258 => {
                    if state.record.velocity_y != 0.0 {
                        target_closest(&mut state.record, ctx, true)?;
                        let r = &mut state.record;
                        r.sprite_direction = r.direction;
                        let p = tp(ctx, r.target)?;
                        let (px, _) = p.center();
                        if px < r.position_x && r.velocity_x > 0.0 {
                            r.velocity_x *= 0.95;
                        } else if px > r.position_x + r.width as f32 && r.velocity_x < 0.0 {
                            r.velocity_x *= 0.95;
                        }
                        if px < r.position_x && r.velocity_x > -5.0 {
                            r.velocity_x -= 0.1;
                        } else if px > r.position_x + r.width as f32 && r.velocity_x < 5.0 {
                            r.velocity_x += 0.1;
                        }
                    } else {
                        let r = &state.record;
                        let p = tp(ctx, r.target)?;
                        if p.center().1 + 50.0 < r.position_y && can_hit_player(r, &p)? {
                            set_flag(state, F_JUMP, true);
                            state.record.velocity_y = -7.0;
                        }
                    }
                    Ok(Flow::Go(NEXT))
                }
                425 => vortexian(state, ctx),
                427 => {
                    {
                        let r = &mut state.record;
                        if r.velocity_y == 0.0 {
                            r.ai[2] = 0.0;
                            r.rotation = 0.0;
                        } else {
                            r.rotation = r.velocity_x * 0.1;
                        }
                    }
                    if state.record.velocity_y != 0.0 && state.record.ai[2] == 1.0 {
                        target_closest(&mut state.record, ctx, true)?;
                        let r = &mut state.record;
                        r.sprite_direction = -r.direction;
                        let p = tp(ctx, r.target)?;
                        if can_hit_centers(r, &p, 0)? {
                            let (cx, cy) = r.center();
                            let (px, py) = p.center();
                            let num125 = px - cx;
                            let num126 = py - cy;
                            if num125 < 0.0 && r.velocity_x > 0.0 {
                                r.velocity_x *= 0.98;
                            } else if num125 > 0.0 && r.velocity_x < 0.0 {
                                r.velocity_x *= 0.98;
                            }
                            if num125 < -20.0 && r.velocity_x > -6.0 {
                                r.velocity_x -= 0.015;
                            } else if num125 > 20.0 && r.velocity_x < 6.0 {
                                r.velocity_x += 0.015;
                            }
                            if r.velocity_x > 6.0 {
                                r.velocity_x = 6.0;
                            }
                            if r.velocity_x < -6.0 {
                                r.velocity_x = -6.0;
                            }
                            if num126 < -20.0 && r.velocity_y > 0.0 {
                                r.velocity_y *= 0.98;
                            } else if num126 > 20.0 && r.velocity_y < 0.0 {
                                r.velocity_y *= 0.98;
                            }
                            if num126 < -20.0 && r.velocity_y > -6.0 {
                                r.velocity_y -= 0.15;
                            } else if num126 > 20.0 && r.velocity_y < 6.0 {
                                r.velocity_y += 0.15;
                            }
                        }
                        return Ok(Flow::Yield(PH_427_SEPARATED, separate(0.05)));
                    }
                    let r = &state.record;
                    let p = tp(ctx, r.target)?;
                    if p.center().1 + 100.0 < r.position_y && can_hit_player(r, &p)? {
                        set_flag(state, F_JUMP, true);
                        let r = &mut state.record;
                        r.velocity_y = -5.0;
                        r.ai[2] = 1.0;
                    }
                    Ok(Flow::Go(NEXT))
                }
                426 => {
                    let num128 = 6.0f32;
                    let num129 = 0.2f32;
                    let num130 = 6.0f32;
                    {
                        let r = &mut state.record;
                        if r.ai[1] > 0.0 && r.velocity_y > 0.0 {
                            r.velocity_y *= 0.85;
                            if r.velocity_y == 0.0 {
                                r.velocity_y = -0.4;
                            }
                        }
                    }
                    if state.record.velocity_y != 0.0 {
                        target_closest(&mut state.record, ctx, true)?;
                        let r = &mut state.record;
                        r.sprite_direction = r.direction;
                        let p = tp(ctx, r.target)?;
                        if can_hit_centers(r, &p, 0)? {
                            let (cx, _) = r.center();
                            let num131 = p.center().0 - (r.direction * 300) as f32 - cx;
                            if num131 < 40.0 && r.velocity_x > 0.0 {
                                r.velocity_x *= 0.98;
                            } else if num131 > 40.0 && r.velocity_x < 0.0 {
                                r.velocity_x *= 0.98;
                            }
                            if num131 < 40.0 && r.velocity_x > -num128 {
                                r.velocity_x -= num129;
                            } else if num131 > 40.0 && r.velocity_x < num128 {
                                r.velocity_x += num129;
                            }
                            if r.velocity_x > num128 {
                                r.velocity_x = num128;
                            }
                            if r.velocity_x < -num128 {
                                r.velocity_x = -num128;
                            }
                        }
                    } else {
                        let r = &state.record;
                        let p = tp(ctx, r.target)?;
                        if p.center().1 + 100.0 < r.position_y && can_hit_player(r, &p)? {
                            set_flag(state, F_JUMP, true);
                            state.record.velocity_y = -num130;
                        }
                    }
                    Ok(Flow::Yield(PH_426_SEPARATED, separate(0.1)))
                }
                185 => {
                    let r = &mut state.record;
                    if r.velocity_y == 0.0 {
                        r.rotation = 0.0;
                        r.local_ai[0] = 0.0;
                    } else if r.local_ai[0] == 1.0 {
                        r.rotation += r.velocity_x * 0.05;
                    }
                    Ok(Flow::Go(NEXT))
                }
                428 => {
                    let r = &mut state.record;
                    if r.velocity_y == 0.0 {
                        r.rotation = 0.0;
                    } else {
                        r.rotation += r.velocity_x * 0.08;
                    }
                    Ok(Flow::Go(NEXT))
                }
                _ => Ok(Flow::Go(NEXT)),
            }
        }
        PH_LIGHT | PH_427_SEPARATED | PH_426_DUST | PH_425_BURST => {
            take(host)?;
            Ok(Flow::Go(NEXT))
        }
        PH_426_SEPARATED => {
            take(host)?;
            Ok(Flow::Yield(PH_426_DUST, pres(P_426_DUST, 0)))
        }
        PH_425_DUST => {
            take(host)?;
            Ok(Flow::Yield(PH_425_SEPARATED, separate(0.15)))
        }
        PH_425_SEPARATED => {
            take(host)?;
            Ok(Flow::Go(PH_425_TAIL))
        }
        PH_425_TAIL => vortexian_tail(state, ctx),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// Type 425 (vortexian): the jetpack chase.
fn vortexian(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    {
        let r = &mut state.record;
        if r.local_ai[3] == 0.0 {
            r.local_ai[3] = 1.0;
            r.ai[3] = -120.0;
        }
        if r.velocity_y == 0.0 || r.confused != 0 {
            r.ai[2] = 0.0;
        }
    }
    if state.record.velocity_y != 0.0 && state.record.ai[2] == 1.0 {
        target_closest(&mut state.record, ctx, true)?;
        let r = &mut state.record;
        r.sprite_direction = -r.direction;
        let p = tp(ctx, r.target)?;
        if can_hit_centers(r, &p, 0)? {
            let num111 = 0.3f32;
            let num112 = 8.0f32;
            let num113 = 0.3f32;
            let num114 = 7.0f32;
            let mut num115 = r.direction;
            if r.confused != 0 {
                num115 *= -1;
            }
            let (cx, _) = r.center();
            let num116 = p.center().0 - (num115 * 300) as f32 - cx;
            let num117 = p_bottom(&p).1 - bottom(r).1;
            if num116 < 0.0 && r.velocity_x > 0.0 {
                r.velocity_x *= 0.9;
            } else if num116 > 0.0 && r.velocity_x < 0.0 {
                r.velocity_x *= 0.9;
            }
            if num116 < 0.0 && r.velocity_x > -num114 {
                r.velocity_x -= num113;
            } else if num116 > 0.0 && r.velocity_x < num114 {
                r.velocity_x += num113;
            }
            if r.velocity_x > num114 {
                r.velocity_x = num114;
            }
            if r.velocity_x < -num114 {
                r.velocity_x = -num114;
            }
            if num117 < -20.0 && r.velocity_y > 0.0 {
                r.velocity_y *= 0.8;
            } else if num117 > 20.0 && r.velocity_y < 0.0 {
                r.velocity_y *= 0.8;
            }
            if num117 < -20.0 && r.velocity_y > -num112 {
                r.velocity_y -= num111;
            } else if num117 > 20.0 && r.velocity_y < num112 {
                r.velocity_y += num111;
            }
        }
        // The Next(3)-gated jet dust draws on the host, then the overlap push.
        return Ok(Flow::Yield(PH_425_DUST, pres(P_425_DUST, 0)));
    }
    let r = &state.record;
    if r.confused == 0 {
        let p = tp(ctx, r.target)?;
        if p.center().1 + 100.0 < r.position_y && can_hit_player(r, &p)? {
            set_flag(state, F_JUMP, true);
            let r = &mut state.record;
            r.velocity_y = -5.0;
            r.ai[2] = 1.0;
        }
    }
    Ok(Flow::Go(PH_425_TAIL))
}

/// Type 425 after the movement: the aim counter and the volley.
fn vortexian_tail(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    let input = state.input;
    let r = &mut state.record;
    if r.ai[3] < 0.0 {
        r.ai[3] += 1.0;
    }
    if r.confused != 0 {
        r.ai[3] = 0.0;
    }
    let num119 = 30.0f32;
    let num120 = 10.0f32;
    let num121 = 180.0f32;
    if r.ai[3] >= 0.0 && r.ai[3] <= num119 {
        let p = tp(ctx, r.target)?;
        let (cx, cy) = r.center();
        let (px, py) = p.center();
        let (vx, vy) = xna_normalize(px - cx, py - cy);
        let flag12 = vy.abs() <= vx.abs();
        let flag13 = (len(cx - px, cy - py) < 800.0 && flag12) && can_hit_line(&input, cx, cy, 0, 0, px, py, 0, 0)?;
        let v = r.ai[3] + if flag13 { 1.0 } else { -1.0 };
        let v = if v > num119 { num119 } else { v };
        r.ai[3] = if v < 0.0 { 0.0 } else { v };
    }
    if r.ai[3] >= num119 + 1.0 {
        r.ai[3] += 1.0;
        if r.ai[3] >= num119 + num120 {
            r.ai[3] = num119 - num121;
            r.net_update = 1;
        }
    }
    if input.net_mode != 1 && r.ai[3] == num119 {
        r.ai[3] += 1.0;
        r.net_update = 1;
        return Ok(Flow::Yield(PH_425_BURST, svc(S_425_BURST, 0, 0)));
    }
    Ok(Flow::Go(NEXT))
}
