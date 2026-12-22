//! Part 1 of `KillTile_MakeTileDust` (pristine `WorldGen.cs` 67340-68232): the first third of the per-tile-type chain.
//! Generated from the pristine statements by a mechanical translation (`num` is vanilla's `num`, the dust type;
//! `ty`, `fx`, `fy` are `tileCache.type`, `frameX`, `frameY`).
#![allow(
    unused_variables,
    unused_assignments,
    unused_mut,
    unused_parens,
    clippy::all
)]
use super::*;

/// The statements from `int num = 0;` to the `switch` on the tile type that follows the `tileCache.type == 440` chain; returns `num`.
pub fn run(c: &Ctx, env: &mut dyn DustEnv) -> i32 {
    let (i, j, ty, fx, fy) = (c.i, c.j, c.ty, c.fx, c.fy);
    let mut num: i32 = 0;
    if ty == 216 {
        num = -1;
    }
    if ty == 324 {
        num = (if fy != 0 { 281 + fx / 18 } else { 280 });
    }
    if ty == 216 {
        num = -1;
    }
    if ty == 335 {
        num = -1;
    }
    if ty == 338 {
        num = -1;
    }
    if ty == 0 {
        num = 0;
    }
    if ty == 192 {
        num = 3;
    }
    if ty == 208 {
        num = 126;
    } else if ty == 408 || ty == 409 {
        num = 265;
    } else if ty == 669 {
        num = 314;
    } else if ty == 670 {
        num = 315;
    } else if ty == 671 {
        num = 316;
    } else if ty == 672 {
        num = 317;
    } else if ty == 673 {
        num = 318;
    } else if ty == 674 {
        num = 319;
    } else if ty == 675 {
        num = 320;
    } else if ty == 676 {
        num = 321;
    }
    if ty == 16 {
        num = 1;
        if fx >= 36 {
            num = 82;
        }
    } else if ty == 415 || ty == 500 {
        num = 6;
    } else if ty == 416 || ty == 501 {
        num = 61;
    } else if ty == 417 || ty == 502 {
        num = 242;
    } else if ty == 418 || ty == 503 {
        num = 135;
    } else if ty == 474 {
        num = 18;
    }
    if ty == 1
        || ty == 17
        || ty == 38
        || ty == 39
        || ty == 41
        || ty == 43
        || ty == 44
        || ty == 481
        || ty == 482
        || ty == 483
        || ty == 48
        || tile_stone(ty)
        || ty == 85
        || ty == 90
        || ty == 92
        || ty == 96
        || ty == 97
        || ty == 99
        || ty == 117
        || ty == 130
        || ty == 131
        || ty == 132
        || ty == 135
        || ty == 142
        || ty == 143
        || ty == 144
        || ty == 210
        || ty == 207
        || ty == 235
        || ty == 247
        || ty == 272
        || ty == 273
        || ty == 283
        || ty == 410
        || ty == 480
        || ty == 509
        || ty == 618
        || ty == 657
        || ty == 658
        || ty == 677
        || ty == 678
        || ty == 679
        || ty == 720
        || ty == 721
        || ty == 725
        || ty == 733
    {
        num = 1;
    }
    if ty == 753 {
        num = -1;
    }
    if ty == 379 {
        num = 257;
    }
    if ty == 751 || ty == 752 {
        num = -1;
    }
    if ty == 311 {
        num = 207;
    }
    if ty == 312 {
        num = 208;
    }
    if ty == 313 {
        num = 209;
    }
    if ty == 104 {
        num = -1;
    }
    if ty == 95 || ty == 98 || ty == 100 || ty == 174 || ty == 173 {
        num = 6;
    }
    if ty == 30
        || ty == 86
        || ty == 94
        || ty == 106
        || ty == 114
        || ty == 124
        || ty == 128
        || ty == 269
    {
        num = 7;
    }
    if ty == 372 {
        num = 242;
    }
    if ty == 646 {
        num = 29;
    }
    if ty == 49 {
        num = 29;
    }
    if ty == 371 {
        num = 243;
    }
    if ty == 334 {
        num = 7;
    }
    match ty {
        10 | 11 | 87 | 89 | 93 | 139 | 209 | 319 | 320 | 386 | 387 | 390 | 405 | 406 | 411
        | 412 | 419 | 420 | 421 | 422 | 423 | 424 | 425 | 428 | 429 | 441 | 442 | 445 | 446
        | 447 | 448 | 449 | 450 | 451 | 452 | 453 | 455 | 456 | 457 | 462 | 463 | 464 | 465
        | 466 | 468 | 476 | 486 | 487 | 489 | 490 | 491 | 493 | 494 | 497 | 510 | 511 | 520
        | 521 | 522 | 523 | 524 | 525 | 526 | 527 | 531 | 545 | 547 | 548 | 560 | 564 | 565
        | 567 | 572 | 579 | 591 | 592 | 593 | 594 | 613 | 614 | 621 | 622 | 623 | 624 | 630
        | 631 | 656 | 700 | 701 | 726 => {
            num = -1;
        }
        668 => {
            num = 0;
        }
        407 => {
            num = 10;
        }
        454 => {
            num = 139;
        }
        41 | 481 | 677 => {
            num = 275;
        }
        43 | 482 | 678 => {
            num = 276;
        }
        44 | 483 | 679 => {
            num = 277;
        }
        473 => {
            num = 82;
        }
        472 | 546 | 557 => {
            num = 8;
        }
        498 => {
            num = 30;
        }
        517 | 687 => {
            num = 258;
        }
        535 | 689 => {
            num = 299;
        }
        537 | 690 => {
            num = 300;
        }
        540 | 688 => {
            num = 301;
        }
        626 | 691 => {
            num = 305;
        }
        184 => {
            let mut num2: i32 = fx / 22;
            num = match num2 {
                5 => 258,
                6 => 299,
                7 => 300,
                8 => 301,
                9 => 305,
                10 => 267,
                _ => 93 + num2,
            };
        }
        515 => {
            num = 96;
        }
        516 => {
            num = 97;
        }
        514 => {
            num = 95;
        }
        513 => {
            num = 94;
        }
        512 => {
            num = 93;
        }
        541 => {
            num = 226;
        }
        590 => {
            num = 1;
        }
        583 => {
            num = (if env.rand_next(10) != 0 { 1 } else { 87 });
        }
        584 => {
            num = (if env.rand_next(10) != 0 { 1 } else { 86 });
        }
        585 => {
            num = (if env.rand_next(10) != 0 { 1 } else { 88 });
        }
        586 => {
            num = (if env.rand_next(10) != 0 { 1 } else { 89 });
        }
        587 => {
            num = (if env.rand_next(10) != 0 { 1 } else { 90 });
        }
        588 => {
            num = (if env.rand_next(10) != 0 { 1 } else { 91 });
        }
        589 => {
            num = (if env.rand_next(10) != 0 { 1 } else { 138 });
        }
        595 => {
            num = 78;
        }
        596 => {
            num = 78;
        }
        615 => {
            num = 78;
        }
        616 => {
            num = 78;
        }
        633 => {
            num = (if env.rand_next(6) != 0 { 237 } else { 36 });
        }
        637 | 638 => {
            num = 237;
        }
        634 => {
            num = (if env.rand_next(10) != 0 { 36 } else { 31 });
            if env.rand_next(12) == 0 {
                num = 6;
            }
        }
        _ => {}
    }
    if tile_moss(ty) {
        if ty == 381 {
            num = 258;
        } else if ty == 534 {
            num = 299;
        } else if ty == 536 {
            num = 300;
        } else if ty == 539 {
            num = 301;
        } else if ty == 625 {
            num = 305;
        } else {
            num = (if ty != 627 { ty - 179 + 93 } else { 267 });
        }
    }
    if ty == 240 {
        let mut num3: i32 = fx / 54;
        if fy >= 54 {
            num3 += 36 * (fy / 54);
        }
        num = 7;
        if num3 == 16 || num3 == 17 {
            num = 26;
        }
        if num3 >= 46 && num3 <= 49 {
            num = -1;
        }
        if num3 == 100 {
            num = -1;
        }
    }
    if ty == 241 {
        num = 1;
    }
    if ty == 242 {
        num = -1;
    }
    if ty == 529 {
        num = match tile_type(env, i, j + 1) {
            116 => 47,
            234 => 125,
            112 => 17,
            _ => {
                (if i >= BEACH_DISTANCE && i <= env.max_tiles_x() - BEACH_DISTANCE {
                    289
                } else {
                    290
                })
            }
        };
    }
    if ty == 356 {
        num = -1;
    }
    if ty == 663 {
        num = -1;
    }
    if ty == 351 {
        num = -1;
    }
    if ty == 246 {
        num = -1;
    }
    if ty == 36 {
        num = -1;
    }
    if ty == 365 {
        num = 239;
    }
    if ty == 366 {
        num = 30;
    }
    if ty == 504 {
        num = -1;
    }
    if ty == 357 || ty == 367 || ty == 561 {
        num = 236;
    }
    if ty == 368 || ty == 369 || ty == 576 {
        num = 240;
    }
    if ty == 170 {
        num = 196;
    }
    if ty == 315 {
        num = 225;
    }
    if ty == 641 {
        num = (if env.rand_next(2) != 0 { 161 } else { 243 });
    }
    if ty == 659 {
        num = 308;
    }
    if ty == 667 {
        num = 308;
    }
    if ty == 346 {
        num = 128;
    }
    if ty == 347 {
        num = 117;
    }
    if ty == 348 {
        num = 42;
    }
    if ty == 350 {
        num = 226;
    }
    if ty == 370 {
        num = (if env.rand_next(2) != 0 { 23 } else { 6 });
    }
    if ty == 171 {
        num = (if env.rand_next(2) != 0 { -1 } else { 196 });
    }
    if ty == 326 {
        num = 13;
    }
    if ty == 327 {
        num = 13;
    }
    if ty == 345 {
        num = 13;
    }
    if ty == 708 {
        num = 13;
    }
    if ty == 458 {
        num = 13;
    }
    if ty == 459 {
        num = 13;
    }
    if ty == 336 {
        num = 6;
    }
    if ty == 340 {
        num = 75;
    }
    if ty == 341 {
        num = 65;
    }
    if ty == 342 {
        num = 135;
    }
    if ty == 343 {
        num = 169;
    }
    if ty == 344 {
        num = 156;
    }
    if ty == 328 {
        num = 13;
    }
    if ty == 329 {
        num = 13;
    }
    if ty == 507 {
        num = 13;
    }
    if ty == 508 {
        num = 13;
    }
    if ty == 562 {
        num = 273;
    }
    if ty == 571 {
        num = 40;
    }
    if ty == 563 {
        num = 273;
    }
    if ty == 330 {
        num = 9;
    }
    if ty == 331 {
        num = 11;
    }
    if ty == 332 {
        num = 19;
    }
    if ty == 333 {
        num = 11;
    }
    if ty == 722 {
        num = 57;
    }
    if ty == 734 {
        num = 0;
    }
    if ty == 735 {
        num = 10;
    }
    if ty == 736 {
        num = 277;
    }
    if ty == 737 {
        num = 26;
    }
    if ty == 738 {
        num = 277;
    }
    if ty == 739 {
        num = 68;
    }
    if ty == 740 {
        num = 1;
    }
    if ty == 741 {
        num = 78;
    }
    match ty {
        750 => {
            num = 26;
        }
        749 => {
            num = 1;
        }
        748 => {
            num = 13;
        }
        747 => {
            num = 10;
        }
        746 => {
            num = 148;
        }
        745 => {
            num = 26;
        }
        744 => {
            num = 78;
        }
        742 => {
            num = 96;
        }
        743 => {
            num = 236;
        }
        _ => {}
    }
    if ty == 101 {
        num = -1;
    }
    if ty == 19 {
        num = match fy / 18 {
            0 => 7,
            1 => 77,
            2 => 78,
            3 => 79,
            4 => 26,
            5 => 126,
            6 => 275,
            7 => 277,
            8 => 276,
            9 => 1,
            10 => 214,
            11 => 214,
            12 => 214,
            13 => 109,
            14 => 13,
            15 => 189,
            16 => 191,
            17 => 215,
            18 => 26,
            19 => 214,
            20 => 4,
            21 => 10,
            22 => 32,
            23 => 78,
            24 => 147,
            25 => 40,
            26 => 226,
            27 => 23,
            28 => 240,
            29 => 236,
            30 => 68 + env.rand_next(3),
            31 => 10,
            32 => 78,
            33 => 148,
            34 => 5,
            35 => 80,
            37 => 18,
            38 => 6,
            39 => 61,
            40 => 242,
            41 => 135,
            42 => 287,
            44 => 273,
            45 => 243,
            46 => 243,
            47 => 36,
            48 => 226,
            49 => 16,
            50 => 309,
            _ => 1,
        };
    }
    if ty == 79 {
        let mut num4: i32 = fy / 36;
        if num4 != 0 {
            if num4 == 1 {
                num = 77;
            } else if num4 == 2 {
                num = 78;
            } else if num4 == 3 {
                num = 79;
            } else if num4 == 4 {
                num = 126;
            } else {
                num = (if num4 == 8 {
                    109
                } else {
                    (if num4 < 9 { 1 } else { -1 })
                });
            }
        } else {
            num = 7;
        }
    }
    if ty == 18 {
        match fx / 36 {
            0 => {
                num = 7;
            }
            1 => {
                num = 77;
            }
            2 => {
                num = 78;
            }
            3 => {
                num = 79;
            }
            4 => {
                num = 26;
            }
            5 => {
                num = 40;
            }
            6 => {
                num = 5;
            }
            7 => {
                num = 26;
            }
            8 => {
                num = 4;
            }
            9 => {
                num = 126;
            }
            10 => {
                num = 148;
            }
            11 | 12 | 13 => {
                num = 1;
            }
            14 => {
                num = 109;
            }
            15 => {
                num = 126;
            }
            _ => {
                num = -1;
            }
        }
    }
    if ty == 14 || ty == 87 || ty == 88 || ty == 469 {
        num = -1;
    }
    if ty >= 255 && ty <= 261 {
        let mut num5: i32 = ty - 255;
        num = 86 + num5;
        if num5 == 6 {
            num = 138;
        }
    }
    if ty >= 262 && ty <= 268 {
        let mut num6: i32 = ty - 262;
        num = 86 + num6;
        if num6 == 6 {
            num = 138;
        }
    }
    if ty == 178 {
        let mut num7: i32 = fx / 18;
        num = 86 + num7;
        if num7 == 6 {
            num = 138;
        }
    }
    if ty == 440 {
        num = match fx / 54 {
            0 => 90,
            1 => 88,
            2 => 89,
            3 => 87,
            4 => 86,
            5 => 91,
            6 => 138,
            _ => -1,
        };
        if fy < 54 {
            num = -1;
        }
    }
    num
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::*;

    /// (tile type, frameX, frameY, queued answers, expected `num`, expected draws)
    #[test]
    fn part1_table() {
        let cases: &[(i32, i32, i32, &[i32], i32, &[(i32, i32)])] = &[
            (0, 0, 0, &[], 0, &[]),                          // dirt
            (1, 0, 0, &[], 1, &[]),                          // stone
            (3, 0, 0, &[], 0, &[]),                          // plant: part 3 sets it, part 1 leaves 0
            (16, 0, 0, &[], 1, &[]),                         // anvil
            (16, 36, 0, &[], 82, &[]),                       // anvil, second frame
            (324, 0, 0, &[], 280, &[]),                      // starfish row 0
            (324, 36, 18, &[], 283, &[]),                    // 281 + 36/18
            (583, 0, 0, &[0], 87, &[(0, 10)]),               // gem stone block: rare dust
            (583, 0, 0, &[7], 1, &[(0, 10)]),
            (633, 0, 0, &[0], 36, &[(0, 6)]),
            (633, 0, 0, &[1], 237, &[(0, 6)]),
            (634, 0, 0, &[0, 0], 6, &[(0, 10), (0, 12)]),    // two draws, the second may override
            (634, 0, 0, &[0, 5], 31, &[(0, 10), (0, 12)]),
            (634, 0, 0, &[4, 5], 36, &[(0, 10), (0, 12)]),
            (184, 22 * 5, 0, &[], 258, &[]),
            (184, 22 * 2, 0, &[], 95, &[]),                  // 93 + 2
            (184, 22 * 10, 0, &[], 267, &[]),
            (381, 0, 0, &[], 258, &[]),                      // moss
            (183, 0, 0, &[], 93 + 183 - 179, &[]),
            (627, 0, 0, &[], 267, &[]),
            (240, 54 * 16, 0, &[], 26, &[]),                 // painting 16
            (240, 54 * 46, 0, &[], -1, &[]),
            (19, 0, 18 * 30, &[2], 70, &[(0, 3)]),           // platform 30: 68 + Next(3)
            (19, 0, 18 * 7, &[], 277, &[]),
            (79, 0, 36 * 2, &[], 78, &[]),                   // bed
            (18, 36 * 14, 0, &[], 109, &[]),                 // workbench
            (255, 0, 0, &[], 86, &[]),                       // gemspark
            (261, 0, 0, &[], 138, &[]),
            (178, 18 * 6, 0, &[], 138, &[]),                 // gem: 86 + 6 then 138
            (440, 54 * 1, 54, &[], 88, &[]),
            (440, 54 * 1, 0, &[], -1, &[]),                  // frameY < 54
        ];
        for &(ty, fx, fy, answers, want, draws) in cases {
            let mut env = Fake::new(answers);
            let got = run(&ctx(ty, fx, fy), &mut env);
            assert_eq!(got, want, "type {ty} fx {fx} fy {fy}");
            assert_eq!(env.draws, draws, "draws of type {ty}");
            assert!(env.answers.is_empty(), "type {ty}: queued answers left over");
        }
    }

    #[test]
    fn corrupted_chains_keep_vanilla_order() {
        // Type 216 gets -1 twice and a later non-matching chain leaves it alone.
        let mut env = Fake::new(&[]);
        assert_eq!(run(&ctx(216, 0, 0), &mut env), -1);
        // Type 529 asks the tile below: sand-like 116 gives 47, an unknown type uses the beach test.
        let mut env = Fake::new(&[]);
        env.tiles.insert((100, 201), DustTile { active: true, ty: 116, solid: true });
        assert_eq!(run(&ctx(529, 0, 0), &mut env), 47);
        let mut env = Fake::new(&[]);
        env.tiles.insert((100, 201), DustTile { active: true, ty: 2, solid: true });
        assert_eq!(run(&ctx(529, 0, 0), &mut env), 290); // i = 100 is inside the beach strip (100 < 380)
    }
}
