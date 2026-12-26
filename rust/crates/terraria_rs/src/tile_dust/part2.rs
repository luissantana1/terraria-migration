//! Part 2 of `KillTile_MakeTileDust` (pristine `WorldGen.cs` 68233-69107): the middle third of the per-tile-type chain, from
//! the `switch` on the gem and banner types (426..) through the chest chain (`tileCache.type == 21`). Generated from the
//! pristine statements by a mechanical translation (see `part1`).
#![allow(
    unused_variables,
    unused_assignments,
    unused_mut,
    unused_parens,
    clippy::all
)]
use super::*;

/// Takes the `num` part 1 left and returns the `num` after this part's statements.
pub(crate) fn run(c: &Ctx, env: &mut dyn DustEnv, mut num: i32) -> i32 {
    let (i, j, ty, fx, fy) = (c.i, c.j, c.ty, c.fx, c.fy);
    match ty {
        426 | 427 | 727 => {
            num = 90;
        }
        430 | 435 | 728 => {
            num = 89;
        }
        431 | 436 | 729 => {
            num = 88;
        }
        432 | 437 | 730 => {
            num = 87;
        }
        433 | 438 | 731 => {
            num = 86;
        }
        434 | 439 | 732 => {
            num = 91;
        }
        496 => {
            num = 109;
        }
        549 => {
            num = 3;
        }
        552 => {
            num = 32;
        }
        _ => {}
    }
    if ty == 186 {
        num = (if fx <= 360 {
            26
        } else {
            (if fx <= 846 {
                1
            } else {
                (if fx <= 954 {
                    9
                } else {
                    (if fx <= 1062 {
                        11
                    } else {
                        (if fx <= 1170 {
                            10
                        } else {
                            (if fx > 1332 {
                                (if fx > 1386 { 80 } else { 10 })
                            } else {
                                0
                            })
                        })
                    })
                })
            })
        });
    }
    if ty == 187 {
        if fx <= 144 {
            num = 1;
        } else if fx <= 306 {
            num = 38;
        } else if fx <= 468 {
            num = 36;
        } else if fx <= 738 {
            num = 30;
        } else if fx <= 970 {
            num = 1;
        } else if fx <= 1132 {
            num = 148;
        } else if fx <= 1132 {
            num = 155;
        } else if fx <= 1348 {
            num = 1;
        } else if fx <= 1564 {
            num = 0;
        } else if fx <= 1890 {
            num = 250;
        } else if fx <= 2196 {
            num = 240;
        } else if fx <= 2520 {
            num = 236;
        }
    }
    if ty == 647 {
        let mut num8: i32 = fx / 54;
        if num8 < 7 {
            num = 26;
        } else if num8 < 16 {
            num = 1;
        } else if num8 < 18 {
            num = 9;
        } else if num8 < 20 {
            num = 11;
        } else if num8 < 22 {
            num = 10;
        } else if num8 < 26 {
            num = 7;
        } else if num8 < 32 {
            num = 80;
        } else if num8 < 35 {
            num = 80;
        }
    }
    if ty == 648 {
        let mut num9: i32 = fx / 54;
        num9 += fy / 36 * 35;
        if num9 < 3 {
            num = 1;
        } else if num9 < 6 {
            num = 38;
        } else if num9 < 9 {
            num = 36;
        } else if num9 < 14 {
            num = 30;
        } else if num9 < 17 {
            num = 1;
        } else if num9 < 18 {
            num = 1;
        } else if num9 < 21 {
            num = 148;
        } else if num9 < 29 {
            num = 155;
        } else if num9 < 35 {
            num = 287;
        } else if num9 < 41 {
            num = 240;
        } else if num9 < 47 {
            num = 236;
        } else if num9 < 50 {
            num = 0;
        } else if num9 < 52 {
            num = 2;
        } else if num9 < 55 {
            num = 26;
        }
    }
    if ty == 706 {
        num = 1;
    }
    if ty == 105 {
        num = 1;
        if fx >= 1548 && fx <= 1654 && fy < 54 {
            num = 148;
        }
    }
    if ty == 349 {
        num = 1;
    }
    if ty == 337 || ty == 506 {
        num = 1;
    }
    if ty == 239 {
        let mut num10: i32 = fx / 18;
        if num10 == 0 {
            num = 9;
        }
        if num10 == 1 {
            num = 81;
        }
        if num10 == 2 {
            num = 8;
        }
        if num10 == 3 {
            num = 82;
        }
        if num10 == 4 {
            num = 11;
        }
        if num10 == 5 {
            num = 83;
        }
        if num10 == 6 {
            num = 10;
        }
        if num10 == 7 {
            num = 84;
        }
        if num10 == 8 {
            num = 14;
        }
        if num10 == 9 {
            num = 23;
        }
        if num10 == 10 {
            num = 25;
        }
        if num10 == 11 {
            num = 48;
        }
        if num10 == 12 {
            num = 144;
        }
        if num10 == 13 {
            num = 49;
        }
        if num10 == 14 {
            num = 145;
        }
        if num10 == 15 {
            num = 50;
        }
        if num10 == 16 {
            num = 146;
        }
        if num10 == 17 {
            num = 128;
        }
        if num10 == 18 {
            num = 84;
        }
        if num10 == 19 {
            num = 117;
        }
        if num10 == 20 {
            num = 42;
        }
        if num10 == 21 {
            num = -1;
        }
        if num10 == 22 {
            num = 265;
        }
    }
    if ty == 185 {
        if fy == 18 {
            let mut num11: i32 = fx / 36;
            if num11 < 6 {
                num = 1;
            } else if num11 < 16 {
                num = 26;
            } else if num11 == 16 {
                num = 9;
            } else if num11 == 17 {
                num = 11;
            } else if num11 == 18 {
                num = 10;
            } else if num11 == 19 {
                num = 86;
            } else if num11 == 20 {
                num = 87;
            } else if num11 == 21 {
                num = 88;
            } else if num11 == 22 {
                num = 89;
            } else if num11 == 23 {
                num = 90;
            } else if num11 == 24 {
                num = 91;
            } else if num11 < 31 {
                num = 80;
            } else if num11 < 33 {
                num = 7;
            } else if num11 < 34 {
                num = 8;
            } else if num11 < 38 {
                num = 30;
            } else if num11 < 41 {
                num = 1;
            } else if num11 < 47 {
                num = 287;
            } else if num11 < 53 {
                num = 240;
            } else if num11 < 59 {
                num = 236;
            }
        } else {
            let mut num12: i32 = fx / 18;
            if num12 < 6 {
                num = 1;
            } else if num12 < 12 {
                num = 0;
            } else if num12 < 28 {
                num = 26;
            } else if num12 < 33 {
                num = 1;
            } else if num12 < 36 {
                num = 0;
            } else if num12 < 48 {
                num = 80;
            } else if num12 < 54 {
                num = 30;
            } else if num12 < 60 {
                num = 287;
            } else if num12 < 66 {
                num = 240;
            } else if num12 < 72 {
                num = 236;
            } else if num12 < 73 {
                num = 0;
            } else if num12 < 77 {
                num = 32;
            }
        }
    }
    if ty == 649 {
        let mut num13: i32 = fx / 36 + fy / 18 * 53;
        if num13 < 6 {
            num = 1;
        } else if num13 < 16 {
            num = 26;
        } else if num13 == 16 {
            num = 9;
        } else if num13 == 17 {
            num = 11;
        } else if num13 == 18 {
            num = 10;
        } else if num13 == 19 {
            num = 86;
        } else if num13 == 20 {
            num = 87;
        } else if num13 == 21 {
            num = 88;
        } else if num13 == 22 {
            num = 89;
        } else if num13 == 23 {
            num = 90;
        } else if num13 == 24 {
            num = 91;
        } else if num13 < 31 {
            num = 80;
        } else if num13 < 33 {
            num = 7;
        } else if num13 < 34 {
            num = 8;
        } else if num13 < 38 {
            num = 30;
        } else if num13 < 41 {
            num = 1;
        } else if num13 < 47 {
            num = 287;
        } else if num13 < 53 {
            num = 240;
        } else if num13 < 59 {
            num = 236;
        } else if num13 < 62 {
            num = 0;
        } else if num13 < 64 || (num13 >= 65 && num13 <= 67) {
            num = 32;
        } else if num13 == 64 {
            num = 40;
        }
    }
    if ty == 650 {
        let mut num14: i32 = fx / 18;
        if num14 < 6 {
            num = 1;
        } else if num14 < 12 {
            num = 0;
        } else if num14 < 28 {
            num = 26;
        } else if num14 < 33 {
            num = 1;
        } else if num14 < 36 {
            num = 0;
        } else if num14 < 48 {
            num = 80;
        } else if num14 < 54 {
            num = 30;
        } else if num14 < 60 {
            num = 287;
        } else if num14 < 66 {
            num = 240;
        } else if num14 < 72 {
            num = 236;
        } else if num14 < 73 {
            num = 0;
        } else {
            match num14 {
                73 | 74 | 76 | 78 | 79 | 80 | 81 => {
                    num = 32;
                }
                _ => {
                    if num14 == 75 || num14 == 77 {
                        num = 40;
                    }
                }
            }
        }
    }
    if ty == 237 {
        num = 148;
    }
    if ty == 157 {
        num = 77;
    }
    if ty == 158 || ty == 232 || ty == 383 || ty == 575 {
        num = 78;
    }
    if ty == 159 {
        num = 78;
    }
    if ty == 15 {
        num = -1;
    }
    if ty == 191 {
        num = 7;
    }
    if ty == 5 {
        num = 7;
        if i > 5 && i < env.max_tiles_x() - 5 {
            let mut num15: i32 = i;
            let mut k: i32 = j;
            if fx == 66 && fy <= 45 {
                num15 += 1;
            }
            if fx == 88 && fy >= 66 && fy <= 110 {
                num15 -= 1;
            }
            if fx == 22 && fy >= 132 && fy <= 176 {
                num15 -= 1;
            }
            if fx == 44 && fy >= 132 && fy <= 176 {
                num15 += 1;
            }
            if fx == 44 && fy >= 132 && fy <= 176 {
                num15 += 1;
            }
            if fx == 44 && fy >= 198 {
                num15 += 1;
            }
            if fx == 66 && fy >= 198 {
                num15 -= 1;
            }
            while matches!(env.tile(num15, k), Some(t) if !t.active || !t.solid) {
                k += 1;
            }
            if let Some(t) = env.tile(num15, k) {
                if t.active && t.ty == 23 {
                    num = 77;
                }
                if t.active && t.ty == 661 {
                    num = 77;
                }
                if t.active && t.ty == 60 {
                    num = 78;
                }
                if t.active && t.ty == 70 {
                    num = 26;
                }
                if t.active && t.ty == 109 {
                    num = 79;
                }
                if t.active && t.ty == 199 {
                    num = 121;
                }
                if t.active && t.ty == 662 {
                    num = 121;
                }
                if t.active && t.ty == 147 {
                    num = 122;
                }
            }
        }
    }
    if ty == 323 {
        num = 215;
        if i > 5 && i < env.max_tiles_x() - 5 {
            let mut l: i32 = 0;
            l = j;
            while matches!(env.tile(i, l), Some(t) if !t.active || !t.solid) {
                l += 1;
            }
            if let Some(t) = env.tile(i, l) {
                if t.active && t.ty == 234 {
                    num = 121;
                }
                if t.active && t.ty == 116 {
                    num = 79;
                }
                if t.active && t.ty == 112 {
                    num = 77;
                }
            }
        }
    }
    if ty == 137 {
        match fy / 18 {
            1 | 2 | 3 | 4 => {
                num = 148;
            }
            5 => {
                num = 1;
            }
            _ => {
                num = 1;
            }
        }
    }
    if ty == 443 {
        num = 1;
    }
    if ty == 444 {
        num = -1;
    }
    if ty == 212 {
        num = -1;
    }
    if ty == 213 {
        num = 129;
    }
    if ty == 214 {
        num = 1;
    }
    if ty == 215 {
        num = -6;
    }
    if ty == 325 {
        num = 81;
    }
    if ty == 251 {
        num = 189;
    }
    if ty == 252 {
        num = 190;
    }
    if ty == 253 {
        num = 191;
    }
    if ty == 254 {
        if fx < 72 {
            num = 3;
        } else if fx < 108 {
            num = 3;
            if env.rand_next(3) == 0 {
                num = 189;
            }
        } else if fx < 144 {
            num = 3;
            if env.rand_next(2) == 0 {
                num = 189;
            }
        } else {
            num = 3;
            if env.rand_next(4) != 0 {
                num = 189;
            }
        }
    }
    if ty == 467 {
        num = -1;
    }
    if ty == 21 {
        if fx >= 1008 {
            num = -1;
        } else if fx >= 612 {
            num = 11;
        } else if fx >= 576 {
            num = 148;
        } else if fx >= 540 {
            num = 26;
        } else if fx >= 504 {
            num = 126;
        } else if fx >= 468 {
            num = 116;
        } else if fx >= 432 {
            num = 7;
        } else if fx >= 396 {
            num = 11;
        } else if fx >= 360 {
            num = 10;
        } else if fx >= 324 {
            num = 79;
        } else if fx >= 288 {
            num = 78;
        } else {
            num = (if fx >= 252 {
                77
            } else {
                (if fx >= 216 {
                    1
                } else {
                    (if fx >= 180 {
                        7
                    } else {
                        (if fx >= 108 {
                            37
                        } else {
                            (if fx < 36 { 7 } else { 10 })
                        })
                    })
                })
            });
        }
    }
    num
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::*;

    /// (tile type, frameX, frameY, queued answers, expected `num`, expected draws); `num` starts at 0.
    #[test]
    fn part2_table() {
        let cases: &[(i32, i32, i32, &[i32], i32, &[(i32, i32)])] = &[
            (426, 0, 0, &[], 90, &[]), // gem lock
            (439, 0, 0, &[], 91, &[]),
            (438, 0, 0, &[], 86, &[]),
            (496, 0, 0, &[], 109, &[]),
            (186, 100, 0, &[], 26, &[]), // frameX <= 360
            (186, 400, 0, &[], 1, &[]),
            (186, 1350, 0, &[], 10, &[]),
            (186, 900, 0, &[], 9, &[]),
            (186, 1500, 0, &[], 80, &[]),
            (187, 100, 0, &[], 1, &[]),
            (187, 200, 0, &[], 38, &[]),
            (187, 2000, 0, &[], 240, &[]),
            (647, 54 * 3, 0, &[], 26, &[]),
            (648, 54 * 4, 36, &[], 30, &[]), // 4 + 35 = 39 -> 240? (see below)
            (105, 100, 0, &[], 1, &[]),
            (105, 1600, 0, &[], 148, &[]),
            (239, 18 * 22, 0, &[], 265, &[]),
            (239, 18 * 21, 0, &[], -1, &[]),
            (185, 36 * 5, 18, &[], 1, &[]),
            (185, 36 * 20, 18, &[], 87, &[]),
            (185, 18 * 40, 0, &[], 80, &[]),
            (649, 36 * 4, 18 * 2, &[], 0, &[]),
            (650, 18 * 73, 0, &[], 32, &[]),
            (650, 18 * 75, 0, &[], 40, &[]),
            (650, 18 * 74, 0, &[], 32, &[]),
            (650, 18 * 90, 0, &[], 0, &[]),
            (237, 0, 0, &[], 148, &[]),
            (15, 0, 0, &[], -1, &[]),
            (191, 0, 0, &[], 7, &[]),
            (137, 0, 18 * 2, &[], 148, &[]),
            (137, 0, 0, &[], 1, &[]),
            (137, 0, 18 * 9, &[], 1, &[]),
            (213, 0, 0, &[], 129, &[]),
            (215, 0, 0, &[], -6, &[]),
            (254, 0, 0, &[], 3, &[]),
            (254, 72, 0, &[0], 189, &[(0, 3)]),
            (254, 72, 0, &[1], 3, &[(0, 3)]),
            (254, 108, 0, &[0], 189, &[(0, 2)]),
            (254, 144, 0, &[0], 3, &[(0, 4)]),
            (254, 144, 0, &[2], 189, &[(0, 4)]),
            (21, 0, 0, &[], 7, &[]), // wooden chest
            (21, 36, 0, &[], 10, &[]),
            (21, 2000, 0, &[], -1, &[]),
        ];
        for &(ty, fx, fy, answers, want, draws) in cases {
            let mut env = Fake::new(answers);
            let got = run(&ctx(ty, fx, fy), &mut env, 0);
            // The one hand-checked row: 648 with frameX 216 and frameY 36 is group 39 (240).
            let want = if ty == 648 { 240 } else { want };
            assert_eq!(got, want, "type {ty} fx {fx} fy {fy}");
            assert_eq!(env.draws, draws, "draws of type {ty}");
            assert!(
                env.answers.is_empty(),
                "type {ty}: queued answers left over"
            );
        }
    }

    #[test]
    fn trunk_dust_follows_the_ground_below() {
        // A tree trunk (type 5) at frame 0 looks down for the first solid active tile and picks the dust by its type.
        for (ground, want) in [
            (23, 77),
            (60, 78),
            (70, 26),
            (109, 79),
            (199, 121),
            (147, 122),
            (2, 7),
        ] {
            let mut env = Fake::new(&[]);
            env.tiles.insert(
                (100, 203),
                DustTile {
                    active: true,
                    ty: ground,
                    solid: true,
                },
            );
            // two empty cells above the ground
            env.tiles.insert((100, 200), DustTile::default());
            env.tiles.insert(
                (100, 201),
                DustTile {
                    active: true,
                    ty: 5,
                    solid: false,
                },
            );
            env.tiles.insert((100, 202), DustTile::default());
            assert_eq!(run(&ctx(5, 0, 0), &mut env, 0), want, "ground {ground}");
        }
        // The walk reaches a null tile: no ground change, dust stays 7.
        let mut env = Fake::new(&[]);
        assert_eq!(run(&ctx(5, 0, 0), &mut env, 0), 7);
        // frameX 66 with frameY <= 45 looks one column to the right.
        let mut env = Fake::new(&[]);
        env.tiles.insert(
            (101, 200),
            DustTile {
                active: true,
                ty: 60,
                solid: true,
            },
        );
        assert_eq!(run(&ctx(5, 66, 0), &mut env, 0), 78);
        // Too close to the world edge: the column test is skipped.
        let mut env = Fake::new(&[]);
        let mut c = ctx(5, 0, 0);
        c.i = 3;
        assert_eq!(run(&c, &mut env, 0), 7);
        // Type 323 (palm trunk) walks down in its own column.
        let mut env = Fake::new(&[]);
        env.tiles.insert((100, 200), DustTile::default());
        env.tiles.insert((100, 201), DustTile::default());
        env.tiles.insert(
            (100, 202),
            DustTile {
                active: true,
                ty: 234,
                solid: true,
            },
        );
        assert_eq!(run(&ctx(323, 0, 0), &mut env, 0), 121);
    }
}
