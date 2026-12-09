//! The balloon layers: `DrawPlayer_11_Balloons` (PlayerDrawLayers.cs 1140-1172) and `DrawPlayer_12_1_BalloonFronts` (1107-1139),
//! plan 69 7e5-s4, literal.
//!
//! The animation frame of the balloons that do not use torso framing reads `DateTime.Now.Millisecond` (vanilla), which
//! the snapshot does not carry. It is the input `b.balloon_frame` (a stand-in of 0 from the feed until a server clock is
//! carried): the states whose frame is read are not comparable (`b.unported`).

use super::player_body::{named_tex, BodyDraw, BodyEnv};
use super::player_quad::{DrawData, Tex};

/// `ArmorIDs.Balloon.Count` (vanilla ArmorIDs.cs, class Balloon).
const BALLOON_COUNT: i32 = 20;

/// `ArmorIDs.Balloon.Sets.UsesTorsoFraming` (vanilla ArmorIDs.cs: `CreateBoolSet(false, 18)`).
fn uses_torso_framing(id: i32) -> bool {
    id == 18
}

/// `Main.OffsetsPlayerOffhand` (vanilla Main.cs 482-505).
const OFFSETS_PLAYER_OFFHAND: [[f32; 2]; 20] = [
    [14.0, 20.0], [14.0, 20.0], [14.0, 20.0], [14.0, 18.0], [14.0, 20.0],
    [16.0, 4.0], [16.0, 16.0], [18.0, 14.0], [18.0, 14.0], [18.0, 14.0],
    [16.0, 16.0], [16.0, 16.0], [16.0, 16.0], [16.0, 16.0], [14.0, 14.0],
    [14.0, 14.0], [12.0, 14.0], [14.0, 16.0], [16.0, 16.0], [16.0, 16.0],
];

fn balloon_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Acc_Balloon_{k}"))
}

fn balloon_size(env: &BodyEnv, k: i32) -> (i32, i32) {
    (env.size)(&format!("Images/Acc_Balloon_{k}"))
}

/// The shared body of both balloon layers: the torso-framed draw, or the animated draw (not comparable: the clock).
fn balloon_layer(b: &mut BodyDraw, env: &mut BodyEnv, id: i32, shader: i32) {
    if uses_torso_framing(id) {
        // (int)(Position.X - screen.X - bodyFrame.Width / 2 + width / 2), (int)(Position.Y - screen.Y + height - bodyFrame.Height + 4)
        let x = (b.position[0] - env.screen[0] - (b.body_frame[2] / 2) as f32 + (b.width / 2) as f32) as i32 as f32;
        let y = (b.position[1] - env.screen[1] + b.height as f32 - b.body_frame[3] as f32 + 4f32) as i32 as f32;
        let pos = [x + b.body_position[0] + b.body_vect[0], y + b.body_position[1] + b.body_vect[1]];
        let mut d = DrawData::new8(balloon_tex(env, id), pos, Some(b.body_frame), b.color_armor_body, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        d.shader = shader;
        b.push(d);
        return;
    }
    // The animation frame: vanilla reads DateTime.Now; not comparable.
    b.unported.push("balloon animation frame (DateTime.Now): not comparable (7e5-s4)");
    let num = b.balloon_frame;
    // vector = Main.OffsetsPlayerOffhand[bodyFrame.Y / 56]; mirrored when facing left; minus the height when gravity is reversed.
    let mut vector = OFFSETS_PLAYER_OFFHAND[(b.body_frame[1] / 56) as usize];
    if b.direction != 1 {
        vector[0] = b.width as f32 - vector[0];
    }
    if b.grav_dir != 1f32 {
        vector[1] -= b.height as f32;
    }
    // vector3 = Position - screen + vector * (1, gravDir) + (0, height - bodyFrame.Height) + (0, 8 + 6)
    let v3x = b.position[0] - env.screen[0] + vector[0] * 1f32;
    let v3y = b.position[1] - env.screen[1] + vector[1] * b.grav_dir;
    let v3 = [v3x + 0f32, v3y + (b.height - b.body_frame[3]) as f32 + 0f32 + 14f32];
    let v3 = [v3[0].floor(), v3[1].floor()];
    let (w, h) = balloon_size(env, id);
    let src = [0, (h / 4) * num, w, h / 4];
    let origin = [26f32 + b.direction as f32 * 4f32, 28f32 + b.grav_dir * 6f32];
    let mut d = DrawData::new8(balloon_tex(env, id), v3, Some(src), b.color_armor_body, b.body_rotation, origin, 1f32, b.player_effect);
    d.shader = shader;
    b.push(d);
}

/// `DrawPlayer_11_Balloons`.
pub fn draw_11_balloons(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.balloon_id <= 0 || b.balloon_id >= BALLOON_COUNT {
        return;
    }
    let shader = b.copied.balloon;
    balloon_layer(b, env, b.balloon_id, shader);
}

/// `DrawPlayer_12_1_BalloonFronts`.
pub fn draw_12_1_balloon_fronts(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.balloon_front <= 0 || b.balloon_front >= BALLOON_COUNT {
        return;
    }
    let shader = b.copied.balloon_front;
    balloon_layer(b, env, b.balloon_front, shader);
}
