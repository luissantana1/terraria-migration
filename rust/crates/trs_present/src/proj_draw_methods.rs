//! The `Main.DrawProj_*` methods of plan 69, 7d6 (pristine Main.cs), in vanilla's order and float order:
//! * the sword swings: `DrawProj_NightsEdge` (972), `DrawProj_TrueNightsEdge` (973), `DrawProj_Excalibur` (982),
//!   `DrawProj_TrueExcalibur` (983), `DrawProj_TerraBlade2` (984), `DrawProj_TerraBlade2Shot` (985),
//!   `DrawProj_TheHorsemansBlade` (997), `DrawProj_DeadCellsFlintSlash` (1043), `DrawProj_ChlorophyteClaymoreBlade` (1126)
//!   (Main.cs 28020-28325, dispatched by the `switch (proj.type)` at 28655-28698);
//! * `DrawProj_FairyQueenLance` (919, Main.cs 36664-36705) and `DrawProj_FairyQueenRangedItemShot` (932, 36706-36733);
//! * `DrawProj_EmpressBlade` (946, 36734-36767): ported, not dispatched (the 946 branch draws its vertex strip first, 7g);
//! * `DrawProjWithStarryTrail` (38398-38507): called for 1049 (Main.cs 31604), 764, 856 and 857 (34038-34046).
//!
//! `DrawProj_LightsBane` (974, L3 part C): ported in [`lights_bane`], with the multiply batch as [`Blend::ReverseSubtract`].
//! Not here: `DrawProj_*` for 995 (`_stardewAnimation`: a shader pass, `MaskedFade`, 7g), left for the user (plan 69, 7d6 status).
//!
//! Inputs: the projectile ([`ProjDraw`]), its owner ([`ProjOwner`], the `player` of the draw), the sheets ([`ProjEnv`]),
//! `Main.screenPosition` ([`ProjDraw::screen`]), `GlobalTimeWrappedHourly` ([`ProjDraw::global_time`]) and
//! `Main.timeForVisualEffects` ([`ProjEnv::time_for_visual_effects`]); no new client clock or local-player value.

use std::f32::consts::PI;

use trs_render::{Blend, Sprite, TextureId};

use crate::npc_draw::{clerp, cmul, hsl_to_rgb, lerp_value, Rgba};
use crate::proj_draw::{opacity, ProjDraw, ProjEnv};
use crate::proj_draw_cases_a::{add, center, frame, length, lerp, light, mul, put, remap, rot_vec, sheet, sub, to_rotation, V, WHITE};
use crate::proj_draw_cases_b::pretty_star;
use crate::proj_draw_cases_c::net_i32;

type Fx = (bool, bool);
const NONE: Fx = (false, false);
type Sheet = (TextureId, (i32, i32));

const BLUE: Rgba = [0, 0, 255, 255];
const HOT_PINK: Rgba = [255, 105, 180, 255];
const OUR_FAVORITE_COLOR: Rgba = [255, 231, 69, 255];

macro_rules! need {
    ($env:expr, $name:expr) => {
        match sheet($env, $name) {
            Some(s) => s,
            None => return Err(()),
        }
    };
}

/// `Projectile.GetFairyQueenWeaponsColor` is named by the projectile's texture `Images/Projectile_<type>`.
fn projectile_sheet(p: &ProjDraw, env: &ProjEnv) -> Result<Sheet, ()> {
    Ok(need!(env, &format!("Images/Projectile_{}", p.proj_type)))
}

/// `Vector2.ToTileCoordinates()` (`(int)x >> 4`, `(int)y >> 4`), then `Lighting.GetColor` there.
fn tile_light(p: &ProjDraw, env: &ProjEnv, v: V) -> Rgba {
    light(p, env, net_i32(v[0]) >> 4, net_i32(v[1]) >> 4)
}

/// `Lighting.GetColor(...).ToVector3().Length() / (float)Math.Sqrt(3.0)` (as `proj_draw_afterimage`).
fn light_mag(c: Rgba) -> f32 {
    let v3 = [c[0] as f32 / 255f32, c[1] as f32 / 255f32, c[2] as f32 / 255f32];
    let len = ((v3[0] * v3[0] + v3[1] * v3[1] + v3[2] * v3[2]) as f64).sqrt() as f32;
    len / (3f64.sqrt() as f32)
}

/// `Utils.Remap(Lighting.GetColor(proj.Center.ToTileCoordinates()).ToVector3().Length() / sqrt3, 0.2, 1, 0, 1)`.
fn from_light(p: &ProjDraw, env: &ProjEnv) -> f32 {
    remap(light_mag(tile_light(p, env, center(p))), 0.2f32, 1f32, 0f32, 1f32)
}

/// `Rectangle.Size() / 2f` (the origin of a frame).
fn half(r: [i32; 4]) -> V {
    [r[2] as f32 / 2f32, r[3] as f32 / 2f32]
}

/// `rectangle` as a float source rectangle.
fn rf(r: [i32; 4]) -> [f32; 4] {
    [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32]
}

/// `SpriteEffects.FlipVertically` when `!(ai[0] >= 0f)`, else `None`.
fn flip_v_unless_ai0(p: &ProjDraw) -> Fx {
    (false, !(p.ai[0] >= 0f32))
}

/// `Color.A = (byte)((float)(int)A * f)`.
fn set_a(c: &mut Rgba, f: f32) {
    c[3] = (c[3] as f32 * f) as u8;
}

/// `Color.G = (byte)((float)(int)G * f)`.
fn set_g(c: &mut Rgba, f: f32) {
    c[1] = (c[1] as f32 * f) as u8;
}

/// `Color.B = (byte)((float)(int)R * f)` (the swords write the red channel's value into blue).
fn set_b_from_r(c: &mut Rgba, f: f32) {
    c[2] = (c[0] as f32 * f) as u8;
}

/// `Color.R = (byte)((float)(int)R * f)`.
fn set_r(c: &mut Rgba, f: f32) {
    c[0] = (c[0] as f32 * f) as u8;
}

/// `DrawPrettyStarSparkle` with its usual fades `(0, 0.5, 0.5, 1)`.
#[allow(clippy::too_many_arguments)]
fn sparkle(out: &mut Vec<Sprite>, e98: Sheet, p: &ProjDraw, drawpos: V, draw_color: Rgba, shine: Rgba, flare: f32, rot: f32, scale: V, fatness: V) {
    pretty_star(out, e98, opacity(p), NONE, drawpos, draw_color, shine, flare, 0f32, 0.5f32, 0.5f32, 1f32, rot, scale, fatness);
}

/// `Vector2(s, s)`.
fn sq(s: f32) -> V {
    [s, s]
}

// ---- the sword swings ----

/// `DrawProj_LightsBane` (974, Main.cs 28666 case, the body at the `DrawProj_LightsBane` method): three batches in vanilla's order.
/// The multiply batch (`_multiplyBlendState`: `ReverseSubtract`, `SourceAlpha`, `One`) draws two faded glows (`White * 0.3 * num`,
/// the scales `(1, 6)` and `(2, 2)` of `0.7 * scale`) and four white frames; the additive batch draws two magenta frames. Their
/// blends are recorded on each sprite; the quads keep the order of the batches.
fn lights_bane(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let pos = sub(center(p), p.screen);
    let rectangle = frame(size, 1, 13, 0, p.frame);
    let vector = half(rectangle);
    let vector2 = mul(sq(0.7f32), p.scale);
    let num = remap(p.frame as f32, 0f32, 3f32, 0f32, 1f32) * remap(p.frame as f32, 4f32, 12f32, 1f32, 0f32);
    let value = frame(size, 1, 13, 0, 12);
    let origin = vector;
    let glow = cmul(cmul(WHITE, 0.3f32), num);
    let scale1: V = [1f32 * vector2[0], 6f32 * vector2[1]];
    let scale2: V = [2f32 * vector2[0], 2f32 * vector2[1]];
    let multiply = Blend::ReverseSubtract;
    put_blend(out, multiply, tex, rf(value), pos, glow, p.rotation, origin, scale1);
    put_blend(out, multiply, tex, rf(value), pos, glow, p.rotation, origin, scale2);
    for _ in 0..4 {
        put_blend(out, multiply, tex, rf(rectangle), pos, WHITE, p.rotation, vector, vector2);
    }
    let magenta: Rgba = [255, 0, 255, 255];
    for _ in 0..2 {
        put_blend(out, Blend::Additive, tex, rf(rectangle), pos, magenta, p.rotation, vector, vector2);
    }
    Ok(())
}

/// [`put`] with the quad's blend set (the plain `put` is alpha).
fn put_blend(out: &mut Vec<Sprite>, blend: Blend, tex: TextureId, src: [f32; 4], pos: V, color: Rgba, rot: f32, origin: V, scale: V) {
    put(out, tex, src, pos, color, rot, origin, scale, NONE);
    if let Some(s) = out.last_mut() {
        s.blend = blend;
    }
}

/// `DrawProj_NightsEdge` (972, Main.cs 27991-28019).
fn nights_edge(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let e98 = need!(env, "Images/Extra_98");
    let vector = sub(center(p), p.screen);
    let rect = frame(size, 1, 4, 0, 0);
    let origin = half(rect);
    let num = p.scale * 1.1f32;
    let fx = flip_v_unless_ai0(p);
    let num2 = p.local_ai[0] / p.ai[1];
    let num3 = remap(num2, 0f32, 0.6f32, 0f32, 1f32) * remap(num2, 0.6f32, 1f32, 1f32, 0f32);
    let num4 = 0.975f32;
    let from = from_light(p, env);
    let color = [40u8, 20, 60, 255];
    let color2 = [80u8, 40, 180, 255];
    put(out, tex, rf(rect), vector, cmul(cmul(color, from), num3), p.rotation + p.ai[0] * (PI / 4f32) * -1f32 * (1f32 - num2), origin, sq(num * num4), fx);
    let mut color3 = cmul(WHITE, num3);
    color3 = cmul(color3, 0.5f32);
    set_a(&mut color3, 1f32 - from);
    let mut color4 = cmul(cmul(color3, from), 0.5f32);
    set_g(&mut color4, from);
    set_r(&mut color4, 0.25f32 + from * 0.75f32);
    put(out, tex, rf(rect), vector, cmul(color4, 0.15f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul([80u8, 30, 160, 255], from), num3), 0.3f32), p.rotation, origin, sq(num * 0.8f32), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color2, from), num3), 0.7f32), p.rotation, origin, sq(num * num4), fx);
    let frame3 = frame(size, 1, 4, 0, 3);
    put(out, tex, rf(frame3), vector, cmul(cmul(WHITE, 0.3f32 * num3), 1f32 - from * 0.7f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    let drawpos = add(vector, mul(mul(rot_vec(p.rotation + remap(num2, 0f32, 1f32, 0f32, PI / 2f32) * p.ai[0]), size.0 as f32 * 0.5f32 - 4f32), num));
    sparkle(out, e98, p, drawpos, cmul(cmul([255u8, 255, 255, 0], num3), 0.5f32), color2, num2, PI / 4f32, sq(2f32), sq(1f32));
    Ok(())
}

/// `DrawProj_TrueNightsEdge` (973, Main.cs 28226-28281): the trail copies (`oldPos`, `oldRot`) and the head's sparkle.
fn true_nights_edge(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let e98 = need!(env, "Images/Extra_98");
    let rect = frame(size, 1, 4, 0, 0);
    let origin = half(rect);
    let num = p.scale * 1.1f32;
    let fx = flip_v_unless_ai0(p);
    let num2 = 0.975f32;
    let from = from_light(p, env);
    let num3 = f32_min(0.15f32 + from * 0.85f32, remap(p.local_ai[0], 30f32, 96f32, 1f32, 0f32));
    let num4 = 2f32;
    let mut num5 = num4;
    while num5 >= 0f32 {
        let k = num5 as usize;
        if let Some(t) = p.trail.get(k) {
            if t.pos != [0f32, 0f32] {
                let vector = sub(center(p), mul(mul(p.velocity, 0.5f32), num5));
                let num6 = t.rot + p.ai[0] * (PI * 2f32) * 0.1f32 * (0f32 - num5);
                let position = sub(vector, p.screen);
                let num7 = 1f32 - num5 / num4;
                let num8 = opacity(p) * num7 * num7 * 0.85f32;
                let amount = opacity(p) * opacity(p);
                let color = clerp([40, 20, 60, 120], [80, 160, 50, 120], amount);
                put(out, tex, rf(rect), position, cmul(cmul(color, num3), num8), num6 + p.ai[0] * (PI / 4f32) * -1f32, origin, sq(num * num2), fx);
                let color2 = clerp([80, 40, 180, 255], [155, 255, 100, 255], amount);
                let mut color3 = cmul(WHITE, num8);
                color3 = cmul(color3, 0.5f32);
                set_a(&mut color3, 1f32 - num3);
                let mut color4 = cmul(cmul(color3, num3), 0.5f32);
                set_g(&mut color4, num3);
                set_r(&mut color4, 0.25f32 + num3 * 0.75f32);
                let num9 = 3f32;
                let mut num10 = PI * -2f32 + PI * 2f32 / num9;
                while num10 < 0f32 {
                    let num11 = remap(num10, PI * -2f32, 0f32, 0f32, 0.5f32);
                    put(out, tex, rf(rect), position, cmul(cmul(color4, 0.15f32), num11), num6 + p.ai[0] * 0.01f32 + num10, origin, sq(num), fx);
                    put(out, tex, rf(rect), position, cmul(cmul(cmul(clerp([80, 30, 160, 255], [200, 255, 0, 255], amount), from), num8), num11), num6 + num10, origin, sq(num * 0.8f32), fx);
                    put(out, tex, rf(rect), position, cmul(cmul(cmul(cmul(color2, from), num8), lerp(0.05f32, 0.4f32, from)), num11), num6 + num10, origin, sq(num * num2), fx);
                    put(out, tex, rf(frame(size, 1, 4, 0, 3)), position, cmul(cmul(cmul(WHITE, lerp(0.05f32, 0.5f32, from)), num8), num11), num6 + num10, origin, sq(num), fx);
                    num10 += PI * 2f32 / num9;
                }
                put(out, tex, rf(rect), position, cmul(color4, 0.15f32), num6 + p.ai[0] * 0.01f32, origin, sq(num), fx);
                put(out, tex, rf(rect), position, cmul(cmul(clerp([80, 30, 160, 255], [200, 255, 0, 255], amount), num3), num8), num6, origin, sq(num * 0.8f32), fx);
                put(out, tex, rf(rect), position, cmul(cmul(cmul(color2, from), num8), lerp(0.05f32, 0.4f32, num3)), num6, origin, sq(num * num2), fx);
                put(out, tex, rf(frame(size, 1, 4, 0, 3)), position, cmul(cmul(WHITE, lerp(0.05f32, 0.5f32, num3)), num8), num6, origin, sq(num), fx);
            }
        }
        num5 -= 1f32;
    }
    let mut num12 = 1f32 - p.local_ai[0] * 1f32 / 80f32;
    if num12 < 0.5f32 {
        num12 = 0.5f32;
    }
    let drawpos = add(sub(center(p), p.screen), mul(mul(mul(rot_vec(p.rotation + 0.47123894f32 * p.ai[0]), size.0 as f32 * 0.5f32 - 4f32), num), num12));
    let num13 = f32_min(num3, lerp(1f32, from, remap(p.local_ai[0], 0f32, 80f32, 0f32, 1f32)));
    sparkle_with(out, e98, p, drawpos, cmul(cmul(cmul([255u8, 255, 255, 0], opacity(p)), 0.5f32), num13), cmul([150u8, 255, 100, 255], num13), opacity(p), 0f32, 1f32, 1f32, 2f32, PI / 4f32, sq(2f32), sq(1f32));
    Ok(())
}

/// `MathHelper.Min` (`Math.Min` on floats; FNA: `(value1 < value2) ? value1 : value2`).
fn f32_min(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}

/// `DrawPrettyStarSparkle` with the given fades.
#[allow(clippy::too_many_arguments)]
fn sparkle_with(out: &mut Vec<Sprite>, e98: Sheet, p: &ProjDraw, drawpos: V, draw_color: Rgba, shine: Rgba, flare: f32, fi0: f32, fi1: f32, fo0: f32, fo1: f32, rot: f32, scale: V, fatness: V) {
    pretty_star(out, e98, opacity(p), NONE, drawpos, draw_color, shine, flare, fi0, fi1, fo0, fo1, rot, scale, fatness);
}

/// `DrawProj_DeadCellsFlintSlash` (1043, Main.cs 28020-28047).
fn dead_cells(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let e98 = need!(env, "Images/Extra_98");
    let vector = sub(center(p), p.screen);
    let rect = frame(size, 1, 4, 0, 0);
    let origin = half(rect);
    let num = p.scale * 1.1f32;
    let fx = flip_v_unless_ai0(p);
    let num2 = p.local_ai[0] / p.ai[1];
    let num3 = remap(num2, 0f32, 0.6f32, 0f32, 1f32) * remap(num2, 0.6f32, 1f32, 1f32, 0f32);
    let num4 = 0.975f32;
    let from = from_light(p, env);
    let color = [227u8, 177, 140, 255];
    let color2 = [255u8, 230, 120, 255];
    let color3 = [255u8, 255, 255, 255];
    put(out, tex, rf(rect), vector, cmul(cmul(color, from), num3), p.rotation + p.ai[0] * (PI / 4f32) * -1f32 * (1f32 - num2), origin, sq(num * num4), fx);
    let mut color4 = cmul(WHITE, num3);
    color4 = cmul(color4, 0.5f32);
    set_a(&mut color4, 1f32 - from);
    let color5 = cmul(cmul(color4, from), 0.5f32);
    put(out, tex, rf(rect), vector, cmul(color5, 0.15f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color3, from), num3), 0.3f32), p.rotation, origin, sq(num * 0.8f32), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color2, from), num3), 0.7f32), p.rotation, origin, sq(num * num4), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(cmul(WHITE, 0.3f32 * num3), 1f32 - from * 0.7f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    let drawpos = add(vector, mul(mul(rot_vec(p.rotation + remap(num2, 0f32, 1f32, 0f32, PI / 2f32) * p.ai[0]), size.0 as f32 * 0.5f32 - 4f32), num));
    sparkle(out, e98, p, drawpos, cmul(cmul([255u8, 255, 255, 0], num3), 0.5f32), [255u8, 150, 0, 255], num2, PI / 4f32, sq(2f32), sq(1f32));
    Ok(())
}

/// The shared body of `DrawProj_Excalibur` (982) and `DrawProj_TheHorsemansBlade` (997): the blade, its three
/// highlights, two glows, the eight sparkles along the arc and the tip sparkles. Only the colours and the tip differ.
#[allow(clippy::too_many_arguments)]
fn plain_blade(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>, c1: Rgba, c2: Rgba, c3: Rgba, horsemans: bool) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let e98 = need!(env, "Images/Extra_98");
    let vector = sub(center(p), p.screen);
    let rect = frame(size, 1, 4, 0, 0);
    let origin = half(rect);
    let num = p.scale * 1.1f32;
    let fx = flip_v_unless_ai0(p);
    let num2 = p.local_ai[0] / p.ai[1];
    let num3 = remap(num2, 0f32, 0.6f32, 0f32, 1f32) * remap(num2, 0.6f32, 1f32, 1f32, 0f32);
    let num4 = 0.975f32;
    let from = from_light(p, env);
    put(out, tex, rf(rect), vector, cmul(cmul(c1, from), num3), p.rotation + p.ai[0] * (PI / 4f32) * -1f32 * (1f32 - num2), origin, sq(num), fx);
    let mut color4 = cmul(WHITE, num3);
    color4 = cmul(color4, 0.5f32);
    set_a(&mut color4, 1f32 - from);
    let mut color5 = cmul(cmul(color4, from), 0.5f32);
    set_g(&mut color5, from);
    set_b_from_r(&mut color5, 0.25f32 + from * 0.75f32);
    put(out, tex, rf(rect), vector, cmul(color5, 0.15f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(c3, from), num3), 0.3f32), p.rotation, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(c2, from), num3), 0.5f32), p.rotation, origin, sq(num * num4), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.6f32 * num3), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.5f32 * num3), p.rotation + p.ai[0] * -0.05f32, origin, sq(num * 0.8f32), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.4f32 * num3), p.rotation + p.ai[0] * -0.1f32, origin, sq(num * 0.6f32), fx);
    for k in 0..8 {
        let num5 = k as f32;
        let num6 = p.rotation + p.ai[0] * num5 * (PI * -2f32) * 0.025f32 + remap(num2, 0f32, 1f32, 0f32, PI / 4f32) * p.ai[0];
        let drawpos = add(vector, mul(mul(rot_vec(num6), size.0 as f32 * 0.5f32 - 6f32), num));
        let num7 = num5 / 9f32;
        sparkle(out, e98, p, drawpos, cmul(cmul([255u8, 255, 255, 0], num3), num7), c3, num2, num6, mul([0f32, remap(num2, 0f32, 1f32, 3f32, 0f32)], num), sq(num));
    }
    let drawpos2 = add(vector, mul(mul(rot_vec(p.rotation + remap(num2, 0f32, 1f32, 0f32, PI / 4f32) * p.ai[0]), size.0 as f32 * 0.5f32 - 4f32), num));
    if horsemans {
        sparkle(out, e98, p, drawpos2, cmul(cmul([255u8, 255, 255, 0], num3), 0.5f32), c3, num2, PI / 4f32, sq(remap(num2, 0f32, 1f32, 4f32, 1f32) * num), sq(num));
    } else {
        sparkle(out, e98, p, drawpos2, cmul(cmul([255u8, 255, 255, 0], num3), 0.5f32), c3, num2, 0f32, mul([2f32, remap(num2, 0f32, 1f32, 4f32, 1f32)], num), sq(num));
    }
    Ok(())
}

/// `DrawProj_Excalibur` (982, Main.cs 28048-28086).
fn excalibur(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    plain_blade(p, env, out, [180, 160, 60, 255], [255, 240, 150, 255], [255, 255, 80, 255], false)
}

/// `DrawProj_TheHorsemansBlade` (997, Main.cs 28087-28125).
fn horsemans(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    plain_blade(p, env, out, [193, 43, 43, 255], [247, 115, 0, 255], [255, 202, 130, 255], true)
}

/// `DrawProj_TrueExcalibur` (983, Main.cs 28185-28225): the colours lerp between two palettes by the flight.
fn true_excalibur(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let e98 = need!(env, "Images/Extra_98");
    let vector = sub(center(p), p.screen);
    let rect = frame(size, 1, 4, 0, 0);
    let origin = half(rect);
    let num = p.scale * 1.1f32;
    let fx = flip_v_unless_ai0(p);
    let num2 = p.local_ai[0] / p.ai[1];
    let num3 = remap(num2, 0f32, 0.6f32, 0f32, 1f32) * remap(num2, 0.6f32, 1f32, 1f32, 0f32);
    let num4 = 0.975f32;
    let amount = num3;
    let from = from_light(p, env);
    let color = clerp([180, 50, 90, 255], [180, 30, 60, 255], amount);
    put(out, tex, rf(rect), vector, cmul(cmul(color, from), num3), p.rotation + p.ai[0] * (PI / 4f32) * -1f32 * (1f32 - num2), origin, sq(num), fx);
    let color2 = clerp([255, 240, 150, 255], [255, 60, 170, 255], amount);
    let color3 = clerp([255, 255, 80, 255], [255, 60, 190, 255], amount);
    let mut color4 = cmul(WHITE, num3);
    color4 = cmul(color4, 0.5f32);
    set_a(&mut color4, 1f32 - from);
    let mut color5 = cmul(cmul(color4, from), 0.5f32);
    set_g(&mut color5, from);
    set_b_from_r(&mut color5, 0.25f32 + from * 0.75f32);
    put(out, tex, rf(rect), vector, cmul(color5, 0.15f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color3, from), num3), 0.3f32), p.rotation, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color2, from), num3), 0.5f32), p.rotation, origin, sq(num * num4), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.6f32 * num3), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.5f32 * num3), p.rotation + p.ai[0] * -0.05f32, origin, sq(num * 0.8f32), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.4f32 * num3), p.rotation + p.ai[0] * -0.1f32, origin, sq(num * 0.6f32), fx);
    let num5 = num * 0.75f32;
    for k in 0..12 {
        let num6 = k as f32;
        let num7 = p.rotation + p.ai[0] * num6 * (PI * -2f32) * 0.025f32 + remap(num2, 0f32, 0.6f32, 0f32, 0.95504415f32) * p.ai[0];
        let drawpos = add(vector, mul(mul(rot_vec(num7), size.0 as f32 * 0.5f32 - 6f32), num));
        let num8 = num6 / 12f32;
        sparkle(out, e98, p, drawpos, cmul(cmul([255u8, 255, 255, 0], num3), num8), color3, num2, num7, mul([0f32, remap(num2, 0f32, 1f32, 3f32, 0f32)], num5), sq(num5));
    }
    let drawpos2 = add(vector, mul(mul(rot_vec(p.rotation + remap(num2, 0f32, 0.6f32, 0f32, 0.95504415f32) * p.ai[0]), size.0 as f32 * 0.5f32 - 4f32), num));
    sparkle(out, e98, p, drawpos2, cmul(cmul([255u8, 255, 255, 0], num3), 0.5f32), color3, num2, 0f32, mul([2f32, remap(num2, 0f32, 1f32, 4f32, 1f32)], num5), sq(num5));
    let _ = num4;
    Ok(())
}

/// `DrawProj_TerraBlade2` (984, Main.cs 28282-28321).
fn terra_blade2(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let e98 = need!(env, "Images/Extra_98");
    let vector = sub(center(p), p.screen);
    let rect = frame(size, 1, 4, 0, 0);
    let origin = half(rect);
    let num = p.scale * 1.1f32;
    let fx = flip_v_unless_ai0(p);
    let num2 = p.local_ai[0] / p.ai[1];
    let num3 = remap(num2, 0f32, 0.6f32, 0f32, 1f32) * remap(num2, 0.6f32, 1f32, 1f32, 0f32);
    let num4 = 0.975f32;
    let mut num5 = tile_light_mag(p, env);
    num5 = 0.5f32 + num5 * 0.5f32;
    num5 = remap(num5, 0.2f32, 1f32, 0f32, 1f32);
    let color = [45u8, 124, 205, 255];
    let color2 = [181u8, 230, 29, 255];
    let color3 = [34u8, 177, 76, 255];
    put(out, tex, rf(rect), vector, cmul(cmul(color, num5), num3), p.rotation + p.ai[0] * (PI / 4f32) * -1f32 * (1f32 - num2), origin, sq(num * 0.95f32), fx);
    let mut color4 = cmul(WHITE, num3);
    color4 = cmul(color4, 0.5f32);
    set_a(&mut color4, 1f32 - num5);
    let mut color5 = cmul(cmul(color4, num5), 0.5f32);
    set_g(&mut color5, num5);
    set_b_from_r(&mut color5, 0.25f32 + num5 * 0.75f32);
    put(out, tex, rf(rect), vector, cmul(color5, 0.15f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color3, num5), num3), 0.3f32), p.rotation, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color2, num5), num3), 0.5f32), p.rotation, origin, sq(num * num4), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.6f32 * num3), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.5f32 * num3), p.rotation + p.ai[0] * -0.05f32, origin, sq(num * 0.8f32), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.4f32 * num3), p.rotation + p.ai[0] * -0.1f32, origin, sq(num * 0.6f32), fx);
    for k in 0..12 {
        let num6 = k as f32;
        let num7 = p.rotation + p.ai[0] * (num6 - 2f32) * (PI * -2f32) * 0.025f32 + remap(num2, 0f32, 1f32, 0f32, PI / 4f32) * p.ai[0];
        let drawpos = add(vector, mul(mul(rot_vec(num7), size.0 as f32 * 0.5f32 - 6f32), num));
        let num8 = num6 / 12f32;
        sparkle(out, e98, p, drawpos, cmul(cmul([255u8, 255, 255, 0], num3), num8), color3, num2, num7, mul([0f32, remap(num2, 0f32, 1f32, 3f32, 0f32)], num), sq(num));
    }
    let drawpos2 = add(vector, mul(mul(rot_vec(p.rotation + remap(num2, 0f32, 1f32, 0f32, PI / 4f32) * p.ai[0]), size.0 as f32 * 0.5f32 - 4f32), num));
    sparkle(out, e98, p, drawpos2, cmul(cmul([255u8, 255, 255, 0], num3), 0.5f32), color3, num2, 0f32, mul([2f32, remap(num2, 0f32, 1f32, 4f32, 1f32)], num), mul(sq(num), 1.5f32));
    Ok(())
}

/// `Lighting.GetColor(proj.Center.ToTileCoordinates()).ToVector3().Length() / (float)Math.Sqrt(3.0)` (no remap).
fn tile_light_mag(p: &ProjDraw, env: &ProjEnv) -> f32 {
    light_mag(tile_light(p, env, center(p)))
}

/// `DrawProj_TerraBlade2Shot` (985, Main.cs 28322-28379): the two mirrored blades, the arc sparkles and the tip sparkles.
fn terra_blade2_shot(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let e98 = need!(env, "Images/Extra_98");
    let vector = sub(center(p), p.screen);
    let rect = frame(size, 1, 4, 0, 0);
    let origin = half(rect);
    let scale = p.scale;
    let sprite_effects: Fx = flip_v_unless_ai0(p);
    let effects: Fx = (sprite_effects.0, !sprite_effects.1);
    let num = remap(p.local_ai[0], 0f32, p.ai[1] + 30f32, 0f32, 1f32);
    let opacity_v = opacity(p);
    let num2 = 0.975f32;
    let mut num3 = light_mag(tile_light(p, env, center(p)));
    num3 = 0.5f32 + num3 * 0.5f32;
    num3 = remap(num3, 0.2f32, 1f32, 0f32, 1f32);
    let color = [45u8, 124, 205, 255];
    put(out, tex, rf(rect), vector, cmul(cmul(color, num3), opacity_v), p.rotation + p.ai[0] * (PI / 4f32) * 0.5f32 * -1f32 * (1f32 - num), origin, sq(scale * 0.95f32), sprite_effects);
    put(out, tex, rf(rect), vector, cmul(cmul(color, num3), opacity_v), p.rotation + p.ai[0] * (PI / 4f32) * 0.5f32 * 1f32 * (1f32 - num), origin, sq(scale * 0.95f32), effects);
    let color2 = [181u8, 230, 29, 255];
    let color3 = [34u8, 177, 76, 255];
    let mut color4 = cmul(WHITE, opacity_v);
    color4 = cmul(color4, 0.5f32);
    set_a(&mut color4, 1f32 - num3);
    let mut color5 = cmul(cmul(color4, num3), 0.5f32);
    set_g(&mut color5, num3);
    set_b_from_r(&mut color5, 0.25f32 + num3 * 0.75f32);
    put(out, tex, rf(rect), vector, cmul(color5, 0.15f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(scale), sprite_effects);
    put(out, tex, rf(rect), vector, cmul(color5, 0.15f32), p.rotation + p.ai[0] * -0.01f32, origin, sq(scale), effects);
    let num4 = 1f32 - num;
    let num5 = 0.25f32;
    let num6 = 0.15f32;
    let num7 = 0.05f32;
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color3, num3), opacity_v), 0.3f32), p.rotation + p.ai[0] * num5 * num4, origin, sq(scale), sprite_effects);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color3, num3), opacity_v), 0.3f32), p.rotation + (0f32 - p.ai[0]) * num5 * num4, origin, sq(scale), effects);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color2, num3), opacity_v), 0.5f32), p.rotation + p.ai[0] * num6 * num4, origin, sq(scale * num2), sprite_effects);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.6f32 * opacity_v), p.rotation + p.ai[0] * num7 * num4, origin, sq(scale), sprite_effects);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.5f32 * opacity_v), p.rotation + p.ai[0] * -0.05f32, origin, sq(scale * 0.8f32), sprite_effects);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.4f32 * opacity_v), p.rotation + p.ai[0] * -0.1f32, origin, sq(scale * 0.6f32), sprite_effects);
    for k in -9..9 {
        let num8 = k as f32;
        let num9 = p.rotation + p.ai[0] * num8 * (PI * -2f32) * 0.025f32;
        let drawpos = add(vector, mul(mul(rot_vec(num9), size.0 as f32 * 0.5f32 - 6f32), scale));
        let num10 = num8.abs() / 9f32;
        sparkle(out, e98, p, drawpos, cmul(cmul([255u8, 255, 255, 0], opacity_v), num10), color3, num, num9, mul([0f32, remap(num, 0f32, 1f32, 3f32, 0f32)], scale), sq(scale));
    }
    let mut num11 = -1f32;
    while num11 <= 1f32 {
        if num11 != 0f32 {
            let drawpos2 = add(vector, mul(mul(rot_vec(p.rotation + num11 * PI * 0.75f32 * num), size.0 as f32 * 0.5f32 - 4f32), scale));
            let num12 = remap(num11.abs(), 0f32, 1f32, 1f32, 0.5f32);
            sparkle_with(out, e98, p, drawpos2, cmul(cmul([255u8, 255, 255, 0], opacity_v), 0.5f32), color3, num, 0f32, 0.5f32, 0.5f32, 0.75f32, PI / 4f32, mul(mul(sq(remap(num, 0f32, 1f32, 4f32, 1f32)), scale), num12), mul(mul(sq(1f32), scale), num12));
            sparkle_with(out, e98, p, drawpos2, cmul(cmul([255u8, 255, 255, 0], opacity_v), 0.5f32), color3, num, 0f32, 0.5f32, 0.5f32, 0.75f32, 0f32, mul(mul([2f32, remap(num, 0f32, 1f32, 4f32, 1f32)], scale), num12), mul(mul(sq(1f32), scale), num12));
        }
        num11 += 0.5f32;
    }
    let drawpos3 = add(vector, mul(mul(rot_vec(p.rotation), size.0 as f32 * 0.5f32 - 4f32), scale));
    sparkle(out, e98, p, drawpos3, cmul(cmul([255u8, 255, 255, 0], opacity_v), 0.5f32), color3, num, PI / 4f32, mul(sq(remap(num, 0f32, 1f32, 4f32, 1f32)), scale), mul(mul(sq(1f32), scale), 1.5f32));
    sparkle(out, e98, p, drawpos3, cmul(cmul([255u8, 255, 255, 0], opacity_v), 0.5f32), color3, num, 0f32, mul([2f32, remap(num, 0f32, 1f32, 4f32, 1f32)], scale), mul(mul(sq(1f32), scale), 1.5f32));
    let _ = num4;
    Ok(())
}

/// `DrawProj_ChlorophyteClaymoreBlade` (1126, Main.cs 28126-28184): `localAI[2] == 1` turns the green palette lime.
fn claymore(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = projectile_sheet(p, env)?;
    let e98 = need!(env, "Images/Extra_98");
    let vector = sub(center(p), p.screen);
    let rect = frame(size, 1, 4, 0, 0);
    let origin = half(rect);
    let num = p.scale * 1.1f32;
    let fx = flip_v_unless_ai0(p);
    let num2 = p.local_ai[0] / p.ai[1];
    let mut num3 = remap(num2, 0f32, 0.6f32, 0f32, 1f32) * remap(num2, 0.6f32, 1f32, 1f32, 0f32);
    if p.local_ai[2] == 0f32 {
        num3 *= 0.5f32;
    }
    num3 *= 0.75f32;
    let num4 = 0.975f32;
    let from = from_light(p, env);
    let mut color = [0u8, 96, 0, 255];
    if p.local_ai[2] == 1f32 {
        color = clerp(color, [65, 217, 0, 255], num2);
    }
    let mut color2 = [59u8, 148, 20, 255];
    let mut color3 = [165u8, 209, 89, 255];
    if p.local_ai[2] == 1f32 {
        color2 = clerp(color2, [81, 255, 5, 255], num2);
        color3 = clerp(color3, [211, 255, 149, 255], num2);
    }
    let mut color4 = cmul(WHITE, num3);
    color4 = cmul(color4, 0.5f32);
    set_a(&mut color4, 1f32 - from);
    let color5 = cmul(cmul(color4, from), 0.5f32);
    let color = cmul(color, num3);
    put(out, tex, rf(rect), vector, color, p.rotation + p.ai[0] * (PI / 4f32) * -1f32 * (1f32 - num2), origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(color5, 0.15f32), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color3, from), num3), 0.3f32), p.rotation, origin, sq(num), fx);
    put(out, tex, rf(rect), vector, cmul(cmul(cmul(color2, from), num3), 0.5f32), p.rotation, origin, sq(num * num4), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.6f32 * num3), p.rotation + p.ai[0] * 0.01f32, origin, sq(num), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.5f32 * num3), p.rotation + p.ai[0] * -0.05f32, origin, sq(num * 0.8f32), fx);
    put(out, tex, rf(frame(size, 1, 4, 0, 3)), vector, cmul(WHITE, 0.4f32 * num3), p.rotation + p.ai[0] * -0.1f32, origin, sq(num * 0.6f32), fx);
    for k in 0..8 {
        let num5 = k as f32;
        let num6 = p.rotation + p.ai[0] * num5 * (PI * -2f32) * 0.025f32 + remap(num2, 0f32, 1f32, 0f32, PI / 4f32) * p.ai[0];
        let drawpos = add(vector, mul(mul(rot_vec(num6), size.0 as f32 * 0.5f32 - 6f32), num));
        let mut num7 = num5 / 9f32;
        if p.local_ai[2] == 0f32 {
            num7 *= 0.25f32;
        }
        sparkle(out, e98, p, drawpos, cmul(cmul([255u8, 255, 255, 0], num3), num7), color3, num2, num6, mul([0f32, remap(num2, 0f32, 1f32, 3f32, 0f32)], num), sq(num));
    }
    if p.local_ai[2] == 1f32 {
        let drawpos2 = add(vector, mul(mul(rot_vec(p.rotation + remap(num2, 0f32, 1f32, 0f32, PI / 4f32) * p.ai[0]), size.0 as f32 * 0.5f32 - 4f32), num));
        sparkle(out, e98, p, drawpos2, cmul([255u8, 255, 255, 0], num3), color3, num2, PI / 4f32, mul(sq(remap(num2, 0f32, 1f32, 4f32, 1f32)), num), sq(num));
    }
    Ok(())
}

/// The sword swings' dispatch (the `switch (proj.type)` of 28655-28698). The types of [`sword`]: 972, 973, 982, 983, 984, 985, 997, 1043, 1126.
pub fn sword(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    match p.proj_type {
        972 => nights_edge(p, env, out),
        973 => true_nights_edge(p, env, out),
        982 => excalibur(p, env, out),
        983 => true_excalibur(p, env, out),
        984 => terra_blade2(p, env, out),
        985 => terra_blade2_shot(p, env, out),
        997 => horsemans(p, env, out),
        1043 => dead_cells(p, env, out),
        1126 => claymore(p, env, out),
        974 => lights_bane(p, env, out),
        _ => Ok(()),
    }
}

// ---- the fairy queen weapons (919, 932, 946) ----

/// `Projectile.GetFairyQueenWeaponsColor(alphaChannelMultiplier, lerpToWhite, rawHueOverride)` (Projectile.cs 21782-21790).
fn fq_color(p: &ProjDraw, alpha_mul: f32, lerp_to_white: f32, hue_override: Option<f32>) -> Rgba {
    let hue = hue_override.unwrap_or(p.ai[1]);
    crate::proj_draw_afterimage::fairy_queen_weapons_color_full(&p.owner, center(p), hue, alpha_mul, lerp_to_white, opacity(p), 0.5f32)
}

/// `Projectile.AI_171_GetColor()` (Projectile.cs 46408-46416): the enraged colour or the hue of `ai[1]`.
fn ai_171_color(p: &ProjDraw, env: &ProjEnv) -> Rgba {
    if env.empress_enraged {
        let lerp_v = lerp_value(0f32, 60f32, env.world_time as i32 as f32, true);
        return cmul(clerp(WHITE, OUR_FAVORITE_COLOR, lerp_v), opacity(p));
    }
    cmul(hsl_to_rgb((p.ai[1] + 0.5f32) % 1f32, 1f32, 0.5f32), opacity(p))
}

/// `Main.DrawProj_FairyQueenLance` (919, Main.cs 36664-36705).
pub fn fairy_queen_lance(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let vector = sub(center(p), p.screen);
    let num = 40i32;
    let mut num2 = 180 * num;
    num2 /= 2;
    let color0 = ai_171_color(p, env);
    let mut color = color0;
    let mut color2 = color0;
    color[3] = 0;
    color2[3] /= 2;
    let e178 = need!(env, "Images/Extra_178");
    let (value, vsize) = e178;
    let full = [0f32, 0f32, vsize.0 as f32, vsize.1 as f32];
    let origin = [0f32, vsize.1 as f32 * 0.5f32];
    let scale = [(num2 / vsize.0) as f32, 2f32];
    let scale2 = [(num2 / vsize.0) as f32 * 0.5f32, 2f32];
    let color3 = cmul(cmul(color, lerp_value(60f32, 55f32, p.local_ai[0], true)), lerp_value(0f32, 10f32, p.local_ai[0], true));
    put(out, value, full, vector, color3, p.rotation, origin, scale2, NONE);
    put(out, value, full, vector, cmul(color3, 0.3f32), p.rotation, origin, scale, NONE);
    let (value2, s2) = need!(env, &format!("Images/Projectile_{}", p.proj_type));
    let full2 = [0f32, 0f32, s2.0 as f32, s2.1 as f32];
    let origin2 = [s2.0 as f32 / 2f32, s2.1 as f32 / 2f32];
    let mut color4 = cmul(WHITE, lerp_value(0f32, 20f32, p.local_ai[0], true));
    color4[3] /= 2;
    let num3 = lerp(0.7f32, 1f32, lerp_value(55f32, 60f32, p.local_ai[0], true));
    let lerp_v = lerp_value(10f32, 60f32, p.local_ai[0], false);
    if lerp_v > 0f32 {
        let lerp2 = lerp_value(0f32, 1f32, length(p.velocity), true);
        let mut num4 = 1f32;
        while num4 > 0f32 {
            let vector2 = mul(mul(mul(rot_vec(p.rotation), -120f32), num4), lerp2);
            put(out, value2, full2, add(vector, vector2), cmul(cmul(color, lerp_v), 1f32 - num4), p.rotation, origin2, sq(num3), NONE);
            put(out, value2, full2, add(vector, vector2), cmul(cmul(cmul([255, 255, 255, 0], 0.15f32), lerp_v), 1f32 - num4), p.rotation, origin2, sq(num3 * 0.85f32), NONE);
            num4 -= 1f32 / 6f32;
        }
        let mut num5 = 0f32;
        while num5 < 1f32 {
            let vector3 = mul(mul(rot_vec(num5 * (PI * 2f32) + p.rotation), 2f32), num3);
            put(out, value2, full2, add(vector, vector3), cmul(color2, lerp_v), p.rotation, origin2, sq(num3), NONE);
            num5 += 0.25f32;
        }
        put(out, value2, full2, vector, cmul(color2, lerp_v), p.rotation, origin2, sq(num3 * 1.1f32), NONE);
    }
    put(out, value2, full2, vector, color4, p.rotation, origin2, sq(num3), NONE);
    Ok(())
}

/// `Main.DrawProj_FairyQueenRangedItemShot` (932, Main.cs 36706-36733).
pub fn fairy_queen_shot(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let vector = sub(center(p), p.screen);
    let c0 = fq_color(p, 0f32, 0f32, None);
    let c05 = fq_color(p, 0.5f32, 0f32, None);
    let (value, size) = projectile_sheet(p, env)?;
    let full = [0f32, 0f32, size.0 as f32, size.1 as f32];
    let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
    let mut color = cmul(WHITE, opacity(p));
    color[3] /= 2;
    let num = lerp(0.7f32, 1f32, lerp_value(0f32, 5f32, p.ai[0], true));
    let op = opacity(p);
    if op > 0f32 {
        let lerp_v = lerp_value(0f32, 1f32, length(p.velocity), true);
        let mut num2 = 0f32;
        while num2 < 1f32 {
            let vector2 = mul(mul(mul(rot_vec(p.rotation), -120f32), num2), lerp_v);
            put(out, value, full, add(vector, vector2), cmul(cmul(c0, op), 1f32 - num2), p.rotation, origin, sq(num), NONE);
            num2 += 1f32 / 6f32;
        }
        let mut num3 = 0f32;
        while num3 < 1f32 {
            let vector3 = mul(mul(rot_vec(num3 * (PI * 2f32) + p.rotation), 4f32), num);
            put(out, value, full, add(vector, vector3), cmul(c05, op), p.rotation, origin, sq(num), NONE);
            num3 += 0.25f32;
        }
    }
    put(out, value, full, vector, color, p.rotation, origin, sq(num), NONE);
    Ok(())
}

/// `num22` of Main.cs 28769-28776 (7g4 s5): the hue of 946's colours, from `Main.GlobalTimeWrappedHourly` (`num20`), the
/// projectile's `IndexForVisuals` and the owner's `maxMinions` (`num21`, at least 1).
pub fn empress_hue(p: &ProjDraw) -> f32 {
    let num20 = p.global_time % 3f32 / 3f32;
    let num21 = 1f32.max(p.owner.max_minions as f32);
    (p.visual_index as f32) % num21 / num21 + num20
}

/// `EmpressBladeDrawer.ColorStart` and `ColorEnd` (Main.cs 28769-28776): `GetFairyQueenWeaponsColor(0, 0, hue)` at `num22 % 1`
/// and `(num22 + 0.5) % 1`.
pub fn empress_colours(p: &ProjDraw) -> (Rgba, Rgba) {
    let num22 = empress_hue(p);
    (fq_color(p, 0f32, 0f32, Some(num22 % 1f32)), fq_color(p, 0f32, 0f32, Some((num22 + 0.5f32) % 1f32)))
}

/// `Main.DrawProj_EmpressBlade` (946, Main.cs 36734-36767), with the hue of the 946 branch (`num22`). Ported, not
/// dispatched: vanilla draws 946's vertex strip (`EmpressBladeDrawer`, 7g) before this.
pub fn empress_blade(p: &ProjDraw, env: &ProjEnv, hue_override: f32, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let vector = sub(center(p), p.screen);
    let mut fqc = fq_color(p, 0.5f32, 0f32, Some(hue_override));
    let (value, size) = projectile_sheet(p, env)?;
    let full = [0f32, 0f32, size.0 as f32, size.1 as f32];
    let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
    let mut color = cmul(WHITE, opacity(p));
    color[3] = (color[3] as f32 * 0.7f32) as u8;
    fqc[3] /= 2;
    let scale = p.scale;
    let num = p.rotation - PI / 2f32;
    let num2 = opacity(p) * 0.3f32;
    if num2 > 0f32 {
        let lerp_v = lerp_value(60f32, 50f32, p.ai[0], true);
        let num3 = lerp_value(70f32, 50f32, p.ai[0], true) * lerp_value(40f32, 45f32, p.ai[0], true);
        let mut num4 = 0f32;
        while num4 < 1f32 {
            let vector2 = mul(mul(mul(rot_vec(num), -120f32), num4), lerp_v);
            put(out, value, full, add(vector, vector2), cmul(cmul(cmul(fqc, num2), 1f32 - num4), num3), num, origin, sq(scale * 1.5f32), NONE);
            num4 += 1f32 / 6f32;
        }
        let mut num5 = 0f32;
        while num5 < 1f32 {
            let vector3 = mul(mul(rot_vec(num5 * (PI * 2f32) + num), 4f32), scale);
            put(out, value, full, add(vector, vector3), cmul(fqc, num2), num, origin, sq(scale), NONE);
            num5 += 0.25f32;
        }
    }
    put(out, value, full, vector, color, num, origin, sq(scale), NONE);
    put(out, value, full, vector, cmul(fqc, num2 * 0.5f32), num, origin, sq(scale), NONE);
    Ok(())
}

// ---- DrawProjWithStarryTrail (1049, 764, 856, 857) ----

/// `Main.DrawProjWithStarryTrail` (Main.cs 38398-38507). `proj_color` is the caller's `projectileColor` (its alpha
/// feeds the item's colour), `owner` is `theOwner`. `dir` is unused by vanilla's body (its draws use `SpriteEffects.None`).
pub fn starry_trail(p: &ProjDraw, env: &ProjEnv, proj_color: Rgba, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let e91 = need!(env, "Images/Extra_91");
    let color = [255u8, 255, 255, (proj_color[3] as i32 - p.alpha).clamp(0, 255) as u8];
    let mut vector = p.velocity;
    let mut color2 = cmul(BLUE, 0.1f32);
    let mut spinningpoint = [0f32, -4f32];
    let mut num = 0f32;
    let t = length(vector);
    let mut num2 = lerp_value(3f32, 5f32, t, true);
    let mut flag = true;
    if p.proj_type == 1049 {
        flag = false;
    }
    if p.proj_type == 856 || p.proj_type == 857 {
        let old1 = p.trail.get(1).map(|t| t.pos).unwrap_or([0f32, 0f32]);
        vector = sub(p.position, old1);
        let num3 = length(vector);
        if num3 == 0f32 {
            vector = [0f32, 1f32];
        } else {
            vector = mul(vector, 5f32 / num3);
        }
        let origin = [p.ai[0], p.ai[1]];
        let owner_center = owner_center(p);
        let lerp_v = lerp_value(0f32, 120f32, length(sub(origin, owner_center)), true);
        let mut num4 = 90f32;
        if p.proj_type == 857 {
            num4 = 60f32;
            flag = false;
        }
        let mut lerp2 = lerp_value(num4, num4 * (5f32 / 6f32), p.local_ai[0], true);
        let lerp3 = lerp_value(0f32, 120f32, length(sub(center(p), owner_center)), true);
        let lerp_v = lerp_v * lerp3;
        lerp2 *= lerp_value(0f32, 15f32, p.local_ai[0], true);
        color2 = cmul(cmul(HOT_PINK, 0.15f32), lerp2 * lerp_v);
        if p.proj_type == 857 {
            color2 = cmul(cmul(hsl_to_rgb(p.ai[1], 1f32, 0.5f32), 0.15f32), lerp2 * lerp_v);
        }
        spinningpoint = [0f32, -2f32];
        let mut lerp4 = lerp_value(num4, num4 * (2f32 / 3f32), p.local_ai[0], true);
        lerp4 *= lerp_value(0f32, 20f32, p.local_ai[0], true);
        num = -0.3f32 * (1f32 - lerp4);
        num += -1f32 * lerp_value(15f32, 0f32, p.local_ai[0], true);
        num *= lerp_v;
        num2 = lerp2 * lerp_v;
    }
    if p.proj_type == 1049 {
        color2 = cmul([250u8, 150, 100, 255], 0.1f32);
    }
    let vector2 = add(center(p), vector);
    let (value2, vsize) = e91;
    let value3 = [0f32, 0f32, vsize.0 as f32, vsize.1 as f32];
    let origin2 = [vsize.0 as f32 / 2f32, 10f32];
    let vector3 = [0f32, p.gfx_offset_y];
    let num5 = env.time_for_visual_effects as f32 / 60f32;
    let vector4 = add(vector2, mul(vector, 0.5f32));
    let mut color3 = cmul(cmul(WHITE, 0.5f32), num2);
    color3[3] = 0;
    let mut color4 = cmul(color2, num2);
    color4[3] = 0;
    let mut color5 = cmul(color2, num2);
    color5[3] = 0;
    let mut color6 = cmul(color2, num2);
    color6[3] = 0;
    let num6 = to_rotation(vector);
    let rot_a = PI * 2f32 * num5;
    put(out, value2, value3, add(add(sub(vector4, p.screen), vector3), rotated_v(spinningpoint, rot_a as f64)), color4, num6 + PI / 2f32, origin2, sq(1.5f32 + num), NONE);
    put(out, value2, value3, add(add(sub(vector4, p.screen), vector3), rotated_v(spinningpoint, (PI * 2f32 * num5 + PI * 2f32 / 3f32) as f64)), color5, num6 + PI / 2f32, origin2, sq(1.1f32 + num), NONE);
    put(out, value2, value3, add(add(sub(vector4, p.screen), vector3), rotated_v(spinningpoint, (PI * 2f32 * num5 + 4.1887903f32) as f64)), color6, num6 + PI / 2f32, origin2, sq(1.3f32 + num), NONE);
    let vector5 = sub(vector2, mul(vector, 0.5f32));
    let mut num7 = 0f32;
    while num7 < 1f32 {
        let mut num8 = num5 % 0.5f32 / 0.5f32;
        num8 = (num8 + num7) % 1f32;
        let mut num9 = num8 * 2f32;
        if num9 > 1f32 {
            num9 = 2f32 - num9;
        }
        put(out, value2, value3, add(sub(vector5, p.screen), vector3), cmul(color3, num9), num6 + PI / 2f32, origin2, sq(0.3f32 + num8 * 0.5f32), NONE);
        num7 += 0.5f32;
    }
    if flag {
        let rotation = p.rotation + p.local_ai[1];
        let (value4, isize) = need!(env, "Images/Item_75");
        let rectangle = frame(isize, 1, 8, 0, 0);
        let position = sub(center(p), p.screen);
        put(out, value4, rf(rectangle), position, color, rotation, half(rectangle), sq(p.scale), NONE);
    }
    Ok(())
}

/// `Projectile.Center` is `center(p)`; `Player.Center` of the owner.
fn owner_center(p: &ProjDraw) -> V {
    [p.owner.position[0] + p.owner.width as f32 / 2f32, p.owner.position[1] + p.owner.height as f32 / 2f32]
}

/// `Vector2.RotatedBy(radians)` of a point about the origin (as `rotated_by`).
fn rotated_v(v: V, radians: f64) -> V {
    crate::proj_draw_cases_a::rotated_by(v, radians)
}

/// The textures the dispatch of this module draws (the client requests them with the row's own).
pub fn textures_of(t: i32) -> &'static [&'static str] {
    match t {
        972 | 973 | 982 | 983 | 984 | 985 | 997 | 1043 | 1126 => &["Images/Extra_98"],
        919 => &["Images/Extra_178"],
        764 | 856 | 857 | 1049 => &["Images/Extra_91", "Images/Item_75"],
        995 => &["Images/Extra_247", "Images/Extra_249"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_are_named() {
        assert_eq!(textures_of(919), &["Images/Extra_178"]);
        assert!(textures_of(1049).contains(&"Images/Item_75"));
        assert!(textures_of(5).is_empty());
    }
}
