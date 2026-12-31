//! `WallDrawing.DrawWalls`: one 32×32 cell per wall, centred on its tile, skipped behind full tiles.

use super::{color_mul, Area, BlackStrips, DrawCmd, DrawEnv, Tex};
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

/// `WorldGen.SolidTile(Tile)`.
fn solid_tile(t: &crate::Tile) -> bool {
    t.active()
        && main::TILE_SOLID.has(t.tile_type as u32)
        && !main::TILE_SOLID_TOP.has(t.tile_type as u32)
        && !t.half_brick()
        && t.slope() == 0
        && !t.in_active()
}

/// Appends the walls of `area` in vanilla's order (rows top to bottom, then columns).
pub fn draw_walls(w: &World, env: &DrawEnv, area: Area, out: &mut Vec<DrawCmd>) {
    join_walls(vec![draw_wall_rows(w, env, area)], out);
}

/// Puts the walls of areas one below the other together: the same list as if they had been one area.
pub fn join_walls(mut parts: Vec<[Vec<DrawCmd>; 2]>, out: &mut Vec<DrawCmd>) {
    parts.iter_mut().for_each(|p| out.append(&mut p[0]));
    // Vanilla's black strips share the wall batch; they never overlap a drawn wall, so their place in the order does
    // not change the picture.
    parts.iter_mut().for_each(|p| out.append(&mut p[1]));
}

/// The walls of `area` and its black strips.
pub fn draw_wall_rows(w: &World, env: &DrawEnv, area: Area) -> [Vec<DrawCmd>; 2] {
    let mut out = Vec::new();
    // `DrawWalls`' outline thresholds.
    let q = (120.0 * (1.0 - env.quality) + 40.0 * env.quality) as i32;
    let (o_r, o_g, o_b) = ((q as f32 * 0.4) as u8, (q as f32 * 0.35) as u8, (q as f32 * 0.3) as u8);
    let mut blacks = BlackStrips::default();
    let mut black_out = Vec::new();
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
            // DrawOwnBlacks is true: an unlit wall becomes part of a black strip.
            if color[0] == 0 && color[1] == 0 && color[2] == 0 {
                blacks.add(x, y, &mut black_out);
                continue;
            }
            let mut src_y = t.wall_frame_y() + env.wall_frame(wall) * 180;
            if (242..=243).contains(&wall) {
                let n = 20;
                // `Main.wallFrameCounter[wall]`: still at 0 until the update drives it.
                let frame = (x * 11 + y * 27) % (n * 8);
                src_y = t.wall_frame_y() + 180 * (frame / n);
            }
            let pos = [(x * 16 - 8) as f32, (y * 16 - 8) as f32];
            let src = [t.wall_frame_x(), src_y, 32, 32];
            let lerp_white = |c: [u8; 4]| c.map(|v| (v as f32 + (255.0 - v as f32) * 0.5) as u8);
            let disco = { let d = env.disco(); [d[0], d[1], d[2], 255] };
            let mut cmd = DrawCmd { pieces: None, paint: super::paint::wall_paint(t.wall_color(), wall as i32), corners: None, size: None, tex: Tex::Wall(w.look(x, y).1), src, pos, color, flip_x: false };
            if env.lit() && !env.retro && !main::WALL_LIGHT.has(wall as u32) && wall != 241 && !(88..=93).contains(&wall) && !solid_tile(t) {
                let mut corners = if wall == 346 || wall == 44 { [disco; 4] } else { env.corner_colors(x, y) };
                if (341..=345).contains(&wall) {
                    corners = corners.map(lerp_white);
                }
                if t.fullbright_wall() {
                    corners = [[255; 4]; 4];
                }
                cmd.corners = Some(corners);
            } else {
                let mut c = color;
                if wall == 44 || wall == 346 {
                    c = disco;
                }
                if (341..=345).contains(&wall) {
                    c = lerp_white(c);
                }
                cmd.color = c;
            }
            out.push(cmd);
            if wall == 347 {
                // The shimmer glitter overlay (GlowMask 361) at 0.7; its sparkle colour comes with liquid effects.
                out.push(DrawCmd { pieces: None, paint: None, corners: None, size: None, tex: Tex::Glow(361), src, pos, color: color_mul(color, 0.7), flip_x: false });
            }
            // Outlines where a neighbouring wall does not blend with this one.
            if env.lit() && (color[0] > o_r || color[1] > o_g || color[2] > o_b) {
                let blend = |xx: i32, yy: i32| {
                    let n = w.tile(xx, yy).wall;
                    n > 0 && main::WALL_BLEND.get(n as u32) != main::WALL_BLEND.get(wall as u32)
                };
                let outline = |dx: f32, dy: f32, src: [i32; 4]| DrawCmd { pieces: None, paint: None,
                    corners: None,
                    size: None,
                    tex: Tex::WallOutline,
                    src,
                    pos: [(x * 16) as f32 + dx, (y * 16) as f32 + dy],
                    color,
                    flip_x: false,
                };
                if blend(x - 1, y) {
                    out.push(outline(0.0, 0.0, [0, 0, 2, 16]));
                }
                if blend(x + 1, y) {
                    out.push(outline(14.0, 0.0, [14, 0, 2, 16]));
                }
                if blend(x, y - 1) {
                    out.push(outline(0.0, 0.0, [0, 0, 16, 2]));
                }
                if blend(x, y + 1) {
                    out.push(outline(0.0, 14.0, [0, 14, 16, 2]));
                }
            }
        }
    }
    blacks.flush(&mut black_out);
    [out, black_out]
}
