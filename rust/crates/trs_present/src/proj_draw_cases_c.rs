//! The final branch's per-type cases of vanilla's `Main.DrawProjDirect`, part 3 (plan 69, 7d3c): pristine Main.cs
//! 34737-35770, from where 7d3b stops to the end of the branch, each case in vanilla's order and float order. The
//! branch's shared draws are part of this range (the frame draw of `projFrames > 1`, 35048-35258, and the single-sheet draw
//! of a non-bobber with its glow mask, 35567-35646), and several cases sit inside them or draw before and after them, so
//! the whole rest of the branch is here: every projectile that reaches 34737 is drawn by [`draw`].
//!
//! Ported: the type list of 34903 (398, 423 with `Glow_0`, 450, 1022 with `Glow_354`, 1036; 393-395 take an earlier
//! case), 385, 388, the frame block's cases (308/377's half-width sheet, 111 in the owner's shirt colour, 211 under a dye,
//! 344 and 920/921's afterimages, 335, 897/899 and 891's glow masks, 595's undershirt copies, 387's `Eye_Laser_Small`,
//! 525/960's money-trough outline with the interaction's result as an input), 383/399, 157/378, 306, 256, `aiStyle` 27,
//! `aiStyle` 19 (`DrawProj_Spear`, Main.cs 35974-36052: its case line is in this range, so it is ported here, not in
//! 7d6; with `AI_019_Spears_GetExtensionHitbox`, Projectile.cs 47044-47083, and `Player.RotatedRelativePoint`, Player.cs
//! 4209-4236), 451, 434, 301, 94, 554 (`Extra_307`), 563 (`hslToRgb` and `Lighting.GetColor` per trail point), 1114,
//! 323, 117, the non-bobber body with its glow mask, 473, 511-513, 312 and 326-328 (`TileFrameSeed` jitter), 106
//! (`Light_Disc`), 554/603, 604, 553.
//!
//! Not ported (the dispatch still routes them away):
//! * 466 (34737) and 580 (34779): drawn only through `Utils.DrawLaser` (`DelegateMethods.LightningLaserDraw`), whose
//!   `SpriteBatch.Draw` calls the probe's recorder does not capture (as 7d3a's 632 and 642).
//! * 445 (34817, the laser drill): draws the owner's held item sheet at the held item's `scale` (prefixes change it; the
//!   snapshot does not carry it). (Data.)
//! * 1093, 1112, 1118 (in 34903's list): `Utils.DrawNotificationIcon` (Utils.cs 445-465: a `SpriteBatch.Draw` outside
//!   Main.cs, which the probe does not record, and `Main.LocalPlayer.gravDir`). (Probe / data.)
//! * 1025 (35084): `LocalPlayer.miscCounter`, the snapshot's `PlayerSnap::misc_counter` of the local slot (`ProjEnv::local_misc_counter`, 2026-12-11).
//! * 966 (35153, 35174): `npc[(int)ai[1]].active` and `.Center` (an NPC slot's state, as 7d3b's 537 and 456). (Data.)
//! * The `bobber` block (35512): `polePosX` / `polePosY` are locals the fishing-line draw computes (28905, 7d5a); every
//!   bobber type takes that case first. (7d5a.)
//! * 1101, 1102 (35621): `Item.GetPhaseColor` reads `Main.LocalPlayer.miscCounterNormalized`. (Data.)
//!
//! Skipped (not draws): `TryInteractingWithMoneyTrough` (525/960: the local player's hover and right click, for the
//! client's input UI, as 7d2b's `DespawnItemIcon`): its result is [`ProjEnv::money_trough`] (0 while the client has no
//! cursor UI; the probe's local player never reaches it either). `DrawProj_Spear`'s last call,
//! `spriteBatch.Draw(MagicPixel, rect, Color.White * 0f)`, draws a fully transparent rectangle (vanilla's record has no
//! sprite for it); it is left out.
//!
//! `Main.TileFrameSeed` (312, 326-328): [`ProjEnv::tile_frame_seed`], the client's own copy (`VALIDATION_RULES.md`, the
//! `TileFrameSeed` row). No case here calls `Main.rand`.
//!
//! Numbers as .NET computes them: `(int)` of a float that is NaN or out of range gives `int.MinValue` (the x64
//! `cvttss2si` the probe's runtime uses; [`net_i32`]), and `Rectangle` arithmetic wraps. A spear's extension box is NaN
//! for an owner whose `itemAnimationMax` is 0 (a fresh `Player`, the probe's owner): vanilla draws its four `Extra_98`
//! sprites with NaN and huge values and colour 0, and the port does the same.

use std::f32::consts::PI;

use trs_render::{Sprite, TextureId};

use crate::npc_draw::{clerp, cmul, hsl_to_rgb, is_food, item_animation, item_draw_frame, wrapped_lerp, Rgba};
use crate::npc_draw_boss::random_int;
use crate::proj_draw::{get_alpha, get_alpha_with_alpha, opacity, ProjDraw, ProjOwner, Route, Sheets};
use crate::proj_draw_cases_a::{add, center, color_f, length, mul, put, remap, rot_vec, rotated_by, sheet, sub, to_rotation, Ctx, V, WHITE};
use crate::proj_draw_cases_b::light_times;
use crate::proj_draw_tables::proj_frames;

/// `ItemID.Count` (pristine ID/ItemID.cs).
const ITEM_COUNT: i32 = 6196;

/// The extra sheets a type's case here draws with (besides `Images/Projectile_<type>` and its glow mask), by asset name.
pub fn textures_of(t: i32) -> &'static [&'static str] {
    match t {
        423 => &["Images/Glow_0"],
        1022 => &["Images/Glow_354"],
        // 35084 (1025): the two hands of NPC 594 (`ai[0]` 0).
        1025 => &["Images/NPC_594"],
        // Only for a display doll (`flag`): the item sheets of 595 and 735.
        595 => &["Images/Item_3368"],
        735 => &["Images/Item_4144"],
        897 => &["Images/Glow_279"],
        899 => &["Images/Glow_281"],
        891 => &["Images/Glow_277"],
        387 => &["Images/Eye_Laser_Small"],
        // Only while the money trough is hovered (`money_trough` != 0).
        525 => &["Images/Extra_94"],
        960 => &["Images/Extra_244"],
        434 => &["Images/MagicPixel"],
        // The spears with an extension box (`AI_019_Spears_GetExtensionHitbox`).
        46 | 105 | 153 => &["Images/Extra_98"],
        554 => &["Images/Extra_307"],
        106 => &["Images/Light_Disc"],
        _ => &[],
    }
}

/// `SpriteEffects` as (FlipHorizontally, FlipVertically).
type Fx = (bool, bool);

const RED: Rgba = [255, 0, 0, 255];

/// `(int)f` of a float as .NET on x64 computes it: truncation; NaN and values out of the `int` range give `int.MinValue`.
pub(crate) fn net_i32(f: f32) -> i32 {
    if f.is_nan() || f >= 2147483648f32 || f < -2147483648f32 {
        i32::MIN
    } else {
        f as i32
    }
}

/// `new Color(int r, int g, int b, int a)`: each channel clamped.
fn ci(r: i32, g: i32, b: i32, a: i32) -> Rgba {
    [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, a.clamp(0, 255) as u8]
}
/// `(byte)f`: truncation to an int, then the low 8 bits.
fn fbyte(v: f32) -> u8 {
    (net_i32(v)) as u8
}
/// `c.R = (byte)((float)(int)c.R * k)` for R, G, B and A.
fn scale_channels(c: Rgba, k: f32) -> Rgba {
    [fbyte(c[0] as i32 as f32 * k), fbyte(c[1] as i32 as f32 * k), fbyte(c[2] as i32 as f32 * k), fbyte(c[3] as i32 as f32 * k)]
}
/// `Vector2.Lerp` (FNA: per component `v1 + (v2 - v1) * amount`).
fn vlerp(a: V, b: V, t: f32) -> V {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
/// `proj.oldPos[k]` (zero outside the trail the draw input carries).
fn old_pos(p: &ProjDraw, k: usize) -> V {
    p.trail.get(k).map_or([0f32, 0f32], |q| q.pos)
}
/// `Player.Bottom`.
fn owner_bottom(o: &ProjOwner) -> V {
    [o.position[0] + o.width as f32 / 2f32, o.position[1] + o.height as f32]
}
/// `Player.RotatedRelativePoint(pos)` (Player.cs 4209-4236; `reverseRotation` false, `addGfxOffY` true, no push).
pub(crate) fn rotated_relative_point(o: &ProjOwner, mut pos: V) -> V {
    let mut num = o.full_rotation;
    if o.sleeping {
        num = 0f32;
    }
    let vector = add(owner_bottom(o), [0f32, o.gfx_off_y]);
    let num2 = o.mount_player_offset / 2 + 4;
    let vector2 = add([0f32, -num2 as f32], rotated_by([0f32, num2 as f32], num as f64));
    pos[1] += o.gfx_off_y;
    pos = add(add(vector, rotated_by(sub(pos, vector), num as f64)), vector2);
    if o.sleeping {
        pos = add(pos, o.sleep_offset);
    }
    if o.sitting {
        pos = add(pos, add(o.sit_offset, [0f32, o.sit_seat]));
    }
    pos
}
/// `Utils.CenteredRectangle(Vector2 center, Vector2 size)`: x, y, w, h.
fn centered_rectangle(c: V, size: V) -> [i32; 4] {
    [net_i32(c[0] - size[0] / 2f32), net_i32(c[1] - size[1] / 2f32), net_i32(size[0]), net_i32(size[1])]
}
/// `Projectile.AI_019_Spears_GetExtensionHitbox(master, out extensionBox)` (Projectile.cs 47044-47083).
#[allow(unused_assignments)]
fn spear_extension_hitbox(p: &ProjDraw) -> Option<[i32; 4]> {
    let master = &p.owner;
    if master.item_animation < master.item_animation_max / 3 {
        return None;
    }
    let item_animation_max = master.item_animation_max;
    let item_animation = master.item_animation;
    let num = master.item_animation_max / 3;
    let num2 = remap(item_animation as f32, item_animation_max as f32, num as f32, 0f32, 1f32);
    let num3 = 10f32;
    let mut num4 = 30f32;
    let num5 = 10f32;
    let mut num6 = 10f32;
    match p.proj_type {
        105 => {
            num4 = 50f32;
            num6 = 20f32;
        }
        46 => {
            num4 = 50f32;
            num6 = 15f32;
        }
        153 => {
            num4 = 40f32;
            num6 = 10f32;
        }
        _ => return None,
    }
    num4 *= 1f32 / master.melee_speed;
    let num7 = num3 + num4 * num2;
    let num8 = num5 + num6 * num2;
    let f = to_rotation(p.velocity);
    let c = add(center(p), mul(rot_vec(f), num7));
    Some(centered_rectangle(c, [num8, num8]))
}

/// The rest of the final branch (Main.cs 34737-35770) for `p`: always draws (or waits for a sheet), unless the projectile
/// takes one of the cases left unported, which [`crate::proj_draw::route`] sends away before (returned as their line).
pub fn draw(p: &ProjDraw, ctx: &Ctx, sheets: &Sheets, out: &mut Vec<Sprite>) -> Route {
    let mut local = Vec::new();
    match draw_inner(p, ctx, sheets, &mut local) {
        Ok(true) => {
            out.extend(local);
            Route::Generic
        }
        Ok(false) => Route::Waiting,
        Err(line) => Route::Case(line),
    }
}

macro_rules! need {
    ($env:expr, $name:expr) => {
        match sheet($env, $name) {
            Some(s) => s,
            None => return Ok(false),
        }
    };
}

/// `Main.DrawProjDirect`'s laser drill (445, Main.cs 34817-34899): two magic-pixel chains (LimeGreen and CornflowerBlue at half
/// alpha, the first two before the item and the last two after it, only when not a preview doll and the drill is far enough),
/// the owner's held item (`inventory[selectedItem]`: `held_type`, `held_item_scale`) on the line from the drill to the owner's
/// `RotatedRelativePoint(MountedCenter)`, its glow mask 39, and the drill head with glow mask 40 (alpha by `localAI[0]`, only
/// when not a preview doll). `dir` gets `FlipVertically` at gravDir -1 (34818). Every sheet is looked up before anything is
/// pushed, so a missing sheet returns `Ok(false)` with `out` untouched.
fn laser_drill(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> Result<bool, u32> {
    let env = ctx.env;
    let owner = &p.owner;
    let flag = p.preview_display_doll || owner.display_doll;
    let scr = p.screen;
    let dir: Fx = (ctx.flip, owner.grav_dir == -1f32);
    let pc = ctx.projectile_color;
    let (tw, th) = ctx.tex_size;
    let Some(mp) = sheet(env, "Images/MagicPixel") else { return Ok(false) };
    let Some(item) = sheet(env, &format!("Images/Item_{}", owner.held_type)) else { return Ok(false) };
    let Some(glow39) = sheet(env, "Images/Glow_39") else { return Ok(false) };
    let glow40 = if flag {
        None
    } else {
        match sheet(env, "Images/Glow_40") {
            Some(g) => Some(g),
            None => return Ok(false),
        }
    };
    let scale = owner.held_item_scale;

    // `Vector2 vector116 = proj.position + new Vector2(proj.width, proj.height) / 2f + Vector2.UnitY * proj.gfxOffY - screenPosition`.
    let pos116 = sub(add(add(p.position, [p.width as f32 / 2f32, p.height as f32 / 2f32]), [0f32, p.gfx_offset_y]), scr);
    // `vector117 = player.RotatedRelativePoint(mountedCenter) + Vector2.UnitY * player.gfxOffY`.
    let vec117 = add(rotated_relative_point(owner, owner.mounted_center), [0f32, owner.gfx_off_y]);
    let vec118 = sub(add(pos116, scr), vec117);
    let vec119 = normalize_v(vec118);
    let num458 = length(vec118);
    let num459 = (vec118[1] as f64).atan2(vec118[0] as f64) as f32 + PI / 2f32;
    let num460 = -5f32;
    let num461 = num460 + 30f32;
    let vec120 = vlerp(add(pos116, scr), add(vec117, mul(vec119, num461)), 0.5f32);
    // `vector121 = -Vector2.UnitY.RotatedBy(localAI[0] / 60 * PI)`, and its three quarter turns.
    let a = p.local_ai[0] / 60f32 * PI;
    let r = rotated_by([0f32, 1f32], a as f64);
    let v121 = [-r[0], -r[1]];
    let arms = [
        v121,
        rotated_by(v121, 1.5707963705062866f64),
        rotated_by(v121, 3.1415927410125732f64),
        rotated_by(v121, 4.71238899230957f64),
    ];
    let len = num458 - num461;
    let chains = !flag && num458 > num461;
    let base = sub(vec120, scr);
    if chains {
        for (k, arm) in arms.iter().enumerate().take(2) {
            magic_pixel(out, mp.0, base, *arm, num459, len, k % 2 == 0, dir);
        }
    }
    // 34851: `Lighting.GetColor((int)vector117.X / 16, (int)vector117.Y / 16)`.
    let color120 = crate::proj_draw_cases_a::light(p, env, vec117[0] as i32 / 16, vec117[1] as i32 / 16);
    let item_pos = add(sub(vec117, scr), mul(vec119, num460));
    let item_rot = p.rotation + PI / 2f32 + if !dir.0 { PI } else { 0f32 };
    let item_origin: V = [if dir.0 { item.1 .0 as f32 } else { 0f32 }, item.1 .1 as f32 / 2f32 + 1f32];
    put(out, item.0, [0f32, 0f32, item.1 .0 as f32, item.1 .1 as f32], item_pos, color120, item_rot, item_origin, [scale, scale], dir);
    put(out, glow39.0, [0f32, 0f32, glow39.1 .0 as f32, glow39.1 .1 as f32], item_pos, ci(255, 255, 255, 0), item_rot, item_origin, [scale, scale], dir);
    if chains {
        for (k, arm) in arms.iter().enumerate().skip(2) {
            magic_pixel(out, mp.0, base, *arm, num459, len, k % 2 == 0, dir);
        }
    }
    if let Some(glow40) = glow40 {
        // `float num464 = localAI[0] / 60; if (num464 > 0.5f) num464 = 1f - num464;`
        let mut num464 = p.local_ai[0] / 60f32;
        if num464 > 0.5f32 {
            num464 = 1f32 - num464;
        }
        let alpha11 = get_alpha(p, pc);
        let origin: V = [tw as f32 / 2f32, th as f32 / 2f32];
        put(out, ctx.tex, [0f32, 0f32, tw as f32, th as f32], pos116, cmul(cmul(alpha11, num464), 2f32), p.rotation, origin, [p.scale, p.scale], dir);
        put(out, glow40.0, [0f32, 0f32, glow40.1 .0 as f32, glow40.1 .1 as f32], pos116, cmul(cmul(alpha11, 0.5f32 - num464), 2f32), p.rotation, origin, [p.scale, p.scale], dir);
    }
    Ok(true)
}

/// One of the four magic-pixel chain quads (34830-34846): a 1x1 quad at `base + Vector2(arm.X, 0).RotatedBy(rot) * 4`, scaled
/// `(2, length)`, LimeGreen on the even indices and CornflowerBlue on the odd ones, at half alpha.
fn magic_pixel(out: &mut Vec<Sprite>, mp: TextureId, base: V, arm: V, rot: f32, len: f32, lime: bool, dir: Fx) {
    let offset = mul(rotated_by([arm[0], 0f32], rot as f64), 4f32);
    let colour = if lime { ci(50, 205, 50, 128) } else { ci(100, 149, 237, 128) };
    put(out, mp, [0f32, 0f32, 1f32, 1f32], add(base, offset), cmul(colour, 0.5f32), rot, [0.5f32, 0.5f32], [2f32, len], dir);
}

/// `Vector2.Normalize` (XNA: each component divided by the length).
fn normalize_v(v: V) -> V {
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let inv = 1f32 / len;
    [v[0] * inv, v[1] * inv]
}

/// Ok(true) drawn, `Ok(false)` a sheet is missing, `Err(line)` an unported case (never reached through the dispatch).
fn draw_inner(p: &ProjDraw, ctx: &Ctx, sheets: &Sheets, out: &mut Vec<Sprite>) -> Result<bool, u32> {
    let t = p.proj_type;
    let env = ctx.env;
    let pc = ctx.projectile_color;
    let mut dir: Fx = (ctx.flip, false);
    let tex = ctx.tex;
    let (tw, th) = ctx.tex_size;
    let full = [0f32, 0f32, tw as f32, th as f32];
    let (num151, num152) = (ctx.num151, ctx.num152);
    let num153 = ctx.num153;
    // `bool flag = proj.isAPreviewDisplayDoll || player.isDisplayDollOrInanimate;` (28429).
    let flag = p.preview_display_doll || p.owner.display_doll;
    let player = &p.owner;
    let scr = p.screen;
    let sc = [p.scale, p.scale];
    let h2 = (p.height / 2) as f32;
    // `new Vector2(proj.position.X - screenPosition.X + num153 + (float)num152, proj.position.Y - screenPosition.Y +
    // (float)(proj.height / 2) + proj.gfxOffY)`.
    let bpos = |num153: f32| [p.position[0] - scr[0] + num153 + num152 as f32, p.position[1] - scr[1] + h2 + p.gfx_offset_y];
    let borigin = |num153: f32| [num153, (p.height / 2 + num151) as f32];
    if t == 466 {
        return Err(34737);
    }
    if t == 580 {
        return Err(34779);
    }
    // 34817-34899: the laser drill's held item draw (`laser_drill`, L3 part D).
    if t == 445 {
        return laser_drill(p, ctx, out);
    }
    // 34903-34996.
    if (393..=395).contains(&t) || matches!(t, 398 | 423 | 1022 | 1036 | 450 | 1093 | 1118 | 1112) {
        if matches!(t, 1093 | 1112 | 1118) {
            return Err(34903);
        }
        let mut value132 = (tex, (tw, th));
        let num465 = th / proj_frames(t);
        let num466 = num465 * p.frame;
        let num467 = 2;
        let pos = add(sub(center(p), scr), [0f32, p.gfx_offset_y - num467 as f32]);
        let origin = [tw as f32 / 2f32, num465 as f32 / 2f32 + num151 as f32];
        put(out, value132.0, [0f32, num466 as f32, value132.1 .0 as f32, num465 as f32], pos, get_alpha(p, pc), p.rotation, origin, sc, dir);
        if t == 423 {
            value132 = need!(env, "Images/Glow_0");
            let c = ci(250, 250, 250, p.alpha);
            put(out, value132.0, [0f32, num466 as f32, value132.1 .0 as f32, num465 as f32], pos, c, p.rotation, origin, sc, dir);
        }
        if t == 1022 {
            value132 = need!(env, "Images/Glow_354");
            let c = ci(250, 250, 250, p.alpha);
            put(out, value132.0, [0f32, num466 as f32, value132.1 .0 as f32, num465 as f32], pos, c, p.rotation, origin, sc, dir);
        }
        // `if (proj.type != 1093 && proj.type != 1112 && proj.type != 1118) return;` (the three are routed away above).
        return Ok(true);
    }
    // 34998-35017.
    if t == 385 {
        let num473 = th / proj_frames(t);
        let y23 = num473 * p.frame;
        let num474 = 8;
        let num475 = 2;
        let value137 = 0.4f32;
        let src = [0f32, y23 as f32, tw as f32, num473 as f32];
        let origin = [tw as f32 / 2f32, num473 as f32 / 2f32];
        let mut num476 = 1;
        while num476 < num474 {
            let mut new_color3 = pc;
            new_color3 = get_alpha(p, new_color3);
            new_color3 = cmul(new_color3, (num474 - num476) as f32 / 15f32);
            let alpha12 = get_alpha(p, pc);
            let pos = add(sub(add(old_pos(p, num476 as usize), [p.width as f32 / 2f32, p.height as f32 / 2f32]), scr), [0f32, p.gfx_offset_y]);
            let s = crate::proj_draw_cases_a::lerp(p.scale, value137, num476 as f32 / 15f32);
            put(out, tex, src, pos, clerp(alpha12, new_color3, 0.3f32), p.rotation, origin, [s, s], dir);
            num476 += num475;
        }
        let pos = add(sub(center(p), scr), [0f32, p.gfx_offset_y]);
        put(out, tex, src, pos, get_alpha(p, pc), p.rotation, origin, sc, dir);
        return Ok(true);
    }
    // 35019-35046.
    if t == 388 {
        let num477 = th / proj_frames(t);
        let y24 = num477 * p.frame;
        let (num478, num479) = if p.ai[0] == 2f32 { (10, 1) } else { (3, 1) };
        let src = [0f32, y24 as f32, tw as f32, num477 as f32];
        let origin = [num153, (p.height / 2 + num151) as f32];
        let off = [num153 + num152 as f32, h2 + p.gfx_offset_y];
        let mut num480 = 1;
        while num480 < num478 {
            let mut new_color4 = pc;
            new_color4 = get_alpha(p, new_color4);
            new_color4 = cmul(new_color4, (num478 - num480) as f32 / 15f32);
            let position27 = add(sub(old_pos(p, num480 as usize), scr), off);
            put(out, tex, src, position27, new_color4, p.rotation, origin, sc, dir);
            num480 += num479;
        }
        put(out, tex, src, add(sub(p.position, scr), off), get_alpha(p, pc), p.rotation, origin, sc, dir);
        return Ok(true);
    }
    // 35048-35258: the frame draw.
    if proj_frames(t) > 1 {
        return frame_block(p, ctx, sheets, flag, out);
    }
    // 35260-35265.
    if t == 383 || t == 399 {
        put(out, tex, full, sub(center(p), scr), get_alpha(p, pc), p.rotation, [tw as f32 / 2f32, th as f32 / 2f32], sc, dir);
        return Ok(true);
    }
    // 35266-35285: 157/378, 306, 256 and `aiStyle` 27 at the centre without `gfxOffY`.
    let cpos = [p.position[0] - scr[0] + (p.width / 2) as f32, p.position[1] - scr[1] + h2];
    if t == 157 || t == 378 || t == 306 || t == 256 {
        put(out, tex, full, cpos, get_alpha(p, pc), p.rotation, [(tw / 2) as f32, (th / 2) as f32], sc, dir);
        return Ok(true);
    }
    if p.ai_style == 27 {
        put(out, tex, full, cpos, get_alpha(p, pc), p.rotation, [tw as f32, 0f32], sc, dir);
        return Ok(true);
    }
    // 35286-35290.
    if p.ai_style == 19 {
        return spear(p, ctx, out);
    }
    // 35291-35295.
    if t == 451 {
        put(out, tex, full, sub(center(p), scr), get_alpha(p, pc), p.rotation, [tw as f32, 0f32], sc, dir);
        return Ok(true);
    }
    // 35296-35314.
    if t == 434 {
        let (px, _) = need!(env, "Images/MagicPixel");
        let vector131 = [p.ai[0], p.ai[1]];
        let v = sub(p.position, vector131);
        let num500 = ((v[0] * v[0] + v[1] * v[1]) as f64).sqrt() as f32;
        let rotation34 = to_rotation(v) + PI / 2f32;
        let vector132 = vlerp(p.position, vector131, 0.5f32);
        let mut red = RED;
        red[3] = 0;
        let mut white8 = WHITE;
        red = cmul(red, p.local_ai[0]);
        white8 = cmul(white8, p.local_ai[0]);
        let num501 = ((p.damage / 50) as f64).sqrt() as f32;
        let pos = sub(vector132, scr);
        let one = [0f32, 0f32, 1f32, 1f32];
        let o = [0.5f32, 0.5f32];
        put(out, px, one, pos, red, rotation34, o, [2f32 * num501, num500 + 8f32], dir);
        put(out, px, one, pos, red, rotation34, o, [4f32 * num501, num500], dir);
        put(out, px, one, pos, white8, rotation34, o, [2f32 * num501, num500], dir);
        return Ok(true);
    }
    // 35315-35372.
    if t == 301 {
        let mut origin39 = borigin(num153);
        if flag {
            origin39 = [14f32, (th - 14) as f32];
            dir = (false, false);
        }
        let base = bpos(num153);
        let vector133 = mul(mul(rot_vec(p.rotation - PI / 4f32), 16f32), p.scale);
        let mut num502 = 9;
        while num502 >= 0 {
            if !flag {
                let mut alpha15 = get_alpha(p, pc);
                let num503 = (9 - num502) as f32 / 9f32;
                alpha15 = scale_channels(alpha15, num503);
                // `float num504 = (float)(9 - num502) / 9f; num504 = 1f;`
                let num504 = 1f32;
                if p.ai[0] == 1f32 {
                    alpha15 = cmul(alpha15, 0.5f32);
                }
                if p.ai[0] == 0f32 && p.ai[0] < 30f32 {
                    alpha15 = cmul(alpha15, 0f32);
                }
                let num505 = p.rotation + p.direction as f32 * (-PI / 10f32) * (num502 + 1) as f32;
                let vector134 = mul(mul(mul(rot_vec(num505 - PI / 4f32), 4f32), p.scale), num504);
                let pos = add(add(vector134, mul(mul(p.velocity, -num502 as f32), 0.45f32)), base);
                put(out, tex, full, pos, cmul(alpha15, 0.5f32), num505, origin39, [num504 * p.scale, num504 * p.scale], dir);
                let pos = add([-vector134[0], -vector134[1]], base);
                let s = num504 * p.scale * 0.8f32;
                put(out, tex, full, pos, cmul(alpha15, 0.05f32), num505 + PI, origin39, [s, s], dir);
            }
            num502 -= 2;
        }
        if p.owner_hit_check && player.grav_dir == -1f32 {
            if player.direction == 1 {
                dir = (true, false);
            } else if player.direction == -1 {
                dir = (false, false);
            }
        }
        if !flag {
            let s = p.scale * 0.8f32;
            put(out, tex, full, add([-vector133[0], -vector133[1]], base), cmul(get_alpha(p, pc), 0.1f32), p.rotation + PI, origin39, [s, s], dir);
        }
        put(out, tex, full, add(vector133, base), get_alpha(p, pc), p.rotation, origin39, sc, dir);
        if !flag && p.ai[0] == 0f32 && p.ai[1] < 30f32 {
            put(out, tex, full, add(vector133, base), [255, 255, 255, 64], p.rotation, origin39, sc, dir);
        }
        return Ok(true);
    }
    // 35373-35511: the draws before the body (they fall through).
    if t == 94 && p.ai[1] > 6f32 {
        for num506 in 0..10 {
            let alpha16 = scale_channels(get_alpha(p, pc), (9 - num506) as f32 / 9f32);
            let num508 = (9 - num506) as f32 / 9f32;
            let o = old_pos(p, num506 as usize);
            let pos = [o[0] - scr[0] + num153 + num152 as f32, o[1] - scr[1] + h2 + p.gfx_offset_y];
            let s = num508 * p.scale;
            put(out, tex, full, pos, alpha16, p.rotation, borigin(num153), [s, s], dir);
        }
    }
    if t == 554 {
        let (value143, (w143, h143)) = need!(env, "Images/Extra_307");
        let from_value4 = remap(crate::proj_draw_cases_a::length(p.velocity), 0f32, 16f32, 0f32, 1f32);
        // `num509` and `num510` are computed, then overwritten with 1f.
        let _num509 = remap(from_value4, 0f32, 1f32, 1f32, 0.7f32);
        let _num510 = remap(from_value4, 0f32, 1f32, 1f32, 0f32);
        let mut num510 = 1f32;
        let num509 = 1f32;
        dir = if p.direction != -1 { (true, false) } else { (false, false) };
        let num512 = 24;
        let num511 = num512 as f32 / num512 as f32;
        num510 *= num511;
        let num513 = 1.12f32;
        let src = [0f32, 0f32, w143 as f32, h143 as f32];
        let origin = [(w143 / 2) as f32, (h143 / 2) as f32];
        for num514 in 0..=4 {
            let num515 = p.velocity[0] * num514 as f32 * 0.5f32;
            let num516 = p.velocity[1] * num514 as f32 * 0.5f32;
            let pos = [
                p.position[0] - scr[0] + num153 + num152 as f32 - num515,
                p.position[1] - scr[1] + h2 + p.gfx_offset_y - num516,
            ];
            let k = 0.5f32 - num514 as f32 * 0.1f32;
            let c1 = cmul(cmul(cmul(cmul([40, 40, 127, 255], 0.5f32), num513), num509), k);
            let s1 = p.scale * num510 * (1f32 - num514 as f32 * 0.05f32);
            put(out, value143, src, pos, c1, p.rotation, origin, [s1, s1], dir);
            let c2 = cmul(cmul(cmul([120, 120, 255, 255], num513), num509), k);
            let s2 = p.scale * 0.75f32 * num510 * (1f32 - num514 as f32 * 0.05f32);
            put(out, value143, src, pos, c2, 0f32 - p.rotation, origin, [s2, s2], (!dir.0, dir.1));
        }
    }
    if t == 563 {
        let num517 = 10;
        let src = full;
        let origin = [(tw / 2) as f32, (th / 2) as f32];
        let off = [0f32 - scr[0] + num153 + num152 as f32, 0f32 - scr[1] + h2 + p.gfx_offset_y];
        let mut num518 = num517 - 1;
        while num518 >= 1 {
            let num519 = num518 as f32 / num517 as f32;
            let mut original_color = hsl_to_rgb((1f32 - num519) * (1f32 - num519) / 5f32 % 1f32, 1f32, 0.5f32);
            let o = old_pos(p, num518 as usize);
            // `oldPos[k].ToTileCoordinates()`: `(int)X >> 4`, `(int)Y >> 4`.
            original_color = light_times(p, env, net_i32(o[0]) >> 4, net_i32(o[1]) >> 4, original_color);
            original_color[3] = 127;
            original_color = cmul(original_color, (1f32 - num519) * (1f32 - num519));
            original_color = cmul(original_color, 0.65f32);
            put(out, tex, src, add(o, off), original_color, p.rotation, origin, sc, dir);
            let mid = vlerp(o, old_pos(p, (num518 - 1) as usize), 0.5f32);
            put(out, tex, src, add(mid, off), original_color, p.rotation, origin, sc, dir);
            num518 -= 1;
        }
    }
    if t == 1114 && p.ai[1] > 6f32 {
        for num520 in 0..10 {
            let alpha17 = scale_channels(get_alpha(p, pc), (9 - num520) as f32 / 9f32);
            let num522 = (9 - num520) as f32 / 9f32;
            let o = old_pos(p, num520 as usize);
            let pos = [o[0] - scr[0] + num153 + num152 as f32, o[1] - scr[1] + h2 + p.gfx_offset_y];
            let s = num522 * p.scale;
            put(out, tex, full, pos, alpha17, p.rotation, borigin(num153), [s, s], dir);
        }
    }
    if t == 323 && p.alpha == 0 {
        for num523 in 1..8 {
            let num524 = p.velocity[0] * num523 as f32;
            let num525 = p.velocity[1] * num523 as f32;
            let alpha18 = get_alpha(p, pc);
            let num526 = match num523 {
                1 => 0.7f32,
                2 => 0.6f32,
                3 => 0.5f32,
                4 => 0.4f32,
                5 => 0.3f32,
                6 => 0.2f32,
                7 => 0.1f32,
                _ => 0f32,
            };
            let alpha18 = scale_channels(alpha18, num526);
            let pos = [p.position[0] - scr[0] + num153 + num152 as f32 - num524, p.position[1] - scr[1] + h2 + p.gfx_offset_y - num525];
            let s = num526 + 0.2f32;
            put(out, tex, full, pos, alpha18, p.rotation, borigin(num153), [s, s], dir);
        }
    }
    if t == 117 && p.ai[0] > 3f32 {
        for num527 in 1..5 {
            let num528 = p.velocity[0] * num527 as f32;
            let num529 = p.velocity[1] * num527 as f32;
            let alpha19 = get_alpha(p, pc);
            let num530 = match num527 {
                1 => 0.4f32,
                2 => 0.3f32,
                3 => 0.2f32,
                4 => 0.1f32,
                _ => 0f32,
            };
            let alpha19 = scale_channels(alpha19, num530);
            let pos = [p.position[0] - scr[0] + num153 + num152 as f32 - num528, p.position[1] - scr[1] + h2 + p.gfx_offset_y - num529];
            put(out, tex, full, pos, alpha19, p.rotation, borigin(num153), sc, dir);
        }
    }
    // 35512-35647: the bobber (7d5a: `polePosX` / `polePosY` from the fishing line, `Ctx::pole_pos`), or the body.
    let mut alpha_after = p.alpha;
    if p.bobber {
        if p.ai[1] > 0f32 && p.ai[1] < ITEM_COUNT as f32 && p.ai[0] == 1f32 {
            let num531 = p.ai[1] as i32;
            let center8 = center(p);
            let vector135 = center8;
            let num532 = ctx.pole_pos[0] - vector135[0];
            let num533 = ctx.pole_pos[1] - vector135[1];
            let mut rotation35;
            if p.velocity[0] > 0f32 {
                dir = (false, false);
                rotation35 = (num533 as f64).atan2(num532 as f64) as f32;
                rotation35 += 0.785f32;
                if p.ai[1] == 2342f32 {
                    rotation35 -= 0.785f32;
                }
            } else {
                dir = (true, false);
                rotation35 = ((0f32 - num533) as f64).atan2((0f32 - num532) as f64) as f32;
                rotation35 -= 0.785f32;
                if p.ai[1] == 2342f32 {
                    rotation35 += 0.785f32;
                }
            }
            let (value145, size145) = need!(env, &format!("Images/Item_{num531}"));
            let mut value146 = [0f32, 0f32, size145.0 as f32, size145.1 as f32];
            if is_food(num531) && item_animation(num531).is_some() {
                // `itemAnimations[num531].GetFrame(texture, 0)`: cell 0, two pixels short.
                value146 = item_draw_frame(num531, size145, 0);
            }
            let origin = [(value146[2] as i32 / 2) as f32, (value146[3] as i32 / 2) as f32];
            put(out, value145, value146, sub(center8, scr), pc, rotation35, origin, sc, dir);
        } else if p.ai[0] <= 1f32 {
            put(out, tex, full, bpos(num153), get_alpha(p, pc), p.rotation, borigin(num153), sc, dir);
            if p.glow_mask != -1 {
                if let Some((value147, (gw, gh))) = sheets.glow {
                    let mut new_color5 = WHITE;
                    if t == 993 {
                        new_color5 = [p.disco[0].clamp(0, 255) as u8, p.disco[1].clamp(0, 255) as u8, p.disco[2].clamp(0, 255) as u8, 255];
                    }
                    put(out, value147, [0f32, 0f32, gw as f32, gh as f32], bpos(num153), get_alpha(p, new_color5), p.rotation, borigin(num153), sc, dir);
                } else {
                    return Ok(false);
                }
            }
        }
    } else {
    if p.owner_hit_check && player.grav_dir == -1f32 {
        if player.direction == 1 {
            dir = (true, false);
        } else if player.direction == -1 {
            dir = (false, false);
        }
    }
    let mut origin40 = borigin(num153);
    if flag {
        if p.ai_style == 2 {
            origin40 = [(tw / 2) as f32, (th - 4) as f32];
        } else if p.ai_style == 3 {
            origin40 = [(tw / 2) as f32, (th / 2) as f32];
            match t {
                6 | 19 | 52 | 113 | 867 => origin40 = [(if player.direction == -1 { 4 } else { tw - 4 }) as f32, (th - 4) as f32],
                272 => origin40 = [(if player.direction == -1 { 8 } else { tw - 8 }) as f32, (th - 4) as f32],
                1052 => origin40 = [(tw / 2) as f32, (th - 4) as f32],
                182 | 320 => origin40 = [(if player.direction == 1 { 4 } else { tw - 4 }) as f32, (th - 4) as f32],
                _ => {}
            }
        } else if p.ai_style == 9 && t == 491 {
            origin40 = [(tw / 2) as f32, (th - 4) as f32];
        }
    }
    let base = bpos(num153);
    // `GetAlpha` may write `proj.alpha` (254, 575, 596, 659); the glow mask below reads the written value.
    let (body, aa) = get_alpha_with_alpha(p, pc);
    alpha_after = aa;
    put(out, tex, full, base, body, p.rotation, origin40, sc, dir);
    if p.glow_mask != -1 {
        if t == 1101 || t == 1102 {
            // 35621 (Main.cs 35621-35629): the glow in `Item.GetPhaseColor(type)`, then at `drawColor: true` (half alpha).
            let Some((glow, _)) = sheets.glow else { return Ok(false) };
            let n = env.local_misc_counter as f32 / 300f32;
            put(out, glow, full, base, phase_colour(false, n), p.rotation, origin40, sc, dir);
            put(out, glow, full, base, phase_colour(true, n), p.rotation, origin40, sc, dir);
        } else if let Some((glow, _)) = sheets.glow {
            let color121 = ci(250, 250, 250, alpha_after);
            put(out, glow, full, base, color121, p.rotation, origin40, sc, dir);
        }
    }
    if t == 473 {
        put(out, tex, full, base, [255, 255, 0, 0], p.rotation, origin40, sc, dir);
    }
    if (511..=513).contains(&t) {
        let s = p.scale * (1f32 + opacity(p) * 1.75f32);
        put(out, tex, full, base, cmul(get_alpha(p, pc), 0.25f32), p.rotation, origin40, [s, s], dir);
    }
    if t == 312 {
        let Some((glow, _)) = sheets.glow else { return Ok(false) };
        let mut seed4 = env.tile_frame_seed;
        for _num534 in 0..4 {
            let x = random_int(&mut seed4, -2, 3);
            let y = random_int(&mut seed4, -2, 3);
            let vector136 = [x as f32, y as f32];
            put(out, glow, full, add(base, vector136), cmul([255, 255, 255, 255], 0.2f32), p.rotation, origin40, sc, dir);
        }
    }
    }
    // 35648-35770: the draws after the body.
    if t == 106 {
        let (value149, (w149, h149)) = need!(env, "Images/Light_Disc");
        let position29 = [p.position[0] - scr[0] + num153 + num152 as f32, p.position[1] - scr[1] + h2];
        let value150 = [0f32, 0f32, w149 as f32, h149 as f32];
        put(out, value149, value150, position29, [200, 200, 200, 0], p.rotation, borigin(num153), sc, dir);
    }
    if (326..=328).contains(&t) {
        let mut seed5 = env.tile_frame_seed;
        for num535 in 0..4 {
            let x = random_int(&mut seed5, -2, 3);
            let y = random_int(&mut seed5, -2, 3);
            let vector137 = [x as f32, y as f32];
            let pos = sub(
                add([p.position[0] - scr[0] + num153 + num152 as f32, p.position[1] - scr[1] + h2], vector137),
                mul(mul(p.velocity, 0.25f32), num535 as f32),
            );
            let s = p.scale - num535 as f32 * 0.2f32;
            put(out, tex, full, pos, cmul([120, 120, 120, 60], 1f32), p.rotation, borigin(num153), [s, s], dir);
        }
    }
    if t == 554 || t == 603 {
        for num536 in 1..5 {
            let num537 = p.velocity[0] * num536 as f32 * 0.5f32;
            let num538 = p.velocity[1] * num536 as f32 * 0.5f32;
            let alpha20 = get_alpha(p, pc);
            let num539 = match num536 {
                1 => 0.4f32,
                2 => 0.3f32,
                3 => 0.2f32,
                4 => 0.1f32,
                _ => 0f32,
            };
            let alpha20 = scale_channels(alpha20, num539);
            let pos = [p.position[0] - scr[0] + num153 + num152 as f32 - num537, p.position[1] - scr[1] + h2 + p.gfx_offset_y - num538];
            put(out, tex, full, pos, alpha20, p.rotation, borigin(num153), sc, dir);
        }
    } else if t == 604 {
        let mut num540 = p.ai[1] as i32 + 1;
        if num540 > 7 {
            num540 = 7;
        }
        for num541 in 1..num540 {
            let num542 = p.velocity[0] * num541 as f32 * 1.5f32;
            let num543 = p.velocity[1] * num541 as f32 * 1.5f32;
            let alpha21 = get_alpha(p, pc);
            let mut num544 = 0.4f32 - num541 as f32 * 0.06f32;
            num544 *= 1f32 - alpha_after as f32 / 255f32;
            let a = [
                fbyte(alpha21[0] as i32 as f32 * num544),
                fbyte(alpha21[1] as i32 as f32 * num544),
                fbyte(alpha21[2] as i32 as f32 * num544),
                fbyte(alpha21[3] as i32 as f32 * num544 / 2f32),
            ];
            let mut scale18 = p.scale;
            scale18 -= num541 as f32 * 0.1f32;
            let pos = [p.position[0] - scr[0] + num153 + num152 as f32 - num542, p.position[1] - scr[1] + h2 + p.gfx_offset_y - num543];
            put(out, tex, full, pos, a, p.rotation, borigin(num153), [scale18, scale18], dir);
        }
    } else if t == 553 {
        for num545 in 1..5 {
            let num546 = p.velocity[0] * num545 as f32 * 0.4f32;
            let num547 = p.velocity[1] * num545 as f32 * 0.4f32;
            let alpha22 = get_alpha(p, pc);
            let num548 = match num545 {
                1 => 0.4f32,
                2 => 0.3f32,
                3 => 0.2f32,
                4 => 0.1f32,
                _ => 0f32,
            };
            let alpha22 = scale_channels(alpha22, num548);
            let pos = [p.position[0] - scr[0] + num153 + num152 as f32 - num546, p.position[1] - scr[1] + h2 + p.gfx_offset_y - num547];
            put(out, tex, full, pos, alpha22, p.rotation, borigin(num153), sc, dir);
        }
    }
    Ok(true)
}

/// 35048-35258: the frame draw of a `projFrames > 1` projectile and its cases. Always returns in vanilla.
fn frame_block(p: &ProjDraw, ctx: &Ctx, _sheets: &Sheets, flag: bool, out: &mut Vec<Sprite>) -> Result<bool, u32> {
    let t = p.proj_type;
    let env = ctx.env;
    let mut projectile_color = ctx.projectile_color;
    let dir: Fx = (ctx.flip, false);
    let (num151, num152) = (ctx.num151, ctx.num152);
    let mut num153 = ctx.num153;
    let player = &p.owner;
    let scr = p.screen;
    let sc = [p.scale, p.scale];
    let h2 = (p.height / 2) as f32;
    let mut value139 = (ctx.tex, ctx.tex_size);
    let mut flag43 = false;
    if flag {
        if t == 595 {
            value139 = need!(env, "Images/Item_3368");
            flag43 = true;
        }
        if t == 735 {
            value139 = need!(env, "Images/Item_4144");
            flag43 = true;
        }
    }
    let mut num481 = value139.1 .0;
    let mut num482 = value139.1 .1 / proj_frames(t);
    let y25 = num482 * p.frame;
    let mut x15 = 0;
    if flag && flag43 {
        num482 = value139.1 .1;
    }
    if t == 308 || t == 377 {
        num481 /= 2;
        num153 /= 2f32;
        if p.ai[2] == 1f32 {
            x15 = num481;
        }
    }
    let pos = [p.position[0] - scr[0] + num153 + num152 as f32, p.position[1] - scr[1] + h2 + p.gfx_offset_y];
    let origin = [num153, (p.height / 2 + num151) as f32];
    let own = ctx.tex;
    if t == 1025 {
        // 35084-35112 (Main.cs): with `ai[0]` 0, two hands from NPC 594 (`Frame(8, 1, 1 + k)`: k 4, 1, 6 for the three) swaying
        // with the local player's `miscCounter` (`env.local_misc_counter`, the snapshot's value of the local slot); the body is drawn at `num483`
        // in the frame's rectangle, then the block returns.
        let alpha13 = get_alpha(p, projectile_color);
        let mut num483 = 0f32;
        if p.ai[0] == 0f32 {
            let mc = env.local_misc_counter as f32;
            let num484 = mc % 75f32 / 75f32;
            let num485 = mc % 100f32 / 100f32;
            num483 += (num485 * (PI * 2f32)).sin() * 2f32;
            let (hand, hand_size) = need!(env, "Images/NPC_594");
            let c = center(p);
            let position28 = add(add(c, [0f32, p.gfx_offset_y + num483]), [0f32, -10f32]);
            let position28 = [position28[0] - scr[0], position28[1] - scr[1]];
            for num486 in 0..3 {
                let k = match num486 {
                    1 => 4,
                    0 => 1,
                    _ => 6,
                };
                let rect = crate::proj_draw_cases_a::frame(hand_size, 8, 1, 1 + k, 0);
                let origin37 = [rect[2] as f32 / 2f32, rect[3] as f32 + (num151 - 22) as f32];
                let mut num487 = match num486 {
                    1 => 0f32,
                    0 => PI / 9f32,
                    _ => -PI / 9f32,
                };
                let mut num488 = if num486 == 1 { (num484 * (PI * 2f32)).sin() } else { (num484 * (PI * 2f32)).cos() };
                num488 *= 0.025f32;
                num487 += num488;
                put(out, hand, crate::proj_draw_cases_a::rf(rect), position28, alpha13, num487, origin37, [p.scale, p.scale], dir);
            }
        }
        let pos = [p.position[0] - scr[0] + num153 + num152 as f32, p.position[1] - scr[1] + h2 + p.gfx_offset_y + num483];
        put(out, own, [0f32, y25 as f32, num481 as f32, (num482 - 1) as f32], pos, alpha13, p.rotation, origin, sc, dir);
        return Ok(true);
    }
    if t == 111 {
        let [r, g, b, _] = player.shirt_color;
        let x = ((p.position[0] as f64 + p.width as f64 * 0.5) as i32) / 16;
        let y = ((p.position[1] as f64 + p.height as f64 * 0.5) / 16.0) as i32;
        projectile_color = light_times(p, env, x, y, [r, g, b, 255]);
        put(out, own, [0f32, y25 as f32, num481 as f32, num482 as f32], pos, get_alpha(p, projectile_color), p.rotation, origin, sc, dir);
        return Ok(true);
    }
    let mut alpha14 = get_alpha(p, projectile_color);
    if t == 211 && env.entity_shader != 0 {
        alpha14[3] = 127;
    }
    let src1 = [0f32, y25 as f32, num481 as f32, (num482 - 1) as f32];
    if t == 344 {
        let num489 = p.ai[0].min(60f32) / 2f32;
        let num489 = if p.ai[0].is_nan() { p.ai[0] / 2f32 } else { num489 };
        let mut num490 = 0.9f32;
        while num490 > 0f32 {
            let vector125 = mul(mul(mul(p.velocity, 0.33f32), num490), num489);
            let s = p.scale * (0.4f32 + (1f32 - num490) * 0.6f32);
            put(out, own, src1, sub(pos, vector125), cmul(cmul(alpha14, 1f32 - num490), 0.75f32), p.rotation, origin, [s, s], dir);
            num490 -= 0.25f32;
        }
    }
    if t == 920 || t == 921 {
        let mut num491 = 0.25f32;
        while num491 < 1f32 {
            let vector126 = mul(mul(p.velocity, num491), 4f32);
            put(out, own, src1, sub(pos, vector126), cmul(cmul(alpha14, 1f32 - num491), 0.75f32), p.rotation, origin, sc, dir);
            num491 += 0.5f32;
        }
    }
    let mut origin38 = origin;
    if flag && (t == 595 || t == 735) {
        origin38 = [2f32, (num482 - 2) as f32];
        if player.direction == -1 {
            origin38 = [(num481 - 2) as f32, (num482 - 2) as f32];
        }
    }
    if t != 966 || p.ai[2] != 1f32 {
        put(out, value139.0, [x15 as f32, y25 as f32, num481 as f32, (num482 - 1) as f32], pos, alpha14, p.rotation, origin38, sc, dir);
    }
    if t == 966 {
        crate::proj_draw_late::watching_eye(p, ctx, (num481, num482), pos, origin, alpha14, dir, out);
    }
    if t == 335 {
        put(out, own, src1, pos, [100, 100, 100, 0], p.rotation, origin, sc, dir);
    }
    if t == 897 || t == 899 {
        let name = if t == 899 { "Images/Glow_281" } else { "Images/Glow_279" };
        let (g, _) = need!(env, name);
        put(out, g, src1, pos, WHITE, p.rotation, origin, sc, dir);
    }
    if t == 891 {
        let (g, _) = need!(env, "Images/Glow_277");
        let num495 = wrapped_lerp(0.6f32, 1f32, ((env.time_for_visual_effects as i32) % 100) as f32 / 100f32);
        put(out, g, src1, pos, color_f(num495, num495, num495, 150f32), p.rotation, origin, sc, dir);
    }
    if t == 595 && player.active && player.body == 208 {
        let mut num496 = 0f32;
        while num496 <= 1f32 {
            let mut under_shirt_color = player.under_shirt_color;
            under_shirt_color[3] = fbyte(120f32 * (1f32 - num496 * 0.5f32));
            let s = p.scale * crate::proj_draw_cases_a::lerp(0.8f32, 1.3f32, num496);
            put(out, own, src1, pos, under_shirt_color, p.rotation, origin, [s, s], dir);
            num496 += 0.2f32;
        }
    }
    if t == 387 {
        let (g, _) = need!(env, "Images/Eye_Laser_Small");
        put(out, g, [0f32, y25 as f32, num481 as f32, num482 as f32], pos, [255, 255, 255, 0], p.rotation, origin, sc, dir);
    }
    if t != 525 && t != 960 {
        return Ok(true);
    }
    // `TryInteractingWithMoneyTrough(proj)`: the local player's interaction (the client's input UI); its result is an input.
    let num497 = env.money_trough;
    if num497 == 0 {
        return Ok(true);
    }
    let pc = projectile_color;
    let num498 = (pc[0] as i32 + pc[1] as i32 + pc[2] as i32) / 3;
    if num498 > 10 {
        let name = if t == 960 { "Images/Extra_244" } else { "Images/Extra_94" };
        let (g, _) = need!(env, name);
        // `Colors.GetSelectionGlowColor(num497 == 2, num498)` (ID/Colors.cs 127-130).
        let selection = if num497 == 2 { ci(num498, num498, num498 / 3, num498) } else { ci(num498 / 2, num498 / 2, num498 / 2, num498) };
        put(out, g, src1, pos, selection, p.rotation, origin, [1f32, 1f32], dir);
    }
    Ok(true)
}

/// `Main.DrawProj_Spear` (Main.cs 35974-36052), called by the `aiStyle` 19 case (35286).
fn spear(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> Result<bool, u32> {
    let the_owner = &p.owner;
    let env = ctx.env;
    let (tw, th) = ctx.tex_size;
    let scr = p.screen;
    let mut dir: Fx = (false, false);
    let mut num = (p.velocity[1] as f64).atan2(p.velocity[0] as f64) as f32 + 2.355f32;
    let value = [0f32, 0f32, tw as f32, th as f32];
    let mut vector = [0f32, 0f32];
    if the_owner.direction > 0 {
        dir = (true, false);
        vector[0] = tw as f32;
        num -= PI / 2f32;
    }
    if the_owner.grav_dir == -1f32 {
        if p.direction == 1 {
            dir = (true, true);
            vector = [tw as f32, th as f32];
            num -= PI / 2f32;
        } else if p.direction == -1 {
            dir = (false, true);
            vector = [0f32, th as f32];
            num += PI / 2f32;
        }
    }
    let vector2 = add(center(p), [0f32, p.gfx_offset_y]);
    if !the_owner.display_doll {
        if let Some(extension_box) = spear_extension_hitbox(p) {
            let (value3, (w3, h3)) = need!(env, "Images/Extra_98");
            let value2 = rotated_relative_point(the_owner, the_owner.mounted_center);
            let num3 = length([extension_box[2] as f32, extension_box[3] as f32]) / length([p.width as f32, p.height as f32]);
            let num4 = remap(
                the_owner.item_animation as f32,
                the_owner.item_animation_max as f32,
                the_owner.item_animation_max as f32 / 3f32,
                0f32,
                1f32,
            );
            let mut num5 = remap(num4, 0f32, 0.3f32, 0f32, 1f32) * remap(num4, 0.3f32, 1f32, 1f32, 0f32);
            num5 = 1f32 - (1f32 - num5) * (1f32 - num5);
            // `extensionBox.Center`: `X + Width / 2`, `Y + Height / 2` (ints, wrapping).
            let cx = extension_box[0].wrapping_add(extension_box[2] / 2);
            let cy = extension_box[1].wrapping_add(extension_box[3] / 2);
            let vector3 = add([cx as f32, cy as f32], [0f32, p.gfx_offset_y]);
            let origin = [w3 as f32 / 2f32, h3 as f32 / 2f32];
            let mut color = cmul([255, 255, 255, 0], 0.5f32);
            match p.proj_type {
                105 => color = [255, 220, 80, 0],
                46 => color = [180, 80, 255, 0],
                342 => color = [80, 140, 255, 0],
                153 => color = [255, 50, 30, 15],
                _ => {}
            }
            let mut num6 = num - PI / 4f32 * p.sprite_direction as f32;
            if the_owner.grav_dir < 0f32 {
                num6 -= PI / 2f32 * p.sprite_direction as f32;
            }
            let full3 = [0f32, 0f32, w3 as f32, h3 as f32];
            let c5 = cmul(color, num5);
            // `new Vector2(x, y) * proj.scale * num3`.
            let sv = |x: f32, y: f32| [x * p.scale * num3, y * p.scale * num3];
            put(out, value3, full3, sub(vlerp(vector3, vector2, 0.5f32), scr), c5, num6, origin, sv(num5 * num3, num3), dir);
            put(out, value3, full3, sub(vlerp(vector3, vector2, 1f32), scr), c5, num6, origin, sv(num5 * num3, num3 * 1.5f32), dir);
            let s3 = sv(num5 * num3 * 1f32 * num5, num3 * 2f32 * num5);
            put(out, value3, full3, add(sub(vlerp(value2, vector2, num4 * 1.5f32 - 0.5f32), scr), [0f32, 2f32]), c5, num6, origin, s3, dir);
            let mut num7 = 0.4f32;
            while num7 <= 1f32 {
                let vector4 = vlerp(value2, vector3, num7 + 0.2f32);
                let c = cmul(cmul(cmul(color, num5), 0.75f32), num7);
                put(out, value3, full3, add(sub(vector4, scr), [0f32, 2f32]), c, num6, origin, s3, dir);
                num7 += 0.1f32;
            }
        }
    }
    put(out, ctx.tex, value, sub(vector2, scr), get_alpha(p, ctx.projectile_color), num, vector, [p.scale, p.scale], dir);
    // `spriteBatch.Draw(MagicPixel, rect, Color.White * num2)` with `num2 = 0f`: a fully transparent rectangle, left out.
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_conversions() {
        assert_eq!(net_i32(f32::NAN), i32::MIN);
        assert_eq!(net_i32(3e9), i32::MIN);
        assert_eq!(net_i32(-2.7), -2);
        assert_eq!(fbyte(300.5), 44);
    }

    /// A fresh owner (at the origin, no rotation, no mount): `RotatedRelativePoint(MountedCenter)` is the mounted centre.
    #[test]
    fn rotated_relative_point_of_a_fresh_owner() {
        let o = ProjOwner::default();
        assert_eq!(rotated_relative_point(&o, o.mounted_center), [10f32, 21f32]);
    }
}

/// `Item.GetPhaseColor(1101)` (`draw_colour` false) and `GetPhaseColor(1102, drawColor: true)` (Item.cs 49063-49120, 49122-49165):
/// `Utils.MultiLerp(miscCounterNormalized, _phaseColors)` over the nine `GetPhaseColorDirect` colours of 1059, 1060, 1061,
/// 1062, 1063, 1064, 1071, 1075 and 1059 (alpha 255 each: `Color(float r, float g, float b)`), with `drawColor` the alpha
/// `(byte)(255 * 0.5)` = 127. `n` is the local player's `miscCounter / 300`.
pub(crate) fn phase_colour(draw_colour: bool, n: f32) -> Rgba {
    fn direct(t: i32) -> Rgba {
        let (mut a, mut b, mut c) = (1f32, 1f32, 1f32);
        match t {
            1059 => { a *= 0.1; b *= 0.5; c *= 1.2; }
            1060 => { a *= 1f32; b *= 0.2; c *= 0.1; }
            1061 => { a *= 0.1; b *= 1f32; c *= 0.2; }
            1062 => { a *= 0.8; b *= 0.1; c *= 1f32; }
            1063 => { a *= 0.8; b *= 0.9; c *= 1f32; }
            1064 => { a *= 0.8; b *= 0.8; c *= 0f32; }
            1071 => { a *= 0.9; b *= 0.5; c *= 0f32; }
            1075 => { a *= 1.05; b *= 0.1; c *= 0.4; }
            _ => {}
        }
        let f = |v: f32| (v.clamp(0f32, 1f32) * 255f32) as u8;
        [f(a), f(b), f(c), 255]
    }
    let colours = [1059, 1060, 1061, 1062, 1063, 1064, 1071, 1075, 1059].map(direct);
    // Utils.MultiLerp (Utils.cs 292-303) over nine colours.
    let k = colours.len();
    let step = 1f32 / (k as f32 - 1f32);
    let mut num2 = step;
    let mut i = 0usize;
    while n / num2 > 1f32 && i < k - 2 {
        num2 += step;
        i += 1;
    }
    let amount = (n - step * i as f32) / step;
    let mut c = clerp(colours[i], colours[i + 1], amount);
    if draw_colour {
        c[3] = (255f32 * 0.5f32) as u8;
    }
    c
}
