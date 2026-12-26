//! The hand and waist accessory layers: `DrawPlayer_18_OffhandAcc` (PlayerDrawLayers.cs 2046-2055), `DrawPlayer_19_WaistAcc`
//! (2068-2082) and `DrawPlayer_29_OnhandAcc` (3859-3868), plan 69 7e5-s6, literal.
//!
//! The front accessory (32) and the bladed glove (30) are not in this module yet.

use super::player_body::{glitter_strip_colour, glow_tex, named_tex, BodyDraw, BodyEnv};
use super::player_quad::{DrawData, FLIP_H};

/// `ArmorIDs.HandOff.Count` (vanilla ArmorIDs.cs).
const HANDOFF_COUNT: i32 = 19;
/// `ArmorIDs.HandOn.Count` (vanilla ArmorIDs.cs).
const HANDON_COUNT: i32 = 33;
/// `ArmorIDs.Waist.Count` (vanilla ArmorIDs.cs, class Waist).
const WAIST_COUNT: i32 = 18;
/// `ArmorIDs.Waist.Sets.UsesTorsoFraming` (vanilla ArmorIDs.cs, class Waist: `CreateBoolSet(false, 5, 10, 10, 12, 17)`).
fn waist_uses_torso_framing(id: i32) -> bool {
    matches!(id, 5 | 10 | 12 | 17)
}

/// The shared `(int)(Position.X - screen.X - bodyFrame.Width / 2 + width / 2), (int)(Position.Y - screen.Y + height - bodyFrame.Height + 4)`
/// base of the hand layers, plus `bodyPosition + (bodyFrame.Width / 2, bodyFrame.Height / 2)`.
fn hand_position(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    let x = (b.position[0] - env.screen[0] - (b.body_frame[2] / 2) as f32 + (b.width / 2) as f32) as i32 as f32;
    let y = (b.position[1] - env.screen[1] + b.height as f32 - b.body_frame[3] as f32 + 4f32) as i32 as f32;
    [
        x + b.body_position[0] + (b.body_frame[2] / 2) as f32,
        y + b.body_position[1] + (b.body_frame[3] / 2) as f32,
    ]
}

/// `DrawPlayer_18_OffhandAcc`.
pub fn draw_18_offhand_acc(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !b.composite.uses_composite_back_hand_acc && b.handoff > 0 && b.handoff < HANDOFF_COUNT {
        let pos = hand_position(b, env);
        let tex = named_tex(env, &format!("Images/Acc_HandsOff_{}", b.handoff));
        let mut d = DrawData::new8(tex, pos, Some(b.body_frame), b.color_armor_body, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        d.shader = b.copied.hand_off;
        b.push(d);
    }
}

/// `DrawPlayer_29_OnhandAcc`.
pub fn draw_29_onhand_acc(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !b.composite.uses_composite_front_hand_acc && b.handon > 0 && b.handon < HANDON_COUNT {
        let pos = hand_position(b, env);
        let tex = named_tex(env, &format!("Images/Acc_HandsOn_{}", b.handon));
        let mut d = DrawData::new8(tex, pos, Some(b.body_frame), b.color_armor_body, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        d.shader = b.copied.hand_on;
        b.push(d);
    }
}

/// `DrawPlayer_19_WaistAcc`.
pub fn draw_19_waist_acc(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.waist > 0 && b.waist < WAIST_COUNT {
        let frame = if waist_uses_torso_framing(b.waist) { b.body_frame } else { b.leg_frame };
        // (int)(Position.X - screen.X - legFrame.Width / 2 + width / 2), (int)(Position.Y - screen.Y + height - legFrame.Height + 4)
        let x = (b.position[0] - env.screen[0] - (b.leg_frame[2] / 2) as f32 + (b.width / 2) as f32) as i32 as f32;
        let y = (b.position[1] - env.screen[1] + b.height as f32 - b.leg_frame[3] as f32 + 4f32) as i32 as f32;
        let pos = [x + b.leg_position[0] + b.leg_vect[0], y + b.leg_position[1] + b.leg_vect[1]];
        let tex = named_tex(env, &format!("Images/Acc_Waist_{}", b.waist));
        let mut d = DrawData::new8(tex, pos, Some(frame), b.color_armor_legs, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
        d.shader = b.copied.waist;
        b.push(d);
    }
}

/// `ArmorIDs.Front.Count` (vanilla ArmorIDs.cs, class Front).
const FRONT_COUNT: i32 = 18;

/// `ArmorIDs.Front.Sets.DontDrawIfWearingAScarfOrCape` (vanilla: `CreateBoolSet(false, 13)`).
fn front_dont_draw_if_scarf_or_cape(id: i32) -> bool {
    id == 13
}

/// `ArmorIDs.Neck.Sets.IsAScarf` (vanilla: `CreateBoolSet(false, 8, 9)`).
fn neck_is_a_scarf(id: i32) -> bool {
    matches!(id, 8 | 9)
}

/// `ArmorIDs.Back.Sets.IsACape` (vanilla: `CreateBoolSet(false, 1, 2, 3, 4, 5, 6, 14, 24, 34, 36, 39, 41)`).
fn back_is_a_cape(id: i32) -> bool {
    matches!(id, 1 | 2 | 3 | 4 | 5 | 6 | 14 | 24 | 34 | 36 | 39 | 41)
}

/// `Player.GetFrontDrawOffset` (Player.cs 4893): `(-2, 0) * Directions` for front 13, else zero.
fn front_draw_offset(b: &BodyDraw) -> [f32; 2] {
    if b.front_id == 13 {
        [-2f32 * b.direction as f32, 0f32]
    } else {
        [0f32, 0f32]
    }
}

/// The shared early exit of both front parts (vanilla `DrawPlayer_32_FrontAcc_FrontPart` / `_BackPart`).
fn front_part_skipped(b: &BodyDraw) -> bool {
    b.front_id <= 0
        || b.front_id >= FRONT_COUNT
        || (front_dont_draw_if_scarf_or_cape(b.front_id)
            && ((b.neck > 0 && neck_is_a_scarf(b.neck)) || (b.back_id > 0 && back_is_a_cape(b.back_id))))
}

/// `DrawPlayer_32_FrontAcc_FrontPart` (the front half of the frame, PlayerDrawLayers.cs 3905-3960), with the front-12 glitter
/// strip (LiquidRenderer.GetShimmerGlitterColor at the server's `timeForVisualEffects`, plan 69 7e8-s1).
fn front_part(b: &mut BodyDraw, env: &mut BodyEnv, back_half: bool) {
    if front_part_skipped(b) {
        return;
    }
    let num = b.body_frame[2] / 2;
    let mut frame = b.body_frame;
    let mut body_vect = b.body_vect;
    if back_half {
        frame[2] -= num;
        frame[0] += num;
        if b.player_effect & 1 == 0 {
            body_vect[0] -= num as f32;
        }
    } else {
        frame[2] -= num;
        if b.player_effect & 1 != 0 {
            body_vect[0] -= num as f32;
        }
    }
    let off = front_draw_offset(b);
    let base = hand_position(b, env);
    let pos = [off[0] + base[0], off[1] + base[1]];
    let tex = named_tex(env, &format!("Images/Acc_Front_{}", b.front_id));
    let mut d = DrawData::new8(tex, pos, Some(frame), b.color_armor_body, b.body_rotation, body_vect, 1f32, b.player_effect);
    d.shader = b.copied.front;
    b.push(d);
    if b.front_id == 12 {
        // PlayerDrawLayers.cs 3930-3950 (front part) and 3978-3994 (back part): the glitter strip over the half frame,
        // two pixels wide per step, GlowMask 331, shader cFront.
        let (num2, num4) = if b.player_effect & FLIP_H != 0 { (frame[2] - 2, -2) } else { (0, 2) };
        for i in 0..frame[2] / 2 {
            let src = [frame[0] + 2 * i, frame[1], 2, frame[3]];
            let color = glitter_strip_colour(b, env, i);
            let mut g = DrawData::new8(glow_tex(env, 331), [pos[0] + (num2 + i * num4) as f32, pos[1]], Some(src), color, b.body_rotation, body_vect, 1f32, b.player_effect);
            g.shader = b.copied.front;
            b.push(g);
        }
    }
}

/// `DrawPlayer_32_FrontAcc_BackPart` (PlayerDrawLayers.cs 3962-3994): the back half, drawn before 25_Shield.
pub fn draw_32_front_acc_back_part(b: &mut BodyDraw, env: &mut BodyEnv) {
    front_part(b, env, true);
}

/// `DrawPlayer_32_FrontAcc_FrontPart` at renderer line 244 (not `drawFrontAccInNeckAccLayer`).
pub fn draw_32_front_acc_front_part(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !b.composite.draw_front_acc_in_neck_acc_layer {
        front_part(b, env, false);
    }
}

/// The same at line 223, with the flag: after the face, or with the head a mount draws.
pub(crate) fn front_part_at_the_neck(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.composite.draw_front_acc_in_neck_acc_layer {
        crate::player_body::torso_minus(b, env);
        front_part(b, env, false);
        crate::player_body::torso_plus(b, env);
    }
}
