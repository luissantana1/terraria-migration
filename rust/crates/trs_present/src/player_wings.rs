//! `DrawPlayer_09_Wings` (PlayerDrawLayers.cs 655-1106), plan 69 7e5-s2: the wing layer, one branch per wing id, literal.
//!
//! Vanilla's `drawinfo.stealth` is mutated in place by several branches (`stealth *= stealth; stealth *= 1 - shadow`), and
//! the later layers read it, so `b.stealth` is mutated here in the same order. Wings 44's
//! rainbow is `Extra_171` through a shader pass: the client draws that sheet with it (`trs_client/src/players.rs`).

use super::player_body::{extra_tex, glow_tex, named_tex, BodyDraw, BodyEnv};
use super::player_colour::{get_immune_alpha_pure, multiply, Rgba, WHITE};
use super::player_head::lerp_colour;
use super::player_quad::{DrawData, Tex};
use crate::npc_draw::{remap, wrapped_lerp};

const PI: f32 = std::f32::consts::PI;

/// `base + offset * Directions` (Vector2 times Vector2, componentwise).
fn at(base: [f32; 2], offset: [f32; 2], dirs: [f32; 2]) -> [f32; 2] {
    [base[0] + offset[0] * dirs[0], base[1] + offset[1] * dirs[1]]
}

/// `Main.rand.Next(lo, hi)`.
fn rnd(env: &mut BodyEnv, lo: i32, hi: i32) -> i32 {
    env.rand.next_range(lo, hi).unwrap_or(0)
}

/// `TextureAssets.Wings[k]` (`Images/Wings_k`), with its size from the record.
fn wing_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Wings_{k}"))
}

fn wing_size(env: &BodyEnv, k: i32) -> (i32, i32) {
    (env.size)(&format!("Images/Wings_{k}"))
}

/// `Texture2D.Frame(1, n, 0, f)` as a source rectangle `[x, y, w, h]`, with the frame height `h / n` (int division).
fn frame(w: i32, h: i32, n: i32, f: i32) -> [i32; 4] {
    [0, (h / n) * f, w, h / n]
}

/// `Rectangle.Width -= 2; Height -= 2`.
fn shrink(r: [i32; 4]) -> [i32; 4] {
    [r[0], r[1], r[2] - 2, r[3] - 2]
}

/// `Rectangle.Size() / 2f`.
fn half_size(r: [i32; 4]) -> [f32; 2] {
    [r[2] as f32 / 2f32, r[3] as f32 / 2f32]
}

/// `new Vector2(W.Width() / 2, W.Height() / n)` with the integer divisions of the C# source.
fn origin_wh(w: i32, h: i32, div: i32) -> [f32; 2] {
    [(w / 2) as f32, (h / div) as f32]
}

/// `new Vector2(Width / 2, Height / n / 2)`.
fn origin_wh2(w: i32, h: i32, n: i32) -> [f32; 2] {
    [(w / 2) as f32, (h / n / 2) as f32]
}

fn floor2(v: [f32; 2]) -> [f32; 2] {
    [v[0].floor(), v[1].floor()]
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn scale2(a: [f32; 2], s: f32) -> [f32; 2] {
    [a[0] * s, a[1] * s]
}

/// `Vector2.RotatedBy(radians)`.
fn rotated_by(v: [f32; 2], a: f32) -> [f32; 2] {
    // `Math.Cos` of a double: a wing's bit can stand right on a pixel's edge.
    let (s, c) = (a as f64).sin_cos();
    let (s, c) = (s as f32, c as f32);
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// `new Color((int)(x * stealth), ...)` with the C# truncation.
fn stealth_rgba(k: f32, s: f32, alpha: f32) -> Rgba {
    Rgba { r: (k * s) as u8, g: (k * s) as u8, b: (k * s) as u8, a: (alpha * s) as u8 }
}

/// `drawinfo.stealth *= drawinfo.stealth; drawinfo.stealth *= 1f - drawinfo.shadow;`
fn square_stealth(b: &mut BodyDraw) {
    b.stealth *= b.stealth;
    b.stealth *= 1f32 - b.shadow;
}

fn push_wing(b: &mut BodyDraw, mut d: DrawData) {
    d.shader = b.copied.wings;
    b.push(d);
}

/// `DrawStarboardRainbowTrail` (PlayerDrawLayers.cs 2903): the way he came, in stretched pieces of the rainbow (projectile 250's sheet).
fn rainbow_trail(b: &mut BodyDraw, env: &mut BodyEnv, dirs: [f32; 2]) {
    if b.shadow != 0f32 {
        return;
    }
    let num = (b.adv_shadow_count - 1).min(30);
    let far = |a: [f32; 2], c: [f32; 2]| ((a[0] - c[0]) * (a[0] - c[0]) + (a[1] - c[1]) * (a[1] - c[1])).sqrt();
    let way: f32 = (1..=num.max(0) as usize).map(|k| far(b.adv_shadow_pos[k], b.adv_shadow_pos[k - 1])).sum();
    let strength = (way / 160f32).clamp(0f32, 1f32);
    let Some(t) = named_tex(env, "Images/Projectile_250") else { return };
    // `DefaultSize` is 20 by 42.
    let from = if dirs[1] < 0f32 { [10f32, 4f32] } else { [10f32, 38f32] };
    let at = |b: &BodyDraw, env: &BodyEnv, k: usize| {
        let oy = super::player_body::OFFSETS_PLAYER_HEADGEAR_Y.get(env.extra.shadow_frames[k] as usize).copied().unwrap_or(0f32);
        let p = b.adv_shadow_pos[k];
        super::player_mount::rotated_relative_point(b, [p[0] + from[0], p[1] + from[1] + oy], true, false)
    };
    for k in (1..=num.max(0) as usize).rev() {
        let (p, q) = (at(b, env, k), at(b, env, k - 1));
        let wide = (q[0] - p[0]).abs();
        let mut n = 1f32 - k as f32 / num as f32;
        n *= n;
        n *= (wide / 4f32).clamp(0f32, 1f32);
        n *= 0.5f32;
        n *= n;
        let c = multiply(multiply(Rgba { r: 255, g: 255, b: 255, a: 64 }, n), strength);
        if c == (Rgba { r: 0, g: 0, b: 0, a: 0 }) {
            continue;
        }
        for s in [0f32, 0.25f32, 0.5f32, 0.75f32] {
            let pos = [p[0] + (q[0] - p[0]) * s - env.screen[0], p[1] + (q[1] - p[1]) * s - env.screen[1]];
            let mut d = DrawData::new8(Some(t.clone()), pos, None, c, PI / 2f32 * b.direction as f32, [(t.w / 2) as f32, (t.h / 2) as f32], 1f32, b.player_effect);
            d.scale = [1.7f32, wide / t.h as f32];
            push_wing(b, d);
        }
    }
}

/// `DrawPlayer_09_Wings`.
pub fn draw_09_wings(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.dead || b.hide_entire_player || b.hide_except_helmets {
        return;
    }
    let dirs = [b.direction as f32, b.grav_dir];
    // vector = Position - screen + (width / 2, height - bodyFrame.Height / 2) + (0, 7)
    let vector = [
        b.position[0] - env.screen[0] + (b.width / 2) as f32,
        b.position[1] - env.screen[1] + (b.height - b.body_frame[3] / 2) as f32 + 7f32,
    ];
    if b.wings <= 0 {
        return;
    }
    let wings = b.wings;
    let wf = b.wing_frame;
    let rot = b.body_rotation;
    let effect = b.player_effect;
    let shadow = b.shadow;
    let col_body = b.color_armor_body;
    let (w, h) = wing_size(env, wings);
    let tex = wing_tex(env, wings);
    // Position - screen + Size / 2 (the Vector2 Size, not the int width / height).
    let centre = [
        b.position[0] + b.width as f32 / 2f32 - env.screen[0],
        b.position[1] + b.height as f32 / 2f32 - env.screen[1],
    ];

    if wings == 22 {
        if !b.wings_always_animated {
            return;
        }
        let vector3 = at(vector, [-9f32, 26f32], dirs);
        if shadow == 0f32 && b.grappling0 == -1 {
            for i in 0..7 {
                let mut col = Rgba { r: (250 - i * 10) as u8, g: (250 - i * 10) as u8, b: (250 - i * 10) as u8, a: (150 - i * 10) as u8 };
                let mut v4 = [
                    rnd(env, -10, 11) as f32 * 0.2f32,
                    rnd(env, -10, 11) as f32 * 0.2f32,
                ];
                square_stealth(b);
                col = stealth_rgba(col.r as f32, b.stealth, col.a as f32);
                let fp = b.item_flame_pos[i as usize];
                v4[0] = fp[0];
                v4[1] = -fp[1];
                v4 = scale2(v4, 0.5f32);
                let position = floor2(add(vector3, v4));
                let flame = named_tex(env, "Images/ItemFlame_1866");
                let src = frame(w, h, 7, wf);
                let src = [src[0], src[1], src[2], h / 7 - 2];
                let origin = origin_wh(w, h, 14);
                let d = DrawData::new8(flame, position, Some(src), col, rot, origin, 1f32, effect);
                push_wing(b, d);
            }
        }
        let d = DrawData::new8(tex, floor2(vector3), Some(frame(w, h, 7, wf)), col_body, rot, origin_wh(w, h, 14), 1f32, effect);
        push_wing(b, d);
        return;
    }

    if wings == 28 {
        if b.wings_always_animated {
            let vec = at(vector, [0f32, 19f32], dirs);
            let rect = shrink(frame(w, h, 4, (b.misc_counter / 5) % 4));
            let d = DrawData::new8(tex, floor2(vec), Some(rect), lerp_colour(col_body, WHITE, 1f32), rot, half_size(rect), 1f32, effect);
            push_wing(b, d);
            let d = DrawData::new8(extra_tex(env, 38), floor2(vec), Some(rect), lerp_colour(col_body, WHITE, 0.5f32), rot, half_size(rect), 1f32, effect);
            push_wing(b, d);
        }
        return;
    }

    if wings == 45 {
        if !b.wings_always_animated {
            return;
        }
        rainbow_trail(b, env, dirs);
        let color2 = Rgba { r: 255, g: 255, b: 255, a: 255 };
        let vec2 = at(vector, [0f32, 22f32], dirs);
        let color3 = multiply(color2, 1f32 - shadow);
        let d = DrawData::new8(tex.clone(), floor2(vec2), Some(frame(w, h, 6, wf)), color3, rot, origin_wh(w, h, 6), 1f32, effect);
        push_wing(b, d);
        if shadow == 0f32 {
            let num5 = ((b.misc_counter as f32 / 75f32) * (PI * 2f32)).cos() * 4f32;
            let color4 = multiply(multiply(Rgba { r: 70, g: 70, b: 70, a: 0 }, num5 / 8f32 + 0.5f32), 0.4f32);
            let mut num6 = 0f32;
            while num6 < PI * 2f32 {
                let pos = add(floor2(vec2), scale2(rotated_by([1f32, 0f32], num6), num5));
                let d = DrawData::new8(tex.clone(), pos, Some(frame(w, h, 6, wf)), color4, rot, origin_wh(w, h, 6), 1f32, effect);
                push_wing(b, d);
                num6 += PI / 2f32;
            }
        }
        return;
    }

    if wings == 34 {
        if b.wings_always_animated {
            square_stealth(b);
            let color5 = stealth_rgba(250f32, b.stealth, 100f32);
            let vec3 = [centre[0] - 4f32 * b.direction as f32, centre[1]];
            let rect = shrink(frame(w, h, 6, wf));
            let d = DrawData::new8(tex, floor2(vec3), Some(rect), color5, rot, half_size(rect), 1f32, effect);
            push_wing(b, d);
        }
        return;
    }

    if wings == 51 {
        square_stealth(b);
        // GetLunaGlowColor(scaleByShadow: true).
        let n = remap(wrapped_lerp(0f32, 1f32, (b.misc_counter % 100) as f32 / 100f32), 0f32, 1f32, 0.85f32, 1f32);
        let glow = get_immune_alpha_pure(multiply(Rgba { r: 255, g: 255, b: 255, a: 100 }, n), b.immune_alpha, b.shimmer_transparency, shadow);
        let vec4 = [vector[0] - 4f32 * b.direction as f32, vector[1] - 7f32 + if dirs[1] < 0f32 { 8f32 } else { 6f32 }];
        let rect = shrink(frame(w, h, 8, wf));
        let d = DrawData::new8(tex, floor2(vec4), Some(rect), multiply(glow, b.stealth), rot, half_size(rect), 1f32, effect);
        push_wing(b, d);
        return;
    }

    if wings == 47 {
        // GetChickenBonesGlowColor(scaleByShadow: true, wings: true).
        let mut glow = get_immune_alpha_pure(Rgba { r: 255, g: 255, b: 255, a: 0 }, b.immune_alpha, b.shimmer_transparency, shadow);
        square_stealth(b);
        if b.stealth == 1f32 {
            glow.a = 180;
        }
        glow = multiply(glow, b.stealth);
        let oy = super::player_body::OFFSETS_PLAYER_HEADGEAR_Y[(b.body_frame[1] / b.body_frame[3]) as usize] - 2f32;
        let v = at(vector, [1f32, 1f32 + oy], dirs);
        let vec5 = floor2([v[0] - 4f32 * b.direction as f32, v[1]]);
        let rect = shrink(frame(w, h, 11, wf));
        for (t, c) in [(tex, col_body), (glow_tex(env, 366), glow)] {
            let d = DrawData::new8(t, vec5, Some(rect), c, rot, half_size(rect), 1f32, effect);
            push_wing(b, d);
        }
        return;
    }

    if wings == 48 {
        if b.wings_always_animated {
            let vec7 = [centre[0] + 4f32 * dirs[0] - 4f32 * b.direction as f32, centre[1]];
            let rect = shrink(frame(w, h, 8, wf));
            let d = DrawData::new8(tex, floor2(vec7), Some(rect), col_body, rot, half_size(rect), 1f32, effect);
            push_wing(b, d);
        }
        return;
    }

    if wings == 40 {
        square_stealth(b);
        let color7 = stealth_rgba(250f32, b.stealth, 100f32);
        let vector14 = at(vector, [-4f32, 0f32], dirs);
        // The loop runs for j = 0 only (the mirrored j = 1 pass is `for (int j = 0; j < 1; j++)`).
        let j = 0i32;
        let scale = [1f32, 1f32];
        let mut zero = [0f32, 0f32];
        zero[0] = (b.direction * 3) as f32;
        let vel = [b.velocity_x, b.velocity_y];
        let vector15 = scale2(vel, -1.5f32);
        let (mut num7, mut num8, mut num9) = (0i32, 8i32, 4f32);
        if b.velocity_y == 0f32 {
            num7 = 8;
            num8 = 14;
            num9 = 3f32;
        }
        for k in num7..num8 {
            let vec8 = vector14;
            let rect = shrink(frame(w, h, 14, k));
            let num10 = (k - num7) % (num9 as i32);
            let ang = (b.misc_counter as f32 / 300f32 * (2f32 + num10 as f32) + num10 as f32 * 0.5f32 + j as f32 * 1.3f32) * (PI * 2f32);
            let vector16 = scale2(rotated_by([0f32, 0.5f32], ang), (num10 + 1) as f32);
            let mut vec8 = add(vec8, vector16);
            vec8 = add(vec8, scale2(vector15, num10 as f32 / num9));
            vec8 = add(vec8, zero);
            let d = DrawData::new8(tex.clone(), floor2(vec8), Some(rect), color7, rot, half_size(rect), scale[0], effect);
            push_wing(b, d);
        }
        return;
    }

    if wings == 39 {
        if b.wings_always_animated {
            square_stealth(b);
            let vec9 = at(vector, [-6f32, -7f32], dirs);
            let rect = shrink(frame(w, h, 6, wf));
            let d = DrawData::new8(tex, floor2(vec9), Some(rect), col_body, rot, half_size(rect), 1f32, effect);
            push_wing(b, d);
        }
        return;
    }

    if wings == 50 {
        let vec10 = [vector[0] - 4f32 * b.direction as f32, vector[1]];
        let value10 = frame(w, h, 11, wf);
        let origin = origin_wh2(w, h, 11);
        let d = DrawData::new8(tex.clone(), floor2(vec10), Some(value10), col_body, rot, origin, 1f32, effect);
        push_wing(b, d);
        let color8 = multiply(
            multiply(get_immune_alpha_pure(WHITE, b.immune_alpha, b.shimmer_transparency, shadow), b.stealth * b.stealth),
            1f32 - shadow,
        );
        let d = DrawData::new8(tex, floor2(vec10), Some(value10), color8, rot, origin, 1f32, effect);
        push_wing(b, d);
        return;
    }

    if wings == 49 {
        // vector10 = Main.OffsetsPlayerHeadgear[bodyFrame.Y / bodyFrame.Height] with Y - 2; vector11 = (1, 1) + vector10.
        let oy = super::player_body::OFFSETS_PLAYER_HEADGEAR_Y[(b.body_frame[1] / b.body_frame[3]) as usize] - 2f32;
        let vector11 = [1f32, 1f32 + oy];
        let vec6 = [at(vector, vector11, dirs)[0] - 4f32 * b.direction as f32, at(vector, vector11, dirs)[1]];
        let rect = shrink(frame(w, h, 11, wf));
        let d = DrawData::new8(tex, floor2(vec6), Some(rect), col_body, rot, half_size(rect), 1f32, effect);
        push_wing(b, d);
        return;
    }

    // The generic branch: a wing offset, the colour, and the main quad (PlayerDrawLayers.cs 983-1000).
    let (mut num12, mut num13, mut num14) = (0i32, 0i32, 4i32);
    match wings {
        43 => {
            num13 = -5;
            num12 = -7;
            num14 = 7;
        }
        44 => num14 = 7,
        5 => {
            num13 = 4;
            num12 -= 4;
        }
        27 => num13 = 3,
        41 => num13 = -1,
        12 => {
            num13 = -1;
            num12 = -1;
        }
        _ => {}
    }
    let mut color9 = col_body;
    if wings == 9 || wings == 29 {
        square_stealth(b);
        color9 = stealth_rgba(250f32, b.stealth, 100f32);
    }
    if wings == 10 {
        square_stealth(b);
        color9 = stealth_rgba(250f32, b.stealth, 175f32);
    }
    if wings == 31 {
        color9.a = (220f32 * b.stealth) as u8;
    }
    if wings == 32 {
        color9.a = (127f32 * b.stealth) as u8;
    }
    if wings == 6 {
        color9.a = (160f32 * b.stealth) as u8;
        color9 = multiply(color9, 0.9f32);
    }
    if wings == 11 {
        color9.a = color9.a.min(b.glove.g_fade);
    }
    let vector18 = at(vector, [(num13 - 9) as f32, (num12 + 2) as f32], dirs);
    let main_src = [0, (h / num14) * wf, w, h / num14];
    let d = DrawData::new8(tex.clone(), floor2(vector18), Some(main_src), color9, rot, origin_wh2(w, h, num14), 1f32, effect);
    push_wing(b, d);

    if wings == 43 && shadow == 0f32 {
        let scale2_ = b.stealth * b.stealth;
        let origin = origin_wh2(w, h, num14);
        let value11 = main_src;
        for _l in 0..2 {
            let pos = add(vector18, [rnd(env, -10, 10) as f32 * 0.125f32, rnd(env, -10, 10) as f32 * 0.125f32]);
            let color = multiply(Rgba { r: 230, g: 230, b: 230, a: 60 }, scale2_);
            let d = DrawData::new8(glow_tex(env, 272), pos, Some(value11), color, rot, origin, 1f32, effect);
            push_wing(b, d);
        }
    }

    match wings {
        23 => {
            square_stealth(b);
            let col = stealth_rgba(200f32, b.stealth, 200f32);
            let src = [0, (h / 4) * wf, w, h / 4];
            let d = DrawData::new8(named_tex(env, "Images/Flame_8"), floor2(vector18), Some(src), col, rot, origin_wh(w, h, 8), 1f32, effect);
            push_wing(b, d);
        }
        27 => {
            let src = [0, (h / 4) * wf, w, h / 4];
            let col = multiply(multiply(Rgba { r: 255, g: 255, b: 255, a: 127 }, b.stealth), 1f32 - shadow);
            let d = DrawData::new8(glow_tex(env, 92), floor2(vector18), Some(src), col, rot, origin_wh(w, h, 8), 1f32, effect);
            push_wing(b, d);
        }
        44 => {
            let col = multiply(multiply(WHITE, b.stealth), 1f32 - shadow);
            let d = DrawData::new8(extra_tex(env, 171), floor2(vector18), Some([0, (h / 7) * wf, w, h / 7]), col, rot, origin_wh(w, h, 14), 1f32, effect);
            push_wing(b, d);
        }
        30 => {
            let src = [0, (h / 4) * wf, w, h / 4];
            let col = multiply(multiply(Rgba { r: 255, g: 255, b: 255, a: 127 }, b.stealth), 1f32 - shadow);
            let d = DrawData::new8(glow_tex(env, 181), floor2(vector18), Some(src), col, rot, origin_wh(w, h, 8), 1f32, effect);
            push_wing(b, d);
        }
        38 => {
            let color10 = multiply(multiply(b.arkhalis_color, b.stealth), 1f32 - shadow);
            let src = [0, (h / 4) * wf, w, h / 4];
            let d = DrawData::new8(glow_tex(env, 251), floor2(vector18), Some(src), color10, rot, origin_wh(w, h, 8), 1f32, effect);
            push_wing(b, d);
            for k in (0..2usize).rev() {
                let old = env.extra.shadow_pos[k];
                let away = [old[0] - b.player_position[0], old[1] - b.player_position[1]];
                let c = multiply(multiply(Rgba { a: 0, ..color10 }, 1f32 - k as f32 / 3f32), 0.1f32);
                let mut n = 0f32;
                while n < 1f32 {
                    let round = rotated_by([2f32, 0f32], n / 0.04f32 * (PI * 2f32));
                    let pos = add(add(round, scale2(away, n)), vector18);
                    let d = DrawData::new8(glow_tex(env, 251), pos, Some(src), multiply(c, 1f32 - n), rot, origin_wh(w, h, 8), 1f32, effect);
                    push_wing(b, d);
                    n += 0.01f32;
                }
            }
        }
        29 => {
            let src = [0, (h / 4) * wf, w, h / 4];
            let col = multiply(multiply(multiply(Rgba { r: 255, g: 255, b: 255, a: 0 }, b.stealth), 1f32 - shadow), 0.5f32);
            let d = DrawData::new8(tex, floor2(vector18), Some(src), col, rot, origin_wh(w, h, 8), 1.06f32, effect);
            push_wing(b, d);
        }
        36 => {
            let src = [0, (h / 4) * wf, w, h / 4];
            let col = multiply(multiply(Rgba { r: 255, g: 255, b: 255, a: 0 }, b.stealth), 1f32 - shadow);
            let d = DrawData::new8(glow_tex(env, 213), floor2(vector18), Some(src), col, rot, origin_wh(w, h, 8), 1.06f32, effect);
            push_wing(b, d);
            let spinning = [0f32, 2f32 - shadow * 2f32];
            for m in 0..4 {
                let pos = add(rotated_by(spinning, PI / 2f32 * m as f32), floor2(vector18));
                let col = multiply(multiply(Rgba { r: 127, g: 127, b: 127, a: 127 }, b.stealth), 1f32 - shadow);
                let d = DrawData::new8(glow_tex(env, 213), pos, Some(src), col, rot, origin_wh(w, h, 8), 1f32, effect);
                push_wing(b, d);
            }
        }
        31 => {
            let mut color12 = lerp_colour(
                Rgba { r: 255, g: 105, b: 180, a: 255 },
                Rgba { r: 220, g: 20, b: 60, a: 255 },
                (2f32 * PI * (b.misc_counter as f32 / 100f32)).cos() * 0.4f32 + 0.5f32,
            );
            color12.a = 0;
            let src = [0, (h / 4) * wf, w, h / 4];
            for n in 0..4 {
                let v22 = rotated_by([(2f32 * PI * (b.misc_counter as f32 / 60f32)).cos() * 0.5f32 + 0.5f32, 0f32], n as f32 * (PI / 2f32));
                let pos = add(floor2(vector18), v22);
                let col = multiply(multiply(multiply(color12, b.stealth), 1f32 - shadow), 0.5f32);
                let d = DrawData::new8(tex.clone(), pos, Some(src), col, rot, origin_wh(w, h, 8), 1f32, effect);
                push_wing(b, d);
            }
            let col = multiply(multiply(multiply(color12, b.stealth), 1f32 - shadow), 1f32);
            let d = DrawData::new8(tex, floor2(vector18), Some(src), col, rot, origin_wh(w, h, 8), 1f32, effect);
            push_wing(b, d);
        }
        32 => {
            let src = [0, (h / 4) * wf, w, h / 4];
            let col = multiply(multiply(Rgba { r: 255, g: 255, b: 255, a: 0 }, b.stealth), 1f32 - shadow);
            let d = DrawData::new8(glow_tex(env, 183), floor2(vector18), Some(src), col, rot, origin_wh(w, h, 8), 1.06f32, effect);
            push_wing(b, d);
        }
        _ => {}
    }
    let _ = centre;
}
