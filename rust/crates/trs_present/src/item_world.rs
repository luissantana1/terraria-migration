//! `Main.DrawItem` (Main.cs 39444-39640) with `DrawItem_GetBasics` (39360-39431): an item that lies in the world (plan 80, V-1).

use crate::npc_draw::{is_food, item_animation, item_draw_frame, remap, sprite, wrapped_lerp, Rgba};
use crate::player_colour::Rgba as Colour;
use crate::player_held::{item_get_alpha, item_get_color, item_get_light, BOSS_BAG};
use crate::proj_draw_cases_a::rotated_by;
use crate::proj_draw_cases_c::phase_colour;
use terraria_rs::item::id_sets::{DRAW_UNSAFE_INDICATOR, TRAP_SIGNED};
use trs_render::{Sprite, TextureId};

/// The item, and what of the frame its draw reads. Positions are in the world, sizes in pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct ItemDraw {
    pub item_type: i32,
    pub position: [f32; 2],
    pub velocity_x: f32,
    pub width: i32,
    pub height: i32,
    pub alpha: i32,
    pub scale: f32,
    pub color: Rgba,
    pub glow_mask: i32,
    pub shimmered: bool,
    pub shimmer_time: f32,
    pub on_conveyor: bool,
    pub since_spawned: i32,
    pub light: Rgba,
    pub screen: [f32; 2],
    pub global_time: f32,
    /// How often this slot's animation has stepped (`Main.itemFrameCounter[slot]` before it wraps), and the ticks of the shared ones.
    pub slot_steps: u32,
    pub ticks: u64,
    pub ess: f32,
    pub disco: [i32; 3],
    pub g_fade: u8,
    pub mouse_text: u8,
    pub misc_counter: i32,
}

/// The sheets an item needs: its own first, then its glow and its marks.
pub fn textures_of(t: i32, glow_mask: i32) -> Vec<String> {
    let mut v = vec![if (71..=74).contains(&t) { format!("Images/Coin_{}", t - 71) } else { format!("Images/Item_{t}") }];
    if glow_mask >= 0 {
        v.push(format!("Images/Glow_{glow_mask}"));
    }
    if TRAP_SIGNED.get(t) != 0 {
        v.push("Images/Wires".into());
    }
    if DRAW_UNSAFE_INDICATOR.get(t) != 0 {
        v.push("Images/Extra_258".into());
    }
    v
}

/// `DrawAnimationVertical.GetFrame(texture, counter)` for an item whose slot counts by itself.
fn cell(size: (i32, i32), ticks: i32, count: i32, ping_pong: bool, counter: i32) -> [f32; 4] {
    let n = if ping_pong { count * 2 - 1 } else { count };
    let mut f = counter / ticks % n;
    if ping_pong && f >= count {
        f = count * 2 - 2 - f;
    }
    let h = size.1 / count;
    [0.0, (h * f) as f32, size.0 as f32, (h - 2) as f32]
}

/// `frame` and `glowmaskFrame`.
fn frames(d: &ItemDraw, size: (i32, i32), glow: Option<(i32, i32)>) -> ([f32; 4], [f32; 4]) {
    let steps = d.slot_steps as i32;
    let whole = [0.0, 0.0, size.0 as f32, size.1 as f32];
    let f = match d.item_type {
        71..=74 => cell(size, 6, 8, false, steps % 48),
        3858 => return (whole, glow.map_or(whole, |g| cell(g, 5, 3, false, steps % 15))),
        75 => cell(size, 5, 8, true, steps % 75),
        // `AnimatesAsSoul` and `NebulaPickup`.
        t @ (520 | 521 | 547..=549 | 575 | 3580 | 3581 | 3453..=3455) => {
            let (ticks, count, ..) = item_animation(t).unwrap_or((6, 4, false, false));
            cell(size, ticks, count, false, steps % (ticks * count))
        }
        t => item_draw_frame(t, size, d.ticks),
    };
    (f, f)
}

fn colour(c: Rgba) -> Colour {
    Colour { r: c[0], g: c[1], b: c[2], a: c[3] }
}
fn rgba(c: Colour) -> Rgba {
    [c.r, c.g, c.b, c.a]
}

/// The two rings of copies that turn around a star or a boss bag.
fn halo(d: &ItemDraw, period: f32, rings: [(f32, f32, Rgba); 2], mut put: impl FnMut([f32; 2], Rgba)) {
    let turn = d.since_spawned as f32 / 240.0 + d.global_time * 0.04;
    let mut pulse = d.global_time % period / (period / 2.0);
    if pulse >= 1.0 {
        pulse = 2.0 - pulse;
    }
    pulse = pulse * 0.5 + 0.5;
    for (step, far, color) in rings {
        let mut k = 0f32;
        while k < 1.0 {
            let o = rotated_by([0.0, far], f64::from((k + turn) * (std::f32::consts::PI * 2.0)));
            put([o[0] * pulse, o[1] * pulse], color);
            k += step;
        }
    }
}

/// `ItemSlot.GetTrustyPalGlowColor` (ItemSlot.cs 2965).
fn trusty_pal(global_time: f32) -> Rgba {
    let num = wrapped_lerp(0.0, 1.0, global_time / 3.0 % 1.0);
    let num2 = remap(num, 0.2, 1.0, 0.0, 1.0);
    let c = crate::npc_draw::hsl_to_rgb((0.04 + 0.07 * num) % 1.0, 1.0, 0.5);
    [c[0], c[1], c[2], 127].map(|v| ((v as f32 * 0.5) as u8 as f32 * num2) as u8)
}

/// The colours the glow sheet is drawn in, one after the other.
fn glows(d: &ItemDraw, mut put: impl FnMut(Rgba)) {
    let (t, misc) = (d.item_type, d.misc_counter as f32 / 300.0);
    match t {
        5670 | 5671 => {
            put(phase_colour(false, misc));
            put(phase_colour(true, misc));
        }
        5146 => put([d.disco[0] as u8, d.disco[1] as u8, d.disco[2] as u8, 255]),
        5669 => {
            let amount = wrapped_lerp(0.5, 1.0, (d.misc_counter % 100) as f32 / 100.0);
            let c = crate::npc_draw::clerp([255; 4], [180, 85, 30, 255], amount);
            put([c[0], c[1], c[2], d.alpha as u8]);
        }
        3858 => put([191, 191, 191, 47]),
        6148..=6151 | 6174 => put(trusty_pal(d.global_time)),
        _ => put([255; 4]),
    }
}

/// Draws the item. `false`: its sheet is not loaded.
pub fn item_draw(d: &ItemDraw, sheet: &dyn Fn(&str) -> Option<(TextureId, (i32, i32))>, out: &mut Vec<Sprite>) -> bool {
    let t = d.item_type;
    let names = textures_of(t, d.glow_mask);
    let Some((tex, size)) = sheet(&names[0]) else { return false };
    let glow = if d.glow_mask >= 0 { sheet(&names[1]) } else { None };
    let (frame, glow_frame) = frames(d, size, glow.map(|g| g.1));
    let origin = [frame[2] / 2.0, frame[3] / 2.0];
    let at = [
        d.position[0] - d.screen[0] + origin[0] + ((d.width / 2) as f32 - origin[0]),
        d.position[1] - d.screen[1] + origin[1] + (d.height as f32 - frame[3]),
    ];
    let rot = if d.on_conveyor || d.shimmered { 0.0 } else { d.velocity_x * 0.2 };
    let mut scale = 1f32;
    let light = colour(d.light);
    let left = 1.0 - d.shimmer_time;
    let mut current = item_get_alpha(t, light, d.alpha, d.g_fade, d.disco);
    if d.shimmered {
        current = colour([(255.0 * left) as u8; 4]);
    } else if d.shimmer_time > 0.0 {
        current = colour(rgba(current).map(|v| (v as f32 * left) as u8));
    }
    current = item_get_light(current, &mut scale, t, 1.0, d.ess, d.disco);
    let mut put = |o: [f32; 2], c: Rgba, scale: f32| out.push(sprite(tex, frame, [at[0] + o[0], at[1] + o[1]], c, rot, origin, scale, false));
    if BOSS_BAG.contains(&t) {
        halo(d, 4.0, [(0.25, 8.0, [90, 70, 255, 50]), (0.34, 4.0, [140, 120, 255, 77])], |o, c| put(o, c, scale));
    } else if t == 75 {
        halo(d, 5.0, [(0.25, 8.0, [50, 50, 255, 50]), (0.34, 4.0, [120, 120, 255, 127])], |o, c| put(o, c, scale));
    } else if t == 4143 {
        halo(d, 5.0, [(0.34, 8.0, [30, 30, 155, 60]), (0.34, 4.0, [60, 60, 127, 57])], |o, c| put(o, c, scale));
        put([0.0; 2], [255, 255, 255, 128], scale);
    }
    if (1522..=1527).contains(&t) || t == 3643 {
        let left = if d.shimmer_time > 0.0 { left } else { 1.0 };
        let c = (250.0 * left) as u8;
        current = colour([c, c, c, ((d.mouse_text / 2) as f32 * left) as u8]);
        scale = d.mouse_text as f32 / 1000.0 + 0.8;
    }
    put([0.0; 2], rgba(current), scale);
    if d.shimmered {
        put([0.0; 2], [current.r, current.g, current.b, 0], scale);
    }
    if d.color != [0; 4] {
        put([0.0; 2], rgba(item_get_color(colour(d.color), light)), scale);
    }
    if let (Some((glow, _)), false) = (glow, matches!(t, 46 | 3779 | 5462)) {
        let origin = [glow_frame[2] / 2.0, glow_frame[3] / 2.0];
        glows(d, |c| out.push(sprite(glow, glow_frame, at, c, rot, origin, scale, false)));
    }
    let quarter = f64::from(rot - std::f32::consts::PI / 2.0);
    if TRAP_SIGNED.get(t) != 0 {
        if let Some((wire, _)) = sheet("Images/Wires") {
            let o = rotated_by([frame[2], frame[3]], quarter);
            out.push(sprite(wire, [4.0, 58.0, 8.0, 8.0], [at[0] + o[0] * 0.45 * d.scale, at[1] + o[1] * 0.45 * d.scale], rgba(current), 0.0, [4.0; 2], 1.0, false));
        }
    }
    if DRAW_UNSAFE_INDICATOR.get(t) != 0 {
        if let Some((mark, (w, h))) = sheet("Images/Extra_258") {
            let o = rotated_by([frame[2] * 0.45 - 4.0, frame[3] * 0.45 - 4.0], quarter);
            let (w, h) = (w as f32, h as f32);
            out.push(sprite(mark, [0.0, 0.0, w, h], [at[0] + o[0] * d.scale, at[1] + o[1] * d.scale], rgba(current), rot, [w / 2.0, h / 2.0], 1.0, false));
        }
    }
    true
}

/// `ItemSlot.DrawItemIcon(item, 40, ...)` (ItemSlot.cs 2854) at `centre` on the screen; `d`'s place, size and speed are not read. `false`: its sheet is not loaded.
pub fn item_icon(d: &ItemDraw, centre: [f32; 2], limit: f32, flip: bool, sheet: &dyn Fn(&str) -> Option<(TextureId, (i32, i32))>, out: &mut Vec<Sprite>) -> bool {
    let t = d.item_type;
    let names = textures_of(t, d.glow_mask);
    let Some((tex, size)) = sheet(&names[0]) else { return false };
    let glow = if d.glow_mask >= 0 { sheet(&names[1]) } else { None };
    let frame = item_draw_frame(t, size, d.ticks);
    let [_, _, w, h] = frame;
    let light = colour(d.light);
    let mut scale = 1f32;
    let lit = item_get_light(light, &mut scale, t, 1.0, d.ess, d.disco);
    let mut fit = if w > limit || h > limit { limit / if w <= h { h } else { w } } else { 1.0 };
    if t == 5669 && limit == 20.0 {
        fit = 0.5;
    }
    let scale = d.scale * fit * scale;
    let middle = [w / 2.0, h / 2.0];
    out.push(sprite(tex, frame, centre, rgba(item_get_alpha(t, lit, d.alpha, d.g_fade, d.disco)), 0.0, middle, scale, flip));
    if d.color != [0; 4] {
        out.push(sprite(tex, frame, centre, rgba(item_get_color(colour(d.color), light)), 0.0, middle, scale, flip));
    }
    if let (Some((glow, size)), false) = (glow, matches!(t, 46 | 3779 | 5462)) {
        let f = if t == 3858 { cell(size, 5, 3, false, d.misc_counter % 15) } else { frame };
        glows(d, |c| out.push(sprite(glow, f, centre, c, 0.0, [f[2] / 2.0, f[3] / 2.0], scale, flip)));
    }
    if TRAP_SIGNED.get(t) != 0 {
        if let Some((wire, _)) = sheet("Images/Wires") {
            out.push(sprite(wire, [4.0, 58.0, 8.0, 8.0], [centre[0] + w * 0.45 * scale, centre[1] - h * 0.45 * scale], d.light, 0.0, [4.0; 2], scale, false));
        }
    }
    if DRAW_UNSAFE_INDICATOR.get(t) != 0 {
        if let Some((mark, (mw, mh))) = sheet("Images/Extra_258") {
            let (mw, mh) = (mw as f32, mh as f32);
            out.push(sprite(mark, [0.0, 0.0, mw, mh], [centre[0] + (w * 0.45 - 4.0) * scale, centre[1] - (h * 0.45 - 4.0) * scale], d.light, 0.0, [mw / 2.0, mh / 2.0], scale, false));
        }
    }
    true
}

/// The food on a plate (TileDrawing.cs 8118-8144): it stands on `foot`; a dish shows the last of its three pictures.
pub fn item_on_plate(d: &ItemDraw, foot: [f32; 2], flip: bool, sheet: &dyn Fn(&str) -> Option<(TextureId, (i32, i32))>, out: &mut Vec<Sprite>) -> bool {
    let t = d.item_type;
    let Some((tex, (w, h))) = sheet(&textures_of(t, -1)[0]) else { return false };
    let frame = if is_food(t) { [0, h / 3 * 2, w, h / 3] } else { [0, 0, w, h] };
    let light = colour(d.light);
    let mut scale = 1f32;
    let lit = item_get_light(light, &mut scale, t, 1.0, d.ess, d.disco);
    let origin = [(frame[2] / 2) as f32, frame[3] as f32];
    let frame = frame.map(|v| v as f32);
    out.push(sprite(tex, frame, foot, rgba(lit), 0.0, origin, scale, flip));
    if d.color != [0; 4] {
        out.push(sprite(tex, frame, foot, rgba(item_get_color(colour(d.color), light)), 0.0, origin, scale, flip));
    }
    true
}

/// The glint of a coin, a heart or a star (39480-39517): the dust's kind, alpha, white or not, and scale, when the dice say so.
/// `roll` is `Main.rand.Next(500)`.
pub fn glint(t: i32, light_r: u8, velocity: [f32; 2], roll: impl FnOnce() -> i32) -> Option<(i32, i32, bool, f32)> {
    let coin = (71..=74).contains(&t);
    if !(coin || t == 58 || t == 109) || light_r <= 60 {
        return None;
    }
    if roll() as f32 - (velocity[0].abs() + velocity[1].abs()) * 10.0 >= (light_r / 50) as f32 {
        return None;
    }
    Some(if coin { (244 + t - 71, 0, false, 1.0) } else { (43, 254, true, 0.5) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(name: &str) -> Option<(TextureId, (i32, i32))> {
        Some((TextureId(1), if name.starts_with("Images/Coin") { (16, 160) } else { (24, 28) }))
    }

    /// By hand: a 24 x 28 sheet in a 20 x 18 body stands on the body's lower edge, in the middle: x 100 + 10, y 200 + 18 - 14.
    #[test]
    fn an_item_stands_on_its_lower_edge() {
        let d = ItemDraw { item_type: 8, position: [100.0, 200.0], width: 20, height: 18, velocity_x: 1.0, scale: 1.0, light: [255; 4], glow_mask: -1, ..ItemDraw::default() };
        let mut out = Vec::new();
        assert!(item_draw(&d, &sheet, &mut out));
        assert_eq!((out.len(), out[0].dst, out[0].rot), (1, [110.0, 204.0, 24.0, 28.0], 0.2));
    }

    #[test]
    fn a_coin_turns_in_eight_cells_of_six_ticks() {
        let d = ItemDraw { item_type: 73, slot_steps: 13, light: [255; 4], glow_mask: -1, ..ItemDraw::default() };
        let mut out = Vec::new();
        item_draw(&d, &sheet, &mut out);
        assert_eq!(out[0].src, [0.0, 40.0, 16.0, 18.0]);
    }

    #[test]
    fn a_boss_bag_has_its_seven_copies_and_a_coin_glints_in_the_light_only() {
        let d = ItemDraw { item_type: 3318, light: [255; 4], glow_mask: -1, ..ItemDraw::default() };
        let mut out = Vec::new();
        item_draw(&d, &sheet, &mut out);
        assert_eq!(out.len(), 8);
        assert_eq!(glint(71, 60, [0.0; 2], || 0), None);
        assert_eq!(glint(71, 200, [0.0; 2], || 3), Some((244, 0, false, 1.0)));
        assert_eq!(glint(71, 200, [0.0; 2], || 4), None);
    }
}
