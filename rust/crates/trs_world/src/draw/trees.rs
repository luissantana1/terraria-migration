//! Tree tops, branches and palm tops: `TileDrawing.DrawTrees` (TileDrawing.cs 8211-8505) with its foliage lookups
//! (`WorldGen.GetCommonTreeFoliageData`, `GetGemTreeFoliageData`, `GetVanityTreeFoliageData`, `GetAshTreeFoliageData`,
//! WorldGen.cs 63405-63680) and `GetWindCycle` (TileDrawing.cs 7827-7853). Plan 72 (10a.4), the tree part of plan 67's
//! open items.
//!
//! Vanilla queues a tree special while it draws the tile (`CacheSpecialDraws_Part1`: frame Y at least 198 and frame X at
//! least 22 for the tree types, frame X 88-132 for palms; not drawn when the tile itself is not drawn) and draws the
//! queue after the tiles, in one pass. This module does the same over the same area: [`draw_trees`] appends
//! [`TreeDraw`]s, in tile order (vanilla's queue order is its own loop order; trees rarely overlap).
//!
//! Records are world pixels: vanilla's screen position with the camera removed (`unscaledPosition` is not part of
//! the world). `rotation` is radians and `origin` the sprite origin, as vanilla's `DrawNature` passes them. Lighting is
//! `DrawEnv::light` (white without a light map), fullbright blocks are white. Left out (presentation, not world draw):
//! `EmitTreeLeaves` (the leaf particles) and the mushroom tree's `Lighting.AddLight` (style 14's light, a light source
//! of step 6's light map, not a draw).
//!
//! Inputs: the world header's tree columns (`header_bg.tree_x`) and the `TreeTopsInfo` variations
//! (`header_bg.tree_tops`, read from the file since version 211), `world_surface`, the remix flag, the hallow background
//! style (`DrawAnim::hallow_bg`), the tree wind counter and the sway option (`DrawAnim`), and `DrawEnv::wind_for_visuals`.

use super::paint::{self, PaintPass};
use super::tiles::is_drawn;
use super::tile_data;
use super::{Area, DrawEnv, Tex};
use crate::tables::{main, tile_sets};
use crate::{Tile, World};

/// One tree top, plant, hanging tile or glow mask as vanilla's `DrawNature` / `DrawNatureGlowmask` (or a turned `SpriteBatch.Draw`) draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeDraw {
    /// `TreeTop[n]`, `TreeBranch[n]` or `GlowMask[n]` (`Tex::Glow`).
    pub tex: Tex,
    /// Source rectangle in the texture (x, y, w, h).
    pub src: [i32; 4],
    /// Sprite position in world pixels (vanilla's `position`, with the camera removed).
    pub pos: [f32; 2],
    /// Rotation in radians (the sway: `GetWindCycle` times 0.08 for tops, 0.06 for branches).
    pub rotation: f32,
    /// The sprite origin, in source pixels.
    pub origin: [f32; 2],
    /// Vanilla's 0-255 RGBA (`Lighting.GetColor`, or white for a fullbright block or a glow mask).
    pub color: [u8; 4],
    /// The TileShader pass of the painted texture (`GetTreeFoliageSettings`), `None` for no paint.
    pub paint: Option<PaintPass>,
    /// `SpriteEffects.FlipHorizontally`: the texture is mirrored, the origin stays.
    pub flip: bool,
    pub scale: f32,
    /// `NextNatureRenderer`: drawn with the sun behind it; the sides where another piece goes on (`SideFlags`), -1 for a glow mask.
    pub lit: Option<i8>,
}

/// The sides of a piece near its origin (`GetOriginSides`), besides those of the caller: `SideFlags` Left 1, Right 2, Top 4, Bottom 8.
pub fn seams(src: [i32; 4], origin: [f32; 2], sides: i8) -> Option<i8> {
    let (x, y) = ((origin[0] / src[2] as f32) as f64, (origin[1] / src[3] as f32) as f64);
    let near = [x < 0.25, 1.0 - x < 0.25, y < 0.25, 1.0 - y < 0.25];
    Some(near.iter().enumerate().fold(sides, |s, (i, n)| s | (*n as i8) << i))
}

/// What a `WorldGen.Get*TreeFoliageData` lookup returns: the tree frame (the common lookup adds to it), the texture
/// style, and the top texture's frame size.
struct Foliage {
    style: i32,
    frame: i32,
    width: i32,
    height: i32,
}

fn foliage(style: i32, frame: i32, width: i32, height: i32) -> Option<Foliage> {
    Some(Foliage { style, frame, width, height })
}

/// `Main.tile[x, y]` as the lookups read it: `None` outside the world, where vanilla's array access throws and
/// `DrawTrees`'s try/catch skips the tree.
fn tile_at(w: &World, x: i32, y: i32) -> Option<&Tile> {
    w.in_bounds(x, y).then(|| w.tile(x, y))
}

/// `WorldGen.GetHollowTreeFoliageStyle` (WorldGen.cs 63681-63693): by `hallowBG`.
fn hollow_style(hallow_bg: i32) -> i32 {
    match hallow_bg {
        4 => 19,
        2 | 3 => 20,
        _ => 3,
    }
}

/// `WorldGen.GetCommonTreeFoliageData(i, j, xoffset, ref treeFrame, ...)` (WorldGen.cs 63510-63680): the forest, snow,
/// jungle, hallow, corruption, crimson, desert and mushroom trees, by the first tile below the trunk.
fn common(w: &World, env: &DrawEnv, i: i32, j: i32, xoffset: i32, frame: i32) -> Option<Foliage> {
    let mut frame = frame;
    let num = i + xoffset;
    let (mut tw, mut th) = (80, 80);
    let tops = w.header_bg.tree_tops;
    let tree_x = w.header_bg.tree_x;
    for k in 0..100 {
        let floor_y = j + k;
        let t = tile_at(w, num, floor_y)?;
        match t.tile_type {
            2 | 477 => {
                // `TreeTops.GetTreeStyle` of the forest area the column falls in (`Main.treeX`).
                let variation = if num <= tree_x[0] {
                    tops[0]
                } else if num <= tree_x[1] {
                    tops[1]
                } else if num > tree_x[2] {
                    tops[3]
                } else {
                    tops[2]
                };
                let style = match variation {
                    0 => 0,
                    5 => 10,
                    v => 5 + v,
                };
                return foliage(style, frame, tw, th);
            }
            23 | 661 => return foliage(1, frame, tw, th),
            70 => return foliage(14, frame, tw, th),
            199 | 662 => return foliage(5, frame, tw, th),
            60 => {
                th = 96;
                tw = 114;
                let mut style = 2;
                if tops[5] == 1 {
                    style = 11;
                    tw = 116;
                }
                if floor_y as f64 > w.world_surface {
                    style = 13;
                    tw = 116;
                }
                return foliage(style, frame, tw, th);
            }
            147 => {
                let mut style = 4;
                let v = tops[6];
                if v == 0 {
                    style = 12;
                    if i % 10 == 0 {
                        style = 18;
                    }
                }
                if matches!(v, 2 | 3 | 32 | 4 | 42 | 5 | 7) {
                    let half = w.width as i32 / 2;
                    style = if v % 2 == 0 {
                        if i < half { 16 } else { 17 }
                    } else if i > half {
                        16
                    } else {
                        17
                    };
                }
                return foliage(style, frame, tw, th);
            }
            109 | 492 => {
                th = 140;
                let hollow = hollow_style(env.anim.hallow_bg);
                let mut style = hollow;
                if hollow == 19 {
                    tw = 120;
                }
                if hollow == 20 {
                    style = 20;
                    match i % 6 {
                        1 => frame += 3,
                        2 => frame += 6,
                        3 => frame += 9,
                        4 => frame += 12,
                        5 => frame += 15,
                        _ => {}
                    }
                } else if i % 3 == 1 {
                    frame += 3;
                } else if i % 3 == 2 {
                    frame += 6;
                }
                return foliage(style, frame, tw, th);
            }
            _ => {}
        }
    }
    None
}

/// `WorldGen.GetVanityTreeFoliageData` (WorldGen.cs 63429-63459): the two vanity trees (596 and 616), by grass below.
fn vanity(w: &World, i: i32, j: i32, xoffset: i32, tree_type: u16, frame: i32) -> Option<Foliage> {
    let num = i + xoffset;
    for k in 0..100 {
        let t = tile_at(w, num, j + k)?;
        if tile_sets::conversion::GRASS.has(t.tile_type as u32) {
            let style = match tree_type {
                596 => 29,
                616 => 30,
                _ => continue,
            };
            return foliage(style, frame, 118, 96);
        }
    }
    None
}

/// `WorldGen.GetGemTreeFoliageData` (WorldGen.cs 63460-63509): the gem trees 583-589, by stone or moss below
/// (`GemTreeGroundTest`).
fn gem(w: &World, i: i32, j: i32, xoffset: i32, tree_type: u16, frame: i32) -> Option<Foliage> {
    if !(583..=589).contains(&tree_type) {
        return None;
    }
    let num = i + xoffset;
    for k in 0..100 {
        let t = tile_at(w, num, j + k)?;
        let ty = t.tile_type as u32;
        if tile_sets::conversion::STONE.has(ty) || tile_sets::conversion::MOSS.has(ty) {
            return foliage(22 + (tree_type as i32 - 583), frame, 116, 96);
        }
    }
    None
}

/// `WorldGen.GetAshTreeFoliageData` (WorldGen.cs 63405-63428): the ash tree 634, by the ash block (633) below.
fn ash(w: &World, i: i32, j: i32, xoffset: i32, frame: i32) -> Option<Foliage> {
    let num = i + xoffset;
    for k in 0..100 {
        if tile_at(w, num, j + k)?.tile_type == 633 {
            return foliage(31, frame, 116, 96);
        }
    }
    None
}

/// `TileDrawing.GetWindCycle(x, y, windCounter)` (TileDrawing.cs 7827-7853): the sway of what stands at (x, y), in tile
/// units. Zero behind the surface (above it for the remix world) and when the sway option is off.
pub(super) fn wind_cycle(w: &World, env: &DrawEnv, x: i32, y: i32, counter: f64) -> f32 {
    if !env.anim.tiles_sway_in_wind {
        return 0.0;
    }
    let num = x as f32 * 0.5 + (y / 100) as f32 * 0.5;
    let mut num2 = ((counter * 6.2831854820251465 + num as f64).cos() as f32) * 0.5;
    if env.anim.remix_world {
        if !((y as f64) > w.world_surface) {
            return 0.0;
        }
    } else if !((y as f64) < w.world_surface) {
        return 0.0;
    }
    num2 += env.wind_for_visuals;
    // `Utils.GetLerpValue(0.08f, 0.18f, |WindForVisuals|, clamped: true)`.
    let lerp = ((env.wind_for_visuals.abs() - 0.08) / (0.18 - 0.08)).clamp(0.0, 1.0);
    num2 * lerp
}

/// The type of the ground a tree's foliage stands on, at `xoffset` from its tile (0 for the top, 1 and -1 for the branches), as
/// the foliage lookups find it; `None` when they find no foliage (`EmitTreeLeaves` then does not run).
pub fn leaf_ground(w: &World, tree_type: u16, x: i32, y: i32, xoffset: i32) -> Option<u16> {
    for k in 0..100 {
        let ground = tile_at(w, x + xoffset, y + k)?.tile_type;
        let id = ground as u32;
        let found = match tree_type {
            5 => matches!(ground, 2 | 477 | 23 | 661 | 70 | 199 | 662 | 60 | 147 | 109 | 492),
            583..=589 => tile_sets::conversion::STONE.has(id) || tile_sets::conversion::MOSS.has(id),
            596 | 616 => tile_sets::conversion::GRASS.has(id),
            _ => ground == 633,
        };
        if found {
            return Some(ground);
        }
    }
    None
}

/// The tree frame `WorldGen.GetTreeFrame` reads from the tile's frame Y (220 and 242 pick frames 1 and 2).
fn tree_frame(t: &Tile) -> i32 {
    match t.frame_y {
        220 => 1,
        242 => 2,
        _ => 0,
    }
}

/// The lit colour of a tree draw: `Lighting.GetColor`, or white for a fullbright block.
fn tree_color(env: &DrawEnv, x: i32, y: i32, t: &Tile) -> [u8; 4] {
    if t.fullbright_block() {
        [255; 4]
    } else {
        env.light(x, y)
    }
}

/// Appends the tree tops, branches and palm tops of the visible tiles of `area`, as `TileDrawing.DrawTrees` draws them.
pub fn draw_trees(w: &World, env: &DrawEnv, area: Area, out: &mut Vec<TreeDraw>) {
    let mut rows = super::specials::draw_special_rows(w, env, area, super::tile_rows(w, area));
    out.append(&mut rows[super::specials::Queue::Tree as usize]);
}

/// The special of a tree's or palm's tile, if it has one and the tile itself is drawn (`CacheSpecialDraws_Part1`).
pub(super) fn draw_tree(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile, out: &mut Vec<TreeDraw>) {
    let palm_top = t.tile_type == 323;
    if !(if palm_top { (88..=132).contains(&(t.frame_x as i32)) } else { t.frame_y >= 198 && t.frame_x >= 22 }) {
        return;
    }
    let ty = t.tile_type as u32;
    let glows = tile_data::tile_draw_data(w, env, x, y).glow.is_some() || main::TILE_GLOW_MASK.get(ty) != -1 || main::TILE_FLAME.has(ty);
    if !is_drawn(env, t, env.light(x, y), glows) {
        return;
    }
    if palm_top {
        palm(w, env, x, y, t, out);
    } else {
        tree(w, env, x, y, t, out);
    }
}

/// The tree special of one tree tile: the top (frame X 22), the right branch (44) or the left branch (66).
fn tree(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile, out: &mut Vec<TreeDraw>) {
    let frame = tree_frame(t);
    let ty = t.tile_type;
    let (xoffset, is_top) = match t.frame_x {
        22 => (0, true),
        44 => (1, false),
        66 => (-1, false),
        _ => return,
    };
    let fol = match ty {
        5 => common(w, env, x, y, xoffset, frame),
        583..=589 => gem(w, x, y, xoffset, ty, frame),
        596 | 616 => vanity(w, x, y, xoffset, ty, frame),
        634 => ash(w, x, y, xoffset, frame),
        _ => None,
    };
    let Some(fol) = fol else { return };
    let color = tree_color(env, x, y, t);
    // No sway behind a wall (`if (!flag)`): `flag` is `tile.wall > 0`.
    let wind = if t.wall > 0 { 0.0 } else { wind_cycle(w, env, x, y, env.anim.tree_wind_counter) };
    let style = fol.style;
    let paint_top = paint::foliage_paint(t.color(), style, 0);
    if is_top {
        let (tw, th) = (fol.width, fol.height);
        let pos = [(x * 16 + 8) as f32 + wind * 2.0, (y * 16 + 16) as f32 + wind.abs() * 2.0];
        let src = [fol.frame * (tw + 2), 0, tw, th];
        let (rotation, origin) = (wind * 0.08, [(tw / 2) as f32, th as f32]);
        out.push(TreeDraw { tex: Tex::TreeTop(style as u16), src, pos, rotation, origin, color, paint: paint_top, flip: false, scale: 1.0, lit: seams(src, origin, 0) });
        if ty == 634 {
            out.push(TreeDraw { tex: Tex::Glow(316), src, pos, rotation, origin, color: [255; 4], paint: None, flip: false, scale: 1.0, lit: Some(-1) });
        }
        return;
    }
    let src_y = fol.frame * 42;
    let (pos, src, origin) = if xoffset == 1 {
        // Right branch: (x * 16 + 16, y * 16 + 12); the sway moves it right.
        let mut px = (x * 16 + 16) as f32;
        if wind > 0.0 {
            px += wind;
        }
        px += wind.abs() * 2.0;
        ([px, (y * 16 + 12) as f32], [0, src_y, 40, 40], [40.0, 24.0])
    } else {
        // Left branch: (x * 16, y * 16 + 18); the sway moves it left.
        let mut px = (x * 16) as f32;
        if wind < 0.0 {
            px += wind;
        }
        px -= wind.abs() * 2.0;
        ([px, (y * 16 + 18) as f32], [42, src_y, 40, 40], [0.0, 30.0])
    };
    let rotation = wind * 0.06;
    out.push(TreeDraw { tex: Tex::TreeBranch(style as u16), src, pos, rotation, origin, color, paint: paint_top, flip: false, scale: 1.0, lit: seams(src, origin, 0) });
    if ty == 634 {
        out.push(TreeDraw { tex: Tex::Glow(317), src, pos, rotation, origin, color: [255; 4], paint: None, flip: false, scale: 1.0, lit: Some(-1) });
    }
}

/// The palm top of a palm tile (frame X 88-132; `DrawTrees` 8448-8473): the palm's biome picks the texture row and
/// the 114-pixel variant (biomes 4-7).
fn palm(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile, out: &mut Vec<TreeDraw>) {
    let frame_x = t.frame_x as i32;
    let num16 = match frame_x {
        110 => 1,
        132 => 2,
        _ => 0,
    };
    let biome = tile_data::get_palm_tree_biome(w, x, y);
    let (mut index, mut tw, mut th, mut num19, mut num20) = (15, 80, 80, 32, 0);
    let mut y2 = biome * 82;
    if (4..=7).contains(&biome) {
        index = 21;
        tw = 114;
        th = 98;
        y2 = (biome - 4) * 98;
        num19 = 48;
        num20 = 2;
    }
    let frame_y2 = t.frame_y as i32;
    let wind = if t.wall > 0 { 0.0 } else { wind_cycle(w, env, x, y, env.anim.tree_wind_counter) };
    let pos = [(x * 16 - num19 + frame_y2 + tw / 2) as f32 + wind * 2.0, (y * 16 + 16 + num20) as f32 + wind.abs() * 2.0];
    out.push(TreeDraw {
        tex: Tex::TreeTop(index as u16),
        src: [num16 * (tw + 2), y2, tw, th],
        pos,
        rotation: wind * 0.08,
        origin: [(tw / 2) as f32, th as f32],
        color: tree_color(env, x, y, t),
        paint: paint::foliage_paint(t.color(), index, biome), flip: false, scale: 1.0,
        lit: seams([0, 0, tw, th], [(tw / 2) as f32, th as f32], 0),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        let mut w = World::new(40, 40);
        // The forest columns: x <= 5, x <= 15, x <= 25 and beyond (`Main.treeX`), and the variations (`TreeTops`).
        w.header_bg.tree_x = [5, 15, 25];
        w.header_bg.tree_tops = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        w
    }

    fn set(w: &mut World, x: i32, y: i32, ty: u16, fx: i16, fy: i16) {
        let t = w.tile_mut(x, y);
        t.set_active(true);
        t.tile_type = ty;
        t.frame_x = fx;
        t.frame_y = fy;
    }

    fn area() -> Area {
        Area { x0: 6, x1: 30, y0: 6, y1: 30 }
    }

    fn draw(w: &World, env: &DrawEnv) -> Vec<TreeDraw> {
        let mut out = Vec::new();
        draw_trees(w, env, area(), &mut out);
        out
    }

    /// Whether the sprite's origin, rotation and position are the hand-computed values (rotation and position to 1e-3).
    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    #[test]
    fn a_forest_top_draws_at_its_tile_with_no_sway_above_the_surface() {
        // Trunk at (10, 20), frame Y 198 (the top's frame), grass below at (10, 21). World surface 12 tiles (the
        // default for a 40-tile world), so y = 20 is below it: no sway.
        // DrawTrees 8236-8313: column 10 is <= treeX[1] = 15, so the variation is tops[1] = 0, style 0 (WorldGen 63532).
        let mut w = world();
        set(&mut w, 10, 20, 5, 22, 198);
        set(&mut w, 10, 21, 2, 0, 0);
        let out = draw(&w, &DrawEnv::default());
        assert_eq!(out.len(), 1);
        let d = out[0];
        assert_eq!(d.tex, Tex::TreeTop(0));
        // Frame 0 (frame Y 198 is neither 220 nor 242): src (0, 0, 80, 80); origin (40, 80); position (10*16+8, 20*16+16).
        assert_eq!(d.src, [0, 0, 80, 80]);
        assert!(near(d.pos, [168.0, 336.0]), "{:?}", d.pos);
        assert_eq!(d.origin, [40.0, 80.0]);
        assert_eq!(d.rotation, 0.0);
        assert_eq!(d.color, [255; 4]);
        assert_eq!(d.paint, None);
    }

    #[test]
    fn the_sway_follows_get_wind_cycle() {
        // With the surface at 100 tiles, y = 20 sways. num = 10 * 0.5 + 0 = 5, counter 0, so the cosine is cos(5) = 0.28366.
        // Wind 0.5 gives lerp = clamp((0.5 - 0.08) / 0.1) = 1, so the cycle is 0.28366 * 0.5 + 0.5 = 0.64183.
        // Position: x + 2 * cycle, y + 2 * |cycle|; rotation: 0.08 * cycle (TileDrawing 8304-8307, 8315).
        let mut w = world();
        w.world_surface = 100.0;
        set(&mut w, 10, 20, 5, 22, 198);
        set(&mut w, 10, 21, 2, 0, 0);
        let env = DrawEnv { wind_for_visuals: 0.5, ..DrawEnv::default() };
        let cycle = ((5.0f64).cos() as f32) * 0.5 + 0.5;
        let out = draw(&w, &env);
        assert_eq!(out.len(), 1);
        assert!((out[0].rotation - 0.08 * cycle).abs() < 1e-4, "{}", out[0].rotation);
        assert!(near(out[0].pos, [168.0 + 2.0 * cycle, 336.0 + 2.0 * cycle]), "{:?}", out[0].pos);
        // The sway option off: the same tree stands still.
        let mut env_off = env.clone();
        env_off.anim.tiles_sway_in_wind = false;
        let still = draw(&w, &env_off);
        assert!(near(still[0].pos, [168.0, 336.0]));
        assert_eq!(still[0].rotation, 0.0);
    }

    #[test]
    fn the_style_follows_the_tree_top_variation_of_its_column() {
        // Column 10 is in treeX[1]'s span: tops[1] = 5 maps to style 10 (63529-63534: 5 -> 10); tops[1] = 2 to style 7.
        let mut w = world();
        set(&mut w, 10, 20, 5, 22, 198);
        set(&mut w, 10, 21, 2, 0, 0);
        w.header_bg.tree_tops[1] = 5;
        assert_eq!(draw(&w, &DrawEnv::default())[0].tex, Tex::TreeTop(10));
        w.header_bg.tree_tops[1] = 2;
        assert_eq!(draw(&w, &DrawEnv::default())[0].tex, Tex::TreeTop(7));
        // Column 30 is past treeX[2]: tops[3] picks the style.
        let mut w2 = world();
        set(&mut w2, 30, 20, 5, 22, 198);
        set(&mut w2, 30, 21, 2, 0, 0);
        w2.header_bg.tree_tops[3] = 1;
        assert_eq!(draw(&w2, &DrawEnv::default())[0].tex, Tex::TreeTop(6));
    }

    #[test]
    fn branches_draw_on_their_side_with_their_own_origin() {
        // Frame X 44 looks at column 11 (xoffset +1, 8369: num10 = 1) and draws at (x*16 + 16, y*16 + 12).
        let mut w = world();
        set(&mut w, 10, 20, 5, 44, 198);
        set(&mut w, 11, 21, 2, 0, 0);
        let out = draw(&w, &DrawEnv::default());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].tex, Tex::TreeBranch(0));
        assert_eq!(out[0].src, [0, 0, 40, 40]);
        assert!(near(out[0].pos, [176.0, 332.0]));
        assert_eq!(out[0].origin, [40.0, 24.0]);
        // Frame X 66 looks at column 9 (xoffset -1) and draws at (x*16, y*16 + 18).
        let mut w2 = world();
        set(&mut w2, 10, 20, 5, 66, 198);
        set(&mut w2, 9, 21, 2, 0, 0);
        let out2 = draw(&w2, &DrawEnv::default());
        assert_eq!(out2[0].src, [42, 0, 40, 40]);
        assert!(near(out2[0].pos, [160.0, 338.0]));
        assert_eq!(out2[0].origin, [0.0, 30.0]);
    }

    #[test]
    fn a_tree_frame_220_takes_the_second_row_of_tops() {
        // GetTreeFrame: frame Y 220 is frame 1, so the top's source starts at 1 * (80 + 2) = 82.
        let mut w = world();
        set(&mut w, 10, 20, 5, 22, 220);
        set(&mut w, 10, 21, 2, 0, 0);
        let out = draw(&w, &DrawEnv::default());
        assert_eq!(out[0].src, [82, 0, 80, 80]);
    }

    #[test]
    fn a_gem_tree_on_stone_is_style_22_and_a_mushroom_ground_is_style_14() {
        // Gem tree 583 over stone (tile 1, Conversion.Stone): style 22, a 116 x 96 top (WorldGen 63460-63509).
        let mut w = world();
        set(&mut w, 10, 20, 583, 22, 198);
        set(&mut w, 10, 21, 1, 0, 0);
        let out = draw(&w, &DrawEnv::default());
        assert_eq!(out[0].tex, Tex::TreeTop(22));
        assert_eq!(out[0].src, [0, 0, 116, 96]);
        assert_eq!(out[0].origin, [58.0, 96.0]);
        // Mushroom ground (tile 70) in the common lookup: style 14, 80 x 80.
        let mut w2 = world();
        set(&mut w2, 10, 20, 5, 22, 198);
        set(&mut w2, 10, 21, 70, 0, 0);
        assert_eq!(draw(&w2, &DrawEnv::default())[0].tex, Tex::TreeTop(14));
    }

    #[test]
    fn an_ash_tree_adds_its_glow_mask_after_the_top() {
        // Ash tree 634 over the ash block 633: style 31, a 116 x 96 top, then glow mask 316 at the same place (8316-8322).
        let mut w = world();
        set(&mut w, 10, 20, 634, 22, 198);
        set(&mut w, 10, 21, 633, 0, 0);
        let out = draw(&w, &DrawEnv::default());
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].tex, Tex::TreeTop(31));
        assert_eq!(out[1].tex, Tex::Glow(316));
        assert_eq!(out[1].color, [255; 4]);
        assert_eq!(out[1].pos, out[0].pos);
    }

    #[test]
    fn a_palm_top_takes_its_frame_column_from_frame_x() {
        // Palm 323 at (10, 20), frame X 110 (the middle column, num16 1), frame Y 0. Its biome is 0 (no beach, the
        // soil below is sand, tile 53): texture row 0, 80 x 80. src x = 1 * 82 = 82; position x = 160 - 32 + 0 + 40.
        let mut w = world();
        set(&mut w, 10, 20, 323, 110, 0);
        set(&mut w, 10, 21, 53, 0, 0);
        let out = draw(&w, &DrawEnv::default());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].tex, Tex::TreeTop(15));
        assert_eq!(out[0].src, [82, 0, 80, 80]);
        assert!(near(out[0].pos, [168.0, 336.0]));
        assert_eq!(out[0].origin, [40.0, 80.0]);
    }

    #[test]
    fn a_tree_that_is_not_drawn_queues_nothing() {
        // Frame Y 0 is below the special's frame Y (198), so the tree queues nothing (CacheSpecialDraws_Part1).
        let mut w = world();
        set(&mut w, 10, 20, 5, 22, 0);
        set(&mut w, 10, 21, 2, 0, 0);
        assert!(draw(&w, &DrawEnv::default()).is_empty());
        // A wall behind the trunk turns the sway off (`flag`), not the draw.
        let mut w2 = world();
        set(&mut w2, 10, 20, 5, 22, 198);
        set(&mut w2, 10, 21, 2, 0, 0);
        w2.tile_mut(10, 20).wall = 1;
        w2.world_surface = 100.0;
        let env = DrawEnv { wind_for_visuals: 0.5, ..DrawEnv::default() };
        let out = draw(&w2, &env);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rotation, 0.0);
        assert!(near(out[0].pos, [168.0, 336.0]));
    }

    #[test]
    fn a_top_outside_the_world_draws_nothing() {
        // No grass below the trunk inside the world: the scan runs off the bottom (vanilla throws and skips the tree).
        let mut w = world();
        set(&mut w, 10, 36, 5, 22, 198);
        assert!(draw(&w, &DrawEnv::default()).is_empty());
    }
}
