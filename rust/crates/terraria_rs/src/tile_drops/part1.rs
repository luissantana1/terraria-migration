//! Part 1 of `KillTile_GetItemDrops` (pristine `WorldGen.cs` 64608-65317). Generated from the pristine statements by a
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
    if include_large {
        match ty {
            21 | 467 => {
                c.drop_item = env.call(op::CHESTS, x, y, ty);
            }
            88 => {
                num = fx / 54;
                c.drop_item = env.call(op::DRESSERS, num, 0, 0);
            }
            215 => {
                num = fx / 54;
                c.drop_item = env.call(op::CAMPFIRE, num, 0, 0);
            }
            _ => {}
        }
    }
    match ty {
        668 => {
            c.drop_item = 5400;
        }
        659 => {
            c.drop_item = 5349;
        }
        667 => {
            c.drop_item = 5398;
        }
        179 | 180 | 181 | 182 | 183 | 381 | 534 | 536 | 539 | 625 | 627 => {
            c.drop_item = 3;
        }
        512 | 513 | 514 | 515 | 516 | 517 | 535 | 537 | 540 | 626 | 628 => {
            c.drop_item = 129;
        }
        0 | 2 | 109 | 199 | 477 | 492 => {
            c.drop_item = 2;
        }
        633 => {
            c.drop_item = 172;
        }
        426 => {
            c.drop_item = 3621;
        }
        430 => {
            c.drop_item = 3633;
        }
        431 => {
            c.drop_item = 3634;
        }
        432 => {
            c.drop_item = 3635;
        }
        433 => {
            c.drop_item = 3636;
        }
        434 => {
            c.drop_item = 3637;
        }
        727 => {
            c.drop_item = 5674;
        }
        728 => {
            c.drop_item = 5675;
        }
        729 => {
            c.drop_item = 5676;
        }
        730 => {
            c.drop_item = 5677;
        }
        731 => {
            c.drop_item = 5678;
        }
        732 => {
            c.drop_item = 5679;
        }
        427 => {
            c.drop_item = 3622;
        }
        435 => {
            c.drop_item = 3638;
        }
        436 => {
            c.drop_item = 3639;
        }
        437 => {
            c.drop_item = 3640;
        }
        438 => {
            c.drop_item = 3641;
        }
        439 => {
            c.drop_item = 3642;
        }
        446 => {
            c.drop_item = 3736;
        }
        447 => {
            c.drop_item = 3737;
        }
        448 => {
            c.drop_item = 3738;
        }
        449 => {
            c.drop_item = 3739;
        }
        450 => {
            c.drop_item = 3740;
        }
        451 => {
            c.drop_item = 3741;
        }
        368 => {
            c.drop_item = 3086;
        }
        369 => {
            c.drop_item = 3087;
        }
        367 => {
            c.drop_item = 3081;
        }
        379 => {
            c.drop_item = 3214;
        }
        353 => {
            c.drop_item = 2996;
        }
        365 => {
            c.drop_item = 3077;
        }
        366 => {
            c.drop_item = 3078;
        }
        357 => {
            c.drop_item = 3066;
        }
        1 => {
            c.drop_item = 3;
        }
        442 => {
            c.drop_item = 3707;
        }
        383 => {
            c.drop_item = 620;
        }
        315 => {
            c.drop_item = 2435;
        }
        641 => {
            c.drop_item = 5306;
        }
        330 => {
            c.drop_item = 71;
        }
        331 => {
            c.drop_item = 72;
        }
        332 => {
            c.drop_item = 73;
        }
        333 => {
            c.drop_item = 74;
        }
        408 => {
            c.drop_item = 3460;
        }
        409 => {
            c.drop_item = 3461;
        }
        669 => {
            c.drop_item = 5401;
        }
        670 => {
            c.drop_item = 5402;
        }
        671 => {
            c.drop_item = 5403;
        }
        672 => {
            c.drop_item = 5404;
        }
        673 => {
            c.drop_item = 5405;
        }
        674 => {
            c.drop_item = 5406;
        }
        675 => {
            c.drop_item = 5407;
        }
        676 => {
            c.drop_item = 5408;
        }
        677 => {
            c.drop_item = 5417;
        }
        678 => {
            c.drop_item = 5419;
        }
        679 => {
            c.drop_item = 5421;
        }
        680 => {
            c.drop_item = 5423;
        }
        681 => {
            c.drop_item = 5425;
        }
        682 => {
            c.drop_item = 5427;
        }
        683 => {
            c.drop_item = 5433;
        }
        684 => {
            c.drop_item = 5435;
        }
        685 => {
            c.drop_item = 5429;
        }
        686 => {
            c.drop_item = 5431;
        }
        687 => {
            c.drop_item = 5439;
        }
        688 => {
            c.drop_item = 5440;
        }
        689 => {
            c.drop_item = 5441;
        }
        690 => {
            c.drop_item = 5442;
        }
        691 => {
            c.drop_item = 5443;
        }
        692 => {
            c.drop_item = 5444;
        }
        666 => {
            c.drop_item = 5395;
        }
        415 => {
            c.drop_item = 3573;
        }
        416 => {
            c.drop_item = 3574;
        }
        417 => {
            c.drop_item = 3575;
        }
        418 => {
            c.drop_item = 3576;
        }
        421 => {
            c.drop_item = 3609;
        }
        422 => {
            c.drop_item = 3610;
        }
        498 => {
            c.drop_item = 4139;
        }
        424 => {
            c.drop_item = 3616;
        }
        445 => {
            c.drop_item = 3725;
        }
        429 => {
            c.drop_item = 3629;
        }
        272 => {
            c.drop_item = 1344;
        }
        273 => {
            c.drop_item = 2119;
        }
        274 => {
            c.drop_item = 2120;
        }
        618 => {
            c.drop_item = 4962;
        }
        460 => {
            c.drop_item = 3756;
        }
        541 => {
            c.drop_item = 4392;
        }
        630 => {
            c.drop_item = 5137;
        }
        631 => {
            c.drop_item = 5138;
        }
        472 => {
            c.drop_item = 3951;
        }
        473 => {
            c.drop_item = 3953;
        }
        726 => {
            c.drop_item = 929;
        }
        474 => {
            c.drop_item = 3955;
        }
        478 => {
            c.drop_item = 4050;
        }
        479 => {
            c.drop_item = 4051;
        }
        496 => {
            c.drop_item = 4091;
        }
        495 => {
            c.drop_item = 4090;
        }
        346 => {
            c.drop_item = 2792;
        }
        347 => {
            c.drop_item = 2793;
        }
        348 => {
            c.drop_item = 2794;
        }
        350 => {
            c.drop_item = 2860;
        }
        336 => {
            c.drop_item = 2701;
        }
        340 => {
            c.drop_item = 2751;
        }
        341 => {
            c.drop_item = 2752;
        }
        342 => {
            c.drop_item = 2753;
        }
        343 => {
            c.drop_item = 2754;
        }
        344 => {
            c.drop_item = 2755;
        }
        351 => {
            c.drop_item = 2868;
        }
        500 => {
            c.drop_item = 4229;
        }
        501 => {
            c.drop_item = 4230;
        }
        502 => {
            c.drop_item = 4231;
        }
        503 => {
            c.drop_item = 4232;
        }
        546 | 557 => {
            c.drop_item = 4422;
        }
        561 => {
            c.drop_item = 4554;
        }
        574 => {
            c.drop_item = 4717;
        }
        575 => {
            c.drop_item = 4718;
        }
        576 => {
            c.drop_item = 4719;
        }
        577 => {
            c.drop_item = 4720;
        }
        578 => {
            c.drop_item = 4721;
        }
        562 => {
            c.drop_item = 4564;
        }
        571 => {
            c.drop_item = 4564;
            c.drop_item_stack = env.rand_range(1, 3);
        }
        563 => {
            c.drop_item = 4547;
        }
        251 => {
            c.drop_item = 1725;
        }
        252 => {
            c.drop_item = 1727;
        }
        253 => {
            c.drop_item = 1729;
        }
        325 => {
            c.drop_item = 2692;
        }
        370 => {
            c.drop_item = 3100;
        }
        396 => {
            c.drop_item = 3271;
        }
        400 => {
            c.drop_item = 3276;
        }
        401 => {
            c.drop_item = 3277;
        }
        403 => {
            c.drop_item = 3339;
        }
        397 => {
            c.drop_item = 3272;
        }
        398 => {
            c.drop_item = 3274;
        }
        399 => {
            c.drop_item = 3275;
        }
        402 => {
            c.drop_item = 3338;
        }
        404 => {
            c.drop_item = 3347;
        }
        407 => {
            c.drop_item = 3380;
        }
        579 => {
            c.drop_item = 4761;
        }
        593 => {
            c.drop_item = 4868;
        }
        624 => {
            c.drop_item = 5114;
        }
        700 => {
            c.drop_item = 5114;
            c.no_prefix = true;
        }
        656 => {
            c.drop_item = 5333;
        }
        701 => {
            c.drop_item = 5333;
        }
        170 => {
            c.drop_item = 1872;
        }
        284 => {
            c.drop_item = 2173;
        }
        214 => {
            c.drop_item = 85;
        }
        213 => {
            c.drop_item = 965;
        }
        211 => {
            c.drop_item = 947;
        }
        6 => {
            c.drop_item = 11;
        }
        7 => {
            c.drop_item = 12;
        }
        8 => {
            c.drop_item = 13;
        }
        9 => {
            c.drop_item = 14;
        }
        202 => {
            c.drop_item = 824;
        }
        234 => {
            c.drop_item = 1246;
        }
        226 => {
            c.drop_item = 1101;
        }
        224 => {
            c.drop_item = 1103;
        }
        36 => {
            c.drop_item = 1869;
        }
        311 => {
            c.drop_item = 2260;
        }
        312 => {
            c.drop_item = 2261;
        }
        313 => {
            c.drop_item = 2262;
        }
        229 => {
            c.drop_item = 1125;
        }
        230 => {
            c.drop_item = 1127;
        }
        221 => {
            c.drop_item = 1104;
        }
        222 => {
            c.drop_item = 1105;
        }
        223 => {
            c.drop_item = 1106;
        }
        248 => {
            c.drop_item = 1589;
        }
        249 => {
            c.drop_item = 1591;
        }
        250 => {
            c.drop_item = 1593;
        }
        191 => {
            c.drop_item = 9;
        }
        203 => {
            c.drop_item = 836;
        }
        204 => {
            c.drop_item = 880;
        }
        166 => {
            c.drop_item = 699;
        }
        167 => {
            c.drop_item = 700;
        }
        168 => {
            c.drop_item = 701;
        }
        169 => {
            c.drop_item = 702;
        }
        123 => {
            c.drop_item = 424;
        }
        124 => {
            c.drop_item = 480;
        }
        157 => {
            c.drop_item = 619;
        }
        158 => {
            c.drop_item = 620;
        }
        159 => {
            c.drop_item = 621;
        }
        161 => {
            c.drop_item = 664;
        }
        206 => {
            c.drop_item = 883;
        }
        232 => {
            c.drop_item = 1150;
        }
        198 => {
            c.drop_item = 775;
        }
        314 => {
            c.drop_item = env.call(op::MINECART, 0, 0, 0);
        }
        189 => {
            c.drop_item = 751;
        }
        717 => {
            c.drop_item = 5569;
        }
        718 => {
            c.drop_item = 5570;
        }
        719 => {
            c.drop_item = 5571;
        }
        195 => {
            c.drop_item = 763;
        }
        194 => {
            c.drop_item = 154;
        }
        193 => {
            c.drop_item = 762;
        }
        196 => {
            c.drop_item = 765;
        }
        197 => {
            c.drop_item = 767;
        }
        22 => {
            c.drop_item = 56;
        }
        140 => {
            c.drop_item = 577;
        }
        23 => {
            c.drop_item = 2;
        }
        25 => {
            c.drop_item = 61;
        }
        30 => {
            c.drop_item = 9;
        }
        208 => {
            c.drop_item = 911;
        }
        372 => {
            c.drop_item = 3117;
        }
        646 => {
            c.drop_item = 5322;
        }
        371 => {
            c.drop_item = 3113;
        }
        174 => {
            c.drop_item = 713;
        }
        37 => {
            c.drop_item = 116;
        }
        38 => {
            c.drop_item = 129;
        }
        39 => {
            c.drop_item = 131;
        }
        40 => {
            c.drop_item = 133;
        }
        41 => {
            c.drop_item = 134;
        }
        43 => {
            c.drop_item = 137;
        }
        44 => {
            c.drop_item = 139;
        }
        45 => {
            c.drop_item = 141;
        }
        46 => {
            c.drop_item = 143;
        }
        47 => {
            c.drop_item = 145;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::*;

    fn drops(ty: i32, fx: i32, fy: i32, large: bool, answers: &[i32], calls: &[(i32, i32)]) -> (Drops, Fake) {
        let mut env = Fake::new(answers);
        for &(o, v) in calls {
            env.calls.insert(o, v);
        }
        let mut c = Drops::default();
        let mut cx = ctx(ty, fx, fy);
        cx.include_large = large;
        run(&mut c, &mut env, &cx);
        (c, env)
    }

    #[test]
    fn part1_plain_and_random_arms() {
        let d = |ty| drops(ty, 0, 0, false, &[], &[]).0;
        assert_eq!(d(0).drop_item, 2); // dirt
        assert_eq!(d(2).drop_item, 2); // grass
        assert_eq!(d(1).drop_item, 3); // stone
        assert_eq!(d(179).drop_item, 3); // moss
        assert_eq!(d(512).drop_item, 129); // gem-moss block
        assert_eq!(d(6).drop_item, 11); // iron ore
        assert_eq!(d(8).drop_item, 13); // gold ore
        assert_eq!(d(633).drop_item, 172);
        assert_eq!(d(668).drop_item, 5400);
        assert_eq!(d(750).drop_item, 0); // not in part 1: part 3 or none
        // 571 draws Next(1, 3) for the stack
        let (c, env) = drops(571, 0, 0, false, &[2], &[]);
        assert_eq!((c.drop_item, c.drop_item_stack), (4564, 2));
        assert_eq!(env.draws(), vec![(1, 3)]);
        // 700 sets noPrefix
        let c = drops(700, 0, 0, false, &[], &[]).0;
        assert_eq!((c.drop_item, c.no_prefix), (5114, true));
        // 314 asks the minecart helper
        let (c, env) = drops(314, 0, 0, false, &[], &[(op::MINECART, 1234)]);
        assert_eq!(c.drop_item, 1234);
        assert_eq!(env.events, vec![Ev::Call(op::MINECART, 0, 0, 0, 0)]);
    }

    #[test]
    fn large_objects_only_with_the_flag() {
        // A chest drops through the helper only when includeLargeObjectDrops is set.
        let (c, env) = drops(21, 0, 0, false, &[], &[(op::CHESTS, 48)]);
        assert_eq!(c.drop_item, 0);
        assert!(env.events.is_empty());
        let (c, env) = drops(21, 0, 0, true, &[], &[(op::CHESTS, 48)]);
        assert_eq!(c.drop_item, 48);
        assert_eq!(env.events, vec![Ev::Call(op::CHESTS, 100, 200, 21, 0)]);
        // A dresser asks with frameX / 54; a campfire the same.
        let (c, env) = drops(88, 108, 0, true, &[], &[(op::DRESSERS, 7)]);
        assert_eq!((c.drop_item, env.events.clone()), (7, vec![Ev::Call(op::DRESSERS, 2, 0, 0, 0)]));
        let (c, env) = drops(215, 54, 0, true, &[], &[(op::CAMPFIRE, 9)]);
        assert_eq!((c.drop_item, env.events), (9, vec![Ev::Call(op::CAMPFIRE, 1, 0, 0, 0)]));
    }
}
