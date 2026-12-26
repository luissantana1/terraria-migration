//! The final branch's per-type cases of vanilla's `Main.DrawProjDirect`, part 1 (plan 69, 7d3a): pristine Main.cs
//! 31748-33039, each case in vanilla's order and float order. Every case here ends with `return` in vanilla (the
//! projectile never reaches a later case), which the generated dispatch knows (`DRAW_PORTED_TERMINAL` in
//! `tools/gen-proj-draw-tables.py`).
//!
//! Ported: 713, 754, 12/728/955, 756, 961, 1041, the 723-726/9/1133 group, 674, 440/449/606, 85
//! (`DrawProj_Flamethrower`, Main.cs 35772-35865), 1106 (`DrawProj_Flamethrower_Foxsparks`, 35867-35960), 687, 586,
//! 536/607, 591, 688-690, 694-696, 409, 437, 384/386, the 439 group but 460 and 600, 442, 447, 455, 461, 611.
//!
//! Not ported (the dispatch still routes them away):
//! * 651 (32223, the multi-wire tool's preview): the local player's `WiresUI.Settings.ToolMode` and `myPlayer`, and the
//!   world's tiles (`WorldGen.InWorld`, `tile[x, y] != null`); the native client has no wire UI yet.
//! * 460 (in 32697's group): draws projectile 461 inside its own draw (`DrawProj(proj2.whoAmI)` through
//!   `ProjectileKey.TryGetActive`), which needs the projectile list in the draw input.
//! * 600 (in 32697's group): `PortalHelper.GetPortalColor` branches on `Main.netMode` (as GetAlpha's 601/602).
//! * 632 (32928, Last Prism beam) and 642 (32957, the DD2 lightning aura's laser): drawn through `Utils.DrawLaser`, whose
//!   `SpriteBatch.Draw` calls the probe's draw recorder does not capture (vanilla records 0 sprites), so the sweep cannot
//!   check them; 642 also reads `Main.time`.
//!
//! What the cases read beyond [`ProjDraw`] comes from [`ProjEnv`]: the extra sheets by name, `Lighting.GetColor` at other
//! tiles (754, 586), the screen size (440/449/606), `Main.timeForVisualEffects` (12 group, 723 group) and
//! `Main.tenthAnniversaryWorld` (12 group). `Main.GlobalTimeWrappedHourly` is [`ProjDraw::global_time`].

use std::f32::consts::PI;

use trs_render::{Sprite, TextureId};

use crate::npc_draw::{clerp, cmul, hsl_to_rgb, lerp_value, Rgba};
use crate::npc_draw_boss::random_next_seed;
use crate::proj_draw::{get_alpha, sprite, ProjDraw, ProjEnv};
use crate::proj_draw_tables::proj_frames;

pub(crate) type V = [f32; 2];

pub(crate) const WHITE: Rgba = [255, 255, 255, 255];
pub(crate) const TRANSPARENT: Rgba = [0, 0, 0, 0];
pub(crate) const BLUE: Rgba = [0, 0, 255, 255];
pub(crate) const HOT_PINK: Rgba = [255, 105, 180, 255];
pub(crate) const ORANGE: Rgba = [255, 165, 0, 255];
pub(crate) const GOLD: Rgba = [255, 215, 0, 255];
pub(crate) const YELLOW: Rgba = [255, 255, 0, 255];

/// The extra sheets a type's case draws with (besides `Images/Projectile_<type>`), by asset name.
pub fn textures_of(t: i32) -> &'static [&'static str] {
    match t {
        12 | 728 | 955 | 723 | 724 | 725 | 726 | 9 | 1133 => &["Images/Extra_91"],
        756 | 961 => &["Images/Extra_98"],
        674 => &["Images/Extra_60", "Images/Extra_59"],
        591 => &["Images/NPC_139"],
        688 => &["Images/Glow_228", "Images/Extra_86"],
        689 => &["Images/Glow_229", "Images/Extra_87"],
        690 => &["Images/Glow_230", "Images/Extra_88"],
        439 => &["Images/Glow_35"],
        615 => &["Images/Glow_192"],
        630 => &["Images/Glow_200", "Images/Extra_65"],
        714 => &["Images/Item_3930"],
        442 => &["Images/Glow_37"],
        447 => &["Images/Extra_4"],
        455 => &["Images/Extra_21", "Images/Extra_22"],
        _ => &[],
    }
}

/// What a case did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseResult {
    /// The type has no case here.
    NotHere,
    /// The case ran (and returned, as every case here does in vanilla).
    Drawn,
    /// A sheet the case needs is not loaded yet; nothing was drawn.
    Waiting,
}

/// The values of `DrawProjDirect` the cases read: the projectile's own sheet, `projectileColor`, the offsets
/// `num151`-`num153` and the `SpriteEffects` (`dir`, horizontal flip only before the cases).
pub struct Ctx<'a> {
    pub tex: TextureId,
    pub tex_size: (i32, i32),
    pub projectile_color: Rgba,
    pub num151: i32,
    pub num152: i32,
    pub num153: f32,
    pub flip: bool,
    pub env: &'a ProjEnv<'a>,
    /// `polePosX` / `polePosY` (7d5a): set by the fishing line (28905), read by the bobber block (35512); 0 otherwise.
    pub pole_pos: V,
}

// ---- vanilla's vector and colour helpers, in their float order ----

pub(crate) fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1]]
}
pub(crate) fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1]]
}
pub(crate) fn mul(a: V, s: f32) -> V {
    [a[0] * s, a[1] * s]
}
pub(crate) fn mulv(a: V, b: V) -> V {
    [a[0] * b[0], a[1] * b[1]]
}
pub(crate) fn div(a: V, s: f32) -> V {
    [a[0] / s, a[1] / s]
}
/// `Entity.Center`, `Top`, `Bottom`.
pub(crate) fn center(p: &ProjDraw) -> V {
    [p.position[0] + p.width as f32 / 2f32, p.position[1] + p.height as f32 / 2f32]
}
pub(crate) fn top(p: &ProjDraw) -> V {
    [p.position[0] + p.width as f32 / 2f32, p.position[1]]
}
pub(crate) fn bottom(p: &ProjDraw) -> V {
    [p.position[0] + p.width as f32 / 2f32, p.position[1] + p.height as f32]
}
/// `Utils.RotatedBy(v, radians)` about the origin (Utils.cs): `(float)Math.Cos`, `(float)Math.Sin`.
pub(crate) fn rotated_by(v: V, radians: f64) -> V {
    let c = radians.cos() as f32;
    let s = radians.sin() as f32;
    [0f32 + (v[0] * c - v[1] * s), 0f32 + (v[0] * s + v[1] * c)]
}
/// `Utils.ToRotation`.
pub(crate) fn to_rotation(v: V) -> f32 {
    (v[1] as f64).atan2(v[0] as f64) as f32
}
/// `Utils.ToRotationVector2`.
pub(crate) fn rot_vec(f: f32) -> V {
    [(f as f64).cos() as f32, (f as f64).sin() as f32]
}
/// `Vector2.Length()` (FNA).
pub(crate) fn length(v: V) -> f32 {
    ((v[0] * v[0] + v[1] * v[1]) as f64).sqrt() as f32
}
/// `Vector2.Normalize(v)` (FNA): NaN for a zero vector, as vanilla.
pub(crate) fn normalize(v: V) -> V {
    let val = 1f32 / ((v[0] * v[0] + v[1] * v[1]) as f64).sqrt() as f32;
    [v[0] * val, v[1] * val]
}
/// `Vector2.SafeNormalize(Vector2.Zero)`.
pub(crate) fn safe_normalize(v: V) -> V {
    if v[0] == 0f32 && v[1] == 0f32 {
        return [0f32, 0f32];
    }
    normalize(v)
}
/// `Utils.Floor(v)`: each component truncated to an int.
pub(crate) fn floor_v(v: V) -> V {
    [(v[0] as i32) as f32, (v[1] as i32) as f32]
}
/// `MathHelper.Lerp`.
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `Utils.Remap(v, fromMin, fromMax, toMin, toMax)` (clamped).
pub(crate) fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(to_min, to_max, lerp_value(from_min, from_max, v, true))
}
/// `MathHelper.SmoothStep` (FNA: clamp, then `Hermite` in double with zero tangents).
pub(crate) fn smooth_step(v1: f32, v2: f32, amount: f32) -> f32 {
    let amount = amount.clamp(0f32, 1f32);
    if amount == 0f32 {
        return v1;
    }
    if amount == 1f32 {
        return v2;
    }
    let (a, b, s) = (v1 as f64, v2 as f64, amount as f64);
    ((2.0 * a - 2.0 * b) * (s * s * s) + (3.0 * b - 3.0 * a) * (s * s) + a) as f32
}
/// `Utils.RandomFloat(ref seed)`: `RandomNext(ref seed, 24) / 16777216f`.
pub(crate) fn random_float(seed: &mut u64) -> f32 {
    *seed = random_next_seed(*seed);
    ((*seed >> 24) as i32) as f32 / 16777216f32
}
/// `texture.Frame(h, v, fx, fy)`: x, y, w, h.
pub(crate) fn frame(size: (i32, i32), h: i32, v: i32, fx: i32, fy: i32) -> [i32; 4] {
    let w = size.0 / h;
    let hh = size.1 / v;
    [w * fx, hh * fy, w, hh]
}
pub(crate) fn rf(r: [i32; 4]) -> [f32; 4] {
    [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32]
}
/// `rect.Size()`.
pub(crate) fn size_of(r: [i32; 4]) -> V {
    [r[2] as f32, r[3] as f32]
}
/// `rect.Bottom()`, `rect.Top()`.
pub(crate) fn rect_bottom(r: [i32; 4]) -> V {
    [(r[0] + r[2] / 2) as f32, (r[1] + r[3]) as f32]
}
pub(crate) fn rect_top(r: [i32; 4]) -> V {
    [(r[0] + r[2] / 2) as f32, r[1] as f32]
}
/// `new Color(float r, g, b, a)` (FNA): each channel `* 255`, clamped, truncated.
pub(crate) fn color_f(r: f32, g: f32, b: f32, a: f32) -> Rgba {
    let ch = |v: f32| (v * 255f32).clamp(0f32, 255f32) as u8;
    [ch(r), ch(g), ch(b), ch(a)]
}
/// `Color.ToVector4()` channel.
pub(crate) fn unit(c: u8) -> f32 {
    c as f32 / 255f32
}
/// `Utils.MultiplyRGBA`.
pub(crate) fn mul_rgba(a: Rgba, b: Rgba) -> Rgba {
    let ch = |x: u8, y: u8| ((x as i32 * y as i32) as f32 / 255f32) as i32 as u8;
    [ch(a[0], b[0]), ch(a[1], b[1]), ch(a[2], b[2]), ch(a[3], b[3])]
}
pub(crate) fn with_a(mut c: Rgba, a: u8) -> Rgba {
    c[3] = a;
    c
}

/// One `EntitySpriteDraw` with a per-axis scale and both flips.
#[allow(clippy::too_many_arguments)]
pub(crate) fn put(out: &mut Vec<Sprite>, tex: TextureId, src: [f32; 4], pos: V, color: Rgba, rot: f32, origin: V, scale: V, fx: (bool, bool)) {
    let mut s = sprite(tex, src, pos, color, rot, origin, scale, fx.0);
    s.flip_y = fx.1;
    out.push(s);
}

/// A sheet by name, or `None` (the case waits).
pub(crate) fn sheet(env: &ProjEnv, name: &str) -> Option<(TextureId, (i32, i32))> {
    (env.sheet)(name)
}

/// `Lighting.GetColor(x, y)` at a tile.
pub(crate) fn light(p: &ProjDraw, env: &ProjEnv, x: i32, y: i32) -> Rgba {
    match env.light_at {
        Some(f) => f(x, y),
        None => p.light,
    }
}

/// The case of `p` in Main.cs 31748-33039, if it has one there.
pub fn draw(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> CaseResult {
    let mut local = Vec::new();
    let r = draw_inner(p, ctx, &mut local);
    if r == Some(true) {
        out.extend(local);
        CaseResult::Drawn
    } else if r == Some(false) {
        CaseResult::Waiting
    } else {
        CaseResult::NotHere
    }
}

/// `Some(true)` drawn, `Some(false)` a sheet is missing, `None` not a case here.
fn draw_inner(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> Option<bool> {
    let t = p.proj_type;
    let env = ctx.env;
    let pc = ctx.projectile_color;
    let dir = (ctx.flip, false);
    let tex = ctx.tex;
    let (tw, th) = ctx.tex_size;
    let full = [0f32, 0f32, tw as f32, th as f32];
    let gfx = [0f32, p.gfx_offset_y];
    macro_rules! need {
        ($name:expr) => {
            match sheet(env, $name) {
                Some(s) => s,
                None => return Some(false),
            }
        };
    }
    // 31750.
    if t == 713 {
        return Some(true);
    }
    // 31754-31798.
    if t == 754 {
        let mut rectangle5 = frame(ctx.tex_size, 5, 2, p.frame, 0);
        rectangle5[2] -= 2;
        rectangle5[3] -= 2;
        let mut origin10 = [(rectangle5[2] / 2) as f32, 0f32];
        let y12 = p.position[1];
        let num205 = p.ai[0] + 8f32 + 2f32 - rectangle5[3] as f32 + 2f32;
        let top = top(p);
        if p.ai[1] == 2f32 {
            rectangle5 = frame(ctx.tex_size, 5, 2, 4, 0);
            rectangle5[2] -= 2;
            rectangle5[3] -= 2;
            origin10 = [(rectangle5[2] / 2) as f32, 0f32];
            let lx = (top[0] + (rectangle5[2] / 2) as f32) as i32 / 16;
            let ly = ((num205 - 2f32 + (rectangle5[3] / 2) as f32) / 16f32) as i32;
            let alpha2 = get_alpha(p, light(p, env, lx, ly));
            let pos = add(sub([top[0], num205 - 2f32], p.screen), gfx);
            put(out, tex, rf(rectangle5), pos, alpha2, p.rotation, origin10, [p.scale, p.scale], dir);
            return Some(true);
        }
        let mut num206 = y12;
        while num206 < num205 {
            let mut vector42 = top;
            vector42[1] = num206;
            let mut value22 = rectangle5;
            let num207 = num205 - num206;
            if num207 < value22[3] as f32 {
                value22[3] = num207 as i32;
            }
            let lx = (vector42[0] + (value22[2] / 2) as f32) as i32 / 16;
            let ly = ((vector42[1] + (value22[3] / 2) as f32) / 16f32) as i32;
            let alpha2 = get_alpha(p, light(p, env, lx, ly));
            put(out, tex, rf(value22), add(sub(vector42, p.screen), gfx), alpha2, p.rotation, origin10, [p.scale, p.scale], dir);
            if rectangle5[1] == 0 {
                rectangle5[1] += rectangle5[3] + 2;
            }
            num206 += rectangle5[3] as f32;
        }
        rectangle5 = frame(ctx.tex_size, 5, 2, 4, 0);
        rectangle5[2] -= 2;
        rectangle5[3] -= 2;
        origin10 = [(rectangle5[2] / 2) as f32, 0f32];
        let lx = (top[0] + (rectangle5[2] / 2) as f32) as i32 / 16;
        let ly = ((num205 - 2f32 + (rectangle5[3] / 2) as f32) / 16f32) as i32;
        let alpha2 = get_alpha(p, light(p, env, lx, ly));
        let pos = add(sub([top[0], num205 - 2f32], p.screen), gfx);
        put(out, tex, rf(rectangle5), pos, alpha2, p.rotation, origin10, [p.scale, p.scale], dir);
        return Some(true);
    }
    // 31800-31853.
    if t == 12 || t == 728 || t == 955 {
        let (value24, vsize) = need!("Images/Extra_91");
        let origin11 = [tw as f32 / 2f32, th as f32 / 2f32];
        let alpha3 = get_alpha(p, pc);
        let value25 = [0f32, 0f32, vsize.0 as f32, vsize.1 as f32];
        let origin12 = [vsize.0 as f32 / 2f32, 10f32];
        let vector43 = gfx;
        let spinningpoint = [0f32, -10f32];
        let num208 = env.time_for_visual_effects as f32 / 60f32;
        let vector44 = add(center(p), p.velocity);
        let mut color49 = cmul(BLUE, 0.2f32);
        let mut color50 = cmul(WHITE, 0.5f32);
        color50[3] = 0;
        let mut num209 = 0f32;
        if env.tenth_anniversary_world {
            color49 = cmul(HOT_PINK, 0.3f32);
            color50 = cmul(WHITE, 0.75f32);
            color50[3] = 0;
            num209 = -0.1f32;
        }
        if t == 728 {
            color49 = cmul(ORANGE, 0.2f32);
            color50 = cmul(GOLD, 0.5f32);
            color50[3] = 50;
            num209 = -0.2f32;
        }
        let color51 = with_a(color49, 0);
        let color52 = with_a(color49, 0);
        let color53 = with_a(color49, 0);
        let rot = to_rotation(p.velocity) + PI / 2f32;
        let base = add(sub(vector44, p.screen), vector43);
        let one = |s: f32| [s, s];
        put(out, value24, value25, add(base, rotated_by(spinningpoint, (PI * 2f32 * num208) as f64)), color51, rot, origin12, one(1.5f32 + num209), (false, false));
        put(out, value24, value25, add(base, rotated_by(spinningpoint, (PI * 2f32 * num208 + PI * 2f32 / 3f32) as f64)), color52, rot, origin12, one(1.1f32 + num209), (false, false));
        put(out, value24, value25, add(base, rotated_by(spinningpoint, (PI * 2f32 * num208 + 4.1887903f32) as f64)), color53, rot, origin12, one(1.3f32 + num209), (false, false));
        let vector45 = sub(center(p), mul(p.velocity, 0.5f32));
        let mut num210 = 0f32;
        while num210 < 1f32 {
            let mut num211 = num208 % 0.5f32 / 0.5f32;
            num211 = (num211 + num210) % 1f32;
            let mut num212 = num211 * 2f32;
            if num212 > 1f32 {
                num212 = 2f32 - num212;
            }
            put(out, value24, value25, add(sub(vector45, p.screen), vector43), cmul(color50, num212), rot, origin12, one(0.3f32 + num211 * 0.5f32), (false, false));
            num210 += 0.5f32;
        }
        put(out, tex, full, add(sub(center(p), p.screen), gfx), alpha3, p.rotation, origin11, one(p.scale + 0.1f32), dir);
        return Some(true);
    }
    // 31855-31869 (756), 31871-31891 (961).
    if t == 756 || t == 961 {
        let (e98, esize) = need!("Images/Extra_98");
        let (rows, from, to) = if t == 756 { (6, 35f32, 35f32 - 5f32) } else { (5, 30f32, 25f32) };
        let value27 = frame(ctx.tex_size, 1, rows, 0, p.frame);
        let origin13 = [16f32, (value27[3] / 2) as f32];
        let alpha4 = get_alpha(p, pc);
        let mut scale2 = [p.scale, p.scale];
        let lerp_value4 = lerp_value(from, to, p.ai[0], true);
        scale2[1] *= lerp_value4;
        let vector46 = [unit(pc[0]), unit(pc[1]), unit(pc[2]), unit(pc[3])];
        let base = [67u8, 17, 17, 255];
        let vector47 = [unit(base[0]) * vector46[0], unit(base[1]) * vector46[1], unit(base[2]) * vector46[2], unit(base[3]) * vector46[3]];
        let c = cmul(get_alpha(p, color_f(vector47[0], vector47[1], vector47[2], vector47[3])), 1f32);
        let epos = sub(add(sub(center(p), p.screen), gfx), mul(mul(p.velocity, p.scale), 0.5f32));
        let efull = [0f32, 0f32, esize.0 as f32, esize.1 as f32];
        put(out, e98, efull, epos, c, p.rotation + PI / 2f32, [esize.0 as f32 / 2f32, esize.1 as f32 / 2f32], [p.scale * 0.9f32, p.scale * 0.9f32], dir);
        let body = add(sub(center(p), p.screen), gfx);
        if t == 961 {
            let mut color54 = cmul(get_alpha(p, WHITE), remap(p.ai[0], 0f32, 20f32, 0.5f32, 0f32));
            color54[3] = 0;
            for num213 in 0..4 {
                let off = mulv(mul(rotated_by(rot_vec(p.rotation), (PI / 2f32 * num213 as f32) as f64), 2f32), scale2);
                put(out, tex, rf(value27), add(body, off), color54, p.rotation, origin13, scale2, dir);
            }
        }
        put(out, tex, rf(value27), body, alpha4, p.rotation, origin13, scale2, dir);
        return Some(true);
    }
    // 31893-31908.
    if t == 1041 {
        let value31 = frame(ctx.tex_size, 1, 8, 0, p.frame);
        let origin15 = [16f32, (value31[3] / 2) as f32];
        let alpha6 = get_alpha(p, pc);
        let mut scale3 = [p.scale, p.scale];
        let lerp_value6 = lerp_value(30f32, 25f32, p.ai[0], true);
        scale3[1] *= lerp_value6;
        // The unused `color55` (GetAlpha(White) * Remap(ai[0], 0, 17, 1, 0)) draws nothing.
        put(out, tex, rf(value31), add(sub(center(p), p.screen), gfx), alpha6, p.rotation, origin15, scale3, dir);
        return Some(true);
    }
    // 31910-32086.
    if matches!(t, 723 | 726 | 725 | 724 | 9 | 1133) {
        let (value33, vsize) = need!("Images/Extra_91");
        let origin16 = [tw as f32 / 2f32, th as f32 / 2f32];
        let mut color56 = get_alpha(p, pc);
        let value34 = [0f32, 0f32, vsize.0 as f32, vsize.1 as f32];
        let origin17 = [vsize.0 as f32 / 2f32, 10f32];
        let mut vector52 = gfx;
        let mut spinningpoint2 = [0f32, -5f32];
        let num215 = env.time_for_visual_effects as f32 / 60f32;
        let mut vector53 = add(center(p), p.velocity);
        let mut num216 = 1.5f32;
        let mut num217 = 1.1f32;
        let mut num218 = 1.3f32;
        let mut color57 = cmul(BLUE, 0.1f32);
        let mut color58 = cmul(WHITE, 0.3f32);
        color58[3] = 0;
        let mut a = 0u8;
        let mut num219 = 1f32;
        let mut flag31 = true;
        let mut num220 = p.scale + 0.1f32;
        if t == 1133 {
            let value35 = [255, 215, 60, 255];
            let value36 = [70, 255, 40, 255];
            color57 = cmul(clerp(value35, value36, 0.2f32), 0.32f32);
            color58 = cmul(clerp(value35, value36, 0.8f32), 0.32f32);
            a = 50;
            let num221 = 0.5f32;
            num216 -= num221;
            num217 -= num221;
            num218 -= num221;
            vector52 = add(vector52, mul(safe_normalize(p.velocity), -8f32));
        }
        if t == 726 {
            let color59 = [180, 20, 255, 255];
            color57 = cmul(color59, 0.3f32);
            color58 = cmul(color59, 0.3f32);
            a = 60;
            let num222 = 0.6f32;
            num216 -= num222;
            num217 -= num222;
            num218 -= num222;
        }
        if t == 725 {
            let value37 = [255, 80, 255, 255];
            let value38 = [255, 255, 0, 255];
            color57 = cmul(clerp(value37, value38, 0.2f32), 0.3f32);
            color58 = cmul(clerp(value37, value38, 0.8f32), 0.4f32);
            a = 50;
            let num223 = 0.5f32;
            num216 -= num223;
            num217 -= num223;
            num218 -= num223;
        }
        if t == 724 {
            // `Color.Lerp(Black, Orange, 0.75f)` and `Color.Lerp(Black, Yellow, 0.5f)` are overwritten.
            let value39 = cmul(ORANGE, 0.75f32);
            let color60 = cmul(YELLOW, 0.5f32);
            color57 = cmul(clerp(value39, color60, 0.2f32), 0.3f32);
            color58 = cmul(clerp(value39, color60, 0.8f32), 0.4f32);
            a = 0;
            let num224 = 0.5f32;
            num216 -= num224;
            num217 -= num224;
            num218 -= num224;
        }
        if t == 9 {
            num216 = 0.9f32;
            num217 = 0f32;
            num218 = 0f32;
            flag31 = false;
            spinningpoint2 = [0f32, 0f32];
            vector52 = add(vector52, mul(safe_normalize(p.velocity), 8f32));
            num219 *= 0.75f32;
            vector53 = sub(vector53, p.velocity);
            let mut value40 = [194, 22, 134, 255];
            value40 = cmul(value40, 0.75f32);
            value40[3] /= 2;
            let mut value41 = clerp(GOLD, WHITE, 0.5f32);
            value41[3] /= 4;
            value41 = cmul(value41, 0.85f32);
            value41 = cmul(value41, 0.75f32);
            let gold = with_a(GOLD, 180);
            let value42 = [194, 22, 134, 127];
            let value43 = cmul(cmul([180, 20, 255, 255], 0.75f32), 0.3f32);
            let value44 = cmul(cmul([255, 255, 255, 0], 0.5f32), 0.3f32);
            let num225 = 0.5f32;
            let mut num226 = p.rotation * num225 % (PI * 2f32);
            if num226 < 0f32 {
                num226 += PI * 2f32;
            }
            num226 /= PI * 2f32;
            let mut num227 = remap(num226, 0.15f32, 0.5f32, 0f32, 1f32) * remap(num226, 0.5f32, 0.85f32, 1f32, 0f32);
            num227 = 1f32 - num227;
            color56 = clerp(gold, value42, num227);
            color57 = clerp(value40, value43, num227);
            color58 = clerp(value41, value44, num227);
            num220 += num227 * 0.2f32;
        }
        // 31996-32030: the 1037/1049 block inside this case is unreachable (the case's condition excludes both types).
        let mut color61 = color57;
        let mut color62 = color57;
        let mut color63 = color57;
        if flag31 {
            color61[3] = a;
            color62[3] = a;
            color63[3] = a;
        }
        let rot = to_rotation(p.velocity) + PI / 2f32;
        let base = add(sub(vector53, p.screen), vector52);
        let one = |s: f32| [s, s];
        put(out, value33, value34, add(base, rotated_by(spinningpoint2, (PI * 2f32 * num215) as f64)), color61, rot, origin17, one(num216), (false, false));
        put(out, value33, value34, add(base, rotated_by(spinningpoint2, (PI * 2f32 * num215 + PI * 2f32 / 3f32) as f64)), color62, rot, origin17, one(num217), (false, false));
        put(out, value33, value34, add(base, rotated_by(spinningpoint2, (PI * 2f32 * num215 + 4.1887903f32) as f64)), color63, rot, origin17, one(num218), (false, false));
        let vector54 = sub(center(p), mul(p.velocity, 0.5f32));
        let mut num232 = 0f32;
        while num232 < 1f32 {
            let mut num233 = num215 % 0.5f32 / 0.5f32;
            num233 = (num233 + num232) % 1f32;
            let mut num234 = num233 * 2f32;
            if num234 > 1f32 {
                num234 = 2f32 - num234;
            }
            put(out, value33, value34, add(sub(vector54, p.screen), vector52), cmul(color58, num234), rot, origin17, one((0.5f32 + num233 * 0.5f32) * num219), (false, false));
            num232 += 0.5f32;
        }
        put(out, tex, full, add(sub(center(p), p.screen), gfx), color56, p.rotation, origin16, one(num220), dir);
        return Some(true);
    }
    // 32088-32130.
    if t == 674 {
        let (value50, s60) = need!("Images/Extra_60");
        let (e59, s59) = need!("Images/Extra_59");
        let origin18 = [66f32, 86f32];
        let position7 = sub(center(p), p.screen);
        let mut one = mul([4f32, 1f32], 1.4f32);
        let mut color64: Rgba = [115, 0, 155, 0];
        let mut color65: Rgba = [255, 180, 255, 0];
        let mut num235 = 0f32;
        if p.ai[0] < 30f32 {
            num235 = lerp_value(0f32, 30f32, p.ai[0], true);
        } else if p.ai[0] < 40f32 {
            num235 = 1f32 + lerp_value(30f32, 40f32, p.ai[0], true);
        }
        let mut vector55 = [1f32, 1f32];
        let vector56 = [0.8f32, 2f32];
        if num235 < 1f32 {
            vector55[0] *= num235;
        }
        one = mul(one, num235);
        if num235 < 1f32 {
            color64 = cmul(color64, num235);
            color65 = cmul(color65, num235);
        }
        if num235 > 1.5f32 {
            let lerp_value7 = lerp_value(2f32, 1.5f32, num235, true);
            color64 = cmul(color64, lerp_value7);
            color65 = cmul(color65, lerp_value7);
        }
        let num236 = 0.42f32;
        color64 = cmul(color64, num236);
        color65 = cmul(color65, num236);
        let f60 = [0f32, 0f32, s60.0 as f32, s60.1 as f32];
        let f59 = [0f32, 0f32, s59.0 as f32, s59.1 as f32];
        put(out, value50, f60, position7, color64, 0f32, origin18, mulv(one, vector55), (false, false));
        put(out, value50, f60, position7, color65, 0f32, origin18, mulv(one, vector56), (false, false));
        put(out, e59, f59, position7, color64, 0f32, origin18, mulv(mulv(one, vector55), [1f32, 0.3f32]), (false, false));
        return Some(true);
    }
    // 32132-32158.
    if t == 440 || t == 449 || t == 606 {
        let sx = p.screen[0] as i32 - 500;
        let sy = p.screen[1] as i32 - 500;
        let sw = env.screen_size[0] + 1000;
        let sh = env.screen_size[1] + 1000;
        let (px, py) = (p.position[0] as i32, p.position[1] as i32);
        // `Rectangle.Intersects`.
        let intersects = sx < px + p.width && px < sx + sw && sy < py + p.height && py < sy + sh;
        if intersects {
            let vector57 = [
                p.position[0] - p.screen[0] + ctx.num153 + ctx.num152 as f32,
                p.position[1] - p.screen[1] + (p.height / 2) as f32 + p.gfx_offset_y,
            ];
            let mut num237 = 100f32;
            let mut num238 = 3f32;
            if t == 606 {
                num237 = 150f32;
                num238 = 3f32;
            }
            if p.ai[1] == 1f32 {
                num237 = (p.local_ai[0] as i32) as f32;
            }
            let n = p.local_ai[0] as i32;
            let origin = [ctx.num153, (p.height / 2 + ctx.num151) as f32];
            for num239 in 1..=n {
                let vector58 = mul(mul(normalize(p.velocity), num239 as f32), num238);
                let mut alpha7 = get_alpha(p, pc);
                alpha7 = cmul(alpha7, (num237 - num239 as f32) / num237);
                alpha7[3] = 0;
                put(out, tex, full, sub(vector57, vector58), alpha7, p.rotation, origin, [p.scale, p.scale], dir);
            }
        }
        return Some(true);
    }
    // 32160 (85): `DrawProj_Flamethrower`; 32165 (1106): `DrawProj_Flamethrower_Foxsparks`.
    if t == 85 || t == 1106 {
        flamethrower(p, ctx, t == 1106, out);
        return Some(true);
    }
    // 32170-32221.
    if t == 687 {
        let center5 = sub(center(p), p.screen);
        let num240 = 40f32;
        let num241 = num240 * 2f32;
        let num242 = p.frame_counter as f32 / num240;
        let color66: Rgba = [255, 255, 255, 0];
        let color67: Rgba = [180, 30, 30, 200];
        let color68: Rgba = [0, 0, 0, 30];
        let mut seed = 1u64;
        let mut num243 = 0f32;
        while num243 < 15f32 {
            let num244 = random_float(&mut seed) * 0.25f32 - 0.125f32;
            let vector59 = rot_vec(p.rotation + num244);
            let value53 = add(center5, mul(vector59, 400f32));
            let mut num245 = num242 + num243 * (1f32 / 15f32);
            let num246 = (num245 / (1f32 / 15f32)) as i32;
            num245 %= 1f32;
            let fc = p.frame_counter as f32;
            if (!(num245 > num242 % 1f32) || !(fc < num240)) && (!(num245 < num242 % 1f32) || !(fc >= num241 - num240)) {
                let transparent = if num245 < 0.1f32 {
                    clerp(TRANSPARENT, color66, lerp_value(0f32, 0.1f32, num245, true))
                } else if num245 < 0.35f32 {
                    color66
                } else if num245 < 0.7f32 {
                    clerp(color66, color67, lerp_value(0.35f32, 0.7f32, num245, true))
                } else if num245 < 0.9f32 {
                    clerp(color67, color68, lerp_value(0.7f32, 0.9f32, num245, true))
                } else if !(num245 < 1f32) {
                    TRANSPARENT
                } else {
                    clerp(color68, TRANSPARENT, lerp_value(0.9f32, 1f32, num245, true))
                };
                let mut num247 = 0.9f32 + num245 * 0.8f32;
                num247 *= num247;
                num247 *= 0.8f32;
                let position8 = [smooth_step(center5[0], value53[0], num245), smooth_step(center5[1], value53[1], num245)];
                let rectangle8 = frame(ctx.tex_size, 1, 7, 0, (num245 * 7f32) as i32);
                let rot = p.rotation + PI * 2f32 * (num245 + p.global_time * 1.2f32) * 0.2f32 + num246 as f32 * (PI * 2f32 / 5f32);
                put(out, tex, rf(rectangle8), position8, transparent, rot, div(size_of(rectangle8), 2f32), [num247, num247], (false, false));
            }
            num243 += 1f32;
        }
        return Some(true);
    }
    // 32513-32551.
    if t == 586 {
        let mut num263 = 300f32;
        if p.ai[0] >= 100f32 {
            num263 = lerp(300f32, 600f32, (p.ai[0] - 100f32) / 200f32);
        }
        if num263 > 600f32 {
            num263 = 600f32;
        }
        if p.ai[0] >= 500f32 {
            num263 = lerp(600f32, 1200f32, (p.ai[0] - 500f32) / 100f32);
        }
        let rotation25 = p.rotation;
        let num264 = (p.ai[0] / 6f32) as i32;
        let spinningpoint3 = [0f32, 0f32 - num263];
        let tile = |v: V| ((v[0] as i32) >> 4, (v[1] as i32) >> 4);
        let mut num265 = 0;
        while (num265 as f32) < 10f32 {
            let rectangle9 = frame(ctx.tex_size, 1, 5, 0, (num264 + num265) % 5);
            let num266 = rotation25 + PI / 5f32 * num265 as f32;
            let vector60 = add(div(rotated_by(spinningpoint3, num266 as f64), 3f32), center(p));
            let (lx, ly) = tile(vector60);
            let mut alpha8 = get_alpha(p, light(p, env, lx, ly));
            alpha8[3] /= 2;
            put(out, tex, rf(rectangle9), sub(vector60, p.screen), alpha8, num266, div(size_of(rectangle9), 2f32), [p.scale, p.scale], (false, false));
            num265 += 1;
        }
        let mut num267 = 0;
        while (num267 as f32) < 20f32 {
            let rectangle10 = frame(ctx.tex_size, 1, 5, 0, (num264 + num267) % 5);
            let mut num268 = 0f32 - rotation25 + PI / 10f32 * num267 as f32;
            num268 *= 2f32;
            let vector61 = add(rotated_by(spinningpoint3, num268 as f64), center(p));
            let (lx, ly) = tile(vector61);
            let mut alpha8 = get_alpha(p, light(p, env, lx, ly));
            alpha8[3] /= 2;
            put(out, tex, rf(rectangle10), sub(vector61, p.screen), alpha8, num268, div(size_of(rectangle10), 2f32), [p.scale, p.scale], (false, false));
            num267 += 1;
        }
        return Some(true);
    }
    // 32553-32566.
    if t == 536 || t == 607 {
        let mut flag35 = true;
        if t == 536 && p.local_ai[0] == 0f32 {
            flag35 = false;
        }
        if flag35 {
            let position13 = sub(add(add(p.position, div([p.width as f32, p.height as f32], 2f32)), [0f32 * p.gfx_offset_y, 1f32 * p.gfx_offset_y]), p.screen);
            let scale = [1f32, length(p.velocity) / th as f32];
            let origin = rect_bottom([0, 0, tw, th]);
            put(out, tex, full, position13, get_alpha(p, pc), p.rotation, origin, scale, dir);
        }
        return Some(true);
    }
    // 32568-32588.
    if t == 591 {
        let (value61, nsize) = need!("Images/NPC_139");
        let position14 = sub(add(add(p.position, div([p.width as f32, p.height as f32], 2f32)), [0f32 * p.gfx_offset_y, 1f32 * p.gfx_offset_y]), p.screen);
        let scale4 = [1f32, length(p.velocity) / th as f32];
        let flag36 = p.velocity[0] >= 0f32;
        let rotation26 = to_rotation(p.velocity) + PI;
        let effects2 = (false, flag36);
        let opacity = 1f32 - p.alpha as f32 / 255f32;
        let from_value = 1f32 - opacity;
        let num269 = remap(from_value, 0f32, 0.2f32, 0f32, 1f32) * remap(from_value, 0.2f32, 1f32, 1f32, 0f32);
        let nfull = [0f32, 0f32, nsize.0 as f32, nsize.1 as f32];
        put(out, value61, nfull, position14, cmul(pc, num269), rotation26, div([nsize.0 as f32, nsize.1 as f32], 2f32), [0.65f32, 0.65f32], effects2);
        let color71 = cmul([255, 189, 163, 127], num269);
        let color72 = cmul([255, 21, 21, 127], num269);
        let mut rectangle11 = frame(ctx.tex_size, 2, 1, 0, 0);
        let origin19 = rect_bottom(rectangle11);
        put(out, tex, rf(rectangle11), position14, color71, p.rotation, origin19, scale4, dir);
        rectangle11 = frame(ctx.tex_size, 2, 1, 1, 0);
        put(out, tex, rf(rectangle11), position14, color72, p.rotation, origin19, scale4, dir);
        return Some(true);
    }
    // 32590-32629.
    if t == 688 || t == 689 || t == 690 {
        let (glow_name, extra_name) = match t {
            688 => ("Images/Glow_228", "Images/Extra_86"),
            689 => ("Images/Glow_229", "Images/Extra_87"),
            _ => ("Images/Glow_230", "Images/Extra_88"),
        };
        let (texture2_d2, _) = need!(glow_name);
        let (texture2_d3, esize) = need!(extra_name);
        let position15 = sub(add(top(p), [0f32 * p.gfx_offset_y, 1f32 * p.gfx_offset_y]), p.screen);
        let mut rectangle12 = frame(ctx.tex_size, 1, proj_frames(t), 0, p.frame);
        let mut origin20 = mulv(size_of(rectangle12), [0.5f32, 0f32]);
        let color73 = clerp(get_alpha(p, pc), WHITE, 0.5f32);
        let color74 = with_a(color73, 127);
        put(out, tex, rf(rectangle12), position15, color73, p.rotation, origin20, [p.scale, p.scale], dir);
        put(out, texture2_d2, rf(rectangle12), position15, color74, p.rotation, origin20, [p.scale, p.scale], dir);
        if p.ai[2] != 1f32 {
            let position16 = sub(add(center(p), [0f32 * p.gfx_offset_y, 1f32 * p.gfx_offset_y]), p.screen);
            rectangle12 = [0, 0, esize.0, esize.1];
            origin20 = mulv(size_of(rectangle12), [0.5f32, 1f32]);
            origin20[1] -= 2f32;
            put(out, texture2_d3, rf(rectangle12), position16, color73, p.rotation, origin20, [p.scale, p.scale], dir);
        }
        return Some(true);
    }
    // 32631-32646.
    if t == 694 || t == 695 || t == 696 {
        let position17 = sub(add(bottom(p), [0f32 * p.gfx_offset_y, 1f32 * p.gfx_offset_y]), p.screen);
        let rectangle13 = frame(ctx.tex_size, 1, proj_frames(t), 0, p.frame);
        let mut origin21 = mulv(size_of(rectangle13), [0.5f32, 1f32]);
        origin21[1] -= 8f32;
        if (t - 694) as u32 <= 1 {
            origin21[0] += 3f32;
        }
        let color75 = clerp(get_alpha(p, pc), WHITE, 0f32);
        put(out, tex, rf(rectangle13), position17, color75, p.rotation, origin21, [p.scale, p.scale], dir);
        put(out, tex, rf(rectangle13), position17, cmul(color75, 0.3f32), p.rotation, origin21, [p.scale * 1.1f32, p.scale * 1.1f32], dir);
        return Some(true);
    }
    // 32648-32666 (409), 32668-32687 (437).
    if t == 409 || t == 437 {
        let num270 = th / proj_frames(t);
        let y13 = num270 * p.frame;
        let num271 = 10;
        let num272 = 2;
        let value65 = if t == 409 { 0.5f32 } else { 0.2f32 };
        let src = [0f32, y13 as f32, tw as f32, num270 as f32];
        let origin = [tw as f32 / 2f32, num270 as f32 / 2f32];
        let mut num273 = 1;
        while num273 < num271 {
            // Vanilla indexes `oldPos[num273]`; a shorter trail would throw there.
            let Some(old) = p.trail.get(num273 as usize) else { break };
            let mut new_color = get_alpha(p, pc);
            new_color = cmul(new_color, (num271 - num273) as f32 / 15f32);
            let pos = add(sub(add(old.pos, div([p.width as f32, p.height as f32], 2f32)), p.screen), gfx);
            let s = lerp(p.scale, value65, num273 as f32 / 15f32);
            put(out, tex, src, pos, new_color, p.rotation, origin, [s, s], dir);
            num273 += num272;
        }
        let body = add(sub(center(p), p.screen), gfx);
        if t == 409 {
            put(out, tex, src, body, get_alpha(p, pc), p.rotation, origin, [p.scale, p.scale], dir);
        } else {
            let s = p.scale + 0.2f32;
            put(out, tex, src, body, WHITE, p.rotation, origin, [s, s], dir);
            put(out, tex, src, body, get_alpha(p, WHITE), p.rotation, origin, [s, s], dir);
        }
        return Some(true);
    }
    // 32689-32695.
    if t == 384 || t == 386 {
        let num278 = th / proj_frames(t);
        let y15 = num278 * p.frame;
        let src = [0f32, y15 as f32, tw as f32, num278 as f32];
        put(out, tex, src, add(sub(center(p), p.screen), gfx), get_alpha(p, pc), p.rotation, [tw as f32 / 2f32, num278 as f32 / 2f32], [p.scale, p.scale], dir);
        return Some(true);
    }
    // 32697-32817, but 460 (draws projectile 461 inside): routed away. 600 (the portal colour) since 2026-12-11.
    if matches!(t, 439 | 460 | 600 | 615 | 630 | 633 | 705 | 714) {
        let player = &p.owner;
        let mut dir = dir;
        let glow = match t {
            439 => Some(need!("Images/Glow_35")),
            460 => Some(need!("Images/Glow_102")),
            600 => Some(need!("Images/Glow_173")),
            615 => Some(need!("Images/Glow_192")),
            630 => Some(need!("Images/Glow_200")),
            _ => None,
        };
        let extra65 = if t == 630 { Some(need!("Images/Extra_65")) } else { None };
        let item3930 = if t == 714 { Some(need!("Images/Item_3930")) } else { None };
        let mut value69 = (tex, ctx.tex_size);
        if player.grav_dir == -1f32 {
            if t == 705 {
                dir.1 = true;
            }
            if t == 615 || t == 714 {
                if player.direction == 1 {
                    dir = (false, true);
                } else if player.direction == -1 {
                    dir = (true, true);
                }
            } else if t == 439 || t == 600 {
                if player.direction == 1 {
                    dir = (true, false);
                } else if player.direction == -1 {
                    dir = (false, false);
                }
            }
        }
        let num279 = th / proj_frames(t);
        let mut y16 = num279 * p.frame;
        let vector62 = floor_v(sub(add(add(p.position, div([p.width as f32, p.height as f32], 2f32)), [0f32 * p.gfx_offset_y, 1f32 * p.gfx_offset_y]), p.screen));
        let mut num280 = 1f32;
        let mut pc = pc;
        if player.shroomite_stealth && player.held_ranged {
            let mut num281 = player.stealth;
            if (num281 as f64) < 0.03 {
                num281 = 0.03f32;
            }
            pc = cmul(pc, num281);
            num280 = num281;
        }
        if player.set_vortex && player.held_ranged {
            let mut num282 = player.stealth;
            if (num282 as f64) < 0.03 {
                num282 = 0.03f32;
            }
            // `new Color(Vector4.Lerp(Vector4.One, new Vector4(0f, 0.12f, 0.16f, 0f), 1f - num282))`.
            let am = 1f32 - num282;
            let v = [lerp(1f32, 0f32, am), lerp(1f32, 0.12f32, am), lerp(1f32, 0.16f32, am), lerp(1f32, 0f32, am)];
            pc = mul_rgba(pc, color_f(v[0], v[1], v[2], v[3]));
            num280 = num282;
        }
        if t == 714 {
            y16 = 0;
            value69 = item3930.unwrap();
        }
        let vw = value69.1 .0;
        let origin = [vw as f32 / 2f32, num279 as f32 / 2f32];
        let src = [0f32, y16 as f32, vw as f32, num279 as f32];
        put(out, value69.0, src, vector62, get_alpha(p, pc), p.rotation, origin, [p.scale, p.scale], dir);
        if t == 439 {
            put(out, glow.unwrap().0, src, vector62, cmul([255, 255, 255, 0], num280), p.rotation, origin, [p.scale, p.scale], dir);
        } else if t == 600 {
            // Main.cs 32789: the glow mask 173 in `GetPortalColor(owner, ai[1])` with alpha 70 (no stealth scale).
            let mut portal = crate::proj_draw::portal_colour(p.owner.index, p.ai[1] as i32);
            portal[3] = 70;
            put(out, glow.unwrap().0, src, vector62, portal, p.rotation, origin, [p.scale, p.scale], dir);
        } else if t == 460 {
            // Then its beam (461), which the caller draws after it.
            if (p.rotation - PI / 2f32).abs() > PI / 2f32 {
                dir.1 = true;
            }
            put(out, glow.unwrap().0, src, vector62, [255, 255, 255, 0], p.rotation - PI / 2f32, origin, [p.scale, p.scale], dir);
        } else if t == 714 {
            y16 = num279 * p.frame;
            let mut color76 = hsl_to_rgb(p.ai[0] / 90f32 % 1f32, 1f32, 0.5f32);
            color76[3] = 120;
            let src = [0f32, y16 as f32, vw as f32, num279 as f32];
            put(out, tex, src, vector62, cmul(color76, num280), p.rotation, origin, [p.scale, p.scale], dir);
        } else if t == 615 {
            put(out, glow.unwrap().0, src, vector62, cmul([255, 255, 255, 127], num280), p.rotation, origin, [p.scale, p.scale], dir);
        } else if t == 630 {
            put(out, glow.unwrap().0, src, vector62, cmul([255, 255, 255, 127], num280), p.rotation, origin, [p.scale, p.scale], dir);
            if p.local_ai[0] > 0f32 {
                let frame_y = 6 - (p.local_ai[0] / 1f32) as i32;
                let (e65, esize) = extra65.unwrap();
                let r = frame(esize, 1, 6, 0, frame_y);
                let ox = if dir.0 { esize.0 as f32 } else { 0f32 };
                let pos = add(vector62, mul(normalize(p.velocity), 2f32));
                put(out, e65, rf(r), pos, cmul([255, 255, 255, 127], num280), p.rotation, [ox, num279 as f32 / 2f32 - 2f32], [p.scale, p.scale], dir);
            }
        } else if t == 633 {
            let mut num283 = ((PI * 2f32 * (p.ai[0] / 30f32)) as f64).cos() as f32 * 2f32 + 2f32;
            if p.ai[0] > 120f32 {
                num283 = 4f32;
            }
            let mut num284 = 0f32;
            while num284 < 4f32 {
                let off = mul(rotated_by([0f32, 1f32], (num284 * (PI * 2f32) / 4f32) as f64), num283);
                let c = cmul(mul_rgba(get_alpha(p, pc), [255, 255, 255, 0]), 0.03f32);
                put(out, value69.0, src, add(vector62, off), c, p.rotation, origin, [p.scale, p.scale], dir);
                num284 += 1f32;
            }
        }
        return Some(true);
    }
    // 32819-32827.
    if t == 442 {
        let (g37, _) = need!("Images/Glow_37");
        let num285 = th / proj_frames(t);
        let y17 = num285 * p.frame;
        let position18 = sub(add(add(p.position, div([p.width as f32, p.height as f32], 2f32)), [0f32 * p.gfx_offset_y, 1f32 * p.gfx_offset_y]), p.screen);
        let src = [0f32, y17 as f32, tw as f32, num285 as f32];
        let origin = [tw as f32 / 2f32, num285 as f32 / 2f32];
        put(out, tex, src, position18, get_alpha(p, pc), p.rotation, origin, [p.scale, p.scale], dir);
        put(out, g37, src, position18, cmul([255, 255, 255, 0], 1f32 - p.alpha as f32 / 255f32), p.rotation, origin, [p.scale, p.scale], dir);
        return Some(true);
    }
    // 32829-32856.
    if t == 447 {
        let (e4, esize) = need!("Images/Extra_4");
        let frames = proj_frames(t);
        let num286 = th / frames;
        let y18 = num286 * p.frame;
        let num287 = esize.1 / frames;
        let mut num288 = num287 * p.frame;
        let mut value73 = [0, num288, esize.0, num287];
        let vector63 = sub(add(add(p.position, div([p.width as f32, 0f32], 2f32)), [0f32 * p.gfx_offset_y, 1f32 * p.gfx_offset_y]), p.screen);
        let c = get_alpha(p, pc);
        put(out, e4, rf(value73), vector63, c, p.rotation, [(esize.0 / 2) as f32, 0f32], [p.scale, p.scale], dir);
        let mut num289 = p.height - num286 - 14;
        if num289 < 0 {
            num289 = 0;
        }
        if num289 > 0 {
            if num288 == num287 * 3 {
                num288 = num287 * 2;
            }
            let pos = add(vector63, [0f32 * (num287 - 1) as f32, 1f32 * (num287 - 1) as f32]);
            put(out, e4, rf([0, num288 + num287 - 1, esize.0, 1]), pos, c, p.rotation, [(esize.0 / 2) as f32, 0f32], [1f32, num289 as f32], dir);
        }
        value73[2] = tw;
        value73[1] = y18;
        let off = (num287 - 1 + num289) as f32;
        put(out, tex, rf(value73), add(vector63, [0f32 * off, 1f32 * off]), c, p.rotation, [tw as f32 / 2f32, 0f32], [p.scale, p.scale], dir);
        return Some(true);
    }
    // 32858-32894 (455), 32896-32926 (461).
    if t == 455 {
        if p.velocity == [0f32, 0f32] {
            return Some(true);
        }
        let (value75, s75) = need!("Images/Extra_21");
        let (value76, s76) = need!("Images/Extra_22");
        let mut num290 = p.local_ai[1];
        let color77 = cmul([255, 255, 255, 0], 0.9f32);
        put(out, tex, full, sub(center(p), p.screen), color77, p.rotation, [tw as f32 / 2f32, th as f32 / 2f32], [p.scale, p.scale], (false, false));
        num290 -= (th / 2 + s76.1) as f32 * p.scale;
        let mut center6 = center(p);
        center6 = add(center6, div(mul(mul(p.velocity, p.scale), th as f32), 2f32));
        if num290 > 0f32 {
            let mut num291 = 0f32;
            let mut value77 = [0, 16 * (p.time_left / 3 % 5), s75.0, 16];
            while num291 + 1f32 < num290 {
                if num290 - num291 < value77[3] as f32 {
                    value77[3] = (num290 - num291) as i32;
                }
                put(out, value75, rf(value77), sub(center6, p.screen), color77, p.rotation, [(value77[2] / 2) as f32, 0f32], [p.scale, p.scale], (false, false));
                num291 += value77[3] as f32 * p.scale;
                center6 = add(center6, mul(mul(p.velocity, value77[3] as f32), p.scale));
                value77[1] += 16;
                if value77[1] + value77[3] > s75.1 {
                    value77[1] = 0;
                }
            }
        }
        let f76 = [0f32, 0f32, s76.0 as f32, s76.1 as f32];
        put(out, value76, f76, sub(center6, p.screen), color77, p.rotation, rect_top([0, 0, s76.0, s76.1]), [p.scale, p.scale], (false, false));
        return Some(true);
    }
    if t == 461 {
        if p.velocity == [0f32, 0f32] {
            return Some(true);
        }
        let mut num292 = p.local_ai[1];
        let color78 = cmul([255, 255, 255, 0], 0.9f32);
        let mut rectangle14 = [0, 0, tw, 22];
        put(out, tex, rf(rectangle14), sub(floor_v(center(p)), p.screen), color78, p.rotation, div(size_of(rectangle14), 2f32), [p.scale, p.scale], (false, false));
        num292 -= 33f32 * p.scale;
        let mut vector64 = floor_v(center(p));
        vector64 = add(vector64, mul(mul(p.velocity, p.scale), 10.5f32));
        rectangle14 = [0, 25, tw, 28];
        if num292 > 0f32 {
            let mut num293 = 0f32;
            while num293 + 1f32 < num292 {
                if num292 - num293 < rectangle14[3] as f32 {
                    rectangle14[3] = (num292 - num293) as i32;
                }
                put(out, tex, rf(rectangle14), sub(vector64, p.screen), color78, p.rotation, [(rectangle14[2] / 2) as f32, 0f32], [p.scale, p.scale], (false, false));
                num293 += rectangle14[3] as f32 * p.scale;
                vector64 = add(vector64, mul(mul(p.velocity, rectangle14[3] as f32), p.scale));
            }
        }
        put(out, tex, rf([0, 56, tw, 22]), sub(vector64, p.screen), color78, p.rotation, rect_top([0, 0, tw, th]), [p.scale, p.scale], (false, false));
        return Some(true);
    }
    // 32977-33034.
    if t == 611 {
        let alpha9 = get_alpha(p, pc);
        if p.velocity == [0f32, 0f32] {
            return Some(true);
        }
        let mut num297 = length(p.velocity) + 16f32;
        let flag37 = num297 < 100f32;
        let vector69 = normalize(p.velocity);
        let mut rectangle15 = [0, 2, tw, 40];
        let rotation27 = p.rotation + PI;
        let o = sub(div(size_of(rectangle15), 2f32), mul([0f32, 1f32], 4f32));
        put(out, tex, rf(rectangle15), sub(floor_v(center(p)), p.screen), alpha9, rotation27, o, [p.scale, p.scale], (false, false));
        num297 -= 40f32 * p.scale;
        let mut vector70 = floor_v(center(p));
        vector70 = add(vector70, mul(mul(vector69, p.scale), 24f32));
        rectangle15 = [0, 68, tw, 18];
        if num297 > 0f32 {
            let mut num298 = 0f32;
            while num298 + 1f32 < num297 {
                if num297 - num298 < rectangle15[3] as f32 {
                    rectangle15[3] = (num297 - num298) as i32;
                }
                put(out, tex, rf(rectangle15), sub(vector70, p.screen), alpha9, rotation27, [(rectangle15[2] / 2) as f32, 0f32], [p.scale, p.scale], (false, false));
                num298 += rectangle15[3] as f32 * p.scale;
                vector70 = add(vector70, mul(mul(vector69, rectangle15[3] as f32), p.scale));
            }
        }
        let vector71 = vector70;
        vector70 = floor_v(center(p));
        vector70 = add(vector70, mul(mul(vector69, p.scale), 24f32));
        rectangle15 = [0, 46, tw, 18];
        let mut num299 = 18;
        if flag37 {
            num299 = 9;
        }
        let num300 = num297;
        if num297 > 0f32 {
            let mut num301 = 0f32;
            let num302 = num300 / num299 as f32;
            num301 += num302 * 0.25f32;
            vector70 = add(vector70, mul(mul(vector69, num302), 0.25f32));
            for num303 in 0..num299 {
                let mut num304 = num302;
                if num303 == 0 {
                    num304 *= 0.75f32;
                }
                put(out, tex, rf(rectangle15), sub(vector70, p.screen), alpha9, rotation27, [(rectangle15[2] / 2) as f32, 0f32], [p.scale, p.scale], (false, false));
                num301 += num304;
                vector70 = add(vector70, mul(vector69, num304));
            }
            let _ = num301;
        }
        put(out, tex, rf([0, 90, tw, 48]), sub(vector71, p.screen), alpha9, rotation27, rect_top([0, 0, tw, th]), [p.scale, p.scale], (false, false));
        return Some(true);
    }
    None
}

/// `Main.DrawProj_Flamethrower` (Main.cs 35772-35865, `foxsparks` false) and `DrawProj_Flamethrower_Foxsparks`
/// (35867-35960, its owner `theOwner` the projectile's owner), each in its own float order.
fn flamethrower(p: &ProjDraw, ctx: &Ctx, foxsparks: bool, out: &mut Vec<Sprite>) {
    let tex = ctx.tex;
    let flag = p.ai[0] == 1f32;
    let num = 60f32;
    let num2 = 12f32;
    let from_max = num + num2;
    let mut color: Rgba = [255, 80, 20, 200];
    let color2: Rgba;
    let color3: Rgba;
    let color4: Rgba;
    let num3 = 0.35f32;
    let num4 = 0.7f32;
    let num5 = 0.85f32;
    let mut num6 = if p.local_ai[0] > num - 10f32 { 0.175f32 } else { 0.2f32 };
    let mut flag2 = false;
    // In both methods the colour ramp is (Transparent, c1, c2 [held], c3, c4); here c1..c4 are named by the ramp.
    let (ramp1, ramp2, ramp3, ramp4);
    if !foxsparks {
        let mut c2 = [255, 255, 20, 70];
        let mut c3 = clerp([255, 80, 20, 100], c2, 0.25f32);
        let mut c4 = [80, 80, 80, 100];
        if flag {
            color = [95, 120, 255, 200];
            c2 = [50, 180, 255, 70];
            c3 = [95, 160, 255, 100];
            c4 = [33, 125, 202, 100];
        }
        color2 = c2;
        color3 = c3;
        color4 = c4;
        ramp1 = color;
        ramp2 = color2;
        ramp3 = color3;
        ramp4 = color4;
    } else {
        // Foxsparks: `color2` is the lerp, `color3` the grey, `color4` the blue that is held.
        color2 = clerp([255, 80, 20, 100], [255, 255, 20, 70], 0.25f32);
        color3 = [80, 80, 80, 100];
        num6 *= 0.7f32;
        flag2 = length(p.velocity) > 10f32;
        if flag2 {
            num6 *= 0.5f32;
        }
        color = [95, 120, 255, 200];
        color4 = [50, 180, 255, 70];
        ramp1 = color;
        ramp2 = color4;
        ramp3 = color2;
        ramp4 = color3;
    }
    let num9 = remap(p.local_ai[0], num, from_max, 1f32, 0f32);
    let num10 = p.local_ai[0].min(20f32);
    let num11 = remap(p.local_ai[0], 0f32, from_max, 0f32, 1f32);
    let mut num12 = remap(num11, 0.2f32, 0.5f32, 0.25f32, 1f32);
    if foxsparks {
        num12 *= 0.5f32;
        if flag2 {
            num12 *= 1.5f32;
        }
    }
    let rectangle = if !flag { frame(ctx.tex_size, 1, 7, 0, 3) } else { frame(ctx.tex_size, 1, 7, 0, remap(num11, 0.5f32, 1f32, 3f32, 5f32) as i32) };
    if !(num11 < 1f32) {
        return;
    }
    let src = rf(rectangle);
    let origin = div(size_of(rectangle), 2f32);
    let owner_center = [p.owner.position[0] + p.owner.width as f32 / 2f32, p.owner.position[1] + p.owner.height as f32 / 2f32];
    for i in 0..2 {
        let mut num13 = 1f32;
        while num13 >= 0f32 {
            let transparent = if num11 < 0.1f32 {
                clerp(TRANSPARENT, ramp1, lerp_value(0f32, 0.1f32, num11, true))
            } else if num11 < 0.2f32 {
                clerp(ramp1, ramp2, lerp_value(0.1f32, 0.2f32, num11, true))
            } else if num11 < num3 {
                ramp2
            } else if num11 < num4 {
                clerp(ramp2, ramp3, lerp_value(num3, num4, num11, true))
            } else if num11 < num5 {
                clerp(ramp3, ramp4, lerp_value(num4, num5, num11, true))
            } else if !(num11 < 1f32) {
                TRANSPARENT
            } else {
                clerp(ramp4, TRANSPARENT, lerp_value(num5, 1f32, num11, true))
            };
            let num14 = (1f32 - num13) * remap(num11, 0f32, 0.2f32, 0f32, 1f32);
            let mut vector = if !foxsparks {
                add(sub(center(p), p.screen), mul(mul(p.velocity, 0f32 - num10), num13))
            } else {
                let c = center(p);
                let d = sub(c, owner_center);
                let mut num15 = ((d[0] * d[0] + d[1] * d[1]) as f64).sqrt() as f32 / 120f32;
                if num15 > 1f32 {
                    num15 = 1f32;
                }
                let target = add(owner_center, mul(p.velocity, if flag2 { 3f32 } else { 6f32 }));
                let dir_to = safe_normalize(normalize(sub(target, c)));
                let v = mul(dir_to, 0f32 - length(p.velocity));
                add(sub(c, p.screen), mul(mul(mul(v, 0f32 - num10), num13), num15))
            };
            let color5 = cmul(transparent, num14);
            let mut color6 = color5;
            if !flag {
                color6[1] /= 2;
                color6[2] /= 2;
                color6[3] = (color5[3] as i32 as f32 + 80f32 * num14).min(255f32) as u8;
                if foxsparks {
                    let mut num16 = remap(p.local_ai[0], 20f32, from_max, 0f32, 1f32);
                    num16 *= num16 * num16;
                    vector = add(vector, mul([0f32, -46f32], num16));
                }
            }
            let num15 = 1f32 / num6 * (num13 + 1f32);
            let num16 = p.rotation + num13 * (PI / 2f32) + p.global_time * num15 * 2f32;
            let num17 = p.rotation - num13 * (PI / 2f32) - p.global_time * num15 * 2f32;
            match i {
                0 => {
                    let pos = add(vector, mul(mul(mul(p.velocity, 0f32 - num10), num6), 0.5f32));
                    put(out, tex, src, pos, cmul(cmul(color6, num9), 0.25f32), num16 + PI / 4f32, origin, [num12, num12], (false, false));
                    put(out, tex, src, vector, cmul(color6, num9), num17, origin, [num12, num12], (false, false));
                }
                _ => {
                    if !flag {
                        let pos = add(vector, mul(mul(mul(p.velocity, 0f32 - num10), num6), 0.2f32));
                        let s = num12 * 0.75f32;
                        put(out, tex, src, pos, cmul(cmul(color5, num9), 0.25f32), num16 + PI / 2f32, origin, [s, s], (false, false));
                        put(out, tex, src, vector, cmul(color5, num9), num17 + PI / 2f32, origin, [s, s], (false, false));
                    }
                }
            }
            num13 -= num6;
        }
    }
    let _ = (color2, color3, color4);
}
