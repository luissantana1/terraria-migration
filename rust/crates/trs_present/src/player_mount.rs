//! Plan 69 (7e6-c3): `Mount.Draw` (Mount.cs 5568-6144) for `DrawPlayer_02_MountBehindPlayer` (PlayerDrawLayers.cs 219, drawType
//! 0 and 1). One function serves all four draw types; this file ports the branches literally, in vanilla's order: the texture
//! choice, the frame choice, the colour and rotation, the first switch (35's extra frame, 38's cloak), the base quad and its
//! glow copy (a missing glow repeats the base quad, as vanilla's `item` variable does), then the second switch (45's glows,
//! 17's light, 23's witch broom, 8's drill beams).
//!
//! Stand-ins and unported parts are listed in plan 69 ("7e6-e status"): queen slime 50 (render target, NC),
//! `TryPettingMount` (mouse input; no draw effect). The meowcart trail (`DrawMeowcartTrail`, 7e6-e) is ported but only
//! checked where the trail is empty (no probe state has advanced-shadow segments).

use crate::mount_data::{MountRow, MOUNT_ROWS};
use crate::npc_draw::clerp as clerp_arr;
use crate::player_body::{named_tex, BodyDraw, BodyEnv};
use crate::player_colour::{multiply, Rgba, TRANSPARENT, WHITE};
use crate::player_quad::DrawData;

/// The mount state the draw reads and writes: the mount's private fields (`_frame`, `_frameExtra`, `_idleTime`, `_idleTimeNext`,
/// `_abilityCharge`, `_shouldSuperCart`), `MountFishronSpecialCounter`, the extra-frame data (35) and the drill data (8), the
/// player's `MountedCenter` and `petting` pose, and the owner's identity for the developer colours. The extra-frame counter is
/// written by the draw (vanilla's `Draw` advances it); the caller keeps the result for the next draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MountState {
    /// `_frame` (the mount's frame; `PlayerOffset` reads `playerYOffsets[frame]`).
    pub frame: i32,
    /// `_frameExtra`.
    pub frame_extra: i32,
    pub idle_time: i32,
    pub idle_time_next: i32,
    pub ability_charge: i32,
    /// `MountFishronSpecialCounter`.
    pub fishron_counter: f32,
    /// The extra-frame data (mount 35): `frame` and `frameCounter`.
    pub extra_frame: i32,
    pub extra_frame_counter: f32,
    /// The drill data (mount 8): `diodeRotation`, `outerRingRotation`, and the 8 beams' `curTileTarget` (-1, -1 for none).
    pub diode_rotation: f32,
    pub outer_ring_rotation: f32,
    pub drill_beams: [[i32; 2]; 8],
    /// `_shouldSuperCart`: the super cart's run, dash and acceleration.
    pub super_cart: bool,
    /// `WorldGen.InAPlaceWithWind` at the player's centre tile (the witch broom's trinket).
    pub broom_wind: bool,
    /// `petting.isPetting && petting.mount`.
    pub petting: bool,
    /// `MountedCenter`.
    pub mounted_center: [f32; 2],
    /// The owner's `whoAmI`, `active`, and the developer-name id (`ProjTrailReaders.NameId`).
    pub player_index: i32,
    pub player_active: bool,
    pub name_id: u8,
}

/// `Mount.PlayerOffset`: `playerYOffsets[frame]`, 0 with no mount or past the last frame.
pub fn player_offset(row: &MountRow, frame: i32) -> i32 {
    if frame < 0 || frame >= row.total_frames {
        return 0;
    }
    row.player_yoffsets.get(frame as usize).copied().unwrap_or(0)
}

/// `Texture2D.Frame(countX, countY, frameX, frameY)`: the cell of a sheet with `countX` by `countY` cells.
fn frame_rect(w: i32, h: i32, count_x: i32, count_y: i32, frame_x: i32, frame_y: i32) -> [i32; 4] {
    let (cw, ch) = (w / count_x, h / count_y);
    [cw * frame_x, ch * frame_y, cw, ch]
}

/// `new Color(Vector4)` on `drawColor.ToVector4() * k + add` (the components are clamped to [0, 1] and stored as bytes).
fn color_from_vector4(v: [f32; 4]) -> Rgba {
    let c = |x: f32| (x.clamp(0.0, 1.0) * 255f32) as u8;
    Rgba { r: c(v[0]), g: c(v[1]), b: c(v[2]), a: c(v[3]) }
}

/// `Color.ToVector4()`.
fn to_vector4(c: Rgba) -> [f32; 4] {
    [c.r as f32 / 255f32, c.g as f32 / 255f32, c.b as f32 / 255f32, c.a as f32 / 255f32]
}

/// `Color.Lerp(a, b, amount)` on the port's colour type (the shared arithmetic of `npc_draw::clerp`).
fn clerp(a: Rgba, b: Rgba, amount: f32) -> Rgba {
    let r = clerp_arr([a.r, a.g, a.b, a.a], [b.r, b.g, b.b, b.a], amount);
    Rgba { r: r[0], g: r[1], b: r[2], a: r[3] }
}

/// `Colors.CurrentLiquidColor` (ID/Colors.cs 97-119): the liquid colours of the styles with a positive `Main.liquidAlpha`,
/// blended in order (the first one is taken as is).
pub fn current_liquid_colour(liquid_alpha: &[f32; 15]) -> Rgba {
    const LIQUID: [Rgba; 12] = [
        Rgba { r: 9, g: 61, b: 191, a: 255 },
        Rgba { r: 253, g: 32, b: 3, a: 255 },
        Rgba { r: 59, g: 29, b: 131, a: 255 },
        Rgba { r: 7, g: 145, b: 142, a: 255 },
        Rgba { r: 171, g: 11, b: 209, a: 255 },
        Rgba { r: 9, g: 137, b: 191, a: 255 },
        Rgba { r: 168, g: 106, b: 32, a: 255 },
        Rgba { r: 36, g: 60, b: 148, a: 255 },
        Rgba { r: 65, g: 59, b: 101, a: 255 },
        Rgba { r: 200, g: 0, b: 0, a: 255 },
        Rgba { r: 177, g: 54, b: 79, a: 255 },
        Rgba { r: 255, g: 156, b: 12, a: 255 },
    ];
    let mut color = TRANSPARENT;
    let mut first = true;
    for i in 0..11 {
        if liquid_alpha[i] > 0f32 {
            if first {
                first = false;
                color = LIQUID[i];
            } else {
                color = clerp(color, LIQUID[i], liquid_alpha[i]);
            }
        }
    }
    color
}

/// `Mount.GetWitchBroomTrinketRotation` (Mount.cs 3591).
fn witch_broom_rotation(b: &BodyDraw, env: &BodyEnv<'_>, st: &MountState) -> f32 {
    let num = (b.velocity_x / 10f32).clamp(-1f32, 1f32);
    let mut num3 = 0.5f32;
    if st.broom_wind {
        num3 = 1f32;
    }
    let misc = b.misc_counter as f32;
    let wind = env.wind;
    let pi = std::f32::consts::PI;
    let mut num2 = ((misc / 300f32 * (pi * 2f32) * 3f32).sin() as f32) * (pi / 4f32) * wind.abs() * 0.5f32 + pi / 4f32 * (0f32 - wind) * 0.5f32;
    num2 *= num3;
    num * ((misc / 150f32 * (pi * 2f32) * 3f32).sin() as f32) * (pi / 4f32) * 0.5f32 + num * (pi / 4f32) * 0.5f32 + num2
}

/// `Mount.Draw(playerDrawData, drawType, drawPlayer, Position, drawColor, playerEffect, shadow)` for the mount of `b`.
/// The caller checks `mount.Active`. `st` is the mount state (the extra frame is advanced in place).
/// `Mount.Draw` (PlayerDrawLayers, the mount draws of drawType 0-3). Vanilla gives every quad of `Mount.Draw` the static
/// `Mount.currentShader` (`item.shader = currentShader`), which PlayerDrawSet sets to `cMinecart` on a cart, `cMount` on
/// another mount, and 0 with no active mount (PlayerDrawSet.cs 432-437). The quads pushed here take that shader (7g3 g item 1).
pub fn draw(b: &mut BodyDraw, env: &mut BodyEnv<'_>, draw_type: i32, st: &mut MountState) {
    let start = b.cache.len();
    draw_inner(b, env, draw_type, st);
    let cart = MOUNT_ROWS.get(b.mount_type as usize).and_then(|r| *r).map_or(false, |r| r.minecart);
    let mount_shader = if !b.mount_active {
        0
    } else if cart {
        b.c_minecart
    } else {
        b.c_mount
    };
    for d in b.cache[start..].iter_mut() {
        d.shader = mount_shader;
    }
}

fn draw_inner(b: &mut BodyDraw, env: &mut BodyEnv<'_>, draw_type: i32, st: &mut MountState) {
    let mt = b.mount_type;
    let Some(row) = MOUNT_ROWS.get(mt as usize).and_then(|r| *r) else {
        b.unported.push("mount without data");
        return;
    };
    // The texture pair of the draw type (drawType 2 returns for the idle mount 0, before any texture).
    let (base_name, glow_name): (&str, &str) = match draw_type {
        0 => (row.back_texture, row.back_texture_glow),
        1 => (row.back_texture_extra, row.back_texture_extra_glow),
        2 => {
            if mt == 0 && st.idle_time >= st.idle_time_next {
                return;
            }
            (row.front_texture, row.front_texture_glow)
        }
        3 => (row.front_texture_extra, row.front_texture_extra_glow),
        _ => ("", ""),
    };
    if base_name.is_empty() {
        return;
    }
    // The queen slime's body is `Extra_204` through a shader pass (`QueenSlimeMount`): the client draws that sheet with it.
    let base_name = if mt == 50 { "Images/Extra_204" } else { base_name };
    if (mt == 0 || mt == 9) && draw_type == 3 && b.shadow != 0f32 {
        return;
    }
    let base_h = (env.size)(base_name).1;

    // Position: the screen offset, the mount's x offset (mirrored for a player facing left) and the y offset plus PlayerOffset.
    let mut num = row.x_offset;
    let num2 = row.y_offset + player_offset(&row, st.frame);
    if b.direction <= 0 {
        num *= -1;
    }
    let position = [
        ((b.position[0] - env.screen[0]) + (b.width / 2) as f32 + num as f32) as i32 as f32,
        ((b.position[1] - env.screen[1]) + (b.height / 2) as f32 + num2 as f32) as i32 as f32,
    ];

    // The frame of the sheet (vanilla's `num3`, `num4` and `num5`).
    let mut num3 = 0i32;
    let mut num4 = row.total_frames;
    let mut num5 = row.texture_height;
    match mt {
        23 => num3 = st.frame,
        9 => {
            num3 = match draw_type {
                0 => st.frame,
                2 | 3 => st.frame_extra,
                _ => 0,
            }
        }
        46 => {
            num3 = match draw_type {
                2 => st.frame,
                3 => st.frame_extra,
                _ => 0,
            }
        }
        5 => {
            num3 = match draw_type {
                0 => st.frame,
                1 => st.frame_extra,
                _ => 0,
            }
        }
        17 => {
            num5 = base_h;
            match draw_type {
                0 => {
                    num3 = st.frame;
                    num4 = 4;
                }
                1 => {
                    num3 = st.frame_extra;
                    num4 = 4;
                }
                _ => num3 = 0,
            }
        }
        52 => {
            if draw_type == 3 {
                if b.item_animation > 0 {
                    let body_y = b.body_frame[1];
                    let body_h = b.body_frame[3];
                    let num6 = if body_h == 0 { 0 } else { body_y / body_h };
                    let use_style = b.held_use_style;
                    num3 = num6.clamp(1, 4);
                    if num3 == 3 || num6 == 0 || use_style == 13 {
                        num3 = st.frame;
                    }
                    if use_style == 12 && b.item_animation > b.item_animation_max / 2 {
                        num3 = 3;
                    }
                } else {
                    num3 = st.frame;
                }
            } else {
                num3 = st.frame;
            }
        }
        54 => {
            if draw_type == 3 {
                if b.item_animation > 0 {
                    let body_y = b.body_frame[1];
                    let body_h = b.body_frame[3];
                    let value = if body_h == 0 { 0 } else { body_y / body_h };
                    let use_style = b.held_use_style;
                    num3 = value.clamp(1, 4);
                    if use_style == 12 && b.item_animation > b.item_animation_max / 2 {
                        num3 = 3;
                    }
                    if matches!(use_style, 2 | 9 | 4 | 14) {
                        num3 = 2;
                    }
                    if matches!(use_style, 8 | 11) {
                        num3 = 3;
                    }
                } else {
                    num3 = match b.held_hold_style {
                        1 | 6 => 3,
                        2 => 2,
                        _ => st.frame,
                    };
                }
            } else {
                num3 = st.frame;
            }
        }
        39 => {
            num5 = base_h;
            match draw_type {
                2 => {
                    num3 = st.frame;
                    num4 = 3;
                }
                3 => {
                    num3 = st.frame_extra;
                    num4 = 6;
                }
                _ => num3 = 0,
            }
        }
        62..=65 => {
            num3 = st.frame;
            if num3 < 4 && st.petting {
                num3 = 12;
            }
        }
        _ => num3 = st.frame,
    }
    // The 17 and 39 sheets take their height from the texture (`num5 = texture2D.Height`, set above for both).
    let num7 = if num4 == 0 { 0 } else { num5 / num4 };
    let mut src = [0, num7 * num3, row.texture_width, num7];
    src[3] -= 2;

    // The draw colour (vanilla's `drawColor`, from `colorMount`) and its per-type changes.
    let mut draw_color = b.color_mount;
    match mt {
        0 => {
            if draw_type == 3 {
                draw_color = WHITE;
            }
        }
        9 => {
            if draw_type == 3 {
                if st.ability_charge == 0 {
                    return;
                }
                draw_color = multiply(WHITE, st.ability_charge as f32 / row.ability_charge_max as f32);
                draw_color.a = 0;
            }
        }
        7 => {
            if draw_type == 3 {
                draw_color = multiply(multiply(Rgba { r: 250, g: 250, b: 250, a: 255 }, b.player_stealth), 1f32 - b.shadow);
            }
        }
        61 => {
            let v = to_vector4(draw_color);
            draw_color = color_from_vector4([v[0] * 0.5 + 0.5, v[1] * 0.5 + 0.5, v[2] * 0.5 + 0.5, v[3] * 0.5 + 0.5]);
            if draw_type == 3 {
                let owner = crate::proj_draw::ProjOwner { index: st.player_index, active: st.player_active, name_id: st.name_id, ..Default::default() };
                let f = crate::proj_draw_afterimage::fairy_queen_weapons_color_full(&owner, [0f32, 0f32], 0.41f32, 1f32, 0.15f32, 1f32, 0.7f32);
                draw_color = Rgba { r: f[0], g: f[1], b: f[2], a: f[3] };
                draw_color.a = ((draw_color.a as i32 as f32) * 0.65f32) as u8;
            }
            draw_color = multiply(draw_color, b.player_stealth * (1f32 - b.shadow));
        }
        _ => {}
    }
    // `color` (drawColor * 0.25 + 0.75), then the per-type colours of the glow copies.
    let v = to_vector4(draw_color);
    let mut color = color_from_vector4([v[0] * 0.25 + 0.75, v[1] * 0.25 + 0.75, v[2] * 0.25 + 0.75, v[3] * 0.25 + 0.75]);
    match mt {
        56 if draw_type == 2 => {
            color = WHITE;
            color.a = 0;
        }
        45 if draw_type == 2 => color = Rgba { r: 150, g: 110, b: 110, a: 100 },
        11 if draw_type == 2 => {
            color = WHITE;
            color.a = 127;
        }
        12 if draw_type == 0 => {
            let num8 = (st.fishron_counter / 60f32).clamp(0f32, 1f32);
            color = current_liquid_colour(&env.liquid_alpha);
            if color == TRANSPARENT {
                color = WHITE;
            }
            color.a = 127;
            color = multiply(color, num8);
        }
        24 if draw_type == 2 => {
            color = multiply(Rgba { r: 135, g: 206, b: 235, a: 255 }, 0.5f32);
            color.a = 20;
        }
        _ => {}
    }

    // The rotation (`num9`): the drill's rings and diode, the fishron-less rotation of 7.
    let mut num9 = 0f32;
    match mt {
        8 => match draw_type {
            0 => num9 = st.outer_ring_rotation - num9,
            3 => num9 = st.diode_rotation - num9 - b.full_rotation,
            _ => {}
        },
        7 => num9 = b.full_rotation,
        _ => {}
    }
    let origin = [row.texture_width as f32 / 2f32, row.texture_height as f32 / (2f32 * row.total_frames as f32)];
    let mut scale = 1f32;
    let mut effect = match mt {
        7 => 0u8,
        8 => {
            if b.direction == 1 && draw_type == 2 {
                1
            } else {
                0
            }
        }
        _ => b.player_effect,
    };
    if row.minecart {
        // Mount.Cart: the sprite faces the way it moves (the velocity's sign against the facing).
        let vx = b.velocity_x;
        let sign = if vx > 0f32 {
            1
        } else if vx < 0f32 {
            -1
        } else {
            0
        };
        effect = if sign == -b.direction { b.player_effect ^ 1 } else { b.player_effect };
    }

    let mut flag2 = false;
    let (st_frame, st_extra) = (st.frame, st.frame_extra);
    // The first switch: 35's extra frame (drawType 2) and 38's cloak (drawType 0, which replaces the base quad).
    // The queen slime's wings behind her, and in front of her with her crown.
    let wings = |b: &mut BodyDraw, env: &BodyEnv<'_>, sheet: &str, color: Rgba| {
        let at = [position[0], position[1] + (8 - player_offset(&row, st_frame) + 20) as f32];
        b.push(DrawData::new8(named_tex(env, sheet), at, Some([0, num7 * st_extra, row.texture_width, num7 - 2]), color, num9, origin, scale, effect));
    };
    match mt {
        50 if draw_type == 0 => wings(b, env, "Images/Extra_207", draw_color),
        35 if draw_type == 2 => {
            let mut vec2_x = -36i32;
            if effect & 1 != 0 {
                vec2_x *= -1;
            }
            let vector2 = [vec2_x as f32, -26f32];
            if b.shadow == 0f32 {
                if b.velocity_x.abs() > 1f32 {
                    st.extra_frame_counter += (2f32).min((b.velocity_x * 0.4f32).abs());
                    while st.extra_frame_counter > 6f32 {
                        st.extra_frame_counter -= 6f32;
                        st.extra_frame += 1;
                        if (st.extra_frame > 2 && st.extra_frame < 5) || st.extra_frame > 7 {
                            st.extra_frame = 0;
                        }
                    }
                } else {
                    st.extra_frame_counter += 1f32;
                    while st.extra_frame_counter > 6f32 {
                        st.extra_frame_counter -= 6f32;
                        st.extra_frame += 1;
                        if st.extra_frame > 5 {
                            st.extra_frame = 5;
                        }
                    }
                }
            }
            let (w, h) = (env.size)("Images/Extra_142");
            let mut src6 = frame_rect(w, h, 1, 8, 0, st.extra_frame);
            src6[3] -= 2;
            let tex = named_tex(env, "Images/Extra_142");
            let pos = [position[0] + vector2[0], position[1] + vector2[1]];
            b.push(DrawData::new8(tex, pos, Some(src6), draw_color, num9, origin, scale, effect));
        }
        38 if draw_type == 0 => {
            let num10 = if effect & 1 != 0 { 22 } else { 0 };
            let vector = [num10 as f32, -10f32];
            let (w, h) = (env.size)("Images/Extra_151");
            let tex = named_tex(env, "Images/Extra_151");
            let pos = [position[0] + vector[0], position[1] + vector[1]];
            b.push(DrawData::new8(tex, pos, Some([0, 0, w, h]), draw_color, num9, origin, scale, effect));
            flag2 = true;
        }
        _ => {}
    }

    // The base quad and its glow copy. A missing glow texture repeats the base item (vanilla's `item` is not reset).
    if !flag2 {
        let base_tex = named_tex(env, base_name);
        b.push(DrawData::new8(base_tex.clone(), position, Some(src), draw_color, num9, origin, scale, effect));
        if !glow_name.is_empty() {
            let glow_tex = named_tex(env, glow_name);
            let glow_color = multiply(color, draw_color.a as f32 / 255f32);
            b.push(DrawData::new8(glow_tex, position, Some(src), glow_color, num9, origin, scale, effect));
        } else {
            b.push(DrawData::new8(base_tex, position, Some(src), draw_color, num9, origin, scale, effect));
        }
    }

    // The second switch: 45's dashing glows, 17's golf-cart light, 23's witch broom, 8's drill beams.
    match mt {
        50 if draw_type == 0 => {
            b.push(DrawData::new8(named_tex(env, "Images/Extra_205"), position, Some(src), draw_color, num9, origin, scale, effect));
            wings(b, env, "Images/Extra_206", draw_color);
        }
        45 if draw_type == 0 && b.shadow == 0f32 => {
            let dash_speed = if st.super_cart { 20f32 } else { row.dash_speed };
            if b.velocity_x.abs() > dash_speed * 0.9f32 {
                color = Rgba { r: 255, g: 220, b: 220, a: 200 };
                scale = 1.1f32;
            }
            for _ in 0..2 {
                let dx = env.rand.next_range(-10, 11).unwrap_or(0) as f32 * 0.1f32;
                let dy = env.rand.next_range(-10, 11).unwrap_or(0) as f32 * 0.1f32;
                let position2 = [position[0] + dx, position[1] + dy];
                let src3 = [0, num7 * 3, row.texture_width, num7 - 2];
                let glow_tex = named_tex(env, glow_name);
                b.push(DrawData::new8(glow_tex, position2, Some(src3), color, num9, origin, scale, effect));
            }
        }
        17 if draw_type == 1 => {
            // ShouldGolfCartEmitLight is always true (Mount.cs 4713).
            let src3 = [0, num7 * 3, row.texture_width, num7 - 2];
            let mut c = WHITE;
            c.a = 0;
            let tex = named_tex(env, base_name);
            b.push(DrawData::new8(tex, position, Some(src3), c, num9, origin, scale, effect));
        }
        23 if draw_type == 0 => {
            let (w, h) = (env.size)("Images/Extra_114");
            let mut src4 = frame_rect(w, h, 2, 1, 0, 0);
            let width = src4[2];
            src4[2] -= 2;
            let rot = witch_broom_rotation(b, env, st);
            let vector7 = [position[0] + (29 * b.direction) as f32, position[1] - 4f32];
            let num9b = rot;
            let origin_b = [(src4[2] / 2) as f32, 0f32];
            let floored = [vector7[0].floor(), vector7[1].floor()];
            let tex = named_tex(env, "Images/Extra_114");
            b.push(DrawData::new8(tex.clone(), floored, Some(src4), draw_color, num9b, origin_b, scale, effect));
            let num13 = crate::sky_ambient::to_rotation_vector2(b.misc_counter as f32 / 75f32 * (std::f32::consts::PI * 2f32))[0];
            let color4 = multiply(multiply(Rgba { r: 80, g: 70, b: 40, a: 0 }, num13 / 8f32 + 0.5f32), 0.8f32);
            src4[0] += width;
            for l in 0..4 {
                let dir = crate::sky_ambient::to_rotation_vector2(l as f32 * (std::f32::consts::PI / 2f32));
                let p = [(vector7[0] + dir[0] * num13).floor(), (vector7[1] + dir[1] * num13).floor()];
                b.push(DrawData::new8(tex.clone(), p, Some(src4), color4, num9b, origin_b, scale, effect));
            }
        }
        8 if draw_type == 3 => {
            let diode = st.diode_rotation;
            let p1 = crate::proj_draw_cases_a::rotated_by([36f32, -6f32], diode as f64);
            let p2 = crate::proj_draw_cases_a::rotated_by([36f32, 8f32], diode as f64);
            for beam in st.drill_beams.iter() {
                if beam[0] == -1 && beam[1] == -1 {
                    continue;
                }
                for j in 0..2 {
                    let target = [(beam[0] * 16 + 8) as f32 - env.screen[0] - position[0], (beam[1] * 16 + 8) as f32 - env.screen[1] - position[1]];
                    let (vec6, mut c2) = if j == 0 { (p1, Rgba { r: 100, g: 149, b: 237, a: 255 }) } else { (p2, Rgba { r: 144, g: 238, b: 144, a: 255 }) };
                    c2.a = 128;
                    c2 = multiply(c2, 0.5f32);
                    let v = [target[0] - vec6[0], target[1] - vec6[1]];
                    let rot = v[1].atan2(v[0]);
                    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
                    let pos = [vec6[0] + position[0], vec6[1] + position[1]];
                    let tex = named_tex(env, "Images/MagicPixel");
                    let mut d = DrawData::new4(tex, pos, Some([0, 0, 1, 1]), c2);
                    d.scale = [2f32, len];
                    d.rotation = rot - std::f32::consts::PI / 2f32;
                    d.origin = [0f32, 0f32];
                    d.effect = 0;
                    d.ignore_player_rotation = true;
                    // the shader is the mount's `currentShader` (set by `draw`)
                    b.push(d);
                }
            }
        }
        _ => {}
    }
}

/// `DrawTiedBalloons` (PlayerDrawLayers.cs 2887): the tied balloons of mount 34, drawn with the mount's colour.
fn draw_tied_balloons(b: &mut BodyDraw, env: &mut BodyEnv<'_>, st: &MountState) {
    if b.mount_type != 34 || !b.mount_active {
        return;
    }
    let (w, h) = (env.size)("Images/Extra_141");
    let frame_y = ((env.global_time * 3f32 + b.player_position[0] / 50f32) as i32) % 3;
    let src = frame_rect(w, h, 1, 3, 0, frame_y);
    let origin = [(src[2] / 2) as f32, src[3] as f32];
    let vector = [0f32, 4f32];
    let rotation = (0f32 - b.velocity_x) * 0.1f32 - b.full_rotation;
    let pos = [st.mounted_center[0] + vector[0] - env.screen[0], st.mounted_center[1] + vector[1] - env.screen[1]];
    let tex = named_tex(env, "Images/Extra_141");
    b.push(DrawData::new8(tex, pos, Some(src), b.color_mount, rotation, origin, 1f32, b.player_effect));
}

/// `DrawPlayer_23_MountFront` (PlayerDrawLayers.cs 3010): the mount's front sheet (drawType 2), then its front extra sheet
/// (drawType 3) unless the mount is 54.
pub fn draw_23_mount_front(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !b.mount_active {
        return;
    }
    let mut st = std::mem::take(&mut b.mount);
    draw(b, env, 2, &mut st);
    if b.mount_type == 54 {
        // mountHandlesHeadDraw (PlayerDrawLayers.cs 3017): the velociraptor's head and face come here, then no drawType 3.
        crate::player_head::draw_21_head_mounted(b, env);
        crate::player_head::draw_22_face_acc_mounted(b, env);
        crate::player_acc::front_part_at_the_neck(b, env);
    } else {
        draw(b, env, 3, &mut st);
    }
    b.mount = st;
}

/// `Player.RotatedRelativePoint(pos, reverseRotation, addGfxOffY)` (Player.cs 4209) for a mounted player: the snapshot's
/// `gfxOffY`, `fullRotation` and `mount.PlayerOffset`. A sleeping or sitting rider has more offsets: not ported (the trail
/// checks for them).
pub(crate) fn rotated_relative_point(b: &BodyDraw, mut pos: [f32; 2], reverse: bool, add_gfx_off_y: bool) -> [f32; 2] {
    let num = if reverse { -b.full_rotation } else { b.full_rotation };
    let bottom = [b.position[0] + (b.width / 2) as f32, b.position[1] + b.height as f32];
    let vector = [bottom[0], bottom[1] + b.gfx_off_y];
    let num2 = b.mount_playeroffset / 2 + 4;
    let vector2 = add([0f32, -(num2 as f32)], rotated_by([0f32, num2 as f32], num));
    if add_gfx_off_y {
        pos[1] += b.gfx_off_y;
    }
    add(add(vector, rotated_by(sub(pos, vector), num)), vector2)
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    (dx * dx + dy * dy).sqrt()
}

/// `Vector2.RotatedBy` (the cosine and sine as floats of the double angle).
fn rotated_by(v: [f32; 2], radians: f32) -> [f32; 2] {
    let (s, c) = ((radians as f64).sin() as f32, (radians as f64).cos() as f32);
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// `DrawMeowcartTrail` (PlayerDrawLayers.cs 2964): the mount 33 cart's trail, not in a shadow pass. One quad of sheet 250
/// per advanced-shadow segment (the last 20), its colour faded by the segment's age and by the distance travelled.
fn draw_meowcart_trail(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if b.mount_type != 33 || b.shadow > 0f32 {
        return;
    }
    if b.is_sitting || b.is_sleeping {
        b.unported.push("meowcart trail with a sitting or sleeping rider (RotatedRelativePoint offsets: not ported)");
        return;
    }
    let num = (b.adv_shadow_count - 1).min(20);
    let mut num2 = 0f32;
    for k in (1..=num).rev() {
        num2 += distance(b.adv_shadow_pos[k as usize], b.adv_shadow_pos[(k - 1) as usize]);
    }
    let num4 = (num2 / 160f32).clamp(0f32, 1f32);
    let Some(t) = named_tex(env, "Images/Projectile_250") else {
        b.unported.push("meowcart trail: Projectile_250 not loaded");
        return;
    };
    let origin = [(t.w / 2) as f32, 0f32];
    let vector = [b.width as f32 / 2f32, b.height as f32 / 2f32];
    let vector2 = [(-b.direction * 10) as f32, 15f32];
    let white = Rgba { r: 255, g: 255, b: 255, a: 127 };
    let center = add(b.position, vector);
    let vector4 = sub(rotated_relative_point(b, add(center, vector2), false, true), b.position);
    for k in (1..=num).rev() {
        let pos = rotated_relative_point(b, add(b.adv_shadow_pos[k as usize], vector4), true, false);
        let pos2 = rotated_relative_point(b, add(b.adv_shadow_pos[(k - 1) as usize], vector4), true, false);
        let rotation = (pos2[1] - pos[1]).atan2(pos2[0] - pos[0]) - std::f32::consts::FRAC_PI_2;
        let num6 = distance(pos, pos2);
        let mut num7 = 1f32 - k as f32 / num as f32;
        num7 *= num7;
        let colour = multiply(multiply(white, num7), num4);
        let mut dd = DrawData::new8(Some(t.clone()), sub(pos, env.screen), None, colour, rotation, origin, 1f32, b.player_effect);
        dd.scale = [1.5f32, num6 / t.h as f32];
        b.push(dd);
    }
}

/// `DrawPlayer_02_MountBehindPlayer` (PlayerDrawLayers.cs 219): the meowcart trail (mount 33), the tied balloons, then the
/// mount's back sheets (drawType 0 and 1).
pub fn draw_02_mount_behind_player(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    if !b.mount_active {
        return;
    }
    let mut st = std::mem::take(&mut b.mount);
    draw_meowcart_trail(b, env);
    draw_tied_balloons(b, env, &st);
    draw(b, env, 0, &mut st);
    draw(b, env, 1, &mut st);
    b.mount = st;
}

