//! Part 3 of `KillTile_GetItemDrops` (pristine `WorldGen.cs` 66028-66743). Generated from the pristine statements by a
//! mechanical translation, then read against them and checked by `tools/tile-drops-diff.sh`. Arms are exclusive by tile type, so each part is its
//! own `match ty` and an arm's `break` out of vanilla's one switch is a `return` here.
#![allow(
    unused_variables,
    unused_assignments,
    unused_mut,
    unused_parens,
    clippy::all
)]
use super::*;

pub fn run(c: &mut Drops, env: &mut dyn DropEnv, cx: &Ctx) {
    let (x, y, ty, fx, fy, include_large) = (cx.x, cx.y, cx.ty, cx.fx, cx.fy, cx.include_large);
    let mut num: i32 = 0;
    match ty {
        476 => {
            c.drop_item = 4040;
        }
        494 => {
            c.drop_item = 4089;
        }
        423 => {
            env.call(op::SENSOR_KILL, x, y, 0);
            match fy / 18 {
                0 => {
                    c.drop_item = 3613;
                }
                1 => {
                    c.drop_item = 3614;
                }
                2 => {
                    c.drop_item = 3615;
                }
                3 => {
                    c.drop_item = 3726;
                }
                4 => {
                    c.drop_item = 3727;
                }
                5 => {
                    c.drop_item = 3728;
                }
                6 => {
                    c.drop_item = 3729;
                }
                _ => {}
            }
        }
        520 => {
            c.drop_item = 4326;
        }
        225 => {
            if env.rand_next(3) == 0 {
                env.call(op::HONEY_SET, 0, 0, 0);

                return;
            }
            c.drop_item = 1124;
            if env.call(op::NET_MODE, 0, 0, 0) != 1 && env.rand_next(2) == 0 {
                let mut num3: i32 = 1;
                if env.rand_next(3) == 0 {
                    num3 = 2;
                }
                for _ in 0..num3 {
                    let mut ty2: i32 = env.rand_range(210, 212);
                    let mut num4: i32 = env.call(op::NEW_BEE, x, y, ty2);
                    let vx: i32 = env.rand_range(-200, 201);
                    let vy: i32 = env.rand_range(-200, 201);
                    env.call(op::SET_NPC_VEL, num4, vx, vy);
                }
            }
        }
        178 => match fx / 18 {
            0 => {
                c.drop_item = 181;
            }
            1 => {
                c.drop_item = 180;
            }
            2 => {
                c.drop_item = 177;
            }
            3 => {
                c.drop_item = 179;
            }
            4 => {
                c.drop_item = 178;
            }
            5 => {
                c.drop_item = 182;
            }
            6 => {
                c.drop_item = 999;
            }
            _ => {}
        },
        149 => {
            if fx == 0 || fx == 54 {
                c.drop_item = 596;
            } else if fx == 18 || fx == 72 {
                c.drop_item = 597;
            } else if fx == 36 || fx == 90 {
                c.drop_item = 598;
            }
        }
        13 => {
            num = fx / 18;
            c.drop_item = env.call(op::BOTTLES, num, 0, 0);
        }
        19 => {
            num = fy / 18;
            c.drop_item = env.call(op::PLATFORMS, num, 0, 0);
        }
        33 => {
            num = fy / 22;
            c.drop_item = env.call(op::CANDLES, num, 0, 0);
        }
        137 => {
            num = fy / 18;
            if num == 0 {
                c.drop_item = 539;
            }
            if num == 1 {
                c.drop_item = 1146;
            }
            if num == 2 {
                c.drop_item = 1147;
            }
            if num == 3 {
                c.drop_item = 1148;
            }
            if num == 4 {
                c.drop_item = 1149;
            }
            if num == 5 {
                c.drop_item = 5135;
            }
        }
        135 => {
            num = fy / 18;
            if num == 0 {
                c.drop_item = 529;
            }
            if num == 1 {
                c.drop_item = 541;
            }
            if num == 2 {
                c.drop_item = 542;
            }
            if num == 3 {
                c.drop_item = 543;
            }
            if num == 4 {
                c.drop_item = 852;
            }
            if num == 5 {
                c.drop_item = 853;
            }
            if num == 6 {
                c.drop_item = 1151;
            }
        }
        144 => {
            if fx == 0 {
                c.drop_item = 583;
            }
            if fx == 18 {
                c.drop_item = 584;
            }
            if fx == 36 {
                c.drop_item = 585;
            }
            if fx == 54 {
                c.drop_item = 4484;
            }
            if fx == 72 {
                c.drop_item = 4485;
            }
        }
        61 | 74 => {
            if fx == 144 && ty == 61 {
                c.drop_item = 331;
                c.drop_item_stack = env.rand_range(2, 4);
            } else if fx == 162 && ty == 61 {
                c.drop_item = 223;
            } else if fx >= 108 && fx <= 126 && ty == 61 && env.rand_next(20) == 0 {
                c.drop_item = 208;
            } else if env.rand_next(100) == 0 {
                c.drop_item = 195;
            }
        }
        71 | 72 => {
            if env.rand_next(40) == 0 {
                c.drop_item = 194;
            } else if env.rand_next(2) == 0 {
                c.drop_item = 183;
            }
        }
        50 => {
            if fx == 90 {
                c.drop_item = 165;
            } else {
                c.drop_item = 149;
            }
        }
        707 => {
            if fx == 90 {
                c.drop_item = 165;
                c.no_prefix = true;
            } else {
                c.drop_item = 149;
            }
        }
        83 | 84 => {
            num = fx / 18;
            c.drop_item = 313 + num;
            let mut num2: i32 = 307 + num;
            if num == 6 {
                c.drop_item = 2358;
                num2 = 2357;
            }
            let mut flag: bool = (env.call(op::HERB, ty, num, y) != 0);
            if (env.call(op::PLAYER_REGROWTH, x, y, 0) != 0) {
                c.drop_item_stack = env.rand_range(1, 3);
                c.secondary_item = num2;
                c.secondary_item_stack = env.rand_range(1, 6);
            } else if flag {
                c.secondary_item = num2;
                c.secondary_item_stack = env.rand_range(1, 4);
            }
        }
        589 => {
            set_gem_tree_drops(env, c, fx, fy, 999, 4857);
            if c.drop_item == 3 {
                c.drop_item_stack = env.rand_range(1, 3);
            }
        }
        584 => {
            set_gem_tree_drops(env, c, fx, fy, 181, 4852);
            if c.drop_item == 3 {
                c.drop_item_stack = env.rand_range(1, 3);
            }
        }
        583 => {
            set_gem_tree_drops(env, c, fx, fy, 180, 4851);
            if c.drop_item == 3 {
                c.drop_item_stack = env.rand_range(1, 3);
            }
        }
        586 => {
            set_gem_tree_drops(env, c, fx, fy, 179, 4854);
            if c.drop_item == 3 {
                c.drop_item_stack = env.rand_range(1, 3);
            }
        }
        585 => {
            set_gem_tree_drops(env, c, fx, fy, 177, 4853);
            if c.drop_item == 3 {
                c.drop_item_stack = env.rand_range(1, 3);
            }
        }
        587 => {
            set_gem_tree_drops(env, c, fx, fy, 178, 4855);
            if c.drop_item == 3 {
                c.drop_item_stack = env.rand_range(1, 3);
            }
        }
        588 => {
            set_gem_tree_drops(env, c, fx, fy, 182, 4856);
            if c.drop_item == 3 {
                c.drop_item_stack = env.rand_range(1, 3);
            }
        }
        10 | 11 | 12 | 14 | 15 | 16 | 17 | 18 | 20 | 21 | 26 | 27 | 28 | 29 | 31 | 32 | 34 | 35
        | 42 | 55 | 69 | 77 | 79 | 82 | 85 | 86 | 87 | 88 | 89 | 90 | 91 | 92 | 93 | 94 | 95
        | 96 | 97 | 98 | 99 | 100 | 101 | 102 | 103 | 104 | 105 | 106 | 113 | 114 | 115 | 125
        | 126 | 127 | 128 | 132 | 133 | 134 | 138 | 139 | 142 | 143 | 162 | 165 | 172 | 173
        | 184 | 185 | 186 | 187 | 192 | 205 | 207 | 209 | 212 | 215 | 216 | 217 | 218 | 219
        | 220 | 228 | 231 | 233 | 235 | 236 | 237 | 238 | 240 | 241 | 242 | 243 | 244 | 245
        | 246 | 247 | 254 | 269 | 270 | 271 | 275 | 276 | 277 | 278 | 279 | 280 | 281 | 282
        | 283 | 285 | 286 | 287 | 288 | 289 | 290 | 291 | 292 | 293 | 294 | 295 | 296 | 297
        | 298 | 299 | 300 | 301 | 302 | 303 | 304 | 305 | 306 | 307 | 308 | 309 | 310 | 316
        | 317 | 318 | 319 | 320 | 334 | 335 | 337 | 338 | 339 | 349 | 352 | 354 | 355 | 356
        | 358 | 359 | 360 | 361 | 362 | 363 | 364 | 373 | 374 | 375 | 376 | 377 | 378 | 384
        | 386 | 387 | 388 | 389 | 390 | 391 | 392 | 393 | 394 | 395 | 405 | 406 | 410 | 411
        | 412 | 413 | 414 | 425 | 440 | 441 | 443 | 444 | 452 | 453 | 454 | 455 | 456 | 457
        | 461 | 462 | 463 | 464 | 465 | 466 | 467 | 468 | 469 | 470 | 471 | 475 | 480 | 481
        | 482 | 483 | 484 | 485 | 486 | 487 | 488 | 489 | 490 | 491 | 493 | 497 | 499 | 504
        | 505 | 506 | 509 | 510 | 511 | 518 | 521 | 522 | 523 | 524 | 525 | 526 | 527 | 529
        | 530 | 531 | 532 | 533 | 538 | 542 | 543 | 544 | 545 | 547 | 548 | 549 | 550 | 551
        | 552 | 553 | 554 | 555 | 556 | 558 | 559 | 560 | 564 | 565 | 567 | 568 | 569 | 570
        | 572 | 573 | 580 | 581 | 582 | 590 | 591 | 592 | 594 | 595 | 597 | 598 | 599 | 600
        | 601 | 602 | 603 | 604 | 605 | 606 | 607 | 608 | 609 | 610 | 611 | 612 | 613 | 614
        | 615 | 617 | 619 | 620 | 621 | 622 | 623 | 629 | 632 | 636 | 638 | 639 | 640 | 642
        | 643 | 644 | 645 | 647 | 648 | 649 | 651 | 652 | 653 | 654 | 655 | 657 | 658 | 660
        | 663 | 664 | 665 | 694 | 695 | 696 | 698 | 699 | 702 | 704 | 705 | 706 | 709 | 710
        | 711 | 712 | 713 | 714 | 715 | 716 | 720 | 721 | 723 | 724 | 725 | 733 => {}
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::*;

    fn drops(ty: i32, fx: i32, fy: i32, answers: &[i32], calls: &[(i32, i32)]) -> (Drops, Fake) {
        let mut env = Fake::new(answers);
        for &(o, v) in calls {
            env.calls.insert(o, v);
        }
        let mut c = Drops::default();
        run(&mut c, &mut env, &ctx(ty, fx, fy));
        (c, env)
    }

    #[test]
    fn honey_block_and_bees() {
        // 225 (hive): Next(3) == 0 turns the block into honey and stops: no item, no bees.
        let (c, env) = drops(225, 0, 0, &[0], &[]);
        assert_eq!((c.drop_item, env.events), (0, vec![Ev::Rand(0, 3), Ev::Call(op::HONEY_SET, 0, 0, 0, 0)]));
        // Otherwise the item 1124; on a server (netMode 2) Next(2) == 0 spawns bees: Next(3) chooses 1 or 2, then per bee
        // type draw, NewNPC, two velocity draws, the velocity write.
        let (c, env) = drops(225, 0, 0, &[1, 0, 2, 210, -5, 7], &[(op::NET_MODE, 2), (op::NEW_BEE, 33)]);
        assert_eq!(c.drop_item, 1124);
        assert_eq!(
            env.events,
            vec![
                Ev::Rand(0, 3),
                Ev::Call(op::NET_MODE, 0, 0, 0, 0),
                Ev::Rand(0, 2),
                Ev::Rand(0, 3),
                Ev::Rand(210, 212),
                Ev::Call(op::NEW_BEE, 100, 200, 210, 0),
                Ev::Rand(-200, 201),
                Ev::Rand(-200, 201),
                Ev::Call(op::SET_NPC_VEL, 33, -5, 7, 0),
            ]
        );
        // A client (netMode 1) never reaches the bee draw.
        let (c, env) = drops(225, 0, 0, &[1], &[(op::NET_MODE, 1)]);
        assert_eq!((c.drop_item, env.draws().len()), (1124, 1));
        // Two bees when Next(3) == 0.
        let (_, env) = drops(225, 0, 0, &[1, 0, 0, 210, 0, 0, 211, 1, 1], &[(op::NET_MODE, 0)]);
        assert_eq!(env.events.iter().filter(|e| matches!(e, Ev::Call(o, ..) if *o == op::NEW_BEE)).count(), 2);
    }

    #[test]
    fn herbs_gems_and_helpers() {
        // Bottles, platforms and candles ask the table helpers with their style.
        assert_eq!(drops(13, 36, 0, &[], &[(op::BOTTLES, 31)]).0.drop_item, 31);
        assert_eq!(drops(19, 0, 18 * 4, &[], &[(op::PLATFORMS, 32)]).1.events, vec![Ev::Call(op::PLATFORMS, 4, 0, 0, 0)]);
        assert_eq!(drops(33, 0, 22 * 3, &[], &[]).1.events, vec![Ev::Call(op::CANDLES, 3, 0, 0, 0)]);
        // Sensors kill their logic entry first.
        let (c, env) = drops(423, 0, 18, &[], &[]);
        assert_eq!((c.drop_item, env.events), (3614, vec![Ev::Call(op::SENSOR_KILL, 100, 200, 0, 0)]));
        // Herbs (83, 84): the closest player's regrowth staff gives two draws for the herb and the seed; a harvestable herb gives one.
        let (c, env) = drops(83, 18 * 2, 0, &[2, 5], &[(op::PLAYER_REGROWTH, 1)]);
        assert_eq!((c.drop_item, c.drop_item_stack, c.secondary_item, c.secondary_item_stack), (315, 2, 309, 5));
        assert_eq!(env.draws(), vec![(1, 3), (1, 6)]);
        let (c, env) = drops(84, 18 * 6, 0, &[3], &[(op::HERB, 1)]);
        assert_eq!((c.drop_item, c.secondary_item, c.secondary_item_stack), (2358, 2357, 3));
        assert_eq!(env.draws(), vec![(1, 4)]);
        let (c, env) = drops(83, 0, 0, &[], &[]);
        assert_eq!((c.drop_item, c.secondary_item, env.draws().len()), (313, 0, 0));
        // Gem trees: Next(10) == 0 gives the gem; otherwise stone with a stack Next(1, 3); the seed draw needs frames >= (22, 198).
        let (c, env) = drops(589, 0, 0, &[0, 2], &[]);
        assert_eq!((c.drop_item, c.drop_item_stack), (999, 1));
        assert_eq!(env.draws(), vec![(0, 10)]);
        let (c, env) = drops(583, 22, 198, &[3, 0, 2], &[]);
        assert_eq!((c.drop_item, c.drop_item_stack, c.secondary_item), (3, 2, 4851));
        assert_eq!(env.draws(), vec![(0, 10), (0, 2), (1, 3)]);
        // Jungle plant (61/74) draws up to three times; the hive and 71/72 draw too.
        let (c, env) = drops(61, 144, 0, &[3], &[]);
        assert_eq!((c.drop_item, c.drop_item_stack, env.draws()), (331, 3, vec![(2, 4)]));
        let (c, env) = drops(61, 108, 0, &[0], &[]);
        assert_eq!((c.drop_item, env.draws()), (208, vec![(0, 20)]));
        let (c, env) = drops(71, 0, 0, &[0], &[]);
        assert_eq!((c.drop_item, env.draws()), (194, vec![(0, 40)]));
        let (c, env) = drops(71, 0, 0, &[1, 0], &[]);
        assert_eq!((c.drop_item, env.draws()), (183, vec![(0, 40), (0, 2)]));
        assert_eq!(drops(707, 90, 0, &[], &[]).0.no_prefix, true);
        assert_eq!(drops(50, 90, 0, &[], &[]).0.drop_item, 165);
    }
}
