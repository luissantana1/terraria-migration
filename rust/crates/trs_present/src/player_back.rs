//! The back accessory layers: `DrawPlayer_08_Backpacks` (PlayerDrawLayers.cs 444-567), `DrawPlayer_08_1_Tails` (568-589) and
//! `DrawPlayer_10_BackAcc` (590-654), plan 69 7e5-s3, literal. Vanilla's `drawinfo.armorAdjust` is written by 10_BackAcc
//! (the later layers read it), so `b.armor_adjust` is written in the same place.
//!
//! The back 36 shimmer glitter strip (`LiquidRenderer.GetShimmerGlitterColor`) is drawn here too (plan 69 7e8-s1).

use super::player_body::{extra_tex, glitter_strip_colour, glow_tex, named_tex, BodyDraw, BodyEnv};
use super::player_colour::{get_immune_alpha_pure, multiply, Rgba};
use super::player_quad::{DrawData, Tex, FLIP_H};

/// `ArmorIDs.Back.Count` (vanilla ArmorIDs.cs, class Back).
const BACK_COUNT: i32 = 42;

/// `MountID.Sets.DoesNotOverrideBackpackDraw` (vanilla MountID.cs 17: 57, 58, 59, 60).
fn does_not_override_backpack_draw(mount: i32) -> bool {
    matches!(mount, 57 | 58 | 59 | 60)
}

fn acc_back_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Acc_Back_{k}"))
}

fn backpack_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/BackPack_{k}"))
}

fn backpack_size(env: &BodyEnv, k: i32) -> (i32, i32) {
    (env.size)(&format!("Images/BackPack_{k}"))
}

/// `Texture2D.Frame(1, n, 0, f)`: `[0, (h / n) * f, w, h / n]`.
fn vframe(w: i32, h: i32, n: i32, f: i32) -> [i32; 4] {
    [0, (h / n) * f, w, h / n]
}

/// `Position - Main.screenPosition + bodyPosition + new Vector2(width / 2, height - bodyFrame.Height / 2)`, in C#'s order.
fn base(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    let x = b.position[0] - env.screen[0] + b.body_position[0] + (b.width / 2) as f32;
    let y = b.position[1] - env.screen[1] + b.body_position[1] + (b.height - b.body_frame[3] / 2) as f32;
    [x, y]
}

/// `DrawPlayer_08_PlayerVisuallyHasFullArmorSet`.
fn full_armor_set(b: &BodyDraw, head: i32, body: i32, legs: i32) -> bool {
    b.head == head && b.body == body && b.legs == legs
}

fn push_shaded(b: &mut BodyDraw, mut d: DrawData, shader: i32) {
    d.shader = shader;
    b.push(d);
}

/// `DrawPlayer_08_Backpacks`.
pub fn draw_08_backpacks(b: &mut BodyDraw, env: &mut BodyEnv) {
    let dirs = [b.direction as f32, b.grav_dir];
    let effect = b.player_effect;
    let rot = b.body_rotation;
    let body_vect = b.body_vect;
    let frame_bf = b.body_frame;
    let bp = base(b, env);
    let stealth = b.stealth;
    let shadow = b.shadow;
    let counter = (b.misc_counter % 25) / 5;

    // Two armour-set glows: Extra 212 and 213, drawn with the body's shader.
    if full_armor_set(b, 266, 235, 218) {
        // (-2 + -2 * Directions.X, 0) + Position - screen + bodyPosition + (width / 2, height - bodyFrame.Height / 2)
        let v = [(-2f32 + -2f32 * dirs[0]) + b.position[0] - env.screen[0] + b.body_position[0] + (b.width / 2) as f32,
                 (0f32) + b.position[1] - env.screen[1] + b.body_position[1] + (b.height - b.body_frame[3] / 2) as f32];
        let v = [v[0].floor(), v[1].floor()];
        let tex = extra_tex(env, 212);
        let (w, h) = (env.size)("Images/Extra_212");
        let src = vframe(w, h, 5, counter);
        let color = multiply(get_immune_alpha_pure(Rgba { r: 250, g: 250, b: 250, a: 200 }, b.immune_alpha, b.shimmer_transparency, shadow), stealth);
        let d = DrawData::new8(tex, v, Some(src), color, rot, body_vect, 1f32, effect);
        push_shaded(b, d, b.copied.body);
    }
    if full_armor_set(b, 268, 237, 222) {
        let v = [(-9f32 + 1f32 * dirs[0]) + b.position[0] - env.screen[0] + b.body_position[0] + (b.width / 2) as f32,
                 (-4f32 * dirs[1]) + b.position[1] - env.screen[1] + b.body_position[1] + (b.height - b.body_frame[3] / 2) as f32];
        let v = [v[0].floor(), v[1].floor()];
        let tex = extra_tex(env, 213);
        let (w, h) = (env.size)("Images/Extra_213");
        let src = vframe(w, h, 5, counter);
        let color = multiply(get_immune_alpha_pure(Rgba { r: 250, g: 250, b: 250, a: 200 }, b.immune_alpha, b.shimmer_transparency, shadow), stealth);
        let d = DrawData::new8(tex, v, Some(src), color, rot, body_vect, 1f32, effect);
        push_shaded(b, d, b.copied.body);
    }

    // The held backpack 4818 (no owned 902 projectile): BackPack 8, no shader.
    if b.held_type == 4818 && b.owned_902 == 0 {
        // Open (7e5-s3): the probe's held 4818 state records no quad from vanilla; not comparable.
        b.unported.push("held backpack 4818 draw: vanilla emits none in the probe (open, 7e5-s3)");
        let v = [bp[0] + 0f32, bp[1] - 4f32 + 8f32];
        let v = [v[0].floor(), v[1].floor()];
        let (w, h) = backpack_size(env, 8);
        let _ = (w, h);
        let d = DrawData::new8(backpack_tex(env, 8), v, Some(frame_bf), b.color_armor_body, rot, body_vect, 1f32, effect);
        b.push(d);
    }

    let mount_ok = !b.mount_active || (b.mount_type >= 0 && does_not_override_backpack_draw(b.mount_type));
    if b.backpack_id > 0 && b.backpack_id < BACK_COUNT && mount_ok {
        // (0, 8) + ... + (0, -4): the accessory's own offset, then the back's y.
        let v = [bp[0], bp[1] - 4f32 + 8f32];
        let v = [v[0].floor(), v[1].floor()];
        let d = DrawData::new8(acc_back_tex(env, b.backpack_id), v, Some(frame_bf), b.color_armor_body, rot, body_vect, 1f32, effect);
        push_shaded(b, d, b.copied.backpack);
        return;
    }

    // No backpack accessory: the held-item backpacks of the vanilla switch.
    let held = b.held_type;
    if !(held == 1178 || held == 779 || held == 5134 || held == 1295 || held == 1910) && !b.turtle_armor && b.body != 106 && b.body != 170 {
        return;
    }
    // Open (7e5-s3): in the probe's held-backpack states vanilla draws no quads, the cause is not found; not comparable.
    b.unported.push("held backpack draw: vanilla emits none in the probe (open, 7e5-s3)");
    let mut num2 = 1i32;
    let num3 = -4f32;
    let num4 = -8f32;
    let mut shader = 0i32;
    if b.turtle_armor {
        num2 = 4;
        shader = b.copied.body;
    } else if b.body == 106 {
        num2 = 6;
        shader = b.copied.body;
    } else if b.body == 170 {
        num2 = 7;
        shader = b.copied.body;
    } else {
        num2 = match held {
            1178 => 1,
            779 => 2,
            5134 => 9,
            1295 => 3,
            1910 => 5,
            _ => num2,
        };
    }
    // vec5: (0, 8) and (0, -4) added to the base.
    let vec5 = [bp[0], bp[1] - 4f32 + 8f32];
    let vec5 = [vec5[0].floor(), vec5[1].floor()];
    // vec6: Position - screen + (width / 2, height - bodyFrame.Height / 2) + ((-9 + num3) * dir, (2 + num4) * gravDir) + (0, 8).
    let vec6 = [
        (b.position[0] - env.screen[0] + (b.width / 2) as f32) + (-9f32 + num3) * b.direction as f32,
        (b.position[1] - env.screen[1] + (b.height - b.body_frame[3] / 2) as f32) + (2f32 + num4) * b.grav_dir + 8f32,
    ];
    let vec6 = [vec6[0].floor(), vec6[1].floor()];
    let color = b.color_armor_body;
    match num2 {
        7 => {
            let (w, h) = backpack_size(env, 7);
            let _ = h;
            let src = [0, frame_bf[1], w, frame_bf[3]];
            let origin = [w as f32 * 0.5f32, body_vect[1]];
            let d = DrawData::new8(backpack_tex(env, 7), vec5, Some(src), color, rot, origin, 1f32, effect);
            push_shaded(b, d, shader);
        }
        4 | 6 => {
            let d = DrawData::new8(backpack_tex(env, num2), vec5, Some(frame_bf), color, rot, body_vect, 1f32, effect);
            push_shaded(b, d, shader);
        }
        _ => {
            let (w, h) = backpack_size(env, num2);
            let src = [0, 0, w, h];
            let origin = [(w / 2) as f32, (h / 2) as f32];
            let d = DrawData::new8(backpack_tex(env, num2), vec6, Some(src), color, rot, origin, 1f32, effect);
            push_shaded(b, d, shader);
        }
    }
}

/// `DrawPlayer_08_1_Tails`.
pub fn draw_08_1_tails(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !(b.tail_id > 0 && b.tail_id < BACK_COUNT && !b.mount_active) {
        return;
    }
    let mut zero = [0f32, 0f32];
    if b.is_sitting {
        zero[1] += -2f32;
    }
    if !b.male {
        zero[0] += 2f32 * b.direction as f32;
    }
    let bp = base(b, env);
    // zero + Position - screen + bodyPosition + (width / 2, height - bodyFrame.Height / 2) + (0, -4) + (0, 8)
    let v = [zero[0] + bp[0], zero[1] + bp[1] - 4f32 + 8f32];
    let v = [v[0].floor(), v[1].floor()];
    let d = DrawData::new8(acc_back_tex(env, b.tail_id), v, Some(b.body_frame), b.color_armor_body, b.body_rotation, b.body_vect, 1f32, b.player_effect);
    push_shaded(b, d, b.copied.tail);
}

/// `DrawPlayer_10_BackAcc`.
pub fn draw_10_back_acc(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.back_id <= 0 || b.back_id >= BACK_COUNT {
        return;
    }
    if b.front_id >= 1 && b.front_id <= 4 {
        let num = b.body_frame[1] / 56;
        if num < 1 || num > 5 {
            b.armor_adjust = 10;
        } else {
            if b.front_id == 1 {
                b.armor_adjust = 0;
            }
            if b.front_id == 2 {
                b.armor_adjust = 8;
            }
            if b.front_id == 3 {
                b.armor_adjust = 0;
            }
            if b.front_id == 4 {
                b.armor_adjust = 8;
            }
        }
    }
    let bp = base(b, env);
    let v = [bp[0], bp[1] - 4f32 + 8f32];
    let v = [v[0].floor(), v[1].floor()];
    let d = DrawData::new8(acc_back_tex(env, b.back_id), v, Some(b.body_frame), b.color_armor_body, b.body_rotation, b.body_vect, 1f32, b.player_effect);
    push_shaded(b, d, b.copied.back);
    if b.back_id == 36 {
        // PlayerDrawLayers.cs 630-650: the strip over the full frame (not halved), GlowMask 332, shader cBack.
        let frame = b.body_frame;
        let (num2, num4) = if b.player_effect & FLIP_H != 0 { (frame[2] - 2, -2) } else { (0, 2) };
        for i in 0..frame[2] / 2 {
            let src = [frame[0] + 2 * i, frame[1], 2, frame[3]];
            let color = glitter_strip_colour(b, env, i);
            let mut g = DrawData::new8(glow_tex(env, 332), [v[0] + (num2 + i * num4) as f32, v[1]], Some(src), color, b.body_rotation, b.body_vect, 1f32, b.player_effect);
            g.shader = b.copied.back;
            b.push(g);
        }
    }
}
