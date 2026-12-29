//! Plan 69 (7f1b-geo-layers, 7f3): the `DrawBackground` layers (Main.cs 53912-54915): the magma layer
//! (`DrawBackground_DrawMagmaLayer`), the rock layer (`DrawBackground_DrawRockLayer`), the magma transition
//! (`DrawBackground_DrawMagmaTransition`), the dirt layer (`DrawBackground_DirtBackground`), the surface transition
//! (`DrawBackground_SurfaceTransitionBackground`), the underworld black box (`DrawBackground_DrawUnderworldBlackBox`) and
//! `GetRockTransitionPoint` (54204).
//!
//! Each layer runs in vanilla's order: the state writes, then the sprite draws that read them, then the state writes that
//! follow (the `flag` blocks). The state writes are the ones the state sweep records (`bgTopY`, `bgParallax`, `bgStartX`,
//! `bgStartY`, `bgLoops`, `bgLoopsY`, `hellBlackBoxBottom`, carried in [`SurfaceGeo`]). The draws go to a [`DrawCtx`] when
//! one is given; with `None` the layers only write state.
//!
//! Not here: `OldDrawBackground` (55236, `BackgroundEnabled` false), the `SkyManager` draws and the change overlay (7f4+).

use crate::bg_draw::{
    average, color_times, corner_colors, light_color, light_slice4, light_slice9, nine_cell, phase_x, scale_all, scale_rgb,
    should_draw_bg_tile_at, tint_unit, BgDraw, BgLightEnv, Sheet,
};
use crate::bg_state::{BgState, BgWorld, Screen};
use crate::bg_surface::{ieee_remainder, SheetSizes, SurfaceGeo};

/// The inputs of the layers that are not in [`BgWorld`], [`Screen`] or [`BgState`]: `caveParallax`, the draw-to-screen
/// flag and `offScreenRange` (which give `drawOffset`), and `Camera.ScaledPosition.Y` (read by the dirt layer).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerEnv {
    pub cave_parallax: f32,
    pub draw_to_screen: bool,
    pub off_screen_range: i32,
    pub camera_scaled_y: f32,
}

/// The sprite side of the layers: the output list, the lighting and tile reads, and the frame values.
pub struct DrawCtx<'a> {
    pub out: &'a mut Vec<BgDraw>,
    pub light: &'a dyn BgLightEnv,
    /// `Lighting.GlobalBrightness` during the layers: the first-line value (`DrawBackground` 53936).
    pub gb: f32,
    /// `gfxQuality` (vanilla's default 1 in the sweep).
    pub gfx_quality: f32,
    /// `magmaBGFrame` (0..2).
    pub magma_frame: i32,
    /// `shimmerAlpha` as the layers see it (`localShimmerAlpha`); 0 in the sweep.
    pub shimmer: f32,
    /// `Main.maxTilesX` and `remixWorld` (the underworld black box's test).
    pub max_tiles_x: i32,
    pub remix_world: bool,
}

/// `backgroundColor = new Vector3(0.9f)`.
const K: f32 = 0.9;

/// `drawOffset` as its int parts: zero when drawing to the screen, else `offScreenRange` on both axes.
fn offset(e: &LayerEnv) -> i32 {
    if e.draw_to_screen {
        0
    } else {
        e.off_screen_range
    }
}

/// `(int)(0.0 - Math.IEEERemainder((double)w + (double)screenPosition.X * bgParallax, w) - (double)(w / 2)) - (int)drawOffset.X`.
fn start_x(width: i32, sx: f32, parallax: f64, ox: i32) -> i32 {
    (0.0 - ieee_remainder(width as f64 + sx as f64 * parallax, width as f64) - ((width / 2) as f64)) as i32 - ox
}

/// `bgLoops = (screenWidth + (int)drawOffset.X * 2) / w + 2`.
fn loops_x(screen_width: i32, ox: i32, width: i32) -> i32 {
    (screen_width + ox * 2) / width + 2
}

/// `GetRockTransitionPoint` (Main.cs 54204).
pub fn get_rock_transition_point(world_surface: f64, rock_layer: f64, bh2: i32) -> i32 {
    let num = ((rock_layer as i32) - (world_surface as i32)) * 16;
    let mut num2 = num / bh2;
    if num % bh2 != 0 {
        num2 += 1;
    }
    let num3 = num2 * bh2;
    (world_surface as i32) * 16 + num3 + 32
}

/// `spriteBatch.Draw(texture, position + drawOffset, source, color)`: `(px, py)` are the int-or-float position before the offset.
fn put(d: &mut DrawCtx, sheet: Sheet, px: f32, py: f32, o: [f32; 2], src: [i32; 4], color: [u8; 4]) {
    d.out.push(BgDraw::sprite(sheet, [px + o[0], py + o[1]], src, color));
}

/// The fade of the old layer: every channel and alpha `(int)c * ugBackTransition`.
fn fade(c: [u8; 4], ug: f32) -> [u8; 4] {
    scale_all(c, ug)
}

/// The lit colour of a cell, shaded by `K` (the layers' `color.R = (byte)((float)(int)color.R * x)`).
fn shaded(d: &DrawCtx, x: i32, y: i32) -> [u8; 4] {
    scale_rgb(light_color(d.light, d.gb, x, y), K, K, K)
}

/// `(color.R > q || (int)color.G > q * a || (int)color.B > q * b)` with vanilla's double products.
fn brighter(c: [u8; 4], q: i32, a: f64, b: f64) -> bool {
    (c[0] as i32) > q || (c[1] as f64) > q as f64 * a || (c[2] as f64) > q as f64 * b
}

/// `gfxQuality` as DrawBackground's `q` and `q2` (`255 * (1 - gq) + 140 * gq` and `200 * (1 - gq) + 40 * gq`).
fn gfx_q(d: &DrawCtx) -> (i32, i32) {
    let gq = d.gfx_quality;
    ((255f32 * (1f32 - gq) + 140f32 * gq) as i32, (200f32 * (1f32 - gq) + 40f32 * gq) as i32)
}

/// The 9-slice (`case 0..8` of the switch, shared by the magma, rock and dirt loops): the slice's colour is `color3`
/// when the neighbour the case names is not active. Returns the sprite for each slice.
fn nine_slices(d: &mut DrawCtx, sheet: Sheet, color: [u8; 4], x: i32, y: i32, o: [f32; 2], base: (i32, i32), src_base: (i32, i32), lo: Option<(Sheet, f32)>) {
    let slices = light_slice9(d.light, d.gb, x, y);
    for m in 0..9 {
        let (width, height, num6, num7, nb) = nine_cell(m);
        let mut color3 = color;
        if let Some((dx, dy)) = nb {
            if !d.light.tile_active(x + dx, y + dy) {
                color3 = slices[m];
            }
        }
        let c2 = scale_rgb(average(color, color3), K, K, K);
        put(d, sheet, (base.0 + num6) as f32, (base.1 + num7) as f32, o, [src_base.0 + num6, src_base.1 + num7, width, height], c2);
        if let Some((old, ug)) = lo {
            let c4 = fade(c2, ug);
            put(d, old, (base.0 + num6) as f32, (base.1 + num7) as f32, o, [src_base.0 + num6, src_base.1 + num7, width, height], c4);
        }
    }
}

/// The 4-slice (`n` of 0..4): the quarter at (`num8`, `num9`) in the 16-px cell.
fn four_slices(d: &mut DrawCtx, sheet: Sheet, color: [u8; 4], x: i32, y: i32, o: [f32; 2], base: (i32, i32), src_base: (i32, i32), lo: Option<(Sheet, f32)>) {
    let slices = light_slice4(d.light, d.gb, x, y);
    for n in 0..4 {
        let (num8, num9) = match n {
            1 => (8, 0),
            2 => (0, 8),
            3 => (8, 8),
            _ => (0, 0),
        };
        let c5 = scale_rgb(average(color, slices[n]), K, K, K);
        put(d, sheet, (base.0 + num8) as f32, (base.1 + num9) as f32, o, [src_base.0 + num8, src_base.1 + num9, 8, 8], c5);
        if let Some((old, ug)) = lo {
            put(d, old, (base.0 + num8) as f32, (base.1 + num9) as f32, o, [src_base.0 + num8, src_base.1 + num9, 8, 8], fade(c5, ug));
        }
    }
}

/// `DrawBackground_DrawMagmaLayer` (53971): the state up to the loop, the loop, then the `flag` block (state and draws).
fn magma_layer(dc: &mut Option<DrawCtx>, st: &BgState, s: &Screen, g: &mut SurfaceGeo, w: &BgWorld, e: &LayerEnv, sizes: &SheetSizes, magma: f64) {
    let (sx, sy, sh, sw) = (s.x, s.y, s.height, s.width);
    let ox = offset(e);
    let oy = ox;
    let bh2 = sizes.height[2];
    g.bg_top_y = (magma as f32) * 16f32 - sy + 16f32 + 600f32 - 8f32;
    let mut flag = false;
    let num = 128;
    if !(magma * 16.0 <= (sy + sh as f32) as f64) {
        return;
    }
    // bgStartX uses the carried bgParallax (set by the layers before this one), not caveParallax.
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
    if magma * 16.0 + (sh as f64) < (sy - 16f32) as f64 {
        g.bg_start_y = (ieee_remainder(g.bg_top_y as f64, bh2 as f64) - bh2 as f64) as i32;
        g.bg_loops_y = (sh - g.bg_start_y + oy * 2) / bh2 + 1;
    } else {
        g.bg_start_y = g.bg_top_y as i32;
        g.bg_loops_y = ((sh as f32 - g.bg_top_y + (oy as f32) * 2f32) as i32) / bh2 + 1;
    }
    let ul = w.max_tiles_y - 200;
    // `OldDrawBackground` has no underworld of its own: the lava's picture goes on to the bottom.
    if w.background_enabled && (ul as f32) * 16f32 < sy + sh as f32 {
        g.bg_loops_y = ((((ul as f32) * 16f32 - sy - (g.bg_start_y as f32)) / (bh2 as f32)) as f64).ceil() as i32;
        flag = true;
    }
    let phase = phase_x(g.bg_start_x, sx);
    if let Some(d) = dc.as_mut() {
        magma_loop(d, st, s, g, w, e, sizes, phase);
    }
    if !flag {
        return;
    }
    g.bg_parallax = e.cave_parallax as f64;
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
    g.bg_top_y = (g.bg_start_y + g.bg_loops_y * bh2) as f32;
    g.hell_black_box_bottom = g.bg_top_y + sy;
    if let Some(d) = dc.as_mut() {
        magma_flag_draws(d, st, s, g, e, phase);
    }
}

/// The magma loop (54007-54170): the lit magma tiles, with the 9-slice and 4-slice branches (no fade).
#[allow(clippy::too_many_arguments)]
fn magma_loop(d: &mut DrawCtx, st: &BgState, s: &Screen, g: &SurfaceGeo, w: &BgWorld, e: &LayerEnv, sizes: &SheetSizes, num2: i32) {
    let bh2 = sizes.height[2];
    let num = 128;
    let o = [offset(e) as f32; 2];
    let frame = d.magma_frame;
    let sheet = Sheet::Background(st.draw_background_back_texture[5]);
    let (q1, q2) = gfx_q(d);
    let (q1, q2) = ((q1 as f64 * 1.5) as i32, (q2 as f64 * 1.5) as i32);
    for i in 0..g.bg_loops {
        for j in 0..g.bg_loops_y {
            for k in 0..num / 16 {
                for l in 0..6 {
                    let num3 = (g.bg_start_y + j * 96 + l * 16 + 8) as f32;
                    let num4 = (((g.bg_start_x + num * i + k * 16 + 8) as f32 + s.x) / 16f32) as i32;
                    let num5 = ((num3 + s.y) / 16f32) as i32;
                    if !d.light.in_world(num4, num5, 1) {
                        continue;
                    }
                    let color = light_color(d.light, d.gb, num4, num5);
                    let all_nonzero = color[0] != 0 && color[1] != 0 && color[2] != 0;
                    let all_zero = color[0] == 0 && color[1] == 0 && color[2] == 0;
                    if (!should_draw_bg_tile_at(d.light, e.cave_parallax, num4, num5) && all_nonzero)
                        || (all_zero && num5 <= w.max_tiles_y - 300)
                        || (!d.light.wall_light_at(num4, num5) && e.cave_parallax == 0f32)
                    {
                        continue;
                    }
                    let base = (g.bg_start_x + num * i + 16 * k + num2, g.bg_start_y + bh2 * j + 16 * l);
                    let src = (16 * k + num2 + 16, 16 * l + bh2 * frame);
                    if d.light.not_retro() && color[0] < 230 && color[1] < 230 && color[2] < 230 {
                        if brighter(color, q1, 1.1, 1.2) && !d.light.tile_active(num4, num5) {
                            nine_slices(d, sheet, color, num4, num5, o, base, src, None);
                            continue;
                        } else if brighter(color, q2, 1.1, 1.2) {
                            four_slices(d, sheet, color, num4, num5, o, base, src, None);
                            continue;
                        }
                    }
                    let c = scale_rgb(color, K, K, K);
                    put(d, sheet, base.0 as f32, base.1 as f32, o, [src.0, src.1, 16, 16], c);
                }
            }
        }
    }
}

/// The magma layer's `flag` block draws (54180-54200): the row at `bgTopY` over the magma tiles, with the fade.
fn magma_flag_draws(d: &mut DrawCtx, st: &BgState, s: &Screen, g: &SurfaceGeo, e: &LayerEnv, num2: i32) {
    let o = [offset(e) as f32; 2];
    let frame = d.magma_frame;
    let sheet6 = Sheet::Background(st.draw_background_back_texture[6]);
    let old6 = Sheet::Background(st.draw_background_old_back_texture[6]);
    for num10 in 0..g.bg_loops {
        for num11 in 0..(128 / 16) {
            let num12 = (g.bg_start_x + 128 * num10 + num11 * 16 + 8) as f32;
            let num13 = g.bg_top_y;
            let c6 = shaded(d, ((num12 + s.x) / 16f32) as i32, ((s.y + num13) / 16f32) as i32);
            let px = (g.bg_start_x + 128 * num10 + 16 * num11 + num2) as f32;
            put(d, sheet6, px, g.bg_top_y, o, [16 * num11 + num2 + 16, frame * 16, 16, 16], c6);
            if st.ug_back_transition > 0f32 {
                put(d, old6, px, g.bg_top_y, o, [16 * num11 + num2 + 16, frame * 16, 16, 16], fade(c6, st.ug_back_transition));
            }
        }
    }
}

/// `DrawBackground_DrawRockLayer` (54216): the state, the rock loop, then the magma transition (state and draws).
fn rock_layer(dc: &mut Option<DrawCtx>, st: &BgState, w: &BgWorld, s: &Screen, g: &mut SurfaceGeo, e: &LayerEnv, sizes: &SheetSizes, magma: f64) {
    let (sx, sy, sh) = (s.x, s.y, s.height);
    let ox = offset(e);
    let oy = ox;
    let bh2 = sizes.height[2];
    let bh3 = sizes.height[3];
    let rtp = get_rock_transition_point(w.world_surface, w.rock_layer, bh2);
    let transition = (rtp as f32) <= sy + sh as f32 && magma * 16.0 < (sy + sh as f32) as f64;
    let num2 = magma * 16.0 + 600.0;
    g.bg_top_y = (rtp as f32) - sy;
    let num3 = 128;
    if !((rtp as f32) <= sy + sh as f32) {
        return;
    }
    g.bg_parallax = e.cave_parallax as f64;
    g.bg_start_x = start_x(num3, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(s.width, ox, num3);
    if ((rtp + sh) as f32) < sy - 16f32 {
        g.bg_start_y = (ieee_remainder(g.bg_top_y as f64, bh3 as f64) - bh3 as f64) as i32;
        g.bg_loops_y = (sh - g.bg_start_y + oy * 2) / bh2 + 1;
    } else {
        g.bg_start_y = g.bg_top_y as i32;
        g.bg_loops_y = ((sh as f32 - g.bg_top_y + (oy as f32) * 2f32) as i32) / bh2 + 1;
    }
    if magma * 16.0 < (sy + sh as f32) as f64 {
        g.bg_loops_y = ((num2 - (g.bg_start_y as f64) - (sy as f64)) as i32) / bh2;
    }
    let phase = phase_x(g.bg_start_x, sx);
    if let Some(d) = dc.as_mut() {
        rock_loop(d, st, s, g, e, sizes, num3, phase);
    }
    magma_transition(dc, st, s, g, e, sizes, transition, phase);
}

/// The rock loop (54253-54456): the rock tiles, with the 9-slice, 4-slice and fade branches.
#[allow(clippy::too_many_arguments)]
fn rock_loop(d: &mut DrawCtx, st: &BgState, s: &Screen, g: &SurfaceGeo, e: &LayerEnv, sizes: &SheetSizes, num3: i32, num4: i32) {
    let (q1, q2) = gfx_q(d);
    let o = [offset(e) as f32; 2];
    let ugb = st.ug_back_transition;
    let tex = st.draw_background_back_texture[3];
    let old = st.draw_background_old_back_texture[3];
    let (sheet, sheet_old) = (Sheet::Background(tex), Sheet::Background(old));
    let (bh_t, bh_o) = (sizes.height[tex as usize], sizes.height[old as usize]);
    let lo = if ugb > 0f32 { Some((sheet_old, ugb)) } else { None };
    for i in 0..g.bg_loops {
        for j in 0..g.bg_loops_y {
            for k in 0..num3 / 16 {
                for l in 0..6 {
                    let num5 = (g.bg_start_y + j * 96 + l * 16 + 8) as f32;
                    let num6 = (((g.bg_start_x + num3 * i + k * 16 + 8) as f32 + s.x) / 16f32) as i32;
                    let num7 = ((num5 + s.y) / 16f32) as i32;
                    if !d.light.in_world(num6, num7, 1) {
                        continue;
                    }
                    let color = light_color(d.light, d.gb, num6, num7);
                    let all_nonzero = color[0] != 0 && color[1] != 0 && color[2] != 0;
                    let all_zero = color[0] == 0 && color[1] == 0 && color[2] == 0;
                    if (!should_draw_bg_tile_at(d.light, e.cave_parallax, num6, num7) && all_nonzero)
                        || all_zero
                        || (!d.light.wall_light_at(num6, num7) && e.cave_parallax == 0f32)
                    {
                        continue;
                    }
                    let base = (g.bg_start_x + num3 * i + 16 * k + num4, g.bg_start_y + bh_t * j + 16 * l);
                    let base_o = (g.bg_start_x + num3 * i + 16 * k + num4, g.bg_start_y + bh_o * j + 16 * l);
                    let src = (16 * k + num4 + 16, 16 * l);
                    if ugb == 0f32 && d.light.not_retro() && color[0] < 230 && color[1] < 230 && color[2] < 230 && d.shimmer == 0f32 {
                        if brighter(color, q1, 1.1, 1.2) && !d.light.tile_active(num6, num7) {
                            // The 9-slice: each slice at the rock's sheet heights (the fade cannot apply, ugBackTransition is 0).
                            let slices = light_slice9(d.light, d.gb, num6, num7);
                            for m in 0..9 {
                                let (width, height, num8, num9, nb) = nine_cell(m);
                                let mut color3 = color;
                                if let Some((dx, dy)) = nb {
                                    if !d.light.tile_active(num6 + dx, num7 + dy) {
                                        color3 = slices[m];
                                    }
                                }
                                let c2 = scale_rgb(average(color, color3), K, K, K);
                                put(d, sheet, (base.0 + num8) as f32, (base.1 + num9) as f32, o, [src.0 + num8, src.1 + num9, width, height], c2);
                                if let Some((os, ug)) = lo {
                                    put(d, os, (base_o.0 + num8) as f32, (base_o.1 + num9) as f32, o, [src.0 + num8, src.1 + num9, width, height], fade(c2, ug));
                                }
                            }
                        } else if brighter(color, q2, 1.1, 1.2) && ugb == 0f32 {
                            four_slices_rock(d, sheet, sheet_old, color, num6, num7, o, base, base_o, src, lo);
                        } else {
                            rock_plain(d, sheet, sheet_old, color, o, base, base_o, src, lo);
                        }
                    } else {
                        let mut c = scale_rgb(color, K, K, K);
                        if d.shimmer > 0f32 {
                            c = color_times(c, 1f32 - d.shimmer);
                        }
                        put(d, sheet, base.0 as f32, base.1 as f32, o, [src.0, src.1, 16, 16], c);
                        if let Some((os, ug)) = lo {
                            put(d, os, base_o.0 as f32, base_o.1 as f32, o, [src.0, src.1, 16, 16], fade(c, ug));
                        }
                    }
                }
            }
        }
    }
}

/// The rock layer's 4-slice (54376): quarters at the rock sheet's heights, with the fade when `ugb > 0`.
#[allow(clippy::too_many_arguments)]
fn four_slices_rock(
    d: &mut DrawCtx,
    sheet: Sheet,
    sheet_old: Sheet,
    color: [u8; 4],
    x: i32,
    y: i32,
    o: [f32; 2],
    base: (i32, i32),
    base_o: (i32, i32),
    src: (i32, i32),
    lo: Option<(Sheet, f32)>,
) {
    let slices = light_slice4(d.light, d.gb, x, y);
    for n in 0..4 {
        let (num8, num9) = match n {
            1 => (8, 0),
            2 => (0, 8),
            3 => (8, 8),
            _ => (0, 0),
        };
        let c5 = scale_rgb(average(color, slices[n]), K, K, K);
        put(d, sheet, (base.0 + num8) as f32, (base.1 + num9) as f32, o, [src.0 + num8, src.1 + num9, 8, 8], c5);
        if let Some((_, ug)) = lo {
            put(d, sheet_old, (base_o.0 + num8) as f32, (base_o.1 + num9) as f32, o, [src.0 + num8, src.1 + num9, 8, 8], fade(c5, ug));
        }
    }
}

/// The rock layer's plain 16x16 tile (54416-54431): the lit colour, with the fade when `ugb > 0`.
#[allow(clippy::too_many_arguments)]
fn rock_plain(
    d: &mut DrawCtx,
    sheet: Sheet,
    sheet_old: Sheet,
    color: [u8; 4],
    o: [f32; 2],
    base: (i32, i32),
    base_o: (i32, i32),
    src: (i32, i32),
    lo: Option<(Sheet, f32)>,
) {
    let c = scale_rgb(color, K, K, K);
    put(d, sheet, base.0 as f32, base.1 as f32, o, [src.0, src.1, 16, 16], c);
    if let Some((_, ug)) = lo {
        put(d, sheet_old, base_o.0 as f32, base_o.1 as f32, o, [src.0, src.1, 16, 16], fade(c, ug));
    }
}

/// `DrawBackground_DrawMagmaTransition` (54460): the state and the transition row. `diff` is the rock's phase.
#[allow(clippy::too_many_arguments)]
fn magma_transition(dc: &mut Option<DrawCtx>, st: &BgState, s: &Screen, g: &mut SurfaceGeo, e: &LayerEnv, sizes: &SheetSizes, on: bool, diff: i32) {
    let ox = offset(e);
    let bh2 = sizes.height[2];
    let bw = 128;
    if !on {
        return;
    }
    g.bg_parallax = e.cave_parallax as f64;
    g.bg_start_x = start_x(bw, s.x, g.bg_parallax, ox);
    g.bg_loops = loops_x(s.width, ox, bw);
    g.bg_top_y = (g.bg_start_y + g.bg_loops_y * bh2) as f32;
    if let Some(d) = dc.as_mut() {
        let o = [ox as f32; 2];
        let frame = d.magma_frame;
        let sheet = Sheet::Background(st.draw_background_back_texture[4]);
        let old = Sheet::Background(st.draw_background_old_back_texture[4]);
        for i in 0..g.bg_loops {
            for j in 0..(bw / 16) {
                let num = (g.bg_start_x + bw * i + j * 16 + 8) as f32;
                let num2 = g.bg_top_y;
                let c = shaded(d, ((num + s.x) / 16f32) as i32, ((s.y + num2) / 16f32) as i32);
                let px = (g.bg_start_x + bw * i + 16 * j + diff) as f32;
                put(d, sheet, px, g.bg_top_y, o, [16 * j + diff + 16, frame * 16, 16, 16], c);
                if st.ug_back_transition > 0f32 {
                    put(d, old, px, g.bg_top_y, o, [16 * j + diff + 16, frame * 16, 16, 16], fade(c, st.ug_back_transition));
                }
            }
        }
    }
}

/// `DrawBackground_DirtBackground` (54519): the state, the dirt loop, the fade loop, then the `flag` block (state and draws).
fn dirt(dc: &mut Option<DrawCtx>, st: &BgState, w: &BgWorld, s: &Screen, g: &mut SurfaceGeo, e: &LayerEnv, sizes: &SheetSizes) {
    let (sx, sy, sh, sw) = (s.x, s.y, s.height, s.width);
    let ox = offset(e);
    let oy = ox;
    let bh2 = sizes.height[2];
    let rtp = get_rock_transition_point(w.world_surface, w.rock_layer, bh2);
    g.bg_top_y = (w.world_surface as f32) * 16f32 - sy + 16f32;
    let mut flag = false;
    if !(w.world_surface * 16.0 <= ((sy + sh as f32) + e.off_screen_range as f32) as f64) {
        return;
    }
    g.bg_parallax = e.cave_parallax as f64;
    let num = sizes.width[st.draw_background_back_texture[1] as usize] - 32;
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
    if w.world_surface * 16.0 < (sy - 16f32) as f64 {
        g.bg_start_y = (ieee_remainder(g.bg_top_y as f64, bh2 as f64) - bh2 as f64) as i32;
        g.bg_loops_y = (sh - g.bg_start_y + oy * 2) / bh2 + 1;
    } else {
        g.bg_start_y = g.bg_top_y as i32;
        g.bg_loops_y = ((sh as f32 - g.bg_top_y + (oy as f32) * 2f32) as i32) / bh2 + 1;
    }
    if (rtp as f32) < e.camera_scaled_y + sh as f32 - 16f32 {
        g.bg_loops_y = (((rtp as f32) - sy - (g.bg_start_y as f32)) as i32) / bh2;
        flag = true;
    }
    let mut phase = phase_x(g.bg_start_x, sx);
    if let Some(d) = dc.as_mut() {
        dirt_loop(d, st, s, g, e, sizes, num, phase);
    }
    if st.ug_back_transition > 0f32 {
        let num = sizes.width[st.draw_background_old_back_texture[1] as usize] - 32;
        g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
        g.bg_loops = loops_x(sw, ox, num);
        phase = phase_x(g.bg_start_x, sx);
        if let Some(d) = dc.as_mut() {
            dirt_fade_loop(d, st, s, g, e, sizes, num, phase);
        }
    }
    let num = 128;
    if !flag {
        return;
    }
    g.bg_parallax = e.cave_parallax as f64;
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
    g.bg_top_y = (rtp as f32) - sy - 16f32;
    if !(g.bg_top_y > -32f32) {
        return;
    }
    if let Some(d) = dc.as_mut() {
        dirt_flag_draws(d, st, s, g, e, num, phase);
    }
}

/// The dirt loop (54555-54766). With `!drawToScreen` the lit tiles go out as `TileBatch` quads with corner colours.
#[allow(clippy::too_many_arguments)]
fn dirt_loop(d: &mut DrawCtx, st: &BgState, s: &Screen, g: &SurfaceGeo, e: &LayerEnv, sizes: &SheetSizes, num: i32, num2: i32) {
    let (q1, q2) = gfx_q(d);
    let o = [offset(e) as f32; 2];
    let ugb = st.ug_back_transition;
    let tex = st.draw_background_back_texture[1];
    let old = st.draw_background_old_back_texture[1];
    let sheet = Sheet::Background(tex);
    let sheet_old = Sheet::Background(old);
    let bh = sizes.height[tex as usize];
    let bh_old = sizes.height[old as usize];
    for i in 0..g.bg_loops {
        for j in 0..g.bg_loops_y {
            for k in 0..num / 16 {
                for l in 0..6 {
                    let num3 = (g.bg_start_y + j * 96 + l * 16 + 8) as f32;
                    let num4 = (((g.bg_start_x + num * i + k * 16 + 8) as f32 + s.x) / 16f32) as i32;
                    let num5 = ((num3 + s.y) / 16f32) as i32;
                    let color = light_color(d.light, d.gb, num4, num5);
                    if !d.light.in_world(num4, num5, 0) {
                        continue;
                    }
                    let base = (g.bg_start_x + num * i + 16 * k + num2, g.bg_start_y + bh * j + 16 * l);
                    let src = (16 * k + num2 + 16, 16 * l);
                    let lit = color[0] > 0 || color[1] > 0 || color[2] > 0;
                    if d.shimmer == 0f32 && lit {
                        if !e.draw_to_screen {
                            let mut corners = corner_colors(d.light, d.gb, num4, num5, 1f32);
                            corners[2] = tint_unit(corners[2], K);
                            corners[3] = tint_unit(corners[3], K);
                            d.out.push(BgDraw::tile(sheet, [base.0 as f32 + o[0], base.1 as f32 + o[1]], [src.0, src.1, 16, 16], corners));
                        } else if brighter(color, q1, 1.1, 1.2) && !d.light.tile_active(num4, num5) && d.light.wall_light_at(num4, num5) && ugb == 0f32 {
                            // The 9-slice of the dirt (the vanilla try/catch falls back to the plain tile on an edge
                            // index error; the sweep's pattern never reaches it).
                            let slices = light_slice9(d.light, d.gb, num4, num5);
                            for m in 0..9 {
                                let (width, height, num6, num7, nb) = nine_cell(m);
                                let mut color3 = color;
                                if let Some((dx, dy)) = nb {
                                    if !d.light.tile_active(num4 + dx, num5 + dy) {
                                        color3 = slices[m];
                                    }
                                }
                                let c2 = scale_rgb(average(color, color3), K, K, K);
                                put(d, sheet, (base.0 + num6) as f32, (base.1 + num7) as f32, o, [src.0 + num6, src.1 + num7, width, height], c2);
                            }
                        } else if brighter(color, q2, 1.1, 1.2) && ugb == 0f32 {
                            four_slices(d, sheet, color, num4, num5, o, base, src, None);
                        } else {
                            let c = scale_rgb(color, K, K, K);
                            put(d, sheet, base.0 as f32, base.1 as f32, o, [src.0, src.1, 16, 16], c);
                            if ugb > 0f32 {
                                put(d, sheet_old, base.0 as f32, base.1 as f32, o, [src.0, src.1, 16, 16], fade(c, ugb));
                            }
                        }
                    } else {
                        // The outer `else` of Main.cs 54752: no fade draw (only the inner plain branch has one).
                        let mut c = scale_rgb(color, K, K, K);
                        if d.shimmer > 0f32 {
                            c = color_times(c, 1f32 - d.shimmer);
                        }
                        put(d, sheet, base.0 as f32, base.1 as f32, o, [src.0, src.1, 16, 16], c);
                    }
                    let _ = bh_old;
                }
            }
        }
    }
}

/// The dirt's fade loop (54767-54810): the old sheet's lit tiles as quads whose alpha is `ugBackTransition`.
#[allow(clippy::too_many_arguments)]
fn dirt_fade_loop(d: &mut DrawCtx, st: &BgState, s: &Screen, g: &SurfaceGeo, e: &LayerEnv, sizes: &SheetSizes, num: i32, num2: i32) {
    let o = [offset(e) as f32; 2];
    let ugb = st.ug_back_transition;
    let old = st.draw_background_old_back_texture[1];
    let sheet_old = Sheet::Background(old);
    let bh_old = sizes.height[old as usize];
    for num10 in 0..g.bg_loops {
        for num11 in 0..g.bg_loops_y {
            for num12 in 0..num / 16 {
                for num13 in 0..6 {
                    let num14 = (g.bg_start_y + num11 * 96 + num13 * 16 + 8) as f32;
                    let num15 = (((g.bg_start_x + num * num10 + num12 * 16 + 8) as f32 + s.x) / 16f32) as i32;
                    let num16 = ((num14 + s.y) / 16f32) as i32;
                    if !d.light.in_world(num15, num16, 0) {
                        continue;
                    }
                    let color9 = light_color(d.light, d.gb, num15, num16);
                    if color9[0] > 0 || color9[1] > 0 || color9[2] > 0 {
                        let mut corners = corner_colors(d.light, d.gb, num15, num16, ugb);
                        let a = (255f32 * ugb) as u8;
                        for c in corners.iter_mut() {
                            c[3] = a;
                        }
                        d.out.push(BgDraw::tile(
                            sheet_old,
                            [
                                (g.bg_start_x + num * num10 + 16 * num12 + num2) as f32 + o[0],
                                (g.bg_start_y + bh_old * num11 + 16 * num13) as f32 + o[1],
                            ],
                            [16 * num12 + num2 + 16, 16 * num13, 16, 16],
                            corners,
                        ));
                    }
                }
            }
        }
    }
}

/// The dirt's `flag` block draws (54824-54849): the row at `bgTopY` with the fade.
#[allow(clippy::too_many_arguments)]
fn dirt_flag_draws(d: &mut DrawCtx, st: &BgState, s: &Screen, g: &SurfaceGeo, e: &LayerEnv, num: i32, num2: i32) {
    let o = [offset(e) as f32; 2];
    let ugb = st.ug_back_transition;
    let sheet = Sheet::Background(st.draw_background_back_texture[2]);
    let old = Sheet::Background(st.draw_background_old_back_texture[2]);
    for num17 in 0..g.bg_loops {
        for num18 in 0..num / 16 {
            let num19 = (g.bg_start_x + num * num17 + num18 * 16 + 8) as f32;
            let num20 = g.bg_top_y;
            let mut c10 = shaded(d, ((num19 + s.x) / 16f32) as i32, ((s.y + num20) / 16f32) as i32);
            if d.shimmer > 0f32 {
                c10 = color_times(c10, 1f32 - d.shimmer);
            }
            let px = (g.bg_start_x + num * num17 + 16 * num18 + num2) as f32;
            put(d, sheet, px, g.bg_top_y, o, [16 * num18 + num2 + 16, 0, 16, 16], c10);
            if ugb > 0f32 {
                put(d, old, px, g.bg_top_y, o, [16 * num18 + num2 + 16, 0, 16, 16], fade(c10, ugb));
            }
        }
    }
}

/// `DrawBackground_SurfaceTransitionBackground` (54852): the state, the row, then the old texture's row (state and draws).
fn surface_transition(dc: &mut Option<DrawCtx>, st: &BgState, w: &BgWorld, s: &Screen, g: &mut SurfaceGeo, e: &LayerEnv, sizes: &SheetSizes) {
    let (sx, sy, sw) = (s.x, s.y, s.width);
    let ox = offset(e);
    let num = sizes.width[st.draw_background_back_texture[0] as usize] - 32;
    g.bg_parallax = e.cave_parallax as f64;
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
    g.bg_top_y = (w.world_surface as f32) * 16f32 - 16f32 - sy + 16f32;
    if let Some(d) = dc.as_mut() {
        let o = [ox as f32; 2];
        let sheet = Sheet::Background(st.draw_background_back_texture[0]);
        for i in 0..g.bg_loops {
            for j in 0..num / 16 {
                let num2 = phase_x(g.bg_start_x, sx);
                let num3 = (g.bg_start_x + num * i + j * 16 + 8) as f32;
                let num4 = g.bg_top_y;
                let mut c = shaded(d, ((num3 + s.x) / 16f32) as i32, ((s.y + num4) / 16f32) as i32);
                if d.shimmer > 0f32 {
                    c = color_times(c, 1f32 - d.shimmer);
                }
                put(d, sheet, (g.bg_start_x + num * i + 16 * j + num2) as f32, g.bg_top_y, o, [16 * j + num2 + 16, 0, 16, 16], c);
            }
        }
    }
    if !(st.ug_back_transition > 0f32) {
        return;
    }
    let num = sizes.width[st.draw_background_old_back_texture[0] as usize] - 32;
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
    if let Some(d) = dc.as_mut() {
        let o = [ox as f32; 2];
        let old = Sheet::Background(st.draw_background_old_back_texture[0]);
        for k in 0..g.bg_loops {
            for l in 0..num / 16 {
                let num5 = phase_x(g.bg_start_x, sx);
                let num6 = (g.bg_start_x + num * k + l * 16 + 8) as f32;
                let num7 = g.bg_top_y;
                let c2 = shaded(d, ((num6 + s.x) / 16f32) as i32, ((s.y + num7) / 16f32) as i32);
                let c3 = fade(c2, st.ug_back_transition);
                put(d, old, (g.bg_start_x + num * k + 16 * l + num5) as f32, g.bg_top_y, o, [16 * l + num5 + 16, 0, 16, 16], c3);
            }
        }
    }
}

/// `DrawBackground_DrawUnderworldBlackBox` (54498): the black rectangle under the magma layer. Reads `hellBlackBoxBottom`
/// as the previous value (vanilla assigns it after this call).
fn black_box(d: &mut DrawCtx, w: &BgWorld, s: &Screen, g: &SurfaceGeo, e: &LayerEnv, magma: f64) {
    if !(magma * 16.0 <= (s.y + s.height as f32) as f64) || (d.remix_world && d.max_tiles_x < 5000) {
        return;
    }
    let oy = offset(e) as f32;
    let mut num = s.height + 200;
    let width = s.width + 100;
    if w.background_enabled && ((w.max_tiles_y - 200) as f32) * 16f32 < s.y + s.height as f32 {
        let num2 = (g.hell_black_box_bottom - s.y + oy) as i32;
        if num > num2 {
            num = num2;
        }
    }
    d.out.push(BgDraw::rect(Sheet::BlackTile, [0, 0, width, num], [0, 0, 0, 255]));
}

/// `DrawBackgroundBlackFill`: everything between the surface and the underworld is black before the layers of the underground come over it.
/// They leave out the cells without any light; without this the sky is seen there.
pub fn black_fill(world_surface: f64, max_tiles_y: i32, s: &Screen) -> Option<BgDraw> {
    let on_screen = |tile: f64| (tile as f32 * 16f32 - s.y).clamp(0f32, s.height as f32);
    let (top, bottom) = (on_screen(world_surface + 2.0), on_screen(f64::from(max_tiles_y - 200 - 2)));
    (bottom - top > 0f32).then(|| BgDraw::rect(Sheet::BlackTile, [0, top as i32, s.width, (bottom - top) as i32], [0, 0, 0, 255]))
}

/// `DrawBackground` (53912), the layers after `draw_background_state` (the style update they read is done).
/// `magma` is the magma layer of that call (`num2` in vanilla). Runs in vanilla's order: the surface transition, the
/// dirt, the underworld black box (before `hellBlackBoxBottom` is assigned), the rock layer (with the magma transition),
/// the magma layer. Returns at once for a full shimmer. With `dc` `None` only the state is written.
pub fn draw_background_layers(st: &BgState, g: &mut SurfaceGeo, w: &BgWorld, s: &Screen, e: &LayerEnv, sizes: &SheetSizes, shimmer_alpha: f32, dc: &mut Option<DrawCtx>) {
    if shimmer_alpha == 1.0 {
        return;
    }
    let num2_base = (w.max_tiles_y - 330) as f64;
    let num3 = (((num2_base - w.world_surface) / 6.0) as i32 * 6) as f64;
    let magma = w.world_surface + num3 - 5.0;
    surface_transition(dc, st, w, s, g, e, sizes);
    dirt(dc, st, w, s, g, e, sizes);
    if let Some(d) = dc.as_mut() {
        black_box(d, w, s, g, e, magma);
    }
    g.hell_black_box_bottom = s.y + s.height as f32 + 100f32;
    rock_layer(dc, st, w, s, g, e, sizes, magma);
    magma_layer(dc, st, s, g, w, e, sizes, magma);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bg_draw::Dst;

    #[test]
    fn the_black_lies_between_the_surface_and_the_underworld() {
        let at = |y: f32| black_fill(337.0, 1200, &Screen { x: 0.0, y, width: 1920, height: 1080 }).map(|d| d.dst);
        assert!(at(339.0 * 16.0 - 1080.0).is_none(), "the surface, and the title's camera above it");
        assert_eq!(at(339.0 * 16.0 - 80.0), Some(Dst::Rect([0, 80, 1920, 1000])), "it begins on the screen");
        assert_eq!(at(7000.0), Some(Dst::Rect([0, 0, 1920, 1080])));
        assert_eq!(at(998.0 * 16.0 - 500.0), Some(Dst::Rect([0, 0, 1920, 500])), "the underworld has its own background");
        assert!(at(998.0 * 16.0).is_none());
    }
}
