//! The early special branches of vanilla's `Main.DrawProjDirect` (plan 69, 7d5a): pristine Main.cs 28421-29600, before
//! the generic preamble (the projectile colour and the offsets, 30158). Each case in vanilla's order and float order.
//!
//! Ported:
//! * the hook, chain and rope draws of the `else if` chain 28909-29746 (32, 73, 186, 74, 171, 475, 505/506, 165, 393-395,
//!   230-235, 753, 865, 935, 256, 322, 315, 331, 332, the type list of 29591 but 383): drawn before the body, then the
//!   draw goes on (the chain's other members, the hooks of `aiStyle` 7 at 29747 and the flails of 30051, are not reached
//!   by a type a ported member takes: the generator's `DRAW_CHAIN`).
//!
//! `mountedCenter` is the owner's `MountedCenter` with the mount 52 offset (28451-28455). `Lighting.AddLight` inside the
//! draw (332, 488) goes to [`ProjEnv::add_light`]; the native client forwards it to its light engine before the next light
//! frame, as vanilla's next lighting pass takes it.
//!
//! Not ported here (the dispatch still routes them away): see the module's list in `tools/gen-proj-draw-tables.py`
//! (`DRAW_PORTED_7D5A` and its comments).

use std::f32::consts::PI;

use trs_render::{Sprite, TextureId};

use crate::npc_draw::{cmul, Rgba};
use crate::proj_draw::{get_alpha, ProjDraw, ProjEnv, Route};
use crate::proj_draw_cases_a::{add, center, length, light, mul, normalize, put, sheet, sub, V, WHITE};
use crate::proj_draw_cases_c::net_i32;

/// What the early branches did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Early {
    /// The draw ends here with this route (a case returned, or a sheet is not loaded: [`Route::Waiting`]).
    Return(Route),
    /// The draw goes on to the generic preamble; `polePosX` / `polePosY` for the bobber block (35512).
    Continue { pole_pos: V },
}

/// The extra sheets a type's early case draws with, by asset name.
pub fn textures_of(t: i32) -> Vec<String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    match t {
        32 => s(&["Images/Chain5"]),
        73 => s(&["Images/Chain8"]),
        74 => s(&["Images/Chain9", "Images/Chain8"]),
        186 => s(&["Images/Chain17"]),
        171 => s(&["Images/Chain16"]),
        475 => s(&["Images/Chain38", "Images/Chain39"]),
        505 => s(&["Images/Chains_4", "Images/Chains_5"]),
        506 => s(&["Images/Chains_6", "Images/Chains_7"]),
        165 => s(&["Images/Chain15"]),
        393..=395 => s(&["Images/Chain", "Images/Projectile_13"]),
        230..=235 => vec![format!("Images/GemChain_{}", t - 229)],
        753 => s(&["Images/Extra_95"]),
        865 => s(&["Images/Extra_154"]),
        935 => s(&["Images/Extra_208"]),
        256 => s(&["Images/Chain20"]),
        322 => s(&["Images/Chain29"]),
        315 => s(&["Images/Chain28"]),
        331 => s(&["Images/Chain30"]),
        332 => s(&["Images/Chain31", "Images/Chain32", "Images/Chain30"]),
        _ => match chain_group_sheets(t) {
            Some((a, b)) => {
                let mut v = vec![a];
                v.extend(b);
                v
            }
            None => Vec::new(),
        },
    }
}

/// The sheets of the type list of 29591 (`value11` and `texture2D`).
fn chain_group_sheets(t: i32) -> Option<(String, Option<String>)> {
    let main = match t {
        372 => "Images/Chain33".to_string(),
        383 => "Images/Chain34".to_string(),
        396 => "Images/Chain35".to_string(),
        403 => "Images/Chain36".to_string(),
        404 | 1058 => "Images/Chain37".to_string(),
        446 => "Images/Extra_3".to_string(),
        486..=489 => format!("Images/Chains_{}", t - 486),
        646..=649 => format!("Images/Chains_{}", t - 646 + 8),
        652 => "Images/Chains_16".to_string(),
        _ => return None,
    };
    let second = (646..=649).contains(&t).then(|| format!("Images/Chains_{}", t - 646 + 12));
    Some((main, second))
}

/// `Math.Min(float, float)` (.NET: NaN if either is NaN).
fn cs_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a < b { a } else { b }
}

/// `(float)Math.Sqrt(x * x + y * y)` in vanilla's order.
fn hyp(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `(float)Math.Atan2(y, x) - 1.57f`.
fn atan2_157(y: f32, x: f32) -> f32 {
    (y as f64).atan2(x as f64) as f32 - 1.57f32
}

/// `Lighting.GetColor((int)v.X / 16, (int)(v.Y / 16f))`, the chains' light.
fn chain_light(p: &ProjDraw, env: &ProjEnv, v: V) -> Rgba {
    light(p, env, net_i32(v[0]) / 16, net_i32(v[1] / 16f32))
}

/// `Lighting.AddLight(i, j, r, g, b)`.
fn add_light(env: &ProjEnv, i: i32, j: i32, rgb: [f32; 3]) {
    if let Some(f) = env.add_light {
        f(i, j, rgb);
    }
}

/// `Main.player[proj.owner].MountedCenter` with the mount 52 offset (Main.cs 28451-28455).
pub fn mounted_center(p: &ProjDraw) -> V {
    let o = &p.owner;
    let mut mc = o.mounted_center;
    if o.mount_type == 52 {
        mc = add(mc, [(o.direction * 14) as f32, -10f32]);
    }
    mc
}

macro_rules! need {
    ($env:expr, $name:expr) => {
        match sheet($env, $name) {
            Some(s) => s,
            None => return Err(()),
        }
    };
}

/// The early branches for `p` (the dispatch has already sent away the types whose cases here are not ported).
pub fn draw(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Early {
    let mut local = Vec::new();
    match draw_inner(p, env, &mut local) {
        Ok(e) => {
            out.extend(local);
            e
        }
        Err(()) => Early::Return(Route::Waiting),
    }
}

fn draw_inner(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<Early, ()> {
    let pole_pos: V = [0f32, 0f32];
    let mc = mounted_center(p);
    // 28905-29746: the `else if` chain (the bobber's fishing line first).
    chain(p, env, mc, out)?;
    Ok(Early::Continue { pole_pos })
}

/// A hook chain from the projectile's centre towards `mountedCenter` (the pattern of 28909, 28955, 28997, 29201, 29273,
/// 29305, 29337, 29374, 29442, 29473, 29504): optionally one step of `back` toward the owner first (32), then steps of
/// `step` (or the sheet height) while the distance is at least `stop`; `skip_first` leaves out the first link (865, 935).
#[allow(clippy::too_many_arguments)]
fn hook_links(p: &ProjDraw, env: &ProjEnv, mc: V, stop: f32, step: Option<f32>, back: Option<f32>, skip_first: bool, mut draw: impl FnMut(V, f32, Rgba, &mut Vec<Sprite>), out: &mut Vec<Sprite>) {
    let mut v = [p.position[0] + p.width as f32 * 0.5f32, p.position[1] + p.height as f32 * 0.5f32];
    let mut nx = mc[0] - v[0];
    let mut ny = mc[1] - v[1];
    let rotation = atan2_157(ny, nx);
    let mut flag = true;
    if let Some(b) = back {
        if nx == 0f32 && ny == 0f32 {
            flag = false;
        } else {
            let mut n = hyp(nx, ny);
            n = b / n;
            nx *= n;
            ny *= n;
            v[0] -= nx;
            v[1] -= ny;
            nx = mc[0] - v[0];
            ny = mc[1] - v[1];
        }
    }
    let mut first = true;
    while flag {
        let mut n = hyp(nx, ny);
        if n < stop {
            flag = false;
            continue;
        }
        if n.is_nan() {
            flag = false;
            continue;
        }
        n = step.unwrap_or(0f32) / n;
        nx *= n;
        ny *= n;
        v[0] += nx;
        v[1] += ny;
        nx = mc[0] - v[0];
        ny = mc[1] - v[1];
        if skip_first && first {
            first = false;
            continue;
        }
        first = false;
        let c = chain_light(p, env, v);
        draw(v, rotation, c, out);
    }
}

/// The rope of 171, 475, 505/506 (29028-29200): `num47` points hanging back from the projectile along its velocity, drawn
/// from the last to the first. `pick(n)` is the sheet of the n-th drawn link.
fn rope(p: &ProjDraw, env: &ProjEnv, pick: &dyn Fn(i32) -> (TextureId, (i32, i32)), out: &mut Vec<Sprite>) {
    let mut v = [p.position[0] + p.width as f32 * 0.5f32, p.position[1] + p.height as f32 * 0.5f32];
    let mut x = 0f32 - p.velocity[0];
    let mut y = 0f32 - p.velocity[1];
    let mut num46 = 1f32;
    if p.ai[0] <= 17f32 {
        num46 = p.ai[0] / 17f32;
    }
    let mut count = net_i32(30f32 * num46);
    let mut num48 = 1f32;
    if p.ai[0] <= 30f32 {
        num48 = p.ai[0] / 30f32;
    }
    let num49 = 0.4f32 * num48;
    let mut num50 = num49;
    y += num50;
    // `new Vector2[num47]` throws for a negative length (vanilla's draw of this projectile stops there).
    if count < 0 {
        return;
    }
    let mut points: Vec<(V, f32)> = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let mut num51 = hyp(x, y);
        let mut num52 = 5.6f32;
        if x.abs() + y.abs() < 1f32 {
            num52 *= x.abs() + y.abs() / 1f32;
        }
        num51 = num52 / num51;
        x *= num51;
        y *= num51;
        let num53 = atan2_157(y, x);
        points.push((v, num53));
        v[0] += x;
        v[1] += y;
        x = 0f32 - p.velocity[0];
        y = 0f32 - p.velocity[1];
        num50 += num49;
        y += num50;
    }
    count -= 1;
    let mut n = 0;
    let mut k = count;
    while k >= 0 {
        let (pt, rot) = points[k as usize];
        let c = chain_light(p, env, pt);
        let (tex, (w, h)) = pick(n);
        let pos = [pt[0] - p.screen[0], pt[1] - p.screen[1]];
        put(out, tex, [0f32, 0f32, w as f32, h as f32], pos, c, rot, [w as f32 * 0.5f32, h as f32 * 0.5f32], [0.8f32, 0.8f32], (false, false));
        n += 1;
        k -= 1;
    }
}

/// A full-sheet link at `v` with the sheet's centre as origin, scale 1.
fn link(out: &mut Vec<Sprite>, p: &ProjDraw, s: (TextureId, (i32, i32)), v: V, rot: f32, c: Rgba) {
    let (tex, (w, h)) = s;
    put(out, tex, [0f32, 0f32, w as f32, h as f32], [v[0] - p.screen[0], v[1] - p.screen[1]], c, rot, [w as f32 * 0.5f32, h as f32 * 0.5f32], [1f32, 1f32], (false, false));
}

/// 28909-29746: the chain members ported in 7d5a (the dispatch routes the others away).
fn chain(p: &ProjDraw, env: &ProjEnv, mc: V, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let t = p.proj_type;
    match t {
        // 28909.
        32 => {
            let s = need!(env, "Images/Chain5");
            hook_links(p, env, mc, 28f32, Some(28f32), Some(8f32), false, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 28955.
        73 => {
            let s = need!(env, "Images/Chain8");
            hook_links(p, env, mc, 25f32, Some(12f32), None, false, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 28986.
        186 => {
            let (tex, (w, h)) = need!(env, "Images/Chain17");
            let vector4 = [p.local_ai[0], p.local_ai[1]];
            let cen = center(p);
            let d = [cen[0] - vector4[0], cen[1] - vector4[1]];
            let num39 = hyp(d[0], d[1]) - length(p.velocity);
            let num40 = h as f32 - num39;
            if num39 > 0f32 && p.ai[1] > 0f32 {
                let c = light(p, env, net_i32(p.position[0]) / 16, net_i32(p.position[1]) / 16);
                let src = [0f32, net_i32(num40) as f32, w as f32, net_i32(num39) as f32];
                put(out, tex, src, sub(vector4, p.screen), c, p.rotation, [(w / 2) as f32, 0f32], [1f32, 1f32], (false, false));
            }
        }
        // 28997: `Chain9` drawn with `Chain8`'s size for the rectangle and the origin.
        74 => {
            let (tex9, _) = need!(env, "Images/Chain9");
            let (_, (w, h)) = need!(env, "Images/Chain8");
            hook_links(
                p,
                env,
                mc,
                25f32,
                Some(12f32),
                None,
                false,
                |v, r, c, o| put(o, tex9, [0f32, 0f32, w as f32, h as f32], [v[0] - p.screen[0], v[1] - p.screen[1]], c, r, [w as f32 * 0.5f32, h as f32 * 0.5f32], [1f32, 1f32], (false, false)),
                out,
            );
        }
        // 29028.
        171 => {
            let s = need!(env, "Images/Chain16");
            rope(p, env, &|_| s, out);
        }
        // 29080: `Chain38` and `Chain39` alternating from the last link.
        475 => {
            let a = need!(env, "Images/Chain38");
            let b = need!(env, "Images/Chain39");
            rope(p, env, &|n| if n % 2 == 0 { a } else { b }, out);
        }
        // 29141: `Chains[4 + n % 2]` (505) or `Chains[6 + n % 2]` (506).
        505 | 506 => {
            let base = if t == 506 { 6 } else { 4 };
            let a = need!(env, &format!("Images/Chains_{base}"));
            let b = need!(env, &format!("Images/Chains_{}", base + 1));
            rope(p, env, &|n| if n % 2 == 0 { a } else { b }, out);
        }
        // 29201.
        165 => {
            let s = need!(env, "Images/Chain15");
            hook_links(p, env, mc, 25f32, Some(24f32), None, false, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 29232.
        393..=395 => {
            if p.ai[0] == 5f32 && p.ai[1] != 0f32 {
                let s = need!(env, "Images/Chain");
                let (t13, (w13, h13)) = need!(env, "Images/Projectile_13");
                let mut cen = center(p);
                let vector10 = sub(add(cen, mul(p.velocity, p.local_ai[0])), cen);
                let mut x = vector10[0];
                let mut y = vector10[1];
                let num83 = atan2_157(y, x);
                let mut flag10 = true;
                let mut val = length(vector10) / 12f32;
                val = cs_min((net_i32(p.ai[1] * 2f32).wrapping_add(3)) as f32, val);
                val -= 3f32;
                while flag10 && {
                    val -= 1f32;
                    val >= 0f32
                } {
                    let mut num84 = hyp(x, y);
                    if num84 < 25f32 {
                        flag10 = false;
                        continue;
                    }
                    if num84.is_nan() {
                        flag10 = false;
                        continue;
                    }
                    num84 = 12f32 / num84;
                    x *= num84;
                    y *= num84;
                    cen[0] += x;
                    cen[1] += y;
                    x = vector10[0];
                    y = vector10[1];
                    let c = chain_light(p, env, cen);
                    link(out, p, s, cen, num83, c);
                }
                let c = chain_light(p, env, cen);
                put(out, t13, [0f32, 0f32, w13 as f32, h13 as f32], sub(cen, p.screen), c, num83 + PI, [w13 as f32 / 2f32, h13 as f32 / 2f32], [1f32, 1f32], (false, false));
            }
        }
        // 29273: `GemChain[type - 229]`, steps of its height.
        230..=235 => {
            let s = need!(env, &format!("Images/GemChain_{}", t - 229));
            hook_links(p, env, mc, 25f32, Some(s.1 .1 as f32), None, false, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 29305, 29337, 29374: `Extra_95`, `Extra_154` (first link left out), `Extra_208` (stop at 8, first left out).
        753 | 865 | 935 => {
            let (name, stop, skip) = match t {
                753 => ("Images/Extra_95", 25f32, false),
                865 => ("Images/Extra_154", 25f32, true),
                _ => ("Images/Extra_208", 8f32, true),
            };
            let s = need!(env, name);
            hook_links(p, env, mc, stop, Some(s.1 .1 as f32), None, skip, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 29411: steps of 26 toward the owner's centre (`player.position + width / 2`, not `mountedCenter`), rotated by -0.785.
        256 => {
            let s = need!(env, "Images/Chain20");
            let o = &p.owner;
            let mut v = [p.position[0] + p.width as f32 * 0.5f32, p.position[1] + p.height as f32 * 0.5f32];
            let mut x = mc[0] - v[0];
            let mut y = mc[1] - v[1];
            let num100 = atan2_157(y, x);
            let mut flag = true;
            while flag {
                let mut n = hyp(x, y);
                if n < 26f32 {
                    flag = false;
                    continue;
                }
                if n.is_nan() {
                    flag = false;
                    continue;
                }
                n = 26f32 / n;
                x *= n;
                y *= n;
                v[0] += x;
                v[1] += y;
                x = o.position[0] + (o.width / 2) as f32 - v[0];
                y = o.position[1] + (o.height / 2) as f32 - v[1];
                let c = chain_light(p, env, v);
                link(out, p, s, v, num100 - 0.785f32, c);
            }
        }
        // 29442, 29473, 29504.
        322 | 315 | 331 => {
            let (name, stop, step) = match t {
                322 => ("Images/Chain29", 22f32, 22f32),
                315 => ("Images/Chain28", 50f32, 40f32),
                _ => ("Images/Chain30", 30f32, 24f32),
            };
            let s = need!(env, name);
            hook_links(p, env, mc, stop, Some(step), None, false, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 29535: `Chain31` in four cells with `Chain32` over it in (200, 200, 200, 0), a light per link; the origin is
        // `Chain30`'s (as vanilla writes it).
        332 => {
            let (t31, (w31, h31)) = need!(env, "Images/Chain31");
            let (t32, _) = need!(env, "Images/Chain32");
            let (_, (w30, h30)) = need!(env, "Images/Chain30");
            let mut num111 = 0;
            let mut v = [p.position[0] + p.width as f32 * 0.5f32, p.position[1] + p.height as f32 * 0.5f32];
            let mut x = mc[0] - v[0];
            let mut y = mc[1] - v[1];
            let rotation15 = atan2_157(y, x);
            let mut flag = true;
            while flag {
                let mut n = hyp(x, y);
                if n < 30f32 {
                    flag = false;
                    continue;
                }
                if n.is_nan() {
                    flag = false;
                    continue;
                }
                let i2 = net_i32(v[0]) / 16;
                let j2 = net_i32(v[1]) / 16;
                match num111 {
                    0 => add_light(env, i2, j2, [0f32, 0.2f32, 0.2f32]),
                    1 => add_light(env, i2, j2, [0.1f32, 0.2f32, 0f32]),
                    2 => add_light(env, i2, j2, [0.2f32, 0.1f32, 0f32]),
                    3 => add_light(env, i2, j2, [0.2f32, 0f32, 0.2f32]),
                    _ => {}
                }
                n = 16f32 / n;
                x *= n;
                y *= n;
                v[0] += x;
                v[1] += y;
                x = mc[0] - v[0];
                y = mc[1] - v[1];
                let c = chain_light(p, env, v);
                let src = [0f32, (h31 / 4 * num111) as f32, w31 as f32, (h31 / 4) as f32];
                let origin = [w30 as f32 * 0.5f32, (h30 / 8) as f32];
                let pos = [v[0] - p.screen[0], v[1] - p.screen[1]];
                put(out, t31, src, pos, c, rotation15, origin, [1f32, 1f32], (false, false));
                put(out, t32, src, pos, [200, 200, 200, 0], rotation15, origin, [1f32, 1f32], (false, false));
                num111 += 1;
                if num111 > 3 {
                    num111 = 0;
                }
            }
        }
        // 29591: the type list (383 is routed away: its draw writes `localAI[1]`, `localAI[2]`).
        _ if t != 383 && chain_group_sheets(t).is_some() => chain_group(p, env, mc, out)?,
        _ => {}
    }
    Ok(())
}

/// 29591-29746: the type list's chain (`value11`, `texture2D` over it for 646-649).
fn chain_group(p: &ProjDraw, env: &ProjEnv, mc: V, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let t = p.proj_type;
    let (main_name, second_name) = chain_group_sheets(t).ok_or(())?;
    let (tex, (w, h)) = need!(env, &main_name);
    let second = match second_name {
        Some(n) => Some(need!(env, &n).0),
        None => None,
    };
    let color29: Rgba = if (646..=649).contains(&t) { [255, 255, 255, 127] } else { [0, 0, 0, 0] };
    let mut center2 = center(p);
    let mut src = [0f32, 0f32, w as f32, h as f32];
    let mut origin5 = [w as f32 * 0.5f32, h as f32 * 0.5f32];
    let mut num115 = h as f32;
    let mut num116 = 0f32;
    if t == 446 {
        let num117 = 7;
        let num118 = net_i32(p.local_ai[0]) / num117;
        src = [0f32, (h / 4 * num118) as f32, w as f32, (h / 4) as f32];
        origin5[1] /= 4f32;
        num115 /= 4f32;
    }
    match t {
        383 => num116 = 14f32,
        446 => num116 = 20f32,
        489 => num116 = 10f32,
        487 => num116 = 8f32,
        _ => {}
    }
    if num116 != 0f32 {
        let num119 = -1.57f32;
        let a = (p.rotation + num119) as f64;
        let mut vector20 = [a.cos() as f32, a.sin() as f32];
        center2 = sub(center2, mul(vector20, num116));
        vector20 = sub(mc, center2);
        vector20 = normalize(vector20);
        center2 = sub(center2, [vector20[0] * num115 / 2f32, vector20[1] * num115 / 2f32]);
    }
    let mut vector21 = sub(mc, center2);
    let rotation16 = atan2_157(vector21[1], vector21[0]);
    let mut flag22 = true;
    if center2[0].is_nan() && center2[1].is_nan() {
        flag22 = false;
    }
    if vector21[0].is_nan() && vector21[1].is_nan() {
        flag22 = false;
    }
    while flag22 {
        if length(vector21) < num115 + 1f32 {
            flag22 = false;
            continue;
        }
        let vector22 = normalize(vector21);
        center2 = add(center2, mul(vector22, num115));
        vector21 = sub(mc, center2);
        let mut c = chain_light(p, env, center2);
        if t == 396 {
            c = cmul(c, (255 - p.alpha) as f32 / 255f32);
        }
        if t == 446 {
            c = get_alpha(p, c);
        }
        if t == 488 {
            // `Lighting.AddLight(Vector2, r, g, b)`: the tile under the point.
            add_light(env, net_i32(center2[0] / 16f32), net_i32(center2[1] / 16f32), [0.2f32, 0f32, 0.175f32]);
            c = WHITE;
        }
        if (646..=649).contains(&t) {
            c = get_alpha(p, c);
        }
        let pos = sub(center2, p.screen);
        put(out, tex, src, pos, c, rotation16, origin5, [1f32, 1f32], (false, false));
        if let Some(t2) = second {
            put(out, t2, src, pos, color29, rotation16, origin5, [1f32, 1f32], (false, false));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proj_draw::{draw_env, route, ProjOwner, Sheets, NO_ENV};
    use std::cell::RefCell;

    fn base(t: i32, ai_style: i32) -> ProjDraw<'static> {
        ProjDraw {
            proj_type: t,
            ai_style,
            position: [200f32, 21f32],
            width: 18,
            height: 18,
            velocity: [3f32, -1.5f32],
            scale: 1f32,
            rotation: 0f32,
            sprite_direction: 1,
            direction: 1,
            gfx_offset_y: 0f32,
            alpha: 0,
            frame: 0,
            frame_counter: 0,
            ai: [0f32; 3],
            local_ai: [0f32; 3],
            glow_mask: -1,
            bobber: false,
            owner_hit_check: false,
            uses_owner_light: false,
            preview_dummy: false,
            preview_display_doll: false,
            owner_index: 0,
            who_am_i: 0,
            visual_index: 0,
            damage: 0,
            extra_updates: 0,
            light: [255; 4],
            owner_light: [255; 4],
            owner: ProjOwner::default(),
            trail: &[],
            screen: [0f32, 0f32],
            global_time: 0f32,
            time_left: 3600,
            mouse_text_color: 222,
            disco: [255, 0, 0],
            rand: None,
        }
    }

    /// 7d5a, the chain 28905-30154: a hook with a ported member draws (its `aiStyle` 7 member at 29747 is not reached);
    /// 383 and the plain `aiStyle` 7 hooks stay routed.
    #[test]
    fn hook_chains() {
        assert_eq!(route(&base(32, 7)), Route::Generic);
        assert_eq!(route(&base(230, 7)), Route::Generic);
        assert_eq!(route(&base(383, 3)), Route::Case(29591));
        assert_eq!(route(&base(13, 7)), Route::Case(29747));
        // 165 (aiStyle 7): links of 24 px from the centre (209, 30) toward the mounted centre (10, 21) while >= 25 px away.
        let lookup = |name: &str| (name == "Images/Chain15").then_some((TextureId(7), (10, 26)));
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(165, 7), TextureId(1), (18, 18), &Sheets::default(), &env, &mut out), Route::Generic);
        let links = out.iter().filter(|s| s.texture == TextureId(7)).count();
        assert_eq!(links, 8);
        assert_eq!(out.last().unwrap().texture, TextureId(1));
        // Without the chain sheet the projectile waits.
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(165, 7), TextureId(1), (18, 18), &Sheets::default(), &NO_ENV, &mut out), Route::Waiting);
        assert!(out.is_empty());
    }

    /// 332's links add light inside the draw, cycling over four colours.
    #[test]
    fn chain_lights_reach_the_sink() {
        let lookup = |name: &str| match name {
            "Images/Chain31" => Some((TextureId(31), (14, 64))),
            "Images/Chain32" => Some((TextureId(32), (14, 64))),
            "Images/Chain30" => Some((TextureId(30), (14, 20))),
            _ => None,
        };
        let calls = RefCell::new(Vec::new());
        let sink = |i: i32, j: i32, rgb: [f32; 3]| calls.borrow_mut().push((i, j, rgb));
        let env = ProjEnv { sheet: &lookup, add_light: Some(&sink), ..NO_ENV };
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(332, 7), TextureId(1), (18, 18), &Sheets::default(), &env, &mut out), Route::Generic);
        let calls = calls.into_inner();
        assert_eq!(calls.len(), out.iter().filter(|s| s.texture == TextureId(31)).count());
        assert_eq!(calls[0], (13, 1, [0f32, 0.2f32, 0.2f32]));
        assert_eq!(calls[1].2, [0.1f32, 0.2f32, 0f32]);
    }
}
