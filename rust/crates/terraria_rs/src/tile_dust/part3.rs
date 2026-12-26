//! Part 3 of `KillTile_MakeTileDust` (pristine `WorldGen.cs` 69108-69940): the last third of the per-tile-type chain (from the
//! `tileCache.type == 382` statement to `tileCache.type == 635`), then `flag2` and the choice of the `Dust.NewDust` call
//! ([`finish`], written by hand against pristine 69828-69940). The chain is generated from the pristine statements by a
//! mechanical translation (see `part1`).
#![allow(
    unused_variables,
    unused_assignments,
    unused_mut,
    unused_parens,
    clippy::all
)]
use super::*;

/// `TorchID.Count`.
pub(crate) const TORCH_COUNT: i32 = 24;
/// `TorchID.Dust`.
pub const TORCH_DUST: [i32; 24] = [
    6, 59, 60, 61, 62, 63, 64, 65, 75, 135, 158, 169, 156, 234, 66, 242, 293, 294, 295, 296, 297,
    298, 307, 310,
];

/// Takes the `num` part 2 left and returns the `num` after this part's statements.
pub(crate) fn run(c: &Ctx, env: &mut dyn DustEnv, mut num: i32) -> i32 {
    let (i, j, ty, fx, fy) = (c.i, c.j, c.ty, c.fx, c.fy);
    if ty == 382 {
        num = 3;
    }
    if ty == 2 || ty == 477 {
        num = (if env.rand_next(2) != 0 { 2 } else { 0 });
    }
    if ty == 127 {
        num = 67;
    }
    if ty == 91 {
        num = -1;
    }
    if ty == 198 {
        num = 109;
    }
    if ty == 34 {
        num = -1;
    }
    if ty == 6 {
        num = 8;
    }
    if ty == 7 || ty == 47 || ty == 284 || ty == 682 {
        num = 9;
    }
    if ty == 8 || ty == 45 || ty == 102 || ty == 680 {
        num = 10;
    }
    if ty == 9 || ty == 42 || ty == 46 || ty == 126 || ty == 136 || ty == 681 {
        num = 11;
    }
    if ty == 166 || ty == 175 {
        num = 81;
    }
    if ty == 167 {
        num = 82;
    }
    if ty == 168 || ty == 176 {
        num = 83;
    }
    if ty == 169 || ty == 177 {
        num = 84;
    }
    if ty == 199 || ty == 662 {
        num = 117;
    }
    if ty == 205 {
        num = 125;
    }
    if ty == 201 {
        num = 125;
    }
    if ty == 211 {
        num = 128;
    }
    if ty == 227 {
        match fx / 34 {
            0 | 1 => {
                num = 26;
            }
            3 => {
                num = 3;
            }
            2 | 4 | 5 | 6 => {
                num = 40;
            }
            7 => {
                num = 117;
            }
            8 => {
                num = 17;
            }
            9 => {
                num = 6;
            }
            10 => {
                num = 3;
            }
            11 => {
                num = 26;
            }
            _ => {}
        }
    }
    if ty == 204 || ty == 478 {
        num = 117;
        if env.rand_next(2) == 0 {
            num = 1;
        }
    }
    if ty == 203 {
        num = 117;
    }
    if ty == 243 {
        num = (if env.rand_next(2) != 0 { 13 } else { 7 });
    }
    if ty == 219 {
        num = -1;
    }
    if ty == 642 {
        num = -128;
    }
    if ty == 244 {
        num = (if env.rand_next(2) == 0 { 1 } else { 13 });
    }
    if ty == 597 {
        num = -1;
    } else if (ty >= 358 && ty <= 364)
        || (ty >= 275 && ty <= 282)
        || ty == 285
        || ty == 286
        || (ty >= 288 && ty <= 297)
        || (ty >= 316 && ty <= 318)
        || ty == 298
        || ty == 299
        || ty == 309
        || ty == 310
        || ty == 339
        || ty == 538
        || ty == 413
        || ty == 414
        || ty == 505
        || ty == 521
        || ty == 522
        || ty == 523
        || ty == 524
        || ty == 525
        || ty == 526
        || ty == 527
        || ty == 532
        || ty == 543
        || ty == 544
        || ty == 550
        || ty == 551
        || ty == 533
        || ty == 553
        || ty == 554
        || ty == 555
        || ty == 556
        || ty == 558
        || ty == 559
        || ty == 542
        || ty == 391
        || ty == 394
        || ty == 392
        || ty == 393
        || ty == 568
        || ty == 569
        || ty == 570
        || ty == 582
        || ty == 580
        || ty == 598
        || ty == 599
        || ty == 600
        || ty == 601
        || ty == 602
        || ty == 603
        || ty == 604
        || ty == 605
        || ty == 606
        || ty == 607
        || ty == 608
        || ty == 609
        || ty == 610
        || ty == 611
        || ty == 612
        || ty == 619
        || ty == 620
        || ty == 629
        || ty == 632
        || ty == 640
        || ty == 643
        || ty == 644
        || ty == 645
        || ty == 710
    {
        num = 13;
        if env.rand_next(3) != 0 {
            num = -1;
        }
    }
    if ty == 13 {
        num = (if fx < 90 { 13 } else { -1 });
    }
    if ty == 189 {
        num = 16;
    }
    if ty == 717 {
        num = 326;
    }
    if ty == 718 {
        num = 327;
    }
    if ty == 719 {
        num = 328;
    }
    if ty == 460 {
        num = 16;
    }
    if ty == 530 {
        num = match tile_type(env, i, j + 2 - fy / 18) {
            116 => 47,
            234 => 125,
            112 => 17,
            _ => (if fx >= 270 { 291 } else { 40 }),
        };
    }
    if ty == 705 {
        let mut num16: i32 = fx / 54 + fy / 36 * 10;
        let mut flag: bool = fx % 486 < 270;
        if num16 >= 0 && num16 <= 8 {
            num = (if flag { 291 } else { 40 });
        } else if num16 >= 9 && num16 <= 17 {
            num = 47;
        } else {
            num = (if num16 < 18 || num16 > 26 { 17 } else { 125 });
        }
    }
    if ty == 518 {
        if fy == 0 {
            num = 3;
        } else if fy == 18 {
            num = 47;
        } else if fy == 36 {
            num = 40;
        }
    } else if ty == 519 {
        if fy == 0 {
            num = 3;
        } else if fy == 18 {
            num = 40;
        } else if fy == 36 {
            num = 47;
        } else if fy == 54 {
            num = 125;
        } else if fy == 72 {
            num = 17;
        } else if fy == 90 {
            num = 26;
        }
    } else if ty == 636 {
        num = 17;
    } else if ty == 528 {
        num = 26;
    }
    if ty == 12 {
        num = 12;
    }
    if ty == 639 {
        num = 48;
    }
    if ty == 3 || ty == 73 {
        num = 3;
    }
    if ty == 54 {
        num = 13;
    }
    if ty == 22 || ty == 140 {
        num = 14;
    }
    if ty == 78 {
        num = 22;
    }
    if ty == 28 || ty == 653 {
        num = 22;
        if fy >= 72 && fy <= 90 {
            num = 1;
        }
        if fy >= 144 && fy <= 234 {
            num = 48;
        }
        if fy >= 252 && fy <= 358 {
            num = 85;
        }
        if fy >= 360 && fy <= 466 {
            num = 26;
        }
        if fy >= 468 && fy <= 574 {
            num = 36;
        }
        if fy >= 576 && fy <= 790 {
            num = 18;
        }
        if fy >= 792 && fy <= 898 {
            num = 5;
        }
        if fy >= 900 && fy <= 1006 {
            num = 0;
        }
        if fy >= 1008 && fy <= 1114 {
            num = 148;
        }
        if fy >= 1116 && fy <= 1222 {
            num = 241;
        }
        if fy >= 1224 && fy <= 1330 {
            num = 287;
        }
    }
    if ty == 163 {
        num = 118;
    }
    if ty == 164 {
        num = 119;
    }
    if ty == 200 {
        num = 120;
    }
    if ty == 221 || ty == 248 {
        num = 144;
    }
    if ty == 222 || ty == 249 {
        num = 145;
    }
    if ty == 223 || ty == 250 {
        num = 146;
    }
    if ty == 224 {
        num = 149;
    }
    if ty == 225 {
        num = 147;
    }
    if ty == 229 {
        num = 153;
    }
    if ty == 231 {
        num = 153;
        if env.rand_next(3) == 0 {
            num = 26;
        }
    }
    if ty == 226 {
        num = 148;
    }
    if ty == 103 {
        num = -1;
    }
    if ty == 29 {
        num = 23;
    }
    if ty == 40 {
        num = 28;
    }
    if ty == 50 || ty == 707 {
        num = 22;
    }
    if ty == 51 || ty == 697 {
        num = 30;
    }
    if ty == 52 || ty == 353 {
        num = 3;
    }
    if ty == 53 || ty == 81 || ty == 151 || ty == 202 || ty == 274 || ty == 495 {
        num = 32;
    }
    if ty == 56 || ty == 152 {
        num = 37;
    }
    if ty == 75 || ty == 683 {
        num = 109;
    }
    if ty == 57 || ty == 119 || ty == 141 || ty == 234 || ty == 635 || ty == 654 {
        num = 36;
    }
    if ty == 59 || ty == 120 {
        num = 38;
    }
    if ty == 61
        || ty == 703
        || ty == 62
        || ty == 74
        || ty == 80
        || ty == 188
        || ty == 233
        || ty == 236
        || ty == 702
        || ty == 384
        || ty == 652
        || ty == 651
    {
        num = 40;
    }
    if ty == 485 {
        num = 32;
    }
    if ty == 238 {
        num = (if env.rand_next(3) != 0 { 166 } else { 167 });
    }
    if ty == 69 {
        num = 7;
    }
    if ty == 655 {
        num = 166;
    }
    if ty == 71 || ty == 72 || ty == 190 || ty == 578 {
        num = 26;
    }
    if ty == 70 {
        num = 17;
    }
    if ty == 112 {
        num = 14;
    }
    if ty == 123 {
        num = 53;
    }
    if ty == 161 {
        num = 80;
    }
    if ty == 206 {
        num = 80;
    }
    if ty == 162 {
        num = 80;
    }
    if ty == 165 || ty == 693 || ty == 694 {
        num = match fx / 54 {
            0 => 80,
            1 => 1,
            2 => 30,
            3 => 147,
            4 => 51,
            5 => 14,
            6 => 117,
            7 => 250,
            8 => 240,
            9 => 236,
            10 => 119,
            11 => 118,
            12 => 120,
            _ => 1,
        };
    }
    if ty == 666 {
        num = 322;
    }
    if ty == 193 {
        num = 4;
    }
    if ty == 194 {
        num = 26;
    }
    if ty == 195 {
        num = 5;
    }
    if ty == 196 {
        num = 108;
    }
    if ty == 460 {
        num = 108;
    }
    if ty == 197 {
        num = 4;
    }
    if ty == 153 {
        num = 26;
    }
    if ty == 154 {
        num = 32;
    }
    if ty == 155 {
        num = 2;
    }
    if ty == 156 {
        num = 1;
    }
    if ty == 116 || ty == 117 || ty == 118 || ty == 147 || ty == 148 {
        num = 51;
    }
    if ty == 109 || ty == 492 {
        num = (if env.rand_next(2) != 0 { 47 } else { 0 });
    }
    if ty == 110 || ty == 113 || ty == 115 {
        num = 47;
    }
    if ty == 107 || ty == 121 || ty == 685 {
        num = 48;
    }
    if ty == 108 || ty == 122 || ty == 146 || ty == 686 {
        num = 49;
    }
    if ty == 111 || ty == 145 || ty == 150 {
        num = 50;
    }
    if ty == 133 {
        num = 50;
        if fx >= 54 {
            num = 146;
        }
    }
    if ty == 134 {
        num = 49;
        if fx >= 36 {
            num = 145;
        }
    }
    if ty == 149 {
        num = 49;
    }
    if tile_alch(ty) {
        let mut num17: i32 = fx / 18;
        if num17 == 0 {
            num = 3;
        }
        if num17 == 1 {
            num = 3;
        }
        if num17 == 2 {
            num = 7;
        }
        if num17 == 3 {
            num = 17;
        }
        if num17 == 4 {
            num = 289;
        }
        if num17 == 5 {
            num = 6;
        }
        if num17 == 6 {
            num = 224;
        }
    }
    if ty == 58 || ty == 76 || ty == 77 || ty == 684 {
        num = (if env.rand_next(2) != 0 { 25 } else { 6 });
    }
    if ty == 37 {
        num = (if env.rand_next(2) != 0 { 23 } else { 6 });
    }
    if ty == 32 {
        num = (if env.rand_next(2) != 0 { 24 } else { 14 });
    }
    if ty == 352 {
        num = (if env.rand_next(3) != 0 { 125 } else { 5 });
    }
    if ty == 23 || ty == 24 || ty == 661 {
        num = (if env.rand_next(2) != 0 { 17 } else { 14 });
    }
    if ty == 25 || ty == 31 || ty == 696 {
        num = (if (ty == 31 || ty == 696) && fx >= 36 {
            5
        } else {
            (if env.rand_next(2) != 0 { 1 } else { 14 })
        });
    }
    if ty == 26 || ty == 695 {
        num = (if fx >= 54 {
            5
        } else {
            (if env.rand_next(2) != 0 { 1 } else { 14 })
        });
    }
    if ty == 20 {
        num = match fx / 54 {
            1 => 122,
            2 => 78,
            3 => 77,
            4 => 121,
            5 => 79,
            _ => 7,
        };
    }
    if ty == 27 {
        num = (if env.rand_next(2) != 0 { 19 } else { 3 });
    }
    if ty == 129 {
        if fx >= 324 {
            num = 69;
        }
        if fx != 0 && fx != 54 && fx != 108 {
            num = (if fx != 18 && fx != 72 && fx != 126 {
                70
            } else {
                69
            });
        } else {
            num = 68;
        }
    }
    if ty == 385 {
        num = env.rand_range(68, 71);
    }
    if ty == 4 {
        let mut num18: i32 = (((fy / 22) as f32).clamp(0.0, (TORCH_COUNT - 1) as f32)) as i32;
        num = TORCH_DUST[num18 as usize];
    }
    if ty == 35 {
        num = 189;
        if fx < 36 && env.rand_next(2) == 0 {
            num = 6;
        }
    }
    if (ty == 34 || ty == 42) && env.rand_next(2) == 0 {
        num = 6;
    }
    if ty == 270 {
        num = -1;
    }
    if ty == 271 {
        num = -1;
    }
    if ty == 581 {
        num = -1;
    }
    if ty == 660 {
        num = -1;
    }
    if ty == 698 {
        num = -1;
    }
    if ty == 79 || ty == 90 || ty == 101 {
        num = -1;
    }
    if ty == 33 || ty == 34 || ty == 42 || ty == 93 || ty == 100 {
        num = -1;
    }
    if ty == 321 || ty == 574 {
        num = 214;
    }
    if ty == 322 {
        num = 215;
    }
    if ty == 635 {
        num = 36;
    }
    num
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::*;

    /// (tile type, frameX, frameY, queued answers, expected `num`, expected draws); `num` starts at 0.
    #[test]
    fn part3_table() {
        let cases: &[(i32, i32, i32, &[i32], i32, &[(i32, i32)])] = &[
            (2, 0, 0, &[0], 0, &[(0, 2)]),                  // grass: Next(2) == 0 -> dirt dust
            (2, 0, 0, &[1], 2, &[(0, 2)]),                  // grass dust 2
            (477, 0, 0, &[1], 2, &[(0, 2)]),
            (6, 0, 0, &[], 8, &[]),                         // iron ore
            (7, 0, 0, &[], 9, &[]),                         // copper ore
            (8, 0, 0, &[], 10, &[]),                        // gold ore
            (9, 0, 0, &[], 11, &[]),                        // silver ore
            (22, 0, 0, &[], 14, &[]),                       // demonite ore
            (3, 0, 0, &[], 3, &[]),                         // plant
            (52, 0, 0, &[], 3, &[]),                        // vine
            (53, 0, 0, &[], 32, &[]),                       // sand
            (59, 0, 0, &[], 38, &[]),                       // mud
            (57, 0, 0, &[], 36, &[]),                       // ash
            (61, 0, 0, &[], 40, &[]),
            (37, 0, 0, &[0], 6, &[(0, 2)]),                 // meteorite: Next(2)
            (37, 0, 0, &[1], 23, &[(0, 2)]),
            (23, 0, 0, &[1], 17, &[(0, 2)]),                // corrupt grass
            (23, 0, 0, &[0], 14, &[(0, 2)]),
            (25, 0, 0, &[1], 1, &[(0, 2)]),                 // ebonstone
            (31, 36, 0, &[], 5, &[]),                       // orb frame 2: no draw
            (31, 0, 0, &[0], 14, &[(0, 2)]),
            (26, 54, 0, &[], 5, &[]),                       // altar
            (26, 0, 0, &[1], 1, &[(0, 2)]),
            (20, 54, 0, &[], 122, &[]),                     // sapling
            (20, 0, 0, &[], 7, &[]),
            (27, 0, 0, &[1], 19, &[(0, 2)]),                // sunflower
            (238, 0, 0, &[0], 167, &[(0, 3)]),
            (238, 0, 0, &[1], 166, &[(0, 3)]),
            (385, 0, 0, &[70], 70, &[(68, 71)]),            // Next(68, 71)
            (4, 0, 0, &[], 6, &[]),                         // torch frame 0
            (4, 0, 22 * 5, &[], 63, &[]),
            (4, 0, 22 * 100, &[], 310, &[]),                // clamps to the last torch
            (4, 0, -22, &[], 6, &[]),
            (35, 0, 0, &[0], 6, &[(0, 2)]),                 // 189, then Next(2) == 0 -> 6
            (35, 36, 0, &[], 189, &[]),                     // frameX >= 36: the && stops before the draw
            (34, 0, 0, &[1], -1, &[(0, 2)]),                // lamp: -1 for 34 later
            (129, 324, 0, &[], 70, &[]),
            (129, 0, 0, &[], 68, &[]),
            (129, 18, 0, &[], 69, &[]),
            (129, 36, 0, &[], 70, &[]),
            (28, 0, 72, &[], 1, &[]),                       // pot
            (28, 0, 1224, &[], 287, &[]),
            (231, 0, 0, &[0], 26, &[(0, 3)]),               // larva
            (231, 0, 0, &[2], 153, &[(0, 3)]),
            (13, 0, 0, &[], 13, &[]),                       // bottle
            (13, 90, 0, &[], -1, &[]),
            (530, 0, 0, &[], 40, &[]),
            (705, 0, 0, &[], 291, &[]),
            (705, 270, 0, &[], 40, &[]),
            (642, 0, 0, &[], -128, &[]),
            (597, 0, 0, &[], -1, &[]),
            (601, 0, 0, &[0], 13, &[(0, 3)]),               // a painting: 13, and Next(3) != 0 turns it to -1
            (601, 0, 0, &[2], -1, &[(0, 3)]),
            (82, 0, 0, &[], 3, &[]),                        // alchemy plant frame 0
            (82, 18 * 4, 0, &[], 289, &[]),
            (82, 18 * 6, 0, &[], 224, &[]),
            (109, 0, 0, &[1], 47, &[(0, 2)]),
            (109, 0, 0, &[0], 0, &[(0, 2)]),
            (116, 0, 0, &[], 51, &[]),
            (133, 54, 0, &[], 146, &[]),
            (165, 54 * 7, 0, &[], 250, &[]),
            (321, 0, 0, &[], 214, &[]),
            (635, 0, 0, &[], 36, &[]),
        ];
        let mut bad = 0;
        for &(ty, fx, fy, answers, want, draws) in cases {
            let mut env = Fake::new(answers);
            let got = run(&ctx(ty, fx, fy), &mut env, 0);
            if got != want || env.draws != draws || !env.answers.is_empty() { eprintln!("MISMATCH type {ty} fx {fx} fy {fy}: got {got} want {want}; draws {:?} want {:?}; left {}", env.draws, draws, env.answers.len()); bad += 1; }
        }
        assert_eq!(bad, 0);
    }
}
