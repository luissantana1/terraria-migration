//! Liquid drawing: `LiquidRenderer.InternalPrepareDraw` / `DrawNormalLiquids` / `DrawShimmer` (the liquid passes
//! `Main.DrawLiquid` runs behind and in front of the tiles) and `TileDrawing.DrawTile_LiquidBehindTile` /
//! `DrawPartialLiquid` (liquid drawn behind sloped, half and partial blocks).
//!
//! Per frame, from [`DrawEnv`]: the fade between two waters (`liquid_alpha`), the lava's opacity and the animation clocks.
//! The wave mask is the client's (`trs_client::water`), the lava bubbles are its particles' (`tile_particles`).
//!
//! Vanilla keeps its caches between frames and does not clear every field each frame (`Opacity`, `VisibleType` and
//! the edges of cells it skips keep last frame's values). Here every call starts from zeroed caches, which is what a
//! camera that has not moved since the caches were allocated reads too.
//!
//! Each corner has its colour; [`flat`] is their mean, for draws that take one.

use super::{color_mul, Area, DrawCmd, DrawEnv, Tex};
use crate::tables::{main, tile_sets};
use crate::{Tile, World};

/// `LiquidRenderer.WATERFALL_LENGTH`.
const WATERFALL_LENGTH: [i32; 4] = [10, 3, 2, 10];
/// `LiquidRenderer.DEFAULT_OPACITY`.
const DEFAULT_OPACITY: [f32; 4] = [0.6, 0.95, 0.95, 0.75];
/// `Main.tileBatch.Draw` corner order: top left, top right, bottom left, bottom right.
type Corners = [[u8; 4]; 4];

/// `LiquidRenderer._liquidTextures[n]`, which vanilla loads from `Images/Misc/water_{n}` (not `TextureAssets.Liquid`).
/// [`Tex`] has no variant for that sheet yet, so this stands in with `Tex::Liquid(n)` until one exists.
pub(crate) fn water_tex(n: i32) -> Tex {
    Tex::Water(n as u16)
}

/// `TextureAssets.LiquidSlope[n]` (`Images/LiquidSlope_{n}`). [`Tex`] has no variant for it yet, so this stands in
/// with `Tex::Liquid(n)` until one exists.
pub(crate) fn liquid_slope_tex(n: i32) -> Tex {
    Tex::LiquidSlope(n as u16)
}

/// `LiquidRenderer.LiquidCache`.
#[derive(Clone, Copy, Debug, Default)]
struct LiquidCache {
    liquid_level: f32,
    visible_liquid_level: f32,
    opacity: f32,
    is_solid: bool,
    is_half_brick: bool,
    has_liquid: bool,
    has_visible_liquid: bool,
    has_wall: bool,
    frame_offset: (i32, i32),
    has_left_edge: bool,
    has_right_edge: bool,
    has_top_edge: bool,
    has_bottom_edge: bool,
    left_wall: f32,
    right_wall: f32,
    bottom_wall: f32,
    top_wall: f32,
    visible_left_wall: f32,
    visible_right_wall: f32,
    visible_bottom_wall: f32,
    visible_top_wall: f32,
    ty: u8,
    visible_type: u8,
}

/// `LiquidRenderer.LiquidDrawCache`.
#[derive(Clone, Copy, Debug, Default)]
struct LiquidDrawCache {
    source: [i32; 4],
    liquid_offset: [f32; 2],
    is_visible: bool,
    opacity: f32,
    ty: u8,
    is_surface_liquid: bool,
}

/// `LiquidRenderer.SpecialLiquidDrawCache`: a shimmer cell, with its cache-rectangle coordinates.
#[derive(Clone, Copy, Debug)]
struct SpecialLiquidDrawCache {
    x: i32,
    y: i32,
    draw: LiquidDrawCache,
}

/// What `InternalPrepareDraw` leaves behind for the draw calls.
struct Prepared {
    /// `_drawArea`: x, y, width, height.
    area: (i32, i32, i32, i32),
    /// `_drawCache`, column-major over the draw area.
    draw_cache: Vec<LiquidDrawCache>,
    /// `_drawCacheForShimmer` up to its terminator.
    shimmer: Vec<SpecialLiquidDrawCache>,
}

fn tile_at(world: &World, x: i32, y: i32) -> Option<&Tile> {
    world.in_bounds(x, y).then(|| world.tile(x, y))
}

/// `WorldGen.SolidOrSlopedTile(tile)` (platforms excluded).
fn solid_or_sloped_tile(t: &Tile) -> bool {
    let ty = t.tile_type as u32;
    t.active() && main::TILE_SOLID.has(ty) && !main::TILE_SOLID_TOP.has(ty) && !t.in_active()
}

/// `WorldGen.SolidTile(i, j)`; outside the world is the caught exception (false).
fn solid_tile(world: &World, i: i32, j: i32) -> bool {
    let Some(t) = tile_at(world, i, j) else {
        return false;
    };
    let ty = t.tile_type as u32;
    t.active()
        && main::TILE_SOLID.has(ty)
        && !main::TILE_SOLID_TOP.has(ty)
        && !t.half_brick()
        && t.slope() == 0
        && !t.in_active()
}

/// `Main.IsLiquidStyleWater`.
fn is_liquid_style_water(style: i32) -> bool {
    style != 1 && style != 11 && style != 14
}

/// `Main.liquidAlpha[style]`.
fn liquid_alpha(env: &DrawEnv, style: i32, water_style: i32) -> f32 {
    if let Some(a) = env.liquid_alpha {
        a[style as usize]
    } else if style == water_style {
        1.0
    } else {
        0.0
    }
}

/// FNA's `new Color(Vector4)` (the game's own FNA.dll, IL read 2026-12-15): each channel is
/// `(byte)Clamp(c * 255f, 0f, 255f)`, float arithmetic, truncated toward zero (not rounded).
fn color_from_vec4(v: [f32; 4]) -> [u8; 4] {
    v.map(|c| (c * 255.0).clamp(0.0, 255.0) as u8)
}

/// `Color.ToVector4()`.
fn to_vec4(c: [u8; 4]) -> [f32; 4] {
    c.map(|v| v as f32 / 255.0)
}

/// One colour for the four corners: their rounded mean (identical corners give themselves back).
fn flat(c: Corners) -> [u8; 4] {
    std::array::from_fn(|i| ((c.iter().map(|k| k[i] as u32).sum::<u32>() + 2) / 4) as u8)
}

/// `Utils.Remap(float, …, clamped: true)`.
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = if from_min < from_max {
        if v < from_min {
            0.0
        } else if v > from_max {
            1.0
        } else {
            (v - from_min) / (from_max - from_min)
        }
    } else if v < from_max {
        1.0
    } else if v > from_min {
        0.0
    } else {
        (v - from_min) / (from_max - from_min)
    };
    to_min + (to_max - to_min) * t
}

/// `Main.hue2rgb`.
fn hue2rgb(mut c: f64, t1: f64, t2: f64) -> f64 {
    if c < 0.0 {
        c += 1.0;
    }
    if c > 1.0 {
        c -= 1.0;
    }
    if 6.0 * c < 1.0 {
        return t1 + (t2 - t1) * 6.0 * c;
    }
    if 2.0 * c < 1.0 {
        return t2;
    }
    if 3.0 * c < 2.0 {
        return t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0;
    }
    t1
}

/// `Main.hslToRgb(hue, saturation, luminosity)` with alpha 255.
pub(super) fn hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32) -> [u8; 4] {
    if saturation == 0.0 {
        let v = (luminosity as f64 * 255.0).round_ties_even() as u8;
        return [v, v, v, 255];
    }
    let num = hue as f64;
    let num2 = if (luminosity as f64) < 0.5 {
        luminosity as f64 * (1.0 + saturation as f64)
    } else {
        (luminosity + saturation - luminosity * saturation) as f64
    };
    let t = 2.0 * luminosity as f64 - num2;
    let r = hue2rgb(num + 1.0 / 3.0, t, num2);
    let g = hue2rgb(num, t, num2);
    let b = hue2rgb(num - 1.0 / 3.0, t, num2);
    [
        (r * 255.0).round_ties_even() as u8,
        (g * 255.0).round_ties_even() as u8,
        (b * 255.0).round_ties_even() as u8,
        255,
    ]
}

/// `Main.rgbToHsl` (Main.cs 49049).
pub(super) fn rgb_to_hsl(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((most + least) / 2.0, most - least);
    if d == 0.0 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 { d / (2.0 - most - least) } else { d / (most + least) };
    let h = if most == b {
        (r - g) / d + 4.0
    } else if most == g {
        (b - r) / d + 2.0
    } else {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    };
    [h / 6.0, s, l]
}

/// `LiquidRenderer.GetShimmerWave`.
fn shimmer_wave(x: f32, y: f32, time: f64) -> f32 {
    ((((x + y / 6.0) / 10.0) as f64 - time / 360.0) * 6.2831854820251465).sin() as f32
}

/// `LiquidRenderer.GetShimmerBaseColor`: `Vector4.Lerp` between the two shimmer tints.
fn shimmer_base_color(x: f32, y: f32, time: f64) -> [f32; 4] {
    let a = [165.0 / 255.0, 130.0 / 255.0, 14.0 / 15.0, 1.0f32];
    let b = [205.0 / 255.0, 205.0 / 255.0, 1.0, 1.0f32];
    let t = 0.1 + shimmer_wave(x, y, time) * 0.4;
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// `LiquidRenderer.SimpleWhiteNoise`.
fn simple_white_noise(x: u32, y: u32) -> u32 {
    let x = 36469u32.wrapping_mul(x & 0xFFFF).wrapping_add(x >> 16);
    let y = 18012u32.wrapping_mul(y & 0xFFFF).wrapping_add(y >> 16);
    (x << 16).wrapping_add(y)
}

/// `LiquidRenderer.GetShimmerGlitterOpacity`.
fn shimmer_glitter_opacity(top: bool, x: f32, y: f32, time: f64) -> f32 {
    if top {
        return 0.5;
    }
    let wave = ((((x + y / 6.0) / 10.0) as f64 - time / 360.0) * 6.2831854820251465).sin() as f32;
    let num = remap(wave, -0.5, 1.0, 0.0, 0.35);
    let noise = simple_white_noise(x as u32, y as u32) as f32 / 10.0;
    let num2 = (noise as f64 + time / 180.0).sin() as f32;
    remap(num * num2, 0.0, 0.5, 0.0, 1.0)
}

/// `LiquidRenderer.GetShimmerGlitterColor` at `Main.timeForVisualEffects` = `time` (a server clock for the player layers).
pub fn shimmer_glitter_color_at(top: bool, x: f32, y: f32, time: f64) -> [u8; 4] {
    let hue = ((((x + y / 6.0) as f64 + time / 30.0) / 6.0) as f32) % 1.0;
    let mut color = hsl_to_rgb(hue, 1.0, 0.5);
    color[3] = 0;
    let o = shimmer_glitter_opacity(top, x, y, time);
    // `new Color(color.ToVector4() * opacity)`: the Vector4 constructor casts each channel to a byte (truncates).
    to_vec4(color).map(|c| ((c * o) * 255.0).clamp(0.0, 255.0) as u8).into()
}

/// `LiquidRenderer.GetShimmerFrame`.
fn shimmer_frame(top: bool, mut x: f32, mut y: f32, time: f64) -> i32 {
    x += 0.5;
    y += 0.5;
    let mut num = ((x + y / 6.0) / 10.0) as f64 - time / 360.0;
    if !top {
        num += (x + y) as f64;
    }
    ((num as i32) % 16 + 16) % 16
}

/// `LiquidRenderer.SetShimmerVertexColors`: the light is replaced by white × opacity × the shimmer tint per corner.
pub(crate) fn shimmer_vertex_colors(opacity: f32, x: i32, y: i32, time: f64) -> Corners {
    let base = color_mul([255; 4], opacity);
    let corner = |cx: i32, cy: i32| {
        let tint = shimmer_base_color(cx as f32, cy as f32, time);
        let v = to_vec4(base);
        color_from_vec4(std::array::from_fn(|i| v[i] * tint[i]))
    };
    [corner(x, y), corner(x + 1, y), corner(x, y + 1), corner(x + 1, y + 1)]
}

/// `LiquidRenderer.SetShimmerVertexColors_Sparkle`.
pub(crate) fn shimmer_sparkle_colors(opacity: f32, x: i32, y: i32, top: bool, time: f64) -> Corners {
    let corner = |cx: i32, cy: i32| color_mul(shimmer_glitter_color_at(top, cx as f32, cy as f32, time), opacity);
    [corner(x, y), corner(x + 1, y), corner(x, y + 1), corner(x + 1, y + 1)]
}

/// `LiquidRenderer.InternalPrepareDraw`. The cache covers the draw area plus a 2-cell margin (`CACHE_PADDING`),
/// column-major, with one leading spare cell (`_cache[0]`) that the first cell's "above" read lands on.
fn prepare(world: &World, area: Area) -> Prepared {
    let (dx, dy) = (area.x0, area.y0);
    let (dw, dh) = ((area.x1 - area.x0).max(0), (area.y1 - area.y0).max(0));
    let (rx, ry, rw, rh) = (dx - 2, dy - 2, dw + 4, dh + 4);
    // Nothing wet: nothing to draw, and most of the views under the ground are so.
    let wet = |i: i32| (ry..ry + rh).any(|j| tile_at(world, i, j).is_some_and(|t| t.liquid != 0));
    if !(rx..rx + rw).any(wet) {
        return Prepared { area: (dx, dy, dw, dh), draw_cache: vec![LiquidDrawCache::default(); (dw * dh) as usize], shimmer: Vec::new() };
    }
    let h = rh as usize;
    let mut c = vec![LiquidCache::default(); (rw * rh) as usize + 1];
    let at = |k: i32, l: i32| 1 + (k * rh + l) as usize;
    let empty = Tile::default();

    // Read the tiles.
    let mut p = 1;
    for i in rx..rx + rw {
        for j in ry..ry + rh {
            let t = tile_at(world, i, j).unwrap_or(&empty);
            let prev = c[p - 1];
            let cell = &mut c[p];
            cell.liquid_level = t.liquid as i32 as f32 / 255.0;
            cell.is_half_brick = t.half_brick() && prev.has_liquid && !tile_sets::PLATFORMS.has(t.tile_type as u32);
            cell.is_solid = solid_or_sloped_tile(t);
            cell.has_liquid = t.liquid != 0;
            cell.visible_liquid_level = 0.0;
            cell.has_wall = t.wall != 0;
            cell.ty = t.liquid_type();
            if cell.is_half_brick && !cell.has_liquid {
                cell.ty = prev.ty;
            }
            p += 1;
        }
    }

    // Visible level: empty cells between two liquid cells take their mean.
    for k in 2..rw - 2 {
        for l in 2..rh - 2 {
            let p = at(k, l);
            let num2;
            if c[p].is_half_brick && c[p - 1].has_liquid {
                num2 = 1.0;
            } else if !c[p].has_liquid {
                let (up, down, left, right) = (c[p - 1], c[p + 1], c[p - h], c[p + h]);
                let mut v = 0.0f32;
                if up.has_liquid && down.has_liquid && up.ty == down.ty && !up.is_solid && !down.is_solid {
                    v = up.liquid_level + down.liquid_level;
                    c[p].ty = up.ty;
                }
                if left.has_liquid && right.has_liquid && left.ty == right.ty && !left.is_solid && !right.is_solid {
                    v = v.max(left.liquid_level + right.liquid_level);
                    c[p].ty = left.ty;
                }
                num2 = v * 0.5;
            } else {
                num2 = c[p].liquid_level;
            }
            c[p].visible_liquid_level = num2;
            c[p].has_visible_liquid = num2 != 0.0;
        }
    }

    // Opacity and the fading trail below each liquid cell; solid cells hide theirs. Vanilla stops 10 rows short of
    // the cache bottom (`rectangle.Height - 10`).
    for m in 0..rw {
        for n in 0..rh - 10 {
            let p = at(m, n);
            if c[p].has_visible_liquid && (!c[p].is_solid || c[p].is_half_brick) {
                let ty = c[p].ty;
                c[p].opacity = 1.0;
                c[p].visible_type = ty;
                let len = WATERFALL_LENGTH[ty as usize];
                let num3 = 1.0 / (len + 1) as f32;
                let mut num4 = 1.0f32;
                for num5 in 1..=len as usize {
                    num4 -= num3;
                    if c[p + num5].is_solid {
                        break;
                    }
                    let level = c[p].visible_liquid_level;
                    let below = &mut c[p + num5];
                    below.visible_liquid_level = below.visible_liquid_level.max(level * num4);
                    below.opacity = num4;
                    below.visible_type = ty;
                }
            }
            if c[p].is_solid && !c[p].is_half_brick {
                c[p].visible_liquid_level = 1.0;
                c[p].has_visible_liquid = false;
            } else {
                c[p].has_visible_liquid = c[p].visible_liquid_level != 0.0;
            }
        }
    }

    // Edges, wall positions and the frame in the liquid sheet.
    for k in 2..rw - 2 {
        for l in 2..rh - 2 {
            let p = at(k, l);
            if !c[p].has_visible_liquid {
                let cell = &mut c[p];
                cell.has_left_edge = false;
                cell.has_top_edge = false;
                cell.has_right_edge = false;
                cell.has_bottom_edge = false;
                continue;
            }
            let (up, down, left, right) = (c[p - 1], c[p + 1], c[p - h], c[p + h]);
            let mut num8 = 0.0f32;
            let mut num9 = 1.0f32;
            let mut num10 = 0.0f32;
            let mut num11 = 1.0f32;
            let level = c[p].visible_liquid_level;
            if !up.has_visible_liquid {
                num10 += down.visible_liquid_level * (1.0 - level);
            }
            if !down.has_visible_liquid && !down.is_solid && !down.is_half_brick {
                num11 -= up.visible_liquid_level * (1.0 - level);
            }
            if !left.has_visible_liquid && !left.is_solid && !left.is_half_brick {
                num8 += right.visible_liquid_level * (1.0 - level);
            }
            if !right.has_visible_liquid && !right.is_solid && !right.is_half_brick {
                num9 -= left.visible_liquid_level * (1.0 - level);
            }
            let cell = &mut c[p];
            cell.left_wall = num8;
            cell.right_wall = num9;
            cell.bottom_wall = num11;
            cell.top_wall = num10;
            let mut zero = (0, 0);
            cell.has_top_edge = (!up.has_visible_liquid && !up.is_solid) || num10 != 0.0;
            cell.has_bottom_edge = (!down.has_visible_liquid && !down.is_solid) || num11 != 1.0;
            cell.has_left_edge = (!left.has_visible_liquid && !left.is_solid) || num8 != 0.0;
            cell.has_right_edge = (!right.has_visible_liquid && !right.is_solid) || num9 != 1.0;
            if !cell.has_left_edge {
                if cell.has_right_edge {
                    zero.0 += 32;
                } else {
                    zero.0 += 16;
                }
            }
            if cell.has_left_edge && cell.has_right_edge {
                zero.0 = 16;
                zero.1 += 32;
                if cell.has_top_edge {
                    zero.1 = 16;
                }
            } else if !cell.has_top_edge {
                if !cell.has_left_edge && !cell.has_right_edge {
                    zero.1 += 48;
                } else {
                    zero.1 += 16;
                }
            }
            if zero.1 == 16 && (cell.has_left_edge ^ cell.has_right_edge) && (l + ry) % 2 == 0 {
                zero.1 += 16;
            }
            cell.frame_offset = zero;
        }
    }

    // Smooth the walls with the neighbours along the edge.
    for k in 2..rw - 2 {
        for l in 2..rh - 2 {
            let p = at(k, l);
            if !c[p].has_visible_liquid {
                continue;
            }
            let (up, down, left, right) = (c[p - 1], c[p + 1], c[p - h], c[p + h]);
            let cell = &mut c[p];
            cell.visible_left_wall = cell.left_wall;
            cell.visible_right_wall = cell.right_wall;
            cell.visible_top_wall = cell.top_wall;
            cell.visible_bottom_wall = cell.bottom_wall;
            if up.has_visible_liquid && down.has_visible_liquid {
                if cell.has_left_edge {
                    cell.visible_left_wall = (cell.left_wall * 2.0 + up.left_wall + down.left_wall) * 0.25;
                }
                if cell.has_right_edge {
                    cell.visible_right_wall = (cell.right_wall * 2.0 + up.right_wall + down.right_wall) * 0.25;
                }
            }
            if left.has_visible_liquid && right.has_visible_liquid {
                if cell.has_top_edge {
                    cell.visible_top_wall = (cell.top_wall * 2.0 + left.top_wall + right.top_wall) * 0.25;
                }
                if cell.has_bottom_edge {
                    cell.visible_bottom_wall = (cell.bottom_wall * 2.0 + left.bottom_wall + right.bottom_wall) * 0.25;
                }
            }
        }
    }

    // Surface corners: one-sided top edges follow their neighbours; cells above a thin column snap to a side.
    for k in 2..rw - 2 {
        for l in 2..rh - 2 {
            let p = at(k, l);
            if !c[p].has_liquid {
                continue;
            }
            let (down, left, right) = (c[p + 1], c[p - h], c[p + h]);
            let cell = &mut c[p];
            if cell.has_top_edge && !cell.has_bottom_edge && (cell.has_left_edge ^ cell.has_right_edge) {
                if cell.has_right_edge {
                    cell.visible_right_wall = down.visible_right_wall;
                    cell.visible_top_wall = left.visible_top_wall;
                } else {
                    cell.visible_left_wall = down.visible_left_wall;
                    cell.visible_top_wall = right.visible_top_wall;
                }
            } else if down.frame_offset.0 == 16 && down.frame_offset.1 == 32 {
                if cell.visible_left_wall > 0.5 {
                    cell.visible_left_wall = 0.0;
                    cell.frame_offset = (0, 0);
                } else if cell.visible_right_wall < 0.5 {
                    cell.visible_right_wall = 1.0;
                    cell.frame_offset = (32, 0);
                }
            }
        }
    }

    // Inner corners: an edgeless cell under a neighbour's top edge takes a corner frame.
    for k in 2..rw - 2 {
        for l in 2..rh - 2 {
            let p = at(k, l);
            if !c[p].has_liquid {
                continue;
            }
            let (up, left, right) = (c[p - 1], c[p - h], c[p + h]);
            let cell = &mut c[p];
            if !cell.has_bottom_edge && !cell.has_left_edge && !cell.has_top_edge && !cell.has_right_edge {
                if left.has_top_edge && up.has_left_edge {
                    cell.frame_offset.0 = 4.max((16.0 - up.visible_left_wall * 16.0) as i32) - 4;
                    cell.frame_offset.1 = 48 + 4.max((16.0 - left.visible_top_wall * 16.0) as i32) - 4;
                    cell.visible_left_wall = 0.0;
                    cell.visible_top_wall = 0.0;
                    cell.visible_right_wall = 1.0;
                    cell.visible_bottom_wall = 1.0;
                } else if right.has_top_edge && up.has_right_edge {
                    cell.frame_offset.0 = 32 - 16.min((up.visible_right_wall * 16.0) as i32 - 4);
                    cell.frame_offset.1 = 48 + 4.max((16.0 - right.visible_top_wall * 16.0) as i32) - 4;
                    cell.visible_left_wall = 0.0;
                    cell.visible_top_wall = 0.0;
                    cell.visible_right_wall = 1.0;
                    cell.visible_bottom_wall = 1.0;
                }
            }
        }
    }

    // The draw cache (the wave mask written alongside it in vanilla is skipped).
    let mut draw_cache = vec![LiquidDrawCache::default(); (dw * dh) as usize];
    let mut d = 0;
    for k in 2..rw - 2 {
        for l in 2..rh - 2 {
            let cell = c[at(k, l)];
            if cell.has_visible_liquid {
                let num20 = 0.75f32.min(cell.visible_left_wall);
                let num21 = 0.25f32.max(cell.visible_right_wall);
                let num22 = 0.75f32.min(cell.visible_top_wall);
                let mut num23 = 0.25f32.max(cell.visible_bottom_wall);
                if cell.is_half_brick && cell.is_solid && num23 > 0.5 {
                    num23 = 0.5;
                }
                let e = &mut draw_cache[d];
                e.is_visible = cell.has_wall || !cell.is_half_brick || !cell.has_liquid || !(cell.liquid_level < 1.0);
                e.source = [
                    (16.0 - num21 * 16.0) as i32 + cell.frame_offset.0,
                    (16.0 - num23 * 16.0) as i32 + cell.frame_offset.1,
                    ((num21 - num20) * 16.0).ceil() as i32,
                    ((num23 - num22) * 16.0).ceil() as i32,
                ];
                e.is_surface_liquid = cell.frame_offset == (16, 0) && (l + ry) as f64 > world.world_surface - 40.0;
                e.opacity = cell.opacity;
                e.liquid_offset = [(num20 * 16.0).floor(), (num22 * 16.0).floor()];
                e.ty = cell.visible_type;
            } else {
                draw_cache[d].is_visible = false;
            }
            d += 1;
        }
    }

    // Shimmer cells move to their own list (drawn by `DrawShimmer`).
    let mut shimmer = Vec::new();
    let mut d = 0;
    for k in 2..rw - 2 {
        for l in 2..rh - 2 {
            let e = &mut draw_cache[d];
            if e.is_visible && e.ty == 3 {
                shimmer.push(SpecialLiquidDrawCache { x: k, y: l, draw: *e });
                e.is_visible = false;
            }
            d += 1;
        }
    }

    Prepared {
        area: (dx, dy, dw, dh),
        draw_cache,
        shimmer,
    }
}

/// `Main.DrawTileInWater`: a lily pad (tile 518) floats on its cell's liquid. Vanilla draws it with `spriteBatch`,
/// which flushes after the liquid's `tileBatch`, so these go to `late` and land after the pass's liquid quads.
fn draw_tile_in_water(world: &World, env: &DrawEnv, x: i32, y: i32, late: &mut Vec<DrawCmd>) {
    let Some(t) = tile_at(world, x, y) else {
        return;
    };
    if !t.active() || t.tile_type != 518 {
        return;
    }
    let mut num = t.liquid as i32 / 16;
    num -= 3;
    if solid_tile(world, x, y - 1) && num > 8 {
        num = 8;
    }
    late.push(DrawCmd { pieces: None, paint: None,
 corners: None,
 size: None,
        tex: Tex::Tile(518),
        src: [t.frame_x as i32, t.frame_y as i32, 16, 16],
        pos: [(x * 16) as f32, (y * 16 - num) as f32],
        color: env.light(x, y),
        flip_x: false,
    });
}

/// `LiquidRenderer.DrawNormalLiquids`.
#[allow(clippy::too_many_arguments)]
fn draw_normal_liquids(
    world: &World,
    env: &DrawEnv,
    prep: &Prepared,
    water_style: i32,
    background: bool,
    global_alpha: f32,
    water_only: bool,
    out: &mut Vec<DrawCmd>,
    late: &mut Vec<DrawCmd>,
) {
    let (dx, dy, dw, dh) = prep.area;
    let mut d = 0;
    for i in dx..dx + dw {
        for j in dy..dy + dh {
            let e = prep.draw_cache[d];
            d += 1;
            if !e.is_visible || (water_only && e.ty != 0) {
                continue;
            }
            let mut src = e.source;
            if e.is_surface_liquid {
                src[1] = 1280;
            } else if src[0] == 16 {
                src[1] += env.anim.waterfall_frame() * 80;
            } else {
                src[1] += env.anim.liquid_frame() * 80;
            }
            let mut num = e.opacity
                * if background {
                    1.0
                } else {
                    DEFAULT_OPACITY[e.ty as usize]
                };
            let mut num2 = e.ty as i32;
            match num2 {
                0 => {
                    num2 = water_style;
                    num *= global_alpha;
                }
                1 => num *= env.lava_opacity,
                2 => num2 = 11,
                _ => {}
            }
            num = num.min(1.0);
            // `Lighting.GetCornerColors(i, j)` times the opacity, per corner (LiquidRenderer.cs 666-670).
            let corners: Corners = env.corner_colors(i, j).map(|c| color_mul(c, num));
            let color = flat(corners);
            draw_tile_in_water(world, env, i, j, late);
            out.push(DrawCmd { pieces: None, paint: None,
 corners: Some(corners),
 size: None,
                tex: water_tex(num2),
                src,
                pos: [
                    (i << 4) as f32 + e.liquid_offset[0],
                    (j << 4) as f32 + e.liquid_offset[1],
                ],
                color,
                flip_x: false,
            });
        }
    }
}

/// `LiquidRenderer.DrawShimmer`: the shimmer quad, then on most cells a sparkle quad from the sheet's right half.
fn draw_shimmer(
    world: &World,
    env: &DrawEnv,
    prep: &Prepared,
    background: bool,
    out: &mut Vec<DrawCmd>,
    late: &mut Vec<DrawCmd>,
) {
    let (dx, dy, _, _) = prep.area;
    let tex = water_tex(14);
    let time = env.anim.time_for_visual_effects;
    for s in &prep.shimmer {
        let e = s.draw;
        let mut src = e.source;
        if e.is_surface_liquid {
            src[1] = 1280;
        } else {
            src[1] += env.anim.liquid_frame() * 80;
        }
        let val = (e.opacity * if background { 1.0 } else { 0.75 }).min(1.0);
        let x = s.x + dx - 2;
        let y = s.y + dy - 2;
        let pos = [
            (x << 4) as f32 + e.liquid_offset[0],
            (y << 4) as f32 + e.liquid_offset[1],
        ];
        let colors = shimmer_vertex_colors(val, x, y, time);
        draw_tile_in_water(world, env, x, y, late);
        out.push(DrawCmd { pieces: None, paint: None,
 corners: Some(colors),
 size: None,
            tex,
            src,
            pos,
            color: flat(colors),
            flip_x: false,
        });
        let mut src = e.source;
        let top = src[0] != 16 || src[1] % 80 != 48;
        if top || (x + y) % 2 == 0 {
            src[0] += 48;
            src[1] += 80 * shimmer_frame(top, x as f32, y as f32, time);
            let colors = shimmer_sparkle_colors(e.opacity, x, y, top, time);
            out.push(DrawCmd { pieces: None, paint: None,
 corners: Some(colors),
 size: None,
                tex,
                src,
                pos,
                color: flat(colors),
                flip_x: false,
            });
        }
    }
}

/// `TileDrawing.DrawPartialLiquid`. `size` is vanilla's `ref liquidSize`: the slope shift stays for later calls.
fn draw_partial_liquid(
    behind_blocks: bool,
    t: &Tile,
    pos: [f32; 2],
    size: &mut [i32; 4],
    liquid_type: i32,
    colors: Corners,
    out: &mut Vec<DrawCmd>,
) {
    let num = t.slope() as i32;
    let flag = behind_blocks && !tile_sets::BLOCKS_WATER_DRAWING_BEHIND_SELF.has(t.tile_type as u32);
    let tex = if flag || num == 0 {
        Tex::Liquid(liquid_type as u16)
    } else {
        size[0] += 18 * (num - 1);
        liquid_slope_tex(liquid_type)
    };
    out.push(DrawCmd { pieces: None, paint: None,
 corners: Some(colors),
 size: None,
        tex,
        src: *size,
        pos,
        color: flat(colors),
        flip_x: false,
    });
}

/// Liquid type → `num10` texture index or the water flag, as each `switch (liquidType())` in
/// `DrawTile_LiquidBehindTile`.
fn note_liquid(liquid_type: u8, water: &mut bool, tex: &mut i32) {
    match liquid_type {
        0 => *water = true,
        1 => *tex = 1,
        2 => *tex = 11,
        3 => *tex = 14,
        _ => {}
    }
}

/// `TileDrawing.DrawTile_LiquidBehindTile`.
fn liquid_behind_tile(
    world: &World,
    env: &DrawEnv,
    solid_layer: bool,
    water_style: i32,
    x: i32,
    y: i32,
    out: &mut Vec<DrawCmd>,
) {
    let Some(t) = tile_at(world, x, y) else {
        return;
    };
    let neighbour = |nx: i32, ny: i32| match tile_at(world, nx, ny) {
        Some(n) if n.tile_type != 379 => (n.liquid as i32, n.liquid_type()),
        _ => (0, 0),
    };
    let (num, num2) = neighbour(x + 1, y);
    let (num3, num4) = neighbour(x - 1, y);
    let (num5, num6) = neighbour(x, y - 1);
    let (num7, num8) = neighbour(x, y + 1);
    let ty = t.tile_type as u32;
    if !t.active()
        || t.in_active()
        || main::TILE_SOLID_TOP.has(ty)
        || (t.half_brick() && (num3 > 160 || num > 160) && env.anim.waterfalls.contains(&(x, y)))
        || (tile_sets::BLOCKS_WATER_DRAWING_BEHIND_SELF.has(ty) && t.slope() == 0)
    {
        return;
    }
    let mut num9 = 0;
    let mut flag = false;
    let mut flag2 = false;
    let mut flag3 = false;
    let mut flag4 = false;
    let mut flag5 = false;
    let mut num10 = 0;
    let mut flag6 = false;
    let num11 = t.slope() as i32;
    let num12 = t.block_type();
    if t.tile_type == 379 && t.liquid > 0 {
        return;
    }
    if t.tile_type == 546 && t.liquid > 0 {
        flag5 = true;
        flag4 = true;
        flag = true;
        flag2 = true;
        note_liquid(t.liquid_type(), &mut flag6, &mut num10);
        num9 = t.liquid as i32;
    } else {
        if t.liquid > 0 && num12 != 0 && (num12 != 1 || t.liquid > 160) {
            flag5 = true;
            note_liquid(t.liquid_type(), &mut flag6, &mut num10);
            if t.liquid as i32 > num9 {
                num9 = t.liquid as i32;
            }
        }
        if num3 > 0 && num11 != 1 && num11 != 3 {
            flag = true;
            note_liquid(num4, &mut flag6, &mut num10);
            if num3 > num9 {
                num9 = num3;
            }
        }
        if num > 0 && num11 != 2 && num11 != 4 {
            flag2 = true;
            note_liquid(num2, &mut flag6, &mut num10);
            if num > num9 {
                num9 = num;
            }
        }
        if num5 > 0 && num11 != 3 && num11 != 4 {
            flag3 = true;
            note_liquid(num6, &mut flag6, &mut num10);
        }
        if num7 > 0 && num11 != 1 && num11 != 2 {
            if num7 > 240 {
                flag4 = true;
            }
            note_liquid(num8, &mut flag6, &mut num10);
        }
    }
    if !flag3 && !flag4 && !flag && !flag2 && !flag5 {
        return;
    }
    if num10 == 0 {
        num10 = water_style;
    }
    let light = env.light(x, y);
    let mut vertices: Corners = [light; 4];
    let mut vector = [(x * 16) as f32, (y * 16) as f32];
    let mut liquid_size = [0, 4, 16, 16];
    if flag4 && (flag | flag2) {
        flag = true;
        flag2 = true;
    }
    if t.active() && (main::TILE_SOLID_TOP.has(ty) || !main::TILE_SOLID.has(ty)) {
        return;
    }
    if (!flag3 || !(flag | flag2)) && !(flag4 & flag3) {
        if flag3 {
            liquid_size = [0, 4, 16, 4];
            if t.half_brick() || t.slope() != 0 {
                liquid_size = [0, 4, 16, 12];
            }
        } else if flag4 && !flag && !flag2 {
            vector = [(x * 16) as f32, (y * 16 + 12) as f32];
            liquid_size = [0, 4, 16, 4];
        } else {
            let num13 = (256 - num9) as f32 / 32.0;
            let mut sy = 4;
            if num5 == 0 && (num12 != 0 || !solid_tile(world, x, y - 1)) {
                sy = 0;
            }
            let num14 = num13 as i32 * 2;
            if t.slope() != 0 {
                vector = [(x * 16) as f32, (y * 16 + num14) as f32];
                liquid_size = [0, num14, 16, 16 - num14];
            } else if (flag & flag2) || t.half_brick() {
                vector = [(x * 16) as f32, (y * 16 + num14) as f32];
                liquid_size = [0, sy, 16, 16 - num14];
            } else if flag {
                vector = [(x * 16) as f32, (y * 16 + num14) as f32];
                liquid_size = [0, sy, 4, 16 - num14];
            } else {
                vector = [(x * 16 + 12) as f32, (y * 16 + num14) as f32];
                liquid_size = [0, sy, 4, 16 - num14];
            }
        }
    }
    let position = vector;
    let mut num15 = 0.5f32;
    match num10 {
        1 => num15 = env.lava_opacity,
        11 => num15 = (num15 * 1.7).max(1.0),
        _ => {}
    }
    if (num10 != 1 || !(env.lava_opacity < 1.0)) && ((y as f64) <= world.world_surface || num15 > 1.0) {
        num15 = 1.0;
        if t.wall == 21 {
            num15 = 0.9;
        } else if t.wall > 0 {
            num15 = 0.6;
        }
    }
    if t.half_brick() && num5 > 0 && t.wall > 0 {
        num15 = 0.0;
    }
    if num11 == 4 && num3 == 0 && !solid_tile(world, x - 1, y) {
        num15 = 0.0;
    }
    if num11 == 3 && num == 0 && !solid_tile(world, x + 1, y) {
        num15 = 0.0;
    }
    vertices = vertices.map(|v| color_mul(v, num15));
    if t.half_brick() && num5 > 0 && (y as f64) > world.world_surface {
        vertices[0] = color_mul(vertices[0], 0.0);
        vertices[1] = color_mul(vertices[1], 0.0);
    }
    // The first other water that shows (while the colour changes, or beside lava, honey and shimmer) lies under the cell's own.
    let under = (0..15).find(|s| flag6 && is_liquid_style_water(*s) && *s != num10 && liquid_alpha(env, *s, water_style) > 0.0);
    if let Some(style) = under {
        draw_partial_liquid(!solid_layer, t, position, &mut liquid_size, style, vertices, out);
    }
    let num16 = if under.is_some() { liquid_alpha(env, num10, water_style) } else { 1.0 };
    let mut colors = vertices.map(|v| color_mul(v, num16));
    if num10 == 14 {
        colors = shimmer_vertex_colors(if solid_layer { 0.75 } else { 1.0 }, x, y, env.anim.time_for_visual_effects);
    }
    draw_partial_liquid(!solid_layer, t, position, &mut liquid_size, num10, colors, out);
}

/// One liquid pass of `Main.DrawLiquid(bg: background, waterStyle)` over `area` (`TileDrawing.GetScreenDrawArea`):
/// `LiquidRenderer.InternalPrepareDraw(area)`, then for the background pass `TileDrawing.DrawLiquidBehindTiles`
/// (liquid behind every partial block, rows `y0..y1 + 4`, columns `x0 - 2..x1 + 2`), then `DrawNormalLiquids` and
/// `DrawShimmer`, then the lily pads `DrawTileInWater` queued on the sprite batch.
pub fn draw_liquid(
    world: &World,
    env: &DrawEnv,
    area: Area,
    water_style: i32,
    background: bool,
    out: &mut Vec<DrawCmd>,
) {
    let prep = prepare_liquid(world, area);
    draw_liquid_prepared(world, env, &prep, water_style, background, out);
}

/// `InternalPrepareDraw` of `area`, kept for both passes of a frame (plan 72, 10a.11 follow-up 7c: the world does not change between the
/// background and the foreground liquid passes, so one prepare serves both).
pub struct LiquidPrep {
    prep: Prepared,
    area: Area,
}

/// The prepare half of [`draw_liquid`].
pub fn prepare_liquid(world: &World, area: Area) -> LiquidPrep {
    LiquidPrep { prep: prepare(world, area), area }
}

/// The draw half of [`draw_liquid`], over a [`LiquidPrep`] made for the same world state.
pub fn draw_liquid_prepared(
    world: &World,
    env: &DrawEnv,
    p: &LiquidPrep,
    water_style: i32,
    background: bool,
    out: &mut Vec<DrawCmd>,
) {
    if background {
        draw_behind_rows(world, env, p.area, p.area.y0..p.area.y1 + 4, water_style, out);
    }
    draw_liquid_itself(world, env, p, water_style, background, out);
}

/// The first part of the background pass (`DrawLiquidBehindTiles`) for `rows`, a part of the area's rows and the four below.
pub fn draw_behind_rows(world: &World, env: &DrawEnv, area: Area, rows: std::ops::Range<i32>, water_style: i32, out: &mut Vec<DrawCmd>) {
    if env.retro {
        return;
    }
    for y in rows {
        for x in area.x0 - 2..area.x1 + 2 {
            if world.in_bounds(x, y) {
                liquid_behind_tile(world, env, false, water_style, x, y, out);
            }
        }
    }
}

/// `Main.oldDrawWater`: the water of the lighting modes Retro and Trippy, one flat picture a tile. `only_water` is `drewLava`.
#[allow(clippy::too_many_arguments)]
fn draw_simple_liquids(world: &World, env: &DrawEnv, area: Area, style: i32, background: bool, alpha: f32, drew_lava: bool, out: &mut Vec<DrawCmd>) {
    let time = env.anim.time_for_visual_effects;
    let amount = |x: i32, y: i32| world.tile(x, y).liquid as i32;
    let wall = |x: i32, y: i32| solid_or_sloped_tile(world.tile(x, y));
    // `(byte)(channel * opacity)`, and the shimmer's tint.
    let tinted = |c: [u8; 4], a: f32, shimmer: bool, x: i32, y: i32| {
        let c = c.map(|v| (v as f32 * a) as u8);
        if shimmer {
            let tint = shimmer_base_color(x as f32, y as f32, time);
            let v = to_vec4(c);
            color_from_vec4(std::array::from_fn(|i| v[i] * tint[i]))
        } else {
            c
        }
    };
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            if !world.in_bounds(x - 1, y - 1) || !world.in_bounds(x + 1, y + 8) {
                continue;
            }
            let t = world.tile(x, y);
            let light = env.light(x, y);
            if t.liquid == 0 || wall(x, y) || (!background && light[..3] == [0; 3]) {
                continue;
            }
            let kind = t.liquid_type();
            if drew_lava && (kind == 1 || kind == 2) {
                continue;
            }
            let shimmer = kind == 3;
            let tex = match kind {
                1 => 1,
                2 => 11,
                3 => 14,
                _ => style,
            };
            let mut a = if background { 1.0 } else { 0.5 };
            if tex != 1 && tex != 11 {
                a *= alpha;
            }
            if tex == 1 {
                a *= env.lava_opacity;
            }
            draw_tile_in_water(world, env, x, y, out);
            let gap = (256 - t.liquid as i32) as f32 / 32.0;
            let (px, py, g) = ((x * 16) as f32, y * 16, gap as i32);
            let mut pos = [px, (py + g * 2) as f32];
            let mut src = [0, 0, 16, 16 - g * 2];
            let mut covered = true;
            if amount(x, y + 1) < 245 && !wall(x, y + 1) {
                let below = (256 - amount(x, y + 1)) as f32 / 32.0;
                a = (0.5 * (8.0 - gap) / 4.0).clamp(0.35, 0.55);
                let half = (gap / 2.0) as i32;
                if amount(x, y + 1) < 200 {
                    if background {
                        continue;
                    }
                    if amount(x, y - 1) > 0 {
                        src = [0, 4, 16, 16];
                        a = 0.5;
                    } else if amount(x, y + 1) > 0 {
                        pos = [px, (py + g * 2 + below as i32 * 2) as f32];
                        src = [0, 4, 16, 16 - g * 2];
                    } else {
                        pos = [px + half as f32, (py + half * 2 + below as i32 * 2) as f32];
                        src = [0, 4, 16 - half * 2, 16 - half * 2];
                    }
                } else {
                    a = 0.5;
                    src = [0, 4, 16, 16 - g * 2 + below as i32 * 2];
                }
            } else if amount(x, y - 1) > 32 {
                src[1] = 4;
            } else if gap < 1.0 && wall(x, y - 1) {
                (pos, src) = ([px, py as f32], [0, 4, 16, 16]);
            } else {
                covered = (y + 1..y + 6).take_while(|k| !wall(x, *k)).all(|k| amount(x, k) >= 200);
                if !covered {
                    a = 0.5;
                    src = [0, 4, 16, 16];
                } else if amount(x, y - 1) > 0 {
                    src[1] = 2;
                }
            }
            if kind == 2 {
                a = (a * 1.6f32).min(1.0);
            }
            if kind == 1 {
                a = (a * 1.8f32).min(1.0);
            }
            let mut put = |pos: [f32; 2], src: [i32; 4], color: [u8; 4]| out.push(DrawCmd { pieces: None, paint: None, corners: None, size: None, tex: Tex::Liquid(tex as u16), src, pos, color, flip_x: false });
            let glitter = shimmer_glitter_color_at(covered, x as f32, y as f32, time);
            if src[1] < 4 {
                src[0] += (env.anim.simple_water[1] * 18.0) as i32;
            }
            put(pos, src, tinted(light, a, shimmer, x, y));
            if shimmer {
                put(pos, [src[0], src[1] + 36, src[2], src[3]], glitter);
            }
            if !world.tile(x, y + 1).half_brick() {
                continue;
            }
            // A half block below: the water stands in its upper half and shines through what is under it.
            let color = tinted(env.light(x, y + 1), a, shimmer, x, y);
            put([px, (py + 16) as f32], [0, 4, 16, 8], color);
            if shimmer {
                put([px, (py + 16) as f32], [0, 40, 16, 8], glitter);
            }
            let (deep, share) = if tex == 1 || tex == 11 { (4, 0.5) } else { (6, 0.75) };
            for m in 0..deep {
                let k = y + 2 + m;
                if solid_tile(world, x, k) {
                    break;
                }
                let f = (1.0 - m as f32 / deep as f32) * share;
                put([px, (k * 16 - 2) as f32], [0, 18, 16, 16], color_mul(color, f));
                if shimmer {
                    put([px, (k * 16 - 2) as f32], [0, 54, 16, 16], color_mul(glitter, f));
                }
            }
        }
    }
}

/// [`draw_liquid_prepared`] without [`draw_behind_rows`].
pub fn draw_liquid_itself(world: &World, env: &DrawEnv, p: &LiquidPrep, water_style: i32, background: bool, out: &mut Vec<DrawCmd>) {
    let prep = &p.prep;
    let mut late = Vec::new();
    // `DrawWaters`: the waters that fade out, then the one that is.
    let mut fading = false;
    for style in (0..15).filter(|s| is_liquid_style_water(*s) && *s != water_style) {
        let alpha = liquid_alpha(env, style, water_style);
        if alpha > 0.0 {
            let shown = if background { 1.0 } else { alpha };
            if env.retro {
                draw_simple_liquids(world, env, p.area, style, background, shown, fading, out);
            } else {
                draw_normal_liquids(world, env, prep, style, background, shown, true, out, &mut late);
            }
            fading = true;
        }
    }
    let alpha = if fading { liquid_alpha(env, water_style, water_style) } else { 1.0 };
    if env.retro {
        return draw_simple_liquids(world, env, p.area, water_style, background, alpha, fading, out);
    }
    draw_normal_liquids(world, env, prep, water_style, background, alpha, false, out, &mut late);
    draw_shimmer(world, env, prep, background, out, &mut late);
    out.append(&mut late);
}

/// `TileDrawing.DrawTile_LiquidBehindTile` in the solid tile pass (`solidLayer: true`) for the tile at (`x`, `y`);
/// vanilla calls it for every active solid-layer tile just before drawing the tile.
pub fn draw_liquid_behind_tile(world: &World, env: &DrawEnv, x: i32, y: i32, water_style: i32, out: &mut Vec<DrawCmd>) {
    liquid_behind_tile(world, env, true, water_style, x, y, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area {
        x0: 8,
        x1: 40,
        y0: 8,
        y1: 56,
    };

    fn world() -> World {
        let mut w = World::new(64, 64);
        w.world_surface = 100.0;
        w
    }

    fn fill(w: &mut World, xs: std::ops::Range<i32>, ys: std::ops::Range<i32>, liquid: u8, ty: u8) {
        for x in xs {
            for y in ys.clone() {
                let t = w.tile_mut(x, y);
                t.liquid = liquid;
                t.set_liquid_type(ty);
            }
        }
    }

    fn solid(w: &mut World, x: i32, y: i32) {
        let t = w.tile_mut(x, y);
        t.set_active(true);
        t.tile_type = 1;
    }

    /// Plan 72, 10a.11 follow-up 7c: one prepare for both passes gives the commands of two separate `draw_liquid` calls.
    #[test]
    fn one_prepare_serves_both_passes() {
        let mut w = world();
        fill(&mut w, 10..30, 20..40, 200, 0);
        fill(&mut w, 12..16, 42..48, 255, 1);
        for x in 14..20 {
            solid(&mut w, x, 30);
        }
        let prep = prepare_liquid(&w, AREA);
        for background in [true, false] {
            let mut shared = Vec::new();
            draw_liquid_prepared(&w, &DrawEnv::default(), &prep, 2, background, &mut shared);
            assert!(!shared.is_empty());
            assert_eq!(shared, cmds(&w, background));
        }
    }

    fn cmds(w: &World, background: bool) -> Vec<DrawCmd> {
        let mut out = Vec::new();
        draw_liquid(w, &DrawEnv::default(), AREA, 2, background, &mut out);
        out
    }

    fn at(out: &[DrawCmd], x: i32, y: i32) -> Vec<DrawCmd> {
        let (px, py) = ((x * 16) as f32, (y * 16) as f32);
        out.iter()
            .filter(|c| c.pos[0] >= px && c.pos[0] < px + 16.0 && c.pos[1] >= py && c.pos[1] < py + 16.0)
            .copied()
            .collect()
    }

    #[test]
    fn vec4_colours_truncate_like_fna() {
        // Values from the game's FNA.dll (Color(Vector4), probe 2026-12-15): truncation, not rounding.
        assert_eq!(color_from_vec4([0.9, 0.9, 0.9, 1.0]), [229, 229, 229, 255]);
        assert_eq!(color_from_vec4([0.1, 0.1, 0.1, 1.0]), [25, 25, 25, 255]);
        assert_eq!(color_from_vec4([0.5, 0.7, 0.9, 1.0]), [127, 178, 229, 255]);
        assert_eq!(color_from_vec4([1.5, -0.1, 0.0, 1.0]), [255, 0, 0, 255]);
    }

    #[test]
    fn full_water_cell_uses_the_interior_frame() {
        let mut w = world();
        fill(&mut w, 0..64, 0..64, 255, 0);
        let out = cmds(&w, false);
        let c = at(&out, 15, 15);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].tex, water_tex(2));
        assert_eq!(c[0].src, [16, 48, 16, 16]);
        assert_eq!(c[0].pos, [240.0, 240.0]);
        // Opacity 1 × DEFAULT_OPACITY[water] 0.6.
        assert_eq!(c[0].color, [153; 4]);
        // Background pass: full opacity.
        assert_eq!(at(&cmds(&w, true), 15, 15)[0].color, [255; 4]);
    }

    #[test]
    fn half_full_surface_cell_is_shortened() {
        let mut w = world();
        fill(&mut w, 0..64, 20..64, 255, 0);
        fill(&mut w, 0..64, 20..21, 128, 0);
        let out = cmds(&w, false);
        let c = at(&out, 15, 20);
        assert_eq!(c.len(), 1);
        // Top wall 1 - 128/255: drawn from 7 px down, 9 px tall, from the plain top frame above the surface.
        assert_eq!(c[0].pos, [240.0, 327.0]);
        assert_eq!(c[0].src, [16, 0, 16, 9]);
        // Deeper than `worldSurface - 40` the top frame reads the sheet's row at y 1280 (`IsSurfaceLiquid`).
        w.world_surface = -100.0;
        let c = at(&cmds(&w, false), 15, 20);
        assert_eq!(c[0].src, [16, 1280, 16, 9]);
    }

    #[test]
    fn edges_beside_air_and_solid() {
        let mut w = world();
        fill(&mut w, 15..64, 0..64, 255, 0);
        solid(&mut w, 21, 30);
        let out = cmds(&w, false);
        // Air to the left: a left edge, the alternate frame on even rows.
        assert_eq!(at(&out, 15, 30)[0].src, [0, 32, 16, 16]);
        assert_eq!(at(&out, 15, 31)[0].src, [0, 16, 16, 16]);
        // A solid block is no edge, and its own liquid is hidden.
        assert_eq!(at(&out, 20, 30)[0].src, [16, 48, 16, 16]);
        assert!(at(&out, 21, 30).is_empty());
    }

    #[test]
    fn lava_honey_and_shimmer_textures() {
        let mut w = world();
        fill(&mut w, 0..20, 0..64, 255, 1);
        fill(&mut w, 20..32, 0..64, 255, 2);
        fill(&mut w, 32..64, 0..64, 255, 3);
        let out = cmds(&w, false);
        let lava = at(&out, 10, 30);
        assert_eq!(lava[0].tex, water_tex(1));
        assert_eq!(lava[0].color, [242; 4]);
        assert_eq!(at(&out, 25, 30)[0].tex, water_tex(11));
        let shimmer = at(&out, 36, 30);
        assert!(!shimmer.is_empty());
        assert!(shimmer.iter().all(|c| c.tex == water_tex(14)));
    }

    #[test]
    fn liquid_behind_half_brick() {
        let mut w = world();
        fill(&mut w, 0..64, 0..64, 255, 0);
        solid(&mut w, 15, 30);
        w.tile_mut(15, 30).set_half_brick(true);
        w.tile_mut(15, 30).liquid = 0;
        let mut out = Vec::new();
        draw_liquid_behind_tile(&w, &DrawEnv::default(), 15, 30, 2, &mut out);
        assert_eq!(
            out,
            vec![DrawCmd { pieces: None, paint: None,
 corners: Some([[255; 4]; 4]),
 size: None,
                tex: Tex::Liquid(2),
                src: [0, 4, 16, 16],
                pos: [240.0, 480.0],
                color: [255; 4],
                flip_x: false
            }]
        );
        // A full block with no liquid around draws nothing.
        let mut w = world();
        solid(&mut w, 15, 30);
        let mut out = Vec::new();
        draw_liquid_behind_tile(&w, &DrawEnv::default(), 15, 30, 2, &mut out);
        assert!(out.is_empty());
    }
}
