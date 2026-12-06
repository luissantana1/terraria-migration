//! `WallDrawing.DrawWalls`: one 32×32 cell per wall, centred on its tile, skipped behind full tiles.

use super::{color_mul, Area, DrawCmd, DrawEnv, Tex};
use crate::tables::{main, tile_sets};
use crate::World;

/// `WallDrawing.FullTile`: a solid, unsloped block with full blocks on both sides hides the wall behind it.
fn full_tile(w: &World, env: &DrawEnv, x: i32, y: i32) -> bool {
    if w.tile(x - 1, y).block_type() != 0 || w.tile(x + 1, y).block_type() != 0 {
        return false;
    }
    let t = w.tile(x, y);
    if !t.active() {
        return false;
    }
    let ty = t.tile_type as u32;
    if main::TILE_FRAME_IMPORTANT.has(ty) || tile_sets::DRAWS_WALLS.has(ty) {
        return false;
    }
    if t.invisible_block() && !env.show_invisible {
        return false;
    }
    let (fx, fy) = (t.frame_x as i32, t.frame_y as i32);
    if ty == 740 && (((fx == 180 || fx == 198) && (0..=36).contains(&fy)) || ((108..=144).contains(&fx) && (fy == 18 || fy == 36))) {
        return false;
    }
    if !main::TILE_SOLID.has(ty) || main::TILE_SOLID_TOP.has(ty) {
        return false;
    }
    // Only the frames whose cell is filled to all four edges hide the wall.
    let inner = |a: i32, b: i32| (a..=b).contains(&fx);
    if main::TILE_LARGE_FRAMES.get(ty) > 0 {
        return (fy == 18 || fy == 108) && (inner(18, 54) || inner(108, 144));
    }
    match fy {
        0 => inner(180, 198),
        18 => inner(18, 54) || inner(108, 144) || inner(180, 198),
        36 => inner(108, 144) || inner(180, 198),
        90..=180 => fx <= 54 || inner(144, 216),
        _ => fy == 198 && inner(108, 144),
    }
}

/// Appends the walls of `area` in vanilla's order (rows top to bottom, then columns).
pub fn draw_walls(w: &World, env: &DrawEnv, area: Area, out: &mut Vec<DrawCmd>) {
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            let t = w.tile(x, y);
            let wall = t.wall;
            if wall == 0 || full_tile(w, env, x, y) || ((wall == 318 || t.invisible_wall()) && !env.show_invisible) {
                continue;
            }
            let mut color = env.light(x, y);
            if t.fullbright_wall() || wall == 318 {
                color = [255; 4];
            }
            let mut src_y = t.wall_frame_y() + env.wall_frame(wall) * 180;
            if (242..=243).contains(&wall) {
                let n = 20;
                // `Main.wallFrameCounter[wall]`: still at 0 until the update drives it.
                let frame = (x * 11 + y * 27) % (n * 8);
                src_y = t.wall_frame_y() + 180 * (frame / n);
            }
            if wall == 44 || wall == 346 {
                color = { let d = env.disco(); [d[0], d[1], d[2], 255] };
            }
            if (341..=345).contains(&wall) {
                // Color.Lerp(color, White, 0.5).
                color = [
                    (color[0] as f32 + (255.0 - color[0] as f32) * 0.5) as u8,
                    (color[1] as f32 + (255.0 - color[1] as f32) * 0.5) as u8,
                    (color[2] as f32 + (255.0 - color[2] as f32) * 0.5) as u8,
                    (color[3] as f32 + (255.0 - color[3] as f32) * 0.5) as u8,
                ];
            }
            out.push(DrawCmd {
                tex: Tex::Wall(wall),
                src: [t.wall_frame_x(), src_y, 32, 32],
                pos: [(x * 16 - 8) as f32, (y * 16 - 8) as f32],
                color,
                flip_x: false,
            });
            if wall == 347 {
                // The shimmer glitter overlay (GlowMask 361) at 0.7; its sparkle colour comes with liquid effects.
                out.push(DrawCmd {
                    tex: Tex::Glow(361),
                    src: [t.wall_frame_x(), src_y, 32, 32],
                    pos: [(x * 16 - 8) as f32, (y * 16 - 8) as f32],
                    color: color_mul(color, 0.7),
                    flip_x: false,
                });
            }
        }
    }
}
