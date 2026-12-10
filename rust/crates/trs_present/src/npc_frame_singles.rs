//! Draw-time `FindFrame` of the fighter-family singles (plan 69, 7c part 5): the `case` blocks of pristine `NPC.cs`
//! `FindFrame` for types that each have their own short block (mostly aiStyle 3, plus the aiStyle 7 types sharing the
//! `case 46:` block and the 387/388 neighbours of the 379-391 block). Each block is ported literally, in index units
//! (`num` is 1: `frame` is `frame.Y / frame.Height`). Draw-only: no simulation code reads these frames (the 7c audit).
//!
//! States that read inputs the snapshot does not carry are not handled ([`advance`] returns `false`, and the caller keeps
//! its fallback): 631 while `ai[2]` is in `(0, 100)` (it reads the target player's hitbox and `Collision.CanHit`).

use crate::npc_frame::{FrameDust, FrameEffects, FrameInput, FrameState};
use trs_world::rng::UnifiedRandom;
use crate::npc_frame_count::frame_count;

/// The types with a block here (NPC.cs line of the `case`).
pub const SINGLES: [i32; 367] = [
    379, 380, 381, 382, 383, 385, 386, 387, 388, 389, 391, // 72495-72700
    243, // 73942
    164, 236, 239, 530, // 74030
    163, // 74174
    67, 217, 218, 219, 220, 109, // 75518-75570
    199, 480, 482, 631, 466, 471, 166, 351, 343, // 75979-76780
    290, 110, 214, 215, 216, 293, 206, 350, 111, 291, 292, 257, 258, 348, 349, // 76914-77275
    168, 470, // 77345
    46, 47, 303, 337, 443, 464, 540, 614, 646, 647, 648, 649, 650, 651, 652, // 77803
    624, // 78018
    153, 154, // no case: the aiStyle 39 tail only
    604, 605, 669, 619, 566, 567, 496, 497, 509, 377, 446, 378, 376, 473, 474, 475, 476, 479, 390, 438, 359, 347, 263, 244, // batch 2
    113, 114, 61, 252, 301, 122, 74, 297, 298, 442, 671, 672, 673, 674, 675, 362, 364, 608, 602, 62, 66, 156, 63, 64, 103, 242, 256, 75, // batch 3
    155, 329, 86, 152, 158, 226, 48, 49, 51, 93, 210, 211, 316, 664, 330, 42, 231, 232, 233, 234, 235, 205, 176, 115,
    299, 538, 539, 639, 640, 641, 642, 643, 644, 645, 300, 447, 610, 366, 367, 5, 6, 173, 94, 29, 32, 45, 172, 281, 282, 283, 284, // batch 4
    285, 286, 693, 302, 304,
    24, 533, 490, 405, 406, 407, 472, 344, 653, 355, 358, 654, // batch 5
    4, 125, 126, 266, 467, 477, 264, 268, 583, 584, 585, 375, 352, 289, 288, 34, 72, 83, 84, 179, 360,
    595, 596, 597, 598, 599, 600, 601, 444, 250, 141, 222, 165, 237, 238, 240, 531, 174, 177, 143, 145, 170, 171, 180, 148, 149, 469,
    363, 365, 609, 603, 157, 55, 57, 58, 102, 241, 465, 592, 607, 615, 688, 65, 692, 461, 586, 361, 445, 687, 616, 617, 625, 626, // the wet group
    627,
    552, 553, 554, 561, 562, 563, 555, 556, 557, 570, 571, 572, 573, 568, 569, 578, // the DD2 ground troops
    542, 543, 544, 545, 581, 541, // the echo block's afterimage types
    82, 137, 182, 253, 662, // the bat block's other types
    618, 521, 523, 558, 559, 560, 574, 575, 620, 564, 565, 661, // the echo block's rest
    129, 130, // the Prime arms with their own blocks
    50, 69, // 74327, 75238
    36, 346, 655, 315, 356, // 67643, 73314, 73185, 75412, 73684
    518, 437, 439, 440, // 71145, 72930, 72962
    370, 371, 372, 373, // 73083
    392, 393, 394, 395, 399, // 72726-72829
    549, // 68858
    43, 56, 175, 101, // the vines (aiStyle 13) and 101's chain (75919-75977)
    // The snapshot-data singles (plan 69, 7c part 5, snapshot version 9): see [`snapshot_data_case`].
    116, 133, 224, 587, 230, 593, 483, 150, 151, 60, 634, 262, 357, 448, 484, 606, 485, 486, 487, 374, 694, 628, 611, 689,
    612, 613, 589, 516, 121, 660, 144, 221, 127,
    246, 249, // Golem's head (73878, 73910)
    325, 327, 594, 696, // 73436, 73241, 68871, 67591
    657, // 67722: Queen Slime (reads `noGravity`, `life`)
];

pub fn covers(npc_type: i32) -> bool {
    SINGLES.contains(&npc_type)
}

/// `velocity.Length()` as XNA computes it: the sum in `float`, the root in `double`, back to `float`.
fn length(v: [f32; 2]) -> f32 {
    (f64::from(v[0] * v[0] + v[1] * v[1])).sqrt() as f32
}

/// `Vector2.ToRotation()`: `Math.Atan2(y, x)` in double, cast to float.
fn to_rotation(v: [f32; 2]) -> f32 {
    f64::from(v[1]).atan2(f64::from(v[0])) as f32
}

/// `MathHelper.WrapAngle` (FNA).
fn wrap_angle(mut a: f32) -> f32 {
    use std::f32::consts::PI;
    if a > -PI && a <= PI {
        return a;
    }
    a %= PI * 2.0;
    if a <= -PI {
        return a + PI * 2.0;
    }
    if a > PI {
        return a - PI * 2.0;
    }
    a
}

/// `Utils.AngleTowards(curAngle, targetAngle, maxChange)` (pristine Utils.cs 2174).
fn angle_towards(cur: f32, target: f32, max: f32) -> f32 {
    use std::f32::consts::PI;
    let mut cur = wrap_angle(cur);
    let target = wrap_angle(target);
    if cur < target {
        if target - cur > PI {
            cur += PI * 2.0;
        }
    } else if cur - target > PI {
        cur -= PI * 2.0;
    }
    cur += (target - cur).clamp(-max, max);
    wrap_angle(cur)
}

/// `if (direction == 1) spriteDirection = 1; if (direction == -1) spriteDirection = -1;`
fn face(dir: i32, facing: &mut i32) {
    if dir == 1 {
        *facing = 1;
    }
    if dir == -1 {
        *facing = -1;
    }
}

/// The DD2 troops' walk tail: facing on the ground; `air` while airborne or turning against the velocity, `idle` when
/// still; else the counter runs on `|velocity.X|` and wraps at `wrap` (or below 0), and the frame is `counter / 8 + add`.
#[allow(clippy::too_many_arguments)]
fn dd2_walk(vx: f32, vy: f32, dir: i32, fc: &mut f64, frame: &mut i32, facing: &mut i32, air: i32, idle: i32, wrap: f64, add: i32) {
    if vy == 0.0 {
        *facing = dir;
    }
    if vy != 0.0 || (dir == -1 && vx > 0.0) || (dir == 1 && vx < 0.0) {
        *fc = 0.0;
        *frame = air;
        return;
    }
    if vx == 0.0 {
        *fc = 0.0;
        *frame = idle;
        return;
    }
    *fc += f64::from(vx.abs());
    if *fc >= wrap || *fc < 0.0 {
        *fc = 0.0;
    }
    *frame = (*fc / 8.0) as i32 + add;
}

/// One draw tick of the type's block. `false` when the state is not ported (see the module notes).
pub fn advance(input: &FrameInput, state: &mut FrameState, fx: Option<&mut crate::npc_frame::FrameEffects>) -> bool {
    advance_rng(input, state, fx, None)
}

/// [`advance`] with the presentation stream: the blocks that draw `Main.rand` (150, 589, 611/612/613/634/689, 516) draw
/// from `rng` (a fixed fallback stream when `None`).
pub fn advance_rng(input: &FrameInput, state: &mut FrameState, fx: Option<&mut crate::npc_frame::FrameEffects>, rng: Option<&mut UnifiedRandom>) -> bool {
    let t = input.npc_type;
    if t == 631 && input.ai2 != 0.0 && input.ai2 < 100.0 {
        return false;
    }
    if !input.texture_loaded {
        return true;
    }
    let n = frame_count(t);
    let mut fx = fx;
    if let Some(handled) = snapshot_data_case(input, state, n, fx.as_deref_mut(), rng) {
        return handled;
    }
    if !switch_case(input, state, n, fx) {
        return false;
    }
    if AISTYLE_39_TAIL.contains(&t) {
        aistyle_39_tail(input, state);
    }
    true
}

/// The aiStyle 39 types other than 417: vanilla runs this block after the `switch` (NPC.cs 78244-78320). Its `rotation` and
/// `spriteDirection` writes are also the simulation's (`frame_sim`), so the snapshot's rotation is already right; the frame
/// and `frameCounter` writes are draw-only and run here.
const AISTYLE_39_TAIL: [i32; 4] = [153, 154, 496, 497];

fn aistyle_39_tail(input: &FrameInput, state: &mut FrameState) {
    let fc = &mut state.frame_counter;
    let frame = &mut state.frame;
    let (vx, vy, ai0, ai1) = (input.velocity[0], input.velocity[1], input.ai0, input.ai1);
    if ai0 == 0.0 {
        if vy == 0.0 {
            state.sprite_direction = input.direction;
        } else if vy < 0.0 {
            *fc = 0.0;
        }
        *fc += f64::from(vx.abs() * 1.1);
        if *fc < 6.0 {
            *frame = 0;
        } else if *fc < 12.0 {
            *frame = 1;
        } else if *fc < 18.0 {
            *frame = 2;
        } else if *fc < 24.0 {
            *frame = 3;
        } else if *fc < 32.0 {
            *frame = 4;
        } else {
            *fc = 0.0;
        }
    } else if ai0 == 1.0 {
        *fc = 0.0;
        *frame = if ai1 < 10.0 { 5 } else if ai1 < 20.0 { 6 } else { 7 };
    } else if ai0 == 5.0 {
        *fc = 0.0;
        *frame = if ai1 < 10.0 { 7 } else if ai1 < 20.0 { 6 } else { 5 };
    } else {
        *fc = 0.0;
        *frame = 7;
    }
}

/// The type's `case` block. `false` for a type with no block here and not in the tail.
fn switch_case(input: &FrameInput, state: &mut FrameState, n: i32, fx: Option<&mut crate::npc_frame::FrameEffects>) -> bool {
    let t = input.npc_type;
    let vx = input.velocity[0];
    let vy = input.velocity[1];
    let dir = input.direction;
    let ai0 = input.ai0;
    let ai1 = input.ai1;
    let ai2 = input.ai2;
    let fc = &mut state.frame_counter;
    let frame = &mut state.frame;
    let facing = &mut state.sprite_direction;
    let rotation = &mut state.rotation;
    match t {
        153 | 154 => {}
        379 | 380 => {
            if vy == 0.0 {
                face(dir, facing);
                if ai2 > 0.0 {
                    *facing = dir;
                    *frame = ai2 as i32 - 1 + 2;
                    *fc = 0.0;
                    return true;
                }
                if vx == 0.0 {
                    *frame = 0;
                    return true;
                }
                if *frame < 7 {
                    *frame = 7;
                }
                *fc += f64::from(vx.abs() * 2.0);
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 7;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        381 | 382 | 383 | 385 | 389 => {
            if vy == 0.0 {
                *facing = dir;
                if *frame < 2 {
                    *frame = 2;
                }
                if t == 389 || t == 385 {
                    *fc += f64::from(vx.abs()) * 1.2;
                } else {
                    *fc += f64::from(vx.abs() * 2.0);
                }
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 2;
                }
                if vx == 0.0 {
                    *frame = 0;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        387 => {
            if ai0 > 0.0 {
                *fc += 1.0;
                if ai0 >= 20.0 {
                    *fc += 1.0;
                }
                if ai0 >= 40.0 {
                    *fc += 1.0;
                }
                if *fc >= 10.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame >= 2 {
                        *frame = 0;
                    }
                }
                return true;
            }
            *fc += 1.0;
            if *fc >= 15.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= 2 {
                    *frame = 0;
                }
            }
        }
        386 => {
            if ai2 > 0.0 {
                let num43 = ai2 as i32 / 12;
                *frame = 9 + num43 % 2;
            } else if vy == 0.0 {
                *facing = dir;
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs() * 2.0);
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= 9 {
                    *frame = 2;
                }
                if vx == 0.0 {
                    *frame = 0;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        388 => {
            *fc += 1.0;
            if *fc >= 6.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= 2 {
                    *frame = 0;
                }
            }
        }
        391 => {
            if vy == 0.0 {
                if dir == 1 {
                    *facing = -1;
                }
                if dir == -1 {
                    *facing = 1;
                }
                if *frame < 1 {
                    *frame = 1;
                }
                *fc += f64::from(vx.abs() * 0.5);
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 1;
                }
                if vx == 0.0 {
                    *frame = 0;
                }
            } else {
                *fc = 0.0;
                *frame = 0;
            }
        }
        243 => {
            if *fc < 0.0 {
                if vy == 0.0 {
                    *fc += 1.0;
                    if *fc < -12.0 {
                        if *frame > 9 {
                            *frame = 11;
                        }
                    } else if *fc < -6.0 {
                        if *frame > 9 {
                            *frame = 12;
                        }
                    } else if *fc < 0.0 {
                        *fc = 0.0;
                        if *frame > 9 {
                            *frame = 11;
                        }
                    }
                } else {
                    *fc = -18.0;
                    *frame = if vy < 0.0 { 14 } else { 13 };
                }
                return true;
            }
            *facing = dir;
            *fc += f64::from((vx * 1.1).abs());
            if *fc >= 6.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame > 9 {
                    *frame = 0;
                }
            }
            if vy < -2.0 || vy > 5.0 {
                *fc = -18.0;
            }
        }
        164 | 236 | 239 | 530 => {
            if vy != 0.0 {
                *fc = 0.0;
                *frame = if vy < 0.0 { 4 } else { 0 };
                return true;
            }
            *facing = dir;
            *fc += f64::from(vx.abs() * 1.1);
            while *fc >= 6.0 {
                *fc -= 6.0;
                *frame += 1;
                if *frame > 3 {
                    *frame = 0;
                }
            }
        }
        163 => {
            if vy != 0.0 {
                *fc = -12.0;
                *frame = if vy < 0.0 { 5 } else { 6 };
                return true;
            }
            *facing = dir;
            *fc += f64::from(vx.abs() * 1.1);
            if *fc < -6.0 {
                *frame = 6;
            } else if *fc < 0.0 {
                *frame = 7;
            } else if *fc < 6.0 {
                *frame = 1;
            } else if *fc < 12.0 {
                *frame = 2;
            } else if *fc < 18.0 {
                *frame = 3;
            } else {
                *fc = 0.0;
            }
        }
        67 | 217 | 218 | 219 | 220 => {
            if vy == 0.0 {
                *facing = dir;
            }
            *fc += 1.0;
            let step = if t == 220 { 10.0 } else { 6.0 };
            if *fc >= step {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        109 => {
            if vy == 0.0 && ((vx <= 0.0 && dir < 0) || (vx >= 0.0 && dir > 0)) {
                *facing = dir;
            }
            *fc += f64::from(vx.abs());
            if *fc >= 7.0 {
                *fc -= 7.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        199 => {
            if vy == 0.0 {
                face(dir, facing);
            }
            if *frame < 3 {
                *fc += 1.0;
                if *fc > 6.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
            } else {
                if vy != 0.0 {
                    return true;
                }
                *fc += f64::from(vx.abs());
                if *fc > 12.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame > 7 {
                        *frame = 3;
                    }
                }
            }
        }
        480 => {
            if vy == 0.0 {
                face(dir, facing);
                if ai2 < 0.0 {
                    *fc += 1.0;
                    if *fc > 3.0 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                    if *frame >= n {
                        *frame = 21;
                    } else if *frame < 21 {
                        *frame = 21;
                    }
                } else if vx == 0.0 {
                    *fc += 1.0;
                    if *fc > 4.0 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                    if *frame > 7 {
                        *frame = 0;
                    }
                } else {
                    *fc += f64::from(1.0 + vx.abs());
                    if *fc > 6.0 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                    if *frame >= n - 4 {
                        *frame = 10;
                    } else if *frame < 10 {
                        *frame = 10;
                    }
                }
            } else {
                *fc = 0.0;
                *frame = 8;
            }
        }
        482 => {
            if vy == 0.0 {
                face(dir, facing);
                if ai2 < 0.0 {
                    *fc += 1.0;
                    if *fc > 3.0 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                    if *frame >= n {
                        *frame = 11;
                    } else if *frame < 11 {
                        *frame = 11;
                    }
                } else if vx == 0.0 {
                    *fc += 1.0;
                    *frame = 0;
                } else {
                    *fc += f64::from(0.2 + vx.abs());
                    if *fc > 8.0 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                    if *frame >= n - 10 {
                        *frame = 2;
                    } else if *frame < 2 {
                        *frame = 2;
                    }
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        631 => {
            // NPC.cs 76208-76265; the `ai[2]` in (0, 100) branch is not handled (above).
            let num31 = 8;
            if vy == 0.0 {
                *facing = dir;
                if vx == 0.0 {
                    *fc = 0.0;
                    *frame = 0;
                } else {
                    *fc += f64::from(0.2 + vx.abs());
                    if *fc > 8.0 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                    if *frame >= num31 {
                        *frame = 1;
                    } else if *frame < 1 {
                        *frame = 1;
                    }
                }
            } else {
                *fc = 0.0;
                *frame = 0;
            }
        }
        466 => {
            // `IsABestiaryIconDummy` is false for the layer's NPCs.
            if ai2 <= 0.0 {
                face(dir, facing);
                *frame = if ai2 == 0.0 {
                    0
                } else if ai2 < -8.0 {
                    1
                } else {
                    2
                };
            } else if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *frame = 2;
                    *fc = 0.0;
                    return true;
                }
                if *frame < 4 {
                    *frame = 4;
                }
                *fc += f64::from(vx.abs() * 2.0);
                *fc += 1.0;
                if *fc > 7.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 17 {
                    *frame = 4;
                }
                if *frame < 4 {
                    *frame = 4;
                }
            } else {
                *fc = 0.0;
                *frame = 3;
            }
        }
        471 => {
            let ai3 = input.ai3;
            if ai3 < 0.0 {
                face(dir, facing);
                *fc += f64::from(length(input.velocity).abs() * 0.5);
                *fc += 1.0;
                if *fc < 6.0 {
                    *frame = 17;
                } else if *fc < 12.0 {
                    *frame = 18;
                } else if *fc < 18.0 {
                    *frame = 19;
                } else if *fc < 23.0 {
                    *frame = 18;
                } else {
                    *frame = 18;
                    *fc = 0.0;
                }
            } else if ai3 == 1.0 {
                *frame = 16;
                *fc = 0.0;
            } else if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return true;
                }
                *fc += f64::from(vx.abs() * 2.0);
                *fc += 1.0;
                if *fc > 7.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 15 {
                    *frame = 2;
                }
                if *frame < 2 {
                    *frame = 2;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        166 => {
            if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *fc += 2.0;
                    if *fc > 7.0 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                    if *frame > 5 {
                        *frame = 0;
                    }
                    return true;
                }
                *fc += f64::from(vx.abs());
                *fc += 1.0;
                if *fc > 9.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 12 {
                    *frame = 7;
                }
                if *frame < 7 {
                    *frame = 7;
                }
            } else {
                *fc = 0.0;
                *frame = 6;
            }
        }
        351 | 343 => {
            let (still, step) = if t == 351 { (0, 8.0) } else { (2, 6.0) };
            if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *frame = still;
                    *fc = 0.0;
                    return true;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs() * 1.0);
                *fc += 1.0;
                if *fc > step {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 2;
                }
            } else {
                // 351: 1 either way; 343: 0 rising, 1 falling.
                *frame = if t == 343 && vy < 0.0 { 0 } else { 1 };
                *fc = 0.0;
            }
        }
        290 => {
            if vy == 0.0 {
                face(dir, facing);
                if ai2 > 0.0 {
                    *frame = if ai1 < 10.0 {
                        11
                    } else if ai1 < 20.0 {
                        10
                    } else {
                        9
                    };
                    return true;
                }
                if vx == 0.0 {
                    *fc = 0.0;
                    *frame = 0;
                    return true;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs() * 1.0);
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 8 {
                    *frame = 2;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        110 | 214 | 215 | 216 | 293 | 206 => {
            if vy == 0.0 {
                face(dir, facing);
                if ai2 > 0.0 {
                    *facing = dir;
                    *frame = ai2 as i32;
                    *fc = 0.0;
                    return true;
                }
                if *frame < 6 {
                    *frame = 6;
                }
                *fc += f64::from(vx.abs() * 3.0);
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 6;
                }
            } else {
                *fc = 0.0;
                *frame = 0;
            }
        }
        350 | 111 | 291 | 292 => {
            let (step, air) = if t == 350 { (4.0, 5) } else { (6.0, 6) };
            if vy == 0.0 {
                face(dir, facing);
                if ai2 > 0.0 {
                    *facing = dir;
                    *frame = ai2 as i32 - 1;
                    *fc = 0.0;
                    return true;
                }
                if *frame < 7 {
                    *frame = 7;
                }
                *fc += f64::from(vx.abs() * 3.3);
                if *fc > step {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 7;
                }
            } else {
                *fc = 0.0;
                *frame = air;
            }
        }
        257 => {
            if vy == 0.0 {
                face(dir, facing);
            }
            if vy != 0.0 || (dir == -1 && vx > 0.0) || (dir == 1 && vx < 0.0) {
                *fc = 0.0;
                *frame = 4;
                return true;
            }
            if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
                return true;
            }
            *fc += f64::from(vx.abs());
            if *fc < 8.0 {
                *frame = 0;
            } else if *fc < 16.0 {
                *frame = 1;
            } else if *fc < 24.0 {
                *frame = 2;
            } else if *fc < 32.0 {
                *frame = 3;
            } else {
                *fc = 0.0;
            }
        }
        258 => {
            if vy == 0.0 {
                face(dir, facing);
            }
            if vy != 0.0 || (dir == -1 && vx > 0.0) || (dir == 1 && vx < 0.0) {
                *fc += 1.0;
                if *fc > 1.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 5 || *frame < 3 {
                    *frame = 3;
                }
            } else if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
            } else {
                *fc += f64::from(vx.abs());
                if *fc < 8.0 {
                    *frame = 0;
                } else if *fc < 16.0 {
                    *frame = 1;
                } else if *fc < 24.0 {
                    *frame = 2;
                } else {
                    *fc = 0.0;
                }
            }
        }
        348 => {
            if vy == 0.0 {
                face(dir, facing);
            }
            if vy != 0.0 {
                *fc = 0.0;
                *frame = 8;
                return true;
            }
            if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
                return true;
            }
            *fc += f64::from(vx.abs());
            *fc += 1.0;
            if *fc > 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame > 7 {
                *frame = 1;
            }
        }
        349 => {
            *fc += 1.0;
            if *fc > 3.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame > 7 {
                *frame = 0;
            }
        }
        148 | 149 | 168 | 470 => {
            let la0 = input.local_ai0;
            let mut num42 = 0;
            if la0 == 2.0 {
                num42 = 3;
            }
            if la0 == 3.0 {
                num42 = 6;
            }
            if la0 == 4.0 {
                num42 = 9;
            }
            if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *frame = num42;
                    *fc = 0.0;
                    return true;
                }
                *fc += f64::from(vx.abs() * 1.0);
                if *fc < 6.0 {
                    *frame = num42;
                } else if *fc < 12.0 {
                    *frame = 1 + num42;
                } else if *fc < 15.0 {
                    *frame = 2 + num42;
                } else {
                    *fc = 0.0;
                    *frame = 2 + num42;
                }
            } else if vy < 0.0 || vy > 0.0 {
                *fc = 0.0;
                *frame = 2 + num42;
            }
        }
        46 | 47 | 303 | 337 | 443 | 464 | 540 | 614 | 646 | 647 | 648 | 649 | 650 | 651 | 652 => {
            if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return true;
                }
                *fc += f64::from(vx.abs() * 1.0);
                *fc += 1.0;
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 0;
                }
            } else if vy < 0.0 {
                *fc = 0.0;
                *frame = 4;
            } else if vy > 0.0 {
                *fc = 0.0;
                *frame = 6;
            }
        }
        624 => {
            if vy == 0.0 {
                *facing = dir;
            }
            if vx == 0.0 && vy == 0.0 {
                *fc = 0.0;
                *frame = 0;
                return true;
            }
            if vy < 0.0 {
                *fc = 0.0;
                *frame = 9;
                return true;
            }
            if vy > 0.0 {
                *fc = 0.0;
                *frame = 10;
                return true;
            }
            *fc += f64::from(vx.abs());
            if *fc > 8.0 {
                let mut num46 = *frame;
                *fc -= 8.0;
                num46 += 1;
                if num46 > 8 {
                    num46 = 1;
                }
                *frame = num46;
            }
        }
        604 | 605 | 669 => {
            *facing = dir;
            let num139 = 2;
            let num140 = 4;
            if vx != 0.0 || vy != 0.0 {
                *fc += 1.0;
                if *fc >= f64::from(num140 * num139) {
                    *fc = 0.0;
                }
            }
            if vy == 0.0 {
                *frame = *fc as i32 / num139;
            } else {
                *frame = 4 + *fc as i32 / num139;
            }
        }
        619 => {
            *fc += 1.0;
            if *fc >= 6.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        566 | 567 => {
            if vy == 0.0 {
                *facing = dir;
            }
            if vy != 0.0 || (dir == -1 && vx > 0.0) || (dir == 1 && vx < 0.0) {
                *fc = 0.0;
                *frame = 8;
                return true;
            }
            if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
                return true;
            }
            *fc += f64::from(vx.abs());
            if *fc >= 64.0 || *fc < 0.0 {
                *fc = 0.0;
            }
            *frame = (*fc / 8.0) as i32;
        }
        496 | 497 => {
            // `rotation = 0` at `ai[0]` 0: the simulation's (`frame_sim` runs the aiStyle 39 tail, which writes it too).
            if ai0 == 0.0 {
                if vy == 0.0 {
                    *facing = dir;
                } else if vy < 0.0 {
                    *fc = 0.0;
                }
                *fc += f64::from(vx.abs() * 1.1);
                if *fc < 6.0 {
                    *frame = 0;
                } else if *fc < 12.0 {
                    *frame = 1;
                } else if *fc < 18.0 {
                    *frame = 2;
                } else if *fc < 24.0 {
                    *frame = 3;
                } else {
                    *fc = 0.0;
                }
            } else if ai0 == 1.0 {
                *fc = 0.0;
                *frame = if ai1 < 10.0 { 4 } else if ai1 < 20.0 { 5 } else { 6 };
            } else if ai0 == 5.0 {
                *fc = 0.0;
                *frame = if ai1 < 10.0 { 10 } else if ai1 < 20.0 { 11 } else { 3 };
            } else {
                *fc = 0.0;
                *frame = 7;
            }
        }
        509 => {
            if (vx > 0.0 && dir > 0) || (vx < 0.0 && dir < 0) {
                *facing = dir;
            }
            *fc += 1.0;
            if *fc >= 3.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        377 | 446 => {
            // `IsABestiaryIconDummy` is false for the layer's NPCs.
            *frame = if vy != 0.0 { 1 } else { 0 };
            *facing = dir;
        }
        378 => {
            if vy != 0.0 && *frame < 2 {
                *frame += 2;
            }
            if vy == 0.0 && *frame > 2 {
                *frame -= 2;
            }
            *fc += 1.0;
            if *fc >= 6.0 {
                *fc = 0.0;
                *frame += 1;
                if vy != 0.0 && *frame >= 4 {
                    *frame = 2;
                }
                if vy == 0.0 && *frame >= 2 {
                    *frame = 0;
                }
            }
        }
        376 => {
            *fc += 1.0;
            if *fc > 30.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= 2 {
                    *frame = 0;
                }
            }
        }
        473 | 474 | 475 | 476 => {
            // The `rotation = 0` writes: see `npc_frame::frame_rotation`.
            if vy == 0.0 {
                *facing = dir;
            }
            if ai0 == 0.0 || ai0 == 7.0 {
                *fc = 0.0;
                *frame = 0;
            } else if ai0 == 1.0 {
                *fc = 0.0;
                let num14 = 6.0;
                *frame = if ai1 < num14 {
                    1
                } else if ai1 < num14 * 2.0 {
                    2
                } else if ai1 < num14 * 3.0 {
                    3
                } else if ai1 < num14 * 4.0 {
                    4
                } else if ai1 < num14 * 5.0 {
                    5
                } else {
                    6
                };
            } else if ai0 == 8.0 {
                *fc += 1.0;
                if *fc >= 24.0 {
                    *fc = 0.0;
                }
                *frame = 6.min(3.max(3 + *fc as i32 / 6));
            } else if ai0 == 2.0 || ai0 == 6.0 {
                if vy == 0.0 {
                    let num15 = 6;
                    *fc += 1.0;
                    if *frame < 7 {
                        *frame = 12;
                    }
                    if *frame < 10 {
                        if *fc > 8.0 {
                            *frame += 1;
                            *fc = 0.0;
                            if *frame == 10 {
                                *fc = f64::from(num15 * 2);
                            }
                        }
                    } else if *fc < f64::from(num15) {
                        *frame = 12;
                    } else if *fc < f64::from(num15 * 2) {
                        *frame = 11;
                    } else if *fc < f64::from(num15 * 3) {
                        *frame = 10;
                    } else {
                        *frame = 11;
                        if *fc >= f64::from(num15 * 4 - 1) {
                            *fc = 0.0;
                        }
                    }
                } else {
                    *frame = 13;
                    *fc = 0.0;
                }
            } else if ai0 == 3.0 {
                *fc += 1.0;
                if *fc > 6.0 {
                    *fc = 0.0;
                    if *frame > 7 {
                        *frame -= 1;
                    }
                }
            } else if ai0 == 4.0 || ai0 == 5.0 {
                *frame = 13;
                *fc = 0.0;
            } else {
                if ai0 != 4.1 {
                    return true;
                }
                if *frame > 6 {
                    *fc = 0.0;
                }
                *fc += 1.0;
                let num16 = 4;
                let k = |m: i32| f64::from(num16 * m);
                if *fc < k(1) {
                    *frame = 6;
                } else if *fc < k(2) {
                    *frame = 5;
                } else if *fc < k(3) {
                    *frame = 4;
                } else if *fc < k(4) {
                    *frame = 3;
                } else if *fc < k(5) {
                    *frame = 4;
                } else {
                    *frame = 5;
                    if *fc >= f64::from(num16 * 6 - 1) {
                        *fc = 0.0;
                    }
                }
            }
        }
        479 => {
            *fc += 1.0;
            let num10 = 4;
            let k = |m: i32| f64::from(num10 * m);
            if *fc < k(1) {
                *frame = 0;
            } else if *fc < k(2) {
                *frame = 1;
            } else if *fc < k(3) {
                *frame = 2;
            } else if *fc < f64::from(num10 * 4 - 1) {
                *frame = 1;
            } else {
                *fc = 0.0;
            }
        }
        390 => {
            // The `IsABestiaryIconDummy` branch (it steps `localAI[3]`) is not for the layer's NPCs.
            if dir != 0 {
                *facing = -dir;
            }
            *frame = if ai2 > 0.0 { ai2 as i32 - 1 } else { 2 };
        }
        438 => {
            *fc += 1.0;
            if ai1 == 1.0 {
                *fc += 1.0;
            }
            if *fc >= 49.0 {
                *fc = 0.0;
            }
            let mut num11 = *fc as i32 % 49;
            num11 /= 7;
            if num11 >= 4 {
                num11 = 6 - num11;
            }
            *frame = num11;
        }
        359 | 360 => {
            if vy > 1.0 {
                *fc += 1.0;
                let num50 = 6;
                if *fc < f64::from(num50) {
                    *frame = 4;
                    return true;
                }
                *frame = 5;
                if *fc >= f64::from(num50 * 2 - 1) {
                    *fc = 0.0;
                }
            } else {
                if vx == 0.0 && vy == 0.0 {
                    return true;
                }
                *fc += 1.0;
                let num51 = 10;
                let k = |m: i32| f64::from(num51 * m);
                if *fc < k(1) {
                    *frame = 0;
                } else if *fc < k(2) {
                    *frame = 1;
                } else if *fc < k(3) {
                    *frame = 2;
                } else if *fc < k(4) {
                    *frame = 3;
                } else if *fc < k(5) {
                    *frame = 2;
                } else {
                    *frame = 1;
                    if *fc >= f64::from(num51 * 6 - 1) {
                        *fc = 0.0;
                    }
                }
            }
        }
        347 => {
            *fc += 1.0;
            if *fc > 1.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame > 3 {
                *frame = 0;
            }
        }
        263 => {
            if vx == 0.0 && vy == 0.0 {
                if *frame > 0 {
                    *fc += 1.0;
                    if *fc > 4.0 {
                        *fc = 0.0;
                        *frame -= 1;
                    }
                }
            } else if *frame <= 0 {
                // `frame.Y < 2` in pixels: only the first row (the client's `num` is the frame height).
                *fc += 1.0;
                if *fc > 4.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
            }
        }
        244 | 302 | 304 => {
            if t == 302 || t == 304 {
                *facing = dir;
            }
            let num2 = crate::npc_frame::motion_state(input);
            *fc += 1.0;
            if num2 > 0 {
                *fc += 1.0;
            }
            if num2 == 4 {
                *fc += 1.0;
            }
            if *fc >= 8.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        595 | 596 | 597 | 598 | 599 | 600 | 601 => {
            *facing = dir;
            let num193 = 3;
            *fc += 1.0;
            if *fc >= f64::from(n * num193) {
                *fc = 0.0;
            }
            *frame = *fc as i32 / num193;
        }
        356 | 444 | 653 | 661 => {
            // `rotation = velocity.X * 0.3f`: see `npc_frame::frame_rotation`.
            let num144 = 7;
            *facing = dir;
            *fc = *fc + 1.0 + f64::from((vx.abs() + vy.abs()) / 2.0);
            let k = |m: i32| f64::from(num144 * m);
            if *fc < k(1) {
                *frame = 0;
            } else if *fc < k(2) {
                *frame = 1;
            } else if *fc < k(3) {
                *frame = 2;
            } else {
                *frame = 1;
                if *fc >= f64::from(num144 * 4 - 1) {
                    *fc = 0.0;
                }
            }
            // NPC.cs 73713-73716: 356's butterfly kind (`ai[2]`) picks its three rows (`(int)(num * 3 * (ai[2] - 1))`, in rows).
            if t == 356 {
                *frame += (3f32 * (ai2 - 1f32)) as i32;
            }
        }
        250 | 264 | 268 => {
            *fc += 1.0;
            if *fc >= 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        141 => {
            *facing = dir;
            if vy != 0.0 {
                *frame = 2;
                return true;
            }
            *fc += 1.0;
            if *fc >= 8.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame > 1 {
                *frame = 0;
            }
        }
        222 => {
            *fc += 1.0;
            if input.local_ai0 == 1.0 {
                if *fc > 4.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= 4 {
                    *frame = 0;
                }
                return true;
            }
            if *fc > 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame < 4 {
                *frame = 4;
            }
            if *frame >= 12 {
                *frame = 4;
            }
        }
        165 | 237 | 238 | 240 | 531 => {
            let num197: f32 = if t == 531 { 0.4 } else { 0.5 };
            *fc += f64::from((vx.abs() + vy.abs()) * num197);
            if *fc < 6.0 {
                *frame = 0;
            } else if *fc < 12.0 {
                *frame = 1;
            } else if *fc < 18.0 {
                *frame = 2;
            } else if *fc < 24.0 {
                *frame = 3;
            } else {
                *fc = 0.0;
            }
        }
        174 => {
            // `IsABestiaryIconDummy` is false for the layer's NPCs.
            *frame = if vy == 0.0 {
                0
            } else if f64::from(vy) < -1.5 {
                1
            } else if f64::from(vy) > 1.5 {
                3
            } else {
                2
            };
        }
        177 => {
            if vy == 0.0 {
                *fc += 1.0;
                if *fc >= 10.0 {
                    *fc = 30.0;
                    *frame = 0;
                } else {
                    *frame = 1;
                }
            } else if vy < 0.0 {
                *frame = 2;
            } else {
                *fc = 0.0;
                *frame = 2;
            }
        }
        143 | 145 => {
            let base = if t == 143 { 1 } else { 4 };
            if t == 145 && vy == 0.0 && ai1 >= 3.0 {
                *frame = 0.max(3.min((ai2 / 4.0) as i32));
                return true;
            }
            if vy > 0.0 {
                *fc += 1.0;
            } else if vy < 0.0 {
                *fc -= 1.0;
            }
            if *fc < 6.0 {
                *frame = base;
            } else if *fc < 12.0 {
                *frame = base + 1;
            } else if *fc < 18.0 {
                *frame = base + 2;
            }
            if *fc < 0.0 {
                *fc = 0.0;
            }
            if *fc > 17.0 {
                *fc = 17.0;
            }
        }
        170 | 171 | 180 => {
            *facing = dir;
            *fc += 1.0;
            if *fc >= 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= 14 {
                *frame = 0;
            }
        }
        469 => {
            // `rotation` and the `ai[2] == 1` `direction` write are the simulation's (`frame_sim`); the snapshot's `direction`
            // is the one after that write.
            if ai2 == 1.0 {
                *facing = dir;
                *fc += f64::from(length(input.velocity).abs());
                if *fc > 11.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 5 {
                    *frame = 2;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                return true;
            }
            if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *fc = 0.0;
                    *frame = 0;
                    return true;
                }
                *fc += f64::from(vx.abs());
                *fc += 1.0;
                if *fc > 9.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 11 {
                    *frame = 6;
                }
                if *frame < 6 {
                    *frame = 6;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        113 | 114 => {
            if ai2 == 0.0 {
                *fc += 1.0;
                if *fc >= 12.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 0;
                }
            } else {
                *frame = 0;
                *fc = -60.0;
            }
        }
        61 => {
            *facing = dir;
            if vx == 0.0 && vy == 0.0 {
                *frame = 0;
                *fc = 0.0;
                return true;
            }
            let (num149, num150) = (5, 5);
            *fc += 1.0;
            if *fc >= f64::from(num149 * num150) {
                *fc = 0.0;
            }
            let num151 = (*fc / f64::from(num149)) as i32;
            *frame = num151 + 1;
        }
        252 | 301 => {
            if t == 301 {
                if vy == 0.0 {
                    *facing = -dir;
                } else {
                    if f64::from(vx) > 0.5 {
                        *facing = -1;
                    }
                    if f64::from(vx) < -0.5 {
                        *facing = 1;
                    }
                }
            } else {
                if f64::from(vx) > 0.5 {
                    *facing = 1;
                }
                if f64::from(vx) < -0.5 {
                    *facing = -1;
                }
            }
            if vx == 0.0 && vy == 0.0 {
                *frame = 0;
                *fc = 0.0;
                return true;
            }
            *fc += 1.0;
            if *fc > 4.0 {
                *fc = 0.0;
                *frame += 1;
            }
            if *frame > 4 || *frame == 0 {
                *frame = 1;
            }
        }
        122 => {
            *facing = dir;
            let ai3 = input.ai3;
            if ai3 > 0.0 {
                let num131 = (ai3 / 8.0) as i32;
                *fc = 0.0;
                *frame = num131 + 3;
                return true;
            }
            *fc += 1.0;
            if *fc >= 8.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= 3 {
                *frame = 0;
            }
        }
        74 | 297 | 298 | 442 => {
            *facing = dir;
            if vx == 0.0 && vy == 0.0 {
                *frame = 4;
                *fc = 0.0;
                return true;
            }
            let num126 = n - 1;
            *fc += 1.0;
            if *fc >= 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= num126 {
                *frame = 0;
            }
        }
        671 | 672 | 673 | 674 | 675 => {
            *facing = dir;
            if vx == 0.0 && vy == 0.0 {
                *frame = 0;
                *fc = 0.0;
                return true;
            }
            *fc += 1.0;
            if *fc >= 4.0 {
                *fc = 0.0;
                *frame += 1;
            }
            if *frame >= n {
                *frame = 1;
            }
        }
        362 | 364 | 608 | 602 => {
            *facing = dir;
            if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
                return true;
            }
            *fc += 1.0;
            if *fc >= 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= 10 {
                *frame = 3;
            }
            if *frame < 3 {
                *frame = 3;
            }
        }
        62 | 66 => {
            *facing = dir;
            let (num6, num7) = (5, 5);
            *fc += 1.0;
            if *fc >= f64::from(num6 * num7) {
                *fc = 0.0;
            }
            *frame = (*fc / f64::from(num6)) as i32;
        }
        156 => {
            *facing = dir;
            *fc += 1.0;
            if *fc >= 20.0 {
                *fc = 0.0;
            }
            *frame = *fc as i32 / 4;
        }
        63 | 64 | 103 | 242 | 256 => {
            if (t == 63 || t == 64 || t == 103 || t == 242) && ai1 == 1.0 {
                *fc += 1.0;
                if *fc > 4.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame > 6 {
                    *frame = 4;
                }
                if *frame < 4 {
                    *frame = 4;
                }
                return true;
            }
            *fc += 1.0;
            if *fc < 6.0 {
                *frame = 0;
            } else if *fc < 12.0 {
                *frame = 1;
            } else if *fc < 18.0 {
                *frame = 2;
            } else {
                *frame = 3;
                if *fc >= 23.0 {
                    *fc = 0.0;
                }
            }
        }
        75 => {
            *facing = if vx > 0.0 { 1 } else { -1 };
            *fc += 1.0;
            if *fc >= 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        155 => {
            // `IsABestiaryIconDummy` is false for the layer's NPCs.
            let mut num288 = *frame;
            if vy < 0.0 {
                num288 = 10;
            } else if vy > 0.0 {
                num288 = 11;
            } else if vx == 0.0 {
                num288 = 0;
                *fc = 0.0;
            } else if ((dir > 0 && vx < 0.0) || (dir < 0 && vx > 0.0)) && vx.abs() < 4.0 {
                *facing = dir;
                if num288 > 2 {
                    num288 = 0;
                    *fc = 0.0;
                }
                if num288 < 2 {
                    *fc += 1.0;
                    if *fc > 5.0 {
                        *fc = 0.0;
                        num288 += 1;
                    }
                } else {
                    *fc = 0.0;
                }
            } else {
                *facing = if !(vx < 0.0) { 1 } else { -1 };
                *fc += f64::from(vx.abs() * 0.4);
                if num288 == 10 || num288 == 11 {
                    num288 = 12;
                    *fc = 0.0;
                } else if *fc > 8.0 {
                    *fc -= 8.0;
                    num288 += 1;
                    if num288 > 9 {
                        num288 = 3;
                    }
                }
            }
            *frame = num288;
        }
        329 => {
            if vy > 0.0 {
                *frame = 3;
                *fc = 0.0;
                return true;
            }
            if vy < 0.0 {
                *frame = 2;
                *fc = 0.0;
                return true;
            }
            *facing = dir;
            *fc += f64::from(vx.abs() * 0.4);
            if *fc > 4.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame < 2 {
                    *frame = 2;
                }
                if *frame > 9 {
                    *frame = 2;
                }
            }
        }
        86 => {
            // `velocity.Y == 0f || wet`.
            if vy == 0.0 || input.wet {
                *facing = if vx < -2.0 {
                    -1
                } else if vx > 2.0 {
                    1
                } else {
                    dir
                };
            }
            if vy != 0.0 {
                *frame = 15;
                *fc = 0.0;
                return true;
            }
            if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
                return true;
            }
            if vx.abs() < 3.0 {
                *fc += f64::from(vx.abs());
                if *fc >= 6.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame >= 9 {
                        *frame = 1;
                    }
                    if *frame <= 0 {
                        *frame = 1;
                    }
                }
                return true;
            }
            *fc += f64::from(vx.abs());
            if *fc >= 10.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= 15 {
                    *frame = 9;
                }
                if *frame <= 8 {
                    *frame = 9;
                }
            }
        }
        152 | 158 | 226 => {
            // 150 and 151 (dust from `Main.rand` and every tick) are not in this block's port.
            if vx > 0.0 {
                *facing = 1;
            }
            if vx < 0.0 {
                *facing = -1;
            }
            *fc += 1.0;
            if *fc >= 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= 4 {
                *frame = 0;
            }
        }
        48 | 49 | 51 | 93 | 210 | 211 | 316 | 664 | 82 | 137 | 182 | 253 | 662 => {
            // 60 and 634 (dust) are not in this port; 82, 137, 253 and 662 have their own draws (not ported).
            if vx > 0.0 {
                *facing = 1;
            }
            if vx < 0.0 {
                *facing = -1;
            }
            if t == 210 || t == 211 {
                *fc += 1.0;
            }
            *fc += 1.0;
            let mut num296 = 6;
            let mut num297 = n;
            if t == 49 || t == 51 {
                num297 -= 1;
            }
            if t == 48 {
                num296 = 5;
            }
            if *fc >= f64::from(num296) {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= num297 {
                *frame = 0;
            }
        }
        330 => {
            if vx > 0.0 {
                *facing = 1;
            }
            if vx < 0.0 {
                *facing = -1;
            }
            *fc += 1.0;
            if *fc >= 8.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        42 | 231 | 232 | 233 | 234 | 235 | 205 => {
            *fc += if t == 205 { 0.5 } else { 1.0 };
            if *fc < 2.0 {
                *frame = 0;
            } else if *fc < 4.0 {
                *frame = 1;
            } else if *fc < 6.0 {
                *frame = 2;
            } else if *fc < 8.0 {
                *frame = 1;
            } else {
                *fc = 0.0;
            }
        }
        176 => {
            *fc += 1.0;
            if *fc > 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame > 1 {
                *frame = 0;
            }
        }
        43 | 56 | 175 => {
            *fc += 1.0;
            if *fc < 6.0 {
                *frame = 0;
            } else if *fc < 12.0 {
                *frame = 1;
            } else if *fc < 18.0 {
                *frame = 2;
            } else if *fc < 24.0 {
                *frame = 1;
            }
            if *fc == 23.0 {
                *fc = 0.0;
            }
        }
        50 => {
            if vy != 0.0 {
                if *frame < 4 {
                    *frame = 4;
                    *fc = 0.0;
                }
                *fc += 1.0;
                if *fc >= 4.0 {
                    *frame = 5;
                }
                return true;
            }
            if *frame >= 5 {
                *frame = 4;
                *fc = 0.0;
            }
            *fc += 1.0;
            let num2 = crate::npc_frame::motion_state(input);
            if num2 > 0 {
                *fc += 1.0;
            }
            if num2 == 4 {
                *fc += 1.0;
            }
            if *fc >= 8.0 {
                *frame += 1;
                *fc = 0.0;
                if *frame >= 4 {
                    *frame = 0;
                }
            }
        }
        69 => {
            if ai0 < 190.0 {
                *fc += 1.0;
                if *fc >= 6.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame >= frame_count(t) - 1 {
                        *frame = 0;
                    }
                }
            } else {
                *fc = 0.0;
                *frame = frame_count(t) - 1;
            }
        }
        36 => {
            // `RedHatSkeletronAdjustmentsEnabled()` is `localAI[3] == 1` for 36 (NPC.cs 67534).
            if input.local_ai3 == 1.0 {
                *frame = 1;
            }
        }
        346 => {
            if ai0 == 1.0 {
                *facing = dir;
                *fc += 1.0;
                if *fc > 2.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 8 {
                    *frame = 6;
                }
                if *frame < 6 {
                    *frame = 6;
                }
                return true;
            }
            if vx == 0.0 {
                *fc = 0.0;
                return true;
            }
            *facing = dir;
            *fc += 1.0;
            *fc += f64::from(vx.abs() / 2.0);
            if *fc > 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame > 5 {
                *frame = 1;
            }
            if *frame < 1 {
                *frame = 1;
            }
        }
        655 => {
            if vy > 1.0 {
                *fc += 1.0;
                let num50 = 6.0;
                if *fc < num50 {
                    *frame = 4;
                    return true;
                }
                *frame = 5;
                if *fc >= num50 * 2.0 - 1.0 {
                    *fc = 0.0;
                }
            } else {
                if !(vx != 0.0 || vy != 0.0) {
                    return true;
                }
                *fc += 1.0;
                let k = |m: f64| 10.0 * m;
                if *fc < k(1.0) {
                    *frame = 0;
                } else if *fc < k(2.0) {
                    *frame = 1;
                } else if *fc < k(3.0) {
                    *frame = 2;
                } else if *fc < k(4.0) {
                    *frame = 3;
                } else if *fc < k(5.0) {
                    *frame = 2;
                } else {
                    *frame = 1;
                    if *fc >= k(6.0) - 1.0 {
                        *fc = 0.0;
                    }
                }
            }
        }
        315 => {
            if vy == 0.0 || input.wet {
                if vx < -1.0 {
                    *facing = -1;
                } else if vx > 1.0 {
                    *facing = 1;
                } else {
                    *facing = dir;
                }
            }
            if vy != 0.0 {
                *frame = 0;
                *fc = 0.0;
                return true;
            }
            *fc += f64::from(vx.abs());
            if *fc >= 8.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame > 10 {
                    *frame = 1;
                }
            }
        }
        518 => {
            if vy == 0.0 {
                if dir != 0 {
                    *facing = dir;
                }
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return true;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs() * 1f32);
                *fc += 1.0;
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 2;
                }
            } else {
                *frame = 1;
                *fc = 0.0;
            }
        }
        437 => {
            *fc += 1.0;
            if *fc >= 20.0 {
                *fc = 0.0;
            }
            let num5 = (*fc as i32 % 20) / 5;
            *frame = num5;
        }
        439 | 440 => {
            // Not a bestiary dummy: the cell by `localAI[2]` (NPC.cs 72962-73045).
            let num198 = input.local_ai2 as i32;
            let step = |fc: f64, base: i32| (fc as i32 / 5) + base;
            match num198 {
                0 | 1 | 2 => {
                    let (rest, base) = [(0, 4), (1, 10), (2, 7)][num198 as usize];
                    if *fc >= 15.0 {
                        *fc = 0.0;
                        *frame = rest;
                    } else if *frame != rest {
                        *frame = step(*fc, base);
                    }
                }
                10 | 11 | 12 | 13 => {
                    let base = match num198 {
                        10 => 4,
                        11 => 10,
                        12 => 7,
                        _ => 13,
                    };
                    if *fc >= 15.0 {
                        *fc = 0.0;
                    }
                    *frame = step(*fc, base);
                }
                _ => {}
            }
            *fc += 1.0;
        }
        371 | 372 | 373 => *frame = 1,
        370 => {
            if ai0 == 0.0 || ai0 == 5.0 {
                let num47 = if ai0 == 5.0 { 4.0 } else { 5.0 };
                *fc += 1.0;
                if *fc > num47 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame >= 6 {
                    *frame = 0;
                }
            }
            if ai0 == 1.0 || ai0 == 6.0 || ai0 == 2.0 || ai0 == 7.0 {
                *frame = if ai2 < 10.0 { 6 } else { 7 };
            }
            if ai0 == 3.0 || ai0 == 8.0 || ai0 == -1.0 {
                let num48 = 90f32;
                if ai2 < num48 - 30.0 || ai2 > num48 - 10.0 {
                    *fc += 1.0;
                    if *fc > 5.0 {
                        *fc = 0.0;
                        *frame += 1;
                    }
                    if *frame >= 6 {
                        *frame = 0;
                    }
                } else {
                    *frame = 6;
                    if ai2 > num48 - 20.0 && ai2 < num48 - 15.0 {
                        *frame = 7;
                    }
                }
            }
            if ai0 != 4.0 && ai0 != 9.0 {
                return true;
            }
            let num49 = 180f32;
            if ai2 < num49 - 60.0 || ai2 > num49 - 20.0 {
                *fc += 1.0;
                if *fc > 5.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame >= 6 {
                    *frame = 0;
                }
            } else {
                *frame = 6;
                if ai2 > num49 - 50.0 && ai2 < num49 - 25.0 {
                    *frame = 7;
                }
            }
        }
        393 => {
            let v = [(ai2 as f64).cos() as f32, (ai2 as f64).sin() as f32];
            let num132 = if v[1] > v[0].abs() * 2.0 {
                4
            } else if v[1] > v[0].abs() * 1.5 {
                if v[0] > 0.0 { 5 } else { 3 }
            } else if v[0].abs() > v[1] * 2.0 {
                if v[0] > 0.0 { 8 } else { 0 }
            } else if v[0].abs() > v[1] * 1.5 {
                if !(v[0] > 0.0) { 1 } else { 7 }
            } else if v[0] > 0.0 {
                6
            } else {
                2
            };
            *frame = num132;
            let (num133, num134) = (280f32, 140f32);
            let ai3 = input.ai3;
            if ai3 >= num133 && ai3 < num133 + num134 && ai3 as i32 % 6 <= 2 {
                *frame += 9;
            }
        }
        394 => {
            let mut num127 = input.ai3 as i32 - 300;
            if num127 >= 120 {
                num127 -= 120;
                *frame = if num127 >= 160 {
                    7 - (num127 - 160) / 5
                } else if num127 >= 20 {
                    num127 / 4 % 4
                } else {
                    4 + num127 / 5
                };
            } else {
                *frame = 4;
            }
        }
        395 => {
            let (num122, num123) = (20f32, 240f32);
            let flag8 = input.ai3 >= num122 && input.ai3 < num122 + num123;
            *fc += 1.0;
            if *fc >= 66.0 {
                *fc = 0.0;
            }
            if flag8 {
                *fc += 1.0;
                if *fc >= 54.0 || *fc < 36.0 {
                    *fc = 36.0;
                }
            }
            *frame = (*fc as i32 % 66) / 6;
        }
        392 => {
            let (num118, num119) = (20f32, 240f32);
            let flag7 = input.ai3 >= num118 && input.ai3 < num118 + num119;
            *fc += 1.0;
            if flag7 {
                *fc += 1.0;
            }
            if *fc >= 12.0 {
                *fc = 0.0;
            }
            *frame = (*fc as i32 % 12) / 3;
        }
        399 => {
            *fc = (*fc + 0.25) % 4.0 + if ai0 != 0.0 { 4.0 } else { 0.0 };
            *frame = *fc as i32;
        }
        // 73878: Golem's attached head, by `ai[0]` and `localAI[0]` (its eyes open: frame 1), at `ai[0] == 1` four frames down
        // while `localAI[1] == -1` and two while it is 1 (the side of the laser). Other `ai[0]` values keep the frame.
        246 => {
            let lai = input.extra.local_ai_pre;
            if ai0 == 0.0 {
                *frame = if lai[0] == 1.0 { 1 } else { 0 };
            } else if ai0 == 1.0 {
                *frame = if lai[0] == 1.0 { 1 } else { 0 };
                if lai[1] == -1.0 {
                    *frame += 4;
                }
                if lai[1] == 1.0 {
                    *frame += 2;
                }
            }
        }
        // 73910: Golem's free head: frame 1 while `localAI[0] == 1`, else 0; `frameCounter` counts 0-15 (its `Extra_106` cells).
        249 => {
            let lai = input.extra.local_ai_pre;
            *frame = if lai[0] == 1.0 { 1 } else { 0 };
            *fc += 1.0;
            if *fc >= 16.0 {
                *fc = 0.0;
            }
        }
        549 => {
            // `rotation = 0` too (the snapshot's rotation is drawn; 549's AI keeps it 0).
            *facing = 1;
            *fc += 1.0;
            if *fc >= 6.0 {
                *frame += 1;
                *fc = 0.0;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        101 => {
            *fc += 1.0;
            if *fc > 6.0 {
                *frame += 2;
                *fc = 0.0;
            }
            if *frame > 2 {
                *frame = 0;
            }
        }
        115 => {
            *fc += 1.0;
            if *fc < 3.0 {
                *frame = 0;
            } else if *fc < 6.0 {
                *frame = 1;
            } else if *fc < 12.0 {
                *frame = 2;
            } else if *fc < 15.0 {
                *frame = 1;
            }
            if *fc == 15.0 {
                *fc = 0.0;
            }
        }
        299 | 538 | 539 | 639 | 640 | 641 | 642 | 643 | 644 | 645 => {
            if vy == 0.0 {
                face(dir, facing);
                // `aiStyle == 3 && (turning)`: these types are aiStyle 7 (SetDefaults), so the branch never runs for them.
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return true;
                }
                *fc += f64::from(vx.abs() * 0.5);
                *fc += 1.0;
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n - 1 {
                    *frame = 1;
                }
            } else if vy < 0.0 {
                *fc = 0.0;
                *frame = 2;
            } else if vy > 0.0 {
                *fc = 0.0;
                *frame = 4;
            }
        }
        300 | 447 | 610 => {
            if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *fc += 1.0;
                    if *fc > 8.0 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                    if *frame > 1 {
                        *frame = 0;
                    }
                    return true;
                }
            }
            *fc += f64::from(vx.abs() * 0.5);
            *fc += 1.0;
            if *fc > 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 2;
            }
        }
        366 | 367 => {
            if vy == 0.0 {
                face(dir, facing);
            }
            if vx == 0.0 {
                *frame = 0;
                *fc = 0.0;
                return true;
            }
            *fc += f64::from(vx.abs() * 1.0);
            *fc += 1.0;
            if *fc > 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        5 | 6 | 173 => {
            *fc += 1.0;
            if *fc >= 8.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        94 => {
            *fc += 1.0;
            if *fc < 6.0 {
                *frame = 0;
            } else if *fc < 12.0 {
                *frame = 1;
            } else if *fc < 18.0 {
                *frame = 2;
            } else {
                *frame = 1;
                if *fc >= 23.0 {
                    *fc = 0.0;
                }
            }
        }
        29 | 32 | 45 | 172 | 281 | 282 | 283 | 284 | 285 | 286 | 693 => {
            if vy == 0.0 {
                face(dir, facing);
            }
            *frame = 0;
            if vy != 0.0 {
                *frame += 2;
            } else if ai1 > 0.0 {
                *frame += 1;
            }
            if t == 32 && input.local_ai3 == 1.0 {
                *frame += 3;
            }
        }
        24 => {
            if vy == 0.0 {
                *facing = dir;
            }
            let num121 = 5.0;
            if ai1 > 0.0 {
                if *frame < 4 || *frame > 9 {
                    *fc = 0.0;
                    *frame = 4;
                }
                *fc += 1.0;
                if *fc > num121 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame > 9 {
                    *frame = 9;
                }
            } else {
                *fc += 1.0;
                if *fc > num121 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame > 3 {
                    *frame = 0;
                }
            }
        }
        533 => {
            if vy == 0.0 && dir != 0 {
                *facing = dir;
            }
            *fc += 1.0;
            if *fc >= 48.0 {
                *fc = 0.0;
            }
            *frame = (*fc / 6.0) as i32;
            if ai1 > 0.0 {
                *frame += 8;
            }
        }
        490 => {
            // `rotation = velocity.X * 0.15f`: see `npc_frame::frame_rotation`.
            *fc += 1.0;
            if *fc > 6.0 {
                *fc = 0.0;
                *frame += 1;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        405 | 406 | 407 => {
            *fc += 1.0;
            if *fc >= if t == 407 { 6.0 } else { 4.0 } {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        472 => {
            // The `direction` and `rotation` writes are the simulation's (`frame_sim`, aiStyle 86 facing); the snapshot's
            // `direction` is the one after them.
            face(dir, facing);
            *fc += 1.0;
            if *fc > 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= 6 {
                *frame = 0;
            }
        }
        344 => {
            if vx == 0.0 {
                *fc += 1.0;
            } else {
                *fc += f64::from(1f32.max(vx.abs() * 0.75));
            }
            if *fc > 5.0 {
                *fc = 0.0;
                *frame += 1;
            }
            if *frame > 9 {
                *frame = 0;
            }
        }
        355 | 358 | 654 => {
            *facing = dir;
            *fc += 1.0;
            if *fc < 4.0 {
                *frame = 0;
            } else {
                *frame = 1;
                if *fc >= 7.0 {
                    *fc = 0.0;
                }
            }
            if input.local_ai2 <= 0.0 {
                *frame += 2;
            }
        }
        4 | 125 | 126 => {
            *fc += 1.0;
            if *fc < 7.0 {
                *frame = 0;
            } else if *fc < 14.0 {
                *frame = 1;
            } else if *fc < 21.0 {
                *frame = 2;
            } else {
                *fc = 0.0;
                *frame = 0;
            }
            if ai0 > 1.0 {
                *frame += 3;
            }
        }
        266 => {
            *fc += 1.0;
            if *fc > 6.0 {
                *fc = 0.0;
                *frame += 1;
            }
            if ai0 >= 0.0 && input.local_ai2 == 0.0 {
                if *frame > 3 {
                    *frame = 0;
                }
                return true;
            }
            if *frame < 4 {
                *frame = 4;
            }
            if *frame > 7 {
                *frame = 4;
            }
        }
        467 => {
            // `IsABestiaryIconDummy` is false for the layer's NPCs.
            *fc += 1.0;
            if ai0 == 1.0 {
                if *fc > 4.0 {
                    *fc = 0.0;
                    if *frame < 6 {
                        *frame += 1;
                        *fc = 0.0;
                    }
                }
                return true;
            }
            if *fc > 4.0 {
                *fc = 0.0;
                if *frame > 3 {
                    *frame = 3;
                }
                if *frame > 0 {
                    *frame -= 1;
                    *fc = 0.0;
                }
            }
        }
        477 => {
            *fc += f64::from(length(input.velocity) / 4.0);
            *fc += 1.0;
            if *fc >= 6.0 {
                *fc = 0.0;
                *frame += 1;
            }
            if *frame > 5 {
                *frame = 0;
            }
        }
        583 | 584 | 585 => {
            // `rotation = velocity.X * 0.1f`: see `npc_frame::frame_rotation`.
            *fc += 1.0;
            if *fc >= 4.0 {
                *frame += 1;
                *fc = 0.0;
                if *frame >= 4 {
                    *frame = 0;
                }
            }
        }
        375 => {
            *fc += 1.0;
            if *fc > 4.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= 4 {
                    *frame = 0;
                }
            }
        }
        352 => {
            *fc += 1.0;
            if *fc > 3.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame > 5 {
                *frame = 0;
            }
        }
        289 => {
            *fc += 1.0;
            if *fc < 4.0 {
                *frame = 0;
            } else if *fc < 8.0 {
                *frame = 1;
            } else {
                *frame = 2;
                *fc = 0.0;
            }
            if input.ai3 == 1.0 {
                *frame += 3;
            }
        }
        288 | 34 => {
            *fc += 1.0;
            if *fc >= if t == 34 { 4.0 } else { 6.0 } {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        72 => {
            *fc += 1.0;
            if *fc >= 3.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        83 | 84 | 179 => {
            if ai0 == 2.0 {
                *fc = 0.0;
                *frame = 0;
                return true;
            }
            *fc += 1.0;
            if *fc >= 4.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        // The wet group (plan 69, 7c part 5): the blocks that read `wet` (the snapshot's `SNAP_STATUS_WET`).
        // 363, 365, 609 (NPC.cs 74719) and 603 (74789); their `rotation` writes are in `frame_rotation`.
        363 | 365 | 609 | 603 => {
            *facing = dir;
            if input.wet {
                *fc += 1.0;
                if *fc >= 8.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 2 {
                    *frame = 1;
                }
                if *frame < 1 {
                    *frame = 1;
                }
            } else if vx == 0.0 && vy == 0.0 {
                *frame = 1;
                *fc = 0.0;
            } else {
                *fc += 1.0;
                if *fc >= 4.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 11;
                }
                if *frame < 11 {
                    *frame = 11;
                }
            }
        }
        // 157 (NPC.cs 75081).
        157 => {
            *facing = dir;
            *fc += 1.0;
            if !input.wet {
                *fc += 1.0;
            }
            let num52 = 5.0;
            *frame = if *fc < num52 {
                0
            } else if *fc < num52 * 2.0 {
                1
            } else if *fc < num52 * 3.0 {
                2
            } else if *fc < num52 * 4.0 {
                1
            } else if *fc < num52 * 5.0 {
                3
            } else if *fc < num52 * 6.0 {
                4
            } else if *fc < num52 * 7.0 {
                5
            } else if *fc < num52 * 8.0 {
                4
            } else {
                *fc = 0.0;
                *frame
            };
        }
        // 55, 57, 58, 102, 241, 465, 592, 607 (NPC.cs 75128).
        55 | 57 | 58 | 102 | 241 | 465 | 592 | 607 => {
            *facing = dir;
            *fc += 1.0;
            if input.wet {
                if *fc < 6.0 {
                    *frame = 0;
                } else if *fc < 12.0 {
                    *frame = 1;
                } else if *fc < 18.0 {
                    *frame = 2;
                } else if *fc < 24.0 {
                    *frame = 3;
                } else {
                    *fc = 0.0;
                }
            } else if *fc < 6.0 {
                *frame = 4;
            } else if *fc < 12.0 {
                *frame = 5;
            } else {
                *fc = 0.0;
            }
        }
        // 615 (NPC.cs 75174).
        615 => {
            *facing = dir;
            if !input.wet && ai2 == 1.0 {
                *frame = 4;
                return true;
            }
            if !input.wet {
                *fc += 1.0;
            }
            *fc += 1.0;
            if *fc >= f64::from(7 * (n - 1)) {
                *fc = 0.0;
            }
            *frame = (*fc / 7.0) as i32;
        }
        // 688 (NPC.cs 75191).
        688 => {
            *facing = dir;
            if ai2 == 1.0 {
                if *frame != 5 {
                    *fc += 1.0;
                    if *fc >= 6.0 {
                        *fc = 0.0;
                        *frame += 1;
                    }
                }
                if *frame < 4 || *frame > 5 {
                    *frame = 4;
                }
            } else if !input.wet {
                *fc += 1.0;
                if *fc >= 12.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame < 4 || *frame > 5 {
                    *frame = 4;
                }
            } else {
                *fc += 1.0;
                if *fc >= 8.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame > 3 {
                    *frame = 0;
                }
            }
        }
        // 65 (NPC.cs 75601): only the wet swim changes the frame.
        65 => {
            *facing = dir;
            *fc += 1.0;
            if input.wet {
                if *fc < 6.0 {
                    *frame = 0;
                } else if *fc < 12.0 {
                    *frame = 1;
                } else if *fc < 18.0 {
                    *frame = 2;
                } else if *fc < 24.0 {
                    *frame = 3;
                } else {
                    *fc = 0.0;
                }
            }
        }
        // 692 (NPC.cs 75640); not the bestiary dummy.
        692 => {
            *facing = -dir;
            let num35 = n / 2;
            let num36 = *frame;
            let mut num37 = num36 % num35;
            let flag3 = ai0 == 0.0;
            let num38 = if flag3 { 5.0 } else { 7.0 };
            if input.wet {
                *fc += 1.0;
                if *fc >= num38 {
                    num37 += 1;
                    if num37 >= num35 {
                        num37 = 0;
                    }
                    *fc = 0.0;
                }
            } else {
                let num39 = if vy > 0.0 {
                    7
                } else if vy < 0.0 {
                    3
                } else {
                    1
                };
                if num37 != num39 {
                    *fc += 1.0;
                    if *fc >= 4.0 {
                        if num37 < num39 {
                            num37 += 1;
                        } else if num37 > num39 {
                            num37 -= 1;
                        }
                        if num37 == num35 {
                            num37 = num39;
                        }
                        *fc = 0.0;
                    }
                }
            }
            if flag3 {
                num37 += num35;
            }
            if num37 != num36 {
                *frame = num37;
            }
        }
        // 461 (NPC.cs 76266). Its `direction` (in water) and `rotation` are `frame_sim`'s; the wet branch's facing comes from the
        // velocity as vanilla's `direction` write gives it (the snapshot's `direction` is already that value).
        461 => {
            if input.wet {
                let mut d = dir;
                if vx < 0.0 {
                    d = -1;
                }
                if vx > 0.0 {
                    d = 1;
                }
                *facing = d;
                *fc += f64::from(length(input.velocity).abs());
                *fc += 1.0;
                if *fc > 8.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 20 {
                    *frame = 16;
                } else if *frame < 16 {
                    *frame = 19;
                }
                return true;
            }
            if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return true;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs() * 2.0);
                *fc += 1.0;
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 15 {
                    *frame = 2;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        // 586 (NPC.cs 76362); `direction` in water is `frame_sim`'s, as for 461.
        586 => {
            if input.wet {
                let mut d = dir;
                if vx < 0.0 {
                    d = -1;
                }
                if vx > 0.0 {
                    d = 1;
                }
                *facing = d;
                *fc += f64::from(length(input.velocity).abs());
                *fc += 1.0;
                if *fc > 60.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 1 || *frame < 0 {
                    *frame = 0;
                }
                return true;
            }
            if vy == 0.0 {
                *facing = dir;
            }
            if vx == 0.0 {
                *frame = 1;
                *fc = 0.0;
                return true;
            }
            *fc += f64::from(vx.abs() * 1.0);
            *fc += 0.5;
            if *fc > 8.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        // 361, 445, 687 (NPC.cs 77569).
        361 | 445 | 687 => {
            *facing = dir;
            if input.wet {
                *fc = 0.0;
                *frame = if vx > 0.25 || vx < -0.25 {
                    10
                } else if vx > 0.15 || vx < -0.15 {
                    11
                } else {
                    12
                };
            } else if vy == 0.0 {
                if vx == 0.0 {
                    *fc += 1.0;
                    if *fc > 6.0 {
                        *fc = 0.0;
                        *frame += 1;
                    }
                    if *frame > 5 {
                        *frame = 0;
                    }
                    return true;
                }
                *fc += 1.0;
                let num199 = 6.0;
                if *fc < num199 {
                    *frame = 0;
                    return true;
                }
                if *fc < num199 * 2.0 {
                    *frame = 6;
                    return true;
                }
                if *fc < num199 * 3.0 {
                    *frame = 8;
                    return true;
                }
                *frame = 9;
                if *fc >= num199 * 4.0 - 1.0 {
                    *fc = 0.0;
                }
            } else if vy > 0.0 {
                *frame = 9;
            } else {
                *frame = 8;
            }
        }
        // 616, 617 (NPC.cs 77637).
        616 | 617 => {
            let num195 = 8.0;
            let num196 = if vx == 0.0 { 10.0 } else { 5.0 };
            *facing = dir;
            if input.wet {
                *fc += 1.0;
                if *fc > num196 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame > 13 {
                        *frame = 8;
                    }
                }
                return true;
            }
            *fc += 1.0;
            if *fc > num195 {
                *fc = 0.0;
                *frame += 1;
                if *frame > 7 {
                    *frame = 0;
                }
            }
            if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
            }
            if vy != 0.0 {
                *fc = 0.0;
                *frame = 8;
            }
        }
        // 625 (NPC.cs 77683).
        625 => {
            let num186 = 7.0;
            let num187 = if vx == 0.0 { 8.0 } else { 4.0 };
            *facing = dir;
            if input.wet {
                if *frame < 6 {
                    *frame = 6;
                }
                *fc += 1.0;
                if *fc > num187 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame > 11 {
                        *frame = 6;
                    }
                }
                return true;
            }
            if *frame > 5 {
                *frame = 0;
            }
            *fc += 1.0;
            if *fc > num186 {
                *fc = 0.0;
                *frame += 1;
                if *frame > 5 {
                    *frame = 0;
                }
            }
            if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
            }
        }
        // 626, 627 (NPC.cs 77731); not the bestiary dummy. Their facing follows the velocity (`flyer_turns`).
        626 | 627 => {
            if vx != 0.0 {
                *facing = if vx < 0.0 { -1 } else { 1 };
            }
            let len = length(input.velocity);
            *frame = if !input.wet {
                0
            } else if len > 0.15 {
                3
            } else if len > 0.05 {
                2
            } else if len > 0.025 {
                1
            } else {
                0
            };
        }
        // The DD2 ground troops (plan 69, 7c part 5; NPC.cs 67899-68760). The walk tail is `dd2_walk`.
        552 | 553 | 554 => {
            if ai0 > 0.0 {
                *facing = dir;
                if *frame < 10 || *frame > 13 || ai1 == 29.0 {
                    *frame = 10;
                    *fc = 0.0;
                }
                *fc += 1.0;
                if *fc >= 6.0 && *frame < 13 {
                    *fc = 0.0;
                    *frame += 1;
                }
                return true;
            }
            dd2_walk(vx, vy, dir, fc, frame, facing, 8, 9, 64.0, 0);
        }
        561 | 562 | 563 => {
            if ai1 > 0.0 && ai0 > 0.0 {
                *facing = dir;
                if *frame < 10 || *frame > 13 || ai1 == 89.0 {
                    *frame = 10;
                    *fc = 0.0;
                }
                *fc += 1.0;
                if *fc >= 6.0 && *frame < 13 {
                    *fc = 0.0;
                    *frame += 1;
                }
                return true;
            }
            dd2_walk(vx, vy, dir, fc, frame, facing, 8, 9, 64.0, 0);
        }
        555 | 556 | 557 => {
            if ai1 > 0.0 && ai0 > 0.0 {
                *facing = dir;
                if *frame < 10 || *frame > 16 || ai1 == 41.0 {
                    *frame = 10;
                    *fc = 0.0;
                }
                *fc += 1.0;
                if *fc >= 6.0 && *frame < 16 {
                    *fc = 0.0;
                    *frame += 1;
                }
                return true;
            }
            dd2_walk(vx, vy, dir, fc, frame, facing, 1, 0, 64.0, 2);
        }
        570 | 571 => {
            if ai1 > 0.0 && ai0 > 0.0 {
                *facing = dir;
                if *frame < 10 || *frame > 15 || ai1 == 59.0 {
                    *frame = 10;
                    *fc = 0.0;
                }
                let num190 = if *frame == 14 { 35.0 } else { 5.0 };
                *fc += 1.0;
                if *fc >= num190 && *frame < 15 {
                    *fc = 0.0;
                    *frame += 1;
                }
                return true;
            }
            // `(int)(frameCounter / 8.0 + 2.0)`: the same as `(int)(frameCounter / 8.0) + 2` for the counter's range [0, 64).
            dd2_walk(vx, vy, dir, fc, frame, facing, 1, 9, 64.0, 2);
        }
        572 | 573 => {
            if ai0 > 0.0 && ai1 == 0.0 {
                *facing = dir;
                if *frame != 8 || *fc > 2.0 {
                    *frame = 8;
                    *fc = 0.0;
                }
                if *fc == 0.0 {
                    *fc = 1.0;
                    // `EmoteBubble.NewBubble(3, new WorldUIAnchor(this), 60)`.
                    if let Some(fx) = fx {
                        fx.emote = Some((3, 60));
                    }
                }
                return true;
            }
            if ai1 == 1.0 {
                dd2_walk(vx, vy, dir, fc, frame, facing, 17, 8, 64.0, 8);
                return true;
            }
            dd2_walk(vx, vy, dir, fc, frame, facing, 16, 0, 64.0, 0);
        }
        568 | 569 => {
            if ai0 > 0.0 {
                let mut num157 = *frame;
                *facing = dir;
                if !(5..=16).contains(&num157) {
                    *fc = 0.0;
                }
                num157 = 7;
                *fc += 1.0;
                // The cascade of `frameCounter >= 5 * k` for k = 1..27 (NPC.cs 67911-68100).
                const STEPS: [i32; 27] = [8, 9, 10, 7, 8, 9, 10, 7, 8, 9, 10, 7, 8, 9, 10, 7, 8, 9, 10, 7, 8, 9, 10, 11, 12, 13, 14];
                for (k, f) in STEPS.iter().enumerate() {
                    if *fc >= f64::from(5 * (k as i32 + 1)) {
                        num157 = *f;
                    }
                }
                if *fc >= 270.0 {
                    num157 = 14;
                    *fc -= 10.0;
                }
                *frame = num157;
                return true;
            }
            dd2_walk(vx, vy, dir, fc, frame, facing, 4, 6, 56.0, 0);
        }
        // 578 (NPC.cs 68752); its `rotation` is in `frame_rotation`.
        578 => {
            *fc += 1.0;
            if *fc >= 4.0 {
                *frame += 1;
                *fc = 0.0;
                if *frame >= 4 {
                    *frame = 0;
                }
            }
        }
        // 542-545 (NPC.cs 75627).
        542 | 543 | 544 | 545 => {
            *facing = dir;
            *fc += 1.0;
            if *fc >= 16.0 {
                *fc = 0.0;
            }
            *frame = (*fc / 4.0) as i32;
        }
        // 581 (NPC.cs 71019).
        581 => {
            if (vx > 0.0 && dir > 0) || (vx < 0.0 && dir < 0) {
                *facing = dir;
            }
            *fc += 1.0;
            if *fc >= 3.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        // 541 (NPC.cs 70648, shared with 415).
        541 => {
            if ai0 > 0.0 {
                let num138 = ai0;
                *frame = if num138 < 6.0 {
                    4
                } else if num138 < 105.0 {
                    (num138 / 8.0 % 4.0 + 5.0) as i32
                } else if num138 < 114.0 {
                    9
                } else if num138 < 135.0 {
                    ((num138 - 99.0 - 15.0) / 7.0 + 10.0) as i32
                } else {
                    1
                };
            } else {
                *fc = *fc + f64::from(length(input.velocity) * 0.1) + 1.0;
                if *fc >= 8.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= 4 {
                    *frame = 0;
                }
            }
        }
        // 129, 130 (NPC.cs 75486, 75502): facing from `direction` on the ground, a frame every 2 (8) ticks.
        129 | 130 => {
            if vy == 0.0 {
                *facing = dir;
            }
            *fc += 1.0;
            if *fc >= if t == 129 { 2.0 } else { 8.0 } {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        // 618 (NPC.cs 67874).
        618 => {
            *fc += 1.0;
            if *fc >= 5.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        // 521 (NPC.cs 73048): `direction` and `rotation` are `frame_sim`'s; `spriteDirection` follows the same `direction`.
        521 => {
            *facing = if vx < 0.0 { -1 } else { 1 };
            *fc += 1.0;
            if *fc >= 5.0 {
                *frame += 1;
                *fc = 0.0;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        // 523 (NPC.cs 73072).
        523 => {
            *fc += 1.0;
            if *fc >= 6.0 {
                *frame += 1;
                *fc = 0.0;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        // 558-560 (NPC.cs 68715); their `rotation` is in `npc_frame::frame_rotation`.
        558 | 559 | 560 => {
            if vx > 0.0 {
                *facing = 1;
            }
            if vx < 0.0 {
                *facing = -1;
            }
            if ai0 == 2.0 {
                *frame = 4;
            } else {
                *fc += 1.0;
                if *fc >= 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                    if *frame >= 4 {
                        *frame = 0;
                    }
                }
            }
        }
        // 574, 575 (NPC.cs 68764). `rotation` turns towards the velocity by 0.02 a tick (`AngleTowards`): kept in the state.
        // The ticks that spawn dust (the 8 at frame 9 and the `Main.rand` pairs after it, at `oldPos[3]`) set
        // `FrameEffects::flame` and return `false` (the sweep cannot compare them).
        574 | 575 => {
            let mut f = *frame;
            let mut c = *fc;
            let mut dust = false;
            let mut burst = false;
            if ai0 != 0.0 {
                if f < 2 {
                    f = 2;
                    c = 0.0;
                }
                let num189 = if f >= 5 { 8.0 } else { 4.0 };
                c += 1.0;
                if c >= num189 && f < 9 {
                    c = 0.0;
                    f += 1;
                    burst = f == 9;
                }
                dust = burst || (f >= 9 && ai0 < 3.0);
            } else {
                c += 1.0;
                if c >= 6.0 {
                    f += 1;
                    c = 0.0;
                    if f >= 2 {
                        f = 0;
                    }
                }
            }
            if vx > 0.0 {
                *facing = 1;
            }
            if vx < 0.0 {
                *facing = -1;
            }
            let mut num188 = to_rotation(input.velocity);
            if vx < 0.0 {
                num188 += std::f32::consts::PI;
            }
            *rotation = angle_towards(*rotation, num188, 0.02);
            *frame = f;
            *fc = c;
            if dust {
                // `vector4 = Center + new Vector2(56 * spriteDirection, -30).RotatedBy(rotation)`.
                let (cos, sin) = ((*rotation as f64).cos() as f32, (*rotation as f64).sin() as f32);
                let v = [(56 * *facing) as f32, -30f32];
                let offset = [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos];
                let pair_max = (f >= 9 && ai0 < 3.0).then(|| {
                    if c > 600.0 {
                        1
                    } else if c > 300.0 {
                        2
                    } else if c > 180.0 {
                        3
                    } else if c > 60.0 {
                        4
                    } else {
                        5
                    }
                });
                if let Some(fx) = fx {
                    fx.flame = Some(crate::npc_frame::FlameDust { offset, burst, pair_max });
                }
                // The probe counts only dust 139-142 and 216, and the pairs draw from the presentation's own stream: these
                // ticks are not compared (reported as not handled).
                return false;
            }
        }
        // 620 (NPC.cs 69301). `direction` in water and every `rotation` write are `frame_sim`'s; the wet facing comes from the
        // velocity, as for 461.
        620 => {
            if ai1 > 0.0 && ai0 > 0.0 {
                *facing = dir;
                if *frame < 14 || *frame > 20 || ai1 == 59.0 {
                    *frame = 14;
                    *fc = 0.0;
                }
                let num44 = if *frame == 17 || *frame == 16 { 3.0 } else { 5.0 };
                *fc += 1.0;
                if *fc >= num44 && *frame < 20 {
                    *fc = 0.0;
                    *frame += 1;
                    if ai1 > 0.0 && *frame == 18 {
                        *frame = 16;
                    }
                }
                return true;
            }
            if input.wet {
                let mut d = dir;
                if vx < 0.0 {
                    d = -1;
                }
                if vx > 0.0 {
                    d = 1;
                }
                *facing = d;
                *fc += f64::from(length(input.velocity).abs());
                *fc += 1.0;
                if *fc > 8.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 13 {
                    *frame = 8;
                } else if *frame < 8 {
                    *frame = 13;
                }
                return true;
            }
            if vy == 0.0 {
                face(dir, facing);
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return true;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs());
                *fc += 1.0;
                if *fc > 9.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 7 {
                    *frame = 2;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        // 564, 565 (NPC.cs 68876). `frame.Y` is a raw cell index here (the draw cuts a 5 x 9 sheet from it), not
        // `frame.Y / frame.Height`; `frame.Width` and `frame.Height` are 80 (read by nothing the port draws).
        564 | 565 => {
            // The three attack cascades: `frameCounter >= step * k` for k = 1.., each setting the listed cell; the last one
            // also clears the counter.
            const A0: [i32; 14] = [6, 7, 5, 6, 7, 5, 6, 7, 8, 9, 10, 11, 12, 5];
            const A1: [i32; 16] = [14, 15, 16, 17, 18, 19, 20, 18, 19, 20, 21, 22, 23, 24, 25, 14];
            const A2: [i32; 23] = [27, 28, 29, 26, 27, 28, 29, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 26];
            let cascade = |fc: &mut f64, y3: &mut i32, lo: i32, hi: i32, step: f64, cells: &[i32]| {
                if *y3 < lo || *y3 > hi {
                    *fc = 0.0;
                }
                *y3 = lo;
                *fc += 1.0;
                for (k, c) in cells.iter().enumerate() {
                    if *fc >= step * (k as f64 + 1.0) {
                        *y3 = *c;
                        if k == cells.len() - 1 {
                            *fc = 0.0;
                        }
                    }
                }
            };
            let mut y3 = *frame;
            if ai0 > 0.0 && ai1 == 0.0 {
                *facing = dir;
                cascade(fc, &mut y3, 5, 13, 7.0, &A0);
            } else if ai0 > 0.0 && ai1 == 1.0 {
                *facing = dir;
                cascade(fc, &mut y3, 13, 25, 8.0, &A1);
            } else if ai0 > 0.0 && ai1 == 2.0 {
                *facing = dir;
                cascade(fc, &mut y3, 26, 40, 8.0, &A2);
            } else {
                *fc = *fc + f64::from(length(input.velocity) * 0.1) + 1.0;
                if *fc >= 40.0 || *fc < 0.0 {
                    *fc = 0.0;
                }
                y3 = (*fc / 8.0) as i32;
            }
            *frame = y3;
        }
        // 325 (Mourning Wood, NPC.cs 73436): frames 0-4 standing, 5-9 moving, one step every 5 ticks.
        325 => {
            if vx == 0.0 {
                *fc += 1.0;
                if *fc > 4.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame > 4 {
                    *frame = 0;
                }
                return true;
            }
            *fc += 1.0;
            if *fc > 4.0 {
                *fc = 0.0;
                *frame += 1;
            }
            if *frame < 5 {
                *frame = 5;
            }
            if *frame > 9 {
                *frame = 5;
            }
        }
        // 327 (Pumpking, NPC.cs 73241): the counter runs up or down towards the `ai[3]` pose's frames; past 6 one frame on,
        // below 0 one frame back, wrapping over the 12 frames.
        327 => {
            let ai3 = input.ai3;
            if ai3 == 0.0 {
                if *frame > 5 {
                    *fc += 1.0;
                } else if *frame > 0 {
                    *fc -= 1.0;
                }
            } else if ai3 == 1.0 {
                if *frame > 10 {
                    *fc += 1.0;
                } else if *frame > 4 {
                    *fc -= 1.0;
                } else if *frame < 4 {
                    *fc += 1.0;
                }
            } else if ai3 == 2.0 {
                if *frame < 2 {
                    *fc -= 1.0;
                } else if *frame > 8 {
                    *fc -= 1.0;
                } else if *frame < 8 {
                    *fc += 1.0;
                }
            }
            if *fc > 6.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame > 11 {
                    *frame = 0;
                }
            }
            if *fc < 0.0 {
                *fc = 6.0;
                *frame -= 1;
                if *frame < 0 {
                    *frame = 11;
                }
            }
        }
        // 594 (the windy balloon, NPC.cs 68871): `frame.Y` is `(int)ai[2]`, a raw column of the 8-column sheet (the draw cuts
        // `Frame(8, 1, frame.Y)`), and it always faces right. `frame.Width = 32` is read by nothing the port draws.
        594 => {
            *facing = 1;
            *frame = ai2 as i32;
        }
        // 696 (NPC.cs 67591): `frame.Y` is a raw cell of the 6 x 27 sheet (column `frame.Y / 9`, row `frame.Y % 9`): 0-7
        // for `ai[0] == 1` every 4 ticks, 45-52 for `ai[0] == 2` every 4 ticks, else 9-16 every 10 ticks.
        696 => {
            let (lo, hi, step) = if ai0 == 1.0 { (0, 8, 4.0) } else if ai0 == 2.0 { (45, 53, 4.0) } else { (9, 17, 10.0) };
            if *frame < lo || *frame >= hi {
                *frame = lo;
            }
            *fc += 1.0;
            if *fc >= step {
                *fc = 0.0;
                *frame += 1;
                if *frame >= hi {
                    *frame = lo;
                }
            }
        }
        _ => return false,
    }
    true
}

/// The snapshot-data singles (plan 69, 7c part 5): blocks of pristine `NPC.cs` `FindFrame` that read state the frame input
/// did not carry before snapshot version 9 (`localAI` on entry, `life`, `Main.WindForVisuals`, `NPC.IsMechQueenUp`) or draw
/// `Main.rand`. Ported literally in index units. Their `rotation` and `localAI` writes are the simulation's (its `FindFrame`
/// runs on the server; the snapshot carries the results, and the draw reads the snapshot's `rotation`), so only the frame,
/// `frameCounter`, `spriteDirection` and the dust are made here. `Main.rand` is the presentation stream `rng`. Returns `None`
/// for the other types.
fn snapshot_data_case(input: &FrameInput, state: &mut FrameState, n: i32, fx: Option<&mut FrameEffects>, rng: Option<&mut UnifiedRandom>) -> Option<bool> {
    let t = input.npc_type;
    let (vx, vy) = (input.velocity[0], input.velocity[1]);
    let dir = input.direction;
    let pre = input.extra.local_ai_pre;
    let mut fallback = UnifiedRandom::new(0);
    let rng: &mut UnifiedRandom = match rng {
        Some(r) => r,
        None => &mut fallback,
    };
    let mut dust: Option<FrameDust> = None;
    let fc = &mut state.frame_counter;
    let frame = &mut state.frame;
    let facing = &mut state.sprite_direction;
    let face_vx = |facing: &mut i32| {
        if vx > 0.0 {
            *facing = 1;
        }
        if vx < 0.0 {
            *facing = -1;
        }
    };
    let own = |kind: i32, speed: [f32; 2], alpha: i32, scale: f32| FrameDust { offset: [0.0, 0.0], size: None, kind, speed, alpha, scale, no_gravity: true, no_light: false, slow: 1.0, count: 1 };
    match t {
        // NPC.cs 75038: 116 (rotation from the velocity is the simulation's).
        116 => {
            face_vx(facing);
            *fc += 1.0;
            if *fc >= 5.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        // 75008: 133, two frames on 8 ticks, the second pair below half life.
        133 => {
            face_vx(facing);
            *fc += 1.0;
            *frame = if *fc >= 8.0 { 1 } else { 0 };
            if *fc >= 16.0 {
                *frame = 0;
                *fc = 0.0;
            }
            if f64::from(input.extra.life) < f64::from(input.extra.life_max) * 0.5 {
                *frame += 2;
            }
        }
        // 75710: 224, 587.
        224 | 587 => {
            face_vx(facing);
            *fc += 1.0;
            if *fc >= 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= 4 {
                *frame = 0;
            }
        }
        // 76834, 76874: 230, 593 (the same block).
        230 | 593 => {
            if vy == 0.0 {
                if dir == 1 {
                    *facing = 1;
                }
                if dir == -1 {
                    *facing = -1;
                }
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return Some(true);
                }
                *fc += f64::from(vx.abs() * 2.0);
                *fc += 1.0;
                if *fc > 10.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 0;
                }
            } else {
                *fc = 0.0;
                *frame = 0;
            }
        }
        // 76117: 483, frames 13-21 at `ai[0] == -1`, else 0-11.
        483 => {
            *fc += 1.0;
            if *fc > 4.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if input.ai0 == -1.0 {
                if *frame > 21 {
                    *frame = 21;
                } else if *frame < 13 {
                    *frame = 13;
                }
            } else if *frame > 11 {
                *frame = 0;
            }
        }
        // 75733: 150 and 151 in the 152 block, with their dust (151: kind 6 every call; 150: kind 67 one in ten).
        150 | 151 => {
            if t == 151 {
                dust = Some(own(6, [vx * 0.2, vy * 0.2], 100, 2.0));
            }
            if t == 150 && rng.next_max(10) == 0 {
                dust = Some(FrameDust { no_light: true, slow: 0.2, ..own(67, [vx * 0.5, vy * 0.5], 90, 1.5) });
            }
            face_vx(facing);
            *fc += 1.0;
            if *fc >= 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= 4 {
                *frame = 0;
            }
        }
        // 75774: 60 and 634 in the bat block (one frame fewer), with their dust (60: kind 6 every call; 634: kind 165 one in ten).
        60 | 634 => {
            if t == 60 {
                dust = Some(own(6, [vx * 0.2, vy * 0.2], 100, 2.0));
            }
            if t == 634 && rng.next_max(10) == 0 {
                dust = Some(FrameDust { slow: 0.1, ..own(165, [vx, vy], 50, 1.0) });
            }
            face_vx(facing);
            *fc += 1.0;
            if *fc >= 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n - 1 {
                *frame = 0;
            }
        }
        // 73503: 262, frames 0-3 above half life, else 4-7 (integer `lifeMax / 2`).
        262 => {
            *fc += 1.0;
            if *fc > 6.0 {
                *fc = 0.0;
                *frame += 1;
            }
            if input.extra.life > input.extra.life_max / 2 {
                if *frame > 3 {
                    *frame = 0;
                }
                return Some(true);
            }
            if *frame < 4 {
                *frame = 4;
            }
            if *frame > 7 {
                *frame = 4;
            }
        }
        // 73719: 357, 448, 484, 606. The tile and slope reads set `rotation` and `localAI[0]` only (the simulation's).
        357 | 448 | 484 | 606 => {
            if vy == 0.0 {
                if vx == 0.0 {
                    *frame = 1;
                    *fc = 0.0;
                } else {
                    *fc += 1.0;
                    if *fc > 12.0 {
                        *fc = 0.0;
                        *frame += 1;
                        if *frame > 1 {
                            *frame = 0;
                        }
                    }
                }
            } else {
                *frame = 1;
            }
        }
        // 73775: 485-487 (the same, with their own walk; the tile reads as above).
        485..=487 => {
            *facing = dir;
            if vy == 0.0 {
                if vx == 0.0 {
                    *frame = 1;
                    *fc = 0.0;
                } else {
                    *fc += f64::from((vx * 5.0).abs());
                    if *fc > 10.0 {
                        *fc = 0.0;
                        *frame += 1;
                        if *frame > 3 {
                            *frame = 0;
                        }
                    }
                }
            } else {
                *frame = 1;
            }
        }
        // 72038: 374.
        374 => {
            if vy == 0.0 {
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return Some(true);
                }
                *fc += 1.0;
                if *fc > 6.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame >= 4 {
                        *frame = 1;
                    }
                }
                return Some(true);
            }
            *fc += 1.0;
            if *fc > 3.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= 4 {
                    *frame = 1;
                }
            }
        }
        // 78154: 694, by `ai[3]` (and `ai[2]` at 2).
        694 => {
            let mut num3 = *frame;
            let ai3 = input.ai3;
            if ai3 == 3.0 {
                num3 = 0;
                *fc = 0.0;
            } else if ai3 == 4.0 {
                *fc += 1.0;
                if *fc >= 5.0 {
                    *fc = 0.0;
                    num3 += 1;
                    if num3 > 16 {
                        num3 = 16;
                    }
                }
            } else if ai3 == 2.0 {
                let num4 = input.ai2;
                if num4 == 0.0 {
                    num3 = 17;
                }
                if !(17..=23).contains(&num3) {
                    num3 = 17;
                }
                *fc += 1.0;
                if *fc >= 5.0 {
                    *fc = 0.0;
                    num3 += 1;
                    if num4 < 40.0 && num3 > 19 {
                        num3 = 19;
                    }
                    if num3 > 23 {
                        num3 = 23;
                    }
                }
            } else if ai3 == 1.0 {
                if !(24..=29).contains(&num3) {
                    num3 = 24;
                }
                *fc += 1.0;
                if *fc >= 5.0 {
                    *fc = 0.0;
                    num3 += 1;
                    if num3 > 29 {
                        num3 = 29;
                    }
                }
            } else {
                if !(17..=23).contains(&num3) {
                    num3 = 17;
                }
                *fc += 1.0;
                if *fc >= 6.0 {
                    *fc = 0.0;
                    num3 = match num3 {
                        17 => 22,
                        22 => 23,
                        _ => 17,
                    };
                }
                if num3 >= n {
                    num3 = 0;
                }
            }
            *frame = num3;
        }
        // 78054: 628, facing against `Main.WindForVisuals`; the sway speeds up with it.
        628 => {
            let wind = input.extra.wind;
            *facing = if wind > 0.0 { -1 } else { 1 };
            let step = f64::from(1.0f32 + 0.5f32 * wind.abs());
            if input.ai0 == 0.0 {
                let mut num23 = *frame;
                if num23 == 6 {
                    *fc += step;
                    if *fc > 8.0 {
                        *fc -= 8.0;
                        *frame = 0;
                    }
                    return Some(true);
                }
                if num23 > 5 {
                    *frame = 6;
                    *fc = 0.0;
                    return Some(true);
                }
                *fc += step;
                if *fc > 8.0 {
                    *fc -= 8.0;
                    num23 += 1;
                    if num23 > 5 {
                        num23 = 0;
                    }
                    *frame = num23;
                }
            } else if pre[0] == 0.0 {
                *fc += 1.0;
                if *fc <= 4.0 {
                    return Some(true);
                }
                *fc = 0.0;
                let mut num25 = *frame;
                if num25 == 6 {
                    num25 = 7;
                } else if num25 < 7 {
                    num25 = 6;
                } else {
                    num25 += 1;
                    if num25 > 10 {
                        num25 = 7;
                    }
                }
                *frame = num25;
            } else if pre[0] == 1.0 {
                // `(int)MathHelper.Lerp(7f, 20f, (float)frameCounter / 80f)`.
                let amount = (*fc as f32) / 80.0;
                let mut num26 = (7.0f32 + (20.0f32 - 7.0f32) * amount) as i32;
                if num26 > 19 {
                    num26 = 19;
                }
                if num26 > 16 {
                    num26 -= 9;
                }
                *fc += 1.0;
                if *fc > 80.0 {
                    *fc = 0.0;
                }
                *frame = num26;
            }
        }
        // 74628: 611, 689 (the owls): the idle blinks and turns draw `Main.rand`.
        611 | 689 => {
            *facing = -dir;
            if vx == 0.0 && vy == 0.0 {
                if *frame < 0 || *frame >= 8 {
                    *frame = 0;
                }
                if (*fc as i32) % 40 != 0 || rng.next_max(80) == 0 {
                    *fc += 1.0;
                }
                if (*fc + 1.0) % 40.0 == 39.0 {
                    *fc = f64::from(40 * rng.next_max(3));
                }
                let mut num115 = (*fc as i32) % 40 / 10;
                let num116 = (*fc as i32) / 40;
                let mut num117 = 0;
                match num116 {
                    0 => {
                        if num115 == 3 {
                            num115 = 1;
                        }
                        num117 = num115;
                    }
                    1 => {
                        if num115 == 3 {
                            num115 = 1;
                        }
                        num117 = 0;
                        if num115 != 0 {
                            num117 = 2 + num115;
                        }
                    }
                    2 => {
                        num117 = 0;
                        if num115 != 0 {
                            num117 = 4 + num115;
                        }
                    }
                    _ => {}
                }
                *frame = num117;
            } else {
                *fc += 1.0;
                if *fc >= 5.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n || *frame < 8 {
                    *frame = 8;
                }
            }
        }
        // 70687: 612, 613 (the water striders): the idle start draws `Main.rand.Next(180)` on frame 0.
        612 | 613 => {
            let mut flag13 = true;
            if *frame == 0 && rng.next_max(180) != 0 {
                flag13 = false;
            }
            if flag13 {
                *fc += 1.0;
            }
            if vx != 0.0 {
                *facing = if vx > 0.0 { 1 } else { -1 };
            }
            let mut num291 = 10;
            let flag14 = vx.abs() > 1.0;
            if input.ai1 == 1.0 {
                *fc = 0.0;
                *frame = 4;
            }
            if vy.abs() > 0.1 || flag14 {
                *fc = 0.0;
                *frame = 4;
            } else if *frame == 0 {
                num291 = 2;
            }
            if *frame == 4 {
                num291 = 60;
                if !flag14 {
                    num291 = 2;
                }
            }
            if *fc >= f64::from(num291) {
                *fc = 0.0;
                *frame += 1;
                if *frame >= 5 {
                    *frame = 0;
                }
            }
        }
        // 71936: 589 (the golfer to rescue): idle pauses from `Main.rand`, four kind 32 dust at frame 9.
        589 => {
            let num27 = *frame;
            *fc += 1.0;
            if vy != 0.0 {
                *frame = 0;
                *fc = 0.0;
            }
            if num27 >= 12 {
                if *fc > 6.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame >= n {
                        *frame = 0;
                    }
                }
            } else if num27 >= 11 {
                if *fc > f64::from(rng.next_range(40, 140)) {
                    *fc = 0.0;
                    *frame += 1;
                }
            } else if num27 >= 8 {
                if *fc > 3.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame == 9 {
                        let dx = if dir == 1 { 30.0 } else { -22.0 };
                        dust = Some(FrameDust { offset: [dx, 0.0], size: Some((1, 1)), kind: 32, speed: [0.0, 0.0], alpha: 0, scale: 1.0, no_gravity: false, no_light: false, slow: 1.0, count: 4 });
                    }
                }
            } else if num27 >= 7 {
                if *fc > f64::from(rng.next_range(30, 90)) {
                    *fc = 0.0;
                    *frame += 1;
                }
            } else if num27 >= 4 {
                if *fc > 4.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
            } else if num27 >= 1 {
                if *fc > 4.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame >= 4 && rng.next_max(3) != 0 {
                        *frame = 0;
                    }
                }
            } else if *fc > f64::from(rng.next_range(90, 450)) {
                *fc = 0.0;
                *frame += 1;
            }
        }
        // 71654: 516, a random start frame and counter on the first call (`localAI[1] == 0` on entry).
        516 => {
            if pre[1] == 0.0 {
                *frame = rng.next_max(3);
                *fc += f64::from(rng.next_max(3));
            }
            *fc += 1.0;
            if *fc > 3.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame > 3 {
                    *frame = 0;
                }
            }
        }
        // 74943: 121, 660 in the `case 2:` block: frame 2 on the first call (`localAI[0] == 0` on entry), facing from the velocity.
        // 657 (NPC.cs 67722-67833): Queen Slime. Rising or (at half life and without gravity) hovering: the wing frames 4-7 or, once
        // half-dead, 20-23; falling: 8-10; on the ground: the dash and charge frames by `ai[0]` 4 and 5, else the idle walk.
        657 => {
            let half_dead = input.extra.life <= input.extra.life_max / 2;
            let mut num289 = *frame;
            if (half_dead && input.extra.no_gravity) || vy < 0.0 {
                if !(20..=23).contains(&num289) {
                    if !(4..=7).contains(&num289) {
                        num289 = 4;
                        *fc = -1.0;
                    }
                    *fc += 1.0;
                    if *fc >= 4.0 {
                        *fc = 0.0;
                        num289 += 1;
                        if num289 >= 7 {
                            num289 = if half_dead { 22 } else { 7 };
                        }
                    }
                } else {
                    *fc += 1.0;
                    if *fc >= 5.0 {
                        *fc = 0.0;
                        num289 += 1;
                        if num289 >= 24 {
                            num289 = 20;
                        }
                    }
                }
                *frame = num289;
            } else if vy > 0.0 {
                if !(8..=10).contains(&num289) {
                    num289 = 8;
                    *fc = -1.0;
                }
                *fc += 1.0;
                if *fc >= 8.0 {
                    *fc = 0.0;
                    num289 += 1;
                    if num289 >= 10 {
                        num289 = 10;
                    }
                }
                *frame = num289;
            } else {
                if vy != 0.0 {
                    return Some(true);
                }
                if input.ai0 == 5.0 {
                    *fc = 0.0;
                    num289 = match (input.ai1 as i32 / 3) % 3 {
                        1 => 14,
                        2 => 15,
                        _ => 13,
                    };
                } else if input.ai0 == 4.0 {
                    *fc = 0.0;
                    num289 = match input.ai1 as i32 / 15 {
                        1 => 11,
                        2 | 3 => 10,
                        _ => 12,
                    };
                } else {
                    let flag12 = (10..=12).contains(&num289);
                    let num290 = if flag12 { 6.0 } else { 10.0 };
                    if !flag12 && num289 >= 4 {
                        num289 = 0;
                        *fc = -1.0;
                    }
                    *fc += 1.0;
                    if *fc >= num290 {
                        *fc = 0.0;
                        num289 += 1;
                        if (!flag12 || num289 == 13) && num289 >= 4 {
                            num289 = 0;
                        }
                    }
                }
                *frame = num289;
            }
        }
        121 | 660 => {
            if pre[0] == 0.0 {
                *frame = 2;
            }
            face_vx(facing);
            *fc += 1.0;
            let num143 = if t == 660 { 6.0 } else { 8.0 };
            if *fc >= num143 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 0;
            }
        }
        // 74245: 144, standing frames by the `localAI[3]` counter (on entry, plus the call's own step).
        144 => {
            if vx == 0.0 && vy == 0.0 {
                let l3 = pre[3] + 1.0;
                if l3 < 6.0 {
                    *frame = 0;
                } else if l3 < 12.0 {
                    *frame = 1;
                }
                return Some(true);
            }
            if vy > 0.0 {
                *fc += 1.0;
            } else if vy < 0.0 {
                *fc -= 1.0;
            }
            if *fc < 6.0 {
                *frame = 2;
            } else if *fc < 12.0 {
                *frame = 3;
            } else if *fc < 18.0 {
                *frame = 4;
            }
            if *fc < 0.0 {
                *fc = 0.0;
            }
            if *fc > 17.0 {
                *fc = 17.0;
            }
        }
        // 74908: 221, the squirt (`localAI[2] == 1`) restarts at frame 0 when the AI set `localAI[0]` (on entry).
        221 => {
            if pre[2] == 1.0 {
                if pre[0] == 1.0 {
                    *frame = 0;
                }
                *fc += 1.0;
                if *fc >= 8.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = n - 1;
                }
            } else {
                *fc += 1.0;
                if *fc >= 13.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        // 75445: 127 (Skeletron Prime's head), frames 3-4 and 5 while the Mechdusa is up (`NPC.IsMechQueenUp`), else 0-1 and 2.
        127 => {
            let ai1 = input.ai1;
            if input.extra.mech_queen_up {
                if ai1 == 0.0 {
                    *fc += 1.0;
                    if *fc >= 12.0 {
                        *fc = 0.0;
                        *frame += 1;
                        if *frame >= 5 {
                            *frame = 3;
                        }
                    }
                } else {
                    *fc = 0.0;
                    *frame = 5;
                }
            } else if ai1 == 0.0 {
                *fc += 1.0;
                if *fc >= 12.0 {
                    *fc = 0.0;
                    *frame += 1;
                    if *frame >= 2 {
                        *frame = 0;
                    }
                }
            } else {
                *fc = 0.0;
                *frame = 2;
            }
        }
        _ => return None,
    }
    if let (Some(d), Some(fx)) = (dust, fx) {
        fx.npc_dust = Some(d);
    }
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc_frame::Talk;

    fn input(npc_type: i32, vx: f32, vy: f32, ai2: f32) -> FrameInput {
        FrameInput { npc_type, ai_action: 0, velocity: [vx, vy], direction: 1, ai2, ai0: 0.0, ai1: 0.0, texture_loaded: true, talk: Talk::default(), host: None, ai3: 0.0, local_ai0: 0.0, local_ai2: 0.0, local_ai3: 0.0, wet: false, extra: Default::default() }
    }

    #[test]
    fn the_snapshot_data_singles_read_the_entry_local_ai_life_wind_and_the_mech_queen() {
        use crate::npc_frame::FrameExtra;
        // 121: frame 2 on the call that finds `localAI[0] == 0` on entry; not again once the simulation set it.
        let mut st = FrameState::default();
        assert!(advance(&input(121, 0.0, 0.0, 0.0), &mut st, None));
        assert_eq!(st.frame, 2);
        let mut st = FrameState::default();
        let set = FrameInput { extra: FrameExtra { local_ai_pre: [1.0, 0.0, 0.0, 0.0], ..FrameExtra::default() }, ..input(121, 0.0, 0.0, 0.0) };
        assert!(advance(&set, &mut st, None));
        assert_eq!(st.frame, 0);
        // 133: the second pair of frames below half life.
        let hurt = FrameInput { extra: FrameExtra { life: 10, life_max: 100, ..FrameExtra::default() }, ..input(133, 1.0, 0.0, 0.0) };
        let mut st = FrameState::default();
        assert!(advance(&hurt, &mut st, None));
        assert_eq!(st.frame, 2);
        // 628 faces away from the wind.
        let windy = FrameInput { extra: FrameExtra { wind: 0.5, ..FrameExtra::default() }, ..input(628, 0.0, 0.0, 0.0) };
        let mut st = FrameState::default();
        assert!(advance(&windy, &mut st, None));
        assert_eq!(st.sprite_direction, -1);
        // 127 holds frame 5 at `ai[1] != 0` while the Mechdusa is up, else frame 2.
        let spin = FrameInput { ai1: 1.0, ..input(127, 0.0, 0.0, 0.0) };
        let mut st = FrameState::default();
        assert!(advance(&spin, &mut st, None));
        assert_eq!(st.frame, 2);
        let mech = FrameInput { extra: FrameExtra { mech_queen_up: true, ..FrameExtra::default() }, ..spin };
        assert!(advance(&mech, &mut st, None));
        assert_eq!(st.frame, 5);
    }

    #[test]
    fn singles_follow_their_blocks_and_leave_the_target_states_alone() {
        // 379: the attack frame from ai[2] (NPC.cs 72507-72512), then the walk from frame 7.
        let mut st = FrameState::default();
        assert!(advance(&input(379, 1.5, 0.0, 3.0), &mut st, None));
        assert_eq!(st.frame, 4);
        assert!(advance(&input(379, 1.5, 0.0, 0.0), &mut st, None));
        assert_eq!(st.frame, 7);
        // 631 reads the target player while ai[2] is in (0, 100): not handled, the state untouched.
        let mut st = FrameState { frame: 3, ..FrameState::default() };
        assert!(!advance(&input(631, 1.5, 0.0, 50.0), &mut st, None));
        assert_eq!(st.frame, 3);
        // 168: localAI[0] 3 shifts the row by 6.
        let mut st = FrameState::default();
        assert!(advance(&FrameInput { local_ai0: 3.0, ..input(168, 0.0, 0.0, 0.0) }, &mut st, None));
        assert_eq!(st.frame, 6);
        // 471: ai[3] 1 holds frame 16.
        assert!(advance(&FrameInput { ai3: 1.0, ..input(471, 1.0, 0.0, 0.0) }, &mut st, None));
        assert_eq!(st.frame, 16);
        // 564 (the Dark Mage): the raw cell index; `ai[0] > 0, ai[1] == 0` starts at cell 5 and steps every 7 ticks.
        let mut st = FrameState::default();
        let cast = FrameInput { ai0: 1.0, ..input(564, 0.0, 0.0, 0.0) };
        for _ in 0..7 {
            assert!(advance(&cast, &mut st, None));
        }
        assert_eq!(st.frame, 6);
        // 594: `frame.Y` is `(int)ai[2]` raw, facing right; 696 idles on raw cells 9-16, one every 10 ticks.
        let mut st = FrameState { sprite_direction: -1, ..FrameState::default() };
        assert!(advance(&input(594, 0.0, 0.0, 5.0), &mut st, None));
        assert_eq!((st.frame, st.sprite_direction), (5, 1));
        let mut st = FrameState::default();
        for _ in 0..10 {
            assert!(advance(&input(696, 0.0, 0.0, 0.0), &mut st, None));
        }
        assert_eq!(st.frame, 10);
        // 327 with ai[3] 1 below frame 4 counts up: frame 1 after 7 ticks.
        let mut st = FrameState::default();
        for _ in 0..7 {
            assert!(advance(&FrameInput { ai3: 1.0, ..input(327, 0.0, 0.0, 0.0) }, &mut st, None));
        }
        assert_eq!(st.frame, 1);
        // 574: the rotation turns towards the velocity by at most 0.02 a tick.
        let mut st = FrameState::default();
        assert!(advance(&input(574, 0.0, 3.0, 0.0), &mut st, None));
        assert!((st.rotation - 0.02).abs() < 1e-6);
        // 574 attacking (`ai[0]` 1): frame 2, then 4 ticks a frame below 5 and 8 from 5; frame 9 comes at tick 44 with the
        // 8-dust burst and the first pair (`frameCounter` 0: one in 5), at `(56, -30)` turned by the rotation.
        let mut st = FrameState { sprite_direction: 1, ..FrameState::default() };
        let attack = FrameInput { ai0: 1.0, ..input(574, 0.0, 0.0, 0.0) };
        for _ in 0..43 {
            let mut fx = crate::npc_frame::FrameEffects::default();
            assert!(advance(&attack, &mut st, Some(&mut fx)));
            assert_eq!(fx.flame, None);
        }
        let mut fx = crate::npc_frame::FrameEffects::default();
        assert!(!advance(&attack, &mut st, Some(&mut fx)));
        assert_eq!(st.frame, 9);
        let flame = fx.flame.expect("the flame dust at frame 9");
        assert!(flame.burst);
        assert_eq!(flame.pair_max, Some(5));
        assert_eq!(flame.offset, [56.0, -30.0]);
        // 496 (aiStyle 39): its case and the tail after the switch both add 1.1 |vx| while falling.
        let mut st = FrameState::default();
        assert!(advance(&input(496, 1.5, 2.0, 0.0), &mut st, None));
        assert_eq!(st.frame_counter, 2.0 * f64::from(1.5f32 * 1.1));
    }
}
