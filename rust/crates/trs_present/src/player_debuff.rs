//! Plan 69 (7e6-b): the flying carpet (`DrawPlayer_03_Carpet`), the portable stool (`DrawPlayer_03_PortableStool`), the
//! webbed back (`DrawPlayer_06_WebbedDebuffBack`), the pulley (`DrawPlayer_24_Pulley`) and the frozen or webbed debuff
//! (`DrawPlayer_33_FrozenOrWebbedDebuff`) (PlayerDrawLayers.cs 230, 246, 392, 3034, 3995). Each draws its quads when its
//! condition holds; the conditions and the arithmetic follow vanilla, the `(int)` casts included.

use super::player_body::{named_tex, BodyDraw, BodyEnv};
use super::player_colour::{multiply, Rgba};
use super::player_quad::DrawData;

/// `drawinfo.Position - Main.screenPosition`.
fn screen_offset(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    [b.position[0] - env.screen[0], b.position[1] - env.screen[1]]
}

/// The anchor of the body-frame debuffs: `(int)(Position - screen - bodyFrame.Width/2 + width/2, Position.Y - screen + height -
/// bodyFrame.Height + 4 + extra_y)`, then `+ bodyPosition + (bodyFrame.Width/2, bodyFrame.Height/2)`.
pub(crate) fn body_debuff_anchor(b: &BodyDraw, env: &BodyEnv, extra_y: f32) -> [f32; 2] {
    let s = screen_offset(b, env);
    let (bw, bh) = (b.body_frame[2], b.body_frame[3]);
    let x = (s[0] - (bw / 2) as f32 + (b.width / 2) as f32) as i32 as f32;
    let y = (s[1] + b.height as f32 - bh as f32 + 4f32 + extra_y) as i32 as f32;
    [x + b.body_position[0] + (bw / 2) as f32, y + b.body_position[1] + (bh / 2) as f32]
}

/// `Color.R = (byte)((double)(int)R * 0.55)` for each channel (the frozen tint).
fn dim_frozen(v: u8) -> u8 {
    ((v as i32) as f64 * 0.55) as u8
}

/// One quad of a debuff or carpet layer: `texture`, `source`, `color`, `rotation`, `origin`, scale 1, the player's effect and
/// the dye shader (0 for none).
fn push(b: &mut BodyDraw, env: &BodyEnv, name: &str, pos: [f32; 2], source: Option<[i32; 4]>, color: Rgba, origin: [f32; 2], shader: i32) {
    let tex = named_tex(env, name);
    let mut d = DrawData::new8(tex, pos, source, color, b.body_rotation, origin, 1f32, b.player_effect);
    d.shader = shader;
    b.push(d);
}

/// `DrawPlayer_03_Carpet` (PlayerDrawLayers.cs 230): the flying carpet at `carpetFrame`, drawn with `colorArmorLegs`.
pub fn draw_03_carpet(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if b.carpet_frame < 0 {
        return;
    }
    let (w, h) = (env.size)("Images/FlyingCarpet");
    let num = if b.grav_dir == -1f32 { 10f32 } else { 0f32 };
    let s = screen_offset(b, env);
    let pos = [
        (s[0] + (b.width / 2) as f32) as i32 as f32,
        (s[1] + (b.height / 2) as f32 + 28f32 * b.grav_dir + num) as i32 as f32,
    ];
    let source = [0, h / 6 * b.carpet_frame, w, h / 6];
    let origin = [(w / 2) as f32, (h / 8) as f32];
    let colour = b.color_armor_legs;
    push(b, env, "Images/FlyingCarpet", pos, Some(source), colour, origin, b.carpet_dye);
}

/// `DrawPlayer_03_PortableStool` (PlayerDrawLayers.cs 246): the stool under a player who is using it (not in a shadow).
pub fn draw_03_portable_stool(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !b.stool_in_use || b.shadow != 0f32 {
        return;
    }
    let (w, h) = (env.size)("Images/Extra_102");
    let s = screen_offset(b, env);
    let pos = [
        (s[0] + (b.width / 2) as f32) as i32 as f32,
        (s[1] + b.height as f32 + 28f32) as i32 as f32,
    ];
    let origin = [w as f32 * 0.5f32, h as f32];
    let colour = b.color_armor_legs;
    push(b, env, "Images/Extra_102", pos, Some([0, 0, w, h]), colour, origin, b.stool_dye);
}

/// `DrawPlayer_06_WebbedDebuffBack` (PlayerDrawLayers.cs 392): the web on the back of a webbed player in the air.
pub fn draw_06_webbed_back(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !(b.webbed && b.shadow == 0f32 && b.velocity_y != 0f32) {
        return;
    }
    let (w, h) = (env.size)("Images/Extra_32");
    let pos = body_debuff_anchor(b, env, 0f32);
    let colour = multiply(b.color_armor_body, 0.75f32);
    push(b, env, "Images/Extra_32", pos, None, colour, [w as f32 / 2f32, h as f32 / 2f32], 0);
}

/// `DrawPlayer_24_Pulley` (PlayerDrawLayers.cs 3034): the pulley beside a player on a pulley, when no item is in use.
pub fn draw_24_pulley(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !(b.glove.pulley && b.item_animation == 0) {
        return;
    }
    let (w, h) = (env.size)("Images/PlayerPulley");
    let s = screen_offset(b, env);
    // pulleyDir 2: (num2, num) = (0, -25) and no rotation; otherwise (num4, num3) = (10, -26) and rotation 0.35 * -direction.
    let (num_x, num_y, rot) = if b.pulley_dir == 2 {
        (0i32, -25i32, 0f32)
    } else {
        (10i32, -26i32, 0.35f32 * (-b.direction) as f32)
    };
    let x = (s[0] + (b.width / 2) as f32 - (9 * b.direction) as f32) as i32 as f32 + (num_x * b.direction) as f32;
    let y = (s[1] + (b.height / 2) as f32 + 2f32 * b.grav_dir + num_y as f32 * b.grav_dir) as i32 as f32;
    let source = [0, (h / 2) * b.pulley_frame, w, h / 2];
    let colour = b.color_armor_head;
    let tex = named_tex(env, "Images/PlayerPulley");
    let mut d = DrawData::new8(tex, [x, y], Some(source), colour, rot, [(w / 2) as f32, (h / 4) as f32], 1f32, b.player_effect);
    d.shader = 0;
    b.push(d);
}

/// `DrawPlayer_33_FrozenOrWebbedDebuff` (PlayerDrawLayers.cs 3995): the frozen tint (not while shimmering), or the web on a
/// webbed player who is on the ground.
pub fn draw_33_frozen_or_webbed(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if b.shimmering {
        return;
    }
    if b.glove.frozen && b.shadow == 0f32 {
        let c = b.color_armor_body;
        let tint = Rgba { r: dim_frozen(c.r), g: dim_frozen(c.g), b: dim_frozen(c.b), a: dim_frozen(c.a) };
        let (w, h) = (env.size)("Images/Frozen");
        let pos = body_debuff_anchor(b, env, 0f32);
        push(b, env, "Images/Frozen", pos, Some([0, 0, w, h]), tint, [w as f32 / 2f32, h as f32 / 2f32], 0);
    } else if b.webbed && b.shadow == 0f32 && b.velocity_y == 0f32 {
        let (w, h) = (env.size)("Images/Extra_31");
        let pos = body_debuff_anchor(b, env, (b.height / 2) as f32);
        let colour = multiply(b.color_armor_body, 0.75f32);
        push(b, env, "Images/Extra_31", pos, None, colour, [w as f32 / 2f32, h as f32 / 2f32], 0);
    }
}
