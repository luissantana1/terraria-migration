//! The early special branches of vanilla's `Main.DrawProjDirect` (plan 69, 7d5a): pristine Main.cs 28421-29600, before
//! the generic preamble (the projectile colour and the offsets, 30158). Each case in vanilla's order and float order.
//!
//! Ported:
//! * the hook, chain and rope draws of the `else if` chain 28909-29746 (32, 73, 186, 74, 171, 475, 505/506, 165, 393-395,
//!   230-235, 753, 865, 935, 256, 322, 315, 331, 332, the type list of 29591, 383 with `ProjEnv::draw_local_ai`): drawn before the body, then the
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
use crate::proj_draw_cases_a::{add, center, length, light, mul, normalize, put, rf, sheet, sub, V, WHITE};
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
        // `DrawKite`: the tail sheet and the string.
        766..=770 | 824 | 826 | 839 | 840 | 853 => s(&["Images/Extra_103", "Images/FishingLine"]),
        771 | 822 | 823 | 827 | 828 | 829 | 830 | 838 | 843 | 844 | 845 | 846 | 850 | 852 => vec![format!("Images/Extra_{}", kite_tail(t)), "Images/FishingLine".to_string()],
        887 => s(&["Images/Glow_275"]),
        734 => s(&["Images/Extra_93"]),
        1020 | 1024 | 1026 => s(&["Images/MagicPixel"]),
        // 7d5b: the plain hook (29747), 262, 273, 481, 271 and the flail chains (30154).
        13 => s(&["Images/Chain"]),
        262 => s(&["Images/Chain22"]),
        271 => s(&["Images/Chain18"]),
        273 => s(&["Images/Chain23"]),
        481 => s(&["Images/Chain40"]),
        23 => s(&["Images/Chain"]),
        26 => s(&["Images/Chain3"]),
        25 => s(&["Images/Chain2"]),
        35 => s(&["Images/Chain6"]),
        63 => s(&["Images/Chain7"]),
        154 => s(&["Images/Chain13"]),
        247 => s(&["Images/Chain19"]),
        757 => s(&["Images/Extra_99"]),
        947 => s(&["Images/Chain41"]),
        948 => s(&["Images/Chain43", "Images/Chain42", "Images/Chain41"]),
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
    let mut pole_pos: V = [0f32, 0f32];
    let mc = mounted_center(p);
    // 28430-28447: 229 draws nothing; 734 is the void lens.
    if p.proj_type == 229 {
        return Ok(Early::Return(Route::Generic));
    }
    if p.proj_type == 734 {
        void_lens(p, env, env.void_lens, out)?;
        return Ok(Early::Return(Route::Generic));
    }
    // 28456-28583: the yoyo string; else the kite (160) and the whip (165, not ported: the dispatch routes it).
    if p.ai_style == 99 && p.ai[0] != -2f32 {
        yoyo_string(p, env, mc, out)?;
        if p.ai[0] == -3f32 {
            return Ok(Early::Return(Route::Generic));
        }
    } else if p.ai_style == 160 {
        // `player.GetArmPosition() + Main.player[proj.owner].netOffset`: the owner's arm (the snapshot's
        // `GetArmPosition()`); `netOffset` is a client's smoothing of remote players, 0 here (plan 69, 7d2).
        draw_kite(p, env, p.owner.arm_position, env.wind_for_visuals, out)?;
        return Ok(Early::Return(Route::Generic));
    } else if p.ai_style == 165 {
        // 28578: `DrawWhip(proj, player)` (7d5a follow-up, `proj_draw_whips`).
        crate::proj_draw_whips::draw_whip(p, env, out)?;
        return Ok(Early::Return(Route::Generic));
    }
    // 28584-28588.
    if p.ai_style == 174 {
        draw_multisegment_pet(p, env, out)?;
        return Ok(Early::Return(Route::Generic));
    }
    // 28590-28597: `DespawnItemIcon` (the local player's despawn interaction; draws nothing, 7d2b).
    // 28598-28645.
    if p.proj_type == 1020 {
        draw_continuous_trail(p, env, out)?;
    } else if p.proj_type == 1091 || p.proj_type == 1117 {
        lightning(p, env, out)?;
        return Ok(Early::Return(Route::Generic));
    }
    // 28646-28653.
    if p.proj_type == 1024 || p.proj_type == 1026 {
        let px = need!(env, "Images/MagicPixel");
        draw_trail(p, px, [0f32, 0f32], [140, 234, 180, 255], out);
    }
    // 28655-28703: the `DrawProj_*` swings and the fairy queen weapons (7d6, `proj_draw_methods`; 974 is the
    // multiply-blend batch, L3 part C); 995 (L4, the Stardew animation and its generic sprite after it). The 28705-28766 vertex-strip trails (7g) are routed away too.
    match p.proj_type {
        932 => {
            crate::proj_draw_methods::fairy_queen_shot(p, env, out)?;
            return Ok(Early::Return(Route::Generic));
        }
        919 => {
            crate::proj_draw_methods::fairy_queen_lance(p, env, out)?;
            return Ok(Early::Return(Route::Generic));
        }
        972 | 973 | 974 | 982 | 983 | 984 | 985 | 997 | 1043 | 1126 => {
            crate::proj_draw_methods::sword(p, env, out)?;
            return Ok(Early::Return(Route::Generic));
        }
        // 28693 (L4): `_stardewAnimation.Draw`; not a return: the generic sprite follows (`proj_draw_stardew`).
        995 => {
            crate::proj_draw_stardew::draw(p, env, out)?;
        }
        _ => {}
    }
    // 28782-28791: 927 and 917 (7d5a follow-up, `proj_draw_whips`).
    if p.proj_type == 927 {
        crate::proj_draw_whips::piercing_starlight(p, env, out)?;
        return Ok(Early::Return(Route::Generic));
    }
    if p.proj_type == 917 {
        crate::proj_draw_whips::cool_whip_minion(p, env, out)?;
        return Ok(Early::Return(Route::Generic));
    }
    // 28767-28904.
    match p.proj_type {
        888 | 874 | 871 | 923 | 950 => {
            singles(p, env, out)?;
            return Ok(Early::Return(Route::Generic));
        }
        _ => {}
    }
    // 28905-29746: the `else if` chain, the bobber's fishing line first.
    if p.bobber && p.owner.held_hold_style != 0 {
        fishing_line(p, env, mc, &mut pole_pos, out)?;
    } else {
        chain(p, env, mc, out)?;
    }
    Ok(Early::Continue { pole_pos })
}

/// `Lighting.GetColor(v.ToTileCoordinates())`.
fn tile_light(p: &ProjDraw, env: &ProjEnv, v: V) -> Rgba {
    light(p, env, net_i32(v[0] / 16f32), net_i32(v[1] / 16f32))
}

/// `VoidLensHelper(proj).DrawToDrawData(list, selectionMode)` drawn in order (Main.cs 28434-28447,
/// GameContent/VoidLensHelper.cs). `selectionMode` is `TryInteractingWithVoidLens`, the local player's hover
/// ([`ProjEnv::void_lens`]).
fn void_lens(p: &ProjDraw, env: &ProjEnv, selection_mode: i32, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, size) = need!(env, "Images/Projectile_734");
    let position = center(p);
    let opacity = crate::proj_draw::opacity(p);
    let rectangle = crate::proj_draw_cases_a::frame(size, 1, 8, 0, p.frame);
    let r = [rectangle[0] as f32, rectangle[1] as f32, rectangle[2] as f32, rectangle[3] as f32];
    let origin = [r[2] / 2f32, r[3] / 2f32];
    let mut color = tile_light(p, env, position);
    color = crate::npc_draw::clerp(color, WHITE, 0.5f32);
    color = cmul(color, opacity);
    let pos = sub(position, p.screen);
    put(out, tex, r, pos, color, 0f32, origin, [1f32, 1f32], (false, false));
    let mut num = 0f32;
    while num < 1f32 {
        let mut c = cmul([127, 50, 127, 0], opacity);
        let sc = 1f32 * 1.1f32;
        let x = crate::proj_draw_cases_a::rot_vec(p.global_time / 5f32 * (PI * 2f32))[0];
        c = cmul(c, x * 0.1f32 + 0.3f32);
        let at = add(pos, mul(crate::proj_draw_cases_a::rot_vec((p.global_time / 5f32 + num) * (PI * 2f32)), x * 1f32 + 2f32));
        put(out, tex, r, at, c, 0f32, origin, [sc, sc], (false, false));
        num += 0.34f32;
    }
    if selection_mode != 0 {
        let num2 = (color[0] as i32 + color[1] as i32 + color[2] as i32) / 3;
        if num2 > 10 {
            let (g, _) = need!(env, "Images/Extra_93");
            // `Colors.GetSelectionGlowColor(selectionMode == 2, num2)` (ID/Colors.cs 127-130).
            let ci = |r: i32, g: i32, b: i32, a: i32| [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, a.clamp(0, 255) as u8];
            let sel = if selection_mode == 2 { ci(num2, num2, num2 / 3, num2) } else { ci(num2 / 2, num2 / 2, num2 / 2, num2) };
            put(out, g, r, pos, sel, 0f32, origin, [1f32, 1f32], (false, false));
        }
    }
    Ok(())
}

/// `Main.DrawTrail(proj, rotatableOffsetFromCenter, baseColor)` (Main.cs 28399-28419): `MagicPixel` bars along
/// `oldPos` / `oldRot`, fading toward the tail.
fn draw_trail(p: &ProjDraw, px: (TextureId, (i32, i32)), offset: V, base_color: Rgba, out: &mut Vec<Sprite>) {
    let vector = [p.width as f32 / 2f32, p.height as f32 / 2f32];
    let value2 = [0f32, 0f32, 1f32, 1f32];
    let num = p.trail.len() as i32;
    let mut num2 = num - 1;
    while num2 > 0 {
        let a = p.trail[num2 as usize];
        let b = p.trail[num2 as usize - 1];
        if !(a.pos[0] == 0f32 && a.pos[1] == 0f32) {
            let vector2 = add(add(a.pos, vector), crate::proj_draw_cases_a::rotated_by(offset, a.rot as f64));
            let v = sub(add(add(b.pos, vector), crate::proj_draw_cases_a::rotated_by(offset, b.rot as f64)), vector2);
            let y = length(v);
            let num3 = crate::proj_draw_cases_a::to_rotation(v);
            let num4 = crate::proj_draw_cases_a::remap(num2 as f32, 0f32, num as f32, 1f32, 0f32);
            put(out, px.0, value2, sub(vector2, p.screen), cmul(base_color, num4), num3 + PI / 2f32, [value2[2] / 2f32, value2[3]], [4f32, y], (false, false));
        }
        num2 -= 1;
    }
}

/// `Main.DrawContinuousTrail(proj)` (Main.cs 28391-28397): two trails, green unless the owner has a pet dye.
fn draw_continuous_trail(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let px = need!(env, "Images/MagicPixel");
    let color: Rgba = [255, 255, 255, 255];
    let flag = p.owner.c_pet == 0;
    let c = if flag { [177, 255, 32, 127] } else { color };
    draw_trail(p, px, [10f32, 2f32], c, out);
    draw_trail(p, px, [-10f32, 2f32], c, out);
    Ok(())
}

/// 28602-28645: 1091 and 1117 (`AI_203_GetLightningColor`).
fn lightning(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (value, size) = need!(env, &format!("Images/Projectile_{}", p.proj_type));
    let position = sub(center(p), p.screen);
    let full = [0f32, 0f32, size.0 as f32, size.1 as f32];
    let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
    let num12 = if p.proj_type == 1117 { 30 } else { 240 };
    let rm = crate::proj_draw_cases_a::remap;
    let num13 = rm(p.ai[1], 0f32, num12 as f32, 0f32, 1f32);
    let num14 = rm(num13, 0f32, 0.25f32, 0f32, 1f32);
    let num15 = ((num14 * (PI / 2f32)) as f64).sin() as f32 * 0.6f32;
    let color = get_lightning_color(p.proj_type, env);
    let color2 = cmul([color[0], color[1], color[2], 0], num15);
    let color3 = cmul([255, 255, 255, 0], num15);
    let mut num16 = rm(num14, 0f32, 0.7f32, 0f32, 1f32);
    num16 *= num16;
    num16 *= rm(num13, 0.7f32, 1f32, 0.7f32, 1f32);
    num16 *= rm(num13, 0.6f32, 0.8f32, 1f32, 0.7f32);
    num16 *= rm(num13, 0.8f32, 1f32, 1f32, 2f32);
    num16 *= 0.75f32;
    let mut num17 = (1f32 - num13 * num13 * 20f32) * rm(num13, 0f32, 0.035f32, 0f32, 1f32);
    if p.proj_type == 1117 {
        num17 = 0f32;
    }
    let put1 = |out: &mut Vec<Sprite>, c: Rgba, rot: f32, s: f32| put(out, value, full, position, c, rot, origin, [s, s], (false, false));
    if num17 > 0f32 {
        let num18 = 1.3f32;
        put1(out, cmul([0, 0, 0, 255], num17), p.rotation, num18);
        put1(out, cmul([0, 0, 0, 255], num17), p.rotation + PI / 2f32, num18 * 0.7f32);
        let num19 = num18 * 0.65f32;
        put1(out, cmul(cmul(color, num17), 0.6f32), p.rotation, num19);
        put1(out, cmul(cmul(color, num17), 0.6f32), p.rotation + PI / 2f32, num19 * 0.7f32);
    }
    put1(out, color2, p.rotation, num16 + ((PI * 2f32 * num13 * 8f32) as f64).sin() as f32 * 0.09f32);
    put1(out, color3, p.rotation, num16 * 0.7f32 + ((PI * 2f32 * num13 * 24f32) as f64).sin() as f32 * 0.09f32);
    Ok(())
}

/// `Projectile.GetLightningColor` (Projectile.cs 40585-40601): 1117, 1122, 1091 in a world with both lightning seed
/// flags, the rest (80, 220, 220).
pub fn get_lightning_color(proj_type: i32, env: &ProjEnv) -> Rgba {
    match proj_type {
        1117 => [60, 120, 255, 255],
        1122 => [255, 60, 60, 255],
        1091 if env.more_lightning_seed && env.no_lightning_seed => [80, 220, 80, 255],
        _ => [80, 220, 220, 255],
    }
}

/// `OurFavoriteColor` (Main.cs).
const OUR_FAVORITE_COLOR: Rgba = [255, 231, 69, 255];

/// `Projectile.AI_171_GetColor()` (Projectile.cs 46408-46416), as `proj_draw_afterimage` has it.
fn ai_171_get_color(p: &ProjDraw, env: &ProjEnv) -> Rgba {
    let op = crate::proj_draw::opacity(p);
    if env.empress_enraged {
        let lerp_v = crate::npc_draw::lerp_value(0f32, 60f32, env.world_time as i32 as f32, true);
        return cmul(crate::npc_draw::clerp(WHITE, OUR_FAVORITE_COLOR, lerp_v), op);
    }
    cmul(crate::npc_draw::hsl_to_rgb((p.ai[1] + 0.5f32) % 1f32, 1f32, 0.5f32), op)
}

/// `Color.A /= 2`.
fn half_a(mut c: Rgba) -> Rgba {
    c[3] /= 2;
    c
}

/// 28767-28904: the single cases that draw and return (917 and 927 are routed away: their `spriteBatch.Draw` is outside
/// the probe's recorder; 946 too: a vertex strip, 7g).
fn singles(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let t = p.proj_type;
    let (value, size) = need!(env, &format!("Images/Projectile_{t}"));
    let cen = center(p);
    let lv = crate::npc_draw::lerp_value;
    let hsl = crate::npc_draw::hsl_to_rgb;
    let rf = |r: [i32; 4]| [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32];
    let op = crate::proj_draw::opacity(p);
    match t {
        // 28792.
        923 => {
            let position2 = sub(cen, p.screen);
            let rectangle = crate::proj_draw_cases_a::frame(size, 1, 2, 0, 0);
            let value3 = crate::proj_draw_cases_a::frame(size, 1, 2, 0, 1);
            let origin2 = [rectangle[2] as f32 * 0.03f32, rectangle[3] as f32 * 0.5f32];
            let num23 = 180f32;
            let num24 = p.ai[0] / (PI * 2f32) + p.local_ai[0] / num23;
            let num25 = lv(0f32, 30f32, p.local_ai[0], true) * lv(num23, num23 - 30f32, p.local_ai[0], true);
            let color5 = cmul(hsl(num24 % 1f32, 1f32, 1f32), num25);
            let lerp_value = lv(40f32, 60f32, p.local_ai[0], true);
            let vector = mul([1f32, crate::proj_draw_cases_a::lerp(0.25f32, 0.7f32, lerp_value)], p.scale);
            let mut value4 = cmul(hsl((num24 + 0.3f32) % 1f32, 1f32, crate::proj_draw_cases_a::lerp(0.3f32, 0.66f32, lerp_value)), num25);
            if env.empress_enraged {
                value4 = cmul(OUR_FAVORITE_COLOR, num25);
            }
            value4 = crate::npc_draw::clerp(value4, WHITE, 0.1f32);
            value4 = half_a(value4);
            put(out, value, rf(value3), position2, value4, p.rotation, origin2, mul(vector, 1.2f32), (false, false));
            let mut value5 = cmul(hsl((num24 + 0.15f32) % 1f32, 1f32, crate::proj_draw_cases_a::lerp(0.3f32, 0.5f32, lerp_value)), num25);
            if env.empress_enraged {
                value5 = cmul(OUR_FAVORITE_COLOR, num25);
            }
            value5 = crate::npc_draw::clerp(value5, WHITE, 0.1f32);
            value5 = half_a(value5);
            put(out, value, rf(value3), position2, value5, p.rotation, origin2, mul(vector, 1.1f32), (false, false));
            put(out, value, rf(rectangle), position2, cmul(color5, 0.5f32), p.rotation, origin2, vector, (false, false));
            put(out, value, rf(value3), position2, cmul(color5, lerp_value), p.rotation, origin2, vector, (false, false));
        }
        // 28825.
        950 => {
            let position3 = sub(cen, p.screen);
            let rectangle2 = [0f32, 0f32, size.0 as f32, size.1 as f32];
            let origin3 = [rectangle2[2] * 0.5f32, rectangle2[3] * 0.5f32];
            let mut color6 = cmul([255, 255, 255, 0], op);
            let hue = if p.ai[2] == 1f32 { 0.96f32 } else { 0.92f32 };
            if p.ai[2] == 1f32 {
                color6 = cmul([255, 0, 30, 180], op);
            }
            let mut color7 = cmul(hsl(hue, 1f32, 0.5f32), op);
            color7[3] = 0;
            color6 = cmul(color6, 0.6f32);
            color7 = cmul(color7, 0.6f32);
            let scale = p.scale;
            let num26 = p.local_ai[0];
            let d = |out: &mut Vec<Sprite>, c: Rgba, s: f32| put(out, value, rectangle2, position3, c, p.rotation, origin3, [s, s], (false, false));
            d(out, color6, num26);
            d(out, color7, num26 * 0.95f32);
            d(out, color6, scale);
            d(out, color7, scale * 0.95f32);
        }
        // 28849: `DrawTwinsPet` (Main.cs 37855-37873).
        888 => {
            let effects = (p.sprite_direction != 1, false);
            let frames = crate::proj_draw_tables::proj_frames(t);
            let mut rectangle = crate::proj_draw_cases_a::frame(size, 1, frames, 0, p.frame);
            let origin = [rectangle[2] as f32 / 2f32, rectangle[3] as f32 / 2f32];
            let vector = sub(cen, p.screen);
            let alpha = get_alpha(p, tile_light(p, env, cen));
            let num = if p.preview_dummy { 8f32 } else { 18f32 };
            let rv = crate::proj_draw_cases_a::rot_vec(p.global_time * 2f32);
            let position = add(vector, mul(rv, num));
            put(out, value, rf(rectangle), position, alpha, p.rotation, origin, [p.scale, p.scale], effects);
            let position = sub(vector, mul(rv, num));
            rectangle = crate::proj_draw_cases_a::frame(size, 1, frames, 0, p.frame + 18);
            put(out, value, rf(rectangle), position, alpha, p.rotation, origin, [p.scale, p.scale], effects);
        }
        // 28854: `DrawMurderAurora` (Main.cs 36797-36832).
        874 => {
            let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
            let num = p.global_time % 10f32 / 10f32;
            let vector = sub(cen, p.screen);
            let num2 = 15;
            let num4 = 210;
            let tl = p.time_left as f32;
            let num3 = lv(0f32, 60f32, tl, true) * lv(num4 as f32, (num4 - 60) as f32, tl, true);
            let mut amount = lv(0f32, 60f32, tl, true) * lv(num4 as f32, 90f32, tl, true);
            amount = crate::proj_draw_cases_a::lerp(0.2f32, 0.5f32, amount);
            let num5 = 800f32 / size.0 as f32;
            let num6 = num5 * 0.8f32;
            let num7 = (num5 - num6) / num2 as f32;
            let num8 = 30f32;
            let num9 = 300f32;
            let vector2 = [3f32, 6f32];
            for i in 0..num2 {
                let num10 = ((num * (PI * 2f32) + PI / 2f32 + i as f32 / 2f32) as f64).sin() as f32;
                let x = num10 * (num9 - i as f32 * 3f32);
                let mut num11 = ((num * (PI * 2f32) * 2f32 + PI / 3f32 + i as f32) as f64).sin() as f32 * num8;
                num11 -= i as f32 * 3f32;
                let num12 = (num10 * 0.5f32 + 0.5f32) * 0.6f32 + num;
                let mut num13 = num6 + (i + 1) as f32 * num7;
                num13 *= 0.3f32;
                let mut color = cmul(cmul(hsl(num12 % 1f32, 1f32, 0.5f32), num3), amount);
                color[3] /= 4;
                let rotation = PI / 2f32 + num10 * (PI / 4f32) * -0.3f32 + PI * i as f32;
                put(out, value, [0f32, 0f32, size.0 as f32, size.1 as f32], add(vector, [x, num11]), color, rotation, origin, crate::proj_draw_cases_a::mulv([num13, num13], vector2), (false, false));
            }
        }
        // 28859: the pellet storms (`AI_172_GetPelletStormInfo`: six storms of three bullets).
        871 => {
            let mut rectangle3 = crate::proj_draw_cases_a::frame(size, 1, 4, 0, 0);
            let origin4 = [rectangle3[2] as f32 / 2f32, rectangle3[3] as f32 / 2f32];
            let color8 = half_a(cmul(WHITE, op));
            let color9 = half_a(ai_171_get_color(p, env));
            let num27 = p.scale * 1.3f32;
            let num28 = 1f32;
            let num29 = 6;
            let mut flag5 = false;
            let mut num30 = f32::INFINITY;
            let gfx = [0f32, p.gfx_offset_y];
            for i in 0..num29 {
                // `AI_172_GetPelletStormInfo(i)`.
                let num = 0f32 + i as f32 * 10f32;
                let to = 90f32 + i as f32 * 10f32;
                let start_angle = i as f32 * (PI / 3f32) - PI / 2f32 + i as f32 * (PI / 5f32);
                let angle_per_bullet = PI * 2f32 / 3f32;
                let start = lv(num, to, p.local_ai[0], false);
                let bonus = 0f32;
                for j in 0..3 {
                    let bullet_progress = start + bonus * j as f32;
                    if bullet_progress < num30 {
                        num30 = bullet_progress;
                    }
                    if bullet_progress >= 0f32 && bullet_progress <= 1f32 {
                        if i == num29 - 1 && bullet_progress > 0f32 {
                            flag5 = true;
                        }
                        let fy = (((j + i * 6) as f64 + env.time_for_visual_effects / 4.0) as i32) % 4;
                        rectangle3 = crate::proj_draw_cases_a::frame(size, 1, 4, 0, fy);
                        let num31 = lv(0f32, 0.1f32, bullet_progress, true) * lv(1f32, 0.8f32, bullet_progress, true);
                        let dir = crate::proj_draw_cases_a::rotated_by([1f32, 0f32], (start_angle + angle_per_bullet * j as f32) as f64);
                        let bullet_position = add(cen, mul(mul(dir, 500f32), bullet_progress));
                        let at = add(sub(bullet_position, p.screen), gfx);
                        put(out, value, rf(rectangle3), at, cmul(color9, num31), p.rotation, origin4, [num27 * num28, num27 * num28], (false, false));
                        put(out, value, rf(rectangle3), at, cmul(color8, num31), p.rotation, origin4, [p.scale * num28, p.scale * num28], (false, false));
                    }
                }
            }
            if !flag5 && num30 <= 1f32 {
                let at = add(sub(cen, p.screen), gfx);
                put(out, value, rf(rectangle3), at, color9, p.rotation, origin4, [num27, num27], (false, false));
                put(out, value, rf(rectangle3), at, color8, p.rotation, origin4, [p.scale, p.scale], (false, false));
            }
        }
        _ => return Err(()),
    }
    Ok(())
}

/// The kites' tail sheet (`Extra_<n>`) of `DrawKite`'s switch (103 when the type does not change it).
fn kite_tail(t: i32) -> i32 {
    match t {
        771 => 104,
        822 => 132,
        850 => 147,
        823 => 133,
        846 => 146,
        827 => 135,
        844 => 144,
        828 => 136,
        829 => 137,
        852 => 148,
        830 => 138,
        838 => 139,
        843 => 140,
        845 => 145,
        _ => 103,
    }
}

/// `Main.DrawKite(proj, anchorPos, wind)` (Main.cs 37941-38396): the string from the owner's hand, the tail along the
/// projectile's trail (`oldPos`, `oldRot`, `oldSpriteDirection`), the kite.
fn draw_kite(p: &ProjDraw, env: &ProjEnv, anchor_pos: V, wind: f32, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let line = need!(env, "Images/FishingLine");
    let tail = need!(env, &format!("Images/Extra_{}", kite_tail(p.proj_type)));
    let sd = p.sprite_direction as f32;
    let half_pi = PI / 2f32;
    let mut num = 15;
    let mut num2 = 0f32;
    let mut num3 = 10;
    let mut num4 = 5;
    let mut num5 = 10f32;
    let mut num6 = 0f32;
    let mut num7 = -14;
    let mut num8 = -2f32;
    let mut num9 = -1;
    let mut num10 = -1f32;
    let mut num11 = 8;
    let mut num12 = 0;
    let mut num13 = 1;
    let mut num14 = 0f32;
    let mut num15 = 0f32;
    let mut flag = true;
    let mut flag2 = false;
    let mut num16 = 0f32;
    let num17 = wind.abs();
    let num18 = crate::proj_draw_cases_a::remap(p.local_ai[0], 0f32, 300f32, 0f32, 1f32);
    let num19 = p.local_ai[1];
    let side = if p.sprite_direction == 1 { half_pi } else { -half_pi };
    match p.proj_type {
        771 => {
            num = 12;
            num12 = 12;
            num2 = side;
            num3 = 12;
            num5 = 22f32;
            num6 += PI / 8f32 * sd;
            num7 = -8;
            num8 = -6f32;
            num9 = 10;
            num10 = 8f32;
            num11 = 12;
            num16 = PI / 16f32;
        }
        822 => {
            num = 7;
            num12 = 7;
            num2 = side;
            num3 = 7;
            num5 = 22f32;
            num6 += PI / 12f32 * sd;
            num7 = -20;
            num8 = -6f32;
            num11 = 12;
            num16 = PI / 16f32;
        }
        850 => {
            num = 8;
            num12 = 8;
            num2 = side;
            num3 = 8;
            num5 = 22f32;
            num6 += PI / 12f32 * sd;
            num7 = -20;
            num8 = -38f32;
            num11 = 12;
            num14 = 6f32;
            num15 = 2f32;
            flag = false;
            num16 = PI * 5f32 / 32f32;
        }
        823 | 846 => {
            num = 6;
            num12 = 6;
            num2 = side;
            num3 = 6;
            num5 = 40f32;
            num6 += PI / 12f32 * sd;
            num7 = -16;
            num8 = -10f32;
            num11 = 30;
            num16 = PI * 3f32 / 16f32;
        }
        827 | 844 => {
            num = 4;
            num12 = 3;
            num2 = side;
            num3 = 16;
            num5 = 10f32;
            num6 += PI / 12f32 * sd;
            num8 = -4f32;
            num4 = 4;
            flag2 = true;
            num16 = PI / 32f32;
        }
        828 | 829 => {
            num = 2;
            num12 = 1;
            num2 = side;
            num3 = 6;
            num5 = 10f32;
            num6 += PI / 12f32 * sd;
            num11 = 10;
            num8 = -4f32;
            num13 = 3;
            flag = false;
            flag2 = true;
            num16 = PI * 3f32 / 16f32;
        }
        852 => {
            num = 2;
            num12 = 1;
            num2 = side;
            num3 = 6;
            num5 = 10f32;
            num6 += PI / 12f32 * sd;
            num11 = 10;
            num8 = -4f32;
            num13 = 4;
            flag = false;
            flag2 = true;
            num16 = PI * 5f32 / 16f32;
        }
        830 | 838 => {
            num = 3;
            num12 = 3;
            num2 = side;
            num3 = 3;
            num5 = 60f32;
            num10 = 40f32;
            num9 = 3;
            num6 += PI / 12f32 * sd;
            num11 = 50;
            num8 = -20f32;
            num14 = -10f32;
            num16 = PI / 4f32;
        }
        843 => {
            num = 2;
            num12 = 2;
            num2 = side;
            num3 = 2;
            num5 = 30f32;
            num6 += PI / 12f32 * sd;
            num11 = 20;
            num8 = -16f32;
            num14 = -10f32;
            num16 = PI / 4f32;
        }
        845 => {
            num = 3;
            num12 = 3;
            num2 = side;
            num3 = 3;
            num5 = 42f32;
            num10 = 50f32;
            num9 = 2;
            num6 += PI / 12f32 * sd;
            num11 = 30;
            num8 = -8f32;
            num14 = -10f32;
        }
        824 | 826 | 839 | 840 | 853 => {
            num13 = 0;
            // `num6 = num18 * num19 * (MathF.PI * 2f) * -0.125f * spriteDirection;` then `num6 = 0f;`.
            num6 = 0f32;
        }
        766..=770 => num12 = (p.proj_type - 766) * 3 + 3,
        _ => {}
    }
    let (ptex, psize) = need!(env, &format!("Images/Projectile_{}", p.proj_type));
    let effects = (p.sprite_direction != 1, false);
    let rectangle = crate::proj_draw_cases_a::frame(psize, crate::proj_draw_tables::proj_frames(p.proj_type), 1, p.frame, 0);
    let mut origin = [rectangle[2] as f32 / 2f32, rectangle[3] as f32 / 2f32];
    let cen = center(p);
    let position = sub(cen, p.screen);
    let color = light(p, env, net_i32(cen[0] / 16f32), net_i32(cen[1] / 16f32));
    let alpha = get_alpha(p, color);
    let (value3, (lw, lh)) = line;
    let mut value4 = [0i32, 0, lw, lh];
    let origin2 = [(lw / 2) as f32, 2f32];
    let (value2, tsize) = tail;
    let mut rectangle2 = crate::proj_draw_cases_a::frame(tsize, num, 1, 0, 0);
    let width = rectangle2[2];
    rectangle2[2] -= 2;
    let origin3 = [rectangle2[2] as f32 / 2f32, rectangle2[3] as f32 / 2f32];
    rectangle2[0] = width * (num - 1);
    origin[0] += (-2 * p.sprite_direction) as f32;
    let center_v = cen;
    let num20 = 12f32;
    let _ = num20;
    let mut vector = anchor_pos;
    let mut vector2 = sub(center_v, vector);
    let mut velocity = p.velocity;
    if velocity[0].abs() > velocity[1].abs() {
        velocity.swap(0, 1);
    }
    let num21 = length(vector2);
    let mut num22 = hyp(cen[0] - anchor_pos[0], cen[1] - anchor_pos[1]);
    if num22 == 0f32 {
        num22 = 1f32;
    }
    let num23 = 16f32;
    let num24 = 80f32;
    let mut flag3 = true;
    if num21 == 0f32 {
        flag3 = false;
    } else {
        vector2 = mul(vector2, 12f32 / num21);
        vector = sub(vector, vector2);
        vector2 = sub(center_v, vector);
    }
    while flag3 {
        let mut num25 = 12f32;
        let mut num26 = length(vector2);
        let num27 = num26;
        if num26.is_nan() || num26 == 0f32 {
            flag3 = false;
            continue;
        }
        if num26 < 20f32 {
            flag3 = false;
            vector = add(vector, mul(crate::proj_draw_cases_a::safe_normalize(vector2), num25));
            vector2 = sub(center_v, vector);
            num25 = length(vector2) + 4f32;
        } else {
            num26 = 12f32 / num26;
            vector2 = mul(vector2, num26);
            vector = add(vector, vector2);
            vector2 = sub(center_v, vector);
            if num27 > 12f32 {
                let mut num28 = 0.3f32;
                let mut num29 = velocity[0].abs() + velocity[1].abs();
                if num29 > num23 {
                    num29 = num23;
                }
                num29 = 1f32 - num29 / num23;
                num28 *= num29;
                num29 = num27 / num24;
                if num29 > 1f32 {
                    num29 = 1f32;
                }
                num28 *= num29;
                if num28 < 0f32 {
                    num28 = 0f32;
                }
                num29 = 1f32;
                num28 *= num29;
                if vector2[1] > 0f32 {
                    vector2[1] *= 1f32 + num28;
                    vector2[0] *= 1f32 - num28;
                } else {
                    num29 = velocity[0].abs() / 3f32;
                    if num29 > 1f32 {
                        num29 = 1f32;
                    }
                    num29 -= 0.5f32;
                    num28 *= num29;
                    if num28 > 0f32 {
                        num28 *= 2f32;
                    }
                    vector2[1] *= 1f32 + num28;
                    vector2[0] *= 1f32 - num28;
                }
            }
        }
        let rotation = crate::proj_draw_cases_a::to_rotation(vector2) - PI / 2f32;
        if !flag3 {
            value4[3] = net_i32(num25);
        }
        let mut color2 = light(p, env, net_i32(center_v[0] / 16f32), net_i32(center_v[1] / 16f32));
        color2 = cmul(color2, 109f32 / 255f32);
        let d = sub(cen, vector);
        let num30 = hyp(d[0], d[1]);
        let from_value = 1f32 - num30 / num22;
        color2 = cmul(color2, crate::proj_draw_cases_a::remap(from_value, 0f32, 1f32, 0.5f32, 1f32));
        put(out, value3, [value4[0] as f32, value4[1] as f32, value4[2] as f32, value4[3] as f32], sub(vector, p.screen), color2, rotation, origin2, [0.8f32, 1f32], (false, false));
    }
    let vector3 = [p.width as f32 / 2f32, p.height as f32 / 2f32];
    let num31 = crate::proj_draw_cases_a::lerp(0.5f32, 1f32, num17);
    let mut num32 = num17;
    if vector2[1] >= -0.02f32 && vector2[1] < 1f32 {
        num32 = crate::npc_draw::lerp_value(0.2f32, 0.5f32, num17, true);
    }
    let num33 = num4;
    let num34 = num3 + 1;
    let sin = (env.time_for_visual_effects / 300.0 * 6.2831854820251465).sin() as f32;
    for i in 0..num13 {
        rectangle2[0] = width * (num - 1);
        let mut list: Vec<V> = Vec::new();
        let ax = num31 * num11 as f32 * sd;
        let mut vector4 = mul([ax, sin * num32], 2f32);
        let mut num35 = num7 as f32 + num14;
        let mut num36 = num8 + num15;
        let num37 = 0.5f32;
        match i {
            1 => {
                vector4 = mul([ax, sin * num32 + 0.5f32 * (1f32 - num18)], 2f32);
                num35 -= 8f32;
                num36 -= 8f32;
            }
            2 => {
                vector4 = mul([ax, sin * num32 + 1f32 * (1f32 - num18)], 2f32);
                num35 -= 4f32;
                num36 -= 4f32;
            }
            3 => {
                vector4 = mul([ax, sin * num32 + 1.5f32 * (1f32 - num18)], 2f32);
                num35 -= 12f32;
                num36 -= 12f32;
            }
            _ => {}
        }
        if num18 > 0f32 {
            vector4 = crate::proj_draw_cases_a::rotated_by(vector4, (num18 * (PI / 2f32) * sd) as f64);
            num8 *= 1f32 - num18;
            num14 *= 1f32 - num18;
            num15 *= 1f32 - num18;
            let mut num38 = 1f32 - num19;
            num38 *= num18;
            num6 *= 1f32 - num38;
            num6 -= PI / 4f32 * num38 * sd;
            num6 += num38 * num16 * sd;
            if num5 != -1f32 {
                num5 *= crate::proj_draw_cases_a::lerp(1f32, 0.7f32, num18);
            }
            num10 *= crate::proj_draw_cases_a::lerp(1f32, 0.7f32, num18);
        }
        let mut vector5 = add(cen, crate::proj_draw_cases_a::rotated_by([(rectangle[2] as f32 * num37 + num35) * sd, num36], (p.rotation + num6) as f64));
        list.push(vector5);
        let mut num39 = num33;
        let mut num40 = 1;
        while num39 < num34 * num33 {
            if num9 != -1 && num9 == num40 {
                num5 = num10;
            }
            // `proj.oldPos[num39]` (vanilla throws past the trail's length; the kites' cache is long enough).
            let Some(tp) = p.trail.get(num39 as usize) else { return Ok(()) };
            let mut vector6 = tp.pos;
            if vector6[0] == 0f32 && vector6[1] == 0f32 {
                list.push(vector5);
            } else {
                let spinningpoint = [(rectangle[2] as f32 * num37 + num35) * tp.sprite_direction as f32, num36];
                let num41 = tp.rot + num6;
                vector6 = add(vector6, add(vector3, crate::proj_draw_cases_a::rotated_by(spinningpoint, num41 as f64)));
                vector6 = add(vector6, mul(vector4, (num40 + 1) as f32));
                let mut vector7 = sub(vector5, vector6);
                let num42 = length(vector7);
                if num42 > num5 {
                    vector7 = mul(vector7, num5 / num42);
                }
                vector6 = sub(vector5, vector7);
                list.push(vector6);
                vector5 = vector6;
            }
            num39 += num33;
            num40 += 1;
        }
        if flag {
            let value5 = [0f32, 0f32, lw as f32, lh as f32];
            let mut num43 = list.len() as i32 - 2;
            while num43 >= 0 {
                let vector8 = list[num43 as usize];
                let v = sub(list[num43 as usize + 1], vector8);
                let num44 = length(v);
                if !(num44 < 2f32) {
                    let rotation2 = crate::proj_draw_cases_a::to_rotation(v) - PI / 2f32;
                    put(out, value3, value5, sub(vector8, p.screen), cmul(alpha, 109f32 / 255f32), rotation2, origin2, [1f32, num44 / value5[3]], (false, false));
                }
                num43 -= 1;
            }
        }
        let mut num45 = list.len() as i32 - 2;
        while num45 >= 0 {
            let vector9 = list[num45 as usize];
            let vector10 = list[num45 as usize + 1];
            let v2 = sub(vector10, vector9);
            let rotation3 = crate::proj_draw_cases_a::to_rotation(v2) - PI / 2f32 + num2;
            let r2 = [rectangle2[0] as f32, rectangle2[1] as f32, rectangle2[2] as f32, rectangle2[3] as f32];
            put(out, value2, r2, sub(vector10, p.screen), alpha, rotation3, origin3, [p.scale, p.scale], effects);
            rectangle2[0] -= width;
            if rectangle2[0] < 0 {
                let mut num46 = num12;
                if flag2 {
                    num46 -= 1;
                }
                rectangle2[0] = num46 * width;
            }
            num45 -= 1;
        }
    }
    let r = [rectangle[0] as f32, rectangle[1] as f32, rectangle[2] as f32, rectangle[3] as f32];
    put(out, ptex, r, position, alpha, p.rotation + num6, origin, [p.scale, p.scale], effects);
    Ok(())
}

/// `Main.DrawMultisegmentPet(proj)` (Main.cs 37875-37939): 883, 887 (`Glow_275` in the mouse-text pulse), 893; the
/// segments follow `oldPos[i * 10]`.
fn draw_multisegment_pet(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let t = p.proj_type;
    let (value, size) = need!(env, &format!("Images/Projectile_{t}"));
    let texture2d = if t == 887 { Some(need!(env, "Images/Glow_275").0) } else { None };
    let (num, num2) = match t {
        887 => (6, 16f32),
        893 => (8, 20f32),
        _ => (5, 16f32),
    };
    let frames = crate::proj_draw_tables::proj_frames(t);
    let effects = (p.sprite_direction != 1, false);
    let rectangle = crate::proj_draw_cases_a::frame(size, 1, frames, 0, 0);
    let origin = [rectangle[2] as f32 / 2f32, rectangle[3] as f32 / 2f32];
    let cen = center(p);
    let position = sub(cen, p.screen);
    let alpha = get_alpha(p, light(p, env, net_i32(cen[0] / 16f32), net_i32(cen[1] / 16f32)));
    let color = cmul(WHITE, p.mouse_text_color as i32 as f32 / 255f32);
    let mut vector = cen;
    let num3 = 1;
    let num4 = frames - 1;
    let rf = |r: [i32; 4]| [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32];
    for i in 1..num {
        let mut frame_y = num3;
        if i == num - 1 {
            frame_y = num4;
        } else if t == 893 && i != 2 && i != 5 {
            frame_y = 2;
        }
        let value2 = crate::proj_draw_cases_a::frame(size, 1, frames, 0, frame_y);
        let Some(tp) = p.trail.get((i * 10) as usize) else { return Ok(()) };
        let mut vector2 = add(tp.pos, [p.width as f32 / 2f32, p.height as f32 / 2f32]);
        let mut num5 = crate::proj_draw_cases_a::to_rotation(sub(vector, vector2));
        vector2 = sub(vector, crate::proj_draw_cases_a::rotated_by([num2, 0f32], num5 as f64));
        num5 = crate::proj_draw_cases_a::to_rotation(sub(vector, vector2)) + PI / 2f32;
        let position2 = sub(vector2, p.screen);
        let effects2 = (!(vector2[0] < vector[0]), false);
        vector = vector2;
        let c = get_alpha(p, light(p, env, net_i32(vector2[0] / 16f32), net_i32(vector2[1] / 16f32)));
        put(out, value, rf(value2), position2, c, num5, origin, [p.scale, p.scale], effects2);
        if let Some(g) = texture2d {
            put(out, g, rf(value2), position2, get_alpha(p, color), num5, origin, [p.scale, p.scale], effects2);
        }
    }
    put(out, value, rf(rectangle), position, alpha, p.rotation, origin, [p.scale, p.scale], effects);
    if let Some(g) = texture2d {
        put(out, g, rf(rectangle), position, color, p.rotation, origin, [p.scale, p.scale], effects);
    }
    Ok(())
}

/// `Player.Directions`: (direction, gravDir).
fn directions(o: &crate::proj_draw::ProjOwner) -> V {
    [o.direction as f32, o.grav_dir]
}

/// `Player.ApplyItemPositionOffsetFromMount(ref pos)` (Player.cs 52105-52254) from the owner's fields: only mount 54 moves
/// the point.
pub(crate) fn apply_item_position_offset_from_mount(o: &crate::proj_draw::ProjOwner, pos: &mut V) {
    if o.mount_type == -1 {
        return;
    }
    let num = if o.body_frame[2] != 0 { o.body_frame[0] / o.body_frame[2] } else { 0 };
    let mut zero = [0f32, 0f32];
    let flag = o.item_animation > 0;
    let flag2 = !flag && o.held_hold_style > 0;
    if !flag && !flag2 {
        return;
    }
    let flag3 = o.held_use_style == 5;
    let flag4 = o.held_use_style == 2;
    let flag5 = o.held_use_style == 9;
    let flag6 = o.held_fishing_pole;
    let flag7 = o.held_use_style == 14;
    let flag8 = o.held_use_style == 8;
    let flag9 = o.held_type > 0 && o.held_yoyo;
    let flag10 = o.held_use_style == 11;
    let flag11 = o.held_type == 3542;
    let flag12 = o.held_type > 0 && o.held_kite;
    let flag13 = o.held_hold_style == 1;
    let flag14 = o.held_hold_style == 2;
    let flag15 = o.held_hold_style == 5;
    let d = directions(o);
    let dv = |x: f32, y: f32| [x * d[0], y * d[1]];
    if o.mount_type == 54 {
        let z = if flag4 {
            if flag { dv(7f32, -4f32) } else { dv(3f32, 2f32) }
        } else if flag6 {
            dv(-2f32, 0f32)
        } else if flag5 {
            if flag { dv(14f32, -10f32) } else { dv(3f32, 2f32) }
        } else if flag10 {
            if flag { dv(4f32, 0f32) } else { dv(1f32, 0f32) }
        } else if flag8 {
            dv(6f32, 0f32)
        } else if flag7 {
            if flag { dv(-6f32, 6f32) } else { dv(-10f32, 10f32) }
        } else if flag12 {
            dv(4f32, -4f32)
        } else if flag15 {
            dv(6f32, 0f32)
        } else if flag13 && !flag {
            dv(1f32, 4f32)
        } else if flag14 {
            if flag && o.held_type == 186 {
                let cen = [o.position[0] + o.width as f32 / 2f32, o.position[1] + o.height as f32 / 2f32];
                crate::proj_draw_cases_a::rotated_by([-4f32, 0f32], crate::proj_draw_cases_a::to_rotation(sub(*pos, cen)) as f64)
            } else {
                dv(6f32, 0f32)
            }
        } else if flag9 {
            match num {
                2 => dv(10f32, -10f32),
                3 => dv(8f32, 0f32),
                4 => dv(2f32, 2f32),
                _ => [0f32, 0f32],
            }
        } else if flag11 {
            match num {
                2 => dv(-10f32, 0f32),
                3 | 4 => dv(10f32, 0f32),
                _ => [0f32, 0f32],
            }
        } else if flag3 {
            dv(4f32, 0f32)
        } else {
            match num {
                1 => dv(1f32, -1f32),
                2 => dv(4f32, 2f32),
                3 => dv(2f32, 0f32),
                _ => [0f32, 0f32],
            }
        };
        zero = add(zero, z);
    }
    *pos = add(*pos, zero);
}

/// `WorldGen.paintColor(color)` (as `trs_world`'s tile light has it).
fn paint_color(color: i32) -> Rgba {
    let mut white: Rgba = [255, 255, 255, 255];
    let rgb = match color {
        1 | 13 => [255, 0, 0],
        2 | 14 => [255, 127, 0],
        3 | 15 => [255, 255, 0],
        4 | 16 => [127, 255, 0],
        5 | 17 => [0, 255, 0],
        6 | 18 => [0, 255, 127],
        7 | 19 => [0, 255, 255],
        8 | 20 => [0, 127, 255],
        9 | 21 => [0, 0, 255],
        10 | 22 => [127, 0, 255],
        11 | 23 => [255, 0, 255],
        12 | 24 => [255, 0, 127],
        25 => [75, 75, 75],
        26 => [255, 255, 255],
        27 => [175, 175, 175],
        28 => [255, 178, 125],
        29 => [25, 25, 25],
        30 => {
            white[3] = 150;
            [200, 200, 200]
        }
        _ => [255, 255, 255],
    };
    white[0] = rgb[0];
    white[1] = rgb[1];
    white[2] = rgb[2];
    white
}

/// `(byte)f`: truncation to an int, then the low 8 bits.
fn fbyte(v: f32) -> u8 {
    net_i32(v) as u8
}

/// `Main.TryApplyingPlayerStringColor` (Main.cs 36239-36292): the owner's string dye. 27 is `Main.DiscoR/G/B`
/// ([`ProjDraw::disco`]); 29 pulses with `Main.mouseTextColor` and draws three `Main.rand` per call (the draw-time
/// stream, [`ProjDraw::rand`]).
pub(crate) fn try_applying_player_string_color(p: &ProjDraw, player_string_color: i32, mut string_color: Rgba) -> Rgba {
    if player_string_color > 0 {
        string_color = paint_color(player_string_color);
        for c in string_color.iter_mut().take(3) {
            if *c < 75 {
                *c = 75;
            }
        }
        match player_string_color {
            13 => string_color = [20, 20, 20, 255],
            0 | 14 => string_color = [200, 200, 200, 255],
            28 => string_color = [163, 116, 91, 255],
            27 => string_color = [p.disco[0].clamp(0, 255) as u8, p.disco[1].clamp(0, 255) as u8, p.disco[2].clamp(0, 255) as u8, 255],
            30 => string_color = [226, 228, 142, 255],
            _ => {}
        }
        string_color[3] = fbyte(string_color[3] as i32 as f32 * 0.4f32);
        if player_string_color == 29 {
            let mut fresh = trs_world::rng::UnifiedRandom::new(0);
            let mut guard = p.rand.map(|r| r.borrow_mut());
            let r = match guard.as_deref_mut() {
                Some(r) => r,
                None => &mut fresh,
            };
            let mut num = ((p.mouse_text_color as i32 as f64 - 190.0) / 65.0) as f32;
            num += r.next_range(-100, 101) as f32 * 0.005f32;
            num = num.clamp(0f32, 1f32);
            let num2 = 1f32 - num;
            let b = fbyte(184f32 * num + 255f32 * num2);
            let b2 = fbyte(116f32 * num + 184f32 * num2);
            let b3 = fbyte(255f32 * num + 116f32 * num2);
            let b = (b as i32 + r.next_range(-40, 41)) as u8;
            let b2 = (b2 as i32 + r.next_range(-40, 41)) as u8;
            let b3 = (b3 as i32 + r.next_range(-40, 41)) as u8;
            string_color = [b, b2, b3, 0];
        }
    }
    string_color
}

/// `Lighting.GetColor(x, y, oldColor)` through [`ProjEnv::light_old`] (the tile's light times the colour, alpha 255, when
/// the input has none).
fn light_old(p: &ProjDraw, env: &ProjEnv, x: i32, y: i32, old: Rgba) -> Rgba {
    match env.light_old {
        Some(f) => f(x, y, old),
        None => crate::proj_draw_cases_b::light_times(p, env, x, y, old),
    }
}

/// The string's link (28560): the `FishingLine` sheet, `num5` px of it, from `pos`.
fn string_link(out: &mut Vec<Sprite>, p: &ProjDraw, s: (TextureId, (i32, i32)), pos: V, num5: f32, rot: f32, c: Rgba) {
    let (tex, (w, h)) = s;
    let at = sub([pos[0] - p.screen[0] + w as f32 * 0.5f32, pos[1] - p.screen[1] + h as f32 * 0.5f32], [6f32, 0f32]);
    put(out, tex, [0f32, 0f32, w as f32, net_i32(num5) as f32], at, c, rot, [w as f32 * 0.5f32, 0f32], [1f32, 1f32], (false, false));
}

/// 28456-28567: the yoyo string (`aiStyle` 99), from the owner's hand to the yoyo, sagging by the yoyo's speed.
fn yoyo_string(p: &ProjDraw, env: &ProjEnv, mc: V, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let line = need!(env, "Images/FishingLine");
    let player = &p.owner;
    let mut pos = mc;
    pos[1] += player.gfx_off_y;
    apply_item_position_offset_from_mount(player, &mut pos);
    let cen = center(p);
    let mut num = cen[0] - pos[0];
    let mut num2 = cen[1] - pos[1];
    let mut num3;
    let mut flag2 = true;
    let mut flag3 = true;
    if num == 0f32 && num2 == 0f32 {
        flag2 = false;
    } else {
        let mut num4 = hyp(num, num2);
        num4 = 12f32 / num4;
        num *= num4;
        num2 *= num4;
        pos[0] -= num * 0.1f32;
        pos[1] -= num2 * 0.1f32;
        num = p.position[0] + p.width as f32 * 0.5f32 - pos[0];
        num2 = p.position[1] + p.height as f32 * 0.5f32 - pos[1];
    }
    while flag2 {
        let mut num5 = 12f32;
        let mut num6 = hyp(num, num2);
        let num7 = num6;
        if num6.is_nan() || num7.is_nan() {
            flag2 = false;
            continue;
        }
        if num6 < 20f32 {
            num5 = num6 - 8f32;
            flag2 = false;
        }
        num6 = 12f32 / num6;
        num *= num6;
        num2 *= num6;
        if flag3 {
            flag3 = false;
        } else {
            pos[0] += num;
            pos[1] += num2;
        }
        num = p.position[0] + p.width as f32 * 0.5f32 - pos[0];
        num2 = p.position[1] + p.height as f32 * 0.1f32 - pos[1];
        if num7 > 12f32 {
            let mut num8 = 0.3f32;
            let mut num9 = p.velocity[0].abs() + p.velocity[1].abs();
            if num9 > 16f32 {
                num9 = 16f32;
            }
            num9 = 1f32 - num9 / 16f32;
            num8 *= num9;
            num9 = num7 / 80f32;
            if num9 > 1f32 {
                num9 = 1f32;
            }
            num8 *= num9;
            if num8 < 0f32 {
                num8 = 0f32;
            }
            num8 *= num9;
            num8 *= 0.5f32;
            if num2 > 0f32 {
                num2 *= 1f32 + num8;
                num *= 1f32 - num8;
            } else {
                num9 = p.velocity[0].abs() / 3f32;
                if num9 > 1f32 {
                    num9 = 1f32;
                }
                num9 -= 0.5f32;
                num8 *= num9;
                if num8 > 0f32 {
                    num8 *= 2f32;
                }
                num2 *= 1f32 + num8;
                num *= 1f32 - num8;
            }
        }
        num3 = (num2 as f64).atan2(num as f64) as f32 - 1.57f32;
        let mut white = WHITE;
        white[3] = fbyte(white[3] as i32 as f32 * 0.4f32);
        white = try_applying_player_string_color(p, player.string_color, white);
        let num10 = 0.5f32;
        if player.string_color != 29 {
            white = light_old(p, env, net_i32(pos[0]) / 16, net_i32(pos[1] / 16f32), white);
        }
        let c = [fbyte(white[0] as i32 as f32 * num10), fbyte(white[1] as i32 as f32 * num10), fbyte(white[2] as i32 as f32 * num10), fbyte(white[3] as i32 as f32 * num10)];
        string_link(out, p, line, pos, num5, num3, c);
    }
    Ok(())
}

/// `Main.DrawProj_FishingLine` (Main.cs 36294-36527, called at 28905 for a bobber whose owner holds an item with a
/// `holdStyle`): sets `polePosX` / `polePosY` (the bobber block reads them) and draws the line from the pole's tip.
fn fishing_line(p: &ProjDraw, env: &ProjEnv, mut mounted_center: V, pole: &mut V, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let line = need!(env, "Images/FishingLine");
    let the_owner = &p.owner;
    let mut pole_pos_x = mounted_center[0];
    let mut pole_pos_y = mounted_center[1];
    if the_owner.mount_type != -1 {
        if the_owner.mount_type == 52 {
            mounted_center[0] -= (the_owner.direction * 14) as f32;
            mounted_center[1] -= -10f32;
        }
        apply_item_position_offset_from_mount(the_owner, &mut mounted_center);
        pole_pos_x = mounted_center[0];
        pole_pos_y = mounted_center[1];
    }
    pole_pos_y += the_owner.gfx_off_y;
    let ty = the_owner.held_type;
    let mut string_color: Rgba = match ty {
        2294 => [100, 180, 230, 100],
        2295 => [250, 90, 70, 100],
        2293 => [203, 190, 210, 100],
        2421 => [183, 77, 112, 100],
        2422 => [255, 226, 116, 100],
        4325 => [200, 100, 100, 100],
        4442 => [100, 100, 200, 100],
        _ => [200, 200, 200, 100],
    };
    string_color = try_applying_player_string_color(p, the_owner.string_color, string_color);
    let grav_dir = the_owner.grav_dir;
    let pole_tip = match ty {
        2289 => Some((43, 36f32)),
        2291 => Some((43, 34f32)),
        2292 => Some((46, 34f32)),
        2293 => Some((43, 34f32)),
        2294..=2296 => Some((43, 30f32)),
        2421 => Some((47, 36f32)),
        2422 => Some((47, 32f32)),
        4325 | 4442 => Some((44, 32f32)),
        _ => None,
    };
    if let Some((dx, dy)) = pole_tip {
        pole_pos_x += (dx * the_owner.direction) as f32;
        if the_owner.direction < 0 {
            pole_pos_x -= 13f32;
        }
        pole_pos_y -= dy * grav_dir;
    }
    if grav_dir == -1f32 {
        pole_pos_y -= 12f32;
    }
    *pole = [pole_pos_x, pole_pos_y];
    let mut vector = [pole_pos_x, pole_pos_y];
    vector = sub(crate::proj_draw_cases_c::rotated_relative_point(the_owner, add(vector, [8f32, 8f32])), [8f32, 8f32]);
    let mut num = p.position[0] + p.width as f32 * 0.5f32 - vector[0];
    let mut num2 = p.position[1] + p.height as f32 * 0.5f32 - vector[1];
    let mut flag = true;
    if num == 0f32 && num2 == 0f32 {
        flag = false;
    } else {
        let mut num4 = hyp(num, num2);
        num4 = 12f32 / num4;
        num *= num4;
        num2 *= num4;
        vector[0] -= num;
        vector[1] -= num2;
        num = p.position[0] + p.width as f32 * 0.5f32 - vector[0];
        num2 = p.position[1] + p.height as f32 * 0.5f32 - vector[1];
    }
    while flag {
        let mut num5 = 12f32;
        let mut num6 = hyp(num, num2);
        let num7 = num6;
        if num6.is_nan() || num7.is_nan() {
            flag = false;
            continue;
        }
        if num6 < 20f32 {
            num5 = num6 - 8f32;
            flag = false;
        }
        num6 = 12f32 / num6;
        num *= num6;
        num2 *= num6;
        vector[0] += num;
        vector[1] += num2;
        num = p.position[0] + p.width as f32 * 0.5f32 - vector[0];
        num2 = p.position[1] + p.height as f32 * 0.1f32 - vector[1];
        if num7 > 12f32 {
            let mut num8 = 0.3f32;
            let mut num9 = p.velocity[0].abs() + p.velocity[1].abs();
            if num9 > 16f32 {
                num9 = 16f32;
            }
            num9 = 1f32 - num9 / 16f32;
            num8 *= num9;
            num9 = num7 / 80f32;
            if num9 > 1f32 {
                num9 = 1f32;
            }
            num8 *= num9;
            if num8 < 0f32 {
                num8 = 0f32;
            }
            num9 = 1f32 - p.local_ai[0] / 100f32;
            num8 *= num9;
            if num2 > 0f32 {
                num2 *= 1f32 + num8;
                num *= 1f32 - num8;
            } else {
                num9 = p.velocity[0].abs() / 3f32;
                if num9 > 1f32 {
                    num9 = 1f32;
                }
                num9 -= 0.5f32;
                num8 *= num9;
                if num8 > 0f32 {
                    num8 *= 2f32;
                }
                num2 *= 1f32 + num8;
                num *= 1f32 - num8;
            }
        }
        let num3 = (num2 as f64).atan2(num as f64) as f32 - 1.57f32;
        let mut color = light_old(p, env, net_i32(vector[0]) / 16, net_i32(vector[1] / 16f32), string_color);
        if the_owner.string_color == 29 {
            color = string_color;
        }
        string_link(out, p, line, vector, num5, num3, color);
    }
    Ok(())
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
        // 29591: the type list (383's draw writes `localAI[1]`, `localAI[2]`: `ProjEnv::draw_local_ai`).
        _ if chain_group_sheets(t).is_some() => chain_group(p, env, mc, out)?,
        // 29747 (7d5b): the plain hook, `Chain` every 12 px from the projectile to the owner.
        _ if p.ai_style == 7 => {
            let s = need!(env, "Images/Chain");
            hook_links(p, env, mc, 25f32, Some(12f32), None, false, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 29778, 30004 (7d5b): 262 and 271, the same from a point 4 px behind (or ahead of) the centre.
        262 | 271 => {
            let s = need!(env, if t == 262 { "Images/Chain22" } else { "Images/Chain18" });
            let (start, _) = velocity_start(p);
            links_from(p, env, mc, start, 25f32, 12f32, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 29825 (7d5b): 273; held by a display doll it starts from the arm and stops at 10.
        273 => {
            let s = need!(env, "Images/Chain23");
            let flag = p.preview_display_doll || p.owner.display_doll;
            let target = if flag { p.owner.arm_position } else { mc };
            let (start, _) = velocity_start(p);
            let stop = if flag { 10f32 } else { 25f32 };
            links_from(p, env, target, start, stop, 12f32, |v, r, c, o| link(o, p, s, v, r, c), out);
        }
        // 29885 (7d5b).
        481 => chain_481(p, env, mc, out)?,
        // 30051 (7d5b, 2026-12-11): 23's aiStyle 13 chain; its copy of `localAI[1..2]` is `ProjEnv::draw_local_ai`.
        23 => chain_23(p, env, mc, out)?,
        // 30154 (7d5b): `DrawProj_FlailChains`.
        _ if p.ai_style == 15 => flail_chains(p, env, out)?,
        _ => {}
    }
    Ok(())
}

/// 29778-29789 and the like: the point 4 px behind (`ai[0]` 0) or ahead of the centre along the velocity.
fn velocity_start(p: &ProjDraw) -> (V, f32) {
    let c = center(p);
    let (mut x, mut y) = (c[0], c[1]);
    let (vx, vy) = (p.velocity[0], p.velocity[1]);
    let mut n = hyp(vx, vy);
    n = 4f32 / n;
    if p.ai[0] == 0f32 {
        x -= vx * n;
        y -= vy * n;
    } else {
        x += vx * n;
        y += vy * n;
    }
    ([x, y], n)
}

/// The link loop of 262, 273 and 271 from `start` toward `target`: stops under `stop` px (or on NaN), steps of `step`.
fn links_from(p: &ProjDraw, env: &ProjEnv, target: V, start: V, stop: f32, step: f32, mut draw: impl FnMut(V, f32, Rgba, &mut Vec<Sprite>), out: &mut Vec<Sprite>) {
    let mut v = start;
    let mut x = target[0] - v[0];
    let mut y = target[1] - v[1];
    let rotation = atan2_157(y, x);
    let mut flag = true;
    while flag {
        let mut n = hyp(x, y);
        if n < stop {
            flag = false;
            continue;
        }
        if n.is_nan() {
            flag = false;
            continue;
        }
        n = step / n;
        x *= n;
        y *= n;
        v[0] += x;
        v[1] += y;
        x = target[0] - v[0];
        y = target[1] - v[1];
        let c = chain_light(p, env, v);
        draw(v, rotation, c, out);
    }
}

/// 30051 (7d5b, Main.cs 30051-30145), the `aiStyle` 13 case that only 23 reaches here (262, 271, 273 and 481 take their own
/// cases first). The start is `position + (8, 2)` moved 40 px along the velocity (behind it for `ai[0]` 0); the client's copy
/// of `localAI[1..2]` (`ProjEnv::draw_local_ai`, the user's decision of 2026-12-11) is averaged with the velocity each drawn
/// frame, and the links more than 12 px from the owner bend toward it. The owner's centre moves up to 20 px toward the start
/// (vanilla's `mountedCenter`, a local copy here; it only feeds the owner-light colour, which 23 does not use). The loop's
/// `x10`/`num144` carry the bent vector into the next step, as vanilla's do.
fn chain_23(p: &ProjDraw, env: &ProjEnv, mc0: V, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let s = need!(env, "Images/Chain");
    let mut mc = mc0;
    let (vx, vy) = (p.velocity[0], p.velocity[1]);
    let (mut x10, mut num144) = (vx, vy);
    if x10 == 0f32 && num144 == 0f32 {
        num144 = 0.0001f32;
    }
    let num145 = hyp(x10, num144);
    let num145 = 40f32 / num145;
    let mut vec31 = [p.position[0] + 8f32, p.position[1] + 2f32];
    if p.ai[0] == 0f32 {
        vec31[0] -= vx * num145;
        vec31[1] -= vy * num145;
    } else {
        vec31[0] += vx * num145;
        vec31[1] += vy * num145;
    }
    // 30064-30071 (ai[0] 0 averages toward -v with /2, else with 4 * copy + v with /5).
    let mut lai = env.draw_local_ai.map_or([p.local_ai[1], p.local_ai[2]], |c| c.get());
    if p.ai[0] == 0f32 {
        lai[0] = (0f32 - vx + lai[0]) / 2f32;
        lai[1] = (0f32 - vy + lai[1]) / 2f32;
    } else {
        lai[0] = (vx + lai[0] * 4f32) / 5f32;
        lai[1] = (vy + lai[1] * 4f32) / 5f32;
    }
    if let Some(c) = env.draw_local_ai {
        c.set(lai);
    }
    // 30079-30098: the owner's centre moves up to 20 px toward the start, then the start is pulled 6 px toward it.
    let v32 = sub(vec31, mc);
    if length(v32) > 20f32 {
        let d = mul(normalize(v32), 20f32);
        mc = add(mc, d);
    }
    x10 = mc[0] - vec31[0];
    num144 = mc[1] - vec31[1];
    let num146 = 12f32 / hyp(x10, num144);
    x10 *= num146;
    num144 *= num146;
    vec31[0] -= x10 / 2f32;
    vec31[1] -= num144 / 2f32;
    x10 = mc[0] - vec31[0];
    num144 = mc[1] - vec31[1];
    let mut rotation22 = atan2_157(num144, x10);
    let mut flag = true;
    while flag {
        let num147 = hyp(x10, num144);
        if num147 < 25f32 {
            flag = false;
            continue;
        }
        if num147.is_nan() {
            flag = false;
            continue;
        }
        let num148 = num147;
        let num147 = 12f32 / num147;
        x10 *= num147;
        num144 *= num147;
        vec31[0] += x10;
        vec31[1] += num144;
        x10 = mc[0] - vec31[0];
        num144 = mc[1] - vec31[1];
        if num148 > 12f32 {
            let mut num149 = num148 / 1000f32;
            if num149 as f64 > 0.5 {
                num149 = 0.5f32;
            }
            let v33 = sub(mc, vec31);
            let num150 = length(v33);
            let v33 = mul(normalize(v33), num150);
            let v34 = mul(normalize(lai), num150);
            x10 = v33[0] * (1f32 - num149) + v34[0] * num149;
            num144 = v33[1] * (1f32 - num149) + v34[1] * num149;
            rotation22 = atan2_157(num144, x10);
        }
        let c = chain_light(p, env, vec31);
        link(out, p, s, vec31, rotation22, c);
    }
    Ok(())
}

/// 29885-30003: 481 (`Chain40`, links at 0.85 scale and spacing; the links bend with the owner's velocity).
fn chain_481(p: &ProjDraw, env: &ProjEnv, mc: V, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (tex, (w, h)) = need!(env, "Images/Chain40");
    let flag = p.preview_display_doll || p.owner.display_doll;
    let vector29 = if flag { p.owner.arm_position } else { mc };
    let (mut origin6, _) = velocity_start(p);
    let mut x7 = vector29[0] - origin6[0];
    let mut y7 = vector29[1] - origin6[1];
    let rotation20 = atan2_157(y7, x7);
    let num132 = h as f32 * 1.5f32;
    let num133 = if flag { 3 } else { 999 };
    let mut num134 = 0;
    let vel = p.owner.velocity;
    let cen = center(p);
    let mut flag26 = true;
    while flag26 {
        num134 += 1;
        let num135 = 0.85f32;
        let mut num136 = hyp(origin6[0] - mc[0], origin6[1] - mc[1]);
        let num137 = num136;
        if num133 > 0 && num134 > num133 {
            flag26 = false;
            continue;
        }
        if num133 <= 0 && num136 < num132 {
            flag26 = false;
            continue;
        }
        if num136.is_nan() || (x7 == 0f32 && y7 == 0f32) {
            flag26 = false;
            continue;
        }
        num136 = h as f32 * num135 / num136;
        x7 *= num136;
        y7 *= num136;
        origin6[0] += x7;
        origin6[1] += y7;
        x7 = vector29[0] - origin6[0];
        y7 = vector29[1] - origin6[1];
        if num137 > (h * 2) as f32 {
            for n in 0..2 {
                let mut num138 = 0.75f32;
                let mut num139 = if n != 0 { vel[1].abs() } else { vel[0].abs() };
                if num139 > 10f32 {
                    num139 = 10f32;
                }
                num139 /= 10f32;
                num138 *= num139;
                num139 = num137 / 80f32;
                if num139 > 1f32 {
                    num139 = 1f32;
                }
                num138 *= num139;
                if num138 < 0f32 {
                    num138 = 0f32;
                }
                if num138.is_nan() {
                    continue;
                }
                if n == 0 {
                    if vel[0] < 0f32 && cen[0] < mc[0] {
                        y7 *= 1f32 - num138;
                    }
                    if vel[0] > 0f32 && cen[0] > mc[0] {
                        y7 *= 1f32 - num138;
                    }
                } else {
                    if vel[1] < 0f32 && cen[1] < mc[1] {
                        x7 *= 1f32 - num138;
                    }
                    if vel[1] > 0f32 && cen[1] > mc[1] {
                        x7 *= 1f32 - num138;
                    }
                }
            }
        }
        let c = chain_light(p, env, origin6);
        put(out, tex, [0f32, 0f32, w as f32, h as f32], [origin6[0] - p.screen[0], origin6[1] - p.screen[1]], c, rotation20, [w as f32 * 0.5f32, h as f32 * 0.5f32], [num135, num135], (false, false));
    }
    Ok(())
}

/// `Vector2.SafeNormalize(Vector2.Zero)` (Utils.cs 1936: zero or NaN gives zero).
fn safe_normalize_nan(v: V) -> V {
    if (v[0] == 0f32 && v[1] == 0f32) || v[0].is_nan() || v[1].is_nan() {
        return [0f32, 0f32];
    }
    normalize(v)
}

/// 30154-30157: `DrawProj_FlailChains` (Main.cs 36072-36161): the chain of a flail, drawn from the centre toward the
/// owner's arm in steps of one link (`spriteBatch.Draw` with the full sheet, or the 757's six-frame sheet).
fn flail_chains(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let t = p.proj_type;
    let arm = p.owner.arm_position;
    let mut num = 0f32;
    let name = match t {
        25 => "Images/Chain2",
        35 => "Images/Chain6",
        63 => "Images/Chain7",
        154 => "Images/Chain13",
        247 => "Images/Chain19",
        757 => "Images/Extra_99",
        947 => "Images/Chain41",
        948 => "Images/Chain43",
        _ => "Images/Chain3",
    };
    let mut val = need!(env, name);
    let (vw, vh) = val.1;
    let mut source: Option<[i32; 4]> = None;
    if t == 757 {
        source = Some(crate::proj_draw_cases_a::frame((vw, vh), 1, 6, 0, 0));
        num = -2f32;
    }
    let origin = match source {
        Some(r) => div2(size_of_i(r)),
        None => [vw as f32 / 2f32, vh as f32 / 2f32],
    };
    let mut cen = center(p);
    // `armPosition.MoveTowards(center, 4f) - center`.
    let toward = sub(cen, arm);
    let moved = if length(toward) < 4f32 { cen } else { add(arm, mul(safe_normalize_nan(toward), 4f32)) };
    let v = sub(moved, cen);
    let vector = safe_normalize_nan(v);
    let num2 = (match source { Some(r) => r[3], None => vh }) as f32 + num;
    let rotation = (vector[1] as f64).atan2(vector[0] as f64) as f32 + PI / 2f32;
    let mut num3 = 0;
    let mut num4 = length(v) + num2 / 2f32;
    let mut num5 = 0;
    while num4 > 0f32 {
        let mut color = light(p, env, net_i32(cen[0]) / 16, net_i32(cen[1] / 16f32));
        match t {
            757 => source = Some(crate::proj_draw_cases_a::frame((vw, vh), 1, 6, 0, num3 % 6)),
            948 => {
                if num5 >= 6 {
                    val = need!(env, "Images/Chain41");
                } else if num5 >= 4 {
                    val = need!(env, "Images/Chain42");
                    let b = 140u8;
                    color[0] = color[0].max(b);
                    color[1] = color[1].max(b);
                    color[2] = color[2].max(b);
                } else {
                    color = WHITE;
                }
                num5 += 1;
            }
            _ => {}
        }
        let src = match source {
            Some(r) => rf(r),
            None => [0f32, 0f32, val.1 .0 as f32, val.1 .1 as f32],
        };
        put(out, val.0, src, sub(cen, p.screen), color, rotation, origin, [1f32, 1f32], (false, false));
        cen = add(cen, mul(vector, num2));
        num3 += 1;
        num4 -= num2;
        if !(num2 > 0f32) {
            break;
        }
    }
    Ok(())
}

fn size_of_i(r: [i32; 4]) -> V {
    [r[2] as f32, r[3] as f32]
}

fn div2(v: V) -> V {
    [v[0] / 2f32, v[1] / 2f32]
}

/// 30646-30697 (7d5b): 221's trail, nine copies of the body drawn back along the velocity, fading by tenths.
pub fn trail_221(p: &ProjDraw, ctx: &crate::proj_draw_cases_a::Ctx, out: &mut Vec<Sprite>) {
    let (_, th) = ctx.tex_size;
    for n in 1..10 {
        let num157 = p.velocity[0] * n as f32 * 0.5f32;
        let num158 = p.velocity[1] * n as f32 * 0.5f32;
        let mut alpha = get_alpha(p, ctx.projectile_color);
        let num159 = match n {
            1 => 0.9f32,
            2 => 0.8f32,
            3 => 0.7f32,
            4 => 0.6f32,
            5 => 0.5f32,
            6 => 0.4f32,
            7 => 0.3f32,
            8 => 0.2f32,
            _ => 0.1f32,
        };
        for c in alpha.iter_mut() {
            *c = (*c as i32 as f32 * num159) as u8;
        }
        let num160 = th / crate::proj_draw_tables::proj_frames(p.proj_type);
        let y10 = num160 * p.frame;
        let pos = [
            p.position[0] - p.screen[0] + ctx.num153 + ctx.num152 as f32 - num157,
            p.position[1] - p.screen[1] + (p.height / 2) as f32 + p.gfx_offset_y - num158,
        ];
        let src = [0f32, y10 as f32, ctx.tex_size.0 as f32, num160 as f32];
        put(out, ctx.tex, src, pos, alpha, p.rotation, [ctx.num153, (p.height / 2 + ctx.num151) as f32], [p.scale, p.scale], (ctx.flip, false));
    }
}

/// Whether the draw of this type writes `localAI[1..2]` ([`ProjEnv::draw_local_ai`]): 383 (29678-29690).
pub fn writes_draw_local_ai(t: i32) -> bool {
    t == 383 || t == 23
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
    let mut rotation16 = atan2_157(vector21[1], vector21[0]);
    let mut flag22 = true;
    if center2[0].is_nan() && center2[1].is_nan() {
        flag22 = false;
    }
    if vector21[0].is_nan() && vector21[1].is_nan() {
        flag22 = false;
    }
    // 29678-29690: 383 writes `localAI[1]`, `localAI[2]` (the client's copy, `ProjEnv::draw_local_ai`).
    let mut lai = env.draw_local_ai.map_or([p.local_ai[1], p.local_ai[2]], |c| c.get());
    if t == 383 {
        if p.ai[0] == 0f32 {
            lai[0] = (0f32 - p.velocity[0] + lai[0]) / 2f32;
            lai[1] = (0f32 - p.velocity[1] + lai[1]) / 2f32;
        } else {
            lai[0] = (p.velocity[0] + lai[0] * 4f32) / 5f32;
            lai[1] = (p.velocity[1] + lai[1] * 4f32) / 5f32;
        }
        if let Some(c) = env.draw_local_ai {
            c.set(lai);
        }
    }
    while flag22 {
        if length(vector21) < num115 + 1f32 {
            flag22 = false;
            continue;
        }
        let mut vector22 = normalize(vector21);
        if t == 383 {
            let num120 = length(vector21);
            if num120 > 12f32 {
                let mut num121 = num120 / 1000f32;
                if num121 as f64 > 0.4 {
                    num121 = 0.4f32;
                }
                let vector23 = normalize(sub(mc, center2));
                let vector24 = normalize(lai);
                vector22[0] = vector23[0] * (1f32 - num121) + vector24[0] * num121;
                vector22[1] = vector23[1] * (1f32 - num121) + vector24[1] * num121;
                rotation16 = atan2_157(vector22[1], vector22[0]);
            }
            if vector22[0].is_nan() || vector22[1].is_nan() {
                // A zero `localAI[1..2]` (a projectile that never moved) makes the step NaN: vanilla's loop would never
                // end there (`NaN < num115 + 1` is false); the port stops instead of hanging.
                break;
            }
        }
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

    /// 7d5a follow-up: 383's draw writes `localAI[1..2]` into the client's copy (`ProjEnv::draw_local_ai`) and the next
    /// draw reads it: `ai[0]` 0 halves toward `-velocity`, otherwise a fifth toward `velocity`.
    #[test]
    fn anchor_383_keeps_its_draw_local_ai() {
        let lookup = |name: &str| (name == "Images/Chain34").then_some((TextureId(7), (10, 14)));
        let cell = std::cell::Cell::new([0f32, 0f32]);
        let env = ProjEnv { sheet: &lookup, draw_local_ai: Some(&cell), ..NO_ENV };
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(383, 3), TextureId(1), (18, 18), &Sheets::default(), &env, &mut out), Route::Generic);
        assert_eq!(cell.get(), [-1.5f32, 0.75f32]);
        assert!(!out.is_empty());
        let first = out.clone();
        out.clear();
        draw_env(&base(383, 3), TextureId(1), (18, 18), &Sheets::default(), &env, &mut out);
        assert_eq!(cell.get(), [-2.25f32, 1.125f32]);
        let mut back = base(383, 3);
        back.ai[0] = 1f32;
        out.clear();
        draw_env(&back, TextureId(1), (18, 18), &Sheets::default(), &env, &mut out);
        assert_eq!(cell.get(), [(3f32 + -2.25f32 * 4f32) / 5f32, (-1.5f32 + 1.125f32 * 4f32) / 5f32]);
        // Without a copy the row's own values are read and nothing is kept: the same draw as the first.
        let mut out2 = Vec::new();
        draw_env(&base(383, 3), TextureId(1), (18, 18), &Sheets::default(), &ProjEnv { sheet: &lookup, ..NO_ENV }, &mut out2);
        assert_eq!(out2.len(), first.len());
        assert!(out2.iter().zip(&first).all(|(a, b)| a.dst == b.dst && a.rot == b.rot));
    }

    /// 7d5a, the chain 28905-30154: a hook with a ported member draws (its `aiStyle` 7 member at 29747 is not reached);
    /// The plain `aiStyle` 7 hooks are drawn since 7d5b.
    #[test]
    fn hook_chains() {
        assert_eq!(route(&base(32, 7)), Route::Generic);
        assert_eq!(route(&base(230, 7)), Route::Generic);
        assert_eq!(route(&base(383, 3)), Route::Generic);
        assert_eq!(route(&base(13, 7)), Route::Generic);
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

    /// 7d5b: 262 and the flails are drawn; 23's aiStyle 13 case (30051) is drawn since 2026-12-11 (its copy of `localAI[1..2]`).
    #[test]
    fn seven_d5b_cases() {
        assert_eq!(route(&base(23, 13)), Route::Generic);
        assert_eq!(route(&base(262, 13)), Route::Generic);
        assert_eq!(route(&base(481, 13)), Route::Generic);
        assert_eq!(route(&base(948, 15)), Route::Generic);
        assert_eq!(route(&base(221, 41)), Route::Generic);
        // 262: links of 12 px from the point 4 px behind the centre (209, 30) toward the owner while >= 25 px away.
        let lookup = |name: &str| (name == "Images/Chain22").then_some((TextureId(7), (8, 16)));
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(262, 13), TextureId(1), (18, 18), &Sheets::default(), &env, &mut out), Route::Generic);
        let links: Vec<_> = out.iter().filter(|s| s.texture == TextureId(7)).collect();
        assert!(links.len() > 10 && links.iter().all(|s| s.src == [0f32, 0f32, 8f32, 16f32]));
        // A flail (25) draws one chain sheet per link from the centre toward the arm, each `height` apart.
        let lookup = |name: &str| (name == "Images/Chain2").then_some((TextureId(9), (10, 20)));
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        let mut p = base(25, 15);
        p.owner.arm_position = [10f32, 21f32];
        let mut out = Vec::new();
        assert_eq!(draw_env(&p, TextureId(1), (18, 18), &Sheets::default(), &env, &mut out), Route::Generic);
        let chain: Vec<_> = out.iter().filter(|s| s.texture == TextureId(9)).collect();
        assert!(chain.len() > 5);
        assert_eq!(chain[0].origin, [5f32, 10f32]);
        // 948's links fade in: the first four are white, then `Chain42` (lit to at least 140), then `Chain41`.
        let lookup = |name: &str| match name {
            "Images/Chain43" => Some((TextureId(43), (10, 12))),
            "Images/Chain42" => Some((TextureId(42), (10, 12))),
            "Images/Chain41" => Some((TextureId(41), (10, 12))),
            _ => None,
        };
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        let mut p = base(948, 15);
        p.light = [10, 20, 30, 255];
        p.owner.arm_position = [10f32, 21f32];
        let mut out = Vec::new();
        draw_env(&p, TextureId(1), (18, 18), &Sheets::default(), &env, &mut out);
        let ids: Vec<u32> = out.iter().map(|s| s.texture.0 as u32).collect();
        assert_eq!(&ids[..8], &[43, 43, 43, 43, 42, 42, 41, 41]);
        assert_eq!(out[4].color, [140f32 / 255f32, 140f32 / 255f32, 140f32 / 255f32, 1f32]);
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

    /// 7d5a: the string dyes (`TryApplyingPlayerStringColor`) and the mount 54 offset.
    #[test]
    fn string_colour_and_mount_offset() {
        let p = base(534, 99);
        // No dye: the colour as given; a red dye (1): paint colour red raised to 75, alpha * 0.4.
        assert_eq!(try_applying_player_string_color(&p, 0, [1, 2, 3, 4]), [1, 2, 3, 4]);
        assert_eq!(try_applying_player_string_color(&p, 1, [1, 2, 3, 4]), [255, 75, 75, 102]);
        assert_eq!(try_applying_player_string_color(&p, 13, WHITE), [20, 20, 20, 102]);
        assert_eq!(try_applying_player_string_color(&p, 27, WHITE), [255, 0, 0, 102]);
        // 29 draws three times from the draw stream and has alpha 0.
        let rand = RefCell::new(trs_world::rng::UnifiedRandom::new(3));
        let c = try_applying_player_string_color(&ProjDraw { rand: Some(&rand), ..p }, 29, WHITE);
        assert_eq!(c[3], 0);
        // A yoyo held on mount 54 at body frame 2: (10, -10) * (direction, gravDir).
        let o = crate::proj_draw::ProjOwner { mount_type: 54, held_type: 3278, held_yoyo: true, held_hold_style: 0, item_animation: 5, body_frame: [112, 40, 56], direction: -1, ..crate::proj_draw::ProjOwner::default() };
        let mut pos = [100f32, 100f32];
        apply_item_position_offset_from_mount(&o, &mut pos);
        assert_eq!(pos, [90f32, 90f32]);
        // No mount: unchanged.
        let mut pos = [100f32, 100f32];
        apply_item_position_offset_from_mount(&crate::proj_draw::ProjOwner::default(), &mut pos);
        assert_eq!(pos, [100f32, 100f32]);
    }

    /// 7d5a: the kites (160) and the multisegment pets (174) draw and return; the whips (165) too since the follow-up.
    #[test]
    fn kites_pets_and_whips() {
        assert_eq!(route(&base(766, 160)), Route::Generic);
        assert_eq!(route(&base(883, 174)), Route::Generic);
        assert_eq!(route(&base(841, 165)), Route::Generic);
        assert_eq!(kite_tail(771), 104);
        assert_eq!(kite_tail(766), 103);
        // A pet without its trail draws nothing past the first segment's lookup.
        let lookup = |name: &str| (name == "Images/Projectile_883").then_some((TextureId(9), (20, 100)));
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(883, 174), TextureId(9), (20, 100), &Sheets::default(), &env, &mut out), Route::Generic);
        assert!(out.is_empty());
    }

    /// 7d5a batch 4: 229 draws nothing; 1117 draws, 1091 too since the follow-up (the lightning seed flags); 917, 927 (since the follow-up)
    /// draw; the vertex-strip types stay routed.
    #[test]
    fn singles_and_routes() {
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(229, 0), TextureId(1), (10, 10), &Sheets::default(), &NO_ENV, &mut out), Route::Generic);
        assert!(out.is_empty());
        assert_eq!(route(&base(1117, 0)), Route::Generic);
        assert_eq!(route(&base(1091, 0)), Route::Generic);
        // `GetLightningColor`: 1091 turns green only with both seed flags.
        let both = ProjEnv { more_lightning_seed: true, no_lightning_seed: true, ..NO_ENV };
        let one = ProjEnv { more_lightning_seed: true, ..NO_ENV };
        assert_eq!(get_lightning_color(1091, &both), [80, 220, 80, 255]);
        assert_eq!(get_lightning_color(1091, &one), [80, 220, 220, 255]);
        assert_eq!(get_lightning_color(1117, &both), [60, 120, 255, 255]);
        assert_eq!(route(&base(917, 0)), Route::Generic);
        assert_eq!(route(&base(927, 0)), Route::Generic);
        // 16's strip (28709) is ported (7g4 s5): the dispatch goes on to the sprites, so the route is generic.
        assert_eq!(route(&base(16, 9)), Route::Generic);
        // 888 (the twins pet): two copies, the second 18 frames on.
        let lookup = |name: &str| (name == "Images/Projectile_888").then_some((TextureId(9), (36, 36 * 36)));
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(888, 0), TextureId(9), (36, 36 * 36), &Sheets::default(), &env, &mut out), Route::Generic);
        assert_eq!(out.len(), 2);
        assert_eq!(out[1].src[1] - out[0].src[1], 18f32 * out[0].src[3]);
    }
}
