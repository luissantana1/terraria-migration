//! Part 2 of `KillTile_GetItemDrops` (pristine `WorldGen.cs` 65318-66027). Generated from the pristine statements by a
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
        48 => {
            c.drop_item = 147;
        }
        49 => {
            c.drop_item = 148;
        }
        51 => {
            c.drop_item = 150;
        }
        697 => {
            c.drop_item = 5471;
        }
        53 => {
            c.drop_item = 169;
        }
        151 => {
            c.drop_item = 607;
        }
        152 => {
            c.drop_item = 609;
        }
        56 => {
            c.drop_item = 173;
        }
        57 => {
            c.drop_item = 172;
        }
        58 => {
            c.drop_item = 174;
        }
        70 => {
            c.drop_item = 176;
        }
        75 => {
            c.drop_item = 192;
        }
        76 => {
            c.drop_item = 214;
        }
        78 => {
            c.drop_item = 222;
        }
        81 => {
            c.drop_item = 275;
        }
        80 => {
            c.drop_item = 276;
        }
        188 => {
            c.drop_item = 276;
        }
        107 => {
            c.drop_item = 364;
        }
        108 => {
            c.drop_item = 365;
        }
        111 => {
            c.drop_item = 366;
        }
        150 => {
            c.drop_item = 604;
        }
        112 => {
            c.drop_item = 370;
        }
        116 => {
            c.drop_item = 408;
        }
        117 => {
            c.drop_item = 409;
        }
        118 => {
            c.drop_item = 412;
        }
        119 => {
            c.drop_item = 413;
        }
        120 => {
            c.drop_item = 414;
        }
        121 => {
            c.drop_item = 415;
        }
        122 => {
            c.drop_item = 416;
        }
        136 => {
            c.drop_item = 538;
        }
        385 => {
            c.drop_item = 3234;
        }
        141 => {
            c.drop_item = 580;
        }
        145 => {
            c.drop_item = 586;
        }
        146 => {
            c.drop_item = 591;
        }
        147 => {
            c.drop_item = 593;
        }
        148 => {
            c.drop_item = 594;
        }
        153 => {
            c.drop_item = 611;
        }
        154 => {
            c.drop_item = 612;
        }
        155 => {
            c.drop_item = 613;
        }
        156 => {
            c.drop_item = 614;
        }
        160 => {
            c.drop_item = 662;
        }
        175 => {
            c.drop_item = 717;
        }
        176 => {
            c.drop_item = 718;
        }
        177 => {
            c.drop_item = 719;
        }
        163 => {
            c.drop_item = 833;
        }
        164 => {
            c.drop_item = 834;
        }
        200 => {
            c.drop_item = 835;
        }
        210 => {
            c.drop_item = 937;
        }
        130 => {
            c.drop_item = 511;
        }
        131 => {
            c.drop_item = 512;
        }
        321 => {
            c.drop_item = 2503;
        }
        322 => {
            c.drop_item = 2504;
        }
        635 => {
            c.drop_item = 5215;
        }
        54 => {
            c.drop_item = 170;
        }
        326 => {
            c.drop_item = 2693;
        }
        327 => {
            c.drop_item = 2694;
        }
        458 => {
            c.drop_item = 3754;
        }
        459 => {
            c.drop_item = 3755;
        }
        345 => {
            c.drop_item = 2787;
        }
        708 => {
            c.drop_item = 5493;
        }
        328 => {
            c.drop_item = 2695;
        }
        329 => {
            c.drop_item = 2697;
        }
        507 => {
            c.drop_item = 4277;
        }
        508 => {
            c.drop_item = 4278;
        }
        722 => {
            c.drop_item = 5622;
        }
        734 => {
            c.drop_item = 5710;
        }
        735 => {
            c.drop_item = 5733;
        }
        736 => {
            c.drop_item = 5920;
        }
        737 => {
            c.drop_item = 5922;
        }
        738 => {
            c.drop_item = 5924;
        }
        739 => {
            c.drop_item = 5926;
        }
        740 => {
            c.drop_item = 5928;
        }
        741 => {
            c.drop_item = 5930;
        }
        742 => {
            c.drop_item = 5953;
        }
        743 => {
            c.drop_item = 5996;
        }
        744 => {
            c.drop_item = 6019;
        }
        745 => {
            c.drop_item = 6042;
        }
        746 => {
            c.drop_item = 6065;
        }
        747 => {
            c.drop_item = 6088;
        }
        748 => {
            c.drop_item = 6109;
        }
        749 => {
            c.drop_item = 6132;
        }
        750 => {
            c.drop_item = 6134;
        }
        255 | 256 | 257 | 258 | 259 | 260 | 261 => {
            c.drop_item = 1970 + ty - 255;
        }
        262 | 263 | 264 | 265 | 266 | 267 | 268 => {
            c.drop_item = 1970 + ty - 262;
        }
        59 | 60 | 661 | 662 => {
            c.drop_item = 176;
        }
        190 => {
            c.drop_item = 183;
        }
        63 | 64 | 65 | 66 | 67 | 68 => {
            c.drop_item = ty - 63 + 177;
        }
        566 => {
            c.drop_item = 999;
        }
        703 => match fx / 18 {
            6 | 7 => {
                c.drop_item = 208;
            }
            8 => {
                c.drop_item = 331;
            }
            9 => {
                c.drop_item = 223;
                c.no_prefix = true;
            }
            _ => {
                c.drop_item = 195;
            }
        },
        637 => {
            if env.rand_next(100) == 0 {
                c.drop_item = 5214;
            }
        }
        129 => {
            if fx >= 324 {
                c.drop_item = 4988;
            } else {
                c.drop_item = 502;
            }
        }
        3 => {
            if fx == 144 {
                c.drop_item = 5;
            } else if should_drop_seeds(env, x, y) {
                c.drop_item = 283;
            }
        }
        519 => {
            if fy == 90 && env.rand_next(2) == 0 {
                c.drop_item = 183;
            }
        }
        528 => {
            if env.rand_next(2) == 0 {
                c.drop_item = 183;
            }
        }
        110 => {
            if fx == 144 {
                c.drop_item = 5;
            }
        }
        24 => {
            if fx == 144 {
                c.drop_item = 60;
            }
        }
        201 => {
            if fx == 270 {
                c.drop_item = 2887;
            }
        }
        73 => {
            if should_drop_seeds(env, x, y) {
                c.drop_item = 283;
            }
        }
        52 | 62 | 382 => {
            if env.rand_next(2) == 0 && (env.call(op::PLAYER_CORDAGE, x, y, 0) != 0) {
                c.drop_item = 2996;
            }
        }
        693 => {
            c.drop_item = env.call(op::STALACTITE, x, y, fx / 18);
        }
        227 => {
            num = fx / 34;
            c.drop_item = 1107 + num;
            if num >= 8 && num <= 11 {
                c.drop_item = 3385 + num - 8;
            }
        }
        4 => {
            num = fy / 22;
            match num {
                0 => {
                    c.drop_item = 8;
                }
                8 => {
                    c.drop_item = 523;
                }
                9 => {
                    c.drop_item = 974;
                }
                10 => {
                    c.drop_item = 1245;
                }
                11 => {
                    c.drop_item = 1333;
                }
                12 => {
                    c.drop_item = 2274;
                }
                13 => {
                    c.drop_item = 3004;
                }
                14 => {
                    c.drop_item = 3045;
                }
                15 => {
                    c.drop_item = 3114;
                }
                16 => {
                    c.drop_item = 4383;
                }
                17 => {
                    c.drop_item = 4384;
                }
                18 => {
                    c.drop_item = 4385;
                }
                19 => {
                    c.drop_item = 4386;
                }
                20 => {
                    c.drop_item = 4387;
                }
                21 => {
                    c.drop_item = 4388;
                }
                22 => {
                    c.drop_item = 5293;
                }
                23 => {
                    c.drop_item = 5353;
                }
                _ => {
                    c.drop_item = 426 + num;
                }
            }
        }
        239 => {
            num = fx / 18;
            if num == 0 {
                c.drop_item = 20;
            }
            if num == 1 {
                c.drop_item = 703;
            }
            if num == 2 {
                c.drop_item = 22;
            }
            if num == 3 {
                c.drop_item = 704;
            }
            if num == 4 {
                c.drop_item = 21;
            }
            if num == 5 {
                c.drop_item = 705;
            }
            if num == 6 {
                c.drop_item = 19;
            }
            if num == 7 {
                c.drop_item = 706;
            }
            if num == 8 {
                c.drop_item = 57;
            }
            if num == 9 {
                c.drop_item = 117;
            }
            if num == 10 {
                c.drop_item = 175;
            }
            if num == 11 {
                c.drop_item = 381;
            }
            if num == 12 {
                c.drop_item = 1184;
            }
            if num == 13 {
                c.drop_item = 382;
            }
            if num == 14 {
                c.drop_item = 1191;
            }
            if num == 15 {
                c.drop_item = 391;
            }
            if num == 16 {
                c.drop_item = 1198;
            }
            if num == 17 {
                c.drop_item = 1006;
            }
            if num == 18 {
                c.drop_item = 1225;
            }
            if num == 19 {
                c.drop_item = 1257;
            }
            if num == 20 {
                c.drop_item = 1552;
            }
            if num == 21 {
                c.drop_item = 3261;
            }
            if num == 22 {
                c.drop_item = 3467;
            }
        }
        380 => {
            num = fy / 18;
            c.drop_item = 3215 + num;
        }
        5 | 596 | 616 | 634 => {
            let mut bonus_wood: bool = false;
            let mut drop_is_wood: bool = false;
            env.call4(op::TREE_DROPS, x, y, c.drop_item, c.secondary_item);
            drop_is_wood = env.out(0) != 0;
            bonus_wood = env.out(1) != 0;
            c.drop_item = env.out(2);
            c.secondary_item = env.out(3);
            if bonus_wood {
                c.drop_item_stack += 1;
            }
            if (env.call(op::EXTRA_WOOD, 0, 0, 0) != 0) & drop_is_wood {
                c.drop_item_stack *= 2;
            }
        }
        323 => {
            c.drop_item = 2504;
            if (env.call(op::TENTH_ANNIVERSARY, 0, 0, 0) != 0) {
                c.drop_item_stack += env.rand_range(2, 5);
            }
            if fx <= 132 && fx >= 88 {
                c.secondary_item = 27;
            }
            let mut j: i32 = y;
            while matches!(env.tile(x, j), Some(t) if !t.active || !t.solid) {
                j += 1;
            }
            if matches!(env.tile(x, j), Some(t) if t.active) {
                match env.tile(x, j).map_or(0, |t| t.ty) {
                    234 => {
                        c.drop_item = 911;
                    }
                    116 => {
                        c.drop_item = 621;
                    }
                    112 => {
                        c.drop_item = 619;
                    }
                    _ => {}
                }
            }
            if (env.call(op::EXTRA_WOOD, 0, 0, 0) != 0) {
                c.drop_item_stack *= 3;
            }
        }
        171 => {
            if fx >= 10 {
                env.call(op::XMAS, x, y, 0);
                env.call(op::XMAS, x, y, 1);
                env.call(op::XMAS, x, y, 2);
                env.call(op::XMAS, x, y, 3);
            }
        }
        324 => match fy / 22 {
            0 => {
                c.drop_item = 2625;
            }
            1 => {
                c.drop_item = 2626;
            }
            2 => {
                c.drop_item = 4072;
            }
            3 => {
                c.drop_item = 4073;
            }
            4 => {
                c.drop_item = 4071;
            }
            _ => {}
        },
        419 => match fx / 18 {
            0 => {
                c.drop_item = 3602;
            }
            1 => {
                c.drop_item = 3618;
            }
            2 => {
                c.drop_item = 3663;
            }
            _ => {}
        },
        428 => {
            match fy / 18 {
                0 => {
                    c.drop_item = 3630;
                }
                1 => {
                    c.drop_item = 3632;
                }
                2 => {
                    c.drop_item = 3631;
                }
                3 => {
                    c.drop_item = 3626;
                }
                _ => {}
            }
            env.call(op::DESTROY_PLATE, x, y, 0);
        }
        420 => match fy / 18 {
            0 => {
                c.drop_item = 3603;
            }
            1 => {
                c.drop_item = 3604;
            }
            2 => {
                c.drop_item = 3605;
            }
            3 => {
                c.drop_item = 3606;
            }
            4 => {
                c.drop_item = 3607;
            }
            5 => {
                c.drop_item = 3608;
            }
            _ => {}
        },
        650 => {
            num = fx / 18;
            if num < 6 {
                c.drop_item = 3;
                return;
            }
            if num < 12 {
                c.drop_item = 2;
                return;
            }
            if num < 20 {
                c.drop_item = 154;
                return;
            }
            if num < 28 {
                c.drop_item = 154;
                return;
            }
            if num < 36 {
                c.drop_item = 9;
                return;
            }
            if num < 42 {
                c.drop_item = 593;
                return;
            }
            if num < 48 {
                c.drop_item = 664;
                return;
            }
            if num < 54 {
                c.drop_item = 150;
                return;
            }
            if num < 60 {
                c.drop_item = 3271;
                return;
            }
            if num < 66 {
                c.drop_item = 3086;
                return;
            }
            if num < 72 {
                c.drop_item = 3081;
                return;
            }
            if num < 73 {
                c.drop_item = 62;
                return;
            }
            match num {
                73 | 74 | 76 | 78 | 79 | 80 | 81 => {
                    c.drop_item = 169;
                }
                _ => {
                    if num == 75 || num == 77 {
                        c.drop_item = 276;
                    }
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::*;

    fn drops(ty: i32, fx: i32, fy: i32, answers: &[i32], calls: &[(i32, i32)], setup: impl FnOnce(&mut Fake)) -> (Drops, Fake) {
        let mut env = Fake::new(answers);
        for &(o, v) in calls {
            env.calls.insert(o, v);
        }
        setup(&mut env);
        let mut c = Drops::default();
        run(&mut c, &mut env, &ctx(ty, fx, fy));
        (c, env)
    }

    #[test]
    fn part2_arms() {
        let d = |ty, fx, fy| drops(ty, fx, fy, &[], &[], |_| {}).0.drop_item;
        assert_eq!(d(255, 0, 0), 1970);
        assert_eq!(d(261, 0, 0), 1976);
        assert_eq!(d(262, 0, 0), 1970);
        assert_eq!(d(63, 0, 0), 177);
        assert_eq!(d(68, 0, 0), 182);
        assert_eq!(d(703, 18 * 6, 0), 208);
        assert_eq!(d(703, 0, 0), 195);
        assert_eq!(d(129, 324, 0), 4988);
        assert_eq!(d(129, 0, 0), 502);
        assert_eq!(d(4, 0, 22 * 3), 429); // torch default: 426 + 3
        assert_eq!(d(4, 0, 22 * 9), 974);
        assert_eq!(d(380, 0, 18 * 2), 3217);
        assert_eq!(d(227, 34 * 9, 0), 3386); // 3385 + 9 - 8
        assert_eq!(d(227, 34 * 2, 0), 1109);
        assert_eq!(d(239, 18 * 9, 0), 117);
        assert_eq!(d(650, 18 * 3, 0), 3);
        assert_eq!(d(650, 18 * 75, 0), 276);
        assert_eq!(d(650, 18 * 73, 0), 169);
        assert_eq!(d(650, 18 * 90, 0), 0);
        assert_eq!(d(24, 144, 0), 60);
        assert_eq!(d(110, 144, 0), 5);
        assert_eq!(d(201, 270, 0), 2887);
        // 637 draws Next(100)
        let (c, env) = drops(637, 0, 0, &[0], &[], |_| {});
        assert_eq!((c.drop_item, env.draws()), (5214, vec![(0, 100)]));
        // 519 stops at the && before the draw unless frameY == 90; 528 always draws
        let (c, env) = drops(519, 0, 0, &[], &[], |_| {});
        assert_eq!((c.drop_item, env.draws().len()), (0, 0));
        let (c, env) = drops(519, 0, 90, &[0], &[], |_| {});
        assert_eq!((c.drop_item, env.draws()), (183, vec![(0, 2)]));
        let (c, _) = drops(528, 0, 0, &[1], &[], |_| {});
        assert_eq!(c.drop_item, 0);
        // 3 (a plant): seeds helper draws Next(2), then asks the player for the sack items (281, then 986)
        let (c, env) = drops(3, 0, 0, &[0], &[(op::PLAYER_HAS_ITEM, 1)], |_| {});
        assert_eq!(c.drop_item, 283);
        assert_eq!(env.events, vec![Ev::Rand(0, 2), Ev::Call(op::PLAYER_HAS_ITEM, 100, 200, 281, 0)]);
        let (c, env) = drops(3, 0, 0, &[1], &[], |_| {});
        assert_eq!(c.drop_item, 0);
        assert_eq!(env.events, vec![Ev::Rand(0, 2)]);
        let (c, env) = drops(73, 0, 0, &[0], &[], |_| {});
        assert_eq!((c.drop_item, env.events.len()), (0, 3)); // draw, has 281 = no, has 986 = no
        // 52: the draw first, the player's cordage only when it is 0
        let (c, env) = drops(52, 0, 0, &[0], &[(op::PLAYER_CORDAGE, 1)], |_| {});
        assert_eq!(c.drop_item, 2996);
        assert_eq!(env.events, vec![Ev::Rand(0, 2), Ev::Call(op::PLAYER_CORDAGE, 100, 200, 0, 0)]);
        let (_, env) = drops(52, 0, 0, &[1], &[], |_| {});
        assert_eq!(env.events, vec![Ev::Rand(0, 2)]);
        // 693 asks for the stalactite echo drop with frameX / 18
        let (c, env) = drops(693, 36, 0, &[], &[(op::STALACTITE, 4141)], |_| {});
        assert_eq!((c.drop_item, env.events), (4141, vec![Ev::Call(op::STALACTITE, 100, 200, 2, 0)]));
    }

    #[test]
    fn trees_xmas_and_trunks() {
        // A tree (5): the helper fills dropItem, secondaryItem and the two flags (outs).
        let mut env = Fake::new(&[]);
        env.outs = vec![1, 1, 9, 27];
        env.calls.insert(op::EXTRA_WOOD, 1);
        let mut c = Drops::default();
        run(&mut c, &mut env, &ctx(5, 0, 0));
        // bonusWood: stack 2; ShouldDropExtraWood & dropIsWood: doubled.
        assert_eq!((c.drop_item, c.secondary_item, c.drop_item_stack), (9, 27, 4));
        // A palm trunk (323): tenth anniversary adds Next(2, 5); the ground below picks the item; extra wood triples.
        let mut env = Fake::new(&[3]);
        env.calls.insert(op::TENTH_ANNIVERSARY, 1);
        env.calls.insert(op::EXTRA_WOOD, 1);
        env.tiles.insert((100, 200), DustTile { active: true, ty: 234, solid: true });
        let mut c = Drops::default();
        run(&mut c, &mut env, &ctx(323, 100, 0));
        assert_eq!((c.drop_item, c.drop_item_stack, c.secondary_item), (911, (1 + 3) * 3, 27));
        // A Christmas tree with frameX >= 10 drops four ornaments in order.
        let mut env = Fake::new(&[]);
        run(&mut Drops::default(), &mut env, &ctx(171, 10, 0));
        assert_eq!(env.events, (0..4).map(|k| Ev::Call(op::XMAS, 100, 200, k, 0)).collect::<Vec<_>>());
        // A pressure plate (428) asks the plate helper after choosing the item.
        let mut env = Fake::new(&[]);
        let mut c = Drops::default();
        run(&mut c, &mut env, &ctx(428, 0, 54));
        assert_eq!((c.drop_item, env.events), (3626, vec![Ev::Call(op::DESTROY_PLATE, 100, 200, 0, 0)]));
    }
}
