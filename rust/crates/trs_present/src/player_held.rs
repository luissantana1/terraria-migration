//! `DrawPlayer_27_HeldItem` (PlayerDrawLayers.cs 3148-3587), plan 69 7e6-a: the held item layer, as a literal port.
//!
//! The layer runs three times in the list (`WeaponDrawOrder` BehindBackArm, BehindFrontArm, OverFrontArm; `player_layer_table.rs`);
//! each call draws only when the state's `weaponDrawOrder` is its own. The item is `PlayerDrawSet.heldItem`, the visual item
//! (`lastVisualizedSelectedItem`): its fields are the snapshot's `held_*`/`visual_*` values (snapshot v26).
//!
//! The helpers `Item.GetAlpha` (generated arms in `player_held_alpha.rs`), `Item.GetColor`, `ItemSlot.GetItemLight` and the
//! stealth colour are ported here; `Main.DrawPlayerItemPos` and `Item.staff` are generated in `player_held_table.rs`.
//!
//! A projectile in his hands (`SelectedDrawnProjectile`) is the caller's, at `projectile_draw_position`. The item 5629 uses `Extra_285` as its sheet.

use super::player_body::{named_tex, BodyDraw, BodyEnv};
use super::player_colour::{multiply, Rgba, WHITE};
use super::player_drawset::WeaponDrawOrder;
use super::player_held_alpha::item_alpha_arm;
use super::player_held_table::{draw_player_item_pos, is_staff};
use super::player_quad::DrawData;
use crate::npc_draw::{clerp as clerp_arr, item_draw_frame, remap, wrapped_lerp};

/// `ItemID.Sets.BossBag` (ItemID.cs 1215).
pub(crate) const BOSS_BAG: [i32; 21] = [
    3318, 3319, 3320, 3321, 3322, 3323, 3324, 3325, 3326, 3327, 3328, 3329, 3330, 3331, 3332, 3860, 3861, 3862, 4782, 4957, 5111,
];
/// `ItemID.Sets.ItemIconPulse` (ItemID.cs 1106).
const ITEM_ICON_PULSE: [i32; 12] = [520, 521, 575, 549, 548, 547, 3456, 3457, 3458, 3459, 3580, 3581];

/// `Color.Lerp(a, b, amount)` on the port's colour type (the shared arithmetic of `npc_draw::clerp`).
fn clerp(a: Rgba, b: Rgba, amount: f32) -> Rgba {
    let r = clerp_arr([a.r, a.g, a.b, a.a], [b.r, b.g, b.b, b.a], amount);
    Rgba { r: r[0], g: r[1], b: r[2], a: r[3] }
}

fn c_i(r: i32, g: i32, b: i32, a: i32) -> Rgba {
    Rgba { r: r.clamp(0, 255) as u8, g: g.clamp(0, 255) as u8, b: b.clamp(0, 255) as u8, a: a.clamp(0, 255) as u8 }
}

/// `Item.MultiplyRGBA` (the `Color` product of two colours, per channel `a * b / 255`).
fn multiply_rgba(a: Rgba, b: Rgba) -> Rgba {
    let m = |x: u8, y: u8| ((i32::from(x) * i32::from(y)) as f32 / 255f32) as u8;
    Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }
}

/// `Item.GetAlpha(newColor)` (Item.cs 49181-49353) for the item `t` with `alpha` (the item's `alpha` field).
pub fn item_get_alpha(t: i32, n: Rgba, alpha: i32, g_fade: u8, disco: [i32; 3]) -> Rgba {
    if BOSS_BAG.contains(&t) {
        return clerp(n, WHITE, 0.4f32);
    }
    if let Some(c) = item_alpha_arm(t, n, alpha, g_fade) {
        return c;
    }
    match t {
        // The type switch (`color = type switch`): the fallback 255,150,150,200 for 4354 and the others.
        4354 | 4377 | 4378 | 4389 | 5127 | 5128 => {
            let color = match t {
                4377 => Rgba { r: 50, g: 255, b: 50, a: 200 },
                4378 => Rgba { r: 50, g: 200, b: 255, a: 255 },
                4389 => Rgba { r: 255, g: 50, b: 125, a: 200 },
                5127 => Rgba { r: 150, g: 50, b: 250, a: 200 },
                5128 => c_i(disco[0], disco[1], disco[2], 200),
                _ => Rgba { r: 255, g: 150, b: 150, a: 200 },
            };
            Rgba {
                r: color.r.max(n.r),
                g: color.g.max(n.g),
                b: color.b.max(n.b),
                a: color.a.max(n.a),
            }
        }
        // default: the alpha as a fraction, each channel truncated, and A = newColor.A - alpha clamped.
        _ => {
            let num = (255 - alpha) as f32 / 255f32;
            let r = (i32::from(n.r) as f32 * num) as i32;
            let g = (i32::from(n.g) as f32 * num) as i32;
            let b = (i32::from(n.b) as f32 * num) as i32;
            let a = (i32::from(n.a) - alpha).clamp(0, 255);
            c_i(r, g, b, a)
        }
    }
}

/// `Item.GetColor(newColor)` (Item.cs 49355): the item's `color` with the light, each channel clamped.
pub fn item_get_color(color: Rgba, n: Rgba) -> Rgba {
    c_i(
        i32::from(color.r) - (255 - i32::from(n.r)),
        i32::from(color.g) - (255 - i32::from(n.g)),
        i32::from(color.b) - (255 - i32::from(n.b)),
        i32::from(color.a) - (255 - i32::from(n.a)),
    )
}

/// `ItemSlot.GetItemLight(ref currentColor, ref scale, type, outInTheWorld, lightScalar)` (UI/ItemSlot.cs 3785-3826).
/// `ess` is `Main.essScale`, `disco` is `Main.DiscoR/G/B`.
pub fn item_get_light(current: Rgba, scale: &mut f32, t: i32, light_scalar: f32, ess: f32, disco: [i32; 3]) -> Rgba {
    let mut c = current;
    if matches!(t, 662 | 663 | 5444 | 5450 | 5643) {
        c = Rgba { r: disco[0] as u8, g: disco[1] as u8, b: disco[2] as u8, a: 255 };
        c = multiply(c, light_scalar);
    }
    if t == 5128 {
        c = Rgba { r: disco[0] as u8, g: disco[1] as u8, b: disco[2] as u8, a: 255 };
        c = multiply(c, light_scalar);
    } else if ITEM_ICON_PULSE.contains(&t) {
        *scale = ess;
        c = multiply(c, *scale);
        c = multiply(c, light_scalar);
    } else if matches!(t, 58 | 184 | 4143) {
        *scale = ess * 0.25f32 + 0.75f32;
        c = multiply(c, *scale);
        c = multiply(c, light_scalar);
    }
    c
}

/// `DrawPlayer_27_HeldItem_ApplyStealthToColor` (PlayerDrawLayers.cs 3195-3217): the shroomite and vortex stealth colours.
fn apply_stealth(b: &BodyDraw, ranged: bool, flag: bool, flag2: bool, shroomite: bool, vortex: bool, color: &mut Rgba) {
    let f1 = flag && ranged;
    let f2 = !flag && flag2;
    if shroomite && (f1 || f2) {
        let mut num = b.player_stealth;
        if num < 0.03f32 {
            num = 0.03f32;
        }
        let num2 = (1f32 + num * 10f32) / 11f32;
        *color = Rgba {
            r: ((color.r as f32) * num) as u8,
            g: ((color.g as f32) * num) as u8,
            b: ((color.b as f32) * num2) as u8,
            a: ((color.a as f32) * num) as u8,
        };
    }
    if vortex && (f1 || f2) {
        let mut num3 = b.player_stealth;
        if num3 < 0.03f32 {
            num3 = 0.03f32;
        }
        // Color.MultiplyRGBA(new Color(Vector4.Lerp(One, (0, 0.12, 0.16, 0), 1 - num3))).
        let t = 1f32 - num3;
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let v = [lerp(1f32, 0f32), lerp(1f32, 0.12f32), lerp(1f32, 0.16f32), lerp(1f32, 0f32)];
        let to_b = |x: f32| (x.clamp(0f32, 1f32) * 255f32) as u8;
        *color = multiply_rgba(*color, Rgba { r: to_b(v[0]), g: to_b(v[1]), b: to_b(v[2]), a: to_b(v[3]) });
    }
}

/// `itemEffect` (PlayerDrawSet.cs 1698-1726): 0 none, 1 flip horizontally, 2 flip vertically, 3 both.
fn item_effect(b: &BodyDraw) -> u8 {
    if b.grav_dir == 1f32 {
        if b.direction == 1 { 0 } else { 1 }
    } else if b.direction == 1 {
        2
    } else {
        3
    }
}

/// `Vector2.RotatedBy(angle)`.
fn rotated(v: [f32; 2], a: f32) -> [f32; 2] {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// `Vector2.ToRotationVector2()` (cos, sin).
fn rot_vec(a: f32) -> [f32; 2] {
    let (s, c) = a.sin_cos();
    [c, s]
}

/// `(int)(ItemLocation.X - screen.X + ax + bx)` and the same for Y: the terms are added left to right, as in vanilla.
fn pos_xy(b: &BodyDraw, env: &BodyEnv, xs: &[f32], ys: &[f32]) -> [f32; 2] {
    let mut x = b.item_location[0] - env.screen[0];
    for t in xs {
        x += t;
    }
    let mut y = b.item_location[1] - env.screen[1];
    for t in ys {
        y += t;
    }
    [(x as i32) as f32, (y as i32) as f32]
}

/// `DrawPlayer_27_HeldItem` for the call of `order`.
pub fn draw_27_held_item(b: &mut BodyDraw, env: &mut BodyEnv, order: WeaponDrawOrder) {
    if b.weapon_draw_order != order {
        return;
    }
    let g = b.glove.clone();
    if g.blocked {
        return;
    }
    if b.held_proj != -1 && b.shadow == 0f32 && b.held_proj_draw_layer == 7 {
        b.projectile_draw_position = (b.layers_before + b.cache.len()) as i32;
    }
    let num = g.draw_type;
    let dir = b.direction as f32;
    let grav = b.grav_dir;
    let dirs = [dir, grav];
    // The sheet: Item_<num>, or Extra_285 for 5629; the frame is GetItemDrawFrame.
    let (sheet, sheet_size) = if num == 5629 {
        let n = "Images/Extra_285".to_string();
        let s = (env.size)(&n);
        (n, s)
    } else {
        let n = format!("Images/Item_{num}");
        let s = (env.size)(&n);
        (n, s)
    };
    let rect: [i32; 4] = if num == 5629 {
        [0, 0, sheet_size.0, sheet_size.1]
    } else {
        let f = item_draw_frame(num, sheet_size, env.extra.item_ticks);
        [f[0] as i32, f[1] as i32, f[2] as i32, f[3] as i32]
    };
    let (rw, rh) = (rect[2], rect[3]);
    let scale = g.held_scale;
    let mut vector = [((b.item_location[0] - env.screen[0]) as i32) as f32, ((b.item_location[1] - env.screen[1]) as i32) as f32];

    let flag = b.item_animation > 0 && b.held_use_style != 0;
    let mut flag2 = b.held_hold_style != 0 && !g.pulley;
    if !g.can_hold {
        flag2 = false;
    }
    let mut item_color = Rgba { r: g.item_color[0], g: g.item_color[1], b: g.item_color[2], a: g.item_color[3] };
    if num == 678 {
        item_color = WHITE;
    }
    apply_stealth(b, g.ranged, flag, flag2, g.shroomite_stealth, g.set_vortex, &mut item_color);

    if b.shadow != 0f32 || g.frozen || !(flag || flag2) || num <= 0 || b.dead || g.held_no_use_graphic || (g.wet && g.held_no_wet) || g.happy_torch {
        return;
    }

    let mut color = WHITE;
    let mut vector2 = [0f32, 0f32];
    let mut vector3: Option<[f32; 2]> = None;
    match num {
        1827 | 3352 => {
            if b.display_doll {
                vector3 = Some([if b.direction == -1 { (rw - 6) as f32 } else { 6f32 }, (rh - 6) as f32]);
            }
        }
        5669 => {
            let amount2 = wrapped_lerp(0.5f32, 1f32, (b.misc_counter % 100) as f32 / 100f32);
            color = clerp(color, Rgba { r: 180, g: 85, b: 30, a: 255 }, amount2);
            color.a = g.held_alpha as u8;
        }
        5670 | 5671 => {
            // `Item.GetPhaseColor` of the two rainbow sabers' projectiles.
            let c = crate::proj_draw_cases_c::phase_colour(false, b.misc_counter as f32 / 300f32);
            color = Rgba { r: c[0], g: c[1], b: c[2], a: c[3] };
        }
        104 | 5094 | 5095 => vector2 = [4f32 * dirs[0], -4f32 * dirs[1]],
        426 | 797 | 1506 | 5096 | 5097 => vector2 = [6f32 * dirs[0], -6f32 * dirs[1]],
        46 => {
            // Color.Lerp(Transparent, new Color(255, 255, 255, 127) * 0.7f, Remap(itemColor.ToVector3().Length() / 1.731f, 0.3, 0.5, 1, 0)).
            let v = [item_color.r as f32 / 255f32, item_color.g as f32 / 255f32, item_color.b as f32 / 255f32];
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let amount = remap(l / 1.731f32, 0.3f32, 0.5f32, 1f32, 0f32);
            color = clerp(Rgba { r: 0, g: 0, b: 0, a: 0 }, multiply(Rgba { r: 255, g: 255, b: 255, a: 127 }, 0.7f32), amount);
        }
        204 => vector2 = [4f32 * dirs[0], -6f32 * dirs[1]],
        3349 => vector2 = [2f32 * dirs[0], -2f32 * dirs[1]],
        3823 => vector2 = [7f32 * dir, -7f32 * grav],
        3827 => {
            vector2 = [13f32 * dir, -13f32 * grav];
            color = item_get_alpha(num, item_color, g.held_alpha, g.g_fade, g.disco);
            color = clerp(color, WHITE, 0.6f32);
            color.a = 66;
        }
        5462 => {
            // It glows as the swing's projectile (1040) charges.
            vector2 = [12f32 * dirs[0], -14f32 * dirs[1]];
            color = clerp(Rgba { r: 0, g: 0, b: 0, a: 0 }, Rgba { r: 255, g: 140, b: 0, a: 5 }, remap(env.extra.scythe, 0f32, 30f32, 0f32, 1f32));
        }
        5466 => vector3 = Some([if b.direction == -1 { (rw - 6) as f32 } else { 6f32 }, (rh - 6) as f32]),
        _ => {}
    }
    apply_stealth(b, g.ranged, flag, flag2, g.shroomite_stealth, g.set_vortex, &mut color);

    let mut origin = [rw as f32 * 0.5f32 - rw as f32 * 0.5f32 * dir, rh as f32];
    if b.held_use_style == 9 && b.item_animation > 0 {
        let mut v4 = [0.5f32, 0.4f32];
        if matches!(num, 5009 | 5042 | 5645) {
            v4 = [0.26f32, 0.5f32];
            if b.direction == -1 {
                v4[0] = 1f32 - v4[0];
            }
        }
        origin = [rw as f32 * v4[0], rh as f32 * v4[1]];
    }
    if grav == -1f32 {
        origin[1] = rh as f32 - origin[1];
    }
    origin[0] += vector2[0];
    origin[1] += vector2[1];
    let mut num2 = g.item_rotation;
    if b.held_use_style == 8 {
        num2 -= std::f32::consts::FRAC_PI_2 * dir;
        origin[1] = 2f32;
        origin[0] += 2f32 * dir;
    }
    if let Some(v3) = vector3 {
        origin = v3;
    }
    let mut effect = item_effect(b);
    if num == 425 || num == 507 {
        effect = if grav == 1f32 {
            if b.direction == 1 { 2 } else { 3 }
        } else if b.direction == 1 {
            0
        } else {
            1
        };
    }
    if (num == 946 || num == 4707) && num2 != 0f32 {
        vector[1] -= 22f32 * grav;
        num2 = -1.57f32 * (-dir) * grav;
    }
    // ItemSlot.GetItemLight(ref itemColor, heldItem, outInTheWorld: false, lightScalar: stealth): its `scale` output is a local.
    let mut light_scale = 1f32;
    item_color = item_get_light(item_color, &mut light_scale, num, b.player_stealth, g.ess_scale, g.disco);

    if matches!(num, 3476 | 4049 | 3779) {
        let alpha = item_get_alpha(num, item_color, g.held_alpha, g.g_fade, g.disco);
        let dim = multiply_rgba(alpha, Rgba { r: 127, g: 127, b: 127, a: 204 });
        let (name, frames, k) = match num {
            3476 => ("Images/Extra_64".to_string(), 9, b.misc_counter % 54 / 6),
            4049 => ("Images/Extra_92".to_string(), 4, b.misc_counter % 20 / 5),
            _ => (sheet.clone(), 1, 0),
        };
        let (w, h) = (env.size)(&name);
        let src = [0, h / frames * k, w, h / frames];
        let mut v = [(w / 2 * b.direction) as f32, 0f32];
        if num == 4049 {
            v = [v[0] + (-10 * b.direction) as f32, 8f32 * grav];
        }
        let at = [(b.item_location[0] - env.screen[0] + v[0]).floor(), (b.item_location[1] - env.screen[1] + v[1]).floor()];
        let counter = b.misc_counter;
        let mut put = |env: &BodyEnv, name: &str, at: [f32; 2], c: Rgba| {
            let d = DrawData::new8(named_tex(env, name), at, Some(src), c, g.item_rotation, [src[2] as f32 / 2f32, src[3] as f32 / 2f32], scale, effect);
            b.push(d);
        };
        match num {
            3476 => {
                put(env, &name, at, dim);
                put(env, "Images/Glow_195", at, multiply(Rgba { r: 250, g: 250, b: 250, a: g.held_alpha as u8 }, 0.5f32));
            }
            4049 => put(env, &name, at, alpha),
            _ => {
                let pulse = rot_vec(counter as f32 / 75f32 * (std::f32::consts::PI * 2f32))[0];
                let c = multiply(multiply(Rgba { r: 120, g: 40, b: 222, a: 0 }, pulse / 2f32 * 0.3f32 + 0.85f32), 0.5f32);
                for n in 0..4 {
                    let r = rot_vec(n as f32 * std::f32::consts::FRAC_PI_2);
                    put(env, "Images/Glow_218", [at[0] + r[0] * 2f32, at[1] + r[1] * 2f32], c);
                }
                put(env, &name, at, dim);
            }
        }
        return;
    }

    let tex = named_tex(env, &sheet);
    let base_rect = Some(rect);
    if b.held_use_style == 5 {
        if is_staff(num) {
            let mut num6 = g.item_rotation + 0.785f32 * dir;
            let mut num7 = 0f32;
            let mut num8 = 0f32;
            let mut origin5 = [0f32, rh as f32];
            if num == 3210 {
                num7 = (8 * -b.direction) as f32;
                num8 = (2 * (grav as i32)) as f32;
            }
            if num == 3870 {
                let v8 = rot_vec(g.item_rotation + std::f32::consts::FRAC_PI_4 * dir);
                let v8 = [v8[0] * (-dir) * 1.5f32 * 3f32, v8[1] * grav * 3f32];
                num7 = v8[0] as i32 as f32;
                num8 = v8[1] as i32 as f32;
            }
            if num == 3787 {
                num8 = ((8 * (grav as i32)) as f32 * num6.cos()) as i32 as f32;
            }
            if num == 6152 {
                let v9 = rotated([-16f32 * dirs[0], -4f32 * dirs[1]], g.item_rotation);
                num7 = v9[0];
                num8 = v9[1];
            }
            if num == 3209 {
                let v10 = rotated([-8f32 * dirs[0], 0f32 * dirs[1]], g.item_rotation);
                num7 = v10[0];
                num8 = v10[1];
            }
            if grav == -1f32 {
                if b.direction == -1 {
                    num6 += 1.57f32;
                    origin5 = [rw as f32, 0f32];
                    num7 -= rw as f32;
                } else {
                    num6 -= 1.57f32;
                    origin5 = [0f32, 0f32];
                }
            } else if b.direction == -1 {
                origin5 = [rw as f32, rh as f32];
                num7 -= rw as f32;
            }
            let p = pos_xy(b, env, &[origin5[0], num7], &[num8]);
            let d = DrawData::new8(tex, p, base_rect, item_get_alpha(num, item_color, g.held_alpha, g.g_fade, g.disco), num6, origin5, scale, effect);
            b.push(d);
            if num == 3870 {
                let g238 = named_tex(env, "Images/Glow_238");
                let d = DrawData::new8(g238, p, base_rect, Rgba { r: 255, g: 255, b: 255, a: 127 }, num6, origin5, scale, effect);
                b.push(d);
            }
            return;
        }
        if num == 5118 {
            let rotation = g.item_rotation + 1.57f32 * dir;
            let origin6 = [rw as f32 * 0.5f32, rh as f32];
            let mut sp = rotated([10f32 * dirs[0], 4f32 * dirs[1]], g.item_rotation);
            sp[1] += rh as f32 * 0.5f32;
            let p = pos_xy(b, env, &[sp[0]], &[sp[1]]);
            let d = DrawData::new8(tex, p, base_rect, item_get_alpha(num, item_color, g.held_alpha, g.g_fade, g.disco), rotation, origin6, scale, effect);
            b.push(d);
            return;
        }
        // Main.DrawPlayerItemPos: the hand offset and the origin of a use-style-5 item (bows, guns).
        let half = [rw as f32 / 2f32, rh as f32 / 2f32];
        let [mut num_f, mut ypos] = draw_player_item_pos(grav, num, half);
        if let Some(i) = terraria_rs::item::modded::get(num) {
            num_f += i.hold[0] as f32;
            ypos += i.hold[1] as f32 * grav;
        }
        let num9 = num_f as i32;
        let vector11 = [0f32, ypos];
        let origin7 = if b.direction == -1 { [(rw + num9) as f32, (rh / 2) as f32] } else { [(-num9) as f32, (rh / 2) as f32] };
        let p = pos_xy(b, env, &[vector11[0]], &[vector11[1]]);
        let d = DrawData::new8(tex.clone(), p, base_rect, item_get_alpha(num, item_color, g.held_alpha, g.g_fade, g.disco), g.item_rotation, origin7, scale, effect);
        b.push(d);
        if g.held_color != [0u8; 4] {
            let d = DrawData::new8(tex.clone(), p, base_rect, item_get_color(Rgba { r: g.held_color[0], g: g.held_color[1], b: g.held_color[2], a: g.held_color[3] }, item_color), g.item_rotation, origin7, scale, effect);
            b.push(d);
        }
        if g.glow_mask != -1 {
            let mut color3 = WHITE;
            apply_stealth(b, g.ranged, flag, flag2, g.shroomite_stealth, g.set_vortex, &mut color3);
            let gl = named_tex(env, &format!("Images/Glow_{}", g.glow_mask));
            let d = DrawData::new8(gl, p, base_rect, color3, g.item_rotation, origin7, scale, effect);
            b.push(d);
        }
        if num == 3788 {
            let num10 = (((b.misc_counter as f32) / 75f32 * (std::f32::consts::PI * 2f32)).cos()) * 1f32 + 0f32;
            let mut color4 = multiply(Rgba { r: 80, g: 40, b: 252, a: 0 }, num10 / 2f32 * 0.3f32 + 0.85f32);
            color4 = multiply(color4, 0.5f32);
            apply_stealth(b, g.ranged, flag, flag2, g.shroomite_stealth, g.set_vortex, &mut color4);
            for num11 in 0..4 {
                let off = rot_vec(num11 as f32 * (std::f32::consts::FRAC_PI_2) + g.item_rotation);
                let pp = [p[0] + off[0] * num10, p[1] + off[1] * num10];
                let gl = named_tex(env, "Images/Glow_220");
                let d = DrawData::new8(gl, pp, None, color4, g.item_rotation, origin7, scale, effect);
                b.push(d);
            }
        }
        return;
    }

    // The generic draw: the item at its frame, its colour overlay and its glow mask.
    let p = vector;
    let d = DrawData::new8(tex.clone(), p, base_rect, item_get_alpha(num, item_color, g.held_alpha, g.g_fade, g.disco), num2, origin, scale, effect);
    b.push(d);
    if g.held_color != [0u8; 4] {
        let d = DrawData::new8(tex.clone(), p, base_rect, item_get_color(Rgba { r: g.held_color[0], g: g.held_color[1], b: g.held_color[2], a: g.held_color[3] }, item_color), num2, origin, scale, effect);
        b.push(d);
    }
    if g.glow_mask != -1 {
        let gl = named_tex(env, &format!("Images/Glow_{}", g.glow_mask));
        let d = DrawData::new8(gl, p, base_rect, color, num2, origin, scale, effect);
        b.push(d);
    }
    if !g.flame || b.shadow != 0f32 {
        return;
    }
    let flame_name = format!("Images/ItemFlame_{num}");
    let flame_size = (env.size)(&flame_name);
    if flame_size.0 <= 0 || flame_size.1 <= 0 {
        return;
    }
    let mut color5 = Rgba { r: 100, g: 100, b: 100, a: 0 };
    let mut num19 = 7usize;
    let mut num20 = 1f32;
    let mut num21 = 0f32;
    match num {
        3045 => color5 = Rgba { r: g.disco[0] as u8, g: g.disco[1] as u8, b: g.disco[2] as u8, a: 0 },
        5293 => color5 = Rgba { r: 50, g: 50, b: 100, a: 20 },
        5353 => color5 = Rgba { r: 255, g: 255, b: 255, a: 200 },
        4952 => {
            num19 = 3;
            num20 = 0.6f32;
            color5 = Rgba { r: 50, g: 50, b: 50, a: 0 };
        }
        5322 => {
            color5 = Rgba { r: 100, g: 100, b: 100, a: 150 };
            num21 = (-2 * b.direction) as f32;
        }
        _ => {}
    }
    apply_stealth(b, g.ranged, flag, flag2, g.shroomite_stealth, g.set_vortex, &mut color5);
    let flame_tex = named_tex(env, &flame_name);
    for i in 0..num19 {
        let fp = g.item_flame_pos[i];
        let num22 = fp[0] * scale * num20;
        let num23 = fp[1] * scale * num20;
        let pos = [((vector[0] + num22 + num21) as i32) as f32, ((vector[1] + num23) as i32) as f32];
        let d = DrawData::new8(flame_tex.clone(), pos, base_rect, color5, num2, origin, scale, effect);
        b.push(d);
    }
}


/// `DrawPlayer_27_HeldItem#1`: the BehindBackArm call (renderer table line 8, after 11_Balloons).
pub fn draw_27_behind_back_arm(b: &mut BodyDraw, env: &mut BodyEnv) {
    draw_27_held_item(b, env, WeaponDrawOrder::BehindBackArm);
}

/// `DrawPlayer_27_HeldItem#2`: the BehindFrontArm call (table line 36, before 28_ArmOverItem).
pub fn draw_27_behind_front_arm(b: &mut BodyDraw, env: &mut BodyEnv) {
    draw_27_held_item(b, env, WeaponDrawOrder::BehindFrontArm);
}

/// `DrawPlayer_27_HeldItem#3`: the OverFrontArm call (table line 42, after the late front accessory).
pub fn draw_27_over_front_arm(b: &mut BodyDraw, env: &mut BodyEnv) {
    draw_27_held_item(b, env, WeaponDrawOrder::OverFrontArm);
}
