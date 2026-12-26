//! The cloak and the shield layers: `DrawPlayer_01_2_JimsCloak` (PlayerDrawLayers.cs 339-348), `DrawPlayer_25_Shield`
//! (3057-3129) and `DrawPlayer_26_SolarShield` (3130-3147), plan 69 7e5-s5, literal.
//!
//! The shield's raised flicker reads `Main.GlobalTimeWrappedHourly` (`env.global_time`). Vanilla builds a fourth item
//! (`colorArmorBody2`) and never adds it to the cache: the port does not add it either.
//! Not ported: the cart's reverse of the last two cache entries (`mount.Cart`), recorded in `b.unported`.

use super::player_body::{extra_tex, named_tex, BodyDraw, BodyEnv};
use super::player_colour::multiply;
use super::player_quad::DrawData;

/// `ArmorIDs.Shield.Count` (vanilla ArmorIDs.cs, class Shield).
const SHIELD_COUNT: i32 = 13;

/// `ShouldOverrideLegs_CheckShoes` (PlayerDrawLayers.cs 1243): the shoe 15.
fn should_override_legs_check_shoes(b: &BodyDraw) -> bool {
    b.shoe == 15
}

/// `DrawPlayer_01_2_JimsCloak`.
pub fn draw_01_2_jims_cloak(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !(b.legs == 60 && !b.is_sitting && !b.invis && (!should_override_legs_check_shoes(b) || b.wears_robe)) {
        return;
    }
    let x = (b.position[0] - env.screen[0] - (b.leg_frame[2] / 2) as f32 + (b.width / 2) as f32) as i32 as f32;
    let y = (b.position[1] - env.screen[1] + b.height as f32 - b.leg_frame[3] as f32 + 4f32) as i32 as f32;
    let pos = [x + b.leg_position[0] + b.leg_vect[0], y + b.leg_position[1] + b.leg_vect[1]];
    let mut d = DrawData::new8(extra_tex(env, 153), pos, Some(b.leg_frame), b.color_armor_legs, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
    d.shader = b.copied.legs;
    b.push(d);
}

fn shield_tex(env: &BodyEnv, k: i32) -> Option<super::player_quad::Tex> {
    named_tex(env, &format!("Images/Acc_Shield_{k}"))
}

/// `DrawPlayer_25_Shield`.
pub fn draw_25_shield(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.shield_id <= 0 || b.shield_id >= SHIELD_COUNT {
        return;
    }
    let k = b.shield_id;
    let mut zero = [0f32, 0f32];
    if b.shield_raised {
        zero[1] -= 4f32 * b.grav_dir;
    }
    let mut body_frame = b.body_frame;
    let zero2 = [0f32, 0f32];
    let mut body_vect = b.body_vect;
    let (sw, sh) = (env.size)(&format!("Images/Acc_Shield_{k}"));
    let _ = sh;
    if body_frame[2] != sw {
        body_frame[2] = sw;
        body_vect[0] += (body_frame[2] - sw) as f32;
        if b.player_effect & 1 != 0 {
            body_vect[0] = body_frame[2] as f32 - body_vect[0];
        }
    }
    // The base position: (int)(Position.X - screen.X - bodyFrame.Width / 2 + width / 2), (int)(Position.Y - screen.Y + height - bodyFrame.Height + 4)
    let px = (b.position[0] - env.screen[0] - (body_frame[2] / 2) as f32 + (b.width / 2) as f32) as i32 as f32;
    let py = (b.position[1] - env.screen[1] + b.height as f32 - b.body_frame[3] as f32 + 4f32) as i32 as f32;
    // zero2 + base + bodyPosition + (bodyFrame.Width / 2, bodyFrame.Height / 2) [+ rotation offset] + zero
    let centre = [(body_frame[2] / 2) as f32, (body_frame[3] / 2) as f32];
    let base = [zero2[0] + px + b.body_position[0] + centre[0] + zero[0], zero2[1] + py + b.body_position[1] + centre[1] + zero[1]];

    if b.shield_raised {
        let num = (env.global_time * (std::f32::consts::PI * 2f32)).sin();
        let x = 2.5f32 + 1.5f32 * num;
        let mut colour = b.color_armor_body;
        colour.a = 0;
        colour = multiply(colour, 0.45f32 - num * 0.15f32);
        for num2 in 0..4 {
            let f = num2 as f32;
            // sin_cos returns (sin, cos); (x, 0).RotatedBy(angle) = (x cos, x sin)
            let (sn, cs) = (f / 4f32 * (std::f32::consts::PI * 2f32)).sin_cos();
            let off = [x * cs, x * sn];
            let pos = [base[0] + off[0], base[1] + off[1]];
            let mut d = DrawData::new8(shield_tex(env, k), pos, Some(body_frame), colour, b.body_rotation, body_vect, 1f32, b.player_effect);
            d.shader = b.copied.shield;
            b.push(d);
        }
    }
    let mut d = DrawData::new8(shield_tex(env, k), base, Some(body_frame), b.color_armor_body, b.body_rotation, body_vect, 1f32, b.player_effect);
    d.shader = b.copied.shield;
    b.push(d);

    // The fourth raised item (colorArmorBody2) is built by vanilla and never added to the cache.
    if b.shield_raised && b.shield_parry > 0 {
        let num4 = b.shield_parry as f32 / 20f32;
        let num5 = 1.5f32 * num4;
        let vector0 = [base[0], base[1]];
        // vector2 = Position + Size / 2 - screen
        let vector2 = [b.position[0] + b.width as f32 / 2f32 - env.screen[0], b.position[1] + b.height as f32 / 2f32 - env.screen[1]];
        let vector3 = [vector0[0] - vector2[0], vector0[1] - vector2[1]];
        let vector = [vector0[0] + vector3[0] * num5, vector0[1] + vector3[1] * num5];
        let num6 = 1f32 + num5;
        let mut colour = b.color_armor_body;
        colour.a = (colour.a as f32 * (1f32 - num4)) as u8;
        colour = multiply(colour, 1f32 - num4);
        let mut d = DrawData::new8(shield_tex(env, k), vector, Some(body_frame), colour, b.body_rotation, body_vect, num6, b.player_effect);
        d.shader = b.copied.shield;
        b.push(d);
    }
    if b.mount_cart {
        // Over what was drawn last, in a cart.
        let n = b.cache.len();
        if n > 1 {
            b.cache.swap(n - 2, n - 1);
        }
    }
}

/// `DrawPlayer_26_SolarShield`.
pub fn draw_26_solar_shield(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !(b.solar_shields > 0 && b.shadow == 0f32 && !b.dead) {
        return;
    }
    let k = 61 + b.solar_shields - 1;
    let tex = extra_tex(env, k);
    let (w, h) = (env.size)(&format!("Images/Extra_{k}"));
    let colour = super::player_colour::Rgba { r: 255, g: 255, b: 255, a: 127 };
    // (solarShieldPos[0] * (1, 0.5)).ToRotation()
    let mut num = (b.solar_pos0[1] * 0.5f32).atan2(b.solar_pos0[0]);
    if b.direction == -1 {
        num += std::f32::consts::PI;
    }
    num += std::f32::consts::PI / 50f32 * b.direction as f32;
    // (int)(Position.X - screen.X + width / 2), (int)(Position.Y - screen.Y + height / 2) + solarShieldPos[0]
    let pos = [
        ((b.position[0] - env.screen[0] + (b.width / 2) as f32) as i32 as f32) + b.solar_pos0[0],
        ((b.position[1] - env.screen[1] + (b.height / 2) as f32) as i32 as f32) + b.solar_pos0[1],
    ];
    let origin = [w as f32 / 2f32, h as f32 / 2f32];
    let mut d = DrawData::new8(tex, pos, None, colour, num, origin, 1f32, b.player_effect);
    d.shader = b.copied.body;
    b.push(d);
}
