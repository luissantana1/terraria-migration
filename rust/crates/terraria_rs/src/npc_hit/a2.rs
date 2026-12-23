//! Part a2 of `NPC.HitEffect` (pristine NPC.cs 83706-84733): 378, 437, 398, 488, the chain 583-585 ... 418 (the Lunar pillars' creatures
//! and the Martian probes), 516, 519 and the first part of the chain that starts at 522 (522 ... 402; part a3 has the rest from 411).

use super::*;

const TWO_PI: f64 = 6.2831854820251465;

/// True when a branch of the chain that starts at 522 matched (part a3 has its other branches).
pub fn run(e: &mut impl HitEnv, hd: i32, dmg: f64) -> bool {
    let n = e.n();
    if n.ty == 378 {
        let lim = if n.life > 0 { per_hit(&n, dmg, 50.0) } else { 20.0 };
        let mut i = 0i32;
        while (i as f64) < lim {
            e.dust(7, 0.0, 0.0);
            i += 1;
        }
    }
    let n = e.n();
    if n.ty == 437 && dmg == 9999.0 {
        for k in 0..6 {
            let p = sub(e.n().center(), (10.0, 10.0));
            let v = mul(e.rotated_by_random((0.0, 1.0), TWO_PI), 5.0);
            e.gore(p, v, 728 + k, 1.0);
        }
    }
    let n = e.n();
    if n.ty == 398 && dmg == 1337.0 && n.net_mode != 2 {
        let c = n.center();
        let r = e.rand_next(100);
        e.call_with(call::THROW_PIECES, &mut [bits(c.0), bits(c.1), r]);
    }
    let n = e.n();
    if n.ty == 488 {
        let mut v = cs_int_d(dmg) as f32;
        if v < 20.0 {
            v = 20.0;
        }
        if v > 120.0 {
            v = 120.0;
        }
        e.set_npc_f(n.who, npcf::LOCAL_AI, 0, v);
        e.set_npc_f(n.who, npcf::LOCAL_AI, 1, hd as f32);
    }
    lunar_chain(e, hd, dmg);
    let n = e.n();
    if n.ty == 516 {
        let sx = 2.5 * hd as f32;
        for _ in 0..20 {
            let d = e.dust(6, sx, -2.5);
            e.dust_vel_mul(d, 3.0);
            let s = e.dust_f(d, dustf::SCALE);
            let f = e.next_float();
            e.set_dust_scale(d, s + f);
            if e.rand_next(2) == 0 {
                let d = e.dust(259, sx, -2.5);
                e.set_no_gravity(d, true);
            }
        }
    }
    let n = e.n();
    if n.ty == 519 {
        let mut k = 0;
        while k < n.old_pos_len {
            let x = cs_int(e.npc_f(n.who, npcf::OLD_POS_X, k));
            let y = cs_int(e.npc_f(n.who, npcf::OLD_POS_Y, k));
            for _ in 0..5 {
                let ty = e.select_random(&[6, 259, 158]);
                let d = e.dust_at((x as f32, y as f32), n.width, n.height, ty, 2.5 * hd as f32, -2.5, 0, DEFAULT, 1.0);
                e.set_dust_alpha(d, 200);
                e.dust_vel_mul(d, 2.4);
                let s = e.dust_f(d, dustf::SCALE);
                let f = e.next_float();
                e.set_dust_scale(d, s + f);
            }
            k += 3;
        }
    }
    chain_522(e, hd, dmg)
}

/// The loop bound: the per-hit bound while alive, `dead` after death.
fn bound(n: &HitNpc, dmg: f64, k: f64, dead: f64) -> f64 {
    if n.life > 0 {
        per_hit(n, dmg, k)
    } else {
        dead
    }
}

/// `Dust.NewDust(position, width, height, ty, hitDirection, -1f)`, then a spark of `spark` one time in `one_in`.
fn dust_and_spark(e: &mut impl HitEnv, hd: i32, ty: i32, spark: i32, one_in: i32) {
    e.dust(ty, hd as f32, -1.0);
    if one_in == 1 || e.rand_next(one_in) == 0 {
        e.spark(spark);
    }
}

/// `Main.dust[Dust.NewDust(position, width, height, ty)].noGravity = true` (and `velocity *= k` when given).
fn soft(e: &mut impl HitEnv, ty: i32, k: Option<f32>) {
    let d = e.dust(ty, 0.0, 0.0);
    e.set_no_gravity(d, true);
    if let Some(k) = k {
        e.dust_vel_mul(d, k);
    }
}

fn gore_pos(e: &mut impl HitEnv, ty: i32) {
    let n = e.n();
    e.gore_v(n.pos(), ty, n.scale);
}
fn gores_y(e: &mut impl HitEnv, list: &[(f32, i32)]) {
    let n = e.n();
    for &(dy, ty) in list {
        e.gore_v((n.pos_x, n.pos_y + dy), ty, n.scale);
    }
}
/// `Gore.NewGore(Center, velocity * k, ty)`.
fn gores_center(e: &mut impl HitEnv, list: &[(f32, i32)]) {
    let n = e.n();
    for &(k, ty) in list {
        e.gore(n.center(), mul(n.vel(), k), ty, 1.0);
    }
}

/// The chain `if (583-585) ... else if (418)` (pristine NPC.cs 83747-84056).
fn lunar_chain(e: &mut impl HitEnv, hd: i32, dmg: f64) {
    let n = e.n();
    let t = n.ty;
    let alive = n.life > 0;
    if t == 583 || t == 584 || t == 585 {
        let (mut a, mut b) = (named::hot_pink(), named::light_pink());
        let num99 = 4;
        if t == 584 {
            a = named::lime_green();
            b = named::light_sea_green();
        }
        if t == 585 {
            a = named::royal_blue();
            b = named::light_blue();
        }
        let lim = bound(&n, dmg, 50.0, 20.0);
        let mut i = 0i32;
        while (i as f64) < lim {
            let p = sub(e.n().center(), mul((num99 as f32, num99 as f32), 0.5));
            let c = crate::proj_burst::color_lerp(a, b, e.next_float());
            let d = e.new_dust(true, p, num99 + 4, num99 + 4, 278, 0.0, 0.0, 200, c, 0.65);
            if !alive {
                e.dust_vel_mul(d, 1.5);
            }
            e.set_no_gravity(d, true);
            i += 1;
        }
    } else if (513..=515).contains(&t) || (510..=512).contains(&t) || (621..=623).contains(&t) {
        let (ty, g) = if t >= 621 { (5, t - 621 + 1187) } else if t >= 513 { (250, t - 513 + 822) } else { (250, t - 510 + 819) };
        if alive {
            let lim = per_hit(&n, dmg, 100.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                e.dust_full(ty, hd as f32, -1.0, n.alpha, n.color, n.scale);
                i += 1;
            }
        } else {
            for _ in 0..50 {
                e.dust_full(ty, hd as f32, -2.0, n.alpha, n.color, n.scale);
            }
            let gi = e.gore(n.pos(), n.vel(), g, 1.0);
            e.gore_set(gi, goref::ALPHA, n.alpha);
        }
    } else if t == 518 || t == 416 || t == 419 {
        if alive {
            let lim = per_hit(&n, dmg, 20.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                dust_and_spark(e, hd, 241, 6, 4);
                i += 1;
            }
        } else {
            for _ in 0..20 {
                dust_and_spark(e, hd, 241, 6, 3);
            }
            gore_pos(e, 844);
            if t == 419 {
                gores_y(e, &[(20.0, 845), (20.0, 846), (20.0, 846), (20.0, 847), (20.0, 847)]);
            } else {
                gores_y(e, &[(20.0, 845), (20.0, 847), (20.0, 835), (20.0, 836)]);
            }
        }
    } else if t == 412 || t == 413 || t == 414 {
        if alive {
            let lim = per_hit(&n, dmg, 50.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                e.dust(241, hd as f32, -1.0);
                i += 1;
            }
        } else {
            let sx = 2.5 * hd as f32;
            for _ in 0..6 {
                e.dust(241, sx, -2.5);
            }
            for _ in 0..2 {
                e.dust_full(6, sx, -2.5, 100, TRANSPARENT, 2.0);
            }
            e.gore(n.pos(), n.vel(), t - 412 + 828, 1.0);
        }
    } else if t == 415 {
        if alive {
            let lim = per_hit(&n, dmg, 20.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                dust_and_spark(e, hd, 241, 6, 4);
                i += 1;
            }
        } else {
            for _ in 0..40 {
                dust_and_spark(e, hd, 241, 6, 1);
            }
            gores_center(e, &[(0.8, 831), (0.8, 832), (0.9, 833), (0.9, 834)]);
        }
    } else if t == 417 {
        if alive {
            let lim = per_hit(&n, dmg, 20.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                dust_and_spark(e, hd, 241, 6, 4);
                i += 1;
            }
        } else {
            for _ in 0..30 {
                dust_and_spark(e, hd, 241, 6, 2);
            }
            gore_pos(e, 837);
            gores_y(e, &[(20.0, 838), (20.0, 838), (20.0, 838), (20.0, 839), (20.0, 839), (38.0, 840), (38.0, 840)]);
        }
    } else if t == 418 {
        if alive {
            let lim = per_hit(&n, dmg, 20.0);
            let mut i = 0i32;
            while (i as f64) < lim {
                dust_and_spark(e, hd, 241, 6, 2);
                i += 1;
            }
        } else {
            for _ in 0..20 {
                dust_and_spark(e, hd, 241, 6, 1);
            }
            gores_center(e, &[(0.8, 841), (0.8, 842), (0.8, 842), (0.9, 843), (0.9, 843)]);
        }
    }
}

/// The first part of the chain `if (522) ... else if (402)` (pristine NPC.cs 84092-84733): true when a branch matched (part a3 goes on with
/// 411 otherwise).
pub fn chain_522(e: &mut impl HitEnv, hd: i32, dmg: f64) -> bool {
    let n = e.n();
    let t = n.ty;
    let alive = n.life > 0;
    match t {
        522 => {
            let spin = e.rotated_by_random((0.0, -3.0), 3.1415927410125732);
            let num130 = 24.0f32;
            let mut f = 0.0f32;
            while f < num130 {
                let c = e.n().center();
                let d = e.dust_at(c, 0, 0, 66, 0.0, 0.0, 0, TRANSPARENT, 1.0);
                e.set_dust_pos(d, c);
                let r = rotated_by(spin, (PI * 2.0 * f / num130) as f64);
                let k = 0.8 + e.next_float() * 0.4;
                let v = mul(mul((r.0 * 1.05, r.1 * 1.0), k), 2.0);
                e.set_dust_vel(d, v);
                e.set_dust_color(d, named::sky_blue());
                e.set_no_gravity(d, true);
                let s = e.dust_f(d, dustf::SCALE);
                let add_s = 0.5 + e.next_float();
                e.set_dust_scale(d, s + add_s);
                f += 1.0;
            }
        }
        426 | 427 | 429 | 425 => {
            let (k_alive, one_in_alive) = match t {
                426 => (50.0, 4),
                427 => (20.0, 2),
                _ => (20.0, 4),
            };
            if alive {
                let lim = per_hit(&n, dmg, k_alive);
                let mut i = 0i32;
                while (i as f64) < lim {
                    dust_and_spark(e, hd, 241, 229, one_in_alive);
                    i += 1;
                }
                return true;
            }
            match t {
                426 | 427 => {
                    let (first, rounds, choices, k, g) =
                        if t == 426 { (20, 30, [229, 240, 161], 2.0, 0) } else { (10, 20, [229, 229, 240], 3.0, 1) };
                    for _ in 0..first {
                        e.dust(241, hd as f32, -1.0);
                    }
                    for _ in 0..rounds {
                        let ty = e.select_random(&choices);
                        let d = e.dust(ty, 0.0, 0.0);
                        e.set_no_gravity(d, true);
                        let s = 1.25 + e.next_float();
                        e.set_dust_scale(d, s);
                        e.set_dust_fade_in(d, 0.25);
                        e.dust_vel_mul(d, k);
                        e.dust_set(d, dustf::NO_LIGHT, 1);
                    }
                    if g == 0 {
                        let n = e.n();
                        e.gore(n.top(), mul(n.vel(), 0.7), 799, 1.0);
                        gores_center(e, &[(0.8, 800), (0.9, 801)]);
                        if e.n().net_mode != 1 {
                            let a = e.call_with(call::COUNT_NPCS, &mut [428]);
                            let b = e.call_with(call::COUNT_NPCS, &mut [427]);
                            let c = e.call_with(call::COUNT_NPCS, &mut [426]);
                            let num137 = a.wrapping_add(b).wrapping_add(c.wrapping_mul(3));
                            if num137 < 20 {
                                for _ in 0..3 {
                                    let n = e.n();
                                    let c = n.center();
                                    let j = e.call_with(call::NEW_NPC, &mut [cs_int(c.0), cs_int(c.1), 428, n.who]);
                                    let r = e.rotated_by_random((0.0, 1.0), TWO_PI);
                                    let m = e.rand_range(3, 6) as f32;
                                    let v = sub(mul((-r.0, -r.1), m), (0.0 * 2.0, 1.0 * 2.0));
                                    e.set_npc_vel(j, v);
                                    e.npc_set(j, npcf::NET_UPDATE, 0, 1, 0);
                                }
                            }
                        }
                    } else {
                        gores_center(e, &[(0.8, 802), (0.9, 803), (0.9, 804), (0.8, 805)]);
                    }
                }
                _ => {
                    for _ in 0..20 {
                        dust_and_spark(e, hd, 241, 229, 3);
                    }
                    if t == 429 {
                        gore_pos(e, 808);
                        gores_y(e, &[(20.0, 809), (20.0, 809), (34.0, 810), (34.0, 810)]);
                        if e.n().net_mode != 1 {
                            brain_teleport(e);
                        }
                    } else {
                        gore_pos(e, 796);
                        let n = e.n();
                        e.gore_v(n.center(), 797, n.scale);
                        gores_y(e, &[(20.0, 798), (20.0, 809), (20.0, 809), (34.0, 810), (34.0, 810)]);
                    }
                }
            }
        }
        428 => {
            if alive {
                let lim = per_hit(&n, dmg, 20.0);
                let mut i = 0i32;
                while (i as f64) < lim {
                    e.dust(241, hd as f32, -1.0);
                    i += 1;
                }
            } else {
                for _ in 0..10 {
                    e.dust(241, hd as f32, -1.0);
                    if e.rand_next(2) == 0 {
                        e.dust(229, 0.0, 0.0);
                    } else {
                        e.dust(240, 0.0, 0.0);
                    }
                }
                let n = e.n();
                e.gore(n.pos(), mul(n.vel(), 0.8), 806, 1.0);
                e.gore(n.pos(), mul(n.vel(), 0.8), 807, 1.0);
            }
        }
        424 | 423 | 421 | 420 => {
            let (k_alive, one_in_alive) = match t {
                424 => (20.0, 4),
                423 => (50.0, 4),
                _ => (20.0, 2),
            };
            if alive {
                let lim = per_hit(&n, dmg, k_alive);
                let mut i = 0i32;
                while (i as f64) < lim {
                    dust_and_spark(e, hd, 249, 242, one_in_alive);
                    i += 1;
                }
                return true;
            }
            match t {
                424 => {
                    for _ in 0..20 {
                        dust_and_spark(e, hd, 249, 242, 3);
                    }
                    gore_pos(e, 793);
                    gores_y(e, &[(20.0, 794), (20.0, 794), (34.0, 795), (34.0, 795)]);
                }
                423 => {
                    for _ in 0..20 {
                        dust_and_spark(e, hd, 249, 242, 1);
                    }
                    gores_center(e, &[(0.8, 790), (0.8, 791), (0.9, 792)]);
                }
                _ => {
                    for _ in 0..10 {
                        dust_and_spark(e, hd, 249, 242, 1);
                    }
                    let g = if t == 421 { 785 } else { 782 };
                    gores_center(e, &[(0.8, g), (0.8, g + 1), (0.9, g + 2)]);
                }
            }
        }
        406 | 405 => {
            if alive {
                let mut i = 0i32;
                while (i as f64) < 10.0 + dmg / 10.0 {
                    star_cell_dust(e, i, true);
                    i += 1;
                }
            } else {
                for i in 0..60 {
                    star_cell_dust(e, i, false);
                }
                if t == 405 && e.n().net_mode != 1 {
                    let a = e.call_with(call::COUNT_NPCS, &mut [406]);
                    let b = e.call_with(call::COUNT_NPCS, &mut [405]);
                    let num172 = a.wrapping_add(b);
                    let mut num173 = 4;
                    if num172 >= 4 {
                        num173 = 3;
                    }
                    if num172 >= 7 {
                        num173 = 2;
                    }
                    if num172 >= 10 {
                        num173 = 1;
                    }
                    for _ in 0..num173 {
                        let r = e.rotated_by_random((0.0, 1.0), TWO_PI);
                        let k = 3.0 + e.next_float() * 4.0;
                        let v = mul(r, k);
                        let n = e.n();
                        let j = e.call_with(call::NEW_NPC, &mut [cs_int(n.center().0), cs_int(n.bottom().1), 406, n.who]);
                        e.set_npc_vel(j, v);
                    }
                }
            }
        }
        409 | 410 => {
            if alive {
                let lim = per_hit(&n, dmg, if t == 409 { 50.0 } else { 10.0 });
                let mut i = 0i32;
                while (i as f64) < lim {
                    e.dust(17, hd as f32, -1.0);
                    if e.rand_next(4) == 0 {
                        soft(e, 229, None);
                    }
                    i += 1;
                }
            } else {
                for _ in 0..(if t == 409 { 20 } else { 5 }) {
                    e.dust(17, hd as f32, -1.0);
                    soft(e, 229, Some(3.0));
                }
                if t == 409 {
                    gores_center(e, &[(0.8, 775), (0.8, 776), (0.9, 777)]);
                }
            }
        }
        407 => {
            if alive {
                let lim = per_hit(&n, dmg, 50.0);
                let mut i = 0i32;
                while (i as f64) < lim {
                    e.dust_full(17, hd as f32, -1.0, 0, TRANSPARENT, 0.75);
                    if e.rand_next(2) == 0 {
                        soft(e, 229, None);
                    }
                    i += 1;
                }
            } else {
                for _ in 0..20 {
                    if e.rand_next(3) != 0 {
                        e.dust(17, hd as f32, -1.0);
                    }
                    soft(e, 229, Some(3.0));
                }
                let n = e.n();
                e.gore(n.top(), mul(n.vel(), 0.8), 778, 1.0);
                e.gore(n.top(), mul(n.vel(), 0.8), 779, 1.0);
                gores_center(e, &[(0.9, 780), (0.9, 781), (0.9, 780), (0.9, 781)]);
            }
        }
        402 => {
            if alive {
                let lim = per_hit(&n, dmg, 3.0);
                let mut i = 0i32;
                while (i as f64) < lim {
                    if e.rand_next(3) == 0 {
                        e.dust_full(17, hd as f32, -1.0, 0, TRANSPARENT, 0.75);
                    }
                    if e.rand_next(2) == 0 {
                        soft(e, 229, None);
                    }
                    for k in 0..n.old_pos_len {
                        if e.rand_next(4) == 0 {
                            let p = old_pos(e, k);
                            if p.0 == 0.0 && p.1 == 0.0 {
                                break;
                            }
                            if e.rand_next(3) == 0 {
                                e.dust_at(p, n.width, n.height, 17, hd as f32, -1.0, 0, TRANSPARENT, 0.75);
                            }
                            if e.rand_next(2) == 0 {
                                let d = e.dust_at(p, n.width, n.height, 229, 0.0, 0.0, 0, DEFAULT, 1.0);
                                e.set_no_gravity(d, true);
                            }
                        }
                    }
                    i += 1;
                }
            } else {
                for _ in 0..5 {
                    if e.rand_next(3) == 0 {
                        e.dust(17, hd as f32, -1.0);
                    }
                    soft(e, 229, Some(3.0));
                }
                for k in 0..n.old_pos_len {
                    if e.rand_next(4) != 0 {
                        continue;
                    }
                    let p = old_pos(e, k);
                    if p.0 == 0.0 && p.1 == 0.0 {
                        break;
                    }
                    for _ in 0..2 {
                        if e.rand_next(3) == 0 {
                            e.dust_at(p, n.width, n.height, 17, hd as f32, -1.0, 0, DEFAULT, 1.0);
                        }
                        let d = e.dust_at(p, n.width, n.height, 229, 0.0, 0.0, 0, DEFAULT, 1.0);
                        e.set_no_gravity(d, true);
                        e.dust_vel_mul(d, 3.0);
                    }
                }
            }
        }
        _ => return false,
    }
    true
}

fn old_pos(e: &mut impl HitEnv, k: i32) -> V2 {
    let w = e.n().who;
    (e.npc_f(w, npcf::OLD_POS_X, k), e.npc_f(w, npcf::OLD_POS_Y, k))
}

/// One dust of 405/406's burst (`alive`: the hit's numbers).
fn star_cell_dust(e: &mut impl HitEnv, i: i32, alive: bool) {
    let n = e.n();
    let num167 = n.width / 4;
    // vector14: drawn and unused.
    let _ = (e.rand_double() as f32 * (PI * 2.0), e.rand_range(24, 41));
    let c = n.center();
    let d = e.dust_at(sub(c, mul((1.0, 1.0), num167 as f32)), num167 * 2, num167 * 2, 229, 0.0, 0.0, 0, DEFAULT, 1.0);
    let dp = (e.dust_f(d, dustf::POS_X), e.dust_f(d, dustf::POS_Y));
    let v15 = normalize(sub(dp, c));
    e.set_dust_pos(d, sub(add(c, mul(mul(v15, num167 as f32), n.scale)), (4.0, 4.0)));
    if i < 30 {
        let dv = e.dust_vel(d);
        e.set_dust_vel(d, mul(mul(v15, length(dv)), 2.0));
    } else {
        let r = e.rand_range(45, 91) as f32;
        e.set_dust_vel(d, vdiv(mul(mul(v15, 2.0), r), 10.0));
    }
    e.set_no_gravity(d, true);
    if alive {
        let s = 0.7 + e.next_float();
        e.set_dust_scale(d, s);
    } else {
        e.set_dust_scale(d, 0.7);
    }
}

/// 429's death: the search for a free spot near its target for the Brain Suckler's portal (projectile 578).
fn brain_teleport(e: &mut impl HitEnv) {
    let n = e.n();
    let point = tile_coords(n.center());
    let mut io = [n.target, 0];
    e.call_with(call::PLAYER_CENTER, &mut io);
    let pc = (float(io[0]), float(io[1]));
    let point2 = tile_coords(pc);
    let v13 = sub(pc, n.center());
    let (num147, num148, num149, num150) = (20, 3, 7, 2);
    let mut num151 = 0;
    let mut flag2 = length(v13) > 2000.0;
    while !flag2 && num151 < 100 {
        num151 += 1;
        let x = e.rand_range(point2.0 - num147, point2.0 + num147 + 1);
        let y = e.rand_range(point2.1 - num147, point2.1 - (x - point2.0).wrapping_abs() + 1);
        if !(y < point2.1 - num149 || y > point2.1 + num149 || x < point2.0 - num149 || x > point2.0 + num149) {
            continue;
        }
        if !(y < point.1 - num148 || y > point.1 + num148 || x < point.0 - num148 || x > point.0 + num148) {
            continue;
        }
        let tf = e.call_with(call::TILE_FLAGS, &mut [x, y]);
        if tf & 1 != 0 {
            continue;
        }
        let mut flag3 = true;
        if flag3 && tf & 2 != 0 {
            flag3 = false;
        }
        if flag3 && e.call_with(call::SOLID_TILES, &mut [x - num150, x + num150, y - num150, y + num150]) != 0 {
            flag3 = false;
        }
        if flag3 {
            let c = e.n().center();
            let mut io = [bits(c.0), bits(c.1), 0, 0, bits(pc.0), bits(pc.1), 0, 0];
            if e.call_with(call::CAN_HIT_LINE, &mut io) == 0 {
                flag3 = false;
            }
        }
        if flag3 {
            let me = e.n().my_player;
            let (px, py) = ((x * 16 + 8) as f32, (y * 16 + 8) as f32);
            e.call_with(call::NEW_PROJECTILE, &mut [bits(px), bits(py), bits(0.0), bits(0.0), 578, 0, bits(1.0), me]);
            flag2 = true;
            break;
        }
    }
    let _ = flag2;
}
