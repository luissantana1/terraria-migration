//! The generic NPC draw (plan 69, 7c part 3 step 2): the part of vanilla's `Main.DrawNPCDirect` that every common NPC
//! takes (pristine `Main.cs`, the `default:` of the type switch at 25859-25901 and the `else` of the `aiStyle`/type chain
//! that leads to it, 25413-25763). Written as sprites in vanilla's call order, into the draw list of the frame.
//!
//! Inputs are the NPC's drawn state, read from the snapshot (v3) or from the probe's dump: the position, size, scale,
//! rotation, direction, frame rectangle, `gfxOffY`, alpha, `color`, and the lighting at the NPC's centre (`light`,
//! `Lighting.GetColor`, an input so the check can feed the same stub on both sides). The texture and its size are the
//! renderer's (`tex`, `tex_size`); `npcFrameCount` comes from [`crate::npc_frame_count`].
//!
//! Scope (what this function does NOT do; each is a later batch, see plan 69 "7c part 3 status"):
//! * the per-type offsets `num45`, `num46`, `num47` (vanilla's `NPCAddHeight` and the `num46` switch at 23237-23370) are
//!   inputs, 0 for the types this step covers;
//! * the type-specific draws before and after the generic one (glow masks, chains, `aiStyle` 7 and 13, the bestiary and
//!   portrait dummies, the shader sparkle of the `aiStyle` 7 default case) and the `confused` draw: not in this step;
//! * the buff tint (`GetNPCColorTintedByBuffs`), the `aiAction`/`ai`-dependent `GetAlpha` exceptions of the listed types,
//!   and the shimmer state (`shimmer` input, 0 when not shimmering): inputs.
//! * Deerclops (668) and Faeling (677) have their own draw functions and do not come here.

use trs_render::{Blend, Sprite, TextureId};

use crate::dust::Color;
use crate::dust_draw;
use crate::npc_frame_count::frame_count;

/// A colour as vanilla's `Microsoft.Xna.Framework.Color` (unpremultiplied bytes).
pub type Rgba = [u8; 4];

/// What the generic draw reads from the NPC and the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcDraw {
    /// `IsABestiaryIconDummy`: on a page of the interface, without the world's light.
    pub dummy: bool,
    pub npc_type: i32,
    /// `position` (top left of the hitbox) in world pixels.
    pub position: [f32; 2],
    /// `width` and `height` of the hitbox (integers in vanilla).
    pub width: i32,
    pub height: i32,
    /// `scale` and `rotation`.
    pub scale: f32,
    pub rotation: f32,
    /// `spriteDirection == 1` flips the texture horizontally (vanilla's `spriteEffects`).
    pub sprite_direction: i32,
    /// `gfxOffY`.
    pub gfx_offset_y: f32,
    /// `alpha` (0 opaque, 255 invisible).
    pub alpha: i32,
    /// `color` (the NPC's own tint; `default` is all zero and skips the second draw).
    pub color: Rgba,
    /// `frame`: the source rectangle (x, y, width, height), already set by `SetFrameSize`/`FindFrame`.
    pub frame: [i32; 4],
    /// `Lighting.GetColor` at the NPC's centre (the lighting's input for this draw).
    pub light: Rgba,
    /// `shimmerTransparency` (0 when the NPC is not shimmering; `CurrentlyShimmerTransparent` is the caller's test).
    pub shimmer: f32,
    /// `num45`, `num46`, `num47`: the per-type offsets (0 for the covered types).
    pub num45: f32,
    pub num46: f32,
    pub num47: f32,
    /// The screen position (`screenPos`).
    pub screen: [f32; 2],
    /// `ai[0]` and `ai[1]`: GetAlpha's 370 and 147/184 exceptions read them.
    pub ai0: f32,
    pub ai1: f32,
    /// `ai[3]`: read by GetAlpha of type 694 only (0 for every other type).
    pub ai3: f32,
    /// `Main.timeForVisualEffects` (plan 69, 7c part 4): read by GetAlpha of type 683 (the town glow's yellow pulse).
    pub visual_time: f64,
    /// `wet`: 626/627's `halfSize` reads it (plan 69, 7c part 5, the wet group).
    pub wet: bool,
    /// `ai[2]`, `localAI[0..3]`, `velocity` and `Main.GlobalTimeWrappedHourly`: the echo draws read them (plan 69, 7c part 5,
    /// [`crate::npc_draw_echo`]).
    pub ai2: f32,
    pub local_ai: [f32; 4],
    pub velocity: [f32; 2],
    pub global_time: f32,
}

/// `Main.DrawNPCDirect`'s generic draw: the texture, the frame's source rectangle and vanilla's call order (the alpha
/// draw, then the tint draw when `color` is set).
pub fn generic_draw(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), out: &mut Vec<Sprite>) {
    let (tex_w, tex_h) = tex_size;
    // halfSize: Width() / 2 and Height() / npcFrameCount / 2, in integer arithmetic, then float, with the type changes.
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let flip = n.sprite_direction == 1;
    // vanilla's `position27`, in the same operation order as the C# expression (float, left to right).
    let [x, y] = body_place(n, tex_size, half);
    // `frame6`: 182 and 289 draw two pixels less of the frame (Main.cs 25614-25617).
    let src = [
        n.frame[0] as f32,
        n.frame[1] as f32,
        n.frame[2] as f32,
        (n.frame[3] - if matches!(n.npc_type, 182 | 289) { 2 } else { 0 }) as f32,
    ];
    // NPC.cs-side DrawNPCDirect (Main.cs 23123-23131): the hell armored bones (277-280) take at least red 255 and green 175
    // from the light before the alpha and the tint.
    let mut light = n.light;
    if (277..=280).contains(&n.npc_type) {
        light[0] = light[0].max(255);
        light[1] = light[1].max(175);
    }
    // Main.cs 23368-23371: `(aiStyle == 10 && type != 694) || type == 72` draws with white. aiStyle 10 is the SetDefaults
    // style of 34, 289 and 694 (no AI changes it).
    if matches!(n.npc_type, 34 | 289 | 72) {
        light = COLOR_WHITE;
    }
    // 420, 421, 423, 424 (Main.cs 25620-25633): four teal copies around the body, before it, `9 + 3 cos(2 pi t)` px out.
    if matches!(n.npc_type, 420 | 421 | 423 | 424) {
        let num224 = 9f32 + 3f32 * ((std::f32::consts::PI * 2f32 * n.global_time) as f64).cos() as f32;
        let mut color31 = cmul(cmul([0, 128, 128, 255], num224 / 12f32), 0.8f32);
        color31[3] /= 2;
        let mut num225 = 0f32;
        while num225 < std::f32::consts::PI * 2f32 {
            let (c, s) = ((num225 as f64).cos() as f32, (num225 as f64).sin() as f32);
            let v = [num224 * c - 0f32 * s, num224 * s + 0f32 * c];
            let moved = NpcDraw { position: [n.position[0] + (0f32 + v[0]), n.position[1] + (0f32 + v[1])], ..*n };
            out.push(sprite(tex, src, body_place(&moved, tex_size, half), color31, n.rotation, half, n.scale, flip));
            num225 += std::f32::consts::PI / 2f32;
        }
    }
    // 662 (Main.cs 25636-25652): eight cyan copies back along the velocity, then four around the body, before it.
    if n.npc_type == 662 {
        let frames = frame_count(n.npc_type).max(1);
        let at = |p: [f32; 2]| {
            [
                p[0] - n.screen[0] + (n.width / 2) as f32 - tex_w as f32 * n.scale / 2f32 + half[0] * n.scale,
                p[1] - n.screen[1] + n.height as f32 - tex_h as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47 + n.num46 + n.gfx_offset_y,
            ]
        };
        let num221 = 4f32 + 2f32 * ((std::f32::consts::PI * 2f32 * n.global_time) as f64).cos() as f32;
        let mut color30 = cmul(cmul([0, 255, 255, 255], num221 / 12f32), 0.4f32);
        color30[3] /= 4;
        let mut num222 = 0.9f32;
        while num222 >= 0f32 {
            let back = [n.velocity[0] * 10f32 * num222, n.velocity[1] * 10f32 * num222];
            let p = [n.position[0] - back[0], n.position[1] - back[1]];
            out.push(sprite(tex, src, at(p), cmul(color30, 1f32 - num222), n.rotation, half, n.scale, flip));
            num222 -= 0.125f32;
        }
        let mut num223 = 0f32;
        while num223 < std::f32::consts::PI * 2f32 {
            let (c, s) = ((num223 as f64).cos() as f32, (num223 as f64).sin() as f32);
            let v = [num221 * c - 0f32 * s, num221 * s + 0f32 * c];
            let p = [n.position[0] + (0f32 + v[0]), n.position[1] + (0f32 + v[1])];
            out.push(sprite(tex, src, at(p), color30, n.rotation, half, n.scale, flip));
            num223 += std::f32::consts::PI / 2f32;
        }
    }
    let alpha = get_alpha(n, light);
    out.push(sprite(
        tex,
        src,
        [x, y],
        alpha,
        n.rotation,
        half,
        n.scale,
        flip,
    ));
    if n.color != [0, 0, 0, 0] {
        let tint = get_color(n, light);
        out.push(sprite(
            tex,
            src,
            [x, y],
            tint,
            n.rotation,
            half,
            n.scale,
            flip,
        ));
    }
}

/// The afterimages the generic branch draws before the body (Main.cs 25487-25515): 94 (`oldPos` 1, 3, 5; colour * (10 - k) / 15) and
/// 125-131, 139 at `ai[3] == 0` and 140 (`oldPos` 9, 7, .. 1; colour * (10 - k) / 20), each `GetAlpha(npcColor)` scaled per channel in
/// integers, placed from the bottom without `num45`, `num46` and `gfxOffY`. `trail` is `oldPos` (newest first); `npc_color` is the
/// light. Nothing for other types. Call it before [`generic_draw`].
pub fn afterimage_draw(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), npc_color: Rgba, trail: &[[f32; 2]], out: &mut Vec<Sprite>) {
    let t = n.npc_type;
    let (ks, div): (Vec<usize>, i32) = if t == 94 {
        (vec![1, 3, 5], 15)
    } else if (125..=131).contains(&t) || (t == 139 && n.ai3 == 0f32) || t == 140 {
        (vec![9, 7, 5, 3, 1], 20)
    } else {
        return;
    };
    let half = half_size(t, tex_size, n.frame, n.wet);
    let frames = frame_count(t).max(1);
    let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
    let base = get_alpha(n, npc_color);
    for k in ks {
        let Some(old) = trail.get(k) else { continue };
        let f = |v: u8| ((i32::from(v) * (10 - k as i32)) / div) as u8;
        let c = [f(base[0]), f(base[1]), f(base[2]), f(base[3])];
        let x = old[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale;
        let y = old[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47;
        out.push(sprite(tex, src, [x, y], c, n.rotation, half, n.scale, n.sprite_direction == 1));
    }
}

/// The trails of 419 (at `ai[2] <= -9`: `GlowMask[154]` cells stepping back through the frames) and 418 (at `ai[0]` 2 or 4:
/// the `Extra_55` flame, gold to orange-red by `ai[1]`), drawn before the body after the afterimages (Main.cs 25530-25581),
/// from `oldPos[6]` to `oldPos[0]` with `oldRot`. `trail` and `rots` are newest first; `named` gives the sheets.
pub fn pre_trail_draw(n: &NpcDraw, tex_size: (i32, i32), trail: &[[f32; 2]], rots: &[f32], named: crate::npc_draw_echo::Named, out: &mut Vec<Sprite>) {
    let t = n.npc_type;
    let half = half_size(t, tex_size, n.frame, n.wet);
    let frames = frame_count(t).max(1);
    let flip = n.sprite_direction == 1;
    let at = |old: [f32; 2]| {
        [
            old[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale,
            old[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47,
        ]
    };
    if t == 419 && n.ai2 <= -9f32 {
        let Some((glow, (_, gh))) = named("Images/Glow_154") else { return };
        let num208 = gh / frames;
        let num209 = if num208 > 0 { n.frame[1] / num208 } else { 0 };
        for k in (0..=6usize).rev() {
            let Some(&old) = trail.get(k) else { continue };
            let v = (255 * (10 - k as i32) / 20) as u8;
            let mut num211 = (num209 - 3 - k as i32) % 3;
            if num211 < 0 {
                num211 += 3;
            }
            num211 += 5;
            let src = [n.frame[0] as f32, (num208 * num211) as f32, n.frame[2] as f32, n.frame[3] as f32];
            let scale = 0.75f32 + (1.2f32 - 0.75f32) * ((10f32 - k as f32) / 10f32);
            out.push(sprite(glow, src, at(old), [v, v, v, 0], rots.get(k).copied().unwrap_or(0f32), half, scale, flip));
        }
    }
    if t == 418 && (n.ai0 == 2f32 || n.ai0 == 4f32) {
        let Some((flame, (w, h))) = named("Images/Extra_55") else { return };
        let origin = [(w / 2) as f32, (h / 8 + 14) as f32];
        let mut num212 = n.ai1 as i32 / 2;
        let num213 = -std::f32::consts::PI / 2f32 * n.sprite_direction as f32;
        let num214 = (n.ai1 / 45f32).min(1f32);
        num212 %= 4;
        for k in (0..=6usize).rev() {
            let Some(&old) = trail.get(k) else { continue };
            let mut c = clerp([255, 215, 0, 255], [255, 69, 0, 255], num214);
            c = clerp(c, [0, 0, 255, 255], k as f32 / 12f32);
            c[3] = (64f32 * num214) as u8;
            let f = |v: u8| (i32::from(v) * (10 - k as i32) / 20) as u8;
            c = [f(c[0]), f(c[1]), f(c[2]), f(c[3])];
            c = cmul(c, num214);
            let mut num216 = (num212 - k as i32) % 4;
            if num216 < 0 {
                num216 += 4;
            }
            let cell = h / 4;
            let src = [0f32, (cell * num216) as f32, w as f32, cell as f32];
            let scale = 0.1f32 + (1.2f32 - 0.1f32) * ((10f32 - k as f32) / 10f32);
            out.push(sprite(flame, src, at(old), c, rots.get(k).copied().unwrap_or(0f32) + num213, origin, scale, flip));
        }
    }
}

/// The host of 416 (the vortexian's crystal): `Main.npc[ai[0]]` when it is an active 415, as its `Bottom`, `gfxOffY` and
/// `velocity`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrystalHost {
    pub bottom: [f32; 2],
    pub gfx_offset_y: f32,
    pub velocity: [f32; 2],
}

/// 416's own draw (Main.cs 25419-25445), instead of the generic one: the body (and its tint) at its host's place (`Bottom` of
/// the host, the host's `gfxOffY`), `GlowMask[156]` (`glow`) from the bottom, and four (64, 64, 64, 0) copies at the host's
/// `velocity.RotatedBy(i * pi / 2) * k` (`k = 0.5 + |GetAlpha(npcColor).ToVector3() - 0.5| * 0.5`; no host: its own place and
/// no offset).
pub fn crystal_416(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), glow: Option<TextureId>, host: Option<CrystalHost>, out: &mut Vec<Sprite>) {
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let frames = frame_count(n.npc_type).max(1);
    let flip = n.sprite_direction == 1;
    let mut m = *n;
    let mut p23 = n.position;
    let mut spin = [0f32, 0f32];
    if let Some(h) = host {
        p23 = [h.bottom[0] - n.width as f32 / 2f32, h.bottom[1] - n.height as f32];
        m.gfx_offset_y = h.gfx_offset_y;
        spin = h.velocity;
    }
    let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
    let body = [
        p23[0] - m.screen[0] + (m.width / 2) as f32 - tex_size.0 as f32 * m.scale / 2f32 + half[0] * m.scale,
        p23[1] - m.screen[1] + m.height as f32 - tex_size.1 as f32 * m.scale / frames as f32 + 4f32 + half[1] * m.scale + m.num47 + m.num46 + m.gfx_offset_y,
    ];
    out.push(sprite(tex, src, body, get_alpha(&m, m.light), m.rotation, half, m.scale, flip));
    if m.color != [0, 0, 0, 0] {
        out.push(sprite(tex, src, body, get_color(&m, m.light), m.rotation, half, m.scale, flip));
    }
    let Some(glow) = glow else { return };
    let size = [m.width as f32 * 0.5f32, m.height as f32 * 1f32];
    let at = [
        p23[0] + size[0] - m.screen[0] + (-(tex_size.0 as f32) * m.scale / 2f32 + half[0] * m.scale),
        p23[1] + size[1] - m.screen[1] + (-(tex_size.1 as f32) * m.scale / frames as f32 + 4f32 + half[1] * m.scale + m.num47 + m.gfx_offset_y),
    ];
    let a = (255 - m.alpha).clamp(0, 255) as u8;
    out.push(sprite(glow, src, at, [a, a, a, a], m.rotation, half, m.scale, flip));
    let lit = get_alpha(&m, m.light);
    let v3 = [lit[0] as f32 / 255f32 - 0.5f32, lit[1] as f32 / 255f32 - 0.5f32, lit[2] as f32 / 255f32 - 0.5f32];
    let k = 0.5f32 + (f64::from(v3[0] * v3[0] + v3[1] * v3[1] + v3[2] * v3[2])).sqrt() as f32 * 0.5f32;
    for i in 0..4 {
        let r = i as f32 * (std::f32::consts::PI / 2f32);
        let (c, s) = ((r as f64).cos() as f32, (r as f64).sin() as f32);
        let rv = [spin[0] * c - spin[1] * s, spin[0] * s + spin[1] * c];
        out.push(sprite(glow, src, [at[0] + rv[0] * k, at[1] + rv[1] * k], [64, 64, 64, 0], m.rotation, half, m.scale, flip));
    }
}

/// 402's own draw (Main.cs 24600-24641), instead of the generic one: from `oldPos[35]` to `oldPos[1]` in steps of 2, two body
/// segments each (`NPC_404` then `NPC_403`, whole sheets; the second halfway to the next point, its rotation the mean of the two
/// `oldRot`s), each with its glow (`GlowMask[134]` / `[133]`), fading along the trail and by `ai[2]` (the 600-tick charge); then the
/// head and `GlowMask[135]`, and the cornflower sparkle of the charge. `trail` and `rots` are newest first (36 points in vanilla);
/// `named` gives the sheets.
pub fn worm_402(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), trail: &[[f32; 2]], rots: &[f32], named: crate::npc_draw_echo::Named, out: &mut Vec<Sprite>) {
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let frames = frame_count(n.npc_type).max(1);
    let flip = n.sprite_direction == 1;
    let center = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
    let mut v72 = [center[0] - n.screen[0], center[1] - n.screen[1]];
    v72 = [v72[0] - tex_size.0 as f32 * n.scale / 2f32, v72[1] - (tex_size.1 / frames) as f32 * n.scale / 2f32];
    v72 = [v72[0] + (half[0] * n.scale + 0f32), v72[1] + (half[1] * n.scale + (n.num46 + n.num47 + n.gfx_offset_y))];
    // `TrailCacheLength[402]` is 36.
    let len = 36;
    let num349 = 2f32 / len as f32 * 0.7f32;
    let num350 = 600f32;
    let num351 = num350 - 30f32;
    let num352 = remap(n.ai2, 0f32, num350, 0f32, 1f32);
    let num353 = 1f32 - remap(num352, 0.5f32, num351 / num350, 0f32, 1f32) * remap(num352, num351 / num350, 1f32, 1f32, 0f32);
    let lit = get_alpha(n, n.light);
    let rot_at = |k: usize| rots.get(k).copied().unwrap_or(0f32);
    let mut num348 = 0;
    let mut k = len - 1;
    while k >= 1 {
        for seg in 0..2 {
            let body = if num348 != 0 { "Images/NPC_403" } else { "Images/NPC_404" };
            let glow = if num348 != 0 { "Images/Glow_133" } else { "Images/Glow_134" };
            num348 += 1;
            let Some(&old) = trail.get(k) else { continue };
            let mut pos = [v72[0] + old[0] - n.position[0], v72[1] + old[1] - n.position[1]];
            let mut rot = rot_at(k);
            if seg == 1 {
                let Some(&next) = trail.get(k - 1) else { continue };
                let mid = [old[0] + (next[0] - old[0]) * 0.5f32, old[1] + (next[1] - old[1]) * 0.5f32];
                rot = wrap_angle(rot_at(k - 1) * 0.5f32 + rot_at(k) * 0.5f32);
                pos = [pos[0] + (mid[0] - old[0]), pos[1] + (mid[1] - old[1])];
            }
            let fade = num349 * k as f32 / 2f32;
            if let Some((sheet, (w, h))) = named(body) {
                let c = cmul(cmul(lit, 0.8f32 - fade), num353);
                out.push(sprite(sheet, [0f32, 0f32, w as f32, h as f32], pos, c, rot, half, n.scale, flip));
            }
            if let Some((sheet, (w, h))) = named(glow) {
                let c = cmul(cmul(COLOR_WHITE_ALPHA0, 1f32 - fade), num353);
                out.push(sprite(sheet, [0f32, 0f32, w as f32, h as f32], pos, c, rot, half, n.scale, flip));
            }
        }
        if k < 2 {
            break;
        }
        k -= 2;
    }
    let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
    out.push(sprite(tex, src, v72, lit, n.rotation, half, n.scale, flip));
    if let Some((glow, _)) = named("Images/Glow_135") {
        out.push(sprite(glow, src, v72, cmul(COLOR_WHITE_ALPHA0, num353), n.rotation, half, n.scale, flip));
    }
    if let Some((sheet, size)) = named("Images/Extra_98") {
        let fades = [0.5f32, num351 / num350, num351 / num350, 1f32];
        star_sparkle(sheet, size, remap(n.ai2, 0f32, num350, 0f32, 1f32), v72, COLOR_WHITE_ALPHA0, [100, 149, 237, 255], num352, fades, std::f32::consts::PI * 2f32 * num352, [2f32, 2f32], [2f32, 2f32], out);
    }
}

/// `MathHelper.WrapAngle` (FNA).
fn wrap_angle(mut a: f32) -> f32 {
    use std::f32::consts::PI;
    if a > -PI && a <= PI {
        return a;
    }
    a %= PI * 2f32;
    if a <= -PI {
        return a + PI * 2f32;
    }
    if a > PI {
        return a - PI * 2f32;
    }
    a
}

/// 686's own draw (Main.cs 24171-24179), instead of the generic one: the whole sheet from `Top`, origin at its top centre, in
/// `GetAlpha(npcColor)`.
pub fn top_draw_686(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), out: &mut Vec<Sprite>) {
    let top = [n.position[0] + n.width as f32 / 2f32 - n.screen[0], n.position[1] - n.screen[1]];
    let full = [0f32, 0f32, tex_size.0 as f32, tex_size.1 as f32];
    let origin = [full[2] * 0.5f32, full[3] * 0f32];
    out.push(sprite(tex, full, top, get_alpha(n, n.light), n.rotation, origin, n.scale, n.sprite_direction == 1));
}

/// The sheet drawn over the body after it for 134-136 (`Dest1`-`Dest3`, only when the light is not black), 125 (`Eye_Laser`) and 139
/// (`Probe`) (Main.cs 25961-25972): its asset name.
pub fn post_glow_name(npc_type: i32, light: Rgba) -> Option<&'static str> {
    match npc_type {
        134 if light != [0, 0, 0, 255] => Some("Images/Dest1"),
        135 if light != [0, 0, 0, 255] => Some("Images/Dest2"),
        136 if light != [0, 0, 0, 255] => Some("Images/Dest3"),
        125 => Some("Images/Eye_Laser"),
        139 => Some("Images/Probe"),
        82 => Some("Images/Wraith_Eyes"),
        355 => Some("Images/Firefly"),
        131 => Some("Images/Bone_Laser"),
        // 127 (Main.cs 26021-26024): `Bone_Eyes` while the Mechdusa is not up (the caller skips it when `NPC.IsMechQueenUp`).
        127 => Some("Images/Bone_Eyes"),
        358 => Some("Images/LightningBug"),
        253 => Some("Images/Reaper_Eyes"),
        _ => None,
    }
}

/// The sheet of [`post_glow_name`]: the body's frame and place without `num45` and `gfxOffY`, colour (255, 255, 255, 0) (times
/// `1 - alpha / 255` for 134-136). 82 and 253 (Main.cs 26104-26119) draw their eyes in white without `num46` (253 three pixels
/// higher), then 9 (19) fading copies back along the velocity, `(110 - 10k)` (`(210 - 20k)`, clamped at 0) on every channel.
pub fn post_glow_draw(n: &NpcDraw, glow_tex: TextureId, tex_size: (i32, i32), out: &mut Vec<Sprite>) {
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let frames = frame_count(n.npc_type).max(1);
    if matches!(n.npc_type, 355 | 358) {
        // Main.cs 26090-26097: the glow sheet in (255, 255, 255, 0) without `num46` and `gfxOffY`.
        let x = n.position[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale;
        let y = n.position[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47;
        let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
        out.push(sprite(glow_tex, src, [x, y], COLOR_WHITE_ALPHA0, n.rotation, half, n.scale, n.sprite_direction == 1));
        return;
    }
    if matches!(n.npc_type, 82 | 253) {
        let reaper = n.npc_type == 253;
        let lift = if reaper { 3f32 } else { 4f32 };
        let x = n.position[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale;
        let y = n.position[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + lift + half[1] * n.scale + n.num47;
        let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
        let flip = n.sprite_direction == 1;
        out.push(sprite(glow_tex, src, [x, y], COLOR_WHITE, n.rotation, half, n.scale, flip));
        let (count, base, step) = if reaper { (20, 210, 20) } else { (10, 110, 10) };
        for k in 1..count {
            let v = (base - k * step).clamp(0, 255) as u8;
            let back = [n.velocity[0] * k as f32 * 0.5f32, n.velocity[1] * k as f32 * 0.5f32];
            out.push(sprite(glow_tex, src, [x - back[0], y - back[1]], [v, v, v, v], n.rotation, half, n.scale, flip));
        }
        return;
    }
    let x = n.position[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale;
    let y = n.position[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47 + n.num46;
    // 131's `Bone_Laser` (Main.cs 26026-26029) and 127's `Bone_Eyes` (26023) are (200, 200, 200, 0).
    let color = if (134..=136).contains(&n.npc_type) {
        cmul([255, 255, 255, 0], 1f32 - n.alpha as f32 / 255f32)
    } else if n.npc_type == 131 || n.npc_type == 127 {
        [200, 200, 200, 0]
    } else {
        [255, 255, 255, 0]
    };
    let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
    out.push(sprite(glow_tex, src, [x, y], color, n.rotation, half, n.scale, n.sprite_direction == 1));
}

/// 120, 137 and 138's trail after the body (Main.cs 26030-26060): `oldPos` 1 to 9 (the trail's length), each
/// `GetShimmerColor((150, 100, 150, 50) * (10 - k) / 15)` in integers, placed from the bottom without `num45`, `num46` and
/// `gfxOffY`, with the NPC's frame. `tex` is the sheet: the NPC's own for 137 and 138, `Images/Chaos` for 120. `trail` is
/// `oldPos` (newest first). Nothing for other types. Call it after [`generic_draw`].
pub fn post_trail_draw(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), trail: &[[f32; 2]], out: &mut Vec<Sprite>) {
    if !matches!(n.npc_type, 120 | 137 | 138) {
        return;
    }
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let frames = frame_count(n.npc_type).max(1);
    let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
    for (k, old) in trail.iter().enumerate().skip(1) {
        let f = |v: i32| (v * (10 - k as i32) / 15) as u8;
        let mut c = [f(150), f(100), f(150), f(50)];
        // `GetShimmerColor`: each channel times `1 - shimmerTransparency` while shimmering.
        if n.shimmer > 0f32 {
            let m = 1f32 - n.shimmer;
            c = c.map(|v| (v as f32 * m) as u8);
        }
        let x = old[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale;
        let y = old[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47;
        out.push(sprite(tex, src, [x, y], c, n.rotation, half, n.scale, n.sprite_direction == 1));
    }
}

/// The bones of a Skeletron Prime arm (aiStyle 33-36: 128-131), from the arm to its head `Main.npc[ai[1]]` (Main.cs 23026-23066):
/// two `Arm_Bone_2` segments (cut and centred with `Arm_Bone`'s size) and where the dust of the second goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrimeArm {
    /// Each bone's world position and rotation.
    pub bones: [([f32; 2], f32); 2],
    /// `Dust.NewDust(position, 30, 10, 6, speed.X, speed.Y, 0, default, 2.5f)` with `noGravity` (when
    /// `FocusHelper.AllowMiscDustEffects`): its position and speed.
    pub dust: ([f32; 2], [f32; 2]),
}

/// [`PrimeArm`] of the arm at `position` (its `width` and `ai[0]`) whose head is at `head_pos` with `head_size` (vanilla reads
/// `Main.npc[ai[1]]` without an `active` test).
pub fn prime_arm(position: [f32; 2], width: i32, ai0: f32, head_pos: [f32; 2], head_size: (i32, i32)) -> PrimeArm {
    let mut v = [position[0] + width as f32 * 0.5f32 - 5f32 * ai0, position[1] + 20f32];
    let mut bones = [([0f32; 2], 0f32); 2];
    let mut dust = ([0f32; 2], [0f32; 2]);
    for k in 0..2 {
        let mut num21 = head_pos[0] + (head_size.0 / 2) as f32 - v[0];
        let mut num22 = head_pos[1] + (head_size.1 / 2) as f32 - v[1];
        let (shift, lift, reach) = if k == 0 { (200f32, 130f32, 92f32) } else { (50f32, 80f32, 60f32) };
        num21 -= shift * ai0;
        num22 += lift;
        let mut num23 = f64::from(num21 * num21 + num22 * num22).sqrt() as f32;
        num23 = reach / num23;
        v[0] += num21 * num23;
        v[1] += num22 * num23;
        let rot = f64::from(num22).atan2(f64::from(num21)) as f32 - 1.57f32;
        bones[k] = (v, rot);
        if k == 0 {
            v[0] += num21 * num23 / 2f32;
            v[1] += num22 * num23 / 2f32;
        } else {
            let d = [v[0] + (num21 * num23 - 16f32), v[1] + (num22 * num23 - 6f32)];
            dust = (d, [num21 * 0.02f32, num22 * 0.02f32]);
        }
    }
    PrimeArm { bones, dust }
}

/// Draws [`PrimeArm`]'s bones: `sheet` is `Arm_Bone_2`, `bone_size` is `Arm_Bone`'s size (vanilla cuts and centres with it),
/// `light` is `Lighting.GetColor(x / 16, y / 16)` at each bone (`(int)X / 16`, `(int)(Y / 16f)`).
pub fn prime_arm_draw(n: &NpcDraw, arm: &PrimeArm, sheet: TextureId, bone_size: (i32, i32), light: &dyn Fn(i32, i32) -> Rgba, out: &mut Vec<Sprite>) {
    let src = [0f32, 0f32, bone_size.0 as f32, bone_size.1 as f32];
    let origin = [bone_size.0 as f32 * 0.5f32, bone_size.1 as f32 * 0.5f32];
    for (p, rot) in arm.bones {
        let c = light(p[0] as i32 / 16, (p[1] / 16f32) as i32);
        out.push(sprite(sheet, src, [p[0] - n.screen[0], p[1] - n.screen[1]], c, rot, origin, 1f32, false));
    }
}

/// The sheets [`martian_draw`] reads for the type (asset names), for the caller to load.
pub fn martian_textures(npc_type: i32) -> &'static [&'static str] {
    match npc_type {
        381 => &["Images/Extra_0", "Images/Glow_24"],
        382 => &["Images/Extra_1"],
        383 => &["Images/Glow_11", "Images/NPC_384"],
        _ => &[],
    }
}

/// The Martian gun arms and the officer's glow, after the body (Main.cs 26163-26325). 381 and 382 draw the arm (`Extra_0` and
/// its `GlowMask[24]`; `Extra_1`) at a per-frame shoulder offset, its cell chosen from `ai[2]` (the aim, 3 while airborne),
/// in the light colour. 383 draws `GlowMask[11]` and, when `shield` is set (`Main.npc[ai[2] - 1]` is an active 384), the
/// 384 sheet over it. 384 itself draws nothing in vanilla (the caller skips it).
pub fn martian_draw(n: &NpcDraw, tex_size: (i32, i32), named: crate::npc_draw_echo::Named, shield: bool, out: &mut Vec<Sprite>) {
    let t = n.npc_type;
    let half = half_size(t, tex_size, n.frame, n.wet);
    let flip = n.sprite_direction == 1;
    let frames = frame_count(t).max(1);
    if t == 383 {
        let x = n.position[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale;
        let y = n.position[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47 + n.num46 + n.gfx_offset_y;
        let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
        if let Some((glow, _)) = named("Images/Glow_11") {
            out.push(sprite(glow, src, [x, y], COLOR_WHITE_ALPHA0, n.rotation, half, n.scale, flip));
        }
        if shield {
            if let Some((sheet, (w, h))) = named("Images/NPC_384") {
                let full = [0f32, 0f32, w as f32, h as f32];
                out.push(sprite(sheet, full, [x, y], [100, 100, 100, 0], n.rotation, [w as f32 / 2f32, h as f32 / 2f32], n.scale, flip));
            }
        }
        return;
    }
    if t != 381 && t != 382 {
        return;
    }
    let (sheet_name, width, offsets): (&str, i32, [[f32; 2]; 9]) = if t == 381 {
        ("Images/Extra_0", 32, [[8., 32.], [6., 72.], [8., 126.], [6., 174.], [6., 224.], [8., 272.], [10., 318.], [14., 366.], [10., 414.]])
    } else {
        ("Images/Extra_1", 30, [[8., 30.], [6., 68.], [8., 120.], [6., 166.], [6., 214.], [8., 260.], [14., 304.], [14., 350.], [10., 396.]])
    };
    let cell_h = tex_size.1 / frames;
    let index = if cell_h > 0 { n.frame[1] / cell_h } else { 0 };
    let mut zero = [0f32, 0f32];
    if let Some(o) = usize::try_from(index).ok().and_then(|i| offsets.get(i)) {
        zero = [zero[0] + o[0], zero[1] + o[1]];
    }
    zero[1] -= (cell_h * index) as f32;
    zero = [zero[0] - half[0], zero[1] - half[1]];
    let mut cell = 2;
    if n.ai2 > 0f32 {
        cell = n.ai2 as i32 - 1;
    }
    if n.velocity[1] != 0f32 {
        cell = 3;
    }
    let rect = [0f32, (44 * cell) as f32, width as f32, 42f32];
    let mut origin = match cell {
        0 => [10f32, 18f32],
        1..=3 => [8f32, 20f32],
        4 => [6f32, 18f32],
        _ => [0f32, 0f32],
    };
    if flip {
        zero[0] *= -1f32;
        origin[0] = rect[2] - origin[0];
    }
    let center = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
    zero = [zero[0] + center[0], zero[1] + center[1]];
    zero = [zero[0] - n.screen[0], zero[1] - n.screen[1]];
    zero[1] += n.gfx_offset_y;
    if let Some((arm, _)) = named(sheet_name) {
        out.push(sprite(arm, rect, zero, n.light, n.rotation, origin, n.scale, flip));
    }
    if t == 381 {
        if let Some((glow, _)) = named("Images/Glow_24") {
            out.push(sprite(glow, rect, zero, COLOR_WHITE_ALPHA0, n.rotation, origin, n.scale, flip));
        }
    }
}

/// `ItemID.Sets.IsFood` (pristine ID/ItemID.cs 264): each has `DrawAnimationVertical(int.MaxValue, 3)`, so cell 0 of 3.
const ITEM_IS_FOOD: [i32; 86] = [353, 357, 1787, 1911, 1912, 1919, 1920, 2266, 2267, 2268, 2425, 2426, 2427, 3195, 3532, 4009, 4010, 4011, 4012, 4013, 4014, 4015, 4016, 4017, 4018, 4019, 4020, 4021, 4022, 4023, 4024, 4025, 4026, 4027, 4028, 4029, 4030, 4031, 4032, 4033, 4034, 4035, 4036, 4037, 967, 969, 4282, 4283, 4284, 4285, 4286, 4287, 4288, 4289, 4290, 4291, 4292, 4293, 4294, 4295, 4296, 4297, 4403, 4411, 4614, 4615, 4616, 4617, 4618, 4619, 4620, 4621, 4622, 4623, 4624, 4625, 5009, 5042, 5041, 5092, 5093, 5275, 5277, 5278, 5537, 5645];

/// `ItemID.Sets.IsFood[item]`.
pub fn is_food(item: i32) -> bool {
    ITEM_IS_FOOD.contains(&terraria_rs::item::modded::look(item))
}

/// The item's draw animation (`Main.InitializeItemAnimations`, Main.cs 3732-3776) as (ticks per frame, frame count, ping-pong,
/// not actually animating). `None` for items drawn whole. 5644 (`DrawAnimationScryingOrb`, driven by `Main.rand`) is not here.
pub fn item_animation(item: i32) -> Option<(i32, i32, bool, bool)> {
    if let Some((time, many, back)) = terraria_rs::item::modded::item_frames(item) {
        return Some((time, many, back, false));
    }
    match terraria_rs::item::modded::look(item) {
        3581 => Some((4, 4, false, false)),
        3580 => Some((6, 4, false, false)),
        75 => Some((5, 8, true, false)),
        575 | 547 | 520 | 548 | 521 | 549 | 3453 | 3454 | 3455 => Some((6, 4, false, false)),
        4068..=4070 => Some((6, 4, false, true)),
        look if ITEM_IS_FOOD.contains(&look) => Some((i32::MAX, 3, false, false)),
        _ => None,
    }
}

/// `Main.GetItemDrawFrame(item)`: the item sheet's source rectangle. Animated items cut cell `Frame` (the animation's
/// `Frame` after `updates` calls of `DrawAnimationVertical.Update`, counted from the client's start) two pixels short.
pub fn item_draw_frame(item: i32, tex_size: (i32, i32), updates: u64) -> [f32; 4] {
    let Some((ticks, count, ping_pong, still)) = item_animation(item) else {
        return [0f32, 0f32, tex_size.0 as f32, tex_size.1 as f32];
    };
    let steps = if still { 0 } else { updates / ticks as u64 };
    let cycle = if ping_pong { (count * 2 - 2) as u64 } else { count as u64 };
    let frame = (steps % cycle) as i32;
    let frame_y = if ping_pong && frame >= count { count * 2 - 2 - frame } else { frame };
    let h = tex_size.1 / count;
    [0f32, (h * frame_y) as f32, tex_size.0 as f32, (h - 2) as f32]
}

/// `Main.DrawNPC_SlimeItem` (Main.cs 27302-27389), drawn before the body of a slime that holds an item (`SlimeCanContainItems`:
/// 1, 59, 147, 184, 537, at `ai[1] > 0`; the item is `ai[1]`): the item scaled to fit 22 x 18 (14 x 14 for `ai[0] == -999`),
/// placed and tilted by the slime's frame, in `npc_color` (white with alpha 0 for 75), flipped for 539 facing left.
/// `item_frame` is [`item_draw_frame`]'s rectangle; `added_rotation` is 0 from the slime's own draw.
#[allow(clippy::too_many_arguments)]
pub fn slime_item_draw(n: &NpcDraw, tex_size: (i32, i32), item_tex: TextureId, item_frame: [f32; 4], direction: i32, npc_color: Rgba, added_rotation: f32, out: &mut Vec<Sprite>) {
    let num = n.ai1 as i32;
    let mut added_rotation = added_rotation;
    let mut num2 = 1f32;
    let mut num3 = 22f32 * n.scale;
    let mut num4 = 18f32 * n.scale;
    let mut num5 = item_frame[2];
    let mut num6 = item_frame[3];
    let flag = n.ai0 as i32 == -999;
    if flag {
        num3 = 14f32 * n.scale;
        num4 = 14f32 * n.scale;
    }
    if num5 > num3 {
        num2 *= num3 / num5;
        num5 *= num2;
        num6 *= num2;
    }
    if num6 > num4 {
        num2 *= num4 / num6;
        num5 *= num2;
        num6 *= num2;
    }
    let _ = num6;
    let mut num7 = -1f32;
    let mut num8 = 1f32;
    let frames = frame_count(n.npc_type).max(1);
    let cell = tex_size.1 / frames;
    let mut num9 = if cell > 0 { n.frame[1] / cell } else { 0 };
    let mut num10 = 0.2f32;
    if n.npc_type == 537 {
        num10 = 0f32;
        num9 = 0;
        num8 += 4f32;
    }
    num8 -= num9 as f32;
    num7 += (num9 * 2) as f32;
    num10 -= 0.3f32 * num9 as f32;
    if flag {
        if n.velocity[0] < 0f32 {
            num10 *= -1f32;
        }
        num8 -= 6f32;
        if f64::from(num2) >= 0.8 {
            num8 -= 1f32;
        }
        if num2 >= 1f32 {
            num8 -= 3f32;
        }
        if num != 1345 {
            added_rotation = if added_rotation < 0f32 { added_rotation * 5.5f32 } else { added_rotation * 4.5f32 };
        } else {
            num8 -= 4f32 * num2;
        }
        if num == 150 {
            added_rotation *= 2f32;
            num8 -= 3f32;
        }
        if num == 1345 {
            added_rotation *= 5f32;
        }
        num7 -= num5 * added_rotation;
    }
    let mut color = npc_color;
    if num == 75 {
        color = COLOR_WHITE_ALPHA0;
        num10 *= 0.3f32;
        num8 -= 2f32;
    }
    // `GetShimmerColor`: each channel times `1 - shimmerTransparency` while shimmering.
    if n.shimmer > 0f32 {
        let m = 1f32 - n.shimmer;
        color = color.map(|v| (v as f32 * m) as u8);
    }
    let flip = num == 539 && direction < 0;
    let center = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
    let pos = [center[0] - n.screen[0] + num7, center[1] - n.screen[1] + n.gfx_offset_y + num8];
    let origin = [item_frame[2] / 2f32, item_frame[3] / 2f32];
    out.push(sprite(item_tex, item_frame, pos, color, num10, origin, num2, flip));
}

/// The body's top-left draw position (`position27` in vanilla's DrawNPCDirect, the same expression for every generic draw).
pub(crate) fn body_place(n: &NpcDraw, tex_size: (i32, i32), half: [f32; 2]) -> [f32; 2] {
    let (tex_w, tex_h) = tex_size;
    let frames = frame_count(n.npc_type).max(1);
    let x = n.position[0] - n.screen[0] + (n.width / 2) as f32 - tex_w as f32 * n.scale / 2f32
        + half[0] * n.scale
        + n.num45;
    let y = n.position[1] - n.screen[1] + n.height as f32 - tex_h as f32 * n.scale / frames as f32
        + 4f32
        + half[1] * n.scale
        + n.num47
        + n.num46
        + n.gfx_offset_y;
    [x, y]
}

/// The glow mask of the corruption, crimson and hallow ghouls (types 525-527, `GlowMask[169 + type - 525]`): one more sprite
/// after the body, at the body's place with its frame, origin and rotation, the colour (200, 200, 200, 100) (Main.cs
/// 26640-26655, the DrawNPCDirect switch). `glow_tex` is the glow sheet of the type. Not for other types.
pub fn ghoul_glow_draw(n: &NpcDraw, glow_tex: TextureId, tex_size: (i32, i32), out: &mut Vec<Sprite>) {
    glow_sprite(n, glow_tex, tex_size, [200, 200, 200, 100], out);
}

/// The colour rule of a single glow mask (the DrawNPCDirect switch, Main.cs 26480-26570): `Full` is (255 - alpha) on all four
/// channels, `Dim` is (128 - alpha / 2) on the colour with alpha 0, `Plain` is (255 - alpha) on the colour with alpha 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlowColor {
    Full,
    Dim,
    Plain,
    /// `rCurrentNPC.GetAlpha(Color.White)`.
    Alpha,
    /// A constant colour.
    Fixed([u8; 4]),
}

/// The glow mask of a type: one sprite after its body, at the body's place with its frame, origin and rotation
/// (`GlowMask[index]`). 415, 417, 418 and 419 add four copies along the velocity, and 425 a sparkle ([`sparkle_425`]), in
/// [`mask_glow_draw`]. 416 (placed on its host) and the glows in other parts of the draw (426, 427) are not here.
pub fn glow_mask_of(npc_type: i32) -> Option<(i32, GlowColor)> {
    Some(match npc_type {
        409 => (138, GlowColor::Full),
        410 => (137, GlowColor::Full),
        411 => (136, GlowColor::Dim),
        412 => (157, GlowColor::Plain),
        413 => (158, GlowColor::Plain),
        // 414 (Main.cs 26556-26568): `localAI[2] != 0` tints it (see `mask_glow_draw`).
        414 => (159, GlowColor::Plain),
        420 => (147, GlowColor::Dim),
        421 => (146, GlowColor::Dim),
        423 => (145, GlowColor::Dim),
        424 => (144, GlowColor::Dim),
        429 => (151, GlowColor::Dim),
        // 387 (Main.cs 26354-26364): its colour is computed in `mask_glow_draw`.
        387 => (32, GlowColor::Full),
        // Main.cs 26532-26620: 425 (dim, then its sparkle), 418, 415, 419, 417 (full, then four copies along the velocity).
        425 => (150, GlowColor::Dim),
        418 => (161, GlowColor::Full),
        415 => (155, GlowColor::Full),
        419 => (154, GlowColor::Full),
        417 => (160, GlowColor::Full),
        // Main.cs 25949-25960: 24 (`GlowMask[360]`), the gem squirrels 639-645 (286) and gem bunnies 646-652 (287), GetAlpha(White).
        24 => (360, GlowColor::Alpha),
        639..=645 => (286, GlowColor::Alpha),
        646..=652 => (287, GlowColor::Alpha),
        // Main.cs 26352-26372 (386, 388, 389: `Color(255, 255, 255, 0)`), 26512-26518 (407 full, 405 and 406 dim), 26637 (344:
        // `Color(200, 200, 200, 100) * 0.5f`), 26669 (533), 26449 (472), 26098-26102 (654, 653).
        386 => (31, GlowColor::Fixed([255, 255, 255, 0])),
        388 => (33, GlowColor::Fixed([255, 255, 255, 0])),
        389 => (34, GlowColor::Fixed([255, 255, 255, 0])),
        405 => (141, GlowColor::Dim),
        406 => (142, GlowColor::Dim),
        407 => (139, GlowColor::Full),
        344 => (253, GlowColor::Fixed([100, 100, 100, 50])),
        533 => (172, GlowColor::Fixed([255, 255, 255, 100])),
        472 => (110, GlowColor::Plain),
        653 => (288, GlowColor::Fixed([255, 255, 255, 0])),
        654 => (290, GlowColor::Fixed([255, 255, 255, 0])),
        _ => return None,
    })
}

/// The glow mask of [`glow_mask_of`] for the type: the sprite after the body, in the rule's colour.
pub fn mask_glow_draw(n: &NpcDraw, glow_tex: TextureId, tex_size: (i32, i32), rule: GlowColor, out: &mut Vec<Sprite>) {
    let a = n.alpha;
    let c = |v: i32| v.clamp(0, 255) as u8;
    let color = match rule {
        GlowColor::Full => [c(255 - a), c(255 - a), c(255 - a), c(255 - a)],
        GlowColor::Dim => [c(128 - a / 2), c(128 - a / 2), c(128 - a / 2), 0],
        GlowColor::Plain => [c(255 - a), c(255 - a), c(255 - a), 0],
        GlowColor::Alpha => get_alpha(n, COLOR_WHITE),
        GlowColor::Fixed(c) => c,
    };
    // 414's tint: `num303 = (int)localAI[2]` (128 + it when negative), colour (255 - num303, num303, num303, 255 - num303).
    let color = if n.npc_type == 414 && n.local_ai[2] != 0f32 {
        let mut num303 = n.local_ai[2] as i32;
        if n.local_ai[2] < 0f32 {
            num303 = 128 + n.local_ai[2] as i32;
        }
        let num304 = 255 - num303;
        [c(num304), c(num303), c(num303), c(num304)]
    } else {
        color
    };
    // 387: 0.75 white, towards white with alpha 0 while `ai[0] > 0` (by `(ai[0] + 1) / 60`), times the opacity.
    let color = if n.npc_type == 387 {
        let mut c = cmul([255, 255, 255, 255], 0.75f32);
        if n.ai0 > 0f32 {
            let amount9 = (n.ai0 + 1f32) / 60f32;
            c = clerp(c, COLOR_WHITE, amount9);
            c[3] = (c[3] as i32 as f32 + (0f32 - c[3] as i32 as f32) * amount9) as u8;
        }
        cmul(c, (255f32 - n.alpha as f32) / 255f32)
    } else {
        color
    };
    if matches!(n.npc_type, 415 | 417 | 418 | 419 | 425 | 516) {
        velocity_glow(n, glow_tex, tex_size, color, out);
        return;
    }
    glow_sprite(n, glow_tex, tex_size, color, out);
}

/// `Bottom - screenPos + (-texW * scale / 2 + halfSize.X * scale, -texH * scale / frames + 4 + halfSize.Y * scale + num47 +
/// gfxOffY)`: the glow place of the switch at Main.cs 26532-26620 (no `num45`, no `num46`).
pub(crate) fn bottom_place(n: &NpcDraw, tex_size: (i32, i32), half: [f32; 2]) -> [f32; 2] {
    let frames = frame_count(n.npc_type).max(1);
    let bottom = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32];
    let off = [
        -(tex_size.0 as f32) * n.scale / 2f32 + half[0] * n.scale,
        -(tex_size.1 as f32) * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47 + n.gfx_offset_y,
    ];
    [bottom[0] - n.screen[0] + off[0], bottom[1] - n.screen[1] + off[1]]
}

/// 415, 417, 418, 419 and 425's glow (Main.cs 26532-26620): the glow at the bottom place, then (not 425) four copies in
/// (64, 64, 64, 0) at `velocity.RotatedBy(i * pi / 2) * k`, `k = b + |GetAlpha(npcColor).ToVector3() - 0.5| * b` (`b` 0.5 for
/// 415 and 419, 0.25 for 417 and 418); 419 at `ai[2] < -6` uses `UnitX.RotatedBy(i * pi / 2) * 4`.
fn velocity_glow(n: &NpcDraw, glow_tex: TextureId, tex_size: (i32, i32), color: Rgba, out: &mut Vec<Sprite>) {
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let at = bottom_place(n, tex_size, half);
    let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
    let flip = n.sprite_direction == 1;
    out.push(sprite(glow_tex, src, at, color, n.rotation, half, n.scale, flip));
    if n.npc_type == 425 {
        return;
    }
    let b = if matches!(n.npc_type, 417 | 418) { 0.25f32 } else { 0.5f32 };
    let lit = get_alpha(n, n.light);
    let v3 = [lit[0] as f32 / 255f32 - 0.5f32, lit[1] as f32 / 255f32 - 0.5f32, lit[2] as f32 / 255f32 - 0.5f32];
    let k = b + (f64::from(v3[0] * v3[0] + v3[1] * v3[1] + v3[2] * v3[2])).sqrt() as f32 * b;
    let fixed = n.npc_type == 419 && n.ai2 < -6f32;
    for i in 0..4 {
        let r = i as f32 * (std::f32::consts::PI / 2f32);
        let (c, s) = ((r as f64).cos() as f32, (r as f64).sin() as f32);
        let v = if fixed { [1f32, 0f32] } else { n.velocity };
        let rv = [v[0] * c - v[1] * s, v[0] * s + v[1] * c];
        let m = if fixed { 4f32 } else { k };
        out.push(sprite(glow_tex, src, [at[0] + rv[0] * m, at[1] + rv[1] * m], [64, 64, 64, 0], n.rotation, half, n.scale, flip));
    }
}

/// 425's sparkle after its glow (Main.cs 26532-26542): `DrawPrettyStarSparkle` with `Extra_98` (`sheet`, its size) at the
/// bottom place plus `(27 * -spriteDirection, 0)`, opacity `Remap(ai[3], 0, 15, 0, 1)`, white (alpha 0) on green, the flare
/// `ai[3]` faded in over 0-30 and out over 30-36, scale (3, 1.5), fatness (2, 2).
pub fn sparkle_425(n: &NpcDraw, tex_size: (i32, i32), sheet: TextureId, sheet_size: (i32, i32), out: &mut Vec<Sprite>) {
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let at = bottom_place(n, tex_size, half);
    let pos = [at[0] + (27 * -n.sprite_direction) as f32, at[1] + 0f32];
    let num308 = n.ai3;
    let opacity = remap(num308, 0f32, 15f32, 0f32, 1f32);
    star_sparkle(sheet, sheet_size, opacity, pos, COLOR_WHITE_ALPHA0, [0, 128, 0, 255], num308, [0f32, 30f32, 30f32, 36f32], 0f32, [3f32, 1.5f32], [2f32, 2f32], out);
}

/// `Main.DrawPrettyStarSparkle` (pristine Main.cs): four draws of the whole `Extra_98` sheet, two crossed flares in the shine
/// colour and two smaller ones in the draw colour, faded by the flare counter. `fades` is (fadeInStart, fadeInEnd,
/// fadeOutStart, fadeOutEnd).
#[allow(clippy::too_many_arguments)]
/// The star on a player at the edge of a Paladin's Shield (Main.cs 58540).
pub fn shield_star(sheet: (TextureId, (i32, i32)), pos: [f32; 2], faint: f32, shine: Rgba, k: f32, out: &mut Vec<Sprite>) {
    star_sparkle(sheet.0, sheet.1, 1.0, pos, cmul([255; 4], faint), shine, k, [0.0, 1.0, 1.0, 2.0], 0.0, [1.0, 1.5], [1.0, 1.0], out);
}

pub(crate) fn star_sparkle(sheet: TextureId, size: (i32, i32), opacity: f32, pos: [f32; 2], draw_color: Rgba, shine: Rgba, flare: f32, fades: [f32; 4], rotation: f32, scale: [f32; 2], fatness: [f32; 2], out: &mut Vec<Sprite>) {
    let mut color = cmul(cmul(shine, opacity), 0.5f32);
    color[3] = 0;
    let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
    let mut color2 = cmul(draw_color, 0.5f32);
    let num = lerp_value(fades[0], fades[1], flare, true) * lerp_value(fades[3], fades[2], flare, true);
    let v1 = [fatness[0] * 0.5f32 * num, scale[0] * num];
    let v2 = [fatness[1] * 0.5f32 * num, scale[1] * num];
    color = cmul(color, num);
    color2 = cmul(color2, num);
    let full = [0f32, 0f32, size.0 as f32, size.1 as f32];
    let half_pi = std::f32::consts::PI / 2f32;
    for (c, rot, v) in [
        (color, half_pi + rotation, v1),
        (color, 0f32 + rotation, v2),
        (color2, half_pi + rotation, [v1[0] * 0.6f32, v1[1] * 0.6f32]),
        (color2, 0f32 + rotation, [v2[0] * 0.6f32, v2[1] * 0.6f32]),
    ] {
        let mut s = sprite(sheet, full, pos, c, rot, origin, v[0], false);
        s.dst[3] = full[3] * v[1];
        out.push(s);
    }
}

/// `Utils.GetLerpValue(from, to, t, clamped)` (pristine Utils.cs 315).
pub(crate) fn lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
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

fn glow_sprite(n: &NpcDraw, glow_tex: TextureId, tex_size: (i32, i32), color: [u8; 4], out: &mut Vec<Sprite>) {
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let [x, mut y] = body_place(n, tex_size, half);
    // 472, 653 and 654 place their glow without `num46` and `gfxOffY` (Main.cs 26449, 26098-26102), and 653 at `+ 3f` for the
    // body's `+ 4f`.
    if matches!(n.npc_type, 472 | 653 | 654) {
        y -= n.num46 + n.gfx_offset_y;
        if n.npc_type == 653 {
            y -= 1f32;
        }
    }
    let src = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
    out.push(sprite(glow_tex, src, [x, y], color, n.rotation, half, n.scale, n.sprite_direction == 1));
}

/// `NPC.GetAlpha(newColor)` (pristine NPC.cs 94730-95007): the light scaled by the alpha with the type exceptions, then
/// the shimmer.
pub fn get_alpha(n: &NpcDraw, new_color: Rgba) -> Rgba {
    let new_color = if n.dummy { [255; 4] } else { new_color };
    // NPC.cs 94730-95007, in vanilla's order. Not here: type 1's
    // `ai[1] == 8 && Main.getGoodWorld` and 440's `Main.expertMode` (world flags the draw input does not carry; 440 is not
    // drawn by the layer, and type 1's `ai[1]` cases are left out by the client's `ported`).
    let opacity = 1f32 - n.alpha as f32 / 255f32;
    let t = n.npc_type;
    let f = (255 - n.alpha) as f32 / 255f32;
    let mut r = (new_color[0] as i32 as f32 * f) as i32;
    let mut g = (new_color[1] as i32 as f32 * f) as i32;
    let mut b = (new_color[2] as i32 as f32 * f) as i32;
    let mut a = new_color[3] as i32 - n.alpha;
    if t == 694 {
        // ai[3] 3: the colour as is; 4: lerped to white by frame.Y / 40 / 17 (clamped); otherwise white.
        if n.ai3 == 3f32 {
            return new_color;
        }
        if n.ai3 == 4f32 {
            let amount = (n.frame[1] as f32 / 40f32 / 17f32).clamp(0f32, 1f32);
            return clerp(new_color, COLOR_WHITE, amount);
        }
        return COLOR_WHITE;
    }
    if t == 1 && [364f32, 1104f32, 365f32, 1105f32, 366f32, 1106f32].contains(&n.ai1) {
        return n.color;
    }
    if (t == 147 || t == 184) && (n.ai1 == 1103f32 || n.ai1 == 593f32) {
        return [200, 200, 200, 100];
    }
    if t == 402 {
        return [255, 255, 255, 255];
    }
    if t == 484 {
        return [250, 250, 250, 200];
    }
    if (542..=545).contains(&t) && r + g + b > 10 && r + g + b >= 60 {
        r = (r * 2).min(255);
        g = (g * 2).min(255);
        b = (b * 2).min(255);
    }
    if t == 681 {
        return cmul(clerp(new_color, COLOR_WHITE, 0.4f32), opacity);
    }
    if t == 683 || t == 687 {
        // The pulse of `timeForVisualEffects` (a float, as vanilla casts it) lerps the colour to a yellow; the blue is at least
        // the alpha-scaled blue, and the result is `* Opacity`.
        let pulse = remap(wrapped_lerp(0.75, 1.0, (n.visual_time as f32 % 120f32) / 120f32), 0.0, 1.0, 0.5, 1.0);
        let mut result = cmul(clerp(new_color, [255, 255, 100, 255], 0.4f32 * pulse), opacity);
        if (result[2] as i32) < b {
            result[2] = b as u8;
        }
        return result;
    }
    if t == 658 || t == 659 || t == 660 {
        return cmul(clerp(new_color, COLOR_WHITE, 0.4f32), opacity);
    }
    if t == 662 {
        let mut c = clerp(COLOR_WHITE, [0, 255, 255, 255], 0.5f32);
        c[3] /= 4;
        return cmul(c, opacity);
    }
    if (454..=459).contains(&t) || t == 521 {
        let mut c = clerp(new_color, COLOR_WHITE, 0.4f32);
        c[3] = 150;
        return cmul(c, a as f32 / 255f32);
    }
    if t == 636 {
        return cmul(clerp(new_color, COLOR_WHITE, 0.25f32), opacity);
    }
    if t == 583 || t == 584 || t == 585 {
        return clerp(new_color, COLOR_WHITE, 0.5f32);
    }
    if t == 516 {
        let v = n.alpha as u8;
        return [v, v, v, v];
    }
    if t == 522 || t == 523 {
        let v = (255 - n.alpha) as u8;
        return [v, v, v, v];
    }
    if t == 395 || t == 519 {
        return clerp(new_color, COLOR_WHITE, 0.4f32);
    }
    if t == 370 && n.ai0 != -1f32 && n.ai0 < 9f32 {
        let num9 = (f + (1f32 - f) * 0.25f32).min(1f32);
        b = (new_color[2] as i32 as f32 * num9) as i32;
    }
    if t == 30 || t == 665 {
        return [250, 250, 250, 100];
    }
    if t == 25 || t == 30 || t == 665 || t == 59 || t == 60 {
        return [200, 200, 200, 0];
    }
    if t == 360 {
        return [new_color[0].max(75), new_color[1].max(175), 255, 255];
    }
    if t == 655 {
        return [255, new_color[1].max(100), new_color[2].max(50), 255];
    }
    if t == 352 {
        return [255, 255, 255, 200];
    }
    if t == 72 {
        r = new_color[0] as i32;
        g = new_color[1] as i32;
        b = new_color[2] as i32;
    } else {
        if t == 288 {
            return [200, 200, 200, 0];
        }
        if t == 289 {
            return [250, 250, 250, 50];
        }
        if (254..=261).contains(&t) || t == 374 || t == 375 || t == 634 || t == 635 {
            b = 255;
            r = r.max(100);
            g = g.max(150);
        } else {
            if t == 549 {
                let c = clerp(new_color, COLOR_WHITE, 0.4f32);
                return cmul(c, a as f32 / 255f32);
            }
            if t == 64 || t == 63 || t == 75 || t == 103 || t == 400 {
                r = ((new_color[0] as i32 as f64 * 1.5) as i32).min(255);
                g = ((new_color[1] as i32 as f64 * 1.5) as i32).min(255);
                b = ((new_color[2] as i32 as f64 * 1.5) as i32).min(255);
            }
        }
    }
    if n.shimmer > 0f32 {
        let k = 1f32 - n.shimmer;
        r = (r as f32 * k) as u8 as i32;
        g = (g as f32 * k) as u8 as i32;
        b = (b as f32 * k) as u8 as i32;
        a = (a as f32 * k) as u8 as i32;
    }
    bytes([clamp(r), clamp(g), clamp(b), clamp(a)])
}

/// `NPC.GetColor(newColor)` for the generic case: the NPC's own `color` applied to the light. Type 1 (the blue slime)
/// multiplies the three channels instead of adding to them.
pub fn get_color(n: &NpcDraw, new_color: Rgba) -> Rgba {
    let c = n.color;
    let (mut r, mut g, mut b) = if n.npc_type == 1 {
        (
            (c[0] as i32 * new_color[0] as i32) / 255,
            (c[1] as i32 * new_color[1] as i32) / 255,
            (c[2] as i32 * new_color[2] as i32) / 255,
        )
    } else {
        (
            c[0] as i32 - (255 - new_color[0] as i32),
            c[1] as i32 - (255 - new_color[1] as i32),
            c[2] as i32 - (255 - new_color[2] as i32),
        )
    };
    let mut a = c[3] as i32 - (255 - new_color[3] as i32);
    r = clamp(r);
    g = clamp(g);
    b = clamp(b);
    a = clamp(a);
    if n.shimmer > 0f32 {
        let k = 1f32 - n.shimmer;
        r = (r as f32 * k) as u8 as i32;
        g = (g as f32 * k) as u8 as i32;
        b = (b as f32 * k) as u8 as i32;
        a = (a as f32 * k) as u8 as i32;
    }
    bytes([clamp(r), clamp(g), clamp(b), clamp(a)])
}

fn clamp(v: i32) -> i32 {
    v.clamp(0, 255)
}

fn bytes(c: [i32; 4]) -> Rgba {
    [c[0] as u8, c[1] as u8, c[2] as u8, c[3] as u8]
}

/// One sprite of the generic draw: the source rectangle at `pos` (where the origin lands), scaled, with the colour as
/// unpremultiplied bytes converted to 0..1 (the same convention as the gore draw).
pub fn sprite(
    tex: TextureId,
    src: [f32; 4],
    pos: [f32; 2],
    color: Rgba,
    rot: f32,
    origin: [f32; 2],
    scale: f32,
    flip_x: bool,
) -> Sprite {
    Sprite {
        texture: tex,
        src,
        dst: [pos[0], pos[1], src[2] * scale, src[3] * scale],
        color: [
            color[0] as f32 / 255f32,
            color[1] as f32 / 255f32,
            color[2] as f32 / 255f32,
            color[3] as f32 / 255f32,
        ],
        corners: None,
        rot,
        origin,
        flip_x,
        flip_y: false,
        blend: Blend::Alpha,
        shader: trs_render::ShaderId::NONE,
        params: [0.0; 8],
        dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point,
    }
}

/// What vanilla's per-type offset switch reads (Main.cs 23237-23370): the NPC's `scale`, `ai[2]` (469), `ai[3]` and
/// `frame.Y` in pixels (694), `localAI[0]` (357) and `direction` (694).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OffsetInput {
    pub npc_type: i32,
    pub ai2: f32,
    pub ai3: f32,
    pub local_ai0: f32,
    pub frame_y: i32,
    pub direction: i32,
    /// `wet` (626, 627, 692).
    pub wet: bool,
}

/// `num45`, `num46` and `num47` of `DrawNPCDirect` (Main.cs 23237-23370), with `num47` starting from `NPCAddHeight` (`add_height`,
/// see [`npc_add_height`]).
pub fn type_offsets(o: &OffsetInput, add_height: f32, scale: f32) -> [f32; 3] {
    let t = o.npc_type;
    let mut num45 = 0f32;
    let mut num46 = 0f32;
    let mut num47 = add_height;
    if t == 108 || t == 124 || t == 625 {
        num46 = 2f32;
    } else if t == 357 {
        num46 = o.local_ai0;
    } else if t == 467 {
        num46 = 7f32;
    } else if t == 537 {
        num46 = 2f32;
    } else if t == 581 {
        num46 = -6f32;
    } else if t == 490 {
        num46 = 4f32;
    } else if t == 484 {
        num46 = 2f32;
    } else if t == 483 {
        num46 = 14f32;
    } else if t == 477 {
        num47 = 22f32;
    } else if t == 478 || t == 606 || t == 612 || t == 613 {
        num46 -= 2f32;
    } else if t == 469 && o.ai2 == 1f32 {
        num46 = 14f32;
    } else {
        match t {
            262 => num47 += 26f32,
            264 => num47 += 2f32,
            266 => num47 += 50f32 * scale,
            268 => num47 += 16f32,
            288 => num47 += 6f32,
            694 => {
                num45 += o.direction as f32;
                num46 -= 2f32;
                if o.ai3 == 3f32 {
                    num45 += 4f32;
                    num46 += 16f32;
                } else if o.ai3 == 4f32 {
                    let num48 = o.frame_y as f32 / 40f32;
                    let num49 = 17f32;
                    let num50 = 1f32 - 0f32.max(1f32.min(num48 / num49));
                    num45 += (4f32 * num50) as i32 as f32;
                    num46 += (16f32 * num50) as i32 as f32;
                }
            }
            626 | 627 => num46 = if o.wet { -2f32 } else { 2f32 },
            692 => num46 = if o.wet { 6f32 } else { 10f32 },
            688 => num46 += 10f32,
            _ => {}
        }
    }
    [num45, num46, num47]
}

/// `halfSize` of `DrawNPCDirect` (Main.cs 23240 and the switch after it): half the sheet's width and half a frame's height,
/// with the per-type changes (4, 125, 126; 626, 627 while `wet`: half the `frame` rectangle, 4 px up; 63, 64, 103; 69; 262; 264).
pub fn half_size(npc_type: i32, tex_size: (i32, i32), frame: [i32; 4], wet: bool) -> [f32; 2] {
    let frames = frame_count(npc_type).max(1);
    let mut half = [(tex_size.0 / 2) as f32, ((tex_size.1 / frames) / 2) as f32];
    match npc_type {
        626 | 627 if wet => half = [frame[2] as f32 * 0.5f32 + 0f32, frame[3] as f32 * 0.5f32 + -4f32],
        4 | 125 | 126 => half = [55f32, 107f32],
        63 | 64 | 103 => half[1] += 4f32,
        69 => half[1] += 8f32,
        262 => half[1] = 77f32,
        264 => half[1] = 21f32,
        _ => {}
    }
    half
}

/// `Main.NPCAddHeight(theNPC)` (pristine Main.cs 22227-22413), the per-type height offset of the NPC draw (`num47`),
/// times the scale. `town_ai5` is `townNPC && ai[0] == 5` and `town_slime` is `NPCID.Sets.IsTownSlime[type]`: the
/// two town-NPC inputs of the tail (the snapshot has no town state yet).
pub fn npc_add_height(t: i32, scale: f32, town_ai5: bool, town_slime: bool) -> f32 {
    let mut num = 0f32;
    if t == 125 {
        num = 30f32;
    } else if t == 54 {
        num = 2f32;
    } else if t == 205 {
        num = 8f32;
    } else if t == 182 {
        num = 24f32;
    } else if t == 178 {
        num = 2f32;
    } else if t == 126 {
        num = 30f32;
    } else if t == 6 || t == 173 {
        num = 26f32;
    } else if t == 94 {
        num = 14f32;
    } else if t == 7 || t == 8 || t == 9 {
        num = 13f32;
    } else if t == 98 || t == 99 || t == 100 {
        num = 13f32;
    } else if t == 95 || t == 96 || t == 97 {
        num = 13f32;
    } else if t == 10 || t == 11 || t == 12 {
        num = 8f32;
    } else if t == 13 || t == 14 || t == 15 {
        num = 26f32;
    } else if t == 175 {
        num = 4f32;
    } else if t == 520 {
        num = 2f32;
    } else if t >= 412 && t <= 414 {
        num = 18f32;
    } else if t == 48 {
        num = 32f32;
    } else if t == 49 || t == 51 {
        num = 4f32;
    } else if t == 60 {
        num = 10f32;
    } else if t == 62 || t == 66 || t == 156 {
        num = 14f32;
    } else if t == 63 || t == 64 || t == 103 {
        num = 4f32;
    } else if t == 65 {
        num = 5f32;
    } else if t == 69 {
        num = 4f32;
    } else if t == 70 {
        num = -4f32;
    } else if t == 72 {
        num = -2f32;
    } else if t == 83 || t == 84 {
        num = 20f32;
    } else if t == 150 || t == 151 || t == 158 {
        num = 10f32;
    } else if t == 152 {
        num = 6f32;
    } else if t == 153 || t == 154 {
        num = 2f32;
    } else if t == 165 || t == 237 || t == 238 || t == 240 || t == 531 {
        num = 10f32;
    } else if t == 39 || t == 40 || t == 41 {
        num = 26f32;
    } else if t >= 87 && t <= 92 {
        num = 56f32;
    } else if t >= 134 && t <= 136 {
        num = 30f32;
    } else if t == 169 {
        num = 8f32;
    } else if t == 174 {
        num = 6f32;
    } else if t == 369 {
        num = 2f32;
    } else if t == 376 {
        num = 6f32;
    } else if t == 579 {
        num = -2f32;
    } else if t == 613 || t == 612 {
        num = 2f32;
    }
    match t {
        269 | 270 | 271 | 274 | 277 => num -= 2f32,
        _ => {}
    }
    if town_ai5 {
        num -= 4f32;
        if t == 124 {
            num -= 2f32;
        }
        if t == 637 || t == 656 || town_slime {
            num -= 10f32;
        }
    }
    if t == 671 || t == 672 || t == 673 || t == 674 || t == 675 {
        num += 10f32;
    }
    num * scale
}

/// The Deerclops (668) state its draw reads beyond [`NpcDraw`] (plan 69, 7c part 3 step 5). `frame_index` is `frame.Y`, the
/// index the simulation keeps (`frame_sim`); `ai0`, `ai1` and `local_ai3` are the NPC's fields; `global_time` is
/// `Main.GlobalTimeWrappedHourly` (the glow's clock, wrapped at 3600 s by the caller).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeerclopsState {
    pub frame_index: i32,
    pub ai0: f32,
    pub ai1: f32,
    pub local_ai3: f32,
    pub global_time: f32,
}

const COLOR_WHITE: Rgba = [255, 255, 255, 255];
const COLOR_TRANSPARENT: Rgba = [0, 0, 0, 0];

fn to_c(c: Rgba) -> Color {
    Color::new(c[0], c[1], c[2], c[3])
}

fn from_c(c: Color) -> Rgba {
    [c.r, c.g, c.b, c.a]
}

/// `Color * float` (XNA), as `dust_draw::mul`.
pub(crate) fn cmul(c: Rgba, s: f32) -> Rgba {
    from_c(dust_draw::mul(to_c(c), s))
}

/// `Color.Lerp(a, b, amount)` (XNA), as `dust_draw::lerp`.
pub(crate) fn clerp(a: Rgba, b: Rgba, amount: f32) -> Rgba {
    from_c(dust_draw::lerp(to_c(a), to_c(b), amount))
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` with the default `clamped: true`.
pub(crate) fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = ((v - from_min) / (from_max - from_min)).clamp(0.0, 1.0);
    to_min + (to_max - to_min) * t
}

/// `Utils.WrappedLerp(value1, value2, percent)` (pristine Utils.cs 305): a lerp that goes up and back down.
pub(crate) fn wrapped_lerp(value1: f32, value2: f32, percent: f32) -> f32 {
    let mut num = percent * 2f32;
    if num > 1f32 {
        num = 2f32 - num;
    }
    value1 + (value2 - value1) * num
}

/// `Vector2(x, y).RotatedBy(angle)` (pristine Utils.cs 1752).
fn rotated(x: f32, y: f32, angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [x * c - y * s, x * s + y * c]
}

/// `Main.DrawNPCDirect_Deerclops` (pristine Main.cs 26736-26822): the hit glow (`localAI[3]`), the attack's dark
/// echoes (`ai[0]` 7 and 8) and the main sprite. The source is the 5x5 grid cell `frame.Y` (`Frame(5, 5, Y / 5, Y % 5,
/// 2, 2)`), so the cell is 2 pixels larger than the grid cell in each direction, as in vanilla.
///
/// `tex` is `Images/NPC_668` and `glow_tex` is `Images/Extra_245` (drawn only while `localAI[3] > 0`).
pub fn deerclops_draw(
    n: &NpcDraw,
    st: &DeerclopsState,
    tex: TextureId,
    tex_size: (i32, i32),
    glow_tex: TextureId,
    out: &mut Vec<Sprite>,
) {
    let (tw, th) = tex_size;
    let (cell_w, cell_h) = (tw / 5, th / 5);
    let rect = [
        cell_w * (st.frame_index / 5),
        cell_h * (st.frame_index % 5),
        cell_w + 2,
        cell_h + 2,
    ];
    let src = [rect[0] as f32, rect[1] as f32, rect[2] as f32, rect[3] as f32];
    // origin = Size() * (0.5, 1); origin.Y -= 4; X is 106 for spriteDirection 1, else Width - 106.
    let origin = [
        if n.sprite_direction == 1 {
            106f32
        } else {
            (rect[2] - 106) as f32
        },
        rect[3] as f32 * 1f32 - 4f32,
    ];
    // vector = Bottom - screenPos; Bottom = (position.X + width / 2f, position.Y + height).
    let bottom = [
        n.position[0] + n.width as f32 / 2f32,
        n.position[1] + n.height as f32,
    ];
    let vector = [bottom[0] - n.screen[0], bottom[1] - n.screen[1]];
    // npcSpriteEffect is FlipHorizontally for spriteDirection 1; the draw XORs it with FlipHorizontally.
    let flip = n.sprite_direction != 1;
    let rot = n.rotation;
    let scale = n.scale;
    let npc_color = n.light;
    let opacity = 1f32 - n.alpha as f32 / 255f32;

    let mut value2 = COLOR_WHITE;
    let mut amount2 = 0f32;
    let mut num2 = 0i32;
    let mut num3 = 0f32;
    let mut num4 = 0f32;
    let num5 = 10f32;
    let mut color = npc_color;
    if st.local_ai3 > 0f32 {
        let num6 = st.local_ai3 / 36f32;
        num2 = 2;
        num3 = num6 * num6;
        num4 = 20f32;
        value2 = cmul([80, 0, 0, 255], 0.5);
        amount2 = 1f32;
        color = clerp(COLOR_TRANSPARENT, color, 1f32 - num6 * num6);
    }
    for i in 0..num2 {
        let mut value3 = npc_color;
        value3 = clerp(value3, value2, 0f32);
        value3 = get_alpha(n, value3);
        value3 = clerp(value3, value2, amount2);
        value3 = cmul(value3, 1f32 - num3 * 0.5);
        let angle =
            i as f32 * (std::f32::consts::PI * 2f32) / num2 as f32 + st.global_time * num5;
        let off = rotated(0f32, 1f32, angle);
        let p = [
            vector[0] + off[0] * num3 * num4,
            vector[1] + off[1] * num3 * num4,
        ];
        out.push(sprite(tex, src, p, value3, rot, origin, scale, flip));
    }

    let mut color2 = get_alpha(n, color);
    let value4: Rgba = [50, 0, 160, 255];
    let mut num7 = 0f32;
    if st.local_ai3 > 0f32 {
        let amount3 = remap(st.local_ai3, 0f32, 20f32, 0f32, 1f32);
        color2 = clerp(color2, value4, amount3);
    }
    if st.ai0 == 7f32 || st.ai0 == 8f32 {
        num7 = remap(st.ai1, 20f32, 60f32, 0f32, 2f32);
        if num7 > 1f32 {
            num7 = 2f32 - num7;
        }
        color2 = clerp(color2, value4, num7);
        color2 = cmul(color2, 1f32 - num7);
        let num8 = 5f32;
        for j in 0..5 {
            let jf = j as f32;
            let num9 = num7 * num7;
            let num10 = 80f32 * num9;
            let num11 = 80f32 * num9 + (30 * j) as f32 * num9;
            let a4 = jf * (std::f32::consts::PI * 2f32) / num8 + st.global_time * 6f32;
            let a5 = jf * (std::f32::consts::PI * 2f32) / num8
                + st.global_time * 3f32 * (jf * 0.5f32);
            let v4 = rotated(1f32, 0f32, a4);
            let v5 = rotated(1f32, 0f32, a5);
            let p = [
                vector[0] + v4[0] * num10 + v5[0] * num11,
                vector[1] + v4[1] * num10 + v5[1] * num11,
            ];
            out.push(sprite(tex, src, p, cmul(color2, 0.5), rot, origin, scale, flip));
        }
    }
    out.push(sprite(tex, src, vector, color2, rot, origin, scale, flip));

    if st.local_ai3 > 0f32 {
        let num12 = remap(st.local_ai3, 0f32, 20f32, 0f32, 1f32);
        // Color(255, 30, 30, 66) * Opacity * num12 * 0.25 * (1 - num7), each product truncated in turn.
        let mut color3 = cmul([255, 30, 30, 66], opacity);
        color3 = cmul(color3, num12);
        color3 = cmul(color3, 0.25f32);
        color3 = cmul(color3, 1f32 - num7);
        for k in 0..num2 {
            let angle = k as f32 * (std::f32::consts::PI * 2f32) / num2 as f32 + st.global_time * num5;
            let off = rotated(0f32, 1f32, angle);
            let p = [
                vector[0] + off[0] * num3 * 4f32,
                vector[1] + off[1] * num3 * 4f32,
            ];
            out.push(sprite(glow_tex, src, p, color3, rot, origin, scale, flip));
        }
    }
}

/// `Main.DrawNPCDirect_DeerclopsLeg` (pristine Main.cs 26823-26830). No caller in pristine: the leg is never drawn
/// through this path, so this is kept for completeness and has no visible effect. The full texture, the origin is
/// `halfSize` and the flip is the caller's `spriteEffects` (not XORed).
pub fn deerclops_leg(
    n: &NpcDraw,
    tex: TextureId,
    tex_size: (i32, i32),
    half: [f32; 2],
    out: &mut Vec<Sprite>,
) {
    let (tw, th) = tex_size;
    let frames = frame_count(n.npc_type).max(1);
    let x = n.position[0] - n.screen[0] + (n.width / 2) as f32 - tw as f32 * n.scale / 2f32
        + half[0] * n.scale;
    let y = n.position[1] - n.screen[1] + n.height as f32 - th as f32 * n.scale / frames as f32
        + 4f32
        + half[1] * n.scale
        + n.gfx_offset_y;
    let src = [0f32, 0f32, tw as f32, th as f32];
    let color = get_alpha(n, n.light);
    out.push(sprite(
        tex,
        src,
        [x, y],
        color,
        n.rotation,
        half,
        n.scale,
        n.sprite_direction == 1,
    ));
}

/// `Main.hslToRgb(hue, saturation, luminosity)` with alpha 255 (pristine Main.cs 48995-49050). Bytes are rounded with
/// `Math.Round` (ties to even), as vanilla does.
pub fn hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32) -> Rgba {
    // plan 69, 7g4 s3: vanilla's `(byte)Math.Round(x)` keeps a value above 255 at 255 and wraps a negative one mod 256 (the
    // RainbowRod strips of 79, 480 vertices: the blue channel of a negative hue; the strip check).
    fn round_even(v: f64) -> u8 {
        let r = v.round_ties_even();
        if r < 0.0 {
            ((r as i64) & 0xff) as u8
        } else {
            r.min(255.0) as u8
        }
    }
    fn hue2rgb(mut c: f64, t1: f64, t2: f64) -> f64 {
        if c < 0.0 {
            c += 1.0;
        }
        if c > 1.0 {
            c -= 1.0;
        }
        if 6.0 * c < 1.0 {
            return t1 + (t2 - t1) * 6.0 * c;
        }
        if 2.0 * c < 1.0 {
            return t2;
        }
        if 3.0 * c < 2.0 {
            return t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0;
        }
        t1
    }
    let l = luminosity as f64;
    if saturation == 0f32 {
        let v = round_even(l * 255.0);
        return [v, v, v, 255];
    }
    let num = hue as f64;
    let s = saturation as f64;
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let t = 2.0 * l - q;
    let c = hue2rgb(num + 1.0 / 3.0, t, q);
    let c2 = hue2rgb(num, t, q);
    let c3 = hue2rgb(num - 1.0 / 3.0, t, q);
    [round_even(c * 255.0), round_even(c2 * 255.0), round_even(c3 * 255.0), 255]
}

/// What `DrawNPCDirect_Faeling` (pristine Main.cs 26831-26880) reads beyond the generic [`NpcDraw`] fields: the NPC's
/// `whoAmI` (its slot), `Main.timeForVisualEffects` (`time`) and `oldPos` (the trail, `trail`, newest first; the length
/// is `TrailCacheLength[677]`, 60). The frame index is `frame.Y` (the cell row, not pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct FaelingState {
    pub who_am_i: i32,
    pub frame_index: i32,
    pub time: f64,
    pub trail: Vec<[f32; 2]>,
}

/// `Main.DrawNPCDirect_Faeling` (pristine Main.cs 26831-26880): a 4x5 sheet (`Images/NPC_677`, 22x22 cells). The trail
/// of 17 spinning sprites (`oldPos` from `Length - 6` down to 5, every 3rd entry), the body, a half-alpha glow of the
/// cell row `frame.Y`, and two pulsing glows (cells (3, whoAmI % 5) and (3, 1)) drawn with no flip. The body's colour is
/// an hsl hue that moves with the time and the slot, not with the lighting.
pub fn faeling_draw(n: &NpcDraw, st: &FaelingState, tex: TextureId, tex_size: (i32, i32), out: &mut Vec<Sprite>) {
    let (tw, th) = tex_size;
    let (hf, vf) = (4i32, 5i32);
    let (cw, ch) = (tw / hf, th / vf);
    let cell = |x: i32, y: i32| -> [f32; 4] {
        [(cw * x) as f32, (ch * y) as f32, cw as f32, ch as f32]
    };
    let flip = n.sprite_direction == 1;
    let rot = n.rotation;
    let scale = n.scale;
    // vector = Center - screenPos; Center = position + (width, height) / 2.
    let center = [
        n.position[0] + n.width as f32 / 2f32,
        n.position[1] + n.height as f32 / 2f32,
    ];
    let vector = [center[0] - n.screen[0], center[1] - n.screen[1]];
    let time = st.time;
    let who = st.who_am_i;
    let num2 = ((who as f32) * 0.11f32 + (time as f32) / 360f32) % 1f32;
    let mut color = hsl_to_rgb(num2, 1f32, 0.65f32);
    color[3] /= 2;
    let rectangle = cell(0, st.frame_index);
    let origin = [rectangle[2] / 2f32, rectangle[3] / 2f32];
    let value2 = cell(2, 0);
    let color2: Rgba = [255, 255, 255, 0];
    let num3 = st.trail.len() as i32;
    let num4 = num3 - 1 - 5;
    let num5 = 5i32;
    let num6 = 3i32;
    let mut num7 = 32f32;
    let mut num8 = 16f32;
    let from_max = (32f32 * 32f32 + 16f32 * 16f32).sqrt();
    let mut num9 = if num4 >= 0 && (num4 as usize) < st.trail.len() {
        let d = st.trail[num4 as usize];
        let dx = d[0] - n.position[0];
        let dy = d[1] - n.position[1];
        remap((dx * dx + dy * dy).sqrt(), 0f32, from_max, 0f32, 100f32)
    } else {
        0f32
    };
    num9 = ((num9 as i32) / 5) as f32;
    num9 *= 5f32;
    num9 /= 100f32;
    num8 *= num9;
    num7 *= num9;
    let num10 = 9f64;
    let num11 = 0.5f32;
    let num12 = std::f32::consts::PI;
    let mut num13 = num4;
    while num13 >= num5 {
        let old = st.trail[num13 as usize];
        let v2 = [old[0] - n.position[0], old[1] - n.position[1]];
        let num14 = remap(num13 as f32, 0f32, num3 as f32, 1f32, 0f32);
        let num15 = 1f32 - num14;
        let sin_arg = (who as f32 / 17f32) as f64
            + time / num10
            + (num14 * 2f32 * (std::f32::consts::PI * 2f32)) as f64;
        let sp = [(sin_arg.sin() as f32) * num8 * num15, -num7 * num15];
        let spun = rotated(sp[0], sp[1], num12);
        let v = [v2[0] + spun[0], v2[1] + spun[1]];
        let color3h = hsl_to_rgb((num2 + num15 * num11) % 1f32, 1f32, 0.5f32);
        let color3: Rgba = [color3h[0], color3h[1], color3h[2], 0];
        let c = cmul(cmul(color3, num14), 0.16f32);
        let trail_scale = scale * remap(num14 * num14, 0f32, 1f32, 0f32, 2.5f32);
        out.push(sprite(
            tex,
            value2,
            [vector[0] + v[0], vector[1] + v[1]],
            c,
            rot,
            origin,
            trail_scale,
            flip,
        ));
        num13 -= num6;
    }
    out.push(sprite(tex, value2, vector, color2, rot, origin, scale, flip));
    // The half-alpha cell row (1, frame.Y): white at alpha 127.
    out.push(sprite(
        tex,
        cell(1, st.frame_index),
        vector,
        [255, 255, 255, 127],
        rot,
        origin,
        scale,
        flip,
    ));
    out.push(sprite(tex, rectangle, vector, color, rot, origin, scale, flip));
    let num16 = (((time / 60.0).sin() as f32) * 0.3f32 + 0.3f32).clamp(0f32, 1f32);
    let num17 = 0.8f32 + ((time / 15.0 * 6.2831854820251465f64).sin() as f32) * 0.3f32;
    let lerped = clerp(color, COLOR_WHITE_ALPHA0, 0.5f32);
    let color4 = cmul(lerped, num16);
    let value4 = cell(3, who % vf);
    out.push(sprite(tex, value4, vector, color4, rot, origin, scale * num17, false));
    let value5 = cell(3, 1);
    let color5 = cmul(lerped, num16);
    out.push(sprite(tex, value5, vector, color5, rot, origin, scale * num17, false));
}

/// `Color(255, 255, 255, 0)`: the colour `Color.Lerp` moves the Faeling's body colour toward.
const COLOR_WHITE_ALPHA0: Rgba = [255, 255, 255, 0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_frames_follow_vanillas_draw_animations() {
        // An item without an animation: the whole sheet.
        assert_eq!(item_draw_frame(30, (24, 24), 99), [0.0, 0.0, 24.0, 24.0]);
        // 75 (Fallen Star): 8 cells, 5 ticks each, ping-pong (cells 0..7 then 6..1); the cell is two pixels short.
        assert_eq!(item_draw_frame(75, (22, 192), 0), [0.0, 0.0, 22.0, 22.0]);
        assert_eq!(item_draw_frame(75, (22, 192), 5 * 7), [0.0, 168.0, 22.0, 22.0]);
        assert_eq!(item_draw_frame(75, (22, 192), 5 * 8), [0.0, 144.0, 22.0, 22.0]);
        assert_eq!(item_draw_frame(75, (22, 192), 5 * 14), [0.0, 0.0, 22.0, 22.0]);
        // Food (353): three cells, never advancing.
        assert_eq!(item_draw_frame(353, (30, 90), 1_000_000), [0.0, 0.0, 30.0, 28.0]);
    }

    #[test]
    fn get_alpha_floors_the_colour_of_types_254_to_261() {
        // NPC.cs 94940-94946: blue 255, red at least 100, green at least 150 (the probe's record: 254 gives 100, 150, 255).
        let mut n = slime(0, [0, 0, 0, 0]);
        n.npc_type = 254;
        n.light = [0, 0, 0, 255];
        assert_eq!(get_alpha(&n, n.light), [100, 150, 255, 255]);
        n.npc_type = 1;
        assert_eq!(get_alpha(&n, n.light), [0, 0, 0, 255]);
    }

    fn slime(alpha: i32, color: Rgba) -> NpcDraw {
        NpcDraw {
            dummy: false,
            npc_type: 1,
            position: [100.0, 200.0],
            width: 20,
            height: 16,
            scale: 1.0,
            rotation: 0.0,
            sprite_direction: 1,
            gfx_offset_y: 0.0,
            alpha,
            color,
            frame: [0, 0, 32, 52],
            light: [255, 255, 255, 255],
            shimmer: 0.0,
            num45: 0.0,
            num46: 0.0,
            num47: 0.0,
            screen: [90.0, 190.0],
            ai0: 0.0,
            ai1: 0.0,
            ai3: 0.0,
            visual_time: 0.0,
            wet: false,
            ai2: 0.0,
            local_ai: [0.0; 4],
            velocity: [0.0; 2],
            global_time: 0.0,
        }
    }

    #[test]
    fn generic_draw_places_the_origin_as_vanilla_does() {
        // Texture 32x52 with one frame (blue slime's count is 2 in vanilla: this test uses the count from the table).
        let n = slime(0, [0, 0, 0, 0]);
        let mut out = Vec::new();
        generic_draw(&n, TextureId(7), (32, 52), &mut out);
        assert_eq!(out.len(), 1, "no second draw when color is default");
        let s = out[0];
        assert!(s.flip_x, "spriteDirection 1 flips");
        assert_eq!(s.src, [0.0, 0.0, 32.0, 52.0]);
        assert_eq!(s.origin[0], 16.0);
    }

    #[test]
    fn a_set_color_adds_the_second_draw_and_alpha_fades_the_light() {
        let n = slime(255, [10, 20, 30, 255]);
        assert_eq!(
            get_alpha(&n, [200, 200, 200, 255]),
            [0, 0, 0, 0],
            "alpha 255 is invisible"
        );
        let mut out = Vec::new();
        generic_draw(&n, TextureId(7), (32, 52), &mut out);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn add_height_follows_the_table_and_the_scale() {
        assert_eq!(npc_add_height(169, 1.0, false, false), 8.0);
        assert_eq!(npc_add_height(125, 2.0, false, false), 60.0);
        assert_eq!(
            npc_add_height(1, 1.0, false, false),
            0.0,
            "not in the table"
        );
        assert_eq!(
            npc_add_height(269, 1.0, false, false),
            -2.0,
            "the switch's -2"
        );
    }

    #[test]
    fn type_one_tints_by_multiplication() {
        let n = slime(0, [128, 255, 0, 255]);
        assert_eq!(get_color(&n, [255, 128, 255, 255]), [128, 128, 0, 255]);
    }
}

#[cfg(test)]
mod deerclops_tests {
    use super::*;

    fn deer(dir: i32) -> NpcDraw {
        NpcDraw {
            dummy: false,
            npc_type: 668,
            position: [6592.0, 4800.0],
            width: 60,
            height: 154,
            scale: 1.0,
            rotation: 0.0,
            sprite_direction: dir,
            gfx_offset_y: 0.0,
            alpha: 0,
            color: [0, 0, 0, 0],
            frame: [0, 0, 1090, 150],
            light: [0, 0, 0, 255],
            shimmer: 0.0,
            num45: 0.0,
            num46: 0.0,
            num47: 0.0,
            screen: [6000.0, 4500.0],
            ai0: 0.0,
            ai1: 0.0,
            ai3: 0.0,
            visual_time: 0.0,
            wet: false,
            ai2: 0.0,
            local_ai: [0.0; 4],
            velocity: [0.0; 2],
            global_time: 0.0,
        }
    }

    fn idle() -> DeerclopsState {
        DeerclopsState { frame_index: 0, ai0: 0.0, ai1: 0.0, local_ai3: 0.0, global_time: 0.0 }
    }

    #[test]
    fn idle_facing_left_matches_the_recorded_668_draw() {
        // The record (7c part 3 step 5, probe7c3 run 5): src 0,0,220,242; dst 622,454; origin 114,238; flipped.
        let mut out = Vec::new();
        deerclops_draw(&deer(-1), &idle(), TextureId(668), (1090, 1200), TextureId(245), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].src, [0.0, 0.0, 220.0, 242.0]);
        assert_eq!(out[0].dst[0..2], [622.0, 454.0]);
        assert_eq!(out[0].origin, [114.0, 238.0]);
        assert!(out[0].flip_x);
    }

    #[test]
    fn facing_right_is_not_flipped_and_the_origin_moves_to_106() {
        let mut out = Vec::new();
        deerclops_draw(&deer(1), &idle(), TextureId(668), (1090, 1200), TextureId(245), &mut out);
        assert_eq!(out[0].origin, [106.0, 238.0]);
        assert!(!out[0].flip_x);
    }

    #[test]
    fn frame_index_selects_the_grid_cell() {
        // frame.Y 7: column 7 / 5 = 1 (x = 218), row 7 % 5 = 2 (y = 480).
        let st = DeerclopsState { frame_index: 7, ..idle() };
        let mut out = Vec::new();
        deerclops_draw(&deer(-1), &st, TextureId(668), (1090, 1200), TextureId(245), &mut out);
        assert_eq!(out[0].src, [218.0, 480.0, 220.0, 242.0]);
    }

    #[test]
    fn hit_glow_adds_two_echoes_and_two_glow_sprites() {
        let st = DeerclopsState { local_ai3: 10.0, ..idle() };
        let mut out = Vec::new();
        deerclops_draw(&deer(-1), &st, TextureId(668), (1090, 1200), TextureId(245), &mut out);
        // 2 echoes, the main sprite, 2 glow sprites from Extra_245.
        assert_eq!(out.len(), 5);
    }

    #[test]
    fn attack_echoes_add_five_sprites() {
        let st = DeerclopsState { ai0: 7.0, ai1: 40.0, ..idle() };
        let mut out = Vec::new();
        deerclops_draw(&deer(-1), &st, TextureId(668), (1090, 1200), TextureId(245), &mut out);
        assert_eq!(out.len(), 6);
    }
}

#[cfg(test)]
mod get_alpha_tests {
    use super::*;

    fn of(npc_type: i32, alpha: i32, ai3: f32, frame_y: i32) -> NpcDraw {
        NpcDraw {
            dummy: false,
            npc_type,
            position: [0.0, 0.0],
            width: 10,
            height: 10,
            scale: 1.0,
            rotation: 0.0,
            sprite_direction: 1,
            gfx_offset_y: 0.0,
            alpha,
            color: [0, 0, 0, 0],
            frame: [0, frame_y, 10, 10],
            light: [0, 0, 0, 255],
            shimmer: 0.0,
            num45: 0.0,
            num46: 0.0,
            num47: 0.0,
            screen: [0.0, 0.0],
            ai0: 0.0,
            ai1: 0.0,
            ai3,
            visual_time: 0.0,
            wet: false,
            ai2: 0.0,
            local_ai: [0.0; 4],
            velocity: [0.0; 2],
            global_time: 0.0,
        }
    }

    #[test]
    fn fixed_colours_ignore_the_light() {
        let c = [90, 120, 30, 200];
        assert_eq!(get_alpha(&of(402, 0, 0.0, 0), c), [255, 255, 255, 255]);
        assert_eq!(get_alpha(&of(484, 0, 0.0, 0), c), [250, 250, 250, 200]);
        assert_eq!(get_alpha(&of(30, 0, 0.0, 0), c), [250, 250, 250, 100]);
        assert_eq!(get_alpha(&of(665, 0, 0.0, 0), c), [250, 250, 250, 100]);
        assert_eq!(get_alpha(&of(25, 0, 0.0, 0), c), [200, 200, 200, 0]);
        assert_eq!(get_alpha(&of(59, 77, 0.0, 0), c), [200, 200, 200, 0]);
        assert_eq!(get_alpha(&of(60, 0, 0.0, 0), c), [200, 200, 200, 0]);
    }

    #[test]
    fn type_681_lerps_to_white_then_scales_by_opacity() {
        // Lerp(c, White, 0.4) with c = (100, 0, 0, 255), then * Opacity (alpha 51: 0.8): R = 0.4*155 + 100*... by hand:
        // (100 + 155 * 0.4) = 162 -> 162 * 0.8 = 129.6 -> 129; G = 0 + 255 * 0.4 = 102 -> 81.6 -> 81.
        let out = get_alpha(&of(681, 51, 0.0, 0), [100, 0, 0, 255]);
        assert_eq!(out[0], 129);
        assert_eq!(out[1], 81);
    }

    #[test]
    fn type_694_follows_ai3() {
        let c = [40, 80, 120, 255];
        assert_eq!(get_alpha(&of(694, 0, 3.0, 0), c), c);
        assert_eq!(get_alpha(&of(694, 0, 1.0, 0), c), [255, 255, 255, 255]);
        // ai3 4: frame.Y 40 -> 1/17 of the way to white: 40 + 215/17 = 52.6 -> 52.
        let out = get_alpha(&of(694, 0, 4.0, 40), c);
        assert_eq!(out[0], 52);
        // frame.Y 680 is clamped to 1 (all white).
        assert_eq!(get_alpha(&of(694, 0, 4.0, 680), c), [255, 255, 255, 255]);
    }

    #[test]
    fn types_542_to_545_double_a_bright_enough_colour_and_keep_the_alpha() {
        // The light (100, 20, 10) at alpha 0: sum 130 >= 60, so it doubles: (200, 40, 20, 255).
        let out = get_alpha(&of(543, 0, 0.0, 0), [100, 20, 10, 255]);
        assert_eq!(out, [200, 40, 20, 255]);
        // Dark light: sum 15 < 60, no doubling.
        let dark = get_alpha(&of(543, 0, 0.0, 0), [10, 3, 2, 255]);
        assert_eq!(dark, [10, 3, 2, 255]);
        // Doubling clamps at 255.
        assert_eq!(get_alpha(&of(544, 0, 0.0, 0), [200, 100, 10, 255])[0], 255);
        // Other types are not doubled.
        assert_eq!(get_alpha(&of(541, 0, 0.0, 0), [100, 20, 10, 255]), [100, 20, 10, 255]);
    }
}

/// 516's trail before the body (Main.cs 25582-25603): `oldPos` 6 to 0, its own sheet at the cell `(frame - 4 - k) mod 4`, white
/// times `(10 - k) / 20` faded to transparent by `k / 6`, scale `Lerp(0.35, 1.2, (10 - k) / 10)`, placed from the bottom without
/// `num45`, `num46` and `gfxOffY`. `trail` is `oldPos`, newest first. Nothing for other types.
pub fn solar_flare_trail(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), trail: &[[f32; 2]], out: &mut Vec<Sprite>) {
    if n.npc_type != 516 {
        return;
    }
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let frames = frame_count(n.npc_type).max(1);
    let num217 = tex_size.1 / frames;
    if num217 <= 0 {
        return;
    }
    let num218 = n.frame[1] / num217;
    for k in (0..=6usize).rev() {
        let Some(old) = trail.get(k) else { continue };
        let v = (255 * (10 - k as i32) / 20) as u8;
        let white6 = clerp([v, v, v, v], [0, 0, 0, 0], k as f32 / 6f32);
        let mut num220 = (num218 - 4 - k as i32) % 4;
        if num220 < 0 {
            num220 += 4;
        }
        let src = [n.frame[0] as f32, (num217 * num220) as f32, n.frame[2] as f32, n.frame[3] as f32];
        let x = old[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale;
        let y = old[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47;
        let t = (10f32 - k as f32) / 10f32;
        let scale = 0.35f32 + (1.2f32 - 0.35f32) * t;
        out.push(sprite(tex, src, [x, y], white6, n.rotation, half, scale, n.sprite_direction == 1));
    }
}
