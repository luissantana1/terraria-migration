//! The final branch's per-type cases of vanilla's `Main.DrawProjDirect`, part 2 (plan 69, 7d3b): pristine Main.cs
//! 33040-34736 (the 7d3b range of the sub-step table, 33040-34399, and the body of its last case, which runs on to
//! 34736), each case in vanilla's order and float order. Every case here ends with `return` in vanilla, which the
//! generated dispatch knows (`DRAW_PORTED_TERMINAL` in `tools/gen-proj-draw-tables.py`).
//!
//! Ported: 443/1110 (33121), 704 (33196), the type list of 33276 (90 types: the gem bolts, the bullets and their
//! afterimages, the boulders, the rockets 776-810, ...) and the type list of 33808 (the minions, sentries and pets of
//! `projFrames` sheets) but the types below. `DrawProj_StardustGuardianPunching` (Main.cs 36535-36569) is ported here
//! because 623's case calls it (as 7d3a ported the two flamethrower methods).
//!
//! Not ported (the dispatch still routes them away):
//! * 537 (33040) reads `npc[(int)ai[1]].gfxOffY` and 456 (33076) `npc[|ai[0]| - 1].Center`: an NPC slot's state, which
//!   the projectile draw input does not carry (a slot may also be inactive and hold a stale NPC in vanilla).
//! * 656/657 (33138): `Collision.ExpandVertically` over the world's tiles (not a projectile draw input).
//! * In 33808's list: 535 draws every projectile 536 of the same owner inside its draw (`DrawProj(num430)`) and 644 reads
//!   projectile 643 by `ProjectileKey` (the projectile list is not in the draw input); 764, 856 and 857 call
//!   `DrawProjWithStarryTrail` (7d6); 908 draws the owner's `PlayerTitaniumStormBuff` render target (the player's own
//!   rendering, not a projectile sheet).
//! * 602 has a case here (ported) but its `GetAlpha` portal colour (`Main.netMode`) still routes it away.
//!
//! Interactions skipped as in 7d2b's `DespawnItemIcon` block (they draw nothing; they are the local player's cursor and
//! petting, for the client's input UI): `TryPetting` of 1094, 1113, 1098 and 1123. Side effects skipped:
//! `_rainbowBoulderMusicFramesCounter = 6` (1047: the music system), the `LoadProjectile`/`LoadNPC` calls (the sheets come
//! from [`textures_of`]). Draw-time writes kept local: 590's `proj.frame = 3`, 1098/1123's `proj.direction` around their
//! emote bubbles.
//!
//! Draw-time `Main.rand` (896's glow jitter, 623's shake and `DrawProj_StardustGuardianPunching`): [`ProjDraw::rand`],
//! the client's own draw stream (`VALIDATION_RULES.md`, the draw-time row). `Main.TileFrameSeed` (1094/1113's jitter):
//! [`ProjEnv::tile_frame_seed`], the client's own copy. `Main.CurrentDrawnEntityShader` (623) and `Main.gamePaused`
//! (623, the punching) are [`ProjEnv::entity_shader`] and [`ProjEnv::game_paused`]: the native client has no dye
//! shaders yet (7g) and does not pause, so both are 0/false there.

use std::f32::consts::PI;

use trs_render::Sprite;

use crate::emote::{draw_temporary_bubble, sheet_vertical_frames, EmoteEnv, EmoteSheet, EntityPose};
use crate::npc_draw::{clerp, cmul, hsl_to_rgb, lerp_value, Rgba};
use crate::npc_draw_boss::{random_int, EMOTE_COUNT};
use crate::proj_draw::{get_alpha, opacity, ProjDraw, ProjEnv};
use crate::proj_draw_cases_a::{
    add, bottom, center, color_f, frame, length, lerp, mul, mul_rgba, put, remap, rf, rot_vec, rotated_by, sheet, sub,
    to_rotation, with_a, CaseResult, Ctx, V, GOLD, HOT_PINK, TRANSPARENT, WHITE,
};
use crate::proj_draw_tables::proj_frames;

/// The extra sheets a type's case here draws with (besides `Images/Projectile_<type>`), by asset name.
pub fn textures_of(t: i32) -> &'static [&'static str] {
    match t {
        1089 => &["Images/MagicPixel"],
        502 => &["Images/Projectile_250"],
        1047 => &["Images/Projectile_250", "Images/Extra_55"],
        1090 => &["Images/Projectile_1047", "Images/Projectile_250", "Images/Extra_55", "Images/Extra_283"],
        540 => &["Images/Extra_47"],
        578 | 579 | 641 | 617 => &["Images/Extra_50"],
        813 => &["Images/Extra_131"],
        1127 => &["Images/Extra_98"],
        464 => &["Images/Extra_35"],
        490 => &["Images/Extra_34"],
        1023 => &["Images/Glow_356", "Images/Extra_98"],
        616 => &["Images/Glow_193"],
        646 => &["Images/Glow_203"],
        647 => &["Images/Glow_204"],
        648 => &["Images/Glow_205"],
        649 => &["Images/Glow_206"],
        699 => &["Images/Glow_231"],
        707 | 708 => &["Images/Glow_232"],
        1130 => &["Images/NPC_4"],
        1094 | 1113 => &["Images/Extra_303", "Images/Extra_48"],
        963 => &["Images/Projectile_536"],
        539 => &["Images/Extra_46", "Images/Glow_140"],
        677 => &["Images/Extra_83"],
        678 => &["Images/Extra_84"],
        679 => &["Images/Extra_85"],
        896 => &["Images/Glow_278"],
        1098 | 1123 => &["Images/Glow_377", "Images/Extra_48"],
        889 => &["Images/Glow_276"],
        1038 | 1116 | 1119 => &["Images/Extra_98"],
        702 => &["Images/Flame_5"],
        663 => &["Images/Glow_221"],
        665 => &["Images/Glow_222"],
        667 => &["Images/Glow_223"],
        773 => &["Images/Glow_266"],
        602 => &["Images/Extra_60", "Images/Extra_59"],
        613 => &["Images/Glow_189"],
        614 => &["Images/Glow_190"],
        574 => &["Images/Glow_148"],
        691 => &["Images/Glow_235"],
        692 => &["Images/Glow_236"],
        693 => &["Images/Glow_237"],
        590 => &["Images/Glow_168"],
        623 => &["Images/Extra_46"],
        650 => &["Images/Extra_66"],
        _ => &[],
    }
}

/// `SpriteEffects` as (FlipHorizontally, FlipVertically).
type Fx = (bool, bool);

const DARK_ORANGE: Rgba = [255, 140, 0, 255];
const LIME_GREEN: Rgba = [50, 205, 50, 255];
const ROYAL_BLUE: Rgba = [65, 105, 225, 255];
const RED: Rgba = [255, 0, 0, 255];
const BLACK_OPAQUE: Rgba = [0, 0, 0, 255];

/// `Vector2.Lerp` (FNA: per component `v1 + (v2 - v1) * amount`).
fn vlerp(a: V, b: V, t: f32) -> V {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
/// `Vector2.Distance` (FNA: `(float)Math.Sqrt(dx * dx + dy * dy)`).
fn distance(a: V, b: V) -> f32 {
    let (x, y) = (a[0] - b[0], a[1] - b[1]);
    ((x * x + y * y) as f64).sqrt() as f32
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
/// `bool.ToDirectionInt()`.
fn dir_int(b: bool) -> i32 {
    if b {
        1
    } else {
        -1
    }
}
/// `proj.oldPos[k]` (zero outside the trail the draw input carries).
fn old_pos(p: &ProjDraw, k: usize) -> V {
    p.trail.get(k).map_or([0f32, 0f32], |q| q.pos)
}
fn old_rot(p: &ProjDraw, k: usize) -> f32 {
    p.trail.get(k).map_or(0f32, |q| q.rot)
}
/// `rect.Size() / 2f`.
fn half(r: [i32; 4]) -> V {
    [r[2] as f32 / 2f32, r[3] as f32 / 2f32]
}
/// `Projectile.GetCeleb2Color` (Projectile.cs 53478).
fn celeb2_color(p: &ProjDraw) -> Rgba {
    match p.ai[0] as i32 {
        0 => RED,
        1 => DARK_ORANGE,
        2 => GOLD,
        3 => LIME_GREEN,
        4 => ROYAL_BLUE,
        5 => [80, 20, 180, 255],
        6 => HOT_PINK,
        _ => TRANSPARENT,
    }
}
/// `Main.rgbToHsl` (Main.cs 49049).
pub(crate) fn rgb_to_hsl(c: Rgba) -> [f32; 3] {
    let num = c[0] as i32 as f32 / 255f32;
    let num2 = c[1] as i32 as f32 / 255f32;
    let num3 = c[2] as i32 as f32 / 255f32;
    let val = num.max(num2).max(num3);
    let val2 = num.min(num2).min(num3);
    let mut num4 = 0f32;
    let num5 = (val + val2) / 2f32;
    let y;
    if val == val2 {
        y = 0f32;
        num4 = 0f32;
    } else {
        let num6 = val - val2;
        y = if num5 as f64 > 0.5 { num6 / (2f32 - val - val2) } else { num6 / (val + val2) };
        if val == num {
            num4 = (num2 - num3) / num6 + (if num2 < num3 { 6 } else { 0 }) as f32;
        }
        if val == num2 {
            num4 = (num3 - num) / num6 + 2f32;
        }
        if val == num3 {
            num4 = (num - num2) / num6 + 4f32;
        }
        num4 /= 6f32;
    }
    [num4, y, num5]
}
/// `new Color(Vector3)` channel (truncated, clamped; as `dust_draw`).
fn v3_byte(v: f32) -> u8 {
    (v * 255f32).clamp(0f32, 255f32) as u8
}
/// `Lighting.GetColor(x, y, oldColor)` (Lighting.cs 202): the tile's light times the colour. The draw input carries the
/// light as a colour; its channels are the engine's vector times 255.
pub(crate) fn light_times(p: &ProjDraw, env: &ProjEnv, x: i32, y: i32, old: Rgba) -> Rgba {
    let l = match env.light_at {
        Some(f) => f(x, y),
        None => p.light,
    };
    let ch = |a: u8, b: u8| v3_byte(a as f32 / 255f32 * (b as f32 / 255f32));
    [ch(l[0], old[0]), ch(l[1], old[1]), ch(l[2], old[2]), 255]
}
/// `Color.A /= 2`.
fn half_a(mut c: Rgba) -> Rgba {
    c[3] /= 2;
    c
}
/// Runs `f` on the draw-time `Main.rand` ([`ProjDraw::rand`]; a stream seeded 0 when the input has none).
fn with_rand<R>(p: &ProjDraw, f: impl FnOnce(&mut trs_world::rng::UnifiedRandom) -> R) -> R {
    match p.rand {
        Some(r) => f(&mut r.borrow_mut()),
        None => f(&mut trs_world::rng::UnifiedRandom::new(0)),
    }
}
/// `Utils.NextVector2Circular(r, w, h)`: `NextVector2Unit() * new Vector2(w, h) * r.NextFloat()`.
pub(crate) fn next_vector2_circular(r: &mut trs_world::rng::UnifiedRandom, w: f32, h: f32) -> V {
    let unit = rot_vec(0f32 + PI * 2f32 * r.next_float());
    let v = [unit[0] * w, unit[1] * h];
    let k = r.next_float();
    [v[0] * k, v[1] * k]
}

/// `Main.DrawPrettyStarSparkle` (Main.cs 36054-36071): four `Extra_98` draws.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pretty_star(
    out: &mut Vec<Sprite>,
    extra98: (trs_render::TextureId, (i32, i32)),
    opacity: f32,
    dir: Fx,
    drawpos: V,
    draw_color: Rgba,
    shine_color: Rgba,
    flare_counter: f32,
    fade_in_start: f32,
    fade_in_end: f32,
    fade_out_start: f32,
    fade_out_end: f32,
    rotation: f32,
    scale: V,
    fatness: V,
) {
    let (value, size) = extra98;
    let mut color = cmul(cmul(shine_color, opacity), 0.5f32);
    color[3] = 0;
    let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
    let mut color2 = cmul(draw_color, 0.5f32);
    let num = lerp_value(fade_in_start, fade_in_end, flare_counter, true) * lerp_value(fade_out_end, fade_out_start, flare_counter, true);
    let vector = mul([fatness[0] * 0.5f32, scale[0]], num);
    let vector2 = mul([fatness[1] * 0.5f32, scale[1]], num);
    color = cmul(color, num);
    color2 = cmul(color2, num);
    let full = [0f32, 0f32, size.0 as f32, size.1 as f32];
    put(out, value, full, drawpos, color, PI / 2f32 + rotation, origin, vector, dir);
    put(out, value, full, drawpos, color, 0f32 + rotation, origin, vector2, dir);
    put(out, value, full, drawpos, color2, PI / 2f32 + rotation, origin, mul(vector, 0.6f32), dir);
    put(out, value, full, drawpos, color2, 0f32 + rotation, origin, mul(vector2, 0.6f32), dir);
}

/// The case of `p` in Main.cs 33040-34736, if it has one there (and it is ported).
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

macro_rules! need {
    ($env:expr, $name:expr) => {
        match sheet($env, $name) {
            Some(s) => s,
            None => return Some(false),
        }
    };
}

fn draw_inner(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> Option<bool> {
    let t = p.proj_type;
    // `bool flag = proj.isAPreviewDisplayDoll || player.isDisplayDollOrInanimate;` (28429).
    let flag = p.preview_display_doll || p.owner.display_doll;
    if t == 443 || t == 1110 {
        return case_443(p, ctx, out);
    }
    if t == 704 {
        return case_704(p, ctx, out);
    }
    if in_list_33276(t, flag) {
        return case_33276(p, ctx, flag, out);
    }
    if in_list_33808(t) {
        return case_33808(p, ctx, flag, out);
    }
    None
}

/// 33121-33137.
fn case_443(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> Option<bool> {
    let (tw, th) = ctx.tex_size;
    let num310 = 30f32;
    let num311 = num310 * 4f32;
    let num312 = PI * 2f32 * p.ai[0] / num310;
    let num313 = PI * 2f32 * p.ai[0] / num311;
    let r = rotated_by([0f32, 1f32], num312 as f64);
    let vector76 = [-r[0], -r[1]];
    let scale5 = 0.75f32 + vector76[1] * 0.25f32;
    let scale6 = 0.8f32 - vector76[1] * 0.2f32;
    let num314 = th / proj_frames(p.proj_type);
    let y19 = num314 * p.frame;
    let position19 = sub(add(add(p.position, [p.width as f32 / 2f32, p.height as f32 / 2f32]), [0f32, p.gfx_offset_y]), p.screen);
    let src = [0f32, y19 as f32, tw as f32, num314 as f32];
    let origin = [tw as f32 / 2f32, num314 as f32 / 2f32];
    let dir = (ctx.flip, false);
    put(out, ctx.tex, src, position19, get_alpha(p, ctx.projectile_color), p.rotation + num313, origin, [scale5, scale5], dir);
    put(out, ctx.tex, src, position19, get_alpha(p, ctx.projectile_color), p.rotation + (PI * 2f32 - num313), origin, [scale6, scale6], dir);
    Some(true)
}

/// 33196-33275.
fn case_704(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> Option<bool> {
    let num328 = 300f32;
    let num329 = p.ai[0];
    let mut num330 = (num329 / 30f32).clamp(0f32, 1f32);
    if num329 > num328 - 60f32 {
        num330 = lerp(1f32, 0f32, (num329 - (num328 - 60f32)) / 60f32);
    }
    let num331 = 0.2f32;
    let top2 = crate::proj_draw_cases_a::top(p);
    let bottom = bottom(p);
    let mut vector79 = [0f32, bottom[1] - top2[1]];
    vector79[0] = vector79[1] * num331;
    let (tw, th) = ctx.tex_size;
    let rectangle20 = [0f32, 0f32, tw as f32, th as f32];
    let origin23 = [tw as f32 / 2f32, th as f32 / 2f32];
    let num332 = -PI / 20f32 * num329 * (if !(p.velocity[0] > 0f32) { 1 } else { -1 }) as f32;
    let effects3 = (false, p.velocity[0] > 0f32);
    let flag38 = p.velocity[0] > 0f32;
    let spinningpoint5 = rotated_by([0f32, 1f32], (num329 * 0.14f32) as f64);
    let mut num333 = 0f32;
    let mut num334 = 5.01f32 + num329 / 150f32 * -0.9f32;
    if num334 < 4.11f32 {
        num334 = 4.11f32;
    }
    let value94: Rgba = [160, 140, 100, 127];
    let mut color84: Rgba = [140, 160, 255, 127];
    let num335 = num329 % 60f32;
    if num335 < 30f32 {
        color84 = cmul(color84, lerp_value(22f32, 30f32, num335, true));
    } else {
        color84 = cmul(color84, lerp_value(38f32, 30f32, num335, true));
    }
    let flag39 = color84 != TRANSPARENT;
    let mut num336 = (bottom[1] as i32) as f32;
    while num336 > (top2[1] as i32) as f32 {
        num333 += num334;
        let num337 = num333 / vector79[1];
        let mut num338 = num333 * (PI * 2f32) / -20f32;
        if flag38 {
            num338 *= -1f32;
        }
        let num339 = num337 - 0.35f32;
        // `position21 = spinningpoint5.RotatedBy(num338) * vector80 * 100f`, then both components set to 0 (below).
        let _ = (spinningpoint5, num331);
        let mut color85 = clerp(TRANSPARENT, value94, num337 * 2f32);
        if num337 > 0.5f32 {
            color85 = clerp(TRANSPARENT, value94, 2f32 - num337 * 2f32);
        }
        color85[3] = (color85[3] as i32 as f32 * 0.5f32) as i32 as u8;
        color85 = cmul(color85, num330);
        // `position21 *= ...; position21.Y = 0f; position21.X = 0f;`: only the added point is left.
        let position21 = add([0f32, 0f32], sub([bottom[0], num336], p.screen));
        if flag39 {
            let mut color86 = clerp(TRANSPARENT, color84, num337 * 2f32);
            if num337 > 0.5f32 {
                color86 = clerp(TRANSPARENT, color84, 2f32 - num337 * 2f32);
            }
            color86[3] = (color86[3] as i32 as f32 * 0.5f32) as i32 as u8;
            color86 = cmul(color86, num330);
            let s = (1f32 + num339) * 0.8f32;
            put(out, ctx.tex, rectangle20, position21, color86, num332 + num338, origin23, [s, s], effects3);
        }
        let s = 1f32 + num339;
        put(out, ctx.tex, rectangle20, position21, color85, num332 + num338, origin23, [s, s], effects3);
        num336 -= num334;
    }
    Some(true)
}

/// The type list of 33276.
fn in_list_33276(t: i32, flag: bool) -> bool {
    matches!(
        t,
        444 | 446 | 490 | 464 | 502 | 538 | 540 | 579 | 578 | 813 | 583 | 584 | 616 | 617 | 618 | 641 | 646..=649 | 653 | 186 | 662 | 685
            | 673 | 676 | 697 | 699 | 707 | 708 | 719 | 761 | 762 | 763 | 772 | 802 | 842 | 1127 | 865 | 921 | 926 | 757 | 25 | 35 | 63
            | 154 | 247 | 26 | 928 | 16 | 34 | 79 | 936..=945 | 971 | 975 | 1000 | 1012 | 1018 | 1056 | 1020 | 1023 | 1047 | 1048 | 1053
            | 1054 | 1089 | 1090 | 1099 | 121 | 122 | 123 | 124 | 597 | 125 | 126 | 1120 | 114
    ) || (flag && matches!(t, 3 | 21 | 69 | 70 | 621 | 1085 | 166 | 330 | 48 | 54 | 93 | 304 | 507 | 598))
        || (((776..=801).contains(&t) || (803..=810).contains(&t)) && t != 779 && t != 783 && t != 862 && t != 863)
}

/// A trail of stretched segments (`proj.oldPos`, from the end): 1089's, 502's and 1047/1090's.
fn is_gem_staff(t: i32) -> bool {
    matches!(t, 121 | 122 | 123 | 124 | 597 | 125 | 126 | 1120)
}

/// 33276-33807.
fn case_33276(p: &ProjDraw, ctx: &Ctx, flag: bool, out: &mut Vec<Sprite>) -> Option<bool> {
    let t = p.proj_type;
    let env = ctx.env;
    let mut dir: Fx = (ctx.flip, false);
    let mut vector81 = sub(add(add(p.position, [p.width as f32 / 2f32, p.height as f32 / 2f32]), [0f32, p.gfx_offset_y]), p.screen);
    let mut value95 = (ctx.tex, ctx.tex_size);
    let mut color87 = get_alpha(p, ctx.projectile_color);
    let (tw, th) = ctx.tex_size;
    let mut origin24 = [tw as f32 / 2f32, th as f32 / 2f32];
    let mut num340 = p.rotation;
    let mut vector82 = [p.scale, p.scale];
    let mut source2: Option<[i32; 4]> = None;
    let len_vel = length(p.velocity);
    if t == 1056 {
        vector81[1] += 2f32;
    }
    if t == 446 {
        origin24[1] = 4f32;
    }
    if t == 1020 {
        origin24[1] = 14f32;
    }
    if t == 865 {
        vector81 = add(vector81, [1f32, -1f32]);
        // `proj.DirectionFrom(player.Center).SafeNormalize(Vector2.Zero).X > 0f`.
        let o = &p.owner;
        let pc = [o.position[0] + o.width as f32 / 2f32, o.position[1] + o.height as f32 / 2f32];
        let d = sub(center(p), pc);
        let inv = 1f32 / ((d[0] * d[0] + d[1] * d[1]) as f64).sqrt() as f32;
        let n = [d[0] * inv, d[1] * inv];
        let n = if (n[0] == 0f32 && n[1] == 0f32) || n[0].is_nan() || n[1].is_nan() { [0f32, 0f32] } else { n };
        dir = (n[0] > 0f32, false);
    }
    if t == 114 {
        origin24 = [(tw - 12) as f32, 12f32];
        color87 = cmul(color87, 1f32 - opacity(p));
    }
    if t == 16 {
        let lerp_value8 = lerp_value(0f32, 8f32, len_vel, true);
        num340 *= lerp_value8;
        vector82 = mul(vector82, 0.6f32);
        vector82[1] *= lerp(1f32, 0.8f32, lerp_value8);
        vector82[0] *= lerp(1f32, 1.5f32, lerp_value8);
    }
    if is_gem_staff(t) {
        vector82[0] *= 1.25f32;
    }
    if t == 1047 {
        // `_rainbowBoulderMusicFramesCounter = 6;` (the music system; not a draw).
        vector82 = mul(vector82, 2f32);
        let r = frame(value95.1, 5, 20, p.frame / 20, p.frame % 20);
        source2 = Some(r);
        origin24 = half(r);
    }
    if t == 1090 && p.ai[0] == 1f32 {
        value95 = need!(env, "Images/Projectile_1047");
        vector82 = mul(vector82, 2f32);
        let r = frame(value95.1, 5, 20, p.frame / 20, p.frame % 20);
        source2 = Some(r);
        origin24 = half(r);
    }
    if t == 34 {
        let lerp_value9 = lerp_value(0f32, 8f32, len_vel, true);
        num340 *= lerp_value9;
        vector82[0] *= lerp(1f32, 0.8f32, lerp_value9);
        num340 += -PI / 2f32 * lerp_value9;
        let r = frame(value95.1, 1, proj_frames(t), 0, p.frame);
        source2 = Some(r);
        origin24 = half(r);
        // `vector81 -= proj.velocity * 1f;` is overwritten at once.
        vector81 = sub(sub(add(old_pos(p, 0), [p.width as f32 / 2f32, p.height as f32 / 2f32]), p.screen), [p.velocity[0] / 2f32, p.velocity[1] / 2f32]);
    }
    if t == 79 {
        num340 = 0f32;
        vector82 = mul(vector82, lerp_value(32f32, 0f32, distance(p.position, old_pos(p, 12)), true));
        color87 = [255, 255, 255, 0];
    }
    if t == 761 || t == 762 {
        dir = (false, p.sprite_direction <= 0);
    }
    if t == 662 || t == 685 {
        origin24 = [6f32, 6f32];
    }
    if t == 699 || t == 708 {
        let g = p.owner.grav_dir;
        origin24 = [
            if p.sprite_direction == 1 { tw as f32 - -8f32 } else { -8f32 },
            if g == 1f32 { -8f32 } else { th as f32 - -8f32 },
        ];
        if g == -1f32 {
            dir.1 = true;
            num340 += PI / 2f32 * (-p.sprite_direction) as f32;
        }
    }
    if matches!(t, 938..=945 | 1127) {
        num340 -= PI / 4f32 * p.sprite_direction as f32;
    }
    if flag {
        if t == 1085 {
            origin24[1] = (th - 4) as f32;
        }
        if t == 598 {
            origin24[1] = (th / 2 + 14) as f32;
        }
    }
    if t == 1089 {
        let value96 = need!(env, "Images/MagicPixel");
        let (mw, mh) = value96.1;
        let num341 = 2f32;
        let origin25 = [(mw / 2) as f32, 0f32];
        let vector83 = [p.width as f32 / 2f32, p.height as f32 / 2f32];
        let color88: Rgba = [p.disco[0].clamp(0, 255) as u8, p.disco[1].clamp(0, 255) as u8, p.disco[2].clamp(0, 255) as u8, 127];
        let mut num342 = 1f32;
        let num343 = 1f32;
        let mut num344 = 0f32;
        let num345 = 13f32;
        let num346 = 1f32 / num345;
        let mut num347 = -1i32;
        let n = p.trail.len() as i32;
        let mut k = n - 1;
        while k > 0 {
            let vector84 = add(old_pos(p, k as usize), vector83);
            if vector84 != vector83 {
                if num347 == -1 {
                    num347 = k;
                }
                let vector85 = add(old_pos(p, (k - 1) as usize), vector83);
                let rotation28 = to_rotation(sub(vector85, vector84)) - PI / 2f32;
                let scale7 = [2.2f32 * num341, distance(vector84, vector85) / mh as f32];
                let color89 = cmul(cmul(cmul(color88, num344), num342), num343);
                if k <= 10 {
                    num342 -= 0.1f32;
                    if num342 <= 0f32 {
                        num342 = 0f32;
                    }
                }
                if k as f32 >= num347 as f32 - num345 {
                    num344 += num346;
                    if num344 >= 1f32 {
                        num344 = 1f32;
                    }
                }
                put(out, value96.0, [0f32, 0f32, mw as f32, mh as f32], sub(vector84, p.screen), color89, rotation28, origin25, scale7, dir);
            }
            k -= 1;
        }
    }
    if t == 502 {
        let value97 = need!(env, "Images/Projectile_250");
        let (pw, ph) = value97.1;
        let origin26 = [(pw / 2) as f32, 0f32];
        let vector86 = [p.width as f32 / 2f32, p.height as f32 / 2f32];
        let white3 = with_a(WHITE, 127);
        let n = p.trail.len() as i32;
        let mut k = n - 1;
        while k > 0 {
            let vector87 = add(old_pos(p, k as usize), vector86);
            if vector87 != vector86 {
                let vector88 = add(old_pos(p, (k - 1) as usize), vector86);
                let rotation29 = to_rotation(sub(vector88, vector87)) - PI / 2f32;
                let scale8 = [1f32, distance(vector87, vector88) / ph as f32];
                let color90 = cmul(white3, 1f32 - k as f32 / n as f32);
                put(out, value97.0, [0f32, 0f32, pw as f32, ph as f32], sub(vector87, p.screen), color90, rotation29, origin26, scale8, dir);
            }
            k -= 1;
        }
    }
    if t == 1047 || t == 1090 {
        let num350 = 0.5f32;
        let mut num351 = 1f32;
        if t == 1090 {
            let flag40 = p.ai[0] == 1f32;
            num351 = p.local_ai[2].clamp(0f32, 1f32);
            if (num351 > 0f32) & flag40 {
                num351 *= lerp_value(3f32, 5f32, len_vel, true);
            }
            if !flag40 {
                let value98 = need!(env, "Images/Extra_283");
                let full98 = [0f32, 0f32, (value98.1).0 as f32, (value98.1).1 as f32];
                let mut num352 = 0f32;
                while num352 < 1f32 {
                    let num353 = p.global_time % 2f32 / 2f32;
                    let mut color91 = hsl_to_rgb((num353 + num352) % 1f32, 1f32, 0.5f32);
                    color91[3] = 0;
                    color91 = cmul(color91, 0.3f32);
                    let r = mul(rot_vec((num353 + num352) * (PI * 2f32)), 4f32);
                    let position22 = add(vector81, [(r[0] as i32) as f32, (r[1] as i32) as f32]);
                    put(out, value98.0, full98, position22, color91, num340, origin24, vector82, dir);
                    num352 += 1f32 / 3f32;
                }
            }
        }
        let vector89 = [p.width as f32 / 2f32, p.height as f32 / 2f32];
        if num351 > 0f32 {
            let value99 = need!(env, "Images/Projectile_250");
            let value100 = need!(env, "Images/Extra_55");
            let (pw, ph) = value99.1;
            let origin27 = [(pw / 2) as f32, 0f32];
            let white4 = cmul(with_a(WHITE, 127), num351);
            let n = p.trail.len() as i32;
            let mut k = n - 1;
            while k > 0 {
                let vector90 = add(old_pos(p, k as usize), vector89);
                if vector90 != vector89 {
                    let vector91 = add(old_pos(p, (k - 1) as usize), vector89);
                    let rotation30 = to_rotation(sub(vector91, vector90)) - PI / 2f32;
                    let scale9 = [2.2f32 * num350, distance(vector90, vector91) / ph as f32];
                    let num355 = k as f32 / n as f32;
                    let color92 = cmul(cmul(white4, 1f32 - num355), 1f32 - num355);
                    put(out, value99.0, [0f32, 0f32, pw as f32, ph as f32], sub(vector90, p.screen), color92, rotation30, origin27, scale9, dir);
                }
                k -= 1;
            }
            let (ew, eh) = value100.1;
            let origin28 = [(ew / 2) as f32, (eh / 8 + 14) as f32];
            let mut fr = p.frame;
            let num356 = -PI / 2f32;
            fr %= 4;
            for num357 in (0..=3i32).rev() {
                if old_pos(p, num357 as usize) != [0f32, 0f32] {
                    let vector92 = add(old_pos(p, num357 as usize), vector89);
                    let mut white5 = with_a(WHITE, 0);
                    white5 = cmul(white5, 1f32 - num357 as f32 / 3f32);
                    white5 = cmul(white5, num351);
                    let mut num358 = (fr - num357) % 4;
                    if num358 < 0 {
                        num358 += 4;
                    }
                    let value101 = frame(value100.1, 1, 4, 0, num358);
                    let s = lerp(0.1f32, 0.8f32, (10f32 - num357 as f32) / 10f32) * num350;
                    put(out, value100.0, rf(value101), sub(vector92, p.screen), white5, to_rotation(p.velocity) + num356, origin28, [s, s], (false, false));
                }
            }
        }
    } else if t == 540 && p.velocity != [0f32, 0f32] {
        let mut num359 = 0f32;
        if p.ai[0] >= 10f32 {
            num359 = (p.ai[0] - 10f32) / 10f32;
        }
        if p.ai[0] >= 20f32 {
            num359 = (20f32 - p.ai[0]) / 10f32;
        }
        if num359 > 1f32 {
            num359 = 1f32;
        }
        if num359 < 0f32 {
            num359 = 0f32;
        }
        if num359 != 0f32 {
            let value102 = need!(env, "Images/Extra_47");
            let (ew, eh) = value102.1;
            let origin29 = [(ew / 2) as f32, 0f32];
            let color93 = cmul(cmul(color87, num359), 0.7f32);
            let mut position23 = sub(center(p), p.screen);
            let vector93 = [0f32, 0f32];
            position23 = add(position23, vector93);
            let rotation31 = to_rotation(p.velocity) - PI / 2f32;
            let scale10 = [1f32, (len_vel - length(vector93) * 2f32) / eh as f32];
            put(out, value102.0, [0f32, 0f32, ew as f32, eh as f32], position23, color93, rotation31, origin29, scale10, (false, false));
        }
    }
    let fh = |d: Fx| (!d.0, d.1);
    let full95 = |v: (trs_render::TextureId, (i32, i32))| [0f32, 0f32, (v.1).0 as f32, (v.1).1 as f32];
    if t == 578 || t == 579 || t == 641 || t == 813 {
        let color94 = half_a(cmul(color87, 0.8f32));
        let mut color95 = clerp(color87, BLACK_OPAQUE, 0.5f32);
        color95[3] = color87[3];
        let num360 = 0.95f32 + rot_vec(p.rotation * 0.75f32)[1] * 0.1f32;
        color95 = cmul(color95, num360);
        let scale11 = 0.6f32 + p.scale * 0.6f32 * num360;
        let mut flag41 = true;
        let value103 = if t == 813 {
            flag41 = false;
            need!(env, "Images/Extra_131")
        } else {
            need!(env, "Images/Extra_50")
        };
        let origin30 = [(value103.1).0 as f32 / 2f32, (value103.1).1 as f32 / 2f32];
        let f103 = full95(value103);
        put(out, value103.0, f103, vector81, color95, 0f32 - num340 + 0.35f32, origin30, [scale11, scale11], fh(dir));
        put(out, value103.0, f103, vector81, color87, 0f32 - num340, origin30, [p.scale, p.scale], fh(dir));
        if flag41 {
            put(out, value95.0, full95(value95), vector81, color94, (0f32 - num340) * 0.7f32, origin24, [p.scale, p.scale], fh(dir));
        }
        let s = p.scale * 0.9f32;
        put(out, value103.0, f103, vector81, cmul(color87, 0.8f32), num340 * 0.5f32, origin30, [s, s], dir);
        color87[3] = 0;
        if t == 813 {
            num340 = 0f32;
        }
    }
    if t == 617 {
        let color96 = half_a(cmul(color87, 0.8f32));
        let mut color97 = clerp(color87, BLACK_OPAQUE, 0.5f32);
        color97[3] = color87[3];
        let num361 = 0.95f32 + rot_vec(p.rotation * 0.75f32)[1] * 0.1f32;
        color97 = cmul(color97, num361);
        let scale12 = 0.6f32 + p.scale * 0.6f32 * num361;
        let e50 = need!(env, "Images/Extra_50");
        let f50 = full95(e50);
        put(out, e50.0, f50, vector81, color97, 0f32 - p.rotation + 0.35f32, origin24, [scale12, scale12], fh(dir));
        put(out, e50.0, f50, vector81, color87, 0f32 - p.rotation, origin24, [p.scale, p.scale], fh(dir));
        put(out, value95.0, full95(value95), vector81, color96, (0f32 - p.rotation) * 0.7f32, origin24, [p.scale, p.scale], fh(dir));
        let s = p.scale * 0.9f32;
        put(out, e50.0, f50, vector81, cmul(color87, 0.8f32), p.rotation * 0.5f32, origin24, [s, s], dir);
        color87[3] = 0;
    }
    if matches!(t, 757 | 25 | 35 | 63 | 154 | 247 | 26) {
        if p.ai[0] == 1f32 {
            let mut color98 = color87;
            color98[3] = 127;
            color98 = cmul(color98, 0.5f32);
            let mut num362 = p.ai[1] as i32;
            if num362 > 5 {
                num362 = 5;
            }
            let mut num363 = 1f32;
            while num363 >= 0f32 {
                let num364 = 1f32 - num363;
                let vector94 = mul(mul(p.velocity, -num362 as f32), num363);
                let s = p.scale * 1.15f32 * lerp(0.5f32, 1f32, num364);
                put(out, value95.0, full95(value95), add(vector81, vector94), cmul(color98, num364), num340, origin24, [s, s], dir);
                num363 -= 0.125f32;
            }
        }
    } else if t == 79 {
        let scale13 = mul(vector82, 1.4f32);
        let spinningpoint6 = rotated_by(
            [2f32 * scale13[0] + ((p.global_time * (PI * 2f32)) as f64).cos() as f32 * 0.4f32, 0f32],
            (num340 + p.global_time * (PI * 2f32)) as f64,
        );
        let mut num365 = 0f32;
        while num365 < 1f32 {
            let mut color99 = cmul(hsl_to_rgb(num365, 1f32, 0.5f32), 0.3f32);
            color99[3] = 0;
            put(out, value95.0, full95(value95), add(vector81, rotated_by(spinningpoint6, (num365 * (PI * 2f32)) as f64)), color99, num340, origin24, scale13, dir);
            num365 += 1f32 / 6f32;
        }
        put(out, value95.0, full95(value95), vector81, color87, num340, origin24, vector82, dir);
    }
    if !flag && t == 1127 {
        let value104 = need!(env, "Images/Extra_98");
        let origin31 = [(value104.1).0 as f32 / 2f32, (value104.1).1 as f32 / 2f32];
        let num366 = opacity(p) * opacity(p);
        let color100 = cmul(cmul([65, 217, 0, 0], 0.5f32), num366);
        let rotation32 = p.rotation;
        let value105 = full95(value104);
        let mut num367 = 1f32;
        if p.ai[1] != 0f32 {
            num367 = p.ai[1];
        }
        let num368 = 1f32;
        let num369 = 1f32 / num367;
        let num370 = 1.5f32;
        let mut value106 = mul(rot_vec(p.rotation - PI / 2f32), 0f32);
        let mut value107 = mul(mul(rot_vec(p.rotation - PI / 2f32), 26f32), num370);
        for num371 in 0..4 {
            let vector95 = vlerp(value106, value107, num371 as f32 / 3f32);
            let num372 = lerp(2.5f32, 1f32, num371 as f32 / 3f32);
            let s1 = mul(mul([num368 * num372, num368 * 1.5f32], p.scale), num368);
            put(out, value104.0, value105, add(vector81, mul(vector95, remap(num369, 1f32, 3f32, 1f32, 3f32))), cmul(color100, remap(num369, 1f32, 3f32, 1f32, 0.5f32)), rotation32, origin31, s1, dir);
            let s2 = mul(mul([num368 * num372 * 0.5f32, num368 * remap(num369, 1f32, 3f32, 0.5f32, 1.5f32 * num370)], p.scale), num368);
            put(out, value104.0, value105, add(vector81, mul(vector95, remap(num369, 1f32, 3f32, 2.5f32, 4f32))), cmul(color100, remap(num369, 1f32, 3f32, 0f32, 1f32)), rotation32, origin31, s2, dir);
        }
        value106 = mul(rot_vec(p.rotation - PI / 2f32), 0f32);
        value107 = mul(rot_vec(p.rotation - PI / 2f32), 50f32);
        for num373 in 0..4 {
            let vector96 = vlerp(value106, value107, num373 as f32 / 3f32);
            let c = clerp(color100, cmul([255, 255, 255, 0], num366), 0.5f32);
            let s = mul(mul([num368 * 0.4f32, num368 * 0.5f32 * num369], p.scale), num368);
            put(out, value104.0, value105, add(vector81, vector96), c, rotation32, origin31, s, dir);
        }
    }
    let src95 = |v: (trs_render::TextureId, (i32, i32)), s: Option<[i32; 4]>| s.map_or(full95(v), rf);
    if !(t == 464 && p.ai[1] != 1f32) {
        put(out, value95.0, src95(value95, source2), vector81, color87, num340, origin24, vector82, dir);
    }
    if t == 464 && p.ai[1] != 1f32 {
        let e35 = need!(env, "Images/Extra_35");
        let mut rectangle21 = frame(e35.1, 1, 3, 0, 0);
        origin24 = half(rectangle21);
        let vr = to_rotation(p.velocity);
        let vector97 = rotated_by([0f32, -720f32], vr as f64);
        let num374 = p.ai[0] % 45f32 / 45f32;
        let spinningpoint7 = mul(vector97, num374);
        for num375 in 0..6 {
            let num376 = num375 as f32 * (PI * 2f32) / 6f32;
            let vector98 = add(center(p), rotated_by(spinningpoint7, num376 as f64));
            put(out, e35.0, rf(rectangle21), sub(vector98, p.screen), color87, num376 + to_rotation(p.velocity) + PI, origin24, [p.scale, p.scale], dir);
            rectangle21[1] += rectangle21[3];
            if rectangle21[1] >= (e35.1).1 {
                rectangle21[1] = 0;
            }
        }
    } else if t == 490 {
        let e34 = need!(env, "Images/Extra_34");
        let o34 = [(e34.1).0 as f32 / 2f32, (e34.1).1 as f32 / 2f32];
        put(out, e34.0, full95(e34), vector81, color87, 0f32 - p.rotation, o34, [p.scale, p.scale], dir);
        let s = p.scale * 0.42f32;
        put(out, value95.0, full95(value95), vector81, color87, p.rotation, origin24, [s, s], dir);
        put(out, e34.0, full95(e34), vector81, color87, 0f32 - p.rotation, o34, [s, s], dir);
    } else if t == 1023 {
        let value108 = need!(env, "Images/Glow_356");
        let rectangle22 = [0, 0, (value108.1).0, (value108.1).1];
        let origin = [(rectangle22[0] + rectangle22[2] / 2) as f32, (rectangle22[1] + rectangle22[3] / 2) as f32];
        put(out, value108.0, rf(rectangle22), vector81, cmul([255, 255, 255, 100], opacity(p)), num340, origin, vector82, dir);
        if p.local_ai[1] == 1f32 {
            let e98 = need!(env, "Images/Extra_98");
            let shine_color: Rgba = [120, 190, 255, 100];
            let mut num377 = p.time_left as f32 / 60f32 % 0.125f32 / 0.125f32;
            num377 = 0.85f32 + 0.15f32 * ((num377 * (PI * 2f32)) as f64).sin() as f32;
            pretty_star(out, e98, 1f32, (false, false), vector81, [255, 255, 255, 0], shine_color, 0.5f32, 0f32, 0.1f32, 0.9f32, 1f32, 0f32, [num377, num377], mul([num377, num377], 1.5f32));
        }
    } else if t == 616 {
        let g = need!(env, "Images/Glow_193");
        put(out, g.0, full95(g), vector81, [127, 127, 127, 0], p.rotation, origin24, [p.scale, p.scale], dir);
    } else if (646..=649).contains(&t) {
        let name = match t {
            646 => "Images/Glow_203",
            647 => "Images/Glow_204",
            648 => "Images/Glow_205",
            _ => "Images/Glow_206",
        };
        let g = need!(env, name);
        put(out, g.0, full95(g), vector81, [255, 255, 255, 127], p.rotation, origin24, [p.scale, p.scale], dir);
    } else if t == 699 {
        let g = need!(env, "Images/Glow_231");
        put(out, g.0, full95(g), vector81, [255, 255, 255, 127], num340, origin24, [p.scale, p.scale], dir);
    } else if t == 707 || t == 708 {
        let mut num378 = 0.5f32;
        let g = need!(env, "Images/Glow_232");
        let mut value109 = frame(g.1, 1, 3, 0, (p.ai[0] % 9f32) as i32 / 3);
        if t == 708 {
            value109 = frame(g.1, 1, 3, 0, p.owner.item_animation % 9 / 3);
            num378 = 0.75f32;
        }
        if p.preview_display_doll {
            value109 = frame(g.1, 1, 3, 0, env.time_for_visual_effects as i32 % 12 / 4);
        }
        let color101 = cmul([255, 255, 255, 127], num378);
        let spinningpoint8 = rotated_by([2f32, 0f32], p.rotation as f64);
        let mut num379 = 0f32;
        while num379 < 4f32 {
            put(out, g.0, rf(value109), add(vector81, rotated_by(spinningpoint8, (num379 * (PI / 2f32)) as f64)), cmul(color101, 0.5f32), p.rotation, origin24, [p.scale, p.scale], dir);
            num379 += 1f32;
        }
        put(out, g.0, rf(value109), vector81, color101, p.rotation, origin24, [p.scale, p.scale], dir);
    } else if t == 719 {
        let num380 = 0.3f32;
        let color102 = cmul([80, 80, 80, 255], num380);
        let num381 = p.scale * 1.5f32;
        let spinningpoint9 = rotated_by([2f32 * num381, 0f32], p.rotation as f64);
        let mut k = 0f32;
        while k < 4f32 {
            let nv = [-p.velocity[0], -p.velocity[1]];
            put(out, value95.0, full95(value95), add(vector81, mul(mul(nv, k), 1.25f32)), cmul(color102, 0.7f32), p.rotation, origin24, [num381, num381], dir);
            k += 1f32;
        }
        let mut k = 0f32;
        while k < 3f32 {
            put(out, value95.0, full95(value95), add(vector81, rotated_by(spinningpoint9, (k * (PI / 2f32)) as f64)), cmul(color102, 0.9f32), p.rotation, origin24, [num381, num381], dir);
            k += 1f32;
        }
        put(out, value95.0, full95(value95), vector81, color87, p.rotation, origin24, [p.scale, p.scale], dir);
    } else if t == 16 {
        let color103: Rgba = [80, 80, 80, 0];
        let c = ((p.global_time * (PI * 2f32)) as f64).cos() as f32;
        let scale14 = add(vector82, mul(mul(vector82, c), 0.4f32));
        let spinningpoint10 = rotated_by([2f32 * scale14[0], 0f32], num340 as f64);
        let mut k = 0f32;
        while k < 1f32 {
            put(out, value95.0, full95(value95), add(vector81, rotated_by(spinningpoint10, (k * (PI * 2f32)) as f64)), color103, num340, origin24, scale14, dir);
            k += 0.25f32;
        }
        put(out, value95.0, full95(value95), vector81, color87, num340, origin24, vector82, dir);
    } else if is_gem_staff(t) {
        let color104: Rgba = [80, 80, 80, 0];
        let c = ((p.global_time * (PI * 2f32)) as f64).cos() as f32;
        let mut scale15 = add(vector82, mul(mul(vector82, c), 0.2f32));
        let x12 = 2f32 * scale15[0];
        scale15 = mul(scale15, 0.6f32);
        let spinningpoint11 = rotated_by([x12, 0f32], num340 as f64);
        let mut k = 0f32;
        while k < 1f32 {
            let off = mul(rotated_by(spinningpoint11, (k * (PI * 2f32)) as f64), 0f32);
            put(out, value95.0, full95(value95), add(vector81, off), color104, num340, origin24, scale15, dir);
            k += 0.25f32;
        }
        put(out, value95.0, full95(value95), vector81, color87, num340, origin24, vector82, dir);
        // `new Projectile.GemStaffFeatures(proj.ai[0]).BiggerHitbox`: bit 6 of the float's representation.
        if (p.ai[0].to_bits() as i32) & (1 << 6) != 0 {
            let num386 = 1f32 + ((p.global_time * (PI * 2f32) * 4f32) as f64).cos() as f32 * 0.2f32;
            let c5 = cmul(color104, 0.5f32);
            put(out, value95.0, full95(value95), vector81, c5, num340 + PI / 4f32, origin24, mul([1f32, 2f32], num386), dir);
            put(out, value95.0, full95(value95), vector81, c5, num340 + PI / 4f32, origin24, mul([2f32, 1f32], num386), dir);
        }
    } else if t == 34 {
        let lerp_value10 = lerp_value(0f32, 6f32, p.local_ai[0], true);
        let color105 = cmul([255, 255, 255, 127], 0.75f32);
        let scale16 = [lerp_value10, lerp_value10];
        let spinningpoint12 = rotated_by([4f32 * scale16[0], 0f32], num340 as f64);
        let mut k = 0f32;
        while k < 1f32 {
            put(out, value95.0, src95(value95, source2), add(vector81, rotated_by(spinningpoint12, (k * (PI * 2f32)) as f64)), color105, num340, origin24, scale16, dir);
            k += 0.25f32;
        }
    }
    Some(true)
}

/// The type list of 33808.
fn in_list_33808(t: i32) -> bool {
    matches!(
        t,
        465 | 467 | 468 | 500 | 518 | 535 | 539 | 575 | 574 | 589 | 590 | 593 | 602 | 596 | 612 | 953 | 613 | 614 | 623 | 625 | 626 | 627
            | 628 | 634 | 635 | 643 | 644 | 645 | 650 | 652 | 658 | 659 | 663 | 665 | 667 | 677 | 678 | 679 | 691 | 692 | 693 | 702 | 703
            | 701 | 712 | 715 | 716 | 717 | 718 | 758 | 759 | 764 | 779 | 783 | 773 | 820 | 831 | 970 | 836 | 851 | 855 | 856 | 857 | 861
            | 862 | 863 | 866 | 870 | 882 | 885 | 889 | 895 | 896 | 898 | 903 | 904 | 905 | 906 | 908 | 910 | 911 | 951 | 957 | 962 | 963
            | 967 | 968 | 978 | 995 | 886 | 892 | 1024 | 1044 | 1038 | 1050 | 1086 | 1087 | 1088 | 1092 | 1098 | 1123 | 1105 | 1094 | 1113
            | 1119 | 1116 | 1124 | 1115 | 1130 | 1135
    )
}

/// `EmoteBubble.DrawTemporaryBubble(spriteBatch, emote, max, current, proj)` with the projectile as the anchor
/// (`Top.X`, `VisualPosition.Y` = `position.Y`, `direction`, `width`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn bubble(p: &ProjDraw, env: &ProjEnv, direction: i32, emote: i32, max: i32, current: i32, out: &mut Vec<Sprite>) -> bool {
    let Some((tex, size)) = sheet(env, "Images/Extra_48") else { return false };
    let pose = EntityPose { top_x: p.position[0] + p.width as f32 / 2f32, visual_y: p.position[1], direction, width: p.width };
    let eenv = EmoteEnv { screen_position: crate::dust::Vec2::new(p.screen[0], p.screen[1]), screen_width: 0, screen_height: 0, reverse_gravity: false };
    let es = EmoteSheet { texture: tex, width: size.0, height: size.1 };
    draw_temporary_bubble(emote, max, current, pose, &eenv, &es, sheet_vertical_frames(EMOTE_COUNT), out);
    true
}

/// 33808-34736.
fn case_33808(p: &ProjDraw, ctx: &Ctx, flag: bool, out: &mut Vec<Sprite>) -> Option<bool> {
    let t = p.proj_type;
    let env = ctx.env;
    let mut dir: Fx = (ctx.flip, false);
    let mut frame_ = p.frame;
    let frames = proj_frames(t);
    let mut vector99 = sub(add(add(p.position, [p.width as f32 / 2f32, p.height as f32 / 2f32]), [0f32, p.gfx_offset_y]), p.screen);
    let mut texture2d4 = (ctx.tex, ctx.tex_size);
    let mut rectangle23 = frame(texture2d4.1, 1, frames, 0, frame_);
    if t == 1130 {
        texture2d4 = need!(env, "Images/NPC_4");
        rectangle23 = frame(texture2d4.1, 1, frames, 0, frame_);
    }
    if t == 963 {
        rectangle23 = frame(texture2d4.1, 4, frames, 0, frame_);
    }
    if t == 957 {
        let horizontal_frames = 3;
        let frame_x = frame_ / frames;
        let frame_y2 = frame_ % frames;
        rectangle23 = frame(texture2d4.1, horizontal_frames, frames, frame_x, frame_y2);
    }
    if t == 962 {
        let vertical_frames = 4;
        let frame_y3 = frame_ / frames;
        let frame_x2 = frame_ % frames;
        rectangle23 = frame(texture2d4.1, frames, vertical_frames, frame_x2, frame_y3);
    }
    if t == 1092 {
        let frame_x3 = frame_ / 9;
        let frame_y4 = frame_ % 9;
        rectangle23 = frame(texture2d4.1, 6, 9, frame_x3, frame_y4);
    }
    if t == 1094 || t == 1113 {
        // `if (!flag) TryPetting(...)`: the local player's petting interaction (not a draw; the client's input UI).
        let num388 = 9;
        let num389 = frame_ / num388;
        let num390 = frame_ % num388;
        rectangle23 = [num389 * 64, num390 * 46, 62, 44];
        if p.ai[0] >= 1000f32 {
            dir.0 = !dir.0;
        }
        vector99[1] -= 11f32;
        if flag {
            dir = (false, false);
            if p.owner.direction == -1 {
                dir = (true, false);
            }
        }
        let num391 = 60;
        let emote_id = 0;
        if p.local_ai[2] < num391 as f32 && p.local_ai[2] > 1f32 && !bubble(p, env, p.direction, emote_id, num391, p.local_ai[2] as i32, out) {
            return Some(false);
        }
    }
    let mut color106 = get_alpha(p, ctx.projectile_color);
    if t == 623 && env.entity_shader != 0 {
        color106[3] = 127;
    }
    if t == 995 {
        // `Projectile.AI_192_GetJuminoFall` (Projectile.cs 42250).
        let num = 420;
        let mut time_since_fall = p.ai[0] - num as f32;
        if time_since_fall < 0f32 {
            time_since_fall = 0f32;
        }
        let num2 = 24;
        let num3 = -4;
        let num4 = 0.2f32;
        let mut fall = num3 as f32 * time_since_fall + num4 * (time_since_fall * time_since_fall) / 2f32;
        if fall > num2 as f32 {
            fall = num2 as f32;
        }
        vector99[1] -= 4f32;
        vector99[1] += fall;
        let amount = remap(time_since_fall, 0f32, 10f32, 1f32, 0f32);
        color106 = clerp(color106, cmul(WHITE, opacity(p)), amount);
    }
    if t == 1098 || t == 1123 {
        vector99[1] -= 2f32;
    }
    if t == 1105 {
        vector99[1] -= 2f32;
        if p.velocity[1] == 0f32 {
            vector99[1] += 4f32 * lerp_value(0f32, PI / 4f32, p.rotation.abs(), true);
        } else {
            vector99[1] += 4f32;
        }
    }
    let mut origin32 = half(rectangle23);
    if t == 1130 {
        origin32[1] += 30f32;
    }
    if t == 703 {
        rectangle23[3] -= 2;
    }
    if t == 1094 || t == 1113 {
        origin32[0] += (dir_int(dir.0) * -8) as f32;
        if p.ai[0] >= 1000f32 {
            texture2d4 = need!(env, "Images/Extra_303");
            rectangle23 = frame(texture2d4.1, 1, 3, 0, 0);
            origin32 = half(rectangle23);
            origin32[0] += (p.sprite_direction * -10) as f32;
            origin32[1] += -6f32;
        }
    }
    let mtc = p.mouse_text_color as i32 as f32;
    if t == 957 {
        let mut num392 = (((mtc / 255f32 * (PI * 2f32) * 2f32) as f64).cos() * 4.0) as f32;
        num392 *= 0f32.max(1f32.min(p.local_ai[0] / 100f32));
        let mut num393 = 0f32;
        if frame_ > frames * 2 {
            match frame_ % frames {
                5 | 11 => num393 = 2f32,
                6 | 10 => num393 = 6f32,
                7 => num393 = 8f32,
                8 | 9 => num393 = 10f32,
                _ => {}
            }
        }
        vector99[1] += -2f32 + num392 + num393;
    }
    if t == 895 || t == 896 || t == 898 || t == 963 {
        let mut num394 = 2f32;
        if p.preview_dummy {
            num394 = 0.5f32;
        }
        vector99[1] += 0f32 - num394 + (((mtc / 255f32 * (PI * 2f32) * 2f32) as f64).cos() * (num394 * 2f32) as f64) as f32;
    }
    if t == 963 && p.local_ai[1] >= 0f32 {
        let num395 = p.local_ai[1];
        let num396 = 1f32 - num395;
        let mut color107 = cmul(cmul(cmul(get_alpha(p, [255, 220, 220, 255]), num396), num396), 0.8f32);
        color107[3] = 0;
        let value110 = need!(env, "Images/Projectile_536");
        let origin33 = [(value110.1).0 as f32 * 0.5f32, (value110.1).1 as f32 * 1f32];
        let num398 = 9f32;
        let mut num399 = to_rotation(p.velocity);
        if length(p.velocity) < 0.1f32 {
            num399 = if p.direction == 1 { 0f32 } else { PI };
        }
        let value111 = rot_vec(num399 + PI / 2f32);
        let mut num400 = 0;
        while (num400 as f32) < num398 {
            let num401 = (if num400 % 2 != 0 { 1 } else { -1 }) as f32;
            let num402 = (num400 as f32 + 1f32) * num401 * 0.2f32 * (0.2f32 + 2f32 * num395) + num399 + PI / 2f32;
            let num403 = remap(dot(rot_vec(num402), value111), -1f32, 1f32, 0f32, 1f32);
            let num404 = p.scale * (0.15f32 + 0.6f32 * ((p.global_time + num400 as f32 * 0.739f32) as f64).sin() as f32) * num403;
            let off = mul(
                mul(rotated_by(rot_vec(p.rotation), (PI * 2f32 * (1f32 / num398) * num400 as f32 + p.global_time) as f64), 4f32),
                p.scale,
            );
            let full = [0f32, 0f32, (value110.1).0 as f32, (value110.1).1 as f32];
            put(out, value110.0, full, add(vector99, off), cmul(color107, num403), num402, origin33, [num404 * 1.5f32, num404], (false, false));
            num400 += 1;
        }
    }
    if t == 962 {
        let num405 = remap(p.ai[0], 0f32, 30f32, 1f32, 0f32);
        let mut color108 = cmul(cmul(cmul(get_alpha(p, WHITE), num405), num405), 0.3f32);
        color108[3] = 0;
        for num406 in 0..4 {
            let off = mul(mul(rotated_by(rot_vec(p.rotation), (PI / 2f32 * num406 as f32) as f64), 2f32), p.scale);
            put(out, texture2d4.0, rf(rectangle23), add(vector99, off), color108, p.rotation, origin32, [p.scale, p.scale], dir);
        }
    }
    if t == 855 {
        let y20 = rot_vec(p.global_time % 6f32 / 6f32 * (PI * 2f32))[1];
        let num407 = y20 * 0.3f32 + 0.7f32;
        let color109 = cmul(cmul(color106, num407), 0.3f32);
        for num408 in 0..4 {
            let (mut x13, mut y21) = (0f32, 0f32);
            match num408 {
                0 => x13 = 4f32,
                1 => x13 = -4f32,
                2 => y21 = 4f32,
                _ => y21 = -4f32,
            }
            let vector100 = mul(rotated_by([x13, y21], p.rotation as f64), y20);
            put(out, texture2d4.0, rf(rectangle23), add(vector99, vector100), color109, p.rotation, half(rectangle23), [1f32, 1f32], (false, false));
        }
    } else if t == 908 {
        // The picture itself: the original draws the sheet through the shader `TitaniumStorm` first (plan 80, V-11).
        vector99 = add(vector99, mul(rot_vec(p.global_time * 8f32 + p.who_am_i as f32), 4f32));
        rectangle23 = frame(texture2d4.1, frames, 1, frame_, 0);
        origin32 = half(rectangle23);
    } else if t == 644 {
        crate::proj_draw_late::rainbow_crystal(p, env, texture2d4, rectangle23, vector99, origin32, color106, dir, out);
    } else if t == 764 || t == 856 {
        // 34036-34046: `DrawProjWithStarryTrail` (7d6), then the shared draws.
        if crate::proj_draw_methods::starry_trail(p, env, ctx.projectile_color, out).is_err() {
            return Some(false);
        }
    } else if t == 857 {
        // 34042-34051: the starry trail, then the frame of 15 cells and the origin of that frame.
        if crate::proj_draw_methods::starry_trail(p, env, ctx.projectile_color, out).is_err() {
            return Some(false);
        }
        color106 = cmul(cmul(WHITE, opacity(p)), 0.9f32);
        color106[3] /= 2;
        rectangle23 = frame(texture2d4.1, 15, 1, frame_, 0);
        origin32 = half(rectangle23);
        // 34049: `DrawPrettyStarSparkle(Opacity, dir, vector99, color106, GetFirstFractalColor(), localAI[0], 15, 30, 30, 45, 0, (5, 2), One)`.
        let e98 = need!(env, "Images/Extra_98");
        pretty_star(out, e98, opacity(p), dir, vector99, color106, crate::npc_draw::hsl_to_rgb(p.ai[1], 1f32, 0.5f32), p.local_ai[0], 15f32, 30f32, 30f32, 45f32, 0f32, [5f32, 2f32], [1f32, 1f32]);
    } else if t == 539 {
        if p.ai[0] >= 210f32 {
            let mut num409 = p.ai[0] - 210f32;
            num409 /= 20f32;
            if num409 > 1f32 {
                num409 = 1f32;
            }
            let e46 = need!(env, "Images/Extra_46");
            let full = [0f32, 0f32, (e46.1).0 as f32, (e46.1).1 as f32];
            put(out, e46.0, full, vector99, cmul([255, 255, 255, 128], num409), p.rotation, [17f32, 22f32], [p.scale, p.scale], dir);
        }
    } else if t == 773 {
        origin32[1] = (rectangle23[3] - 12) as f32;
    } else if t == 866 {
        origin32[0] += 14f32;
    } else if t == 759 {
        origin32[1] = (rectangle23[3] - 2) as f32;
        origin32[0] += (if dir.0 { 1 } else { -1 }) as f32;
    } else if t == 758 {
        vector99[1] += (p.height / 2) as f32;
        origin32 = [rectangle23[2] as f32 * 0.5f32, rectangle23[3] as f32 * 1f32];
        origin32[1] -= 4f32;
    } else if t == 951 {
        vector99[1] += (p.height / 2) as f32;
        vector99[1] -= rectangle23[3] as f32 * 0.5f32;
        vector99[1] += 4f32;
        origin32 = [rectangle23[2] as f32 * 0.5f32, rectangle23[3] as f32 * 0.5f32];
    } else if t == 833 {
        if frame_ != 8 {
            vector99[1] += (p.height / 2) as f32;
            origin32 = [rectangle23[2] as f32 * 0.5f32, rectangle23[3] as f32 * 1f32];
            origin32[1] -= 4f32;
            origin32[0] -= (7 * dir_int(dir.0)) as f32;
        }
    } else if t == 834 || t == 835 {
        if frame_ != 10 {
            vector99[1] += (p.height / 2) as f32;
            origin32 = [rectangle23[2] as f32 * 0.5f32, rectangle23[3] as f32 * 1f32];
            origin32[1] -= 4f32;
            origin32[0] -= (2 * dir_int(dir.0)) as f32;
        }
    } else if matches!(t, 715..=718) {
        rectangle23 = frame(texture2d4.1, 3, 1, 0, 0);
        origin32 = half(rectangle23);
        let num410 = p.ai[0] as i32;
        let origin34 = [(rectangle23[2] / 2) as f32, 0f32];
        let vector101 = [p.width as f32 / 2f32, p.height as f32 / 2f32];
        let mut celeb2_color = celeb2_color(p);
        celeb2_color[3] = 127;
        celeb2_color = cmul(celeb2_color, 0.8f32);
        let mut value112 = rectangle23;
        value112[0] += value112[2] * 2;
        let n = p.trail.len() as i32;
        let mut k = n - 1;
        while k > 0 {
            let mut vector102 = add(old_pos(p, k as usize), vector101);
            if vector102 != vector101 {
                let value113 = add(old_pos(p, (k - 1) as usize), vector101);
                let num412 = old_rot(p, k as usize);
                let mut scale17 = [distance(vector102, value113) / rectangle23[2] as f32, 1f32];
                let color110 = cmul(celeb2_color, 1f32 - k as f32 / n as f32);
                match num410 {
                    2 => {
                        let vector103 = rot_vec(num412);
                        let mut num413 = k + p.time_left;
                        if num413 < 0 {
                            num413 += 20 * (num413 / -20) + 20;
                        }
                        num413 %= 20;
                        let mut num414 = 0f32;
                        scale17 = mul(scale17, 0.6f32);
                        match num413 {
                            1 => num414 = 1f32,
                            2 => num414 = 2f32,
                            3 => num414 = 3f32,
                            4 => num414 = 2f32,
                            5 => num414 = 1f32,
                            7 => num414 = -1f32,
                            8 => num414 = -2f32,
                            9 => num414 = -3f32,
                            10 => num414 = -2f32,
                            11 => num414 = -1f32,
                            _ => {}
                        }
                        vector102 = add(vector102, mul(mul(vector103, num414), 4f32));
                    }
                    5 => scale17 = mul(scale17, 0.5f32),
                    _ => {}
                }
                put(out, texture2d4.0, rf(value112), sub(vector102, p.screen), color110, num412, origin34, scale17, dir);
            }
            k -= 1;
        }
    } else if t == 663 || t == 665 || t == 667 {
        rectangle23[2] /= 2;
        if p.ai[2] == 1f32 {
            rectangle23[0] += rectangle23[2];
        }
        vector99 = sub(add(bottom(p), [0f32, p.gfx_offset_y]), p.screen);
        origin32 = [rectangle23[2] as f32 * 0.5f32, rectangle23[3] as f32 * 1f32];
        origin32[1] -= 2f32;
        origin32[1] -= 2f32;
    } else if t == 691 || t == 692 || t == 693 {
        // `!proj.IsSentryBeingCarried()`: `ai[2] != 1f`.
        if p.ai[2] != 1f32 {
            vector99 = sub(add(bottom(p), [0f32, p.gfx_offset_y]), p.screen);
            origin32 = [rectangle23[2] as f32 * 0.5f32, rectangle23[3] as f32 * 1f32];
            origin32[1] -= 2f32;
            origin32[1] -= 2f32;
        }
    } else if t == 677 || t == 678 || t == 679 {
        if p.sprite_direction == -1 {
            dir = (!dir.0, !dir.1);
        }
        let value114 = match t {
            678 => need!(env, "Images/Extra_84"),
            679 => need!(env, "Images/Extra_85"),
            _ => need!(env, "Images/Extra_83"),
        };
        let position24 = sub(add(bottom(p), [0f32, p.gfx_offset_y]), p.screen);
        let mut origin35 = [(value114.1).0 as f32 * 0.5f32, (value114.1).1 as f32 * 1f32];
        origin35[1] -= 2f32;
        if p.ai[2] != 1f32 {
            let full = [0f32, 0f32, (value114.1).0 as f32, (value114.1).1 as f32];
            put(out, value114.0, full, position24, color106, 0f32, origin35, [1f32, 1f32], (dir.0, false));
        }
        origin32[0] += dir_int(dir.0) as f32;
        vector99[1] += 1f32;
        vector99[1] += 2f32;
        if t == 678 {
            vector99[1] += -4f32;
        }
        if t == 679 {
            vector99[1] -= 2f32;
            if !dir.1 {
                origin32[1] += 4f32;
            } else {
                origin32[1] -= 4f32;
            }
            origin32[0] += (dir_int(dir.0) * 4) as f32;
        }
    } else if t == 602 {
        origin32[0] = (rectangle23[2] - 6) as f32;
        origin32[1] -= 1f32;
        rectangle23[3] -= 2;
    } else if t == 589 {
        rectangle23 = frame(texture2d4.1, 5, 1, p.ai[1] as i32, 0);
        origin32 = half(rectangle23);
    } else if t == 590 {
        // `proj.frame = 3`: a draw-time write, kept local (the simulation owns the frame).
        if p.ai[2] == 1f32 && frame_ < 3 {
            frame_ = 3;
        }
        rectangle23 = frame(texture2d4.1, 6, 1, frame_, 0);
        origin32 = half(rectangle23);
    } else if t == 836 {
        rectangle23 = frame(texture2d4.1, 4, 1, frame_, 0);
        origin32 = half(rectangle23);
    } else if matches!(t, 650 | 882 | 888 | 894 | 895 | 896 | 898 | 901 | 957) {
        origin32[1] -= 4f32;
    } else if t == 623 {
        if !env.game_paused && p.ai[0] == 2f32 {
            vector99 = add(vector99, with_rand(p, |r| next_vector2_circular(r, 2f32, 2f32)));
        }
        if env.entity_shader == 0 {
            color106[3] /= 2;
        }
    } else if (625..=628).contains(&t) {
        color106[3] /= 2;
    } else if t == 658 {
        let color112 = mul_rgba(hsl_to_rgb(0.136f32, 1f32, 0.5f32), [255, 255, 255, 0]);
        put(out, texture2d4.0, rf(rectangle23), vector99, color112, 0f32, origin32, mul(mul([1f32, 5f32], p.scale), 2f32), dir);
    }
    put(out, texture2d4.0, rf(rectangle23), vector99, color106, p.rotation, origin32, [p.scale, p.scale], dir);
    if t == 896 {
        let value116 = need!(env, "Images/Glow_278");
        let color113: Rgba = [150, 150, 150, 100];
        for _ in 0..2 {
            let (x, y) = with_rand(p, |r| {
                let x = r.next_range(-10, 11) as f32 * 0.1f32;
                let y = r.next_range(-10, 11) as f32 * 0.1f32;
                (x, y)
            });
            let position25 = add(vector99, [x, y]);
            put(out, value116.0, rf(rectangle23), position25, color113, p.rotation, origin32, [p.scale, p.scale], dir);
        }
        put(out, value116.0, rf(rectangle23), vector99, WHITE, p.rotation, origin32, [p.scale, p.scale], dir);
    }
    if t == 1098 || t == 1123 {
        let value117 = need!(env, "Images/Glow_377");
        let mut color114: Rgba = [255, 255, 255, 127];
        let mut num416 = 1f32;
        let op = opacity(p);
        if frame_ == 0 {
            color114 = clerp(color114, [100, 210, 255, 127], remap(op, 0f32, 0.7f32, 0f32, 1f32));
            color114 = cmul(color114, remap(op, 0f32, 0.7f32, 0f32, 1f32) * remap(op, 0.7f32, 1f32, 1f32, 0f32));
            num416 = remap(op, 0f32, 1f32, 1f32, 1.05f32);
        } else {
            color114 = cmul(color114, remap(p.local_ai[1], 5f32, 10f32, 0f32, 1f32));
        }
        // `TryPetting(proj, 5667)`: the local player's interaction (not a draw).
        let s = p.scale * num416;
        put(out, value117.0, rf(rectangle23), vector99, color114, p.rotation, origin32, [s, s], dir);
        // `proj.direction = -proj.spriteDirection` for the bubbles' anchor, restored after.
        let d = -p.sprite_direction;
        let num417 = 60;
        let ok = if p.ai[0] == 5f32 {
            p.ai[1] >= num417 as f32 || bubble(p, env, d, 0, num417, num417 - p.ai[1] as i32, out)
        } else if p.ai[0] == 4f32 {
            p.ai[1] >= num417 as f32 || bubble(p, env, d, 17, num417, num417 - p.ai[1] as i32, out)
        } else if p.ai[0] != 0f32 && p.ai[1] < 40f32 {
            bubble(p, env, d, 3, num417, 40 - p.ai[1] as i32, out)
        } else {
            true
        };
        if !ok {
            return Some(false);
        }
    }
    if t == 889 {
        let value118 = need!(env, "Images/Glow_276");
        let color115 = cmul(WHITE, mtc);
        put(out, value118.0, rf(rectangle23), vector99, color115, p.rotation, origin32, [p.scale, p.scale], dir);
        if !p.preview_dummy {
            for num418 in 0..4 {
                let num419 = 28;
                let num420 = 7 + num418;
                let num421 = 100f32;
                let flag42 = num420 == 8;
                let value119 = frame(texture2d4.1, 1, frames, 0, num420);
                let mut value120 = vector99;
                let mut vector106 = vector99;
                let mut effects4: Fx = (false, false);
                let mut num423 = p.global_time * 2f32;
                match num418 {
                    1 => num423 += PI / 2f32,
                    2 => num423 += PI,
                    3 => num423 += 4.712389f32,
                    _ => {}
                }
                num423 *= 3f32;
                let mut num422 = num423;
                vector106 = add(vector106, mul(rot_vec(num423), num419 as f32));
                if p.local_ai[0] == num421 {
                    put(out, texture2d4.0, rf(value119), vector106, color106, num422, origin32, [p.scale, p.scale], effects4);
                    if flag42 {
                        put(out, value118.0, rf(value119), vector106, color115, num422, origin32, [p.scale, p.scale], effects4);
                    }
                    continue;
                }
                let mut vector107 = add([num419 as f32, -16f32], mul(p.velocity, 1.5f32));
                let mut num424 = 4f32;
                let mut num425 = -0.35f32;
                match num418 {
                    1 => {
                        vector107[0] *= -1f32;
                        effects4 = (true, false);
                        num425 = 0.35f32;
                        num424 = -3f32;
                    }
                    2 => {
                        vector107[1] = 16f32;
                        num425 = 0.35f32;
                        num424 = 2f32;
                    }
                    3 => {
                        vector107[0] *= -1f32;
                        vector107[1] = 16f32;
                        effects4 = (true, false);
                        num425 = -0.35f32;
                        num424 = -1f32;
                    }
                    _ => {}
                }
                vector107 = add(vector107, mul(rot_vec(p.global_time * num424), 4f32));
                value120 = add(value120, vector107);
                let num426 = p.local_ai[0] / num421;
                value120 = vlerp(value120, vector106, num426);
                num422 = if num426 > 0.5f32 { num423 } else { num425 };
                put(out, texture2d4.0, rf(value119), value120, color106, num422, origin32, [p.scale, p.scale], effects4);
                if flag42 {
                    put(out, value118.0, rf(value119), value120, color115, num422, origin32, [p.scale, p.scale], effects4);
                }
            }
        }
    }
    if t == 885 && !p.preview_dummy {
        for num427 in 0..2 {
            let mut effects5: Fx = (false, false);
            let mut num428 = -30;
            if num427 == 1 {
                num428 = 30;
                effects5 = (true, false);
            }
            let mut num429 = p.local_ai[0] as i32;
            if frame_ == 6 {
                num429 = 0;
            } else if num427 == 1 {
                num429 = 2 - num429;
            }
            num429 += 7;
            let value121 = frame(texture2d4.1, 1, frames, 0, num429);
            let mut position26 = add(vector99, [num428 as f32, 0f32]);
            let mut vector108 = mul(rot_vec(p.global_time * 2f32), 4f32);
            vector108 = add(vector108, mul(p.velocity, -1.5f32));
            let vector109 = mul(rot_vec(p.global_time * 1f32), 3f32);
            if num427 == 1 {
                position26 = add(position26, add(vector108, vector109));
            } else {
                position26 = sub(position26, vector108);
            }
            put(out, texture2d4.0, rf(value121), position26, color106, 0f32, origin32, [p.scale, p.scale], effects5);
        }
    }
    if t == 1038 || t == 1116 || t == 1119 {
        // Checked before any draw below: the sparkle's sheet.
        let _ = need!(env, "Images/Extra_98");
    }
    let op = opacity(p);
    if t == 1038 {
        let e98 = need!(env, "Images/Extra_98");
        pretty_star(out, e98, op, (false, false), vector99, cmul([255, 255, 255, 0], 0.5f32), [255, 0, 77, 255], p.ai[0], 0f32, 5f32, 5f32, 20f32, PI / 2f32, [0.7f32, 1.5f32], [1f32, 1f32]);
    }
    if t == 1116 {
        let e98 = need!(env, "Images/Extra_98");
        pretty_star(out, e98, op, (false, false), vector99, cmul([255, 255, 255, 0], 0.5f32), [0, 160, 255, 255], p.ai[0], 0f32, 5f32, 5f32, 20f32, PI / 2f32, [0.7f32, 1.5f32], [1f32, 1f32]);
    }
    if t == 1115 && p.ai[1] == 0f32 {
        let from_value3 = p.ai[0] % 20f32;
        // `Player.GetSlowMagicUseRate`: 1 / 2.5 under `slowMagicUse`, else 1.
        let rate = if p.owner.slow_magic_use { 1f32 / 2.5f32 } else { 1f32 };
        let num431 = remap(from_value3, 0f32, 20f32 * rate, 0.33f32, 0f32);
        let num432 = remap(from_value3, 0f32, 20f32 * rate, 1f32, 1.5f32);
        let s = p.scale * num432;
        put(out, texture2d4.0, rf(rectangle23), vector99, cmul([255, 255, 255, 0], num431), p.rotation, origin32, [s, s], dir);
    } else if matches!(t, 715..=718) {
        rectangle23[0] += rectangle23[2];
        let mut c = celeb2_color(p);
        c[3] = 80;
        put(out, texture2d4.0, rf(rectangle23), vector99, c, p.rotation, origin32, [p.scale, p.scale], dir);
    } else if t == 702 {
        let value122 = need!(env, "Images/Flame_5");
        let origin36 = [(value122.1).0 as f32 / 2f32, (value122.1).1 as f32 / 2f32];
        let vector110 = rotated_by([(5 * p.sprite_direction) as f32, -10f32], p.rotation as f64);
        let mut seed2 = (p.local_ai[0] / 4f32) as u64;
        let full = [0f32, 0f32, (value122.1).0 as f32, (value122.1).1 as f32];
        for _ in 0..5 {
            let color116: Rgba = [100, 100, 100, 0];
            let x14 = random_int(&mut seed2, -10, 11) as f32 * 0.15f32;
            let y22 = random_int(&mut seed2, -10, 1) as f32 * 0.35f32;
            put(out, value122.0, full, add(add(vector99, vector110), [x14, y22]), color116, p.rotation, origin36, [1f32, 1f32], dir);
        }
    } else if t == 663 || t == 665 || t == 667 {
        let value123 = match t {
            665 => need!(env, "Images/Glow_222"),
            667 => need!(env, "Images/Glow_223"),
            _ => need!(env, "Images/Glow_221"),
        };
        let num434 = rot_vec(p.local_ai[0] / 100f32 * (PI * 2f32))[0] * 1f32 + 1f32;
        let color117 = cmul(cmul([140, 100, 40, 0], num434 / 4f32 + 0.5f32), 1f32);
        let mut k = 0f32;
        while k < 4f32 {
            put(out, value123.0, rf(rectangle23), add(vector99, mul(rot_vec(k * (PI / 2f32)), num434)), color117, p.rotation, origin32, [p.scale, p.scale], dir);
            k += 1f32;
        }
    } else if t == 963 {
        let num436 = p.owner.owned_970 - 1;
        let num437 = (num436 + 3) % 3;
        let num438 = num436 / 3;
        let _ = rgb_to_hsl([250, 150, 180, 255]);
        let mut vector111 = [0f32, 1f32, 0.6f32];
        if num438 == 1 {
            vector111 = rgb_to_hsl(HOT_PINK);
            vector111[2] += 0.1f32;
            vector111[0] -= 0.05f32;
        }
        vector111[0] = (vector111[0] - num438 as f32 * 0.13f32 + 1f32) % 1f32;
        let old_color = hsl_to_rgb(vector111[0], vector111[1], vector111[2]);
        let c = center(p);
        let color118 = light_times(p, env, (c[0] / 16f32) as i32, (c[1] / 16f32) as i32, old_color);
        rectangle23[0] += rectangle23[2] * (1 + num437);
        put(out, texture2d4.0, rf(rectangle23), vector99, color118, p.rotation, origin32, [p.scale, p.scale], dir);
    } else if t == 773 && length(p.velocity) == 0f32 {
        let g = need!(env, "Images/Glow_266");
        put(out, g.0, rf(rectangle23), vector99, cmul(WHITE, mtc), p.rotation, origin32, [p.scale, p.scale], dir);
    } else if t == 658 {
        put(out, texture2d4.0, rf(rectangle23), vector99, color106, 0f32, origin32, mul([1f32, 8f32], p.scale), dir);
    } else if t == 602 {
        let e60 = need!(env, "Images/Extra_60");
        let e59 = need!(env, "Images/Extra_59");
        let mut color119 = color106;
        color119[3] = 0;
        color119 = cmul(color119, 0.3f32);
        let o60 = [(e60.1).0 as f32 / 2f32, (e60.1).1 as f32 / 2f32];
        put(out, e60.0, [0f32, 0f32, (e60.1).0 as f32, (e60.1).1 as f32], vector99, color119, p.rotation - PI / 2f32, o60, [p.scale, p.scale], dir);
        color119 = color106;
        color119[3] = 0;
        color119 = cmul(color119, 0.13f32);
        let o59 = [(e59.1).0 as f32 / 2f32, (e59.1).1 as f32 / 2f32];
        let s = p.scale * 0.9f32;
        put(out, e59.0, [0f32, 0f32, (e59.1).0 as f32, (e59.1).1 as f32], vector99, color119, p.rotation - PI / 2f32, o59, [s, s], dir);
    } else if t == 539 {
        let g = need!(env, "Images/Glow_140");
        put(out, g.0, rf(rectangle23), vector99, [255, 255, 255, 0], p.rotation, origin32, [p.scale, p.scale], dir);
    } else if t == 613 || t == 614 {
        let g = if t == 613 { need!(env, "Images/Glow_189") } else { need!(env, "Images/Glow_190") };
        let v = (128 - p.alpha / 2).clamp(0, 255) as u8;
        put(out, g.0, rf(rectangle23), vector99, [v, v, v, 0], p.rotation, origin32, [p.scale, p.scale], dir);
    } else if t == 574 {
        let g = need!(env, "Images/Glow_148");
        put(out, g.0, rf(rectangle23), vector99, [255, 255, 255, 0], p.rotation, origin32, [p.scale, p.scale], dir);
    } else if t == 691 || t == 692 || t == 693 {
        let value124 = match t {
            692 => need!(env, "Images/Glow_236"),
            693 => need!(env, "Images/Glow_237"),
            _ => need!(env, "Images/Glow_235"),
        };
        put(out, value124.0, rf(rectangle23), vector99, [255, 255, 255, 127], p.rotation, origin32, [p.scale, p.scale], dir);
    } else if t == 590 {
        let g = need!(env, "Images/Glow_168");
        let v = (127 - p.alpha / 2).clamp(0, 255) as u8;
        put(out, g.0, rf(rectangle23), vector99, [v, v, v, 0], p.rotation, origin32, [p.scale, p.scale], dir);
    } else if t == 623 || (625..=628).contains(&t) {
        if p.owner.ghost_fade != 0f32 {
            let num439 = p.owner.ghost_fade * 5f32;
            let mut k = 0f32;
            while k < 4f32 {
                let off = mul(rotated_by([0f32, 1f32], (k * (PI * 2f32) / 4f32) as f64), num439);
                put(out, texture2d4.0, rf(rectangle23), add(vector99, off), cmul(color106, 0.1f32), p.rotation, origin32, [p.scale, p.scale], dir);
                k += 1f32;
            }
        }
        if t == 623 && p.ai[0] == 2f32 && frame_ >= 14 && !stardust_guardian_punching(p, env, out) {
            return Some(false);
        }
    } else if t == 643 {
        if p.local_ai[1] > 0f32 {
            let num441 = ((PI * 2f32 * (p.local_ai[0] / 60f32)) as f64).cos() as f32 + 3f32 + 3f32;
            let mut k = 0f32;
            while k < 4f32 {
                let off = mul(rotated_by([0f32, 1f32], (k * (PI / 2f32)) as f64), num441);
                put(out, texture2d4.0, rf(rectangle23), add(vector99, off), cmul(color106, 0.2f32), p.rotation, origin32, [p.scale, p.scale], dir);
                k += 1f32;
            }
        }
    } else if t == 650 {
        let num443 = (p.local_ai[0] / (PI * 2f32)) as i32;
        let f = p.local_ai[0] % (PI * 2f32) - PI;
        let mut num444 = ieee_remainder(p.local_ai[1] as f64, 1.0) as f32;
        if num444 < 0f32 {
            num444 += 1f32;
        }
        let num445 = (p.local_ai[1] as f64).floor() as i32;
        let num446 = 1f32 + num445 as f32 * 0.02f32;
        let mut num447 = 5f32;
        if num443 as f32 == 1f32 {
            num447 = 7f32;
        }
        let vector112 = mul(mul(mul(rot_vec(f), num444), num447), p.scale);
        let e66 = need!(env, "Images/Extra_66");
        let o = [(e66.1).0 as f32 / 2f32, (e66.1).1 as f32 / 2f32];
        put(out, e66.0, [0f32, 0f32, (e66.1).0 as f32, (e66.1).1 as f32], add(vector99, vector112), color106, p.rotation, o, [num446, num446], (false, false));
    } else if t == 1092 {
        let alpha10 = remap(p.ai[1], 100f32, 120f32, 0f32, 1f32);
        put(out, texture2d4.0, rf(rectangle23), vector99, color_f(1f32, 1f32, 1f32, alpha10), p.rotation, origin32, [p.scale, p.scale], dir);
    }
    if t == 644 {
        put(out, texture2d4.0, rf(rectangle23), vector99, color106, 0f32, origin32, [p.scale, p.scale], dir);
    }
    if t == 1094 || t == 1113 {
        let mut value125 = rectangle23;
        let mut num448 = 414;
        if p.ai[0] >= 1000f32 {
            num448 = rectangle23[3] + 2;
        }
        value125[1] += num448 * 2;
        let mut seed3 = env.tile_frame_seed;
        for num449 in 0..2 {
            let mut vector113 = [random_int(&mut seed3, -1, 2) as f32, 0f32];
            vector113[1] = random_int(&mut seed3, -1, 2) as f32;
            if num449 == 0 {
                vector113 = [0f32, 0f32];
            }
            put(out, texture2d4.0, rf(value125), add(vector99, vector113), cmul([255, 255, 255, 127], op), p.rotation, origin32, [p.scale, p.scale], dir);
        }
        if p.alpha > 0 {
            let mut value126: Rgba = [255, 255, 255, 127];
            value126 = clerp(value126, [100, 210, 255, 127], remap(op, 0f32, 0.7f32, 0f32, 1f32));
            value126 = cmul(value126, remap(op, 0f32, 0.7f32, 0f32, 1f32) * remap(op, 0.7f32, 1f32, 1f32, 0f32));
            let mut value127 = rectangle23;
            value127[1] += num448;
            put(out, texture2d4.0, rf(value127), vector99, value126, p.rotation, origin32, [p.scale, p.scale], dir);
        }
    }
    if t == 1119 {
        let num450 = 150;
        let num451 = 30;
        let mut num452 = remap(p.ai[0], num450 as f32, (num450 - num451) as f32, 0f32, 1f32);
        if p.ai[0] < (num450 - num451) as f32 {
            num452 = remap(p.ai[0], (num450 - num451) as f32, (num450 - num451 - 10) as f32, 1f32, 0f32);
        }
        if num452 != 0f32 {
            let e98 = need!(env, "Images/Extra_98");
            let pos = add(vector99, rotated_by([(p.sprite_direction * 2) as f32, 0f32], p.rotation as f64));
            pretty_star(out, e98, num452, (false, false), pos, WHITE, GOLD, num452, 0f32, 1f32, 1f32, 1.2f32, 0f32, [1f32, 1f32], [1f32, 1f32]);
        }
    }
    Some(true)
}

/// `Math.IEEERemainder(x, y)`: `x - y * round_half_even(x / y)`.
fn ieee_remainder(x: f64, y: f64) -> f64 {
    let q = (x / y).round_ties_even();
    let r = x - y * q;
    if r == 0.0 {
        return 0.0f64.copysign(x);
    }
    r
}

/// `Main.DrawProj_StardustGuardianPunching` (Main.cs 36535-36569): six `Extra_46` punches with the draw-time `Main.rand`.
/// `false`: the sheet is not loaded.
fn stardust_guardian_punching(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> bool {
    if env.game_paused {
        return true;
    }
    let Some(value) = sheet(env, "Images/Extra_46") else { return false };
    let num = 6;
    let num2 = 20;
    let vector = sub(center(p), mul(mul(rot_vec(p.rotation), num2 as f32), p.sprite_direction as f32));
    let full = [0f32, 0f32, (value.1).0 as f32, (value.1).1 as f32];
    for _ in 0..num {
        let num3 = with_rand(p, |r| r.next_float());
        let num4 = lerp_value(0f32, 0.3f32, num3, true) * lerp_value(1f32, 0.5f32, num3, true);
        let amount = lerp_value(0f32, 0.3f32, num3, true) * lerp_value(1f32, 0.5f32, num3, true);
        let num5 = lerp(0.6f32, 1f32, amount);
        let mut color = cmul([255, 255, 255, 127], num4 * 0.5f32);
        let origin = [(value.1).0 as f32 / 2f32, (value.1).1 as f32 / 2f32];
        let color2 = half_a(cmul(WHITE, num4));
        let mut color3 = cmul(color2, 0.5f32);
        let num6 = 1f32;
        let num7 = 1f32 + with_rand(p, |r| r.next_float()) * 0.5f32;
        let num8 = with_rand(p, |r| r.next_float_direction());
        let vector2 = mul(mul(mul([0.8f32, 0.8f32], num7), num6), num5);
        let num9 = 20f32 + lerp(0f32, 20f32, num3) + num7 * 16f32;
        let num10 = p.rotation + (if p.direction == 1 { 0f32 } else { PI }) + num8 * (PI * 2f32) * 0.04f32;
        let rotation = num10 + PI / 2f32;
        let circ = with_rand(p, |r| next_vector2_circular(r, 20f32, 20f32));
        let position = sub(add(add(vector, mul(rot_vec(num10), num9)), circ), p.screen);
        color = cmul(color, num6);
        color3 = cmul(color3, num6);
        put(out, value.0, full, position, color, rotation, origin, vector2, (false, false));
        put(out, value.0, full, position, color3, rotation, origin, mul(vector2, 0.8f32), (false, false));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_helpers() {
        assert!(in_list_33276(1089, false));
        assert!(in_list_33276(800, false) && !in_list_33276(779, false));
        assert!(!in_list_33276(3, false) && in_list_33276(3, true));
        assert!(in_list_33808(1094) && in_list_33808(963) && !in_list_33808(1089));
        // `Main.rgbToHsl(Color.HotPink)`.
        let h = rgb_to_hsl(HOT_PINK);
        assert!((h[0] - 0.9166667).abs() < 1e-5 && (h[1] - 1f32).abs() < 1e-5 && (h[2] - 0.7058824).abs() < 1e-5);
        assert_eq!(ieee_remainder(2.5, 1.0), 0.5);
        assert_eq!(ieee_remainder(3.75, 1.0), -0.25);
    }
}
