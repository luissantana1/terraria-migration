//! The whips and the two `DrawProj_*` draws of the early branches (plan 69, 7d5a follow-up; the user's decision of
//! 2026-12-08: the probe's recorder now sees `spriteBatch.Draw` in these methods). Pristine sources, in vanilla's order and
//! float order:
//! * `Main.DrawWhip` (Main.cs 36834-36994, `aiStyle` 165, called at 28578) and its `DrawWhip_*` helpers (36996-37855);
//! * `Projectile.FillWhipControlPoints` and `Projectile.GetWhipSettings` (Projectile.cs 49159-49316);
//! * `Main.DrawProj_PiercingStarlight` (927, 36572-36660) and `Main.DrawProj_CoolWhipMinion` (917, 36768-36795).
//!
//! The owner is `ProjDraw::owner` (the snapshot's player tables): `itemAnimationMax`, the held item's sample
//! `useAnimation`, `whipRangeMultiplier`, `GetArmPosition()` and (snapshot version 11) `miscCounter`.

use std::f32::consts::PI;

use trs_render::Sprite;
use trs_world::rng::UnifiedRandom;

use crate::npc_draw::{cmul, hsl_to_rgb, lerp_value, Rgba};
use crate::proj_draw::{get_alpha, opacity, ProjDraw, ProjEnv};
use crate::proj_draw_cases_a::{add, center, frame, length, lerp, light, mul, put, remap, rot_vec, rotated_by, sheet, sub, to_rotation, V, WHITE};
use crate::proj_draw_cases_c::net_i32;

macro_rules! need {
    ($env:expr, $name:expr) => {
        match sheet($env, $name) {
            Some(s) => s,
            None => return Err(()),
        }
    };
}

/// `Vector2.ToTileCoordinates()` (Utils.cs 1899): `(int)v.X >> 4`, `(int)v.Y >> 4`.
fn to_tile(v: V) -> (i32, i32) {
    (net_i32(v[0]) >> 4, net_i32(v[1]) >> 4)
}

/// `Lighting.GetColor(point)`.
fn tile_light(p: &ProjDraw, env: &ProjEnv, v: V) -> Rgba {
    let (x, y) = to_tile(v);
    light(p, env, x, y)
}

/// `Lighting.GetColor(point, oldColor)`: [`ProjEnv::light_old`], else the tile's light times the colour, alpha 255.
fn tile_light_old(p: &ProjDraw, env: &ProjEnv, v: V, old: Rgba) -> Rgba {
    let (x, y) = to_tile(v);
    match env.light_old {
        Some(f) => f(x, y, old),
        None => crate::proj_draw_cases_b::light_times(p, env, x, y, old),
    }
}

/// `Utils.RotatedBy(v, radians, center)` (Utils.cs 1752).
fn rotated_about(v: V, radians: f64, c: V) -> V {
    let num = radians.cos() as f32;
    let num2 = radians.sin() as f32;
    let d = sub(v, c);
    [c[0] + (d[0] * num - d[1] * num2), c[1] + (d[0] * num2 + d[1] * num)]
}

/// `Vector2.Lerp` (FNA: `MathHelper.Lerp` per component).
fn vlerp(a: V, b: V, t: f32) -> V {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t)]
}

/// `Main.hslToRgb(h, s, l, a)`.
fn hsl_a(h: f32, s: f32, l: f32, a: u8) -> Rgba {
    let mut c = hsl_to_rgb(h, s, l);
    c[3] = a;
    c
}

/// `Projectile.GetWhipSettings` (Projectile.cs 49229-49316): `timeToFlyOut`, `segments`, `rangeMultiplier`.
pub fn get_whip_settings(p: &ProjDraw) -> (f32, i32, f32) {
    let max_updates = p.extra_updates + 1;
    let mut time_to_fly_out = (p.owner.item_animation_max * max_updates) as f32;
    if p.preview_display_doll {
        time_to_fly_out = 60f32;
    }
    if p.ai[2] >= 1000f32 {
        time_to_fly_out = p.ai[2] - 1000f32;
    }
    let mut segments = 20;
    let mut range = 1f32;
    match p.proj_type {
        1104 => {
            segments = 36;
            range *= 0.75f32;
        }
        1028 => {
            segments = 12;
            range *= 0.75f32;
        }
        841 => range *= 0.75f32,
        1029 => range *= 0.95f32,
        1030 => range *= 0.85f32,
        914 => range *= 1f32,
        1031 => range *= 1.1f32,
        952 => range *= 0.95f32,
        913 => range *= 1.4f32,
        912 => range *= 1.5f32,
        847 => {
            segments = 20;
            range *= 1.75f32;
        }
        1032 => range *= 1.8f32,
        848 => {
            segments = 40;
            range = 1.6f32;
        }
        849 => {
            segments = 30;
            range = 2.15f32;
        }
        1033 => {
            segments = 45;
            range = 2f32;
        }
        915 => {
            segments = 40;
            range = 2.2f32;
        }
        1034 => range *= 2.2f32,
        1035 => {
            segments = 30;
            range *= 2.2f32;
            if p.ai[2] >= 10f32 {
                time_to_fly_out = (30 * max_updates) as f32;
            }
        }
        _ => {}
    }
    (time_to_fly_out, segments, range)
}

/// `Projectile.FillWhipControlPoints(proj, list, owner)` (Projectile.cs 49165-49227), `getActualCollisionPoints` false,
/// `frameOffset` 0: the arm position, then one point per segment.
pub fn fill_whip_control_points(p: &ProjDraw) -> Vec<V> {
    let owner = &p.owner;
    let (time_to_fly_out, segments, range_multiplier) = get_whip_settings(p);
    let mut num = (p.ai[0] + 0f32) / time_to_fly_out;
    if p.proj_type == 1028 {
        num = remap(num, 0f32, 1f32, 0.3f32, 0.95f32);
    }
    let num2 = 0.5f32;
    let num3 = 1f32 + num2;
    let num4 = PI * 10f32 * (1f32 - num * num3) * (-p.sprite_direction) as f32 / segments as f32;
    let mut num5 = num * num3;
    let mut num6 = 0f32;
    if num5 > 1f32 {
        num6 = (num5 - 1f32) / num2;
        num5 = lerp(1f32, 0f32, num6);
    }
    let num7 = (owner.held_use_animation * 2) as f32 * num * owner.whip_range_multiplier;
    let num8 = length(p.velocity) * num7 * num5 * range_multiplier / segments as f32;
    let num9 = 1f32;
    let arm = owner.arm_position;
    let mut vector = arm;
    let mut num10 = 0f32 - PI / 2f32;
    let mut vector2 = vector;
    let mut num11 = 0f32 + PI / 2f32 + PI / 2f32 * p.sprite_direction as f32;
    let mut vector3 = vector;
    let mut num12 = 0f32 + PI / 2f32;
    let mut points = vec![arm];
    let num13 = p.ai[1];
    for i in 0..segments {
        let num14 = i as f32 / segments as f32;
        let num15 = num4 * num14 * num9 * num13;
        let vector4 = add(vector, mul(rot_vec(num10), num8));
        let vector5 = add(vector3, mul(rot_vec(num12), num8 * 2f32));
        let vector6 = add(vector2, mul(rot_vec(num11), num8 * 2f32));
        let num16 = 1f32 - num5;
        let num17 = 1f32 - num16 * num16;
        let value = vlerp(vector5, vector4, num17 * 0.9f32 + 0.1f32);
        let vector7 = vlerp(vector6, value, num17 * 0.7f32 + 0.3f32);
        let d = sub(vector7, arm);
        let spinningpoint = add(arm, [d[0] * 1f32, d[1] * num3]);
        let mut num18 = num6;
        num18 *= num18;
        let item = rotated_about(spinningpoint, (p.rotation + 4.712389f32 * num18 * p.sprite_direction as f32) as f64, arm);
        points.push(item);
        num10 += num15;
        num12 += num15;
        num11 += num15;
        vector = vector4;
        vector3 = vector5;
        vector2 = vector6;
    }
    points
}

/// The sheets a type's draw here reads beyond its own (`Images/Projectile_<type>`).
pub fn textures_of(t: i32) -> Vec<String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    match t {
        1033 => s(&["Images/FishingLine", "Images/Glow_358"]),
        1034 => s(&["Images/FishingLine", "Images/Extra_98"]),
        841 | 847..=849 | 912..=915 | 952 | 1028..=1032 | 1035 | 1104 => s(&["Images/FishingLine"]),
        927 => s(&["Images/Item_4923"]),
        _ => Vec::new(),
    }
}

/// `Main.DrawWhip(proj, theOwner)` (Main.cs 36834-36994): the string along the control points, then the type's segments.
pub fn draw_whip(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let list = fill_whip_control_points(p);
    let (value, vsize) = need!(env, "Images/FishingLine");
    let own = need!(env, &format!("Images/Projectile_{}", p.proj_type));
    let value2 = [0f32, 0f32, vsize.0 as f32, vsize.1 as f32];
    let origin = [(vsize.0 / 2) as f32, 2f32];
    let mut color: Rgba = WHITE;
    let mut flag = false;
    let mut flag2 = true;
    let mut flag3 = false;
    match p.proj_type {
        847 => color = [255, 69, 0, 255],
        // SlateBlue, then Black.
        849 => color = [0, 0, 0, 255],
        848 => color = [0, 0, 139, 255],
        912 => color = [173, 216, 230, 255],
        913 => color = [178, 34, 34, 255],
        914 => color = [34, 139, 34, 255],
        915 => color = WHITE,
        952 => color = [210, 180, 140, 255],
        1028 => {
            flag = true;
            color = [128, 128, 128, 255];
        }
        1029 => {
            flag = true;
            color = [128, 0, 128, 255];
        }
        1030 => {
            flag = true;
            color = [255, 0, 0, 255];
        }
        1031 => {
            flag = true;
            color = [88, 85, 155, 255];
        }
        1032 => {
            flag = true;
            color = [143, 215, 29, 255];
        }
        1033 => {
            flag = true;
            color = [0, 0, 255, 255];
        }
        1034 => {
            flag = true;
            color = cmul(hsl_a(0.6f32, 1f32, 0.5f32, 20), 0.6f32);
            flag3 = true;
        }
        1035 => {
            flag = true;
            color = [0, 255, 0, 255];
            flag2 = false;
        }
        1104 => color = [78, 136, 255, 255],
        _ => {}
    }
    let mut vector = list[0];
    let mut num = list.len() as i32 - 1;
    if flag {
        num -= 1;
    }
    if flag2 {
        for i in 0..num.max(0) as usize {
            let vector2 = list[i];
            let vector3 = sub(list[i + 1], vector2);
            let rotation = to_rotation(vector3) - PI / 2f32;
            let mut color2 = tile_light_old(p, env, vector2, color);
            let scale = [1f32, (length(vector3) + 2f32) / value2[3]];
            if flag3 {
                color2 = color;
            }
            if p.proj_type == 1104 {
                color2 = cmul(color2, 0.5f32);
            }
            put(out, value, value2, sub(vector, p.screen), color2, rotation, origin, scale, (false, false));
            vector = add(vector, vector3);
        }
    }
    match p.proj_type {
        847 => whip_sword(p, env, own, &list, out),
        841 => whip_bland(p, env, own, &list, out),
        848 => whip_mace(p, env, own, &list, out),
        849 => whip_scythe(p, env, own, &list, out),
        912 => cool_or_fire_whip(p, env, own, &list, out),
        913 => cool_or_fire_whip(p, env, own, &list, out),
        914 => thorn_whip(p, env, own, &list, out),
        915 => rainbow_whip(p, env, own, &list, out),
        952 => bone_whip(p, env, own, &list, out),
        1028 => generic_whip(p, env, own, &list, 6, 1f32, 1f32, false, out),
        1029 | 1030 => generic_whip(p, env, own, &list, 6, 0.5f32, 1f32, false, out),
        1031 => meteor_or_slime_whip(p, env, own, &list, 6, false, out),
        1032 => generic_whip(p, env, own, &list, 5, 0.5f32, 1f32, true, out),
        1033 => eel_whip(p, env, own, &list, out)?,
        1034 => constellation(p, env, own, &list, 6, out)?,
        1035 => moon_lord_whip(p, env, own, &list, out),
        1104 => meteor_or_slime_whip(p, env, own, &list, 5, true, out),
        _ => {}
    }
    Ok(())
}

type Sheet = (trs_render::TextureId, (i32, i32));

/// `value.Frame(1, n)` with `Height -= 2`: the rectangle, the full cell height, `rectangle.Size() / 2f`.
fn cells(size: (i32, i32), h: i32, v: i32) -> ([i32; 4], i32, V) {
    let mut r = frame(size, h, v, 0, 0);
    let height = r[3];
    r[3] -= 2;
    (r, height, [r[2] as f32 / 2f32, r[3] as f32 / 2f32])
}

fn rf(r: [i32; 4]) -> [f32; 4] {
    [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32]
}

/// `DrawWhip_SlimeWhip` (1104, `num` 5, `color * 0.5f`) and `DrawWhip_MeteorWhip` (1031, `num` 6, white): every third
/// middle segment.
fn meteor_or_slime_whip(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], num: i32, slime: bool, out: &mut Vec<Sprite>) {
    let (mut rectangle, height, vector) = cells(size, 1, num);
    let mut vector2 = cp[0];
    let num2 = 1;
    let num3 = 1f32.max((num - 2) as f32) as i32;
    let num4 = cp.len() as i32 - 1;
    for i in 0..num4 {
        let mut flag = true;
        let origin = vector;
        if i == 0 {
            rectangle[1] = 0;
        } else if i == num4 - 1 {
            rectangle[1] = height * (num - 1);
        } else {
            let amount = (i as f32 - 1f32) / (num4 as f32 - 2f32);
            let num5 = (lerp(num2 as f32, num3 as f32, amount) as f64).round_ties_even() as i32;
            rectangle[1] = height * num5;
            if i % 3 != 0 {
                flag = false;
            }
        }
        let vector3 = cp[i as usize];
        let vector4 = sub(cp[i as usize + 1], vector3);
        if flag {
            let rotation = to_rotation(vector4) - PI / 2f32;
            let color = if slime { cmul(tile_light(p, env, vector3), 0.5f32) } else { WHITE };
            put(out, tex, rf(rectangle), sub(vector2, p.screen), color, rotation, origin, [1f32, 1f32], (false, false));
        }
        vector2 = add(vector2, vector4);
    }
}

/// `DrawWhip_GenericWhip` (1028-1030) and `DrawWhip_FlowerWhip` (1032: every other middle segment, the tip's origin 8 px
/// higher, no skipped second segment).
#[allow(clippy::too_many_arguments)]
fn generic_whip(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], segment_count: i32, start_width: f32, end_width: f32, flower: bool, out: &mut Vec<Sprite>) {
    let (mut rectangle, height, vector) = cells(size, 1, segment_count);
    let num = 1;
    let num2 = 1f32.max((segment_count - 1) as f32) as i32;
    let num3 = cp.len() as i32 - 1;
    for i in 0..num3 {
        let num4 = i;
        if !flower && num4 == 1 {
            continue;
        }
        let mut origin = vector;
        if num4 == 0 {
            origin[1] -= 4f32;
        } else if num4 == num3 - 1 {
            rectangle[1] = height * (segment_count - 1);
            if flower {
                origin[1] -= 8f32;
            }
        } else {
            let num5 = num4 % (num2 - num);
            rectangle[1] = height * (num + num5);
            if flower && i % 2 != 0 {
                continue;
            }
        }
        let vector2 = cp[num4 as usize];
        let v = sub(cp[num4 as usize + 1], vector2);
        let rotation = to_rotation(v) - PI / 2f32;
        let color = tile_light(p, env, vector2);
        let mut scale = [remap(num4 as f32, 5f32, num3 as f32 * 0.75f32, start_width, end_width), 1f32];
        if num4 == 0 {
            scale = [1f32, 1f32];
        }
        put(out, tex, rf(rectangle), sub(vector2, p.screen), color, rotation, origin, scale, (false, false));
    }
}

/// `DrawWhip_Constellation` (1034): the segments, white but the ends, and a `DrawPrettyStarSparkle` on every third.
fn constellation(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], segment_count: i32, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let extra98 = need!(env, "Images/Extra_98");
    let (mut rectangle, height, vector) = cells(size, 1, segment_count);
    let num = 1;
    let num2 = 1f32.max((segment_count - 1) as f32) as i32;
    let (time_to_fly_out, _, _) = get_whip_settings(p);
    let num3 = p.ai[0] / time_to_fly_out;
    let num4 = cp.len() as i32 - 1;
    for i in 0..num4 {
        let num5 = i;
        if num5 == 1 {
            continue;
        }
        let mut fatness = [1f32, 1f32];
        let mut origin = vector;
        if num5 == 0 {
            origin[1] -= 4f32;
            fatness = [0f32, 0f32];
        } else if num5 == num4 - 1 {
            rectangle[1] = height * (segment_count - 1);
            fatness = mul(fatness, 2f32);
        } else {
            let num6 = num5 % (num2 - num);
            rectangle[1] = height * (num + num6);
        }
        let vector2 = cp[num5 as usize];
        let v = sub(cp[num5 as usize + 1], vector2);
        let rotation = to_rotation(v) - PI / 2f32;
        let rotation2 = PI / 2f32;
        fatness = mul(fatness, 1f32 + i as f32 * 0.03f32);
        let shine_color = hsl_to_rgb(0.6f32, 1f32, 0.5f32);
        let mut scale = [remap(num5 as f32, 5f32, num4 as f32 * 0.75f32, 1f32, 1f32), 1f32];
        if num5 == 0 {
            scale = [1f32, 1f32];
        }
        let mut color = tile_light(p, env, vector2);
        if num5 != 0 && num5 != num4 - 1 {
            color = [255, 255, 255, 50];
            scale = mul(scale, 0.5f32);
        }
        put(out, tex, rf(rectangle), sub(vector2, p.screen), color, rotation, origin, scale, (false, false));
        if (i + 1) % 3 == 0 {
            crate::proj_draw_cases_b::pretty_star(
                out,
                extra98,
                opacity(p),
                (false, false),
                sub(vector2, p.screen),
                cmul([255, 255, 255, 0], 0.5f32),
                shine_color,
                num3,
                0f32,
                0.5f32,
                0.5f32,
                1f32,
                rotation2,
                [remap(num3, 0f32, 1f32, 2f32, 0f32), remap(num3, 0f32, 1f32, 4f32, 0f32)],
                fatness,
            );
        }
    }
    Ok(())
}

/// `DrawWhip_MoonLordWhip` (1035): a 4x7 sheet, the tip cell by `localAI[1]`. (Its `rectangle2` and `color2` are
/// computed and never drawn.)
fn moon_lord_whip(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    let (mut rectangle, height, vector) = cells(size, 4, 7);
    let mut vector2 = cp[0];
    let num = 1;
    let num2 = 4;
    let num3 = 4 + net_i32(p.local_ai[1] - 1f32);
    let num4 = cp.len() as i32 - 1;
    for i in 0..num4 {
        let mut origin = vector;
        if i == 0 {
            origin[1] -= 4f32;
        } else if i == num4 - 1 {
            rectangle[1] = height * num3;
        } else {
            let num5 = i % (num2 - num);
            rectangle[1] = height * (num + num5);
        }
        let vector3 = cp[i as usize];
        let vector4 = sub(cp[i as usize + 1], vector3);
        let rotation = to_rotation(vector4) - PI / 2f32;
        let color = tile_light(p, env, vector3);
        put(out, tex, rf(rectangle), sub(vector2, p.screen), color, rotation, origin, [1f32, 1.25f32], (false, false));
        vector2 = add(vector2, vector4);
    }
}

/// `Utils.MultiLerp(percent, floats)` (Utils.cs 279).
fn multi_lerp(percent: f32, floats: &[f32]) -> f32 {
    let num = 1f32 / (floats.len() as f32 - 1f32);
    let mut num2 = num;
    let mut num3 = 0usize;
    while percent / num2 > 1f32 && num3 < floats.len() - 2 {
        num2 += num;
        num3 += 1;
    }
    lerp(floats[num3], floats[num3 + 1], (percent - num * num3 as f32) / num)
}

/// `DrawWhip_EelWhip` (1033): the segments with their glow mask 358, the first one skipped.
fn eel_whip(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (glow, _) = need!(env, "Images/Glow_358");
    let num = 5;
    let flip = p.sprite_direction == 1;
    let (mut rectangle, height, vector) = cells(size, 1, num);
    let mut vector2 = cp[0];
    let (time_to_fly_out, _, _) = get_whip_settings(p);
    let whip_animation_percent = p.ai[0] / time_to_fly_out;
    let num2 = cp.len() as i32 - 1;
    for i in 0..num2 {
        let mut flag = true;
        let origin = vector;
        let mut spinningpoint = [0f32, 0f32];
        match i {
            0 => flag = false,
            1 => {
                rectangle[1] = 0;
                spinningpoint = [-6f32 * multi_lerp(whip_animation_percent, &[0f32, 1f32, 0f32]), 0f32];
            }
            _ => {
                if i == num2 - 1 {
                    rectangle[1] = height * (num - 1);
                } else {
                    let num3 = if i < 25 { 1 } else if i < 35 { 2 } else { 3 };
                    rectangle[1] = height * num3;
                }
            }
        }
        let vector3 = cp[i as usize];
        let vector4 = sub(cp[i as usize + 1], vector3);
        if flag {
            let num4 = to_rotation(vector4);
            let rotation = num4 - PI / 2f32;
            let scale = mul([remap(i as f32, 2f32, (num2 - 5) as f32, 0.5f32, 1f32), 1f32], p.scale);
            let color = tile_light(p, env, vector3);
            let at = add(sub(vector2, p.screen), rotated_by(spinningpoint, num4 as f64));
            put(out, tex, rf(rectangle), at, color, rotation, origin, scale, (flip, false));
            put(out, glow, rf(rectangle), at, [255, 255, 255, 0], rotation, origin, scale, (flip, false));
        }
        vector2 = add(vector2, vector4);
    }
    Ok(())
}

/// The segment pattern of `DrawWhip_BoneWhip` (952), `DrawWhip_ThornWhip` (914) and `DrawWhip_RainbowWhip` (915):
/// segment 0 lifted 4 px, the tip cell at `tip`, the rest cycling cells 1-3.
fn cycle_cell(i: i32, tip: i32, height: i32, rectangle: &mut [i32; 4], origin: &mut V) -> bool {
    if i == 0 {
        origin[1] -= 4f32;
        false
    } else if i == tip {
        rectangle[1] = height * 4;
        true
    } else {
        rectangle[1] = height * (1 + i % 3);
        false
    }
}

/// `DrawWhip_BoneWhip` (952).
fn bone_whip(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    let (mut rectangle, height, vector) = cells(size, 1, 5);
    let mut vector2 = cp[0];
    for i in 0..cp.len() as i32 - 1 {
        let mut origin = vector;
        cycle_cell(i, 19, height, &mut rectangle, &mut origin);
        let vector3 = cp[i as usize];
        let vector4 = sub(cp[i as usize + 1], vector3);
        let rotation = to_rotation(vector4) - PI / 2f32;
        let color = tile_light(p, env, vector3);
        put(out, tex, rf(rectangle), sub(vector2, p.screen), color, rotation, origin, [1f32, 1f32], (false, false));
        vector2 = add(vector2, vector4);
    }
}

/// `DrawWhip_ThornWhip` (914): scale 1.1 at the tip, 0.8 in between.
fn thorn_whip(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    let (mut rectangle, height, vector) = cells(size, 1, 5);
    let mut vector2 = cp[0];
    for i in 0..cp.len() as i32 - 1 {
        let mut origin = vector;
        let scale = if i == 0 {
            1f32
        } else if cycle_cell(i, 19, height, &mut rectangle, &mut origin) {
            1.1f32
        } else {
            0.8f32
        };
        if i == 0 {
            origin[1] -= 4f32;
        }
        let vector3 = cp[i as usize];
        let vector4 = sub(cp[i as usize + 1], vector3);
        let rotation = to_rotation(vector4) - PI / 2f32;
        let color = tile_light(p, env, vector3);
        put(out, tex, rf(rectangle), sub(vector2, p.screen), color, rotation, origin, [scale, scale], (false, false));
        vector2 = add(vector2, vector4);
    }
}

/// `DrawWhip_RainbowWhip` (915): every even segment in a hue cycling with the owner's `miscCounterNormalized`, a faint
/// larger copy, and a third copy at the tip (39).
fn rainbow_whip(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    let (mut rectangle, height, vector) = cells(size, 1, 5);
    let mut vector2 = cp[0];
    let misc_counter_normalized = p.owner.misc_counter as f32 / 300f32;
    let count = cp.len() as i32;
    for i in 0..count - 1 {
        let mut flag = true;
        let mut origin = vector;
        match i {
            0 => origin[1] -= 4f32,
            39 => rectangle[1] = height * 4,
            _ => {
                flag = i % 2 == 0;
                rectangle[1] = height * (1 + i % 3);
            }
        }
        let vector3 = cp[i as usize];
        let vector4 = sub(cp[i as usize + 1], vector3);
        if flag {
            let color = hsl_to_rgb((misc_counter_normalized * 5f32 + i as f32 * 0.05f32) % 1f32, 1f32, 0.5f32);
            let mut color2 = color;
            let lerp_v = lerp_value((count - 10) as f32, (count - 2) as f32, i as f32, true);
            let num = lerp(1f32, 1f32, lerp_v);
            color2[3] /= 2;
            color2[3] = (color2[3] as i32 as f32 * lerp_v) as u8;
            let rotation = to_rotation(vector4) - PI / 2f32;
            let color3 = tile_light(p, env, vector3);
            let at = sub(vector2, p.screen);
            put(out, tex, rf(rectangle), at, crate::npc_draw::clerp(color3, color2, 0.5f32), rotation, origin, [num, num], (false, false));
            color2[3] = 0;
            put(out, tex, rf(rectangle), at, cmul(color2, 0.1f32), rotation, origin, [num * 1.2f32; 2], (false, false));
            if i == 39 {
                color2 = color;
                color2[3] = 127;
                put(out, tex, rf(rectangle), at, cmul(color2, 0.3f32), rotation, origin, [num * 1.4f32; 2], (false, false));
            }
        }
        vector2 = add(vector2, vector4);
    }
}

/// `DrawWhip_WhipSword` (847), `DrawWhip_CoolWhip` (912) and `DrawWhip_FireWhip` (913): segments 0, 3-19 odd; the cool
/// and fire whips through `GetAlpha`.
fn sword_like(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], alpha: bool, out: &mut Vec<Sprite>) {
    let (mut rectangle, height, vector) = cells(size, 1, 5);
    let mut vector2 = cp[0];
    for i in 0..cp.len() as i32 - 1 {
        let mut flag = true;
        let mut origin = vector;
        match i {
            0 => origin[1] -= 4f32,
            3 | 5 | 7 => rectangle[1] = height,
            9 | 11 | 13 => rectangle[1] = height * 2,
            15 | 17 => rectangle[1] = height * 3,
            19 => rectangle[1] = height * 4,
            _ => flag = false,
        }
        let vector3 = cp[i as usize];
        let vector4 = sub(cp[i as usize + 1], vector3);
        if flag {
            let rotation = to_rotation(vector4) - PI / 2f32;
            let mut color = tile_light(p, env, vector3);
            if alpha {
                color = get_alpha(p, color);
            }
            put(out, tex, rf(rectangle), sub(vector2, p.screen), color, rotation, origin, [1f32, 1f32], (false, false));
        }
        vector2 = add(vector2, vector4);
    }
}

fn whip_sword(p: &ProjDraw, env: &ProjEnv, own: Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    sword_like(p, env, own, cp, false, out);
}

fn cool_or_fire_whip(p: &ProjDraw, env: &ProjEnv, own: Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    sword_like(p, env, own, cp, true, out);
}

/// `DrawWhip_WhipMace` (848), `DrawWhip_WhipScythe` (849) and `DrawWhip_WhipBland` (841): flipped by `spriteDirection`,
/// the tip (`Count - 2`) scaled by the swing (`Lerp(0.5, tip_max, ...)`); `every` false draws every middle segment (bland).
fn mace_like(p: &ProjDraw, env: &ProjEnv, (tex, size): Sheet, cp: &[V], tip_max: f32, every: bool, out: &mut Vec<Sprite>) {
    let flip = p.sprite_direction == 1;
    let (mut rectangle, height, vector) = cells(size, 1, 5);
    let mut vector2 = cp[0];
    let count = cp.len() as i32;
    for i in 0..count - 1 {
        let mut flag = false;
        let mut origin = vector;
        let mut scale = 1f32;
        if i == 0 {
            origin[1] -= 4f32;
            flag = true;
        } else if every || i % 2 == 0 {
            flag = true;
            let mut num = 1;
            if i > 10 {
                num = 2;
            }
            if i > 20 {
                num = 3;
            }
            rectangle[1] = height * num;
        }
        if i == count - 2 {
            flag = true;
            rectangle[1] = height * 4;
            let (time_to_fly_out, _, _) = get_whip_settings(p);
            let t = p.ai[0] / time_to_fly_out;
            let amount = lerp_value(0.1f32, 0.7f32, t, true) * lerp_value(0.9f32, 0.7f32, t, true);
            scale = lerp(0.5f32, tip_max, amount);
        }
        let vector3 = cp[i as usize];
        let vector4 = sub(cp[i as usize + 1], vector3);
        if flag {
            let rotation = to_rotation(vector4) - PI / 2f32;
            let color = tile_light(p, env, vector3);
            put(out, tex, rf(rectangle), sub(vector2, p.screen), color, rotation, origin, [scale, scale], (flip, false));
        }
        vector2 = add(vector2, vector4);
    }
}

fn whip_mace(p: &ProjDraw, env: &ProjEnv, own: Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    mace_like(p, env, own, cp, 2f32, false, out);
}

fn whip_scythe(p: &ProjDraw, env: &ProjEnv, own: Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    mace_like(p, env, own, cp, 1.5f32, false, out);
}

fn whip_bland(p: &ProjDraw, env: &ProjEnv, own: Sheet, cp: &[V], out: &mut Vec<Sprite>) {
    mace_like(p, env, own, cp, 1.5f32, true, out);
}

/// `Main.DrawProj_CoolWhipMinion` (917, Main.cs 36768-36795): four fading copies back along the velocity, a ring of
/// four, then the body.
pub fn cool_whip_minion(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (value, size) = need!(env, &format!("Images/Projectile_{}", p.proj_type));
    let vector = sub(center(p), p.screen);
    let mut color = cmul(WHITE, 0.5f32);
    color[3] = 0;
    let mut color2 = color;
    color2[3] = 127;
    let full = [0f32, 0f32, size.0 as f32, size.1 as f32];
    let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
    let mut color3 = cmul(WHITE, opacity(p));
    color3[3] /= 2;
    let num = 1f32;
    let op = opacity(p);
    if op > 0f32 {
        let mut num2 = 0f32;
        while num2 < 4f32 {
            let vector2 = mul(p.velocity, 0f32 - num2);
            put(out, value, full, add(vector, vector2), cmul(cmul(color, op), (4f32 - num2) / 4f32), p.rotation, origin, [num, num], (false, false));
            num2 += 1f32;
        }
        let mut num3 = 0f32;
        while num3 < 1f32 {
            let vector3 = mul(mul(rot_vec(num3 * (PI * 2f32) + p.rotation), 4f32), num);
            put(out, value, full, add(vector, vector3), cmul(color2, op), p.rotation, origin, [num, num], (false, false));
            num3 += 0.25f32;
        }
    }
    put(out, value, full, vector, color3, p.rotation, origin, [num, num], (false, false));
    Ok(())
}

/// `Main.DrawProj_PiercingStarlight` (927, Main.cs 36572-36660): the blade copies (`Item_4923`) and the sparkle streaks,
/// from vanilla's `_drawRand` seeded with `(int)localAI[0]` on every draw (so the same state draws the same).
pub fn piercing_starlight(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let (value2, size2) = need!(env, &format!("Images/Projectile_{}", p.proj_type));
    let (value, size) = need!(env, "Images/Item_4923");
    let seed = net_i32(p.local_ai[0]);
    let mut r = UnifiedRandom::new(seed);
    let mut num = p.ai[1];
    if num == 0f32 {
        num = 1f32;
    }
    let num2 = ((3f32 * num) as f64).ceil() as i32;
    let num3 = 2;
    let vector = sub(center(p), mul(rot_vec(p.rotation), num3 as f32));
    let is_doll = p.preview_display_doll;
    let num4 = if is_doll { 1 } else { 2 };
    let full = [0f32, 0f32, size.0 as f32, size.1 as f32];
    let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
    let full2 = [0f32, 0f32, size2.0 as f32, size2.1 as f32];
    let origin2 = [size2.0 as f32 / 2f32, size2.1 as f32 / 2f32];
    for _ in 0..num4 {
        {
            let num5 = r.next_float();
            let num6 = lerp_value(0f32, 0.3f32, num5, true) * lerp_value(1f32, 0.5f32, num5, true);
            let (tx, ty) = to_tile(center(p));
            let color = cmul(get_alpha(p, light(p, env, tx, ty)), num6);
            let mut num7 = r.next_float_direction();
            let mut num8 = 8f32 + lerp(0f32, 20f32, num5) + r.next_float() * 6f32;
            if is_doll {
                num7 = 0f32;
                num8 = 8f32 + lerp(0f32, 20f32, num5);
            }
            let num9 = p.rotation + num7 * (PI * 2f32) * 0.04f32;
            let mut num10 = num9 + PI / 4f32;
            let mut vector2 = add(vector, mul(rot_vec(num9), num8));
            if !is_doll {
                vector2 = add(vector2, crate::proj_draw_cases_b::next_vector2_circular(&mut r, 8f32, 8f32));
            }
            let position = sub(vector2, p.screen);
            let mut flip = false;
            if p.rotation < -PI / 2f32 || p.rotation > PI / 2f32 {
                num10 += PI / 2f32;
                flip = true;
            }
            put(out, value, full, position, color, num10, origin, [1f32, 1f32], (flip, false));
        }
        if !is_doll {
            for k in 0..num2 {
                let num11 = r.next_float();
                let num12 = lerp_value(0f32, 0.3f32, num11, true) * lerp_value(1f32, 0.5f32, num11, true);
                let amount = lerp_value(0f32, 0.3f32, num11, true) * lerp_value(1f32, 0.5f32, num11, true);
                let num13 = lerp(0.6f32, 1f32, amount);
                let hue = (r.next_float() * 0.33f32 + p.global_time) % 1f32;
                let fairy = crate::proj_draw_afterimage::fairy_queen_weapons_color_full(&p.owner, center(p), hue, 0.25f32, 0f32, opacity(p), 0.5f32);
                let mut color2 = fairy;
                color2 = cmul(color2, num12 * 0.5f32);
                let mut color3 = cmul(WHITE, num12);
                color3[3] /= 2;
                let mut color4 = cmul(color3, 0.5f32);
                let num14 = 1f32;
                let num15 = (num - 1f32) / 2f32;
                let mut num16 = r.next_float() * 2f32 * num;
                num16 += num15;
                let num17 = r.next_float_direction();
                let vector3 = mul(mul([2.8f32 + num16 * (1f32 + num15), 1f32], num14), num13);
                let value3 = 50f32 * num;
                let vector4 = mul(rot_vec(p.rotation), if k >= 1 { 56f32 } else { 0f32 });
                let mut num18 = 0.03f32 - k as f32 * 0.012f32;
                num18 /= num;
                let num19 = 30f32 + lerp(0f32, value3, num11) + num16 * 16f32;
                let num20 = p.rotation + num17 * (PI * 2f32) * num18;
                let rotation = num20;
                let circ = crate::proj_draw_cases_b::next_vector2_circular(&mut r, 20f32, 20f32);
                let position2 = sub(add(add(add(vector, mul(rot_vec(num20), num19)), circ), vector4), p.screen);
                color2 = cmul(color2, num14);
                color4 = cmul(color4, num14);
                put(out, value2, full2, position2, color2, rotation, origin2, vector3, (false, false));
                put(out, value2, full2, position2, color4, rotation, origin2, mul(vector3, 0.6f32), (false, false));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proj_draw::{ProjOwner, NO_ENV};

    fn whip(t: i32) -> ProjDraw<'static> {
        ProjDraw {
            proj_type: t,
            ai_style: 165,
            position: [200f32, 21f32],
            width: 18,
            height: 18,
            velocity: [4f32, -1f32],
            scale: 1f32,
            rotation: 1.3258177f32,
            sprite_direction: 1,
            direction: 1,
            gfx_offset_y: 0f32,
            alpha: 0,
            frame: 0,
            frame_counter: 0,
            ai: [20f32, 0.8f32, 0f32],
            local_ai: [0f32, 2f32, 0f32],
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
            extra_updates: 1,
            light: [255; 4],
            owner_light: [255; 4],
            owner: ProjOwner { item_animation_max: 30, held_use_animation: 30, whip_range_multiplier: 1f32, arm_position: [2f32, 31f32], ..ProjOwner::default() },
            trail: &[],
            screen: [0f32, 0f32],
            global_time: 0f32,
            time_left: 3600,
            mouse_text_color: 222,
            disco: [255, 0, 0],
            rand: None,
        }
    }

    #[test]
    fn settings_and_control_points() {
        let p = whip(848);
        assert_eq!(get_whip_settings(&p), (60f32, 40, 1.6f32));
        let cp = fill_whip_control_points(&p);
        assert_eq!(cp.len(), 41);
        assert_eq!(cp[0], [2f32, 31f32]);
        assert!(cp.iter().all(|v| v[0].is_finite() && v[1].is_finite()));
        // A fresh owner (`itemAnimationMax` 0): the points are NaN, as vanilla's.
        let q = ProjDraw { owner: ProjOwner::default(), ..p };
        assert!(fill_whip_control_points(&q)[1][0].is_nan());
        // 1035 at `ai[2]` 10 flies out in 30 updates.
        let r = ProjDraw { ai: [5f32, 0f32, 10f32], ..whip(1035) };
        assert_eq!(get_whip_settings(&r).0, 60f32);
    }

    #[test]
    fn whips_draw_their_string_and_segments() {
        let lookup = |name: &str| match name {
            "Images/FishingLine" => Some((trs_render::TextureId(5), (6, 16))),
            "Images/Extra_98" => Some((trs_render::TextureId(6), (72, 72))),
            "Images/Glow_358" => Some((trs_render::TextureId(7), (14, 130))),
            _ if name.starts_with("Images/Projectile_") => Some((trs_render::TextureId(8), (14, 130))),
            _ => None,
        };
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        for t in [841, 847, 848, 849, 912, 913, 914, 915, 952, 1028, 1029, 1030, 1031, 1032, 1033, 1034, 1035, 1104] {
            let mut out = Vec::new();
            assert!(draw_whip(&whip(t), &env, &mut out).is_ok(), "{t}");
            assert!(!out.is_empty(), "{t}");
        }
        // 847: 20 string links, then segments 0 and 3-19 odd (10).
        let mut out = Vec::new();
        draw_whip(&whip(847), &env, &mut out).unwrap();
        assert_eq!(out.len(), 20 + 10);
        // 1035 draws no string (its `flag2` is false): its 30 segments.
        let mut out = Vec::new();
        draw_whip(&whip(1035), &env, &mut out).unwrap();
        assert_eq!(out.len(), 30);
    }

    #[test]
    fn minion_and_starlight() {
        let lookup = |name: &str| (name.starts_with("Images/")).then_some((trs_render::TextureId(5), (20, 20)));
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        let mut out = Vec::new();
        cool_whip_minion(&ProjDraw { ai_style: 0, ..whip(917) }, &env, &mut out).unwrap();
        assert_eq!(out.len(), 4 + 4 + 1);
        let mut out = Vec::new();
        piercing_starlight(&ProjDraw { ai_style: 0, ai: [0f32, 0f32, 0f32], local_ai: [7f32, 0f32, 0f32], ..whip(927) }, &env, &mut out).unwrap();
        // Two rounds of one blade and ceil(3 * 1) = 3 streak pairs.
        assert_eq!(out.len(), 2 * (1 + 3 * 2));
    }
}
