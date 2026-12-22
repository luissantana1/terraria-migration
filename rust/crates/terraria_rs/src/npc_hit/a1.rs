//! Part a1 of `NPC.HitEffect` (pristine NPC.cs 82662-83705): the town NPCs' party hats, `daybreak`, 686, 690, 594, 661, 521, 668, 636, 657,
//! 658-660, 667, 676 and the Old One's Army chain 552-578, 618-620, 541, 546. Statement for statement in vanilla's order; every block reads the
//! NPC again (a `Transform` changes the type the later blocks see).

use super::*;

pub fn run(e: &mut impl HitEnv, hd: i32, dmg: f64) {
    party_hat(e);
    daybreak(e);
    let n = e.n();
    if n.ty == 686 && n.life <= 0 {
        balloon_pop(e, 1143);
        if e.n().net_mode != 1 {
            let n = e.n();
            e.set_npc_pos(n.who, add(n.bottom(), (0.0, 48.0)));
            e.call(call::TRANSFORM, 680);
            if e.call(call::GET_UNLOCKED_SLIME_PURPLE, 0) == 0 {
                e.call(call::SET_UNLOCKED_SLIME_PURPLE, 1);
                if e.n().net_mode == 2 {
                    e.call(call::SEND_DATA, 7);
                }
            }
        }
    }
    if e.n().ty == 690 {
        for _ in 0..10 {
            e.dust_full(1, hd as f32, -1.0, 0, DEFAULT, 1.2);
        }
    }
    let n = e.n();
    if n.ty == 594 && n.life <= 0 {
        let num5 = 1125i32.wrapping_add(cs_int(n.ai[2] - 1.0).wrapping_mul(3));
        balloon_pop(e, num5);
        let s = windy_balloon_slave(e);
        if s >= 0 {
            e.set_npc_f(s, npcf::AI, 0, 0.0);
            let (x, y) = (e.npc_f(s, npcf::POS_X, 0), e.npc_f(s, npcf::POS_Y, 0));
            e.set_npc_pos(s, (x, y - 10.0));
            e.npc_set(s, npcf::NET_UPDATE, 0, 1, 0);
        }
    }
    let n = e.n();
    if n.ty == 661 {
        if n.life > 0 {
            let lim = per_hit(&n, dmg, 100.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                if e.rand_next(5) == 0 {
                    prism_dust(e, i, false);
                }
                i += 1;
            }
        } else {
            let mut i = 0i32;
            while (i as f32) < 100.0 {
                if e.rand_next(5) == 0 {
                    prism_dust(e, i, true);
                }
                i += 1;
            }
        }
    }
    let n = e.n();
    if n.ty == 521 {
        let lim = if n.life > 0 { per_hit(&n, dmg, 200.0) } else { 200.0 };
        let mut i = 0i32;
        while (i as f64) < lim {
            let vy = e.n().vel_y;
            let d = e.dust_direct(228, 6i32.wrapping_mul(hd) as f32, vy, 0, TRANSPARENT, 3.0);
            e.set_no_gravity(d, true);
            e.dust_vel_mul(d, 5.0);
            i += 1;
        }
    }
    let n = e.n();
    if n.ty == 668 {
        if n.life > 0 {
            let lim = per_hit(&n, dmg, 100.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                e.dust_full(5, hd as f32, -1.0, 0, DEFAULT, 1.2);
                i += 1;
            }
        } else {
            let num16 = 15;
            let v7 = sub(n.pos(), (num16 as f32, num16 as f32));
            for _ in 0..120 {
                let d = e.dust_at(v7, n.width + num16 * 2, n.height + num16 * 2, 5, 0.0, 0.0, 0, DEFAULT, 1.5);
                let v = e.next_vector2_circular(4.0, 4.0);
                e.set_dust_vel(d, v);
            }
            let v8 = mul(n.vel(), 0.6);
            let s = n.scale;
            e.gore(add(n.bottom(), (-10.0, 0.0)), v8, 1274, s);
            e.gore(add(n.bottom(), (10.0, 0.0)), v8, 1274, s);
            e.gore(n.center(), v8, 1272, s);
            e.gore(add(n.center(), (-10.0, 0.0)), v8, 1273, s);
            e.gore(add(n.center(), (10.0, 0.0)), v8, 1273, s);
            e.gore(n.top(), v8, 1270, s);
            e.gore(n.top(), v8, 1271, s);
        }
    }
    let n = e.n();
    if n.ty == 636 {
        if n.life > 0 {
            let lim = per_hit(&n, dmg, 100.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                if e.rand_next(2) == 0 {
                    e.dust(67, hd as f32, -1.0);
                } else {
                    e.dust(69, hd as f32, -1.0);
                }
                i += 1;
            }
        } else {
            for _ in 0..50 {
                if e.rand_next(2) == 0 {
                    e.dust(67, hd as f32, -1.0);
                } else {
                    e.dust(69, 2i32.wrapping_mul(hd) as f32, -1.0);
                }
            }
            let v9 = mul(n.vel(), 0.6);
            let (p, s) = (n.pos(), n.scale);
            for (off, ty) in [((10.0, -20.0), 1262), ((10.0, 40.0), 1263), ((50.0, 20.0), 1264), ((-10.0, -20.0), 1265)] {
                e.gore(add(p, off), v9, ty, s);
            }
            e.gore(p, v9, 1266, s);
            for (off, ty) in [((-20.0, -20.0), 1267), ((-20.0, 10.0), 1268), ((60.0, -20.0), 1267), ((60.0, 10.0), 1268)] {
                e.gore(add(p, off), v9, ty, s);
            }
        }
    }
    let n = e.n();
    if n.ty == 657 {
        if n.life <= 0 {
            e.gore(n.pos(), n.vel(), 1259, 0.8);
            e.gore(add(n.pos(), mul(n.size(), 0.5)), n.vel(), 1259, 0.8);
            e.gore(n.pos(), n.vel(), 1258, n.scale);
            let num21 = 10;
            for _ in 0..150 {
                let c = with_alpha(queen_slime_dust_color(e), 200);
                let n = e.n();
                let sx = 8.0 * e.next_float_direction();
                let sy = -2.0 + 6.0 * e.next_float_direction();
                let sc = 1.0 + e.next_float() * 0.5;
                let d = e.dust_at(sub(n.pos(), (num21 as f32, num21 as f32)), n.width + num21 * 2, n.height + num21 * 2, 4, sx, sy, 50, c, sc);
                e.dust_vel_mul(d, 0.65);
                e.dust_vel_add(d, mul(n.vel(), 0.5));
                if e.rand_next(5) == 0 {
                    e.set_no_gravity(d, true);
                    e.dust_scale_mul(d, 1.2);
                }
            }
        } else {
            for _ in 0..12 {
                let c = with_alpha(queen_slime_dust_color(e), 150);
                let d = e.dust_full(4, 2i32.wrapping_mul(hd) as f32, -1.0, 50, c, 1.0);
                e.dust_vel_mul(d, 0.3);
                let v = e.n().vel();
                e.dust_vel_add(d, mul(v, 0.3));
                if e.rand_next(3) == 0 {
                    e.set_no_gravity(d, true);
                    e.dust_scale_mul(d, 1.2);
                }
            }
        }
    }
    let n = e.n();
    if n.ty >= 658 && n.ty <= 660 {
        let mut num26 = 7;
        let mut num27 = 1.0f32;
        let mut num28 = 4;
        let mut c = rgba(78, 136, 255, 150);
        if n.ty == 659 {
            num28 = 243;
            c = DEFAULT;
        }
        if n.ty == 660 {
            c = rgba(150, 100, 200, 150);
        }
        if n.life <= 0 {
            num27 = 1.5;
            num26 = 40;
            if n.ty == 660 {
                e.gore(n.pos(), n.vel(), 1260, n.scale);
                e.gore(n.pos(), n.vel(), 1260, n.scale);
            }
        }
        for _ in 0..num26 {
            let d = e.dust_full(num28, 2i32.wrapping_mul(hd) as f32, -1.0, 80, c, num27);
            if e.rand_next(3) != 0 {
                e.set_no_gravity(d, true);
            }
        }
    }
    let n = e.n();
    if n.ty == 667 {
        let mut num31 = 7;
        let mut num32 = 1.1f32;
        if n.life <= 0 {
            num32 = 1.5;
            num31 = 40;
            for _ in 0..8 {
                let g = e.gore((n.pos_x, n.center().1 - 10.0), (0.0, 0.0), 1218, 1.0);
                let vx = e.rand_range(1, 10) as f32 * 0.3 * 2.5 * hd as f32;
                let vy = 0.0 - (3.0 + e.rand_next(4) as f32 * 0.3);
                e.set_gore_vel(g, (vx, vy));
            }
        } else {
            for _ in 0..3 {
                let g = e.gore((n.pos_x, n.center().1 - 10.0), (0.0, 0.0), 1218, 1.0);
                let vx = e.rand_range(1, 10) as f32 * 0.3 * 2.0 * hd as f32;
                let vy = 0.0 - (2.5 + e.rand_next(4) as f32 * 0.3);
                e.set_gore_vel(g, (vx, vy));
            }
        }
        for _ in 0..num31 {
            let d = e.dust_full(10, 2i32.wrapping_mul(hd) as f32, -1.0, 80, DEFAULT, num32);
            if e.rand_next(3) != 0 {
                e.set_no_gravity(d, true);
            }
        }
    }
    let n = e.n();
    if n.ty == 676 {
        let mut num40 = 8;
        let mut num41 = 1.1f32;
        if n.life <= 0 {
            num41 = 1.5;
            num40 = 40;
        }
        for _ in 0..num40 {
            let d = e.dust_full(310, 2i32.wrapping_mul(hd) as f32, -1.0, 80, DEFAULT, num41);
            if e.rand_next(3) != 0 {
                e.set_no_gravity(d, true);
            }
            e.dust_vel_mul(d, 1.5);
            let v = e.n().vel();
            e.dust_vel_add(d, mul(v, 0.1));
        }
    }
    old_ones_army(e, hd, dmg);
}

/// `if (townNPC && life <= 0 && UsesPartyHat())`: the NPC's own gore and its hat.
fn party_hat(e: &mut impl HitEnv) {
    let n = e.n();
    if !(n.has(flag::TOWN_NPC) && n.life <= 0 && e.call(call::USES_PARTY_HAT, 0) != 0) {
        return;
    }
    let n = e.n();
    let sv = n.has(flag::SHIMMER_VARIANT);
    let pick = |a: i32, b: i32| if sv { a } else { b };
    let g = match n.ty {
        38 => Some(pick(1298, 927)),
        207 => Some(pick(1305, 928)),
        17 => Some(pick(1321, 929)),
        18 => Some(pick(1325, 930)),
        227 => Some(pick(1331, 931)),
        229 => (!sv).then_some(932),
        142 => Some(pick(1339, 933)),
        453 => Some(pick(1343, 934)),
        178 => Some(pick(1348, 935)),
        353 => Some(pick(1351, 936)),
        368 => Some(pick(1363, 937)),
        108 => Some(pick(1373, 938)),
        588 => Some(pick(1311, 1112)),
        _ => None,
    };
    if let Some(g) = g {
        e.gore(n.pos(), n.vel(), g, 1.0);
    }
    let num = match e.call(call::PARTY_HAT_COLOR, 0) {
        3 => 940,
        2 => 939,
        4 => 941,
        5 => 942,
        _ => 926,
    };
    let n = e.n();
    e.gore(n.pos(), n.vel(), num, 1.0);
}

/// `if (daybreak && life <= 0)`: the burst and the spread to the NPCs within 100 pixels.
fn daybreak(e: &mut impl HitEnv) {
    let n = e.n();
    if !(n.has(flag::DAYBREAK) && n.life <= 0) {
        return;
    }
    let tl = n.hitbox_top_left();
    for _ in 0..20 {
        let ty = e.select_random(&[6, 259, 158]);
        let d = e.dust_at(tl, n.width, n.height, ty, 0.0, -2.5, 0, DEFAULT, 1.0);
        e.set_dust_alpha(d, 200);
        e.dust_vel_mul(d, 1.4);
        let s = e.dust_f(d, dustf::SCALE);
        let f = e.next_float();
        e.set_dust_scale(d, s + f);
    }
    if n.net_mode != 1 {
        for j in 0..200 {
            if !e.npc_b(j, npcf::ACTIVE, 0) || e.npc_b(j, npcf::BUFF_IMMUNE, 189) {
                continue;
            }
            let (x, y) = (e.npc_f(j, npcf::POS_X, 0), e.npc_f(j, npcf::POS_Y, 0));
            let (w, h) = (e.npc_get(j, npcf::WIDTH, 0), e.npc_get(j, npcf::HEIGHT, 0));
            let c = (x + w as f32 / 2.0, y + h as f32 / 2.0);
            if distance(e.n().center(), c) < 100.0
                && !e.npc_b(j, npcf::DONT_TAKE_DAMAGE, 0)
                && e.npc_get(j, npcf::LIFE_MAX, 0) > 5
                && !e.npc_b(j, npcf::FRIENDLY, 0)
                && !e.npc_b(j, npcf::TOWN_NPC, 0)
            {
                e.add_buff(j, 189, 300);
            }
        }
    }
}

/// The balloon gores of 686 and 594 (`num` the first of the three balloon gores).
fn balloon_pop(e: &mut impl HitEnv, num: i32) {
    let n = e.n();
    let up = rotated_by((-0.0, -50.0), n.rotation as f64);
    let vector = add(n.bottom(), up);
    for _ in 0..3 {
        let c = e.next_vector2_circular(15.0, 15.0);
        let p = add(vector, c);
        let v = e.next_vector2_circular(2.0, 2.0);
        let ty = num.wrapping_add(e.rand_next(3));
        let g = e.gore_perfect(p, v, ty);
        lift_gore(e, g);
    }
    let c = e.next_vector2_circular(5.0, 5.0);
    let p = add(add(n.bottom(), up), c);
    let v = e.next_vector2_circular(2.0, 2.0);
    let g = e.gore_perfect(p, v, 1146);
    lift_gore(e, g);
}

/// `gore.velocity.Y -= Main.rand.NextFloat(); gore.velocity *= 4f;`
fn lift_gore(e: &mut impl HitEnv, g: i32) {
    let vy = e.gore_f(g, goref::VEL_Y);
    let f = e.next_float();
    e.set_gore_f(g, goref::VEL_Y, vy - f);
    let v = e.gore_vel(g);
    e.set_gore_vel(g, mul(v, 4.0));
}

/// One dust of 661's rainbow burst (`dead`: the death burst's numbers).
fn prism_dust(e: &mut impl HitEnv, i: i32, dead: bool) {
    let num8 = 1;
    let c = color_mul(hsl_to_rgb(i as f32 / 100.0 % 1.0, 1.0, 0.5), 0.5);
    let d = e.dust_full(267, 0.0, 0.0, 0, c, 1.0);
    let n = e.n();
    let r = e.next_vector2_circular(n.width as f32, n.height as f32);
    let p = add(n.center(), r);
    e.set_dust_pos(d, p);
    let p = (e.dust_f(d, dustf::POS_X), e.dust_f(d, dustf::POS_Y));
    let v = if dead { mul(sub(p, n.center()), 0.6) } else { sub(p, n.center()) };
    e.set_dust_vel(d, v);
    e.set_no_gravity(d, true);
    let f = e.next_float();
    let fade = if dead { 0.7 + f * 1.1 * num8 as f32 } else { 0.6 + f * 0.7 * num8 as f32 };
    e.set_dust_fade_in(d, fade);
    e.set_dust_scale(d, 0.35);
    if d != 6000 {
        let c2 = e.clone_dust(d);
        let s = e.dust_f(c2, dustf::SCALE);
        e.set_dust_scale(c2, s / 2.0);
        let f = e.dust_f(c2, dustf::FADE_IN);
        e.set_dust_fade_in(c2, f * 0.85);
        e.set_dust_color(c2, color_mul(rgba(255, 255, 255, 255), 0.5));
    }
}

/// `for (i = 0; (double)i < dmg / lifeMax * k; i++) Dust.NewDust(position, width, height, ty, hitDirection, -1f);` and its 20-dust death form.
fn hit_dust(e: &mut impl HitEnv, ty: i32, hd: i32, dmg: f64, k: f64) {
    let n = e.n();
    let lim = if n.life > 0 { per_hit(&n, dmg, k) } else { 20.0 };
    let mut i = 0i32;
    while (i as f64) < lim {
        e.dust(ty, hd as f32, -1.0);
        i += 1;
    }
}

/// Gores at `position + (dx, dy)` with the NPC's velocity and scale (`(0, 0)` is `position` itself: vanilla passes it unchanged).
fn gores_at(e: &mut impl HitEnv, list: &[(f32, f32, i32)]) {
    let n = e.n();
    for &(dx, dy, ty) in list {
        e.gore_v((n.pos_x + dx, n.pos_y + dy), ty, n.scale);
    }
}

/// `position` itself (no added zero).
fn gore_pos(e: &mut impl HitEnv, ty: i32) {
    let n = e.n();
    e.gore_v(n.pos(), ty, n.scale);
}

/// `new Vector2(position.X, position.Y + dy)` gores.
fn gores_y(e: &mut impl HitEnv, list: &[(f32, i32)]) {
    let n = e.n();
    for &(dy, ty) in list {
        e.gore_v((n.pos_x, n.pos_y + dy), ty, n.scale);
    }
}

/// The Old One's Army chain `if (552-554) ... else if (546)` (pristine NPC.cs 83113-83705).
fn old_ones_army(e: &mut impl HitEnv, hd: i32, dmg: f64) {
    let n = e.n();
    let t = n.ty;
    let dead = n.life <= 0;
    if t == 552 || t == 553 || t == 554 {
        hit_dust(e, 5, hd, dmg, 20.0);
        if dead {
            let g = if t == 553 { 1067 } else if t == 554 { 1071 } else { 983 };
            gore_pos(e, g);
            gores_y(e, &[(20.0, g + 3), (20.0, g + 2), (34.0, g + 1), (34.0, g + 1)]);
        }
    } else if t == 561 || t == 562 || t == 563 {
        hit_dust(e, 5, hd, dmg, 20.0);
        if dead {
            let g = if t == 562 { 1055 } else if t == 563 { 1061 } else { 987 };
            gore_pos(e, g + 3);
            gores_y(e, &[(20.0, g), (20.0, g + 4), (20.0, g + 5), (20.0, g + 2), (34.0, g + 1), (34.0, g + 1)]);
        }
    } else if t == 555 || t == 556 || t == 557 {
        if !dead {
            hit_dust(e, 5, hd, dmg, 20.0);
        } else {
            let mut g = 1031;
            if t == 556 {
                g = 1034;
            }
            if t == 557 {
                g = 1037;
            }
            hit_dust(e, 5, hd, dmg, 20.0);
            let n = e.n();
            e.gore_v((n.pos_x, n.pos_y), g, n.scale);
            e.gore_v((n.pos_x + 10.0, n.pos_y + 20.0), g + 1, n.scale);
            e.gore_v((n.pos_x + 10.0, n.pos_y + 30.0), g + 2, n.scale);
        }
    } else if t == 551 {
        let num53 = cs_int(n.life as f32 / n.life_max as f32 * 100.0);
        let num54 = cs_int_d((n.life as f64 + dmg) / (n.life_max as f32) as f64 * 100.0);
        if num53 != num54 && n.life > 0 && n.net_mode != 1 {
            e.call(call::DD2_CHECK_PROGRESS, t);
        }
        let n = e.n();
        if n.life > 0 {
            hit_dust(e, 5, hd, dmg, 20.0);
        } else {
            hit_dust(e, 5, hd, dmg, 20.0);
            if n.sprite_direction != -1 {
                gores_at(
                    e,
                    &[
                        (0.0, 54.0, 1079),
                        (72.0, 90.0, 1080),
                        (102.0, 94.0, 1080),
                        (178.0, 0.0, 1081),
                        (136.0, 12.0, 1082),
                        (82.0, 18.0, 1083),
                        (100.0, 26.0, 1084),
                        (170.0, 16.0, 1085),
                        (190.0, 10.0, 1085),
                        (100.0, 36.0, 1086),
                    ],
                );
            } else {
                gores_at(
                    e,
                    &[
                        (176.0, 54.0, 1079),
                        (158.0, 90.0, 1080),
                        (128.0, 94.0, 1080),
                        (0.0, 0.0, 1081),
                        (60.0, 12.0, 1082),
                        (88.0, 18.0, 1083),
                        (86.0, 26.0, 1084),
                        (40.0, 16.0, 1085),
                        (20.0, 10.0, 1085),
                        (142.0, 36.0, 1086),
                    ],
                );
            }
        }
    } else if t == 572 || t == 573 {
        if !dead {
            hit_dust(e, 5, hd, dmg, 20.0);
        } else {
            e.call(call::STOP_SOUND, n.local_ai[0].to_bits() as i32);
            e.call(call::STOP_SOUND, e.n().local_ai[1].to_bits() as i32);
            hit_dust(e, 5, hd, dmg, 20.0);
            let n = e.n();
            let v = sub(n.center(), (10.0, 10.0));
            let s = n.scale;
            e.gore_v(v, 993, s);
            e.gore_v((v.0, v.1 + 20.0), 996, s);
            e.gore_v((v.0, v.1 + 20.0), 995, s);
            e.gore_v((v.0, v.1 + 34.0), 994, s);
            e.gore_v((v.0, v.1 + 34.0), 994, s);
        }
    } else if t == 574 || t == 575 {
        if !dead {
            hit_dust(e, 5, hd, dmg, 20.0);
        } else {
            e.call(call::STOP_SOUND, n.local_ai[2].to_bits() as i32);
            hit_dust(e, 5, hd, dmg, 20.0);
            let n = e.n();
            let g = 1050;
            let v = sub(n.center(), (30.0, 10.0));
            let s = n.scale;
            for (dy, k) in [(10.0, 0), (30.0, 1), (30.0, 2), (0.0, 3), (0.0, 4)] {
                e.gore_v((v.0, v.1 + dy), g + k, s);
            }
        }
    } else if t == 570 || t == 571 {
        hit_dust(e, 5, hd, dmg, 20.0);
        if dead {
            let g = if t == 570 { 1075 } else { 979 };
            gore_pos(e, g);
            gores_y(e, &[(20.0, g + 2), (20.0, g + 2), (20.0, g + 3), (34.0, g + 1)]);
        }
    } else if t == 568 || t == 569 {
        hit_dust(e, 5, hd, dmg, 20.0);
        if dead {
            gore_pos(e, 1020);
            gores_y(e, &[(20.0, 1021), (20.0, 1023), (34.0, 1022), (34.0, 1022)]);
        }
    } else if t == 558 || t == 559 || t == 560 {
        hit_dust(e, 5, hd, dmg, 20.0);
        if dead {
            let mut g = 974;
            if t == 559 {
                g = 1040;
            }
            if t == 560 {
                g = 1045;
            }
            gore_pos(e, g + 2);
            gores_y(e, &[(10.0, g), (10.0, g), (10.0, g + 4), (24.0, g + 1), (24.0, g + 3), (24.0, g + 3)]);
        }
    } else if t == 566 || t == 567 {
        hit_dust(e, 236, hd, dmg, 20.0);
        if dead {
            gore_pos(e, 970);
            for (dy, g) in [(20.0, 972), (20.0, 972), (20.0, 973), (20.0, 973), (34.0, 971), (34.0, 971)] {
                if e.rand_next(2) == 0 {
                    gores_y(e, &[(dy, g)]);
                }
            }
        }
    } else if t == 576 || t == 577 {
        hit_dust(e, 273, hd, dmg, 20.0);
        if dead {
            let n = e.n();
            let s = n.scale;
            if n.sprite_direction == -1 {
                let head = 1005 + (e.rand_next(5) == 0) as i32;
                e.gore_v(add(n.pos(), (0.0, 0.0)), head, s);
                e.gore_v(add(n.pos(), (18.0, 28.0)), 1000, s);
                let g = e.gore_v(add(n.pos(), (-40.0, 70.0)), 1001, s);
                e.set_gore_f(g, goref::ROTATION, PI);
                let g = e.gore_v(add(n.pos(), (4.0, 28.0)), 1002, s);
                e.set_gore_f(g, goref::ROTATION, PI);
                e.gore_v(add(n.pos(), (36.0, 90.0)), 1003, s);
                e.gore_v(add(n.pos(), (32.0, 90.0)), 1004, s);
            } else {
                let head = 1005 + (e.rand_next(5) == 0) as i32;
                e.gore_v(add(n.pos(), (48.0, 0.0)), head, s);
                e.gore_v(add(n.pos(), (22.0, 28.0)), 1000, s);
                e.gore_v(add(n.pos(), (48.0, 70.0)), 1001, s);
                e.gore_v(add(n.pos(), (4.0, 28.0)), 1002, s);
                e.gore_v(add(n.pos(), (36.0, 90.0)), 1003, s);
                e.gore_v(add(n.pos(), (32.0, 90.0)), 1004, s);
            }
        }
    } else if t == 564 || t == 565 {
        hit_dust(e, 5, hd, dmg, 20.0);
        if dead {
            let g = 1009;
            let n = e.n();
            let s = n.scale;
            e.gore_v((n.pos_x, n.pos_y), g, s);
            gores_y(e, &[(15.0, g + 1), (15.0, g + 2), (15.0, g + 3)]);
            e.gore_v((n.pos_x - 20.0, n.pos_y + 35.0), g + 4, s);
            gores_y(e, &[(35.0, g + 5), (35.0, g + 6), (35.0, g + 10), (25.0, g + 7), (25.0, g + 8), (25.0, g + 9)]);
        }
    } else if t == 578 {
        hit_dust(e, 5, hd, dmg, 20.0);
        if dead {
            gore_pos(e, 999);
            gores_y(e, &[(10.0, 998), (10.0, 998), (10.0, 997)]);
        }
    } else if t == 620 || t == 619 {
        let lim = if n.life > 0 { per_hit(&n, dmg, 150.0) } else { 150.0 };
        let mut i = 0i32;
        while (i as f64) < lim {
            let d = e.dust_direct(5, hd as f32, -1.0, 0, DEFAULT, 1.0);
            e.dust_vel_mul(d, 2.5);
            if t == 620 {
                e.set_dust_scale(d, 1.7);
            } else {
                e.set_dust_fade_in(d, 1.7);
            }
            i += 1;
        }
        if dead {
            let g = if t == 620 { 1183 } else { 1179 };
            gore_pos(e, g);
            gores_y(e, &[(20.0, g + 2), (20.0, g + 3), (34.0, g + 1)]);
        }
    } else if t == 618 {
        let lim = if n.life > 0 { per_hit(&n, dmg, 200.0) } else { 200.0 };
        let sc = if n.life > 0 { 2.0 } else { 2.5 };
        let mut i = 0i32;
        while (i as f64) < lim {
            let d = e.dust_direct(5, hd as f32, -1.0, 0, DEFAULT, 1.0);
            e.dust_vel_mul(d, 2.5);
            e.set_dust_scale(d, sc);
            i += 1;
        }
        if dead {
            let g = 1172;
            let n = e.n();
            let s = n.scale;
            e.gore_v((n.right().0 - 30.0, n.pos_y), g, s);
            e.gore_v(n.pos(), g, s);
            e.gore_v((n.right().0 - 30.0, n.pos_y), g + 1, s);
            for k in [1, 2, 3, 4, 4, 5, 5, 6, 6] {
                e.gore_v(n.pos(), g + k, s);
            }
        }
    } else if t == 541 || t == 546 {
        let c = if t == 541 { color_mul(rgb(222, 108, 48), 0.7) } else { color_mul(rgb(150, 108, 78), 0.7) };
        let lim = if n.life > 0 {
            per_hit(&n, dmg, if t == 541 { 200.0 } else { 50.0 })
        } else if t == 541 {
            30.0
        } else {
            20.0
        };
        let mut i = 0i32;
        while (i as f64) < lim {
            for _ in 0..2 {
                let d = e.dust(268, 0.0, 0.0);
                e.set_dust_color(d, c);
                e.set_no_gravity(d, true);
                e.set_dust_scale(d, 1.5);
                e.set_dust_fade_in(d, 0.7);
                e.dust_vel_mul(d, 3.0);
            }
            i += 1;
        }
        if dead {
            if t == 546 {
                for _ in 0..20 {
                    let d = e.dust_full(54, 0.0, 0.0, 50, DEFAULT, 1.5);
                    e.dust_vel_mul(d, 2.0);
                    e.set_no_gravity(d, true);
                }
                gore_pos(e, 964);
                gores_y(e, &[(20.0, 965), (20.0, 966)]);
            } else {
                gore_pos(e, 960);
                gores_y(e, &[(20.0, 961), (20.0, 963), (40.0, 962)]);
            }
        }
    }
}
