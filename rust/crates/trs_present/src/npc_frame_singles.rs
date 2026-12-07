//! Draw-time `FindFrame` of the fighter-family singles (plan 69, 7c part 5): the `case` blocks of pristine `NPC.cs`
//! `FindFrame` for types that each have their own short block (mostly aiStyle 3, plus the aiStyle 7 types sharing the
//! `case 46:` block and the 387/388 neighbours of the 379-391 block). Each block is ported literally, in index units
//! (`num` is 1: `frame` is `frame.Y / frame.Height`). Draw-only: no simulation code reads these frames (the 7c audit).
//!
//! States that read inputs the snapshot does not carry are not handled ([`advance`] returns `false`, and the caller keeps
//! its fallback): 631 while `ai[2]` is in `(0, 100)` (it reads the target player's hitbox and `Collision.CanHit`).

use crate::npc_frame::{FrameInput, FrameState};
use crate::npc_frame_count::frame_count;

/// The types with a block here (NPC.cs line of the `case`).
pub const SINGLES: [i32; 65] = [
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
];

pub fn covers(npc_type: i32) -> bool {
    SINGLES.contains(&npc_type)
}

/// `velocity.Length()` as XNA computes it: the sum in `float`, the root in `double`, back to `float`.
fn length(v: [f32; 2]) -> f32 {
    (f64::from(v[0] * v[0] + v[1] * v[1])).sqrt() as f32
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

/// One draw tick of the type's block. `false` when the state is not ported (see the module notes).
pub fn advance(input: &FrameInput, state: &mut FrameState) -> bool {
    let t = input.npc_type;
    if t == 631 && input.ai2 != 0.0 && input.ai2 < 100.0 {
        return false;
    }
    if !input.texture_loaded {
        return true;
    }
    let n = frame_count(t);
    let vx = input.velocity[0];
    let vy = input.velocity[1];
    let dir = input.direction;
    let ai0 = input.ai0;
    let ai1 = input.ai1;
    let ai2 = input.ai2;
    let fc = &mut state.frame_counter;
    let frame = &mut state.frame;
    let facing = &mut state.sprite_direction;
    match t {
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
        168 | 470 => {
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
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc_frame::Talk;

    fn input(npc_type: i32, vx: f32, vy: f32, ai2: f32) -> FrameInput {
        FrameInput { npc_type, ai_action: 0, velocity: [vx, vy], direction: 1, ai2, ai0: 0.0, ai1: 0.0, texture_loaded: true, talk: Talk::default(), host: None, ai3: 0.0, local_ai0: 0.0 }
    }

    #[test]
    fn singles_follow_their_blocks_and_leave_the_target_states_alone() {
        // 379: the attack frame from ai[2] (NPC.cs 72507-72512), then the walk from frame 7.
        let mut st = FrameState::default();
        assert!(advance(&input(379, 1.5, 0.0, 3.0), &mut st));
        assert_eq!(st.frame, 4);
        assert!(advance(&input(379, 1.5, 0.0, 0.0), &mut st));
        assert_eq!(st.frame, 7);
        // 631 reads the target player while ai[2] is in (0, 100): not handled, the state untouched.
        let mut st = FrameState { frame: 3, ..FrameState::default() };
        assert!(!advance(&input(631, 1.5, 0.0, 50.0), &mut st));
        assert_eq!(st.frame, 3);
        // 168: localAI[0] 3 shifts the row by 6.
        let mut st = FrameState::default();
        assert!(advance(&FrameInput { local_ai0: 3.0, ..input(168, 0.0, 0.0, 0.0) }, &mut st));
        assert_eq!(st.frame, 6);
        // 471: ai[3] 1 holds frame 16.
        assert!(advance(&FrameInput { ai3: 1.0, ..input(471, 1.0, 0.0, 0.0) }, &mut st));
        assert_eq!(st.frame, 16);
    }
}
