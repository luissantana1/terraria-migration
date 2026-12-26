//! The projectile draws that came last (plan 80, V-3): they read other NPCs and projectiles, the world's tiles or the wire tool, or are drawn by
//! `Utils.DrawLaser`. Main.cs lines at each case. [`draw`] stands before the dispatch of plan 69, whose tables still name these types as unported.

use std::f32::consts::PI;

use trs_render::Sprite;

use crate::npc_draw::{clerp, cmul, hsl_to_rgb, Rgba};
use crate::proj_draw::{get_alpha, opacity, ProjDraw, ProjEnv};
use crate::proj_draw_cases_a::{add, center, color_f, div, floor_v, length, lerp, light, mul, normalize, put, remap, rf, rotated_by, sheet, smooth_step, sub, to_rotation, CaseResult, Ctx};
use crate::proj_draw_tables::proj_frames;
use crate::proj_trail_readers::dev_name;

type V = [f32; 2];
const WHITE: Rgba = [255; 4];

/// What only these draws read; the default knows nothing of the rest of the world.
#[derive(Clone, Copy, Default)]
pub struct LateEnv<'a> {
    /// `Main.npc[i]` when active: its middle and `gfxOffY`.
    pub npc: Option<&'a dyn Fn(i32) -> Option<(V, f32)>>,
    /// `ProjectileKey.TryGetActive(type)`: the middle of the projectile with this key.
    pub projectile: Option<&'a dyn Fn(i32, u32) -> Option<V>>,
    /// `WorldGen.SolidTile3`.
    pub solid: Option<&'a dyn Fn(i32, i32) -> bool>,
    pub world_size: [i32; 2],
    /// `WiresUI.Settings.ToolMode`; `None`: the projectile's owner is another player.
    pub tool_mode: Option<i32>,
}

/// The types whose draw is here or was completed with these.
pub const LATE: [i32; 19] = [350, 351, 456, 460, 466, 535, 537, 580, 632, 642, 644, 651, 656, 657, 908, 966, 1093, 1112, 1118];

pub fn covers(t: i32) -> bool {
    LATE.binary_search(&t).is_ok()
}

pub fn textures_of(t: i32) -> &'static [&'static str] {
    match t {
        456 => &["Images/Extra_23", "Images/Extra_24"],
        460 => &["Images/Glow_102"],
        466 | 580 => &["Images/Extra_33"],
        651 => &["Images/UI/Wires_11"],
        1093 | 1112 | 1118 => &["Images/Extra_48", "Images/UI/UI_quickicon1", "Images/Armor_Head_12"],
        _ => &[],
    }
}

/// 350 and 351 (`GetAlpha`, Projectile.cs 80800): towards white, less inside a solid tile.
pub fn frost_light(p: &ProjDraw, env: &ProjEnv, c: Rgba) -> Rgba {
    let m = center(p);
    let (x, y) = ((m[0] / 16.0) as i32, (m[1] / 16.0) as i32);
    let [w, h] = env.late.world_size;
    let open = x >= 0 && y >= 0 && x < w && y < h && !env.late.solid.is_some_and(|s| s(x, y));
    clerp(c, WHITE, if open { 0.15 } else { 0.05 })
}

/// A stage of a laser: how far it reaches, its cell, its origin.
type Stage = (f32, [i32; 4], V);

#[derive(Clone, Copy)]
enum Laser {
    Rainbow,
    /// With `DelegateMethods.i_1`.
    Turret(i32),
    Lightning,
}

impl Laser {
    fn stage(&mut self, stage: i32) -> Stage {
        let half = |r: [i32; 4]| [r[2] as f32 / 2.0, r[3] as f32 / 2.0];
        match (self, stage) {
            (Laser::Rainbow, 0) => (33.0, [0, 0, 26, 22], half([0, 0, 26, 22])),
            (Laser::Rainbow, 1) => (28.0, [0, 25, 26, 28], [13.0, 0.0]),
            (Laser::Rainbow, _) => (22.0, [0, 56, 26, 22], [13.0, 1.0]),
            (Laser::Turret(_), 0) => (32.0, [0, 0, 22, 20], half([0, 0, 22, 20])),
            (Laser::Turret(i), 1) => {
                *i += 1;
                (19.0, [0, 22 * (*i % 5 + 1), 22, 20], [11.0, 0.0])
            }
            (Laser::Turret(_), _) => (30.0, [0, 154, 22, 30], [11.0, 1.0]),
            (Laser::Lightning, 0) => (0.0, [0, 0, 21, 8], half([0, 0, 21, 8])),
            (Laser::Lightning, 1) => (6.0, [0, 8, 21, 6], [10.0, 0.0]),
            (Laser::Lightning, _) => (8.0, [0, 14, 21, 8], [10.0, 2.0]),
        }
    }
}

/// `Utils.DrawLaser` (Utils.cs 2797).
fn draw_laser(tex: trs_render::TextureId, start: V, end: V, mut scale: V, mut kind: Laser, color: Rgba, out: &mut Vec<Sprite>) {
    let whole = sub(end, start);
    let mut left = length(whole);
    if left == 0.0 || !left.is_finite() {
        return;
    }
    let d = div(whole, left);
    let rot = to_rotation(d) - PI / 2.0;
    let mut at = start;
    let (covered, cell, origin) = kind.stage(0);
    put(out, tex, rf(cell), at, color, rot, [cell[2] as f32 / 2.0, cell[3] as f32 / 2.0], scale, (false, false));
    left -= covered * scale[1];
    at = add(at, mul(d, (cell[3] as f32 - origin[1]) * scale[1]));
    if left > 0.0 {
        let mut gone = 0f32;
        while gone + 1.0 < left {
            let (mut covered, mut cell, origin) = kind.stage(1);
            scale[1] = scale[1].max(0.05);
            if left - gone < cell[3] as f32 {
                covered *= (left - gone) / cell[3] as f32;
                cell[3] = (left - gone) as i32;
            }
            put(out, tex, rf(cell), at, color, rot, origin, scale, (false, false));
            gone += covered * scale[1];
            at = add(at, mul(d, covered * scale[1]));
        }
    }
    let (_, cell, origin) = kind.stage(2);
    put(out, tex, rf(cell), at, color, rot, origin, scale, (false, false));
}

/// `Projectile.GetLastPrismHue` (Projectile.cs 22068): hue, luminance, alpha.
fn last_prism(p: &ProjDraw, time: f64) -> (f32, f32, f32) {
    let i = p.ai[0];
    let usual = (i as i32 as f32 / 6.0, 0.5, 0.0);
    if !p.owner.active {
        return usual;
    }
    let wave = |t: f64| (time / t * 6.2831854820251465).cos() as f32;
    let swing = |a: f32, b: f32, t: f64| lerp(a, b, ((wave(t) + 1.0) / 2.0).clamp(0.0, 1.0));
    // `Utils.Turn01ToCyclic010` and `PingPongFrom01To010`, twice smoothed.
    let cyclic = |a: f32, b: f32| lerp(a, b, (1.0 - f64::from(i / 6.0 * PI * 2.0).cos() as f32) * 0.5);
    let blend = |a: Rgba, b: Rgba| {
        let v = (i / 6.0) % 1.0;
        let v = if v < 0.0 { v + 1.0 } else { v };
        let v = if v >= 0.5 { 2.0 - v * 2.0 } else { v * 2.0 };
        crate::proj_draw_cases_b::rgb_to_hsl(clerp(a, b, smooth_step(0.0, 1.0, smooth_step(0.0, 1.0, v))))[0]
    };
    let c = |r: f32, g: f32, b: f32| color_f(r, g, b, 1.0);
    let hue = |h: f32| (h, 0.5, 0.0);
    match dev_name(p.owner.name_id).unwrap_or("") {
        "Cenx" => hue(blend(c(0.3, 1.0, 0.2), [255, 105, 180, 255])),
        "Crowno" => (cyclic(127.0 / 180.0, 47.0 / 60.0), swing(0.25, 0.4, 105.0), 0.5),
        "Tsuki" | "Yoraiz0r" => hue(0.92),
        "Lazure" => hue(cyclic(8.0 / 15.0, 83.0 / 90.0)),
        "Jaxrud" => hue(cyclic(13.0 / 72.0, 0.43611112)),
        "Ghostar" => (0.66, swing(0.4, 0.7, 120.0), 0.3),
        "Devalaous" => hue(0.66 + wave(180.0) * 0.1),
        "Leinfors" => hue(0.73 + wave(3.0) * 0.03),
        "Aeroblop" => hue(0.25 + wave(180.0) * 0.1),
        "Doylee" => hue(0.84 + wave(90.0) * 0.16),
        "Darkhalis" | "Arkhalis" => hue(0.75 + wave(180.0) * 0.07),
        "Nike Leon" => hue(0.07 + wave(180.0) * 0.04),
        "Suweeka" => hue(0.5 + wave(180.0) * 0.18),
        "W1K" => hue(0.75 + wave(120.0) * 0.05),
        "Grox The Great" => hue(0.41 + wave(120.0) * 0.1),
        "Acamaeda" => hue(0.18 + wave(90.0) * 0.1),
        "Alchemystics" => hue(0.73 + wave(180.0) * 0.18),
        "Antithesis" => (0.7 + wave(180.0) * 0.05, 0.25, 0.4),
        "Artyrian" => hue(blend(c(1.0, 0.31, 0.0), c(0.7, 0.0, 1.0))),
        "Aurora3500" => (0.35, swing(0.0, 0.5, 105.0), 0.25),
        "Bame" => hue(blend([255, 255, 0, 255], c(0.2, 0.0, 0.7))),
        "CheesyPaninie" => hue(0.98 + wave(90.0) * 0.105),
        "Criddle" => (0.89 + wave(300.0) * 0.17, 0.75 + wave(150.0) * -0.25, 0.0),
        "Darthkitten" => (1.0, swing(0.4, 0.9, 120.0), 0.3),
        "darthmorf" => (0.0, swing(0.0, 0.2, 105.0), 0.4),
        "Discipile" => (0.55, swing(0.0, 0.4, 105.0), 0.35),
        "GreyL1me" => (0.13, swing(0.4, 0.6, 105.0), 0.3),
        "Jenosis" => hue(0.66 + wave(180.0) * 0.08),
        "jopojelly" | "Jopojelly" if i as i32 % 2 != 0 => hue(lerp(0.072, 0.086, i / 3.0)),
        "jopojelly" | "Jopojelly" => hue(lerp(0.47, 0.55, i / 3.0)),
        "Kazzymodus" => (0.33, swing(0.6, 0.8, 90.0), 0.3),
        "Khaios" => (0.35, swing(0.0, 0.1, 105.0), 0.25),
        "Loki" => (0.0, swing(0.0, 0.3, 5.0), 0.4),
        "Luna" => hue(swing(0.49, 0.8, 105.0)),
        "ManaUser" => hue(0.49 + wave(140.0) * 0.08),
        "Mid" => (0.86 + wave(270.0) * 0.13, 0.25, 0.4),
        "Nimbus" => (0.75, swing(0.0, 0.3, 20.0), 0.2),
        "ppowersteef" => (0.6, swing(0.1, 0.5, 105.0), 0.25),
        "RBrandon" => (1.0, swing(0.0, 0.5, 105.0), 0.4),
        "Redigit" => hue(0.7),
        "Serenity" => (0.85, swing(0.9, 0.65, 120.0), 0.3),
        "Shadouette" => hue(blend(c(1.0, 0.0, 0.68), c(1.0, 0.89, 0.0))),
        "Sigma" => hue(0.06 + wave(180.0) * 0.06),
        "teiull" => hue(0.5 + wave(45.0) * 0.3),
        "Unit One" | "Waze3174" => hue(0.38 + wave(90.0) * 0.24),
        "Vulpes Inculta" => hue(0.7 + wave(180.0) * 0.05),
        "Xman101" => (0.33, swing(0.9, 0.55, 120.0), 0.2),
        "Zoomo" => hue(0.77),
        "Random" => hue(p.rand.map_or(0.0, |r| r.borrow_mut().next_float())),
        _ => usual,
    }
}

/// 651, the Grand Design's line (32223-32511): a tile at each end, the straight parts, and the corner.
fn grand_design(p: &ProjDraw, ctx: &Ctx, mode: i32, out: &mut Vec<Sprite>) -> Option<bool> {
    let on = |bit: i32| mode & bit != 0;
    // `MultiToolMode`: red 1, green 2, blue 4, yellow 8, actuator 16, cutter 32.
    let (mut wire, mut n) = ([127, 127, 127, 0], 0f32);
    for (bit, c) in [(1, [255, 0, 0, 255]), (4, [0, 0, 255, 255]), (2, [0, 255, 0, 255]), (8, [255, 255, 0, 255])] {
        if on(bit) {
            n += 1.0;
            wire = clerp(wire, c, 1.0 / n);
        }
    }
    wire[3] = 0;
    let edge = if on(32) { [50, 50, 50, 255] } else { [255, 255, 255, 0] };
    let actuator = if on(16) { Some(sheet(ctx.env, "Images/UI/Wires_11")?) } else { None };
    let mut tile = |x: i32, y: i32, cell: i32| {
        let at = sub([x as f32 * 16.0, y as f32 * 16.0], p.screen);
        if let Some((tex, (w, h))) = actuator {
            put(out, tex, [0.0, 0.0, w as f32, h as f32], at, edge, 0.0, [0.0; 2], [1.0; 2], (false, false));
        }
        for (row, c) in [(0.0, wire), (18.0, edge)] {
            put(out, ctx.tex, [cell as f32, row, 16.0, 16.0], at, c, 0.0, [0.0; 2], [1.0; 2], (false, false));
        }
    };
    let (from, m) = ([p.ai[0] as i32, p.ai[1] as i32], center(p));
    let to = [(m[0] / 16.0) as i32, (m[1] / 16.0) as i32];
    let (dx, dy) = ((to[0] - from[0]).signum(), (to[1] - from[1]).signum());
    let between = |a: i32, b: i32| {
        let s = (b - a).signum();
        (1..(b - a).abs()).map(move |k| a + s * k)
    };
    if from == to {
        tile(to[0], to[1], 0);
        return Some(true);
    }
    if dx == 0 {
        tile(from[0], from[1], if dy > 0 { 72 } else { 18 });
        between(from[1], to[1]).for_each(|y| tile(from[0], y, 90));
        tile(to[0], to[1], if dy > 0 { 18 } else { 72 });
        return Some(true);
    }
    if dy == 0 {
        tile(from[0], from[1], if dx > 0 { 36 } else { 144 });
        between(from[0], to[0]).for_each(|x| tile(x, from[1], 180));
        tile(to[0], to[1], if dx > 0 { 144 } else { 36 });
        return Some(true);
    }
    let in_world = |x: i32, y: i32| x >= 1 && y >= 1 && x < ctx.env.late.world_size[0] - 1 && y < ctx.env.late.world_size[1] - 1;
    // Up or down first when the player faces right.
    if p.owner.direction == 1 {
        tile(from[0], from[1], if dy > 0 { 72 } else { 18 });
        between(from[1], to[1]).filter(|y| in_world(from[0], *y)).for_each(|y| tile(from[0], y, 90));
        tile(from[0], to[1], if dx > 0 { 36 } else { 144 } + if dy > 0 { 18 } else { 72 });
        between(from[0], to[0]).filter(|x| in_world(*x, to[1])).for_each(|x| tile(x, to[1], 180));
        tile(to[0], to[1], if dx > 0 { 144 } else { 36 });
    } else {
        tile(from[0], from[1], if dx > 0 { 36 } else { 144 });
        between(from[0], to[0]).filter(|x| in_world(*x, from[1])).for_each(|x| tile(x, from[1], 180));
        tile(to[0], from[1], if dx > 0 { 144 } else { 36 } + if dy > 0 { 72 } else { 18 });
        between(from[1], to[1]).filter(|y| in_world(to[0], *y)).for_each(|y| tile(to[0], y, 90));
        tile(to[0], to[1], if dy > 0 { 18 } else { 72 });
    }
    Some(true)
}

/// `Collision.ExpandVertically`.
fn expand(env: &ProjEnv, x: i32, y: i32, up: i32, down: i32) -> (i32, i32) {
    let [w, h] = env.late.world_size;
    let solid = |y: i32| env.late.solid.is_some_and(|s| s(x, y));
    let (mut top, mut bottom) = (y, y);
    if x < 10 || y < 10 || x >= w - 10 || y >= h - 10 {
        return (top, bottom);
    }
    for _ in 0..up {
        if top < 10 || solid(top) {
            break;
        }
        top -= 1;
    }
    for _ in 0..down {
        if bottom >= h - 10 || solid(bottom) {
            break;
        }
        bottom += 1;
    }
    (top, bottom)
}

pub fn draw(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> CaseResult {
    let mut local = Vec::new();
    match draw_inner(p, ctx, &mut local) {
        Some(true) => {
            out.extend(local);
            CaseResult::Drawn
        }
        Some(false) => CaseResult::NotHere,
        None => CaseResult::Waiting,
    }
}

/// `Some(true)` drawn, `Some(false)` not a case here, `None` a sheet is missing.
fn draw_inner(p: &ProjDraw, ctx: &Ctx, out: &mut Vec<Sprite>) -> Option<bool> {
    let env = ctx.env;
    let (tex, (tw, th)) = (ctx.tex, ctx.tex_size);
    let m = center(p);
    let sc = [p.scale; 2];
    let none = (false, false);
    let dir = (ctx.flip, false);
    match p.proj_type {
        651 => {
            if let Some(mode) = env.late.tool_mode {
                return grand_design(p, ctx, mode, out);
            }
        }
        // 32928-32956.
        632 if p.velocity != [0.0; 2] => {
            let (hue, luminance, alpha) = last_prism(p, env.time_for_visual_effects);
            let mut c = hsl_to_rgb(hue, 1.0, luminance);
            c[3] = (255.0 * alpha) as u8;
            let start = add(floor_v(m), mul(p.velocity, p.scale * 10.5));
            let far = p.local_ai[1] - p.scale * 14.5 * p.scale;
            let (mut scale, mut op) = (sc, opacity(p));
            if p.owner.slow_magic_use {
                scale[0] *= 0.7;
                op *= 0.25;
            }
            let end = sub(add(start, mul(p.velocity, far)), p.screen);
            let start = sub(start, p.screen);
            draw_laser(tex, start, end, scale, Laser::Rainbow, cmul(cmul(c, 0.75), op), out);
            draw_laser(tex, start, end, mul(scale, 0.5), Laser::Rainbow, cmul(cmul([255, 255, 255, 127], 0.75), op), out);
        }
        // 32957-32976.
        642 if p.velocity != [0.0; 2] => {
            let start = floor_v(m);
            let far = p.local_ai[1] - p.scale * 10.5;
            let end = sub(add(start, mul(p.velocity, far)), p.screen);
            let start = sub(start, p.screen);
            let first = 54000 - env.world_time as i32 / 2;
            let before = out.len();
            draw_laser(tex, start, end, sc, Laser::Turret(first), [255, 255, 255, 127], out);
            // `i_1` goes on counting: one a middle piece.
            let next = first + (out.len() - before) as i32 - 2;
            draw_laser(tex, start, end, mul(sc, 0.5), Laser::Turret(next), cmul(cmul([255, 255, 255, 127], 0.75), opacity(p)), out);
        }
        // 33040-33075.
        537 if p.velocity != [0.0; 2] => {
            let t = p.local_ai[0];
            let s = remap(remap(t, 20.0, 30.0, 0.0, 1.0) * remap(t, 60.0, 90.0, 1.0, 0.0), 0.0, 1.0, 0.25, 1.5);
            let c = cmul([255, 255, 255, 0], 0.9);
            let gfx = [0.0, env.late.npc.and_then(|n| n(p.ai[1] as i32)).map_or(0.0, |n| n.1)];
            let place = |v: V| add(sub(v, p.screen), gfx);
            put(out, tex, [0.0, 0.0, tw as f32, 22.0], place(floor_v(m)), c, p.rotation, [tw as f32 / 2.0, 11.0], [s; 2], none);
            let far = p.local_ai[1] - 33.0 * p.scale;
            let mut at = add(floor_v(m), mul(p.velocity, s * 10.5));
            let mut h = 28;
            let mut gone = 0f32;
            while far > 0.0 && gone + 1.0 < far {
                if far - gone < h as f32 {
                    h = (far - gone) as i32;
                }
                put(out, tex, [0.0, 25.0, tw as f32, h as f32], place(at), c, p.rotation, [(tw / 2) as f32, 0.0], [s; 2], none);
                gone += h as f32 * s;
                at = add(at, mul(p.velocity, h as f32 * s));
            }
            put(out, tex, [0.0, 56.0, tw as f32, 22.0], place(at), c, p.rotation, [tw as f32 / 2.0, 0.0], [s; 2], none);
        }
        // 33076-33120: the Moon Lord's tongue.
        456 => {
            let (body, body_size) = sheet(env, "Images/Extra_23")?;
            let (end, end_size) = sheet(env, "Images/Extra_24")?;
            let head = env.late.npc.and_then(|n| n(p.ai[0].abs() as i32 - 1)).map_or([0.0; 2], |n| n.0);
            let whole = add(sub(head, m), [0.0, 216.0]);
            let d = normalize(whole);
            let h = th / 4;
            put(out, tex, [0.0, (p.frame * h) as f32, tw as f32, h as f32], sub(m, p.screen), get_alpha(p, clerp(ctx.projectile_color, WHITE, 0.3)), p.rotation, [tw as f32 / 2.0, h as f32 / 2.0], sc, none);
            let left = length(whole) - (h / 2 + end_size.1) as f32 * p.scale;
            let mut at = add(m, div(mul(mul(d, p.scale), h as f32), 2.0));
            let lit = |v: V| clerp(light(p, env, (v[0] / 16.0) as i32, (v[1] / 16.0) as i32), WHITE, 0.3);
            let (mut gone, mut bh) = (0f32, body_size.1);
            while left > 0.0 && gone + 1.0 < left {
                if left - gone < bh as f32 {
                    bh = (left - gone) as i32;
                }
                let (w, h) = (body_size.0 as f32, bh as f32);
                put(out, body, [0.0, 0.0, w, h], sub(at, p.screen), get_alpha(p, lit(at)), p.rotation, [w / 2.0, h], sc, none);
                gone += h * p.scale;
                at = add(at, mul(mul(d, h), p.scale));
            }
            let h = end_size.1 + if left < 0.0 { left as i32 } else { 0 };
            put(out, end, [0.0, 0.0, end_size.0 as f32, h as f32], sub(at, p.screen), lit(at), p.rotation, [end_size.0 as f32 / 2.0, h as f32], sc, none);
        }
        // 33138-33195: the Ancient Battle Armor's storm.
        656 | 657 => {
            let life = if p.proj_type == 657 { 300.0 } else { 900.0 };
            let t = p.ai[0];
            let fade = if t > life - 60.0 { lerp(1.0, 0.0, (t - (life - 60.0)) / 60.0) } else { (t / 30.0).clamp(0.0, 1.0) };
            let (x, y) = ((m[0] / 16.0) as i32, (m[1] / 16.0) as i32);
            let (top, bottom) = expand(env, x, y, 15, 15);
            let (top, bottom) = ((top + 1) as f32 * 16.0 + 8.0, (bottom - 1) as f32 * 16.0 + 8.0);
            let full = [0.0, 0.0, tw as f32, th as f32];
            let (mut gone, mut at) = (0f32, bottom as i32 as f32);
            while at > top as i32 as f32 {
                gone += 5.1;
                let k = gone / (bottom - top);
                let turn = gone * (PI * 2.0) / -20.0;
                let sand = [212, 192, 100, 255];
                let mut c = clerp([0; 4], sand, if k > 0.5 { 2.0 - k * 2.0 } else { k * 2.0 });
                c[3] = (c[3] as f32 * 0.5) as u8;
                put(out, tex, full, sub([x as f32 * 16.0 + 8.0, at], p.screen), cmul(c, fade), -PI / 50.0 * t + turn, [tw as f32 / 2.0, th as f32 / 2.0], [1.0 + k - 0.15; 2], none);
                at -= 5.1;
            }
        }
        // 34737-34778 (466), 34779-34816 (580): lightning along the trail.
        466 | 580 => {
            let (sheet, _) = sheet(env, "Images/Extra_33")?;
            let half = [p.width as f32 / 2.0, p.height as f32 / 2.0 + p.gfx_offset_y];
            let thin = if p.local_ai[1] == -1.0 || p.local_ai[1] == 1.0 { -0.2 } else { 0.0 };
            let passes: &[(f32, Rgba)] = if p.proj_type == 466 {
                &[(0.6, [115, 204, 219, 0]), (0.4, [113, 251, 255, 0]), (0.2, [255, 255, 255, 0])]
            } else {
                &[(0.5 + thin, [115, 244, 219, 0]), (0.3 + thin, [255, 255, 255, 0])]
            };
            let place = |v: V| sub(add(v, half), p.screen);
            for (s, c) in passes {
                let c = cmul(*c, 0.5);
                for k in (1..p.trail.len()).rev().filter(|k| p.trail[*k].pos != [0.0; 2]) {
                    draw_laser(sheet, place(p.trail[k].pos), place(p.trail[k - 1].pos), [p.scale * s; 2], Laser::Lightning, c, out);
                }
                if let Some(first) = p.trail.first().filter(|t| t.pos != [0.0; 2]) {
                    draw_laser(sheet, place(first.pos), place(p.position), [p.scale * s; 2], Laser::Lightning, c, out);
                }
            }
        }
        // 34903-34996: the pets one can stroke.
        t @ (1093 | 1112 | 1118) => {
            let h = th / proj_frames(t);
            let up = if t == 1118 { 9.0 } else { 5.0 };
            let y = (h * p.frame) as f32;
            let at = add(sub(m, p.screen), [0.0, p.gfx_offset_y - up]);
            let origin = [tw as f32 / 2.0, h as f32 / 2.0 + ctx.num151 as f32];
            put(out, tex, [0.0, y, tw as f32, h as f32], at, get_alpha(p, ctx.projectile_color), p.rotation, origin, sc, dir);
            let dir = if p.preview_display_doll || p.owner.display_doll { (true, false) } else { dir };
            if p.local_ai[0] < 60.0 && p.local_ai[0] > 1.0 {
                if p.owner.petting == Some(p.who_am_i) {
                    if !crate::proj_draw_cases_b::bubble(p, env, p.direction, 0, 60, p.local_ai[0] as i32, out) {
                        return None;
                    }
                } else {
                    let (icon, (w, h)) = sheet(env, "Images/UI/UI_quickicon1")?;
                    let at = add(m, [1.0, -20.0]);
                    let c = light(p, env, (at[0] / 16.0) as i32, (at[1] / 16.0) as i32);
                    let k = f64::from(PI * 2.0 * (p.global_time % 1.0)).sin() as f32 * 0.5 + 0.5;
                    put(out, icon, [0.0, 0.0, w as f32, h as f32], sub(at, p.screen), clerp(c, [c[0], c[1], c[2], c[3] / 2], k), 0.0, [(w / 2) as f32, (h - 4) as f32], [1.0; 2], none);
                }
            }
            if p.alpha > 0 {
                let op = opacity(p);
                let k = remap(op, 0.0, 0.7, 0.0, 1.0);
                let c = cmul(clerp([255, 255, 255, 127], [100, 210, 255, 127], k), k * remap(op, 0.7, 1.0, 1.0, 0.0));
                put(out, tex, [0.0, y + (13 * h) as f32, tw as f32, h as f32], at, c, p.rotation, origin, sc, dir);
            }
            // Its own pair of the owner's sunglasses.
            if p.owner.head == 12 {
                let (hat, (hw, hh)) = sheet(env, "Images/Armor_Head_12")?;
                let step = match p.frame {
                    7 | 11 | 12 => -1,
                    3 | 4 => 1,
                    _ => 0,
                };
                let x = if p.sprite_direction == 1 { -2 } else { 4 } + step * 2;
                let y = if p.frame == 2 { -6.0 } else { -4.0 };
                for x in [x, x - 6] {
                    put(out, hat, [0.0, 0.0, hw as f32, (hh / 21) as f32], add(at, [(x * p.sprite_direction) as f32, y]), get_alpha(p, ctx.projectile_color), p.rotation, origin, sc, dir);
                }
            }
        }
        632 | 642 | 537 => {}
        _ => return Some(false),
    }
    Some(true)
}

/// 644's beam to its 643 (34301-34319), between its two glows and its own sprite.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rainbow_crystal(p: &ProjDraw, env: &ProjEnv, tex: (trs_render::TextureId, (i32, i32)), cell: [i32; 4], at: V, origin: V, color: Rgba, dir: (bool, bool), out: &mut Vec<Sprite>) {
    let c = hsl_to_rgb(p.ai[0], 1.0, 0.5);
    let glow = [c[0], c[1], c[2], 0];
    let op = opacity(p);
    for rot in [p.rotation, 0.0] {
        put(out, tex.0, rf(cell), at, cmul(glow, op), rot, origin, [p.scale * 2.0; 2], dir);
    }
    let Some(from) = env.late.projectile.and_then(|f| f(643, p.ai[1].to_bits())).filter(|_| op > 0.3) else { return };
    let v = sub(from, center(p));
    let long = [1.0, length(v) / tex.1 .1 as f32];
    let k = if p.local_ai[1] < 30.0 { 0.0 } else { ((30.0 - p.local_ai[1]).abs() / 20.0).clamp(0.0, 1.0) };
    if k > 0.0 {
        let (at, rot) = (add(at, div(v, 2.0)), to_rotation(v) + PI / 2.0);
        put(out, tex.0, rf(cell), at, cmul(glow, k), rot, origin, long, dir);
        put(out, tex.0, rf(cell), at, cmul(color, k), rot, origin, div(long, 2.0), dir);
    }
}

/// 966's cloth eye (35174-35202): it looks at its target.
#[allow(clippy::too_many_arguments)]
pub(crate) fn watching_eye(p: &ProjDraw, ctx: &Ctx, cell: (i32, i32), at: V, origin: V, color: Rgba, dir: (bool, bool), out: &mut Vec<Sprite>) {
    let bob = (f64::from(p.mouse_text_color as i32 as f32 / 255.0 * (PI * 2.0) * 2.0).cos() * 2.0) as f32;
    let up = [0.0, -31.0 + bob];
    let eye = add(center(p), up);
    let target = Some(p.ai[1] as i32).filter(|i| *i >= 0).and_then(|i| ctx.env.late.npc?(i)).map(|n| n.0);
    let target = target.unwrap_or_else(|| {
        let o = &p.owner;
        if o.dead { add(eye, [2.0, 0.0]) } else { [o.position[0] + o.width as f32 / 2.0, o.position[1] + o.height as f32 / 2.0] }
    });
    let look = add([-1.0, -1.0], mul(crate::proj_draw_cases_a::safe_normalize(sub(target, eye)), 3.0));
    let row = |k: i32| [0.0, (cell.1 * k) as f32, cell.0 as f32, (cell.1 - 1) as f32];
    put(out, ctx.tex, row(1), add(at, up), color, p.rotation, origin, [p.scale; 2], dir);
    put(out, ctx.tex, row(2), add(add(at, up), look), color, p.rotation, origin, [p.scale; 2], dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand, `LightningLaserDraw` over 20 pixels at scale 1: the cap at 0, then from 4 on pieces of 6, 6, 6 and 2, then the end at 24.
    #[test]
    fn a_laser_is_cap_pieces_and_end() {
        let mut out = Vec::new();
        draw_laser(trs_render::TextureId(1), [0.0, 0.0], [20.0, 0.0], [1.0; 2], Laser::Lightning, WHITE, &mut out);
        assert_eq!(out.iter().map(|s| (s.dst[0], s.src[3])).collect::<Vec<_>>(), [(0.0, 8.0), (4.0, 6.0), (10.0, 6.0), (16.0, 6.0), (22.0, 2.0), (24.0, 8.0)]);
    }

    #[test]
    fn the_list_is_sorted() {
        assert!(LATE.windows(2).all(|w| w[0] < w[1]));
        assert!(covers(632) && !covers(633));
    }
}
