//! The hand and waist accessory layers: `DrawPlayer_18_OffhandAcc` (PlayerDrawLayers.cs 2046-2055), `DrawPlayer_19_WaistAcc`
//! (2068-2082) and `DrawPlayer_29_OnhandAcc` (3859-3868), plan 69 7e5-s6, literal.
//!
//! The front accessory (32) and the bladed glove (30) are not in this module yet.

use super::player_body::{named_tex, BodyDraw, BodyEnv};
use super::player_quad::DrawData;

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
