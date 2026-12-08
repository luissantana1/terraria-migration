//! The echo block of `Main.DrawNPCDirect` (pristine Main.cs 23415-23808): the types that draw a ring of copies around the
//! body (`num57` copies at `num59 * num58` px), afterimages from `oldPos` (`num52`), the body at the centre, and per-type
//! extras after it. Plan 69, 7c part 5 (the DD2 group).
//!
//! Ported here: the Old One's Army ground troops 552-557, 561-563, 566-573 and 578 (no afterimages: their `num52` is 0), with
//! the 568/569 glow ring (`GlowMask[224]`) and the `Extra_89` circle, and the 566/567 `Extra_80` flame; and 426, 427, 428, 541,
//! 542-545, 546, 581, 583-585 (afterimages from the trail, the 426/427 glow masks 153/152, 541's `GlowMask[216]` ring, 546's
//! `Extra_76`); and the rest of the block: 521, 523, 558-560, 574, 575, 618 (its `Extra_59` rings and `Extra_129`), 620 and
//! 661 (the hue ring). [`sheet_draw`] draws the DD2 Dark Mage (564, 565) and ogres (576, 577), whose own branches (Main.cs
//! 24073, 24180) cut a 5-column sheet with the raw cell index in `frame.Y`.

use trs_render::{Sprite, TextureId};

use crate::npc_draw::{clerp, cmul, get_alpha, half_size, sprite, NpcDraw, Rgba};
use crate::npc_frame_count::frame_count;

/// The types [`echo_draw`] draws.
pub fn covers(npc_type: i32) -> bool {
    matches!(npc_type, 552..=557 | 561..=563 | 566..=573 | 578 | 426..=428 | 541..=546 | 581 | 583..=585 | 521 | 523 | 558..=560 | 574 | 575 | 618 | 620 | 661)
        || centre_only(npc_type)
        || sheet_type(npc_type)
}

/// The DD2 types with their own sheet branch: 564, 565 (the Dark Mage) and 576, 577 (the ogres). Their `frame.Y` is the raw
/// cell index (564/565: the frame layer's; 576/577: the simulation's, `frame_sim`).
pub fn sheet_type(npc_type: i32) -> bool {
    matches!(npc_type, 564 | 565 | 576 | 577)
}

/// The worms' branch after the echo block (Main.cs 24384-24391): 371, 454-459, 621-623 draw the body alone at the centre.
fn centre_only(npc_type: i32) -> bool {
    matches!(npc_type, 371 | 454..=459 | 621..=623)
}

/// The other textures the type's echo draw reads (asset names), for the caller to load.
pub fn textures_of(npc_type: i32) -> &'static [&'static str] {
    match npc_type {
        568 | 569 => &["Images/Glow_224", "Images/Extra_89"],
        566 | 567 => &["Images/Extra_80"],
        426 => &["Images/Glow_153"],
        427 => &["Images/Glow_152"],
        541 => &["Images/Glow_216"],
        546 => &["Images/Extra_76"],
        618 => &["Images/Extra_59", "Images/Extra_129"],
        564 | 565 => &["Images/Glow_225"],
        _ => &[],
    }
}

/// A texture the draw reads besides the body: its id and size, or `None` while it is not loaded (its sprites are left out).
pub type Named<'a> = &'a dyn Fn(&str) -> Option<(TextureId, (i32, i32))>;

const TWO_PI: f32 = std::f32::consts::PI * 2f32;
const WHITE: Rgba = [255, 255, 255, 255];
const TRANSPARENT: Rgba = [0, 0, 0, 0];

/// `float.ToRotationVector2()`: `(cos, sin)` in double, cast to float.
fn rot_vec(f: f32) -> [f32; 2] {
    [(f as f64).cos() as f32, (f as f64).sin() as f32]
}

/// `Utils.GetLerpValue(from, to, t, clamped)` (pristine Utils.cs 315).
fn lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0f32;
            }
            if t > to {
                return 1f32;
            }
        } else {
            if t < to {
                return 1f32;
            }
            if t > from {
                return 0f32;
            }
        }
    }
    (t - from) / (to - from)
}

/// `Utils.MultiplyRGBA` (pristine Utils.cs 2116).
fn multiply_rgba(a: Rgba, b: Rgba) -> Rgba {
    let m = |x: u8, y: u8| ((i32::from(x) * i32::from(y)) as f32 / 255f32) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])]
}

fn src_of(n: &NpcDraw) -> [f32; 4] {
    [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32]
}

/// `Center + offset - screenPos - (texW, texH / frames) * scale / 2 + (halfSize * scale + (0, num46 + num47 + gfxOffY))`, in
/// vanilla's operation order.
pub(crate) fn place(n: &NpcDraw, tex_size: (i32, i32), half: [f32; 2], num47: f32, offset: [f32; 2]) -> [f32; 2] {
    let frames = frame_count(n.npc_type).max(1);
    let center = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
    let mut p = [center[0] + offset[0] - n.screen[0], center[1] + offset[1] - n.screen[1]];
    let sub = [tex_size.0 as f32 * n.scale / 2f32, (tex_size.1 / frames) as f32 * n.scale / 2f32];
    p = [p[0] - sub[0], p[1] - sub[1]];
    let add = [half[0] * n.scale + 0f32, half[1] * n.scale + (n.num46 + num47 + n.gfx_offset_y)];
    [p[0] + add[0], p[1] + add[1]]
}

/// The echo block for the covered types (see the module notes); `false` (and nothing drawn) for the others. `npc_color` is
/// vanilla's `npcColor` (the light the generic draw would use); `trail` is `oldPos` (newest first: the snapshot's trail row),
/// read by the afterimages (a point the trail does not have is not drawn).
pub fn echo_draw(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), npc_color: Rgba, trail: &[[f32; 2]], named: Named, out: &mut Vec<Sprite>) -> bool {
    let t = n.npc_type;
    if !covers(t) {
        return false;
    }
    if sheet_type(t) {
        sheet_draw(n, tex, tex_size, npc_color, named, out);
        return true;
    }
    let half = half_size(t, tex_size, n.frame, n.wet);
    if centre_only(t) {
        let pos = place(n, tex_size, half, n.num47, [0f32, 0f32]);
        out.push(sprite(tex, src_of(n), pos, get_alpha(n, npc_color), n.rotation, half, n.scale, n.sprite_direction == 1));
        return true;
    }
    let mut flip = n.sprite_direction == 1;
    let mut num47 = n.num47;
    let mut color10 = WHITE;
    let mut amount = 0f32;
    let mut amount2 = 0f32;
    let mut num57 = 0i32;
    let mut num52 = 0i32;
    let mut num53 = 0i32;
    let num54 = 1i32;
    let mut num55 = 15i32;
    let scale2 = n.scale;
    let mut value4 = n.scale;
    let mut num58 = 0f32;
    let mut num59 = 0f32;
    let mut num60 = 0f32;
    let mut color11 = npc_color;
    let mut origin = half;
    let src = src_of(n);
    match t {
        558..=560 | 574 | 575 => {
            if n.ai0 == 2f32 {
                num52 = 6;
                num53 = 2;
                num55 = num52 * 3;
            }
        }
        661 => {
            num57 = 6;
            num59 = 6f32;
            num58 = ((n.global_time % 2.4f32 / 2.4f32 * TWO_PI) as f64).cos() as f32 / 2f32 + 0.5f32;
            num58 = num58.max(lerp_value(0f32, 60f32, n.ai2, true));
            amount = 0.5f32;
        }
        521 => {
            num52 = 10;
            num53 = 2;
            num55 = num52;
            value4 = 0.3f32;
        }
        523 => {
            num57 = 3;
            num59 = 10f32 * n.scale;
            amount = 0.5f32;
            amount2 = 0.8f32;
            color10 = [255, 105, 180, 128];
            num60 = n.local_ai[0];
            num58 = n.local_ai[1];
        }
        620 => {
            num47 = -9f32;
            origin = [n.frame[2] as f32 * 0.5f32 + (-4 * n.sprite_direction) as f32, n.frame[3] as f32 * 0.5f32 + 0f32];
            num57 = 4;
            num59 = 6f32;
            num58 = ((n.global_time % 2.4f32 / 2.4f32 * TWO_PI) as f64).cos() as f32 / 2f32 + 0.5f32;
            color10 = [255, 215, 0, 255];
            amount = 0.5f32;
            num52 = 6;
            num53 = 2;
            num55 = num52 * 3;
        }
        618 => {
            let (num61, num62) = (90f32, 180f32);
            if n.ai0 == 1f32 && n.ai1 < num61 {
                let num64 = num61 / 3f32;
                let num65 = n.ai1 % num64 / num64;
                num57 = 6;
                num59 = 15f32;
                num58 = num65 * 0.8f32 + 0.2f32;
            }
            if n.ai0 == 3f32 && n.ai1 < num62 {
                let num68 = n.ai1 % num62 / num62;
                num57 = 4;
                num59 = 25f32;
                num58 = num68;
                if let Some((ring, (w, h))) = named("Images/Extra_59") {
                    let full = [0f32, 0f32, w as f32, h as f32];
                    let origin2 = [w as f32 * 0.5f32, h as f32 * 0.5f32];
                    let v9 = [n.scale * 1f32, n.scale * (0.5f32 + num68 * 0.75f32)];
                    let k = lerp_value(0f32, 0.5f32, num58, false) * lerp_value(1f32, 0.5f32, num58, false) * 0.25f32;
                    // Two rings: red only at 1.8x, then white at 1.5x (both with alpha 0).
                    for (mul, red_only) in [(1.8f32, true), (1.5f32, false)] {
                        for i in 0..num57 {
                            let mut c = cmul(WHITE, k);
                            c[3] = 0;
                            if red_only {
                                c[1] = 0;
                                c[2] = 0;
                            }
                            let num69 = i as f32 / num57 as f32 * TWO_PI + n.rotation + num60;
                            let v = rot_vec(num69);
                            let pos = place(n, tex_size, half, num47, [v[0] * num59 * num58, v[1] * num59 * num58]);
                            let mut sp = sprite(ring, full, pos, c, num69, origin2, v9[0] * mul, flip);
                            sp.dst[3] = full[3] * (v9[1] * mul);
                            out.push(sp);
                        }
                    }
                }
            }
        }
        566 | 567 | 578 => num47 = -2f32,
        541 => {
            num57 = 4;
            num59 = 6f32;
            num58 = ((n.global_time % 2.4f32 / 2.4f32 * TWO_PI) as f64).cos() as f32 / 2f32 + 0.5f32;
            color10 = [255, 215, 0, 255];
            amount = 0.5f32;
        }
        426 => {
            num57 = 4;
            num59 = 4f32;
            num58 = ((n.global_time % 1.2f32 / 1.2f32 * TWO_PI) as f64).cos() as f32 / 2f32 + 0.5f32;
            color10 = [64, 224, 208, 255];
            amount = 0.5f32;
            num52 = 6;
            num53 = 2;
            num55 = num52;
        }
        427 | 546 => {
            num52 = 8;
            num53 = 2;
            num55 = num52 * 3;
        }
        542..=545 => {
            num52 = 6;
            num53 = 3;
            num55 = num52 * 2;
        }
        581 => {
            num52 = 6;
            num53 = 2;
            num55 = num52 * 3;
        }
        428 | 583..=585 => {}
        _ => {
            if (561..=563).contains(&t) {
                num47 = -8f32;
            }
            if (555..=557).contains(&t) {
                num47 = -5f32;
            }
            if t == 572 || t == 573 {
                num47 = -4f32;
            }
            if t == 570 || t == 571 {
                flip = !flip;
                num47 = -2f32;
            }
            if t == 568 || t == 569 {
                flip = !flip;
                num47 = -3f32;
                num57 = 4;
                num59 = 4f32;
                num58 = ((n.global_time % 1.5f32 / 1.5f32 * TWO_PI) as f64).cos() as f32 / 6f32 + 0.75f32;
                color10 = [255, 105, 180, 127];
                amount = 0.5f32;
            }
            if n.local_ai[3] < 60f32 {
                let num72 = n.local_ai[3] / 60f32;
                num57 = 3;
                num58 = 1f32 - num72 * num72;
                num59 = 8f32;
                color10 = [127, 0, 255, 0];
                amount2 = 1f32;
                color11 = clerp(TRANSPARENT, color11, num72 * num72);
            }
        }
    }
    // The afterimages (`oldPos[k]`, k = num54, num54 + num53, .. below num52).
    let mut k = num54;
    while k < num52 {
        if let Some(old) = trail.get(k as usize) {
            let mut c = clerp(color11, color10, amount);
            c = get_alpha(n, c);
            c = cmul(c, (num52 - k) as f32 / num55 as f32);
            let scale3 = scale2 + (value4 - scale2) * (1f32 - (num52 - k) as f32 / num55 as f32);
            let mut p = [old[0] + n.width as f32 / 2f32 - n.screen[0], old[1] + n.height as f32 / 2f32 - n.screen[1]];
            let frames = frame_count(t).max(1);
            p = [p[0] - tex_size.0 as f32 * n.scale / 2f32, p[1] - (tex_size.1 / frames) as f32 * n.scale / 2f32];
            p = [p[0] + (half[0] * n.scale + 0f32), p[1] + (half[1] * n.scale + (n.num46 + num47 + n.gfx_offset_y))];
            out.push(sprite(tex, src_of(n), p, c, n.rotation, half, scale3, flip));
        }
        k += num53;
    }
    // The ring of copies.
    for i in 0..num57 {
        let mut c = clerp(npc_color, color10, amount);
        c = get_alpha(n, c);
        c = clerp(c, color10, amount2);
        c = cmul(c, 1f32 - num58);
        let v = rot_vec(i as f32 / num57 as f32 * TWO_PI + n.rotation + num60);
        let off = [v[0] * num59 * num58, v[1] * num59 * num58];
        out.push(sprite(tex, src, place(n, tex_size, half, num47, off), c, n.rotation, origin, n.scale, flip));
    }
    let body = place(n, tex_size, half, num47, [0f32, 0f32]);
    out.push(sprite(tex, src, body, get_alpha(n, color11), n.rotation, origin, n.scale, flip));
    if t == 427 || t == 426 {
        // `Bottom - screenPos + (-texW * scale / 2 + halfSize.X * scale, -texH * scale / frames + 4 + halfSize.Y * scale + num47 + gfxOffY)`.
        let name = if t == 427 { "Images/Glow_152" } else { "Images/Glow_153" };
        if let Some((glow, _)) = named(name) {
            let frames = frame_count(t).max(1);
            let bottom = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32];
            let off = [
                -(tex_size.0 as f32) * n.scale / 2f32 + half[0] * n.scale,
                -(tex_size.1 as f32) * n.scale / frames as f32 + 4f32 + half[1] * n.scale + num47 + n.gfx_offset_y,
            ];
            let pos = [bottom[0] - n.screen[0] + off[0], bottom[1] - n.screen[1] + off[1]];
            let c = |v: i32| v.clamp(0, 255) as u8;
            let col = if t == 427 {
                [c(255 - n.alpha), c(255 - n.alpha), c(255 - n.alpha), 0]
            } else {
                [c(128 - n.alpha / 2), c(128 - n.alpha / 2), c(128 - n.alpha / 2), 0]
            };
            out.push(sprite(glow, src, pos, col, n.rotation, half, n.scale, flip));
        }
    }
    if t == 541 {
        let a = 127 - n.alpha;
        let c = |v: i32| v.clamp(0, 255) as u8;
        let color12 = multiply_rgba([c(a), c(a), c(a), 0], [255, 215, 0, 255]);
        if let Some((glow, _)) = named("Images/Glow_216") {
            for i in 0..num57 {
                let col = cmul(get_alpha(n, color12), 1f32 - num58);
                let v = rot_vec(i as f32 / num57 as f32 * TWO_PI + n.rotation + num60);
                let r = 4f32 * num58 + 2f32;
                out.push(sprite(glow, src, place(n, tex_size, half, num47, [v[0] * r, v[1] * r]), col, n.rotation, half, n.scale, flip));
            }
            out.push(sprite(glow, src, body, color12, n.rotation, half, n.scale, flip));
        }
    }
    if t == 661 {
        num60 = 0f32 + (3f32 - 0f32) * lerp_value(0f32, 60f32, n.ai2, true);
        let a = 127 - n.alpha;
        let c = |v: i32| v.clamp(0, 255) as u8;
        for i in 0..num57 {
            let hue = (n.global_time + i as f32 / num57 as f32) % 1f32;
            let mut col = multiply_rgba([c(a), c(a), c(a), 0], crate::npc_draw::hsl_to_rgb(hue, 1f32, 0.5f32));
            col = get_alpha(n, col);
            col = cmul(col, 1f32 - num58 * 0.5f32);
            col[3] = 0;
            let num77 = 2f32 + n.ai2;
            let v = rot_vec(i as f32 / num57 as f32 * TWO_PI + n.rotation + num60);
            let r = num77 * num58 + 2f32;
            out.push(sprite(tex, src, place(n, tex_size, half, num47, [v[0] * r, v[1] * r]), col, n.rotation, half, n.scale, flip));
        }
        out.push(sprite(tex, src, body, cmul([255, 255, 255, 0], 0.1f32), n.rotation, half, n.scale, flip));
    }
    if (t == 568 || t == 569) && n.local_ai[3] >= 60f32 {
        let a = 127 - n.alpha;
        let c = |v: i32| v.clamp(0, 255) as u8;
        let color13 = multiply_rgba([c(a), c(a), c(a), 0], color10);
        if let Some((glow, _)) = named("Images/Glow_224") {
            for i in 0..num57 {
                let mut col = get_alpha(n, color13);
                col = cmul(col, 1f32 - num58);
                let v = rot_vec(i as f32 / num57 as f32 * TWO_PI + n.rotation + num60);
                let r = 4f32 * num58 + 2f32;
                let off = [v[0] * r, v[1] * r];
                out.push(sprite(glow, src, place(n, tex_size, half, num47, off), col, n.rotation, half, n.scale, flip));
            }
            out.push(sprite(glow, src, body, color13, n.rotation, half, n.scale, flip));
        }
        let num79 = n.local_ai[0];
        if num79 > 0f32 {
            let alpha = (((num79 * TWO_PI / 60f32) as f64).cos() * 0.5 + 0.5) * 32.0 + 0.0;
            let mut color14 = cmul([180, 90, 255, alpha as u8], 0.75f32);
            let mut num80 = 1f32;
            if num79 < 60f32 {
                let lerp = (num79 - 0f32) / (60f32 - 0f32);
                color14 = cmul(color14, lerp);
                num80 = 1f32 + (0.5f32 - 1f32) * (1f32 - lerp * lerp);
            }
            if let Some((ring, (w, h))) = named("Images/Extra_89") {
                let origin3 = [w as f32 / 2f32, h as f32 / 2f32];
                let num81 = num79 * 0.004_188_790_5f32;
                let num82 = std::f32::consts::PI / 2f32;
                let center = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
                let mut k = 0f32;
                while k < 16f32 {
                    let num84 = num81 + TWO_PI * (k / 16f32);
                    let v = rot_vec(num84);
                    let pos = [
                        center[0] - n.screen[0] + v[0] * 400f32 * num80,
                        center[1] - n.screen[1] + v[1] * 400f32 * num80,
                    ];
                    let full = [0f32, 0f32, w as f32, h as f32];
                    out.push(sprite(ring, full, pos, color14, num84 + std::f32::consts::PI / 2f32 + num82, origin3, num80, false));
                    k += 1f32;
                }
            }
        }
    }
    if t == 546 {
        if let Some((glow, _)) = named("Images/Extra_76") {
            let rot = (n.velocity[0] * 0.1f32).clamp(-std::f32::consts::PI / 8f32, std::f32::consts::PI / 8f32);
            out.push(sprite(glow, src, body, [255, 255, 255, 200], rot, half, n.scale, flip));
        }
    }
    if (t == 566 || t == 567) && n.local_ai[3] >= 115f32 {
        if let Some((flame, (w, h))) = named("Images/Extra_80") {
            let frame_y = (n.global_time % 0.5f32 / 0.5f32 * 4f32) as i32;
            let fh = h / 4;
            let rect = [0f32, (frame_y * fh) as f32, w as f32, fh as f32];
            let mut v11 = [(n.sprite_direction * 8) as f32 * n.scale, -26f32 * n.scale];
            let num85 = if n.frame[3] > 0 { n.frame[1] / n.frame[3] } else { 0 };
            let num86 = match num85 {
                0 | 3 | 5 | 7 => 6,
                1 | 6 => 4,
                2 | 8 => 2,
                4 => 8,
                _ => 0,
            };
            v11[1] += num86 as f32;
            let pos = [body[0] + v11[0] * n.scale, body[1] + v11[1] * n.scale];
            let rot = (n.velocity[0] * 0.1f32).clamp(-std::f32::consts::PI / 8f32, std::f32::consts::PI / 8f32);
            let origin = [w as f32 / 2f32, fh as f32 / 2f32];
            out.push(sprite(flame, rect, pos, [255, 255, 255, 130], rot, origin, n.scale * 0.7f32, !flip));
        }
    }
    if t == 618 {
        if let Some((glow, _)) = named("Images/Extra_129") {
            out.push(sprite(glow, src, body, get_alpha(n, color11), n.rotation, half, n.scale, flip));
        }
    }
    true
}

/// The sheet branches of 576, 577 (the ogres, Main.cs 24073) and 564, 565 (the Dark Mage, Main.cs 24180): a 5 x 10 (5 x 9)
/// sheet cut at column `frame.Y / 10` (`/ 9`), row `frame.Y % 10` (`% 9`), drawn from `Bottom` with its origin at the
/// feet (`num106` 94, `num113` 52 from the facing edge), flipped against `spriteDirection`. The spawn fade (`localAI[3] <
/// 60`) adds three copies; the Dark Mage adds its breathing ring and the `GlowMask[225]` layer with its ring.
pub fn sheet_draw(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), npc_color: Rgba, named: Named, out: &mut Vec<Sprite>) {
    let t = n.npc_type;
    let mage = t == 564 || t == 565;
    let (cols, rows) = if mage { (5, 9) } else { (5, 10) };
    let fy = n.frame[1];
    let (cw, ch) = (tex_size.0 / cols, tex_size.1 / rows);
    let rect = [(cw * (fy / rows)) as f32, (ch * (fy % rows)) as f32, cw as f32, ch as f32];
    let bottom = [n.position[0] + n.width as f32 / 2f32 - n.screen[0], n.position[1] + n.height as f32 - n.screen[1]];
    let mut origin = [rect[2] * 0.5f32, rect[3] * 1f32];
    origin[1] -= if mage { 10f32 } else { 4f32 };
    let edge = if mage { 52f32 } else { 94f32 };
    origin[0] = if n.sprite_direction == 1 { edge } else { rect[2] - edge };
    let flip = n.sprite_direction != 1;
    let half = half_size(t, tex_size, n.frame, n.wet);
    let frames = frame_count(t).max(1);
    // `vector - (texW, texH / frames) * scale / 2 + (halfSize * scale + (0, num46 + num47 + gfxOffY)) + ring offset`.
    let at = |off: [f32; 2]| {
        let mut p = [bottom[0] - tex_size.0 as f32 * n.scale / 2f32, bottom[1] - (tex_size.1 / frames) as f32 * n.scale / 2f32];
        p = [p[0] + (half[0] * n.scale + 0f32), p[1] + (half[1] * n.scale + (n.num46 + n.num47 + n.gfx_offset_y))];
        [p[0] + off[0], p[1] + off[1]]
    };
    let mut value22 = WHITE;
    let mut amount4 = 0f32;
    let mut num107 = 0;
    let mut num108 = 0f32;
    let mut num116 = 0f32;
    let mut color21 = npc_color;
    if n.local_ai[3] < 60f32 {
        let num109 = n.local_ai[3] / 60f32;
        num107 = 3;
        num108 = 1f32 - num109 * num109;
        num116 = 8f32;
        value22 = [127, 0, 255, 0];
        amount4 = 1f32;
        color21 = clerp(TRANSPARENT, color21, num109 * num109);
    }
    for i in 0..num107 {
        let mut c = clerp(npc_color, value22, 0f32);
        c = get_alpha(n, c);
        c = clerp(c, value22, amount4);
        c = cmul(c, 1f32 - num108);
        // The ogres' copies sit on the body; the Dark Mage's spread on a circle of `num116 * num115`.
        let off = if mage {
            let v = rot_vec(i as f32 / num107 as f32 * TWO_PI);
            [v[0] * num116 * num108, v[1] * num116 * num108]
        } else {
            [0f32, 0f32]
        };
        out.push(sprite(tex, rect, at(off), c, n.rotation, origin, n.scale, flip));
    }
    if !mage {
        out.push(sprite(tex, rect, bottom, get_alpha(n, color21), n.rotation, origin, n.scale, flip));
        return;
    }
    let alpha3 = get_alpha(n, color21);
    let ring = |out: &mut Vec<Sprite>, sheet: TextureId, base: Rgba, num115: f32| {
        for i in 0..4 {
            let c = cmul(base, 1f32 - num115);
            let v = rot_vec(i as f32 / 4f32 * TWO_PI);
            out.push(sprite(sheet, rect, at([v[0] * 4f32 * num115, v[1] * 4f32 * num115]), c, n.rotation, origin, n.scale, flip));
        }
    };
    let gt = n.global_time;
    ring(out, tex, alpha3, 0.625f32 + ((gt * TWO_PI * 0.75f32 + std::f32::consts::PI) as f64).sin() as f32 * 0.125f32);
    out.push(sprite(tex, rect, bottom, alpha3, n.rotation, origin, n.scale, flip));
    let opacity = 1f32 - n.alpha as f32 / 255f32;
    if opacity > 0f32 {
        if let Some((glow, _)) = named("Images/Glow_225") {
            let white3 = cmul([255, 255, 255, 127], opacity);
            out.push(sprite(glow, rect, bottom, white3, n.rotation, origin, n.scale, flip));
            ring(out, glow, cmul(white3, 0.35f32), 0.5f32 + ((gt * TWO_PI * 0.75f32) as f64).sin() as f32 * 0.5f32);
        }
    }
}
