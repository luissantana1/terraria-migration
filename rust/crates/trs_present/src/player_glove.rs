//! `DrawPlayer_30_BladedGlove` (PlayerDrawLayers.cs 3869-3888), plan 69 7e5-s6c, literal.
//!
//! Vanilla draws the held claw item (`Item.claw[type]`) at `ItemLocation`. The held item's colour is
//! `heldItem.GetAlpha(itemColor)`; the claw 1827 has no case in `Item.GetAlpha`, so the default branch is ported.
//! `itemColor` is `Lighting.GetColor` at the player centre, carried as a snapshot value (`glove.item_color`). Not ported:
//! the stealth change to `itemColor` (`DrawPlayer_27_HeldItem_ApplyStealthToColor`), which only the held-item layer applies.

use super::player_body::{named_tex, BodyDraw, BodyEnv};
use super::player_colour::Rgba;
use super::player_quad::DrawData;

/// `heldItem.GetAlpha(newColor)` for the items without a case of its own (Item.cs 49181-...: the default branch).
fn item_get_alpha_default(c: [u8; 4], alpha: i32) -> Rgba {
    let num = (255 - alpha) as f32 / 255f32;
    let r = (c[0] as f32 * num) as i32;
    let g = (c[1] as f32 * num) as i32;
    let b = (c[2] as f32 * num) as i32;
    let a = (c[3] as i32 - alpha).clamp(0, 255);
    Rgba { r: r as u8, g: g as u8, b: b as u8, a: a as u8 }
}

/// `itemEffect` (PlayerDrawSet.cs 1698-1726): 0 none, 1 flip horizontally, 2 flip vertically, 3 both.
fn item_effect(b: &BodyDraw) -> u8 {
    if b.grav_dir == 1f32 {
        if b.direction == 1 { 0 } else { 1 }
    } else if b.direction == 1 {
        2
    } else {
        3
    }
}

/// `DrawPlayer_30_BladedGlove`.
pub fn draw_30_bladed_glove(b: &mut BodyDraw, env: &mut BodyEnv) {
    let k = b.held_type;
    if !(k > -1 && b.glove.held_claw && b.shadow == 0f32) {
        return;
    }
    let name = format!("Images/Item_{k}");
    let (w, h) = (env.size)(&name);
    let dir = b.direction as f32;
    let mut origin = [w as f32 * 0.5f32 - w as f32 * 0.5f32 * dir, if b.grav_dir != -1f32 { h as f32 } else { 0f32 }];
    if b.display_doll {
        origin = [if b.direction == -1 { (w - 6) as f32 } else { 6f32 }, (h - 6) as f32];
    }
    let drawn = !b.glove.frozen
        && (b.item_animation > 0 || (b.hold_hold_style != 0 && !b.glove.pulley))
        && k > 0
        && !b.dead
        && !b.glove.held_no_use_graphic
        && (!b.glove.wet || !b.glove.held_no_wet);
    if !drawn {
        return;
    }
    // (int)(ItemLocation.X - screen.X), (int)(ItemLocation.Y - screen.Y)
    let pos = [((b.item_location[0] - env.screen[0]) as i32) as f32, ((b.item_location[1] - env.screen[1]) as i32) as f32];
    let colour = item_get_alpha_default(b.glove.item_color, b.glove.held_alpha);
    let tex = named_tex(env, &name);
    let d = DrawData::new8(tex, pos, Some([0, 0, w, h]), colour, b.glove.item_rotation, origin, b.glove.held_scale, item_effect(b));
    b.push(d);
}
