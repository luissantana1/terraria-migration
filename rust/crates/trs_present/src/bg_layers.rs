//! Plan 69 (7f1b-geo-layers): the `DrawBackground` layers' state writes (Main.cs 53971-54916): the magma layer
//! (`DrawBackground_DrawMagmaLayer`), the rock layer (`DrawBackground_DrawRockLayer`), the magma transition
//! (`DrawBackground_DrawMagmaTransition`), the dirt layer (`DrawBackground_DirtBackground`) and the surface transition
//! (`DrawBackground_SurfaceTransitionBackground`), with `GetRockTransitionPoint` (54204).
//!
//! Each function follows vanilla's float order and branch order. Only the writes the sweep records and the ones that
//! feed them are kept: `bgTopY`, `bgParallax`, `bgStartX`, `bgStartY`, `bgLoops`, `bgLoopsY` (carried in [`SurfaceGeo`],
//! which also carries them across ticks, as vanilla's statics do) and `hellBlackBoxBottom`. The draw loops are removed:
//! they write no state (their `continue` and draw branches depend on tiles and lighting only), and the underworld black
//! box (54498) only draws.
//!
//! Not here: `OldDrawBackground` (55236, `BackgroundEnabled` false) and the sprite draws (7f3-7f4).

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

/// `drawOffset` as its int parts (`(int)drawOffset.X`, `(int)drawOffset.Y`): zero when drawing to the screen, else
/// `offScreenRange` on both axes.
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

/// `DrawBackground_DrawMagmaLayer` (53971): the state part.
fn magma_layer(g: &mut SurfaceGeo, w: &BgWorld, s: &Screen, e: &LayerEnv, sizes: &SheetSizes, magma: f64) {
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
    if (ul as f32) * 16f32 < sy + sh as f32 {
        g.bg_loops_y = ((((ul as f32) * 16f32 - sy - (g.bg_start_y as f32)) / (bh2 as f32)) as f64).ceil() as i32;
        flag = true;
    }
    if !flag {
        return;
    }
    g.bg_parallax = e.cave_parallax as f64;
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
    g.bg_top_y = (g.bg_start_y + g.bg_loops_y * bh2) as f32;
    g.hell_black_box_bottom = g.bg_top_y + sy;
}

/// `DrawBackground_DrawMagmaTransition` (54460): the state part. `magma_transition` is the rock layer's flag.
fn magma_transition(g: &mut SurfaceGeo, s: &Screen, e: &LayerEnv, sizes: &SheetSizes, magma_transition: bool) {
    let ox = offset(e);
    let bh2 = sizes.height[2];
    let bw = 128;
    if !magma_transition {
        return;
    }
    g.bg_parallax = e.cave_parallax as f64;
    g.bg_start_x = start_x(bw, s.x, g.bg_parallax, ox);
    g.bg_loops = loops_x(s.width, ox, bw);
    g.bg_top_y = (g.bg_start_y + g.bg_loops_y * bh2) as f32;
}

/// `DrawBackground_DrawRockLayer` (54216): the state part, which ends with the magma transition.
fn rock_layer(g: &mut SurfaceGeo, w: &BgWorld, s: &Screen, e: &LayerEnv, sizes: &SheetSizes, magma: f64) {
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
    magma_transition(g, s, e, sizes, transition);
}

/// `DrawBackground_DirtBackground` (54519): the state part.
fn dirt(g: &mut SurfaceGeo, w: &BgWorld, s: &Screen, e: &LayerEnv, sizes: &SheetSizes, st: &BgState) {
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
    if st.ug_back_transition > 0f32 {
        let num = sizes.width[st.draw_background_old_back_texture[1] as usize] - 32;
        g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
        g.bg_loops = loops_x(sw, ox, num);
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
}

/// `DrawBackground_SurfaceTransitionBackground` (54852): the state part.
fn surface_transition(g: &mut SurfaceGeo, w: &BgWorld, s: &Screen, e: &LayerEnv, sizes: &SheetSizes, st: &BgState) {
    let (sx, sy, sw) = (s.x, s.y, s.width);
    let ox = offset(e);
    let num = sizes.width[st.draw_background_back_texture[0] as usize] - 32;
    g.bg_parallax = e.cave_parallax as f64;
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
    g.bg_top_y = (w.world_surface as f32) * 16f32 - 16f32 - sy + 16f32;
    if !(st.ug_back_transition > 0f32) {
        return;
    }
    let num = sizes.width[st.draw_background_old_back_texture[0] as usize] - 32;
    g.bg_start_x = start_x(num, sx, g.bg_parallax, ox);
    g.bg_loops = loops_x(sw, ox, num);
}

/// `DrawBackground` (53912), the layers' state part, after `draw_background_state` (the style update they read is done).
/// `magma` is the magma layer of that call (`num2` in vanilla). Runs in vanilla's order: the surface transition, the dirt,
/// `hellBlackBoxBottom`, the rock layer (with the magma transition), the magma layer. Returns at once for a full shimmer.
pub fn draw_background_layers(st: &BgState, g: &mut SurfaceGeo, w: &BgWorld, s: &Screen, e: &LayerEnv, sizes: &SheetSizes, shimmer_alpha: f32) {
    if shimmer_alpha == 1.0 {
        return;
    }
    let num2_base = (w.max_tiles_y - 330) as f64;
    let num3 = (((num2_base - w.world_surface) / 6.0) as i32 * 6) as f64;
    let magma = w.world_surface + num3 - 5.0;
    surface_transition(g, w, s, e, sizes, st);
    dirt(g, w, s, e, sizes, st);
    g.hell_black_box_bottom = s.y + s.height as f32 + 100f32;
    rock_layer(g, w, s, e, sizes, magma);
    magma_layer(g, w, s, e, sizes, magma);
}
