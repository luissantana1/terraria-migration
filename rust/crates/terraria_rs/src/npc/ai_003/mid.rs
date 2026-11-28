//! Style 3, pristine NPC.cs 57692..58079: flag5/flag6, the 198/348 transforms, the 120 teleport flash, flag8 and the
//! stuck counter, 463/460/469/462/624, the despawn encouragement, the idle sounds and TargetClosest.
//!
//! Locals over yields: extra[0] flags only.

use super::util::*;
use super::*;

pub(crate) const PH_START: u16 = 1000;
const PH_T198: u16 = 1001;
const PH_348: u16 = 1002;
const PH_T348: u16 = 1003;
const PH_120: u16 = 1004;
const PH_120_FX: u16 = 1005;
const PH_FLAGS: u16 = 1010;
const PH_463: u16 = 1020;
const PH_463_BURST: u16 = 1021;
const PH_460: u16 = 1030;
const PH_460_KB: u16 = 1031;
const PH_469: u16 = 1040;
const PH_469_KB: u16 = 1041;
const PH_462: u16 = 1050;
const PH_624: u16 = 1060;
const PH_624_WIND: u16 = 1061;
const PH_DESPAWN: u16 = 1070;
const PH_NOT_DISCOURAGED: u16 = 1071;
const PH_IDLE: u16 = 1072;
const PH_SOUND: u16 = 1100; // + index 0..=7 (7 = past the last sound)
const PH_SOUND_RESUME: u16 = 1120; // + index of the sound that played
const PH_TARGET: u16 = 1130;

const NEXT: u16 = super::walk::PH_START;
const SOUNDS: u16 = 7;

/// The `flag8 = false` type list (door-breakers excluded from the door logic and the ai[1]/ai[2] resets).
fn no_door_logic(t: i32) -> bool {
    matches!(
        t,
        343 | 47 | 67 | 109 | 110 | 111 | 120 | 163 | 164 | 239 | 168 | 199 | 206 | 214 | 215 | 216 | 217 | 218 | 219 | 220 | 226 | 243 | 251 | 257 | 258 | 290 | 291
            | 292 | 293 | 305 | 306 | 307 | 308 | 309 | 348 | 349 | 350 | 351 | 379 | 591 | 380 | 381 | 382 | 383 | 386 | 391 | 466 | 464 | 166 | 469 | 468
            | 471 | 470 | 480 | 481 | 482 | 411 | 424 | 409 | 425 | 427 | 426 | 428 | 580 | 508 | 415 | 419 | 520 | 528 | 529 | 530 | 532 | 582 | 624 | 631
    ) || (430..=436).contains(&t)
        || (449..=452).contains(&t)
        || (494..=506).contains(&t)
        || (524..=527).contains(&t)
}

/// The `flag10` switch: ranged types that stop the stuck counter while aiming (`ai[2] > 0`).
fn ranged_pause(t: i32) -> bool {
    matches!(t, 110 | 111 | 206 | 214 | 215 | 216 | 291 | 292 | 293 | 350 | 379 | 380 | 381 | 382 | 409 | 411 | 424 | 426 | 466 | 498 | 499 | 500 | 501 | 502 | 503 | 504 | 505 | 506 | 520)
}

/// `DespawnEncouragement_AIStyle3_Fighters_CanBeBusyWithAction`.
fn can_be_busy_with_action(t: i32) -> bool {
    matches!(t, 110 | 111 | 206 | 216 | 214 | 215 | 291 | 292 | 293 | 350 | 381 | 382 | 383 | 385 | 386 | 389 | 391 | 469 | 166 | 466 | 471 | 411 | 409 | 424 | 425 | 426 | 415 | 419 | 520)
}

/// The idle sound `i`: (condition, odds, legacy type, style).
fn idle_sound(t: i32, i: u16) -> Option<(i32, i32, i32)> {
    match i {
        0 => {
            let list = matches!(
                t,
                3 | 691 | 591 | 590 | 331 | 332 | 21 | 31 | 294 | 295 | 296 | 77 | 110 | 132 | 167 | 161 | 162 | 186 | 187 | 188 | 189 | 197 | 200 | 201 | 202 | 203 | 223
                    | 291 | 292 | 293 | 320 | 321 | 319 | 481 | 632 | 635
            ) || (449..=452).contains(&t);
            list.then_some((1000, 14, 1))
        }
        1 => (t == 489 || t == 586).then_some((800, 14, t)),
        2 => matches!(t, 78 | 79 | 80 | 630).then_some((500, 26, 1)),
        3 => (t == 159).then_some((500, 29, 7)),
        4 => (t == 162).then_some((500, 29, 6)),
        5 => (t == 181).then_some((500, 29, 8)),
        6 => (269..=280).contains(&t).then_some((1000, 14, 1)),
        _ => None,
    }
}

pub(crate) fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        PH_START => {
            let r = &state.record;
            let flag6 = r.velocity_x == 0.0 && r.just_hit == 0;
            set_flag(state, F5, false);
            set_flag(state, F6, flag6);
            let r = &state.record;
            if input.net_mode != 1 && r.npc_type == 198 && (r.life as f64) <= r.life_max as f64 * 0.55 {
                return Ok(Flow::Yield(PH_T198, svc(S_TRANSFORM, 199, 1)));
            }
            Ok(Flow::Go(PH_348))
        }
        PH_T198 | PH_T348 | PH_120_FX | PH_463_BURST => {
            take(host)?;
            Ok(Flow::Go(match state.phase {
                PH_T198 => PH_348,
                PH_T348 => PH_120,
                PH_120_FX => PH_FLAGS,
                _ => PH_460,
            }))
        }
        PH_348 => {
            let r = &state.record;
            if input.net_mode != 1 && r.npc_type == 348 && (r.life as f64) <= r.life_max as f64 * 0.55 {
                return Ok(Flow::Yield(PH_T348, svc(S_TRANSFORM, 349, 1)));
            }
            Ok(Flow::Go(PH_120))
        }
        PH_120 => {
            let r = &mut state.record;
            if r.npc_type == 120 && r.ai[3] == -120.0 {
                r.velocity_x *= 0.0;
                r.velocity_y *= 0.0;
                r.ai[3] = 0.0;
                return Ok(Flow::Yield(PH_120_FX, pres(P_120_TELE, 0)));
            }
            Ok(Flow::Go(PH_FLAGS))
        }
        PH_FLAGS => {
            let t = state.record.npc_type;
            let flag8 = !critter_that_can_turn_on_players(t) && !no_door_logic(t);
            set_flag(state, F8, flag8);
            let flag9 = t == 425 || t == 471;
            let flag10 = !(ranged_pause(t) && state.record.ai[2] > 0.0);
            if !flag9 && flag10 {
                let n58 = num58(&state.record) as f32;
                let r = &mut state.record;
                let flag7 = r.velocity_y == 0.0 && ((r.velocity_x > 0.0 && r.direction < 0) || (r.velocity_x < 0.0 && r.direction > 0));
                if r.position_x == r.old_position_x || r.ai[3] >= n58 || flag7 {
                    r.ai[3] += 1.0;
                } else if (r.velocity_x.abs() as f64) > 0.9 && r.ai[3] > 0.0 {
                    r.ai[3] -= 1.0;
                }
                if r.ai[3] > n58 * 10.0 {
                    r.ai[3] = 0.0;
                }
                if r.just_hit != 0 {
                    r.ai[3] = 0.0;
                }
                if r.ai[3] == n58 {
                    r.net_update = 1;
                }
                let p = tp(ctx, r.target)?;
                if hitbox_intersects(r, &p) {
                    r.ai[3] = 0.0;
                }
            }
            Ok(Flow::Go(PH_463))
        }
        PH_463 => {
            if state.record.npc_type == 463 && input.net_mode != 1 {
                let r = &mut state.record;
                if r.local_ai[3] > 0.0 {
                    r.local_ai[3] -= 1.0;
                }
                if r.just_hit != 0 && r.local_ai[3] <= 0.0 && nmax(rng, 3)? == 0 {
                    return Ok(Flow::Yield(PH_463_BURST, svc(S_463_BURST, 0, 0)));
                }
            }
            Ok(Flow::Go(PH_460))
        }
        PH_460 => {
            if state.record.npc_type == 460 {
                return Ok(Flow::Yield(PH_460_KB, svc(S_460_KB, 0, 0)));
            }
            Ok(Flow::Go(PH_469))
        }
        PH_460_KB => {
            take(host)?;
            Ok(Flow::Go(PH_469))
        }
        PH_469 => {
            if state.record.npc_type == 469 {
                return Ok(Flow::Yield(PH_469_KB, svc_f(S_KB, 0.45, 0.0)));
            }
            Ok(Flow::Go(PH_462))
        }
        PH_469_KB => {
            take(host)?;
            if state.record.ai[2] == 1.0 {
                state.record.knock_back_resist = 0.0;
            }
            let (cx, cy) = state.record.center();
            let num77 = cx as i32 / 16;
            let num78 = cy as i32 / 16;
            let mut flag11 = false;
            'scan: for x in num77 - 1..=num77 + 1 {
                for y in num78 - 1..=num78 + 1 {
                    let c = cell(x, y)?;
                    if c.present && c.wall > 0 {
                        flag11 = true;
                        break 'scan;
                    }
                }
            }
            let p = tp(ctx, state.record.target)?;
            if state.record.ai[2] == 0.0 && flag11 {
                if state.record.velocity_y == 0.0 {
                    set_flag(state, F_JUMP, true);
                    let r = &mut state.record;
                    r.velocity_y = -4.6;
                    r.velocity_x *= 1.3;
                } else if state.record.velocity_y > 0.0 && p.dead == 0 {
                    state.record.ai[2] = 1.0;
                }
            }
            let r = &mut state.record;
            if flag11 && r.ai[2] == 1.0 && p.dead == 0 && can_hit_centers(r, &p, 1)? {
                let (cx, cy) = r.center();
                let (px, py) = p.center();
                let (vx, vy) = (px - cx, py - cy);
                let num81 = len(vx, vy);
                let (nx, ny) = xna_normalize(vx, vy);
                let k = 4.5 + num81 / 300.0;
                let (bx, by) = blend(r.velocity_x, r.velocity_y, 29.0, nx * k, ny * k, 30.0);
                r.velocity_x = bx;
                r.velocity_y = by;
                r.no_gravity = 1;
                r.ai[2] = 1.0;
                return Ok(Flow::Done);
            }
            r.no_gravity = 0;
            r.ai[2] = 0.0;
            Ok(Flow::Go(PH_462))
        }
        PH_462 => {
            let r = &state.record;
            if r.npc_type == 462 && r.velocity_y == 0.0 {
                let p = tp(ctx, r.target)?;
                let (cx, cy) = r.center();
                let (px, py) = p.center();
                let vx = r.velocity_x;
                if len(px - cx, py - cy) < 150.0 && vx.abs() > 3.0 && ((vx < 0.0 && cx > px) || (vx > 0.0 && cx < px)) {
                    set_flag(state, F_JUMP, true);
                    let r = &mut state.record;
                    r.velocity_x *= 1.75;
                    r.velocity_y -= 4.5;
                    if cy - py > 20.0 {
                        r.velocity_y -= 0.5;
                    }
                    if cy - py > 40.0 {
                        r.velocity_y -= 1.0;
                    }
                    if cy - py > 80.0 {
                        r.velocity_y -= 1.5;
                    }
                    if cy - py > 100.0 {
                        r.velocity_y -= 1.5;
                    }
                    if r.velocity_x.abs() > 7.0 {
                        r.velocity_x = if r.velocity_x < 0.0 { -7.0 } else { 7.0 };
                    }
                }
            }
            Ok(Flow::Go(PH_624))
        }
        PH_624 => {
            let r = &state.record;
            if r.npc_type == 624 && r.target < 255 {
                let p = tp(ctx, r.target)?;
                if input.remix_world == 0 && !can_hit_points(r.position_x, r.position_y, r.width, r.height, p.position_x, p.position_y, p.width, p.height)? {
                    let n58 = num58(r) as f32;
                    let r = &mut state.record;
                    r.ai[3] = n58;
                    r.direction_y = -1;
                    let (cx, cy) = r.center();
                    let (px, py) = p.center();
                    // The length test is pure: it is evaluated first so the wind question is only asked when it matters.
                    if len(cx - px, cy - py) > 500.0 {
                        match super::pre::gnome_should_turn_to_stone(r, &input) {
                            Some(false) => return Ok(gnome_hold(state)),
                            Some(true) => {}
                            None => return Ok(Flow::Yield(PH_624_WIND, svc(S_WIND, 0, 0))),
                        }
                    }
                } else {
                    let (_, cy) = r.center();
                    if p.center().1 > cy - 128.0 {
                        state.record.ai[3] = 0.0;
                    }
                }
            }
            Ok(Flow::Go(PH_DESPAWN))
        }
        PH_624_WIND => {
            if take(host)?.bool_value == 0 {
                return Ok(gnome_hold(state));
            }
            Ok(Flow::Go(PH_DESPAWN))
        }
        PH_DESPAWN => {
            let r = &state.record;
            if r.ai[3] < num58(r) as f32 {
                // The pristine condition is a conjunction; when one of its native terms fails it returns true.
                let quick = input.eclipse != 0 || !is_it_day(&input) || r.spawned_from_statue != 0 || r.position_y as f64 > input.world_surface * 16.0;
                if quick {
                    return Ok(Flow::Go(PH_SOUND));
                }
                return Ok(Flow::Yield(PH_NOT_DISCOURAGED, svc(S_NOT_DISCOURAGED, 0, 0)));
            }
            Ok(Flow::Go(PH_IDLE))
        }
        PH_NOT_DISCOURAGED => {
            if take(host)?.bool_value != 0 {
                return Ok(Flow::Go(PH_SOUND));
            }
            Ok(Flow::Go(PH_IDLE))
        }
        PH_IDLE => {
            let r = &mut state.record;
            if !(r.ai[2] > 0.0) || !can_be_busy_with_action(r.npc_type) {
                if is_it_day(&input) && ((r.position_y / 16.0) as f64) < input.world_surface && r.npc_type != 624 && r.npc_type != 631 {
                    encourage_despawn(r, 10);
                }
                if r.velocity_x == 0.0 {
                    if r.velocity_y == 0.0 {
                        r.ai[0] += 1.0;
                        if r.ai[0] >= 2.0 {
                            r.direction *= -1;
                            r.sprite_direction = r.direction;
                            r.ai[0] = 0.0;
                        }
                    }
                } else {
                    r.ai[0] = 0.0;
                }
                if r.direction == 0 {
                    r.direction = 1;
                }
            }
            Ok(Flow::Go(NEXT))
        }
        p if (PH_SOUND..=PH_SOUND + SOUNDS).contains(&p) => {
            let mut i = p - PH_SOUND;
            if state.record.shimmer_transparency < 1.0 {
                while i < SOUNDS {
                    let r = &state.record;
                    if let Some((odds, ty, style)) = idle_sound(r.npc_type, i) {
                        if nmax(rng, odds)? == 0 {
                            return Ok(Flow::Yield(PH_SOUND_RESUME + i, sound(ty, r.position_x as i32, r.position_y as i32, style)));
                        }
                    }
                    i += 1;
                }
            }
            Ok(Flow::Go(PH_TARGET))
        }
        p if (PH_SOUND_RESUME..PH_SOUND_RESUME + SOUNDS).contains(&p) => {
            take(host)?;
            Ok(Flow::Go(PH_SOUND + (p - PH_SOUND_RESUME) + 1))
        }
        PH_TARGET => {
            target_closest(&mut state.record, ctx, true)?;
            let r = &mut state.record;
            let p = tp(ctx, r.target)?;
            if r.direction_y > 0 && p.center().1 <= bottom(r).1 {
                r.direction_y = -1;
            }
            Ok(Flow::Go(NEXT))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// Type 624 out of sight, not turning to stone and far away: slow down and return.
fn gnome_hold(state: &mut NpcAiState) -> Flow {
    let r = &mut state.record;
    r.velocity_x *= 0.95;
    zero_small_vx(r, 0.1);
    Flow::Done
}
