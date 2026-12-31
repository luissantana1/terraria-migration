//! `TileDrawing.Draw` / `DrawSingleTile` / `DrawBasicTile`: the per-tile draw for one layer (solid or non-solid),
//! sorted into vanilla's tile-batch layers (behind, tiles, over).
//!
//! What vanilla queues instead ([`super::specials`]: grass, vines, tall plants, hanging things) is skipped here. Liquid behind tiles
//! (`DrawTile_LiquidBehindTile`) is drawn in the solid pass first, as vanilla's layer order puts it. The particles are the client's.

use super::flames::FlameTile;
use super::sight::{is_harvestable, tile_light};
use super::specials::{queue, Way};
use super::tile_data::tile_draw_data;
use super::{color_mul, Area, BlackStrips, DrawCmd, DrawEnv, Pieces, Tex};
use crate::tables::{main, tile_sets};
use crate::{Tile, World};

/// Vanilla's tile-batch layers, drawn in this order.
const LAYER_BEHIND: usize = 0;
const LAYER_TILES: usize = 1;
const LAYER_OVER: usize = 2;

/// `TileDrawing.IsTileDrawLayerSolid`.
pub(super) fn draws_in_solid_layer(ty: u16) -> bool {
    match tile_sets::DRAW_TILE_IN_SOLID_LAYER.get(ty as u32) {
        -1 => main::TILE_SOLID.has(ty as u32),
        v => v != 0,
    }
}

/// `TileDrawing.IsVisible`.
pub fn is_visible(t: &Tile, env: &DrawEnv) -> bool {
    let invisible = t.invisible_block() || (t.tile_type == 19 && t.frame_y / 18 == 48) || matches!(t.tile_type, 541 | 631);
    !invisible || env.show_invisible
}

/// `Tile.actColor`: actuated-off tiles draw at 40 %.
fn act_color(t: &Tile, c: [u8; 4]) -> [u8; 4] {
    if !t.in_active() {
        return c;
    }
    let f = |v: u8| (0.4 * v as f64) as u8;
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

/// `TileDrawing.ShouldTileShine`.
/// `shine2`: GetTileDrawData's per-tile override of `Main.tileShine2` (vanilla writes the global for 185/186 just
/// before this reads it).
fn should_tile_shine(env: &DrawEnv, ty: u16, frame_x: i16, shine2: Option<bool>) -> bool {
    if (env.shimmer_alpha > 0.0 && main::TILE_SOLID.has(ty as u32)) || matches!(ty, 165 | 693 | 694) {
        return true;
    }
    if !shine2.unwrap_or_else(|| main::TILE_SHINE2.has(ty as u32)) {
        return false;
    }
    match ty {
        467 | 468 => (144..178).contains(&frame_x),
        21 | 441 => (36..178).contains(&frame_x),
        _ => true,
    }
}

/// `Main.shine(Color, type)`.
fn shine(env: &DrawEnv, c: [u8; 4], ty: u16) -> [u8; 4] {
    let (r, g, b) = (c[0] as f32, c[1] as f32, c[2] as f32);
    let (mut nr, mut ng, mut nb) = (c[0] as i32, c[1] as i32, c[2] as i32);
    let mut k = 0.6f32;
    match ty {
        25 => {
            nr = (r * 0.95) as i32;
            ng = (g * 0.85) as i32;
            nb = (c[2] as f64 * 1.1) as i32;
        }
        117 => {
            nr = (r * 1.1) as i32;
            ng = g as i32;
            nb = (c[2] as f64 * 1.2) as i32;
        }
        204 => {
            k = 0.3 + env.anim.mouse_text_color as f32 / 300.0;
            nr = ((r * (1.3 * k)) as i32).min(255);
            return [nr as u8, ng as u8, nb as u8, 255];
        }
        211 => {
            k = 0.3 + env.anim.mouse_text_color as f32 / 300.0;
            ng = (g * (1.5 * k)) as i32;
            nb = (b * (1.1 * k)) as i32;
        }
        147 | 161 => {
            nr = (r * 1.1) as i32;
            ng = (g * 1.12) as i32;
            nb = (c[2] as f64 * 1.15) as i32;
        }
        163 => {
            nr = (r * 1.05) as i32;
            ng = (g * 1.1) as i32;
            nb = (c[2] as f64 * 1.15) as i32;
        }
        164 => {
            nr = (r * 1.1) as i32;
            ng = (g * 1.1) as i32;
            nb = (c[2] as f64 * 1.2) as i32;
        }
        178 | 185 | 186 => {
            k = if ty == 178 { 0.5 } else { 0.3 };
            nr = (r * (1.0 + k)) as i32;
            ng = (g * (1.0 + k)) as i32;
            nb = (b * (1.0 + k)) as i32;
        }
        262..=268 => {
            nr += 100;
            ng += 100;
            nb += 100;
        }
        _ => {
            if main::TILE_SHINE2.has(ty as u32) {
                nr = (r * (1.0 + k)) as i32;
                ng = (g * (1.0 + k)) as i32;
                nb = (b * (1.0 + k)) as i32;
            }
        }
    }
    let a = env.shimmer_alpha;
    if a > 0.0 {
        // `Main.shimmerShine` (1.2, 1, 1.6), as the Vector3 overload sets it.
        nr = (nr as f32 * (1.0 - a) + nr as f32 * 1.2 * a) as i32;
        ng = (ng as f32 * (1.0 - a) + ng as f32 * a) as i32;
        nb = (nb as f32 * (1.0 - a) + nb as f32 * 1.6 * a) as i32;
    }
    [nr.min(255) as u8, ng.min(255) as u8, nb.min(255) as u8, c[3]]
}

/// `Main.shine(ref Vector3, type)`.
fn shine_vec(env: &DrawEnv, c: &mut [f32; 3], ty: u16) {
    let mut k = 0.6f32;
    match ty {
        25 => {
            c[0] *= 0.95;
            c[1] *= 0.85;
            c[2] *= 1.1;
        }
        117 => {
            c[0] *= 1.1;
            c[2] *= 1.2;
        }
        204 => {
            k = 0.3 + env.anim.mouse_text_color as f32 / 300.0;
            c[0] *= 1.3 * k;
        }
        211 => {
            k = 0.3 + env.anim.mouse_text_color as f32 / 300.0;
            c[1] *= 1.5 * k;
            c[2] *= 1.1 * k;
        }
        147 | 161 => {
            c[0] *= 1.1;
            c[1] *= 1.12;
            c[2] *= 1.15;
        }
        163 => {
            c[0] *= 1.05;
            c[1] *= 1.1;
            c[2] *= 1.15;
        }
        164 => {
            c[0] *= 1.1;
            c[1] *= 1.1;
            c[2] *= 1.2;
        }
        178 | 185 | 186 => {
            k = if ty == 178 { 0.5 } else { 0.3 };
            c.iter_mut().for_each(|v| *v *= 1.0 + k);
        }
        262..=268 => c.iter_mut().for_each(|v| *v += 0.39),
        _ => {
            if main::TILE_SHINE2.has(ty as u32) {
                c.iter_mut().for_each(|v| *v *= 1.0 + k);
            }
        }
    }
    let a = env.shimmer_alpha;
    if a > 0.0 {
        let shine = [1.2f32, 1.0, 1.6];
        for i in 0..3 {
            c[i] = (c[i] * (1.0 - a) + c[i] * shine[i] * a).min(1.0);
        }
    }
}

/// `TileDrawing.GetFinalLight(Tile, type, ref Vector3, ref Vector3)` with a white tint.
fn final_light_vec(env: &DrawEnv, t: &Tile, c: &mut [f32; 3], shine2: Option<bool>) {
    if t.in_active() {
        c.iter_mut().for_each(|v| *v *= 0.4);
    } else if should_tile_shine(env, t.tile_type, t.frame_x, shine2) {
        shine_vec(env, c, t.tile_type);
    }
}

/// The colour a sliced piece draws with: `(int)(light × 255)`, clamped, opaque.
fn piece_color(c: [f32; 3]) -> [u8; 4] {
    let ch = |v: f32| ((v * 255.0) as i32).min(255).max(0) as u8;
    [ch(c[0]), ch(c[1]), ch(c[2]), 255]
}

/// `TileDrawing.DrawSingleTile_SlicedBlock`: a bright block in nine pieces, a dim one in four, each lit by the mean of
/// its own light and the neighbours', a dark one whole. The quality says from which light on (`PreDrawTiles`' two requirements).
fn sliced_block(env: &DrawEnv, x: i32, y: i32, info: &Info, pos: [f32; 2], o: &mut Out<'_>) {
    let Some(view) = &env.light else { return };
    let l = info.light;
    let own = [l[0] as f32 / 255.0, l[1] as f32 / 255.0, l[2] as f32 / 255.0];
    let (fx, fy) = (info.frame_x + info.add_fr_x, info.frame_y + info.add_fr_y);
    let piece = |slice: [f32; 3]| {
        let mut c = [(slice[0] + own[0]) * 0.5, (slice[1] + own[1]) * 0.5, (slice[2] + own[2]) * 0.5];
        final_light_vec(env, &info.tile, &mut c, info.shine2);
        let [r, g, b, _] = piece_color(c);
        [r, g, b]
    };
    let mut push = |pieces: Pieces| {
        let whole = DrawCmd { pieces: Some(pieces), paint: info.paint, corners: None, size: None, tex: Tex::Tile(info.sheet), src: [fx, fy, 16, 16], pos, color: [255; 4], flip_x: info.flip_x };
        // The passes of the paints know no blocks.
        if info.paint.is_some() {
            whole.each_piece(|c| o.layers[o.layer].push(c));
        } else {
            o.layers[o.layer].push(whole);
        }
    };
    let above = |low: f32, high: f32| {
        let n = low * (1.0 - env.quality) + high * env.quality;
        l[0] > n as u8 || l[1] > (n as f64 * 1.1) as u8 || l[2] > (n as f64 * 1.2) as u8
    };
    if above(255.0, 30.0) {
        let slices = if info.tile.fullbright_block() { [[1.0; 3]; 9] } else { view.nine_slice(x, y) };
        push(Pieces { four: false, colors: slices.map(piece) });
    } else if above(50.0, 2.0) {
        let slices = if info.tile.fullbright_block() { [[1.0; 3]; 4] } else { view.four_slice(x, y) };
        let mut colors = [[0; 3]; 9];
        colors.iter_mut().zip(slices).for_each(|(c, s)| *c = piece(s));
        push(Pieces { four: true, colors });
    } else {
        o.draw(info, pos, [fx, fy, info.width, info.height]);
    }
}

/// `TileDrawing.GetFinalLight`.
fn final_light(env: &DrawEnv, t: &Tile, light: [u8; 4], tint: [u8; 4], shine2: Option<bool>) -> [u8; 4] {
    let ch = |a: u8, b: u8| ((a as f32 * b as f32) / 255.0) as i32;
    let mut c = [ch(light[0], tint[0]).min(255) as u8, ch(light[1], tint[1]).min(255) as u8, ch(light[2], tint[2]).min(255) as u8, 255];
    if t.fullbright_block() {
        c = [255; 4];
    }
    if t.in_active() {
        c = act_color(t, c);
    } else if should_tile_shine(env, t.tile_type, t.frame_x, shine2) {
        c = shine(env, c, t.tile_type);
    }
    c
}

/// Everything `DrawBasicTile` and the glow pass need about one tile.
struct Info {
    tile: Tile,
    ty: u16,
    /// The number of its picture.
    sheet: u16,
    frame_x: i32,
    frame_y: i32,
    width: i32,
    height: i32,
    add_fr_x: i32,
    add_fr_y: i32,
    flip_x: bool,
    half_brick_height: i32,
    color: [u8; 4],
    /// `tileLight` before `GetFinalLight` (the sliced draw mixes it with its neighbours).
    light: [u8; 4],
    /// GetTileDrawData's per-tile `Main.tileShine2` override.
    shine2: Option<bool>,
    /// The TileShader pass of the painted texture (plan 69, 7g2 e); `None` for no paint.
    paint: Option<super::paint::PaintPass>,
}

struct Out<'a> {
    layers: &'a mut [Vec<DrawCmd>; 3],
    layer: usize,
}

impl Out<'_> {
    fn draw(&mut self, info: &Info, pos: [f32; 2], src: [i32; 4]) {
        self.draw_tex(Tex::Tile(info.sheet), info, pos, src, info.color);
    }

    /// A critter cage's lid: the cage-top texture, painted with the tile's paint through the cage-top settings.
    fn draw_cage_top(&mut self, info: &Info, pos: [f32; 2], src: [i32; 4], style: u16) {
        if src[2] <= 0 || src[3] <= 0 {
            return;
        }
        let paint = super::paint::cage_top_paint(info.tile.color());
        self.layers[self.layer].push(DrawCmd { pieces: None, paint, corners: None, size: None, tex: Tex::CageTop(style), src, pos, color: info.color, flip_x: info.flip_x });
    }

    fn draw_tex(&mut self, tex: Tex, info: &Info, pos: [f32; 2], src: [i32; 4], color: [u8; 4]) {
        if src[2] <= 0 || src[3] <= 0 {
            return;
        }
        // The paint is the tile's texture's (`GetTileDrawTexture`): the other textures of a tile (glow masks, the alchemy plant) are unpainted here.
        let paint = if tex == Tex::Tile(info.sheet) { info.paint } else { None };
        self.layers[self.layer].push(DrawCmd { pieces: None, paint, corners: None, size: None, tex, src, pos, color, flip_x: info.flip_x });
    }
}

/// Appends the tiles of one layer (vanilla draws non-solid first, then solid) for `area`.
/// `water_style` is the liquid style for the liquid drawn behind solid tiles (`DrawTile_LiquidBehindTile`).
pub fn draw_tiles(w: &World, env: &DrawEnv, area: Area, solid_layer: bool, water_style: i32, out: &mut Vec<DrawCmd>) {
    join_tiles(vec![draw_tile_rows(w, env, area, tile_rows(w, area), solid_layer, water_style)], out);
}

/// The rows [`draw_tiles`] draws (`Draw`: from y0 to y1 + 4).
pub fn tile_rows(w: &World, area: Area) -> std::ops::Range<i32> {
    area.y0..(area.y1 + 4).min(w.height as i32 - 1)
}

/// Some of the rows of [`draw_tiles`], drawn apart from the others.
pub struct TileRows {
    layers: [Vec<DrawCmd>; 4],
    blacks: BlackStrips,
}

/// Puts rows drawn apart together, from the top: the same list as if they had been drawn in one go.
pub fn join_tiles(parts: Vec<TileRows>, out: &mut Vec<DrawCmd>) {
    let mut last = BlackStrips::default();
    let mut all: Vec<[Vec<DrawCmd>; 4]> = Vec::with_capacity(parts.len());
    for TileRows { mut layers, blacks } in parts {
        // The last black strip of the rows above is drawn when the next one begins.
        if let Some(at) = blacks.first {
            let mut strip = Vec::new();
            last.flush(&mut strip);
            layers[LAYER_TILES].splice(at..at, strip);
            last = blacks;
        }
        all.push(layers);
    }
    if let Some(l) = all.last_mut() {
        last.flush(&mut l[LAYER_TILES]);
    }
    for layer in [3, LAYER_BEHIND, LAYER_TILES, LAYER_OVER] {
        all.iter_mut().for_each(|l| out.append(&mut l[layer]));
    }
}

/// [`draw_tiles`] for `rows`, a part of [`tile_rows`].
pub fn draw_tile_rows(w: &World, env: &DrawEnv, area: Area, rows: std::ops::Range<i32>, solid_layer: bool, water_style: i32) -> TileRows {
    let mut layers: [Vec<DrawCmd>; 4] = Default::default();
    let mut blacks = BlackStrips::default();
    // Columns from x0 - 2 to x1 + 2.
    for y in rows {
        for x in (area.x0 - 2).max(1)..(area.x1 + 2).min(w.width as i32 - 1) {
            let t = w.tile(x, y);
            if !t.active() || draws_in_solid_layer(t.tile_type) != solid_layer || matches!(queue(env, t), Way::Queued(_) | Way::Skip) {
                continue;
            }
            if solid_layer {
                // Layer_LiquidBehindTiles, drawn before the tile layers.
                super::liquid::draw_liquid_behind_tile(w, env, x, y, water_style, &mut layers[3]);
            }
            let (rest, _) = layers.split_at_mut(3);
            draw_single_tile(w, env, x, y, rest.try_into().unwrap(), &mut blacks);
        }
    }
    TileRows { layers, blacks }
}

/// `TileDrawing.DrawSingleTile`'s test for drawing a tile at all: visible, and lit, glowing or bright (a fullbright or
/// 318 wall). `glows` is whether the tile has a glow mask, a flame or a glow texture. Tree specials queue on the same test
/// (`CacheSpecialDraws_Part1`'s `skipDraw`).
pub(super) fn is_drawn(env: &DrawEnv, tile: &Tile, lit: [u8; 4], glows: bool) -> bool {
    let lit = lit[0] >= 1 || lit[1] >= 1 || lit[2] >= 1 || tile_sets::IGNORE_DRAW_LIGHT_CONDITIONS.has(tile.tile_type as u32);
    let wall_bright = tile.wall > 0 && (tile.wall == 318 || tile.fullbright_wall());
    is_visible(tile, env) && (lit || glows || wall_bright)
}

/// `TileDrawing.DrawSingleTile`, without particles.
fn draw_single_tile(w: &World, env: &DrawEnv, x: i32, y: i32, layers: &mut [Vec<DrawCmd>; 3], blacks: &mut BlackStrips) {
    let tile = *w.tile(x, y);
    if tile.liquid > 0 && tile.tile_type == 518 {
        return;
    }
    let d = tile_draw_data(w, env, x, y);
    let layer = if d.top < 0 {
        LAYER_OVER
    } else if d.top + d.height <= 16 {
        LAYER_TILES
    } else {
        LAYER_BEHIND
    };
    let ty = tile.tile_type;
    let light = tile_light(w, env, x, y, &tile, [d.frame_x as i32, d.frame_y as i32]);
    let visible = is_visible(&tile, env);
    let glows = d.glow.is_some() || main::TILE_GLOW_MASK.get(ty as u32) != -1 || main::TILE_FLAME.has(ty as u32);
    if !is_drawn(env, &tile, light, glows) {
        // DrawOwnBlacks: a visible tile that is not drawn becomes part of a black strip (on the tiles layer).
        if visible {
            blacks.add(x, y, &mut layers[LAYER_TILES]);
        }
        return;
    }
    // `TileDrawing.GetTileDrawTexture`: the tree and palm styles come from the biome, the paint from the tile's colour.
    let style = match ty {
        5 => super::tile_data::get_tree_biome(w, x, y, tile.frame_x as i32, tile.frame_y as i32),
        323 => super::tile_data::get_palm_tree_biome(w, x, y),
        _ => 0,
    };
    // A herb in bloom has the sheet of the next type (only reached with the sway option off).
    let sheet = if ty == 83 && is_harvestable(w, env, tile.frame_x as i32 / 18, y) { 84 } else { ty };
    let mut info = Info {
        paint: super::paint::tile_paint(tile.color(), sheet as i32, style),
        tile,
        ty: sheet,
        sheet: if sheet == ty { w.look(x, y).0 } else { sheet },
        frame_x: d.frame_x as i32,
        frame_y: d.frame_y as i32,
        width: d.width,
        height: d.height,
        add_fr_x: d.add_fr_x,
        add_fr_y: d.add_fr_y,
        flip_x: d.flip_x,
        half_brick_height: d.half_brick_height,
        color: final_light(env, &tile, light, [255; 4], d.shine2),
        light,
        shine2: d.shine2,
    };
    let mut rect = [info.frame_x + info.add_fr_x, info.frame_y + info.add_fr_y, info.width, info.height - info.half_brick_height];
    let mut adjust = (info.width as f32 - 16.0) / 2.0;
    if tile_sets::DO_NOT_ADJUST_DRAW_POSITION_BASED_ON_TILE_WIDTH.has(ty as u32) {
        adjust = 0.0;
    }
    let mut pos = [(x * 16) as f32 - adjust, (y * 16 + d.top + info.half_brick_height) as f32];
    match ty {
        751 => {
            if info.frame_x != 0 || tile.frame_y != 0 {
                return;
            }
            pos[0] += 11.0;
            pos[1] -= 8.0;
        }
        752 => {
            if info.frame_x != 0 || info.frame_y != 0 {
                return;
            }
            pos[0] += 8.0;
        }
        136 => match info.frame_x / 18 {
            1 => pos[0] -= 2.0,
            2 => pos[0] += 2.0,
            _ => {}
        },
        442 => {
            if info.frame_x / 22 == 3 {
                pos[0] += 2.0;
            }
        }
        726 => {
            pos[0] -= 2.0;
            match tile.block_type() {
                3 => {
                    pos[0] -= 6.0;
                    pos[1] += 2.0;
                }
                2 => {
                    pos[0] += 6.0;
                    pos[1] += 2.0;
                }
                5 => pos[0] -= 6.0,
                4 => pos[0] += 6.0,
                _ => {}
            }
        }
        51 | 697 => info.color = color_mul(light, 0.5),
        160 | 692 => info.color = act_color(&tile, { let d = env.disco(); [d[0], d[1], d[2], 255] }),
        129 => {
            info.color = [255, 255, 255, 100];
            if info.frame_x >= 324 {
                info.color = [0; 4];
            }
            if info.frame_y < 36 {
                pos[1] += 2.0 * if info.frame_y == 0 { 1.0 } else { -1.0 };
            } else {
                pos[0] += 2.0 * if info.frame_y == 36 { 1.0 } else { -1.0 };
            }
        }
        723 | 724 => match info.frame_x / 18 {
            0 => pos[1] += 2.0,
            1 => pos[1] -= 2.0,
            2 => pos[0] -= 2.0,
            3 => pos[0] += 2.0,
            _ => {}
        },
        272 => {
            let mut n = env.tile_frame(ty) + x % 2 + y % 2 + x % 3 + y % 3;
            n = (n % 2) * 90;
            info.add_fr_y += n;
            rect[1] += n;
        }
        80 => {
            let (evil, good, crimson) = cactus_type(w, x, y, info.frame_x, info.frame_y);
            if evil {
                rect[1] += 54;
            }
            if good {
                rect[1] += 108;
            }
            if crimson {
                rect[1] += 162;
            }
        }
        323 => {
            if (88..=132).contains(&(tile.frame_x as i32)) {
                return;
            }
            pos[0] += tile.frame_y as f32;
        }
        114 => {
            if info.frame_y > 0 {
                rect[3] += 2;
            }
        }
        _ => {}
    }
    let mut o = Out { layers, layer };
    if ty == 314 {
        draw_minecart_track(w, env, x, y, &info, pos, &mut o);
    } else if ty == 171 {
        draw_xmas_tree(w, env, x, y, &info, d.top, &mut o);
    } else {
        draw_basic_tile(w, env, x, y, &info, rect, pos, &mut o);
        let base = [(x * 16) as f32 - (info.width as f32 - 16.0) / 2.0, (y * 16 + d.top) as f32];
        let tile = FlameTile {
            x,
            y,
            ty,
            raw_frame: [tile.frame_x as i32, tile.frame_y as i32],
            frame: [info.frame_x, info.frame_y],
            add: [info.add_fr_x, info.add_fr_y],
            size: [info.width, info.height],
        };
        super::flames::draw(env, &tile, |tex, src, at, color| o.draw_tex(tex, &info, [base[0] + at[0], base[1] + at[1]], src, color));
    }
    draw_glow_mask(w, env, x, y, &info, rect, pos, &mut o);
    if let Some((tex, src, color)) = d.glow {
        let glow_pos = if tile_sets::PLATFORMS.has(ty as u32) {
            pos
        } else {
            [(x * 16) as f32 - (info.width as f32 - 16.0) / 2.0, (y * 16 + d.top) as f32]
        };
        if ty == 412 {
            // The Ancient Manipulator's glow fades from one of four pictures to the next.
            let (n, part) = (env.tile_frame(ty) / 60, (env.tile_frame(ty) % 60) as f32 / 60.0);
            let of = |n: i32| [src[0], src[1] + n * 54, src[2], src[3]];
            o.draw_tex(tex, &info, glow_pos, of(n), color_mul(color, 1.0 - part));
            o.draw_tex(tex, &info, glow_pos, of((n + 1) % 4), color_mul(color, part));
            return;
        }
        o.layer = LAYER_TILES;
        o.draw_tex(tex, &info, glow_pos, src, color);
    }
}

/// `WorldGen.GetCactusType`: the block the cactus stands on picks its row (corruption, hallow, crimson).
fn cactus_type(w: &World, x: i32, y: i32, frame_x: i32, frame_y: i32) -> (bool, bool, bool) {
    let in_world = |i: i32, j: i32| i >= 2 && j >= 2 && i < w.width as i32 - 2 && j < w.height as i32 - 2;
    let mut i = x;
    if frame_x == 36 {
        i -= 1;
    }
    if frame_x == 54 {
        i += 1;
    }
    if frame_x == 108 {
        i = if frame_y != 18 { i + 1 } else { i - 1 };
    }
    let mut j = y;
    if !in_world(i, j) {
        return (false, false, false);
    }
    let mut t = *w.tile(i, j);
    let mut seen_cactus = t.tile_type == 80 && t.active();
    while !t.active() || !main::TILE_SOLID.has(t.tile_type as u32) || !seen_cactus {
        if t.tile_type == 80 && t.active() {
            seen_cactus = true;
        }
        j += 1;
        if j > y + 20 || !in_world(i, j) {
            break;
        }
        t = *w.tile(i, j);
    }
    if !t.active() {
        return (false, false, false);
    }
    (t.tile_type == 112, t.tile_type == 116, t.tile_type == 234)
}

/// The eight 2-px slices and the 2-px cap of a sloped block (`DrawBasicTile` and the glow pass share it).
fn sloped_slices(slope: u8, frame_x: i32, frame_y: i32) -> impl Iterator<Item = ([f32; 2], [i32; 4])> {
    let slope = slope as i32;
    (0..8)
        .map(move |i| {
            let (mut dy, mut h, mut sy) = (i * -2, 16 - i * 2, 0);
            sy = 16 - h + sy;
            let dx;
            match slope {
                1 => {
                    dy = 0;
                    dx = i * 2;
                    h = 14 - i * 2;
                    sy = 0;
                }
                2 => {
                    dy = 0;
                    dx = 16 - i * 2 - 2;
                    h = 14 - i * 2;
                    sy = 0;
                }
                3 => dx = i * 2,
                _ => dx = 16 - i * 2 - 2,
            }
            ([dx as f32, (i * 2 + dy) as f32], [frame_x + dx, frame_y + sy, 2, h])
        })
        .chain(std::iter::once({
            let cap = if slope <= 2 { 14 } else { 0 };
            ([0.0, cap as f32], [frame_x, frame_y + cap, 16, 2])
        }))
}

/// `TileDrawing.DrawBasicTile`.
#[allow(clippy::too_many_arguments)]
/// `Minecart.TrackColors` (Minecart.cs 1338-1457): the front and back paint of a track piece, mixed from its neighbours' paint.
fn track_colors(w: &World, i: i32, j: i32, t: &Tile) -> (u8, u8) {
    use super::minecart_track as mt;
    let mut front = t.color();
    let mut back = front;
    if t.frame_y == -1 {
        return (front, back);
    }
    let conn = |f: i16, left: bool| -> i32 {
        let k = f as usize;
        if k >= mt::TRACK_FRAMES {
            return 0;
        }
        if left { mt::LEFT_SIDE_CONNECTION[k] } else { mt::RIGHT_SIDE_CONNECTION[k] }
    };
    let (n1, n2, n3, n4) = (conn(t.frame_x, true), conn(t.frame_x, false), conn(t.frame_y, true), conn(t.frame_y, false));
    let mut c = [0i32; 4];
    for k in 0..4usize {
        let v = match k { 1 => n2, 2 => n3, 3 => n4, _ => n1 };
        let off = match v { 0 => -1, 1 => 0, 2 => 1, _ => 0 };
        let nb = if k % 2 != 0 { *w.tile(i + 1, j + off) } else { *w.tile(i - 1, j + off) };
        c[k] = if nb.active() && nb.tile_type == 314 { nb.color() as i32 } else { 0 };
    }
    let (c5, c6, c7, c8) = (c[0], c[1], c[2], c[3]);
    if n1 == n3 {
        if c6 != 0 { front = c6 as u8; } else if c5 != 0 { front = c5 as u8; }
        if c8 != 0 { back = c8 as u8; } else if c7 != 0 { back = c7 as u8; }
        return (front, back);
    }
    if n2 == n4 {
        if c5 != 0 { front = c5 as u8; } else if c6 != 0 { front = c6 as u8; }
        if c7 != 0 { back = c7 as u8; } else if c8 != 0 { back = c8 as u8; }
        return (front, back);
    }
    if c6 == 0 {
        if c5 != 0 { front = c5 as u8; }
    } else if c5 != 0 {
        front = if n2 <= n1 { c6 as u8 } else { c5 as u8 };
    }
    if c8 == 0 {
        if c7 != 0 { back = c7 as u8; }
    } else if c7 != 0 {
        back = if n4 <= n3 { c8 as u8 } else { c7 as u8 };
    }
    (front, back)
}

/// `DrawTile_MinecartTrack` (TileDrawing.cs 3818-3858): the back piece (`frameY`), the front piece (`frameX`), the side decorations
/// and the bumpers. The back rope (`DrawTile_BackRope`) is not drawn (the rope pass is not ported).
/// `TileDrawing.DrawTile_BackRope`: the rope behind a minecart track (314), a planter box (380) or a platform that a
/// rope passes through (`WorldGen.IsRope` with `GetRopeEnds`, range 5). Drawn with the rope tile's texture and paint,
/// source (90, (y + x) % 3 * 18), in `light` (the track passes its final light, the basic tile its `tileLight`).
fn draw_back_rope(w: &World, x: i32, y: i32, info: &Info, light: [u8; 4], o: &mut Out<'_>) {
    // WorldGen.InWorld(x, y, 1)
    if x < 1 || y < 1 || x >= w.width as i32 - 1 || y >= w.height as i32 - 1 {
        return;
    }
    let Some(top) = rope_top(w, x, y) else { return };
    let rope = *w.tile(x, top);
    let sy = (y + x) % 3 * 18;
    let paint = super::paint::tile_paint(rope.color(), rope.tile_type as i32, 0);
    o.layers[o.layer].push(DrawCmd { pieces: None,
        paint,
        corners: None,
        size: None,
        tex: Tex::Tile(rope.tile_type),
        src: [90, sy, 16, 16],
        pos: [(x * 16) as f32, (y * 16) as f32],
        color: light,
        flip_x: info.flip_x,
    });
}

/// `WorldGen.IsRope(x, y, out top, out bottom)` for a non-rope tile (314, 380, platforms): the top rope row when a
/// rope is found within 5 tiles above and below, else `None`.
fn rope_top(w: &World, x: i32, y: i32) -> Option<i32> {
    let t = w.tile(x, y);
    if !t.active() {
        return None;
    }
    let ty = t.tile_type as u32;
    if main::TILE_ROPE.has(ty) {
        // A rope tile itself: IsRope is true but leaves topRopeY at -1 (never reached from the callers).
        return None;
    }
    if ty != 314 && ty != 380 && !tile_sets::PLATFORMS.has(ty) {
        return None;
    }
    let range = 5;
    let mut top = -1;
    let mut k = 1;
    while k <= range && w.in_bounds(x, y - k) {
        let tk = w.tile(x, y - k);
        if !tk.active() {
            break;
        }
        if main::TILE_ROPE.has(tk.tile_type as u32) {
            top = y - k;
            break;
        }
        k += 1;
    }
    let mut bottom = -1;
    let mut l = 1 + (y - top);
    while l <= range + 1 && w.in_bounds(x, top + l) {
        let tl = w.tile(x, top + l);
        if !tl.active() {
            break;
        }
        if main::TILE_ROPE.has(tl.tile_type as u32) {
            bottom = top + l;
            break;
        }
        l += 1;
    }
    if top != -1 && bottom != -1 { Some(top) } else { None }
}

fn draw_minecart_track(w: &World, env: &DrawEnv, x: i32, y: i32, info: &Info, pos: [f32; 2], o: &mut Out<'_>) {
    use super::minecart_track as mt;
    let t = &info.tile;
    let (front, back) = track_colors(w, x, y, t);
    let anim = env.tile_frame(314);
    let src = |id: i32, a: i32| -> [i32; 4] {
        if !(0..40).contains(&id) {
            return [0, 0, 0, 0];
        }
        let p = mt::TEXTURE_POSITION[id as usize];
        let mut sy = p[1];
        if id < 36 && mt::TRACK_TYPE[id as usize] == 2 {
            sy += 18 * a;
        }
        [p[0], sy, 16, 16]
    };
    let fp = super::paint::tile_paint(front, 314, 0);
    let bp = super::paint::tile_paint(back, 314, 0);
    let (fx, fy) = (info.frame_x, info.frame_y);
    let below = [pos[0], pos[1] + 16.0];
    let above = [pos[0], pos[1] - 16.0];
    let left_deco = |f: i32| (0..36).contains(&f) && mt::LEFT_SIDE_CONNECTION[f as usize] == 2;
    let right_deco = |f: i32| (0..36).contains(&f) && mt::RIGHT_SIDE_CONNECTION[f as usize] == 2;
    let bumper = |f: i32| (0..36).contains(&f) && (mt::TILE_HEIGHT[f as usize][0] == -1 || mt::TILE_HEIGHT[f as usize][7] == -1);
    let bouncy = |f: i32| (0..36).contains(&f) && (mt::TILE_HEIGHT[f as usize][0] == -2 || mt::TILE_HEIGHT[f as usize][7] == -2);
    draw_back_rope(w, x, y, info, info.color, o);
    let mut put = |paint: Option<super::paint::PaintPass>, at: [f32; 2], s: [i32; 4]| {
        if s[2] > 0 && s[3] > 0 {
            o.layers[o.layer].push(DrawCmd { pieces: None, paint, corners: None, size: None, tex: Tex::Tile(314), src: s, pos: at, color: info.color, flip_x: info.flip_x });
        }
    };
    if fy != -1 {
        put(bp, pos, src(fy, anim));
    }
    put(fp, pos, src(fx, anim));
    if left_deco(fy) {
        put(bp, below, src(36, 0));
    }
    if left_deco(fx) {
        put(fp, below, src(36, 0));
    }
    if right_deco(fy) {
        put(bp, below, src(37, anim));
    }
    if right_deco(fx) {
        put(fp, below, src(37, 0));
    }
    if bumper(fx) {
        put(fp, above, src(39, 0));
    } else if bouncy(fx) {
        put(fp, above, src(38, 0));
    }
}

fn draw_basic_tile(w: &World, env: &DrawEnv, x: i32, y: i32, info: &Info, rect: [i32; 4], pos: [f32; 2], o: &mut Out<'_>) {
    let t = &info.tile;
    let ty = info.ty as u32;
    let sliced = !tile_sets::DONT_DRAW_TILE_SLICED.has(t.tile_type as u32);
    let slopes = !tile_sets::DONT_DRAW_TILE_SLOPES.has(t.tile_type as u32);
    let at = |dx: f32, dy: f32| [pos[0] + dx, pos[1] + dy];
    let (fx, fy) = (info.frame_x + info.add_fr_x, info.frame_y + info.add_fr_y);
    if info.ty == 380 || tile_sets::PLATFORMS.has(info.ty as u32) {
        draw_back_rope(w, x, y, info, info.light, o);
    }
    if slopes && t.slope() > 0 {
        if tile_sets::PLATFORMS.has(t.tile_type as u32) {
            o.draw(info, pos, rect);
            let below = *w.tile(x, y + 1);
            let below_left = *w.tile(x - 1, y + 1);
            let below_right = *w.tile(x + 1, y + 1);
            let show = env.show_invisible;
            let below_open = !below.active()
                || (!show && below.invisible_block())
                || (below.block_type() != 0 && below.block_type() != if t.slope() == 1 { 5 } else { 4 })
                || !tile_sets::BLOCKS_STAIRS.has(below.tile_type as u32);
            if t.slope() == 1
                && below_right.active()
                && (show || !below_right.invisible_block())
                && main::TILE_SOLID.has(below_right.tile_type as u32)
                && below_right.slope() != 2
                && !below_right.half_brick()
                && below_open
            {
                o.layer = LAYER_BEHIND;
                let sx = if tile_sets::PLATFORMS.has(below_right.tile_type as u32) && below_right.slope() == 0 { 324 } else { 198 };
                o.draw(info, at(0.0, 16.0), [sx, info.frame_y, 16, 16]);
            } else if t.slope() == 2
                && below_left.active()
                && (show || !below_left.invisible_block())
                && main::TILE_SOLID.has(below_left.tile_type as u32)
                && below_left.slope() != 1
                && !below_left.half_brick()
                && below_open
            {
                o.layer = LAYER_BEHIND;
                let sx = if tile_sets::PLATFORMS.has(below_left.tile_type as u32) && below_left.slope() == 0 { 306 } else { 162 };
                o.draw(info, at(0.0, 16.0), [sx, info.frame_y, 16, 16]);
            }
            return;
        }
        if tile_sets::HAS_SLOPE_FRAMES.has(t.tile_type as u32) {
            o.draw(info, pos, [fx, fy, 16, 16]);
            return;
        }
        for (d, src) in sloped_slices(t.slope(), fx, fy) {
            o.draw(info, at(d[0], d[1]), src);
        }
        return;
    }
    let left = *w.tile(x - 1, y);
    let right = *w.tile(x + 1, y);
    if slopes
        && !tile_sets::PLATFORMS.has(ty)
        && !tile_sets::IGNORES_NEARBY_HALFBRICKS_WHEN_DRAWN.has(ty)
        && main::TILE_SOLID.has(ty)
        && !tile_sets::NOT_REALLY_SOLID.has(ty)
        && !t.half_brick()
        && (left.half_brick() || right.half_brick())
    {
        let lower = [fx, fy + 8, info.width, 8];
        if left.half_brick() && right.half_brick() {
            o.draw(info, at(0.0, 8.0), lower);
            let above = *w.tile(x, y - 1);
            let sx = if above.active() && !above.bottom_slope() && above.tile_type == info.ty { 90 } else { 126 };
            o.draw(info, pos, [sx + info.add_fr_x, info.add_fr_y, 16, 8]);
        } else if left.half_brick() {
            let n = if tile_sets::ALL_BLOCKS_WITH_SMOOTH_BORDERS_TO_RESOLVE_HALF_BLOCK_ISSUE.has(ty) { 2 } else { 4 };
            o.draw(info, at(0.0, 8.0), lower);
            o.draw(info, at(n as f32, 0.0), [fx + n, fy, info.width - n, info.height]);
            o.draw(info, pos, [144 + info.add_fr_x, info.add_fr_y, n, 8]);
            if n == 2 {
                o.draw(info, pos, [148 + info.add_fr_x, info.add_fr_y, 2, 2]);
            }
        } else {
            let n = if tile_sets::ALL_BLOCKS_WITH_SMOOTH_BORDERS_TO_RESOLVE_HALF_BLOCK_ISSUE.has(ty) { 2 } else { 4 };
            o.draw(info, at(0.0, 8.0), lower);
            o.draw(info, pos, [fx, fy, info.width - n, info.height]);
            o.draw(info, at((16 - n) as f32, 0.0), [144 + (16 - n), 0, n, 8]);
            if n == 2 {
                o.draw(info, at(14.0, 0.0), [156, 0, 2, 2]);
            }
        }
        return;
    }
    if sliced && !env.retro && main::TILE_SOLID.has(ty) && !t.half_brick() {
        if env.lit() {
            sliced_block(env, x, y, info, pos, o);
        } else {
            o.draw(info, pos, rect);
        }
        return;
    }
    let below = *w.tile(x, y + 1);
    if info.half_brick_height == 8 && (!below.active() || !main::TILE_SOLID.has(below.tile_type as u32) || below.half_brick()) {
        if tile_sets::PLATFORMS.has(ty) {
            o.draw(info, pos, rect);
        } else {
            o.draw(info, pos, [rect[0], rect[1], rect[2], rect[3] - 4]);
            o.draw(info, at(0.0, 4.0), [144 + info.add_fr_x, 66 + info.add_fr_y, info.width, 4]);
        }
        return;
    }
    let lid = tile_sets::CRITTER_CAGE_LID_STYLE.get(ty);
    if lid >= 0 {
        // The cage body, and its lid from the cage-top texture (`Images/CageTop_*`): TileDrawing 1687-1700. Style 0's lid
        // is cut at the texture's 108-pixel repeat.
        if (lid < 3 && rect[1] % 54 == 0) || (lid >= 3 && rect[1] % 36 == 0) {
            o.draw(info, at(0.0, 8.0), [rect[0], rect[1] + 8, rect[2], rect[3] - 8]);
            let lid_x = if lid == 0 { rect[0] % 108 } else { rect[0] };
            o.draw_cage_top(info, at(0.0, -2.0), [lid_x, 0, rect[2], 10], lid as u16);
        } else {
            o.draw(info, pos, rect);
        }
        return;
    }
    if ty == 711 {
        // The outline of all colours turns around the boulder; its top left tile draws the four quarters.
        if rect[0] == 0 && rect[1] == 0 {
            for n in 0..3 {
                let turn = env.anim.global_time_wrapped_hourly % 2.0 / 2.0 + n as f32 * (1.0 / 3.0);
                let [r, g, b, _] = super::liquid::hsl_to_rgb(turn % 1.0, 1.0, 0.5);
                let angle = (turn * std::f32::consts::TAU) as f64;
                for (j, k) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let by = [pos[0] + (j * 16) as f32 + angle.cos() as f32 * 4.0, pos[1] + (k * 16) as f32 + angle.sin() as f32 * 4.0];
                    let src = [info.frame_x + 38 + j * 18, info.frame_y + k * 18, info.width + 2 * j, info.height + 2 * k];
                    o.draw_tex(Tex::Tile(711), info, by.map(f32::floor), src, color_mul([r, g, b, 0], 0.3));
                }
            }
        }
        o.draw(info, pos, [info.frame_x, info.frame_y, info.width, info.height]);
        return;
    }
    o.draw(info, pos, rect);
}

/// `DrawXmasTree`: the tree, its star, garland, bulbs and lights from the bits of the first tile's frame. The bottom tiles (`frameY` 7) of the
/// first column draw it once more, as in vanilla.
fn draw_xmas_tree(w: &World, env: &DrawEnv, x: i32, y: i32, info: &Info, mut top: i32, o: &mut Out<'_>) {
    let (mut fx, mut fy) = (info.frame_x, info.frame_y);
    if fy == 7 && y > 7 {
        top -= 16 * 7;
        let first = w.tile(x, y - 7);
        (fx, fy) = (first.frame_x as i32, first.frame_y as i32);
    }
    if fx < 10 {
        return;
    }
    let pos = [(x * 16) as f32 - (info.width as f32 - 16.0) / 2.0, (y * 16 + top + 2) as f32];
    let light = env.light(x + 1, y - 3);
    o.draw_tex(Tex::Image("Xmas_0"), info, pos, [0, 0, 64, 128], light);
    let (star, garland, bulbs, lights) = (fy & 7, (fy >> 3) & 7, (fy >> 6) & 15, (fy >> 10) & 15);
    for (name, n, row, color) in [
        ("Xmas_3", star, 0, if star == 4 { light } else { [255; 4] }),
        ("Xmas_1", garland, 0, light),
        ("Xmas_2", bulbs, 0, light),
        ("Xmas_4", lights, env.tile_frame(171), [255; 4]),
    ] {
        if n > 0 {
            o.draw_tex(Tex::Image(name), info, pos, [66 * (n - 1), 130 * row, 64, 128], color);
        }
    }
}

/// `TileDrawing.LavaLightA`: four lights per seven tiles, each wandering about its place over a table of noise.
fn lava_light(w: &World, env: &DrawEnv, x: i32, y: i32) -> f32 {
    static NOISE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    let noise = NOISE.get_or_init(|| {
        let mut r = crate::rng::UnifiedRandom::new(0);
        std::array::from_fn(|_| (r.next_double() * 2.0 - 1.0) as f32)
    });
    let linear = |v: f32| {
        let n = v.floor() as i32;
        let part = v - n as f32;
        noise[(n & 255) as usize] * (1.0 - part) + noise[((n + 1) & 255) as usize] * part
    };
    let mix = |mut x: u32, [a, b, c]: [u32; 3], [m, n]: [u32; 2]| {
        x ^= x >> a;
        x = x.wrapping_mul(m);
        x ^= x >> b;
        x = x.wrapping_mul(n);
        x ^ x >> c
    };
    let hash = |x: i32| mix(x as u32, [16, 15, 16], [2146121005, 2221713035]);
    let hash2 = |x: i32| mix(x as u32, [15, 15, 15], [3513297581, 2943497623]);
    let time = env.anim.time_for_visual_effects as f32;
    let far = |x: i32, y: i32, seed: u32| {
        let (gx, gy) = (x / 7, y / 7);
        let drift = |n: u32| linear((((n ^ seed) & 0xFF_FFFF) as f32 + time) * 0.025) * 2.0;
        let cx = (gx as f32 + 0.5) * 7.0 + drift(hash(gx) ^ hash2(gy));
        let cy = (gy as f32 + 0.5) * 7.0 + drift(hash2(gx) ^ hash(gy));
        ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt()
    };
    let near = far(x, y, 2221713035).min(far(x + 3, y, 657044585)).min(far(x, y + 3, 741521833)).min(far(x + 3, y + 3, 56936621));
    let t = 1.0 - (near / 3.5).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    // `WorldGen.SolidTile`: under open air it never goes dark.
    let above = w.tile(x, y - 1);
    let id = above.tile_type as u32;
    let covered = above.active() && !above.in_active() && main::TILE_SOLID.has(id) && !main::TILE_SOLID_TOP.has(id) && !above.half_brick() && above.slope() == 0;
    let least = if covered { 0.0 } else { 0.8 };
    // `Utils.Remap(t, 0.7, 1, least, 1)`.
    least + (1.0 - least) * ((t - 0.7) / (1.0 - 0.7)).clamp(0.0, 1.0)
}

/// The martian conduit plating's glow (350, TileDrawing.cs 1226): one cosine pulse in every third turn of
/// `timeForVisualEffects * 0.08`, dark (-0.2 + 0.2) for the other two. `new Color(Vector4)` cuts to a byte.
fn plating_pulse(time: f64) -> u8 {
    let t = time * 0.08;
    let on = (t / 6.283) as i32 % 3 == 1;
    let v = (-(if on { t } else { 0.0 }).cos() * 0.2 + 0.2) as f32;
    (v * 255.0).clamp(0.0, 255.0) as u8
}

/// The glow-mask pass of `DrawSingleTile` (`Main.tileGlowMask`), with vanilla's resting colours for the animated ones.
#[allow(clippy::too_many_arguments)]
fn draw_glow_mask(w: &World, env: &DrawEnv, x: i32, y: i32, info: &Info, rect: [i32; 4], pos: [f32; 2], o: &mut Out<'_>) {
    if let Some(n) = w.own_at(x, y).and_then(|n| usize::try_from(n - crate::tables::VANILLA_TILE_COUNT as i32).ok()) {
        if w.own_looks.get(n).is_some_and(|l| l.1) {
            let from = [info.frame_x + info.add_fr_x, info.frame_y + info.add_fr_y, rect[2], rect[3]];
            o.draw_tex(Tex::Glow(crate::OWN_GLOWS + n as u16), info, pos, from, [255; 4]);
        }
        return;
    }
    let mask = main::TILE_GLOW_MASK.get(info.ty as u32);
    if mask == -1 {
        return;
    }
    let mut tex = Tex::Glow(mask as u16);
    let mut color = [255u8; 4];
    let mut add_fr_y = info.add_fr_y;
    match info.ty {
        718 => color = [0; 4],
        633 => {
            let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * 0.75) as u8;
            color = [lerp(255, info.color[0]), lerp(255, info.color[1]), lerp(255, info.color[2]), lerp(255, info.color[3])];
        }
        627 | 628 | 692 => color = { let d = env.disco(); [d[0], d[1], d[2], 255] },
        391 => color = [250, 250, 250, 200],
        429 | 445 => {
            tex = Tex::Tile(info.sheet);
            add_fr_y = 18;
        }
        129 => {
            if info.frame_x < 324 {
                return;
            }
            tex = Tex::Tile(129);
            let a = &env.anim;
            let hue = 0.7 + ((std::f32::consts::TAU * a.global_time_wrapped_hourly * 0.16 + x as f32 * 0.3 + y as f32 * 0.7) as f64).sin() as f32 * 0.16;
            let [r, g, b, _] = super::liquid::hsl_to_rgb(hue, 1.0, 0.5);
            let glow = color_mul([r, g, b, 127], 0.3);
            for by in [[2.0, 0.0], [0.0, 2.0], [-2.0, 0.0], [0.0, -2.0]] {
                o.draw_tex(tex, info, [pos[0] + by[0], pos[1] + by[1]], [info.frame_x + info.add_fr_x, info.frame_y + info.add_fr_y + 72, info.width, info.height], glow);
            }
            color = [255, 255, 255, 100];
        }
        725 => return,
        659 | 667 | 708 => color = super::liquid::shimmer_glitter_color_at(true, x as f32, y as f32, env.anim.time_for_visual_effects),
        350 => color = [plating_pulse(env.anim.time_for_visual_effects); 4],
        381 | 517 | 687 => color = super::tile_data::LAVA_MOSS_GLOW,
        534 | 535 | 689 => color = super::tile_data::KRYPTON_MOSS_GLOW,
        536 | 537 | 690 => color = super::tile_data::XENON_MOSS_GLOW,
        539 | 540 | 688 => color = super::tile_data::ARGON_MOSS_GLOW,
        625 | 626 | 691 => color = super::tile_data::VIOLET_MOSS_GLOW,
        370 | 390 => color = super::tile_data::METEOR_GLOW,
        209 => color = crate::light::portal_color(&crate::light::SCENE_DEFAULTS, 0, i32::from(info.frame_x >= 288)),
        717 => {
            let a = lava_light(w, env, x, y);
            let ch = |v: f32| (v * 255.0) as i32 as u8;
            color = [ch(a), ch(a), ch(a), ch(a / 2.0)];
        }
        _ => {}
    }
    let (fx, fy) = (info.frame_x + info.add_fr_x, info.frame_y + add_fr_y);
    let t = &info.tile;
    if t.slope() == 0 && !t.half_brick() {
        o.draw_tex(tex, info, pos, [fx, fy, info.width, info.height], color);
    } else if t.half_brick() {
        o.draw_tex(tex, info, pos, rect, color);
    } else if tile_sets::HAS_SLOPE_FRAMES.has(info.ty as u32) {
        o.draw_tex(tex, info, pos, [fx, fy, 16, 16], color);
    } else {
        for (d, src) in sloped_slices(t.slope(), fx, fy) {
            o.draw_tex(tex, info, [pos[0] + d[0], pos[1] + d[1]], src, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::draw_walls;

    fn flames(ty: u16, fx: i16, fy: i16, env: &DrawEnv, tiles: &[(i32, i32)]) -> Vec<DrawCmd> {
        let mut w = world();
        for &(x, y) in tiles {
            block(&mut w, 10 + x, 12 + y, ty, fx + 18 * x as i16, fy + 18 * y as i16);
        }
        let mut out = Vec::new();
        draw_tiles(&w, env, area(), false, 0, &mut out);
        out.retain(|c| matches!(c.tex, Tex::Flame(_)));
        out
    }

    #[test]
    fn a_torch_draws_seven_jittered_flames_over_itself() {
        let mut env = DrawEnv::default();
        let a = flames(4, 0, 0, &env, &[(0, 0)]);
        assert_eq!(a.len(), 7);
        for c in &a {
            assert_eq!((c.tex, c.src, c.color), (Tex::Flame(0), [0, 0, 20, 20], [100, 100, 100, 0]));
            assert!((c.pos[0] - 158.0).abs() <= 1.5 && c.pos[1] <= 192.0 && c.pos[1] >= 192.0 - 3.5, "{:?}", c.pos);
        }
        assert!(a.iter().any(|c| c.pos != a[0].pos));
        // The jitter holds for five drawn frames, then changes.
        env.anim.tile_frame_seed.on_draw();
        let b = flames(4, 0, 0, &env, &[(0, 0)]);
        for _ in 0..4 {
            env.anim.tile_frame_seed.on_draw();
        }
        assert_eq!(b, flames(4, 0, 0, &env, &[(0, 0)]));
        env.anim.tile_frame_seed.on_draw();
        assert_ne!(b, flames(4, 0, 0, &env, &[(0, 0)]));
        // The rainbow torch burns in the disco colour.
        env.anim.disco = [10, 20, 30];
        assert_eq!(flames(4, 0, 14 * 22, &env, &[(0, 0)])[0].color, [10, 20, 30, 0]);
    }

    #[test]
    fn a_hanging_lantern_moves_its_flame_as_one() {
        let env = DrawEnv::default();
        // Style 1: seven flames for each of its two tiles, with the top tile's jitter.
        let hung = |fy: i16| {
            let mut w = world();
            (0..2).for_each(|y| block(&mut w, 10, 12 + y, 42, 0, fy + 18 * y as i16));
            let mut out = crate::draw::join_specials(vec![crate::draw::draw_special_rows(&w, &env, area(), area().y0..area().y1)]);
            out.retain(|c| matches!(c.tex, Tex::Flame(_)));
            out
        };
        let c = hung(36);
        assert_eq!(c.len(), 14);
        let (top, bottom): (Vec<_>, Vec<_>) = c.iter().partition(|c| c.src[1] < 54);
        let steps = |v: &[&crate::draw::TreeDraw]| v.iter().map(|c| [c.pos[0] - v[0].pos[0], c.pos[1] - v[0].pos[1]]).collect::<Vec<_>>();
        assert_eq!(steps(&top), steps(&bottom));
        // Style 0 has no flame.
        assert!(hung(0).is_empty());
    }

    fn world() -> World {
        World::new(40, 40)
    }

    fn block(w: &mut World, x: i32, y: i32, ty: u16, fx: i16, fy: i16) {
        let t = w.tile_mut(x, y);
        t.set_active(true);
        t.tile_type = ty;
        t.frame_x = fx;
        t.frame_y = fy;
    }

    fn area() -> Area {
        Area { x0: 6, x1: 30, y0: 6, y1: 30 }
    }

    #[test]
    fn a_plain_block_draws_its_frame_at_its_tile() {
        let mut w = world();
        block(&mut w, 10, 12, 1, 36, 18);
        let mut out = Vec::new();
        draw_tiles(&w, &DrawEnv::default(), area(), true, 0, &mut out);
        assert_eq!(out.len(), 1);
        let c = out[0];
        assert_eq!((c.tex, c.src, c.pos, c.color, c.flip_x), (Tex::Tile(1), [36, 18, 16, 16], [160.0, 192.0], [255; 4], false));
        // Non-solid layer: nothing.
        out.clear();
        draw_tiles(&w, &DrawEnv::default(), area(), false, 0, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn the_plating_glow_is_dark_two_turns_of_three() {
        let at = |turn: f64| plating_pulse(turn * 6.283 / 0.08);
        assert_eq!((at(0.5), at(2.5)), (0, 0));
        assert_eq!(at(1.5), 102, "0.4 of 255, the middle of the lit turn");
        assert!(at(1.05) < 10);
    }

    #[test]
    fn half_bricks_and_slopes() {
        let mut w = world();
        // A half brick draws 8 px lower and 8 px shorter (GetTileDrawData's halfBrickHeight).
        block(&mut w, 10, 12, 1, 18, 0);
        w.tile_mut(10, 12).set_half_brick(true);
        // A slope 1 block: eight 2-px slices and a 2-px cap.
        block(&mut w, 20, 12, 1, 18, 0);
        w.tile_mut(20, 12).set_slope(1);
        let mut out = Vec::new();
        draw_tiles(&w, &DrawEnv::default(), area(), true, 0, &mut out);
        let half: Vec<_> = out.iter().filter(|c| c.pos[0] < 200.0).collect();
        assert!(!half.is_empty());
        assert_eq!(half[0].pos[1], 12.0 * 16.0 + 8.0);
        // Eight slices, the last 0 px tall (vanilla's draw of it is a no-op), and the cap.
        let sloped: Vec<_> = out.iter().filter(|c| c.pos[0] >= 320.0).collect();
        assert_eq!(sloped.len(), 8);
        assert_eq!(sloped[0].src, [18, 0, 2, 14]);
        assert_eq!(sloped[7].src, [18, 14, 16, 2], "the cap at the bottom for slopes 1-2");
    }

    #[test]
    fn a_rope_through_a_platform_or_track_draws_behind_it() {
        // DrawTile_BackRope: a rope above and below (within 5 tiles) puts the rope's (90, (x + y) % 3 * 18) frame behind the tile.
        let mut w = world();
        for y in [10, 11, 13] {
            block(&mut w, 10, y, 213, 0, 0);
        }
        block(&mut w, 10, 12, 19, 0, 0);
        for y in [10, 11, 13] {
            block(&mut w, 20, y, 213, 0, 0);
        }
        block(&mut w, 20, 12, 314, 1, -1);
        // A track with no rope: no rope draw.
        block(&mut w, 25, 12, 314, 1, -1);
        let mut out = Vec::new();
        draw_tiles(&w, &DrawEnv::default(), area(), true, 0, &mut out);
        draw_tiles(&w, &DrawEnv::default(), area(), false, 0, &mut out);
        let ropes: Vec<_> = out.iter().filter(|c| c.tex == Tex::Tile(213) && c.src[0] == 90).collect();
        let at = |x: f32| ropes.iter().find(|c| c.pos == [x * 16.0, 192.0]).map(|c| c.src);
        assert_eq!(at(10.0), Some([90, (10 + 12) % 3 * 18, 16, 16]), "behind the platform");
        assert_eq!(at(20.0), Some([90, (20 + 12) % 3 * 18, 16, 16]), "behind the track");
        assert_eq!(at(25.0), None, "no rope, no draw");
        // The rope draw comes before the platform's own draw.
        let rope_i = out.iter().position(|c| c.tex == Tex::Tile(213) && c.pos == [160.0, 192.0] && c.src[0] == 90).unwrap();
        let plat_i = out.iter().position(|c| c.tex == Tex::Tile(19) && c.pos == [160.0, 192.0]).unwrap();
        assert!(rope_i < plat_i);
    }

    #[test]
    fn actuated_tiles_dim() {
        let mut w = world();
        block(&mut w, 10, 12, 1, 18, 18);
        w.tile_mut(10, 12).set_in_active(true);
        let mut out = Vec::new();
        draw_tiles(&w, &DrawEnv::default(), area(), true, 0, &mut out);
        assert_eq!(out[0].color, [102, 102, 102, 255]);
    }

    #[test]
    fn walls_centre_on_their_tile_and_hide_behind_full_tiles() {
        let mut w = world();
        for x in 9..12 {
            w.tile_mut(x, 12).wall = 1;
            block(&mut w, x, 12, 1, 18, 18);
        }
        w.tile_mut(20, 12).wall = 4;
        w.tile_mut(20, 12).set_wall_frame_x(36 * 2);
        // A half brick beside (11, 12) uncovers its wall.
        w.tile_mut(12, 12).wall = 1;
        block(&mut w, 12, 12, 1, 18, 18);
        w.tile_mut(12, 12).set_half_brick(true);
        let mut out = Vec::new();
        draw_walls(&w, &DrawEnv::default(), area(), &mut out);
        // `FullTile` reads the neighbours' blockType() (0 for empty tiles too) and then only the block's frame: an
        // inner frame such as (18, 18) hides the wall, even on a half brick. (11, 12) shows because its right
        // neighbour is a half brick.
        let shown: Vec<_> = out.iter().filter(|c| c.tex == Tex::Wall(1)).map(|c| c.pos[0]).collect();
        assert_eq!(shown, [11.0 * 16.0 - 8.0]);
        // An edge frame does not hide it.
        w.tile_mut(10, 12).frame_y = 0;
        out.clear();
        draw_walls(&w, &DrawEnv::default(), area(), &mut out);
        assert_eq!(out.iter().filter(|c| c.tex == Tex::Wall(1)).count(), 2);
        let lone = out.iter().find(|c| c.tex == Tex::Wall(4)).unwrap();
        assert_eq!((lone.src, lone.pos), ([72, 0, 32, 32], [312.0, 184.0]));
    }

    /// The paint of a tile is the pass of `GetTileDrawTexture`: paint 5 on stone (no special groups) is pass 5; on dirt (a
    /// special-group tile, `DefaultDirt`) the grass paints move to 28-39, so paint 5 is pass 32; paint 0 is no pass.
    #[test]
    fn a_critter_cage_draws_its_body_and_its_lid() {
        // Cage 275 (lid style 0) at frame (0, 0): its rect Y is 0, a multiple of 54, so the body moves 8 px down and the
        // lid (the cage-top texture's first 10 rows) sits 2 px above the tile (TileDrawing 1687-1700). Style 0's lid
        // source X is the rect X modulo 108.
        let mut w = world();
        block(&mut w, 10, 12, 275, 0, 0);
        let mut out = Vec::new();
        draw_tiles(&w, &DrawEnv::default(), area(), false, 0, &mut out);
        let body = out.iter().find(|c| c.tex == Tex::Tile(275)).expect("body");
        let lid = out.iter().find(|c| c.tex == Tex::CageTop(0)).expect("lid");
        // The tile's normal position is (160, 194): its top offset is 2 (`tile_draw_data`, the cage stands 2 px lower).
        assert_eq!(body.pos, [160.0, 202.0]);
        assert_eq!(body.src[1], 8);
        assert_eq!(lid.pos, [160.0, 192.0]);
        assert_eq!(lid.src, [0, 0, body.src[2], 10]);
        assert_eq!(lid.paint, None);
        // A painted cage's lid carries the cage-top settings' pass.
        block(&mut w, 10, 12, 275, 0, 0);
        w.tile_mut(10, 12).set_color(3);
        out.clear();
        draw_tiles(&w, &DrawEnv::default(), area(), false, 0, &mut out);
        let lid = out.iter().find(|c| c.tex == Tex::CageTop(0)).unwrap();
        assert_eq!(lid.paint, super::super::paint::cage_top_paint(3));
        assert!(lid.paint.is_some());
    }

    #[test]
    fn a_painted_tile_carries_its_pass_and_settings() {
        let mut w = world();
        block(&mut w, 10, 12, 1, 36, 18);
        w.tile_mut(10, 12).set_color(5);
        block(&mut w, 11, 12, 2, 36, 18);
        w.tile_mut(11, 12).set_color(5);
        block(&mut w, 12, 12, 1, 36, 18);
        let mut out = Vec::new();
        draw_tiles(&w, &DrawEnv::default(), area(), true, 0, &mut out);
        let stone = out.iter().find(|c| c.pos == [160.0, 192.0]).unwrap();
        let p = stone.paint.expect("painted stone");
        assert_eq!((p.pass, p.settings.use_special_groups), (5, false));
        let dirt = out.iter().find(|c| c.pos == [176.0, 192.0]).unwrap();
        let q = dirt.paint.expect("painted dirt");
        assert_eq!((q.pass, q.settings.use_special_groups), (32, true));
        let plain = out.iter().find(|c| c.pos == [192.0, 192.0]).unwrap();
        assert_eq!(plain.paint, None);
    }

    /// Walls: paint 30 with the wall shader hacks is pass 43 (`ConvertPaintIdToTileShaderIndex`), and a wall with no paint
    /// has no pass.
    #[test]
    fn a_painted_wall_carries_its_pass() {
        let mut w = world();
        w.tile_mut(10, 12).wall = 1;
        w.tile_mut(10, 12).set_wall_color(30);
        w.tile_mut(11, 12).wall = 1;
        let mut out = Vec::new();
        draw_walls(&w, &DrawEnv::default(), area(), &mut out);
        let painted = out.iter().find(|c| c.pos == [152.0, 184.0]).unwrap();
        assert_eq!(painted.paint.map(|p| p.pass), Some(43));
        let plain = out.iter().find(|c| c.pos == [168.0, 184.0]).unwrap();
        assert_eq!(plain.paint, None);
    }
}
