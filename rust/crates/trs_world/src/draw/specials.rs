//! What `TileDrawing.PostDrawTiles` draws after the non-solid tiles (TileDrawing.cs 419-447): what hangs, tall plants, the void vault's portal, the
//! pylons' crystals, the relics, grass, tree tops and vines, swaying in the wind and when somebody walks through; and the sun altar's orb and the
//! prismatic lacewing's jar of `DrawSpecialTilesLegacy` (8047). Plan 80, V-4.
//!
//! Vanilla's tile loop puts these into queues and skips the tile itself for most ([`queue`]); each queue is drawn whole, one after the other. Its
//! `NextNatureRenderer` keeps grass, plants, trees and vines back until the others are drawn; [`QUEUES`] is that order. The sun's light on
//! leaves (`LitNature`) is not here.
//!
//! Not drawn: the highlight of what the smart cursor points at.

use std::collections::HashMap;

use super::flames::{self, FlameTile};
use super::paint::{tile_paint, PaintPass};
use super::sight::{biome_light, is_harvestable, tile_light};
use super::tile_data::{self, tile_draw_data, TileDrawData};
use super::tiles::{draws_in_solid_layer, is_visible};
use super::trees::{seams, wind_cycle, TreeDraw};
use super::{color_mul, Area, DrawEnv, Tex};
use crate::tables::{main, tile_sets, wall_sets};
use crate::{Tile, World};

/// `WindGrid`: where players moved through the view, for the plants to give way. Vanilla's array covers the view; here only what still moves
/// something is kept (nothing asks for more than [`LONGEST_PUSH`] ticks).
#[derive(Clone, Debug, Default)]
pub struct WindGrid {
    time: i32,
    cells: HashMap<(i32, i32), (i32, i32, i32)>,
}

const LONGEST_PUSH: i32 = 60;

impl WindGrid {
    /// `Update`: `walkers` are the living players' top left, size and speed.
    pub fn update(&mut self, walkers: impl Iterator<Item = ([f32; 2], [i32; 2], [f32; 2])>) {
        self.time += 1;
        let now = self.time;
        self.cells.retain(|_, c| c.0 + LONGEST_PUSH >= now);
        for (pos, size, vel) in walkers {
            if vel == [0.0; 2] || vel.iter().chain(&pos).any(|v| !v.is_finite()) {
                continue;
            }
            let sign = |v: f32| if v == 0.0 { 0 } else { v.signum() as i32 };
            let cell = |v: f32| (v as i32) >> 4;
            for x in cell(pos[0])..=cell(pos[0] + size[0] as f32) {
                for y in cell(pos[1])..=cell(pos[1] + size[1] as f32) {
                    self.cells.insert((x, y), (now, sign(vel[0]), sign(vel[1])));
                }
            }
        }
    }

    /// `GetWindTime`: the ticks since somebody passed (0 after `total`), and which way.
    pub fn passed(&self, x: i32, y: i32, total: i32) -> (i32, [i32; 2]) {
        match self.cells.get(&(x, y)) {
            Some(&(at, dx, dy)) => (if at + total < self.time { 0 } else { self.time - at }, [dx, dy]),
            None => (0, [0; 2]),
        }
    }

    /// `GetWindGridPush` and `GetWindGridPush2Axis`.
    fn push(&self, x: i32, y: i32, total: i32, force: f32) -> [f32; 2] {
        let (left, dir) = self.passed(x, y, total);
        let n = if left >= total / 2 { total - left } else { left };
        dir.map(|d| n as f32 * force * d as f32)
    }

    /// `GetWindGridPushComplex` with three loops, turning each time.
    fn swing(&self, x: i32, y: i32, total: i32, force: f32) -> f32 {
        const LOOPS: i32 = 3;
        let (left, [mut dir, _]) = self.passed(x, y, total);
        let n = left as f32 / total as f32 * LOOPS as f32;
        let (turn, part) = (n as i32, n % 1.0);
        if turn % 2 == 1 {
            dir = -dir;
        }
        let part = if part > 0.5 { 1.0 - part } else { part };
        part * force * dir as f32 * (LOOPS - turn) as f32
    }

    /// `GetHighestWindGridPushComplex`: the swing of the row somebody passed last.
    fn latest_swing(&self, x: i32, y: i32, [w, h]: [i32; 2], total: i32, force: f32) -> f32 {
        let (mut best, mut found) = (i32::MAX, 0.0);
        for j in y..y + h {
            let left = self.passed(x + w / 2, j, total).0;
            if left != 0 && left < best {
                (best, found) = (left, self.swing(x, j, total, force));
            }
        }
        found
    }
}

/// The queues, in the order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queue {
    Legacy,
    Hanging,
    Lens,
    Pylon,
    Relic,
    Tall,
    Grass,
    AnyDirection,
    Tree,
    Vine,
    RisingVine,
}
pub const QUEUES: usize = Queue::RisingVine as usize + 1;

/// How the tile loop treats a tile (the switch of `TileDrawing.Draw`, 536-748).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Drawn as a tile.
    Plain,
    /// Drawn as a tile, and queued.
    Both(Queue),
    /// Only queued.
    Queued(Queue),
    /// Not drawn from here: another tile of the thing is queued for it.
    Skip,
}

pub fn queue(env: &DrawEnv, t: &Tile) -> Way {
    use Queue::*;
    let (fx, fy) = (t.frame_x as i32, t.frame_y as i32);
    let first = |here: bool, q: Queue| if here { Way::Queued(q) } else { Way::Skip };
    match t.tile_type {
        52 | 62 | 115 | 205 | 382 | 528 | 636 | 638 => Way::Queued(Vine),
        549 => Way::Queued(RisingVine),
        34 => first(fx % 54 == 0 && fy % 54 == 0, Hanging),
        698 => first(fx % 18 == 0 && fy == 0, Hanging),
        454 => first(fx % 72 == 0 && fy % 54 == 0, Hanging),
        42 | 270 | 271 | 572 | 581 | 660 => first(fx % 18 == 0 && fy % 36 == 0, Hanging),
        91 => first(fx % 18 == 0 && fy % 54 == 0, Hanging),
        95 | 126 | 444 => first(fx % 36 == 0 && fy % 36 == 0, Hanging),
        465 | 591 | 592 => first(fx % 36 == 0 && fy % 54 == 0, Hanging),
        27 | 236 | 238 | 702 | 485 | 489 | 490 | 521..=527 => first(fx % 36 == 0 && fy == 0, Tall),
        233 => first((fy == 0 && fx % 54 == 0) || (fy == 36 && fx % 36 == 0), Tall),
        652 => first(fx % 36 == 0, Tall),
        651 => first(fx % 54 == 0, Tall),
        530 if fx < 270 => first(fx % 54 == 0 && fy == 0, Tall),
        705 if fx % 486 < 270 => first(fx % 54 == 0 && fy % 36 == 0, Tall),
        493 => first(fy == 0 && fx % 18 == 0, Tall),
        519 => first(fx / 18 <= 4, Tall),
        // They drip and draw nothing.
        373 | 374 | 375 | 461 | 709 => Way::Skip,
        491 if fx == 18 && fy == 18 => Way::Both(Lens),
        597 if fx % 54 == 0 && fy == 0 => Way::Both(Pylon),
        617 if fx % 54 == 0 && fy % 72 == 0 => Way::Both(Relic),
        184 => Way::Queued(AnyDirection),
        227 if matches!(fx, 204 | 238 | 408 | 442 | 476) => Way::Plain,
        ty if env.anim.tiles_sway_in_wind && tile_sets::SWAYS_IN_WIND_BASIC.has(ty as u32) => Way::Queued(Grass),
        237 if fx == 18 && fy == 0 => Way::Both(Legacy),
        620 if fx == 0 && fy == 0 => Way::Both(Legacy),
        395 if fx % 36 == 0 && fy % 36 == 0 => Way::Both(Legacy),
        471 if fx % 54 == 0 && fy % 54 == 0 => Way::Both(Legacy),
        520 => Way::Both(Legacy),
        5 | 583..=589 | 596 | 616 | 634 | 323 => Way::Both(Tree),
        _ => Way::Plain,
    }
}

/// What some rows put into each queue.
pub type SpecialRows = [Vec<TreeDraw>; QUEUES];

/// The queues of all the rows one after the other: the order everything is drawn in.
pub fn join_specials(parts: Vec<SpecialRows>) -> Vec<TreeDraw> {
    (0..QUEUES).flat_map(|q| parts.iter().flat_map(move |p| p[q].iter().copied())).collect()
}

/// The specials whose queued tile lies in `rows` of `area` (vanilla's: twelve tiles more than the view on each side).
pub fn draw_special_rows(w: &World, env: &DrawEnv, area: Area, rows: std::ops::Range<i32>) -> SpecialRows {
    let mut out: SpecialRows = Default::default();
    for y in rows {
        for x in (area.x0 - 2).max(1)..(area.x1 + 2).min(w.width as i32 - 1) {
            let t = w.tile(x, y);
            if !t.active() || draws_in_solid_layer(t.tile_type) {
                continue;
            }
            let (Way::Queued(q) | Way::Both(q)) = queue(env, t) else { continue };
            let out = &mut out[q as usize];
            match q {
                Queue::Legacy => legacy(env, x, y, t, out),
                Queue::Hanging => hanging(w, env, x, y, out),
                Queue::Tall => tall(w, env, x, y, out),
                Queue::Lens => lens(env, x, y, out),
                Queue::Pylon | Queue::Relic => floating(w, env, x, y, t, out),
                Queue::Grass => grass(w, env, x, y, t, out),
                Queue::AnyDirection => any_direction(w, env, x, y, t, out),
                Queue::Tree => super::trees::draw_tree(w, env, x, y, t, out),
                Queue::Vine => {
                    if let Some(root) = vine_root(w, x, y, area.y0) {
                        vine(w, env, x, root, out);
                    }
                }
                Queue::RisingVine => {
                    if let Some(root) = rising_root(w, x, y, area.y0) {
                        rising_vine(w, env, x, root, out);
                    }
                }
            }
        }
    }
    out
}

fn at(w: &World, x: i32, y: i32) -> Tile {
    if w.in_bounds(x, y) {
        *w.tile(x, y)
    } else {
        Tile::default()
    }
}

fn sway(w: &World, env: &DrawEnv, x: i32, y: i32, counter: f64) -> f32 {
    wind_cycle(w, env, x, y, counter)
}

/// `new Rectangle(tileFrameX + addFrX, tileFrameY + addFrY, tileWidth, tileHeight - halfBrickHeight)`.
fn source(d: &TileDrawData) -> [i32; 4] {
    [d.frame_x as i32 + d.add_fr_x, d.frame_y as i32 + d.add_fr_y, d.width, d.height - d.half_brick_height]
}

fn frame(d: &TileDrawData) -> [i32; 2] {
    [d.frame_x as i32, d.frame_y as i32]
}

/// `GetTileDrawTexture`: a herb in bloom has the sheet of the next type.
fn sheet(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile) -> (Tex, Option<PaintPass>) {
    let ty = if t.tile_type == 83 && is_harvestable(w, env, t.frame_x as i32 / 18, y) { 84 } else { t.tile_type };
    (Tex::Tile(if ty == t.tile_type { w.look(x, y).0 } else { ty }), tile_paint(t.color(), ty as i32, 0))
}

/// `DrawGrass`'s wind: none behind a wall or in water.
fn grass_wind(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile) -> f32 {
    if !wall_sets::ALLOWS_WIND.has(t.wall as u32) || !tile_data::in_a_place_with_wind(w, &env.anim, x, y, 1, 1) {
        return 0.0;
    }
    sway(w, env, x, y, env.anim.grass_wind_counter)
}

/// `DrawGrass`, one tile.
fn grass(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile, out: &mut Vec<TreeDraw>) {
    if !is_visible(t, env) {
        return;
    }
    let d = tile_draw_data(w, env, x, y);
    let color = tile_light(w, env, x, y, t, frame(&d));
    let bend = grass_wind(w, env, x, y, t) + env.anim.wind_grid.push(x, y, 20, 0.35)[0];
    let (tex, paint) = sheet(w, env, x, y, t);
    let draw = TreeDraw {
        tex,
        src: source(&d),
        pos: [(x * 16 + 8) as f32 + bend, (y * 16 + 16) as f32 + bend.abs()],
        rotation: bend * 0.1,
        origin: [(d.width / 2) as f32, (16 - d.half_brick_height - d.top) as f32],
        color,
        paint,
        flip: d.flip_x,
        scale: 1.0,
        lit: seams(source(&d), [(d.width / 2) as f32, (16 - d.half_brick_height - d.top) as f32], 0),
    };
    out.push(draw);
    if let Some((tex, src, color)) = d.glow {
        out.push(TreeDraw { tex, src, color, paint: None, lit: Some(-1), ..draw });
    }
}

/// `DrawAnyDirectionalGrass`, one tile: the moss plants on the floor, the ceiling and the walls.
fn any_direction(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile, out: &mut Vec<TreeDraw>) {
    if !is_visible(t, env) {
        return;
    }
    let d = tile_draw_data(w, env, x, y);
    let color = tile_light(w, env, x, y, t, frame(&d));
    let mut wind = grass_wind(w, env, x, y, t);
    let push = env.anim.wind_grid.push(x, y, 20, 0.35);
    let (half, foot) = (d.width / 2, 16 - d.half_brick_height - d.top);
    let mut pos = [(x * 16) as f32, (y * 16) as f32];
    let (mut dir, mut origin) = ([1.0, 0.0], [half as f32, foot as f32]);
    match d.frame_y / 54 {
        0 => pos = [pos[0] + 8.0 + wind, pos[1] + 16.0 + wind.abs()],
        1 => {
            wind = -wind;
            (dir, origin) = ([-1.0, 0.0], [half as f32, -d.top as f32]);
            pos = [pos[0] + 8.0 - wind, pos[1] - wind.abs()];
        }
        2 => {
            (dir, origin) = ([0.0, 1.0], [2.0, (foot / 2) as f32]);
            pos = [pos[0] - wind.abs(), pos[1] + 8.0 + wind];
        }
        3 => {
            wind = -wind;
            (dir, origin) = ([0.0, -1.0], [14.0, (foot / 2) as f32]);
            pos = [pos[0] + 16.0 + wind.abs(), pos[1] + 8.0 - wind];
        }
        _ => {}
    }
    let bend = wind + (push[0] * dir[0] + push[1] * dir[1]);
    let (tex, paint) = sheet(w, env, x, y, t);
    let draw = TreeDraw { tex, src: source(&d), pos, rotation: bend * 0.1, origin, color, paint, flip: d.flip_x, scale: 1.0, lit: seams(source(&d), origin, 0) };
    out.push(draw);
    if let Some((tex, _, color)) = d.glow {
        out.push(TreeDraw { tex, color, paint: None, lit: Some(-1), ..draw });
    }
}

/// `DrawMultiTileGrass`'s sizes and `DrawMultiTileGrassInWind`: sunflowers, large plants, cat tails, the bugs' cages with a flag.
fn tall(w: &World, env: &DrawEnv, x: i32, mut y: i32, out: &mut Vec<TreeDraw>) {
    let first = at(w, x, y);
    let ty = first.tile_type;
    let [sx, sy] = match ty {
        27 => [2, 5],
        236 | 238 | 702 | 485 | 490 | 521..=527 | 652 => [2, 2],
        233 => [if first.frame_y != 0 { 2 } else { 3 }, 2],
        530 | 651 | 705 => [3, 2],
        489 => [2, 3],
        493 => [1, 2],
        519 => {
            // `ClimbCatTail`.
            let (mut n, mut j) = (0, y);
            while j > 10 {
                let t = at(w, x, j);
                if !t.active() || t.tile_type != 519 {
                    break;
                }
                n += 1;
                if t.frame_x >= 180 {
                    break;
                }
                j -= 1;
            }
            y -= n - 1;
            [1, n]
        }
        _ => [1, 1],
    };
    let wind = sway(w, env, x, y, env.anim.sunflower_wind_counter);
    let foot = [(x * 16) as f32 + sx as f32 * 16.0 * 0.5, (y * 16 + 16 * sy) as f32];
    let bend = match ty {
        27 | 519 => 0.07,
        521..=527 => 0.0,
        _ => 0.15,
    };
    let blows = !matches!(ty, 521..=527) && tile_data::in_a_place_with_wind(w, &env.anim, x, y, sx, if ty == 519 { 1 } else { sy });
    for i in x..x + sx {
        for j in y..y + sy {
            let t = at(w, i, j);
            if t.tile_type != ty || !is_visible(&t, env) || !w.in_bounds(i, j) {
                continue;
            }
            let mut high = 1.0 - (j - y + 1) as f32 / sy as f32;
            if high == 0.0 {
                high = 0.1;
            }
            if !blows {
                high = 0.0;
            }
            let mut d = tile_draw_data(w, env, i, j);
            let color = tile_light(w, env, i, j, &t, frame(&d));
            let mut corner = [(i * 16) as f32, (j * 16 + d.top) as f32];
            if ty == 493 && t.frame_y == 0 {
                d.flip_x ^= env.wind_for_visuals >= 0.0;
                corner[0] += if d.flip_x { 6.0 } else { -6.0 };
            }
            let (tex, paint) = sheet(w, env, i, j, &t);
            let sides = (i > x) as i8 | ((i < x + sx - 1) as i8) << 1 | ((j > y) as i8) << 2 | ((j < y + sy - 1) as i8) << 3;
            let draw = TreeDraw {
                tex,
                src: source(&d),
                pos: [foot[0], foot[1] + wind.abs() * 2.0 * high],
                rotation: wind * bend * high,
                origin: [foot[0] - corner[0], foot[1] - corner[1]],
                color,
                paint,
                flip: d.flip_x,
                scale: 1.0,
                lit: seams(source(&d), [foot[0] - corner[0], foot[1] - corner[1]], sides),
            };
            out.push(draw);
            if ty == 27 {
                let [sx, sy, sw, sh] = draw.src;
                out.push(TreeDraw { src: [sx, sy + 74, sw, sh], color: [255; 4], lit: Some(-1), ..draw });
            }
        }
    }
}

/// `WorldGen.IsBelowANonHammeredPlatform`.
fn below_platform(w: &World, x: i32, y: i32) -> bool {
    let t = at(w, x, y - 1);
    t.active() && tile_sets::PLATFORMS.has(t.tile_type as u32) && !t.half_brick() && t.slope() == 0
}

/// How a hanging thing moves (the switch of `DrawMultiTileVinesInWind`): stiff things turn as one by `even`, the others more towards their
/// foot; `rise` lifts them as they swing; the `fixed` ones have a first row that stays.
struct Hang {
    even: Option<f32>,
    rise: f32,
    fixed: bool,
    turn: f32,
}

fn hang(t: &Tile) -> Hang {
    let (stiff, still) = (Some(1.0), Some(0.0));
    let of = |even, rise, fixed, turn| Hang { even, rise, fixed, turn };
    match t.tile_type {
        34 | 126 => match t.frame_y as i32 / 54 + t.frame_x as i32 / 108 * 37 {
            9 => of(None, -1.0, true, 0.15 * 0.3),
            11 | 32 | 33 => of(stiff, 0.0, false, 0.15 * 0.5),
            12 | 18 | 21 => of(None, -1.0, false, 0.15),
            25 | 36 | 39 => of(None, -1.0, true, 0.15),
            37 => of(None, -1.0, true, 0.15 * 0.5),
            40..=43 => of(None, -2.0, true, 0.15 * 0.5),
            44 => of(None, -3.0, false, 0.15),
            23 | 35 | 54 | 55 | 60 | 65 | 68 | 70 => of(still, 0.0, false, 0.15),
            _ => of(stiff, 0.0, false, 0.15),
        },
        42 => match t.frame_y as i32 / 36 {
            0 | 12 | 14 | 28 | 34 | 38 => of(None, -1.0, false, 0.15),
            39..=43 => of(None, -1.0, true, 0.15),
            9 | 30 | 32 | 33 | 35 | 54 | 55 | 60 | 65 | 67 | 70 => of(still, 0.0, false, 0.15),
            _ => of(stiff, 0.0, false, 0.15),
        },
        95 | 270 | 271 | 444 | 454 | 572 | 581 | 660 => of(stiff, 0.0, false, 0.15),
        591 | 592 => of(None, -2.0, false, 0.15),
        698 => of(None, -1.0, false, 0.15),
        _ => of(None, -4.0, false, 0.15),
    }
}

/// `DrawMultiTileVines`'s sizes and `DrawMultiTileVinesInWind`: chandeliers, lanterns, banners, jars on a string.
fn hanging(w: &World, env: &DrawEnv, x: i32, y: i32, out: &mut Vec<TreeDraw>) {
    let first = at(w, x, y);
    let ty = first.tile_type;
    let size @ [sx, sy] = match ty {
        34 => [3, 3],
        454 => [4, 3],
        42 | 270 | 271 | 572 | 581 | 660 => [1, 2],
        91 => [1, 3],
        95 | 126 | 444 => [2, 2],
        465 | 591 | 592 => [2, 3],
        _ => [1, 1],
    };
    let push = env.anim.wind_grid.latest_swing(x, y, size, 60, 1.26);
    // The jar and what hangs out of the wind only answer to who walks by.
    let windy = ty != 698 && tile_data::in_a_place_with_wind(w, &env.anim, x, y, sx, sy);
    let swing = if windy { sway(w, env, x, y, env.anim.sunflower_wind_counter) + push } else { push };
    let mut up = -2.0;
    let below = if matches!(ty, 465 | 591 | 592) { below_platform(w, x, y) && below_platform(w, x + 1, y) } else { sx == 1 && below_platform(w, x, y) };
    if below {
        up -= 8.0;
    }
    let h = hang(&first);
    let nail = [(x * 16) as f32 + sx as f32 * 16.0 * 0.5, (y * 16) as f32 + up + if h.fixed { 16.0 } else { 0.0 }];
    for i in x..x + sx {
        for j in y..y + sy {
            let t = at(w, i, j);
            if t.tile_type != ty || !is_visible(&t, env) || !w.in_bounds(i, j) {
                continue;
            }
            let mut part = h.even.unwrap_or((j - y + 1) as f32 / sy as f32);
            if h.fixed && j == y {
                part = 0.0;
            }
            let d = tile_draw_data(w, env, i, j);
            let color = tile_light(w, env, i, j, &t, frame(&d));
            let corner = [(i * 16) as f32 - if ty == 698 { 10.0 } else { 0.0 }, (j * 16 + d.top) as f32 + up];
            let (tex, paint) = sheet(w, env, i, j, &t);
            let draw = TreeDraw {
                tex,
                src: source(&d),
                pos: [nail[0], nail[1] + swing.abs() * h.rise * part],
                rotation: swing * -h.turn * part,
                origin: [nail[0] - corner[0], nail[1] - corner[1]],
                color,
                paint,
                flip: d.flip_x,
                scale: 1.0,
                lit: None,
            };
            let glass = (ty == 660 && j == y + sy - 1).then_some(TreeDraw { tex: Tex::Image("Extra_260"), color: [255; 4], paint: None, ..draw });
            out.extend(glass);
            out.push(draw);
            if let Some(glass) = glass {
                let hue = (((i + j) % 200) as f32 * 0.11 + env.anim.time_for_visual_effects as f32 / 360.0) % 1.0;
                let [r, g, b, _] = super::liquid::hsl_to_rgb(hue, 1.0, 0.8);
                out.push(TreeDraw { color: [r, g, b, 127], ..glass });
            }
            if ty == 698 {
                jar(env, i, j, draw, out);
            }
            if ty == 592 {
                out.push(TreeDraw { tex: Tex::Glow(294), color: [255, 255, 255, 0], paint: None, ..draw });
            }
            if matches!(ty, 270 | 271 | 581) || main::TILE_FLAME.has(ty as u32) {
                let tile = FlameTile {
                    x: i,
                    y: j,
                    ty,
                    raw_frame: [t.frame_x as i32, t.frame_y as i32],
                    frame: frame(&d),
                    add: [d.add_fr_x, d.add_fr_y],
                    size: [d.width, d.height - d.half_brick_height],
                };
                flames::draw(env, &tile, |tex, src, by, color| {
                    out.push(TreeDraw { tex, src, color, paint: None, pos: [draw.pos[0] + by[0], draw.pos[1] + by[1]], ..draw });
                });
            }
        }
    }
}

/// `CrawlToTopOfVineAndAddSpecialPoint`: the vine's highest tile, if (`x`, `y`) is the first of the vine the tile loop meets from row `from`.
fn vine_root(w: &World, x: i32, y: i32, from: i32) -> Option<i32> {
    let holds = |t: &Tile| {
        let id = t.tile_type as u32;
        t.active() && main::TILE_SOLID.has(id) && !main::TILE_SOLID_TOP.has(id) && !t.bottom_slope() && !t.in_active() && !main::TILE_NO_ATTACH.has(id)
    };
    let mut root = y;
    for j in (1..y).rev() {
        let t = w.tile(x, j);
        if !t.active() || holds(t) {
            root = j + 1;
            break;
        }
    }
    let queued = |j: i32| tile_sets::VINE_THREADS.has(w.tile(x, j).tile_type as u32);
    (!(root.max(from)..y).any(queued)).then_some(root)
}

/// `CrawlToBottomOfReverseVineAndAddSpecialPoint`, likewise.
fn rising_root(w: &World, x: i32, y: i32, from: i32) -> Option<i32> {
    let ends = |t: &Tile| {
        let id = t.tile_type as u32;
        // `WorldGen.TopEdgeCanBeAttachedTo` with `PlatformProperTopFrame`.
        let proper = tile_sets::PLATFORMS.has(id) && matches!(t.frame_x / 18, 0..=7 | 12..=16 | 25 | 26);
        !t.active() || ((main::TILE_SOLID.has(id) || main::TILE_SOLID_TOP.has(id)) && (!t.top_slope() || proper) && !t.half_brick() && !t.in_active())
    };
    if y > from && tile_sets::REVERSE_VINE_THREADS.has(w.tile(x, y - 1).tile_type as u32) && w.tile(x, y - 1).active() {
        return None;
    }
    Some((y..w.height as i32).find(|&k| ends(w.tile(x, k))).map_or(y, |k| k - 1))
}

fn step(pos: &mut [f32; 2], angle: f32) {
    let a = angle as f64;
    pos[0] += a.cos() as f32 * 16.0;
    pos[1] += a.sin() as f32 * 16.0;
}

/// A vine's shape, tile by tile: `DrawVineStrip` and `DrawRisingVineStrip` differ in the push and the direction.
struct Strip {
    pos: [f32; 2],
    amount: f32,
    grow: f32,
    wind: f32,
    /// Tiles in the wind so far.
    windy: i32,
    push: f32,
    last: f32,
}

impl Strip {
    fn new(w: &World, env: &DrawEnv, x: i32, y: i32, top: i32) -> Self {
        let amount = 0.2 + (1.0 - 0.2) * (env.wind_for_visuals.abs() / 1.2);
        Self { pos: [(x * 16 + 8) as f32, top as f32], amount, grow: -0.08 * amount, wind: sway(w, env, x, y, env.anim.vine_wind_counter), windy: 0, push: 0.0, last: 0.0 }
    }

    /// The angle of the next tile, before `sign` turns the wind's part.
    fn next(&mut self, in_wind: bool, push: f32, sign: f32) -> f32 {
        if self.windy >= 5 {
            self.grow += 0.0075 * self.amount;
        }
        if self.windy >= 2 {
            self.grow += 0.0025;
        }
        self.windy += in_wind as i32;
        self.push = if push != 0.0 || self.last == 0.0 { self.push - push } else { self.push * -0.78 };
        self.last = push;
        self.windy as f32 * (sign * self.grow) * self.wind + self.push
    }
}

/// `DrawVineStrip`.
fn vine(w: &World, env: &DrawEnv, x: i32, root: i32, out: &mut Vec<TreeDraw>) {
    let mut s = Strip::new(w, env, x, root, root * 16 - 2);
    for y in root..w.height as i32 - 10 {
        let t = *w.tile(x, y);
        if !t.active() || !tile_sets::VINE_THREADS.has(t.tile_type as u32) {
            break;
        }
        let outside = if env.anim.remix_world { y as f64 > w.world_surface } else { (y as f64) < w.world_surface };
        let angle = s.next(outside && wall_sets::ALLOWS_WIND.has(t.wall as u32), env.anim.wind_grid.push(x, y, 20, 0.01)[0], 1.0);
        if is_visible(&t, env) {
            let d = tile_draw_data(w, env, x, y);
            let mut color = if t.fullbright_block() { [255; 4] } else { env.light(x, y) };
            biome_light(env, t.tile_type, &mut color);
            let (tex, paint) = sheet(w, env, x, y, &t);
            let origin = [(d.width / 2) as f32, (d.half_brick_height - d.top) as f32];
            let below = w.tile(x, y + 1);
            let more = below.active() && tile_sets::VINE_THREADS.has(below.tile_type as u32);
            let draw = TreeDraw { tex, src: source(&d), pos: s.pos, rotation: angle, origin, color, paint, flip: d.flip_x, scale: 1.0, lit: seams(source(&d), origin, more as i8 * 8) };
            out.push(draw);
            if let Some((tex, src, color)) = d.glow {
                out.push(TreeDraw { tex, src, color, paint: None, lit: Some(-1), ..draw });
            }
        }
        step(&mut s.pos, angle + std::f32::consts::FRAC_PI_2);
    }
}

/// `DrawRisingVineStrip`.
fn rising_vine(w: &World, env: &DrawEnv, x: i32, root: i32, out: &mut Vec<TreeDraw>) {
    let mut s = Strip::new(w, env, x, root, root * 16 + 16 + 2);
    for y in (11..=root).rev() {
        let t = *w.tile(x, y);
        if !t.active() || !tile_sets::REVERSE_VINE_THREADS.has(t.tile_type as u32) {
            break;
        }
        let outside = (y as f64) < w.world_surface;
        let angle = s.next(outside && wall_sets::ALLOWS_WIND.has(t.wall as u32), env.anim.wind_grid.push(x, y, 40, -0.004)[0], -1.0);
        if is_visible(&t, env) {
            let d = tile_draw_data(w, env, x, y);
            let color = if t.fullbright_block() { [255; 4] } else { env.light(x, y) };
            let (tex, paint) = sheet(w, env, x, y, &t);
            let origin = [(d.width / 2) as f32, (d.half_brick_height - d.top + d.height) as f32];
            let above = w.tile(x, y - 1);
            let more = above.active() && tile_sets::REVERSE_VINE_THREADS.has(above.tile_type as u32);
            out.push(TreeDraw { tex, src: source(&d), pos: s.pos, rotation: angle, origin, color, paint, flip: d.flip_x, scale: 1.0, lit: seams(source(&d), origin, more as i8 * 4) });
        }
        step(&mut s.pos, angle - std::f32::consts::FRAC_PI_2);
    }
}

fn lerp_to_white(c: [u8; 4], by: f32) -> [u8; 4] {
    c.map(|v| (v as f32 + (255.0 - v as f32) * by) as u8)
}

/// `(MathF.PI * 2f * turn).ToRotationVector2() * far`.
fn round(turn: f32, far: f32) -> [f32; 2] {
    let a = (std::f32::consts::TAU * turn) as f64;
    [a.cos() as f32 * far, a.sin() as f32 * far]
}

/// `sin(GlobalTimeWrappedHourly * 2 pi / seconds)`.
fn wave(env: &DrawEnv, seconds: f32) -> f32 {
    ((env.anim.global_time_wrapped_hourly * std::f32::consts::TAU / seconds) as f64).sin() as f32
}

/// The middle of the void vault's portal: `VoidLensHelper(p.ToWorldCoordinates(), 1f)`.
pub fn lens_middle(x: i32, y: i32) -> [f32; 2] {
    [(x * 16 + 8) as f32, (y * 16 + 6) as f32]
}

/// `VoidLensHelper.DrawToDrawData`.
fn lens(env: &DrawEnv, x: i32, y: i32, out: &mut Vec<TreeDraw>) {
    let pos = lens_middle(x, y);
    let n = ((env.tile_frame_counter(491) as f32 + pos[0] + pos[1]) % 40.0) as i32 / 5;
    let draw = TreeDraw {
        tex: Tex::Image("Projectile_734"),
        src: [0, n * 48, 34, 48],
        pos,
        rotation: 0.0,
        origin: [17.0, 24.0],
        color: lerp_to_white(env.light(x, y), 0.5),
        paint: None,
        flip: false,
        scale: 1.0,
        lit: None,
    };
    out.push(draw);
    let turn = env.anim.global_time_wrapped_hourly / 5.0;
    let wide = round(turn, 1.0)[0];
    let mut n = 0.0f32;
    while n < 1.0 {
        let by = round(turn + n, wide + 2.0);
        out.push(TreeDraw { color: color_mul([127, 50, 127, 0], wide * 0.1 + 0.3), scale: 1.1, pos: [pos[0] + by[0], pos[1] + by[1]], ..draw });
        n += 0.34;
    }
}

/// `DrawTeleportationPylons` and `DrawMasterTrophies`: what floats over a pylon's foot or a relic's.
fn floating(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile, out: &mut Vec<TreeDraw>) {
    let middle = at(w, x + 1, y + 1);
    if !middle.active() || !is_visible(&middle, env) {
        return;
    }
    let light = if middle.fullbright_block() { [255; 4] } else { env.light(x, y) };
    let bob = wave(env, 5.0);
    let kind = t.frame_x as i32 / 54;
    let draw = TreeDraw { tex: Tex::BlackTile, src: [0; 4], pos: [(x * 16 + 24) as f32, (y * 16 + 24) as f32 + bob * 4.0], rotation: 0.0, origin: [25.0; 2], color: light, paint: None, flip: false, scale: 1.0, lit: None };
    let (draw, halo) = if t.tile_type == 597 {
        let row = (env.tile_frame_counter(597) + x + y) % 64 / 8;
        let color = color_mul(lerp_to_white(light, 0.8), 0.7);
        let halo = color_mul(color_mul([255, 255, 255, 0], 0.1), wave(env, 1.0) * 0.2 + 0.8);
        match w.own_pylon(x, y) {
            Some((kind, [wide, high])) => (TreeDraw { tex: Tex::PylonCrystal(kind.into()), src: [0, row * high, wide, high], origin: [wide as f32 / 2.0, high as f32 / 2.0], color, ..draw }, halo),
            None => (TreeDraw { tex: Tex::Image("Extra_181"), src: [(3 + kind) * 30, row * 46, 30, 46], origin: [15.0, 23.0], color, ..draw }, halo),
        }
    } else {
        let halo = color_mul(color_mul([light[0], light[1], light[2], 0], 0.1), wave(env, 2.0) * 0.3 + 0.7);
        (TreeDraw { tex: Tex::Image("Extra_198"), src: [0, kind * 50, 50, 50], flip: t.frame_y / 72 != 0, ..draw }, halo)
    };
    out.push(draw);
    let mut n = 0.0f32;
    while n < 1.0 {
        let by = round(n, 6.0 + bob * 2.0);
        out.push(TreeDraw { color: halo, pos: [draw.pos[0] + by[0], draw.pos[1] + by[1]], ..draw });
        n += 1.0 / 6.0;
    }
}

/// The two of `DrawSpecialTilesLegacy` that hold no item: the orb over the lihzahrd altar and the prismatic lacewing.
/// The item on the furniture whose top left is (`x`, `y`), if there is one: its middle, or its foot on a plate, stands at `at`.
fn contents(env: &DrawEnv, [x, y]: [i32; 2], at: [f32; 2], limit: i32, color: [u8; 4], flip: bool) -> Option<TreeDraw> {
    let c = env.contents.get(&(x, y))?;
    Some(TreeDraw { tex: Tex::Contents, src: [x, y, limit, 0], pos: at, rotation: 0.0, origin: [0.0; 2], color, paint: None, flip, scale: c.scale, lit: None })
}

/// The jar's glass takes the colour of what is in it (TileDrawing.cs 9724-9782).
fn jar(env: &DrawEnv, x: i32, y: i32, glass: TreeDraw, out: &mut Vec<TreeDraw>) {
    let has = env.contents.get(&(x, y));
    let rare = has.map_or(1, |c| c.rare);
    let [r, g, b] = match rare {
        -12 => env.disco(),
        1 => [150, 150, 255],
        2 => [150, 255, 150],
        3 => [255, 200, 150],
        4 => [255, 150, 150],
        5 => [255, 150, 255],
        -11 => [255, 175, 0],
        -1 => [130, 130, 130],
        6 => [210, 160, 255],
        7 => [150, 255, 10],
        8 => [255, 255, 10],
        9 => [5, 200, 255],
        10 => [255, 40, 100],
        11.. => [180, 40, 255],
        _ => [255; 3],
    };
    let tint = [r, g, b, 255];
    let bright = if rare == -1 {
        tint
    } else {
        let [h, s, l] = super::liquid::rgb_to_hsl([r, g, b]);
        let [r, g, b, _] = super::liquid::hsl_to_rgb(h, (s + 0.5).clamp(0.0, 1.0), l.clamp(0.0, 1.0));
        [r, g, b, 127]
    };
    let part = |down: i32| [glass.src[0], glass.src[1] + down, glass.src[2], glass.src[3]];
    out.push(TreeDraw { src: part(92), color: color_mul(tint, 0.25), paint: glass.paint, ..glass });
    // Upright, then turned with the jar.
    let (limit, down) = [(22, 23.0), (18, 28.0), (20, 30.0)][(glass.src[0] / 38).clamp(0, 2) as usize];
    let (sin, cos) = glass.rotation.sin_cos();
    let at = [glass.pos[0] + 2.0 - 2.0 * cos - down * sin, glass.pos[1] - 2.0 * sin + down * cos];
    let light = glass.color.map(|v| (v as f32 + (255.0 - v as f32) * 0.5) as u8);
    out.extend(contents(env, [x, y], at, limit, light, false));
    out.push(TreeDraw { src: part(46), color: bright, ..glass });
}

fn legacy(env: &DrawEnv, x: i32, y: i32, t: &Tile, out: &mut Vec<TreeDraw>) {
    if matches!(t.tile_type, 395 | 471 | 520) {
        let light = env.light(x, y);
        let at = |by: [i32; 2]| [(x * 16 + by[0]) as f32, (y * 16 + by[1]) as f32];
        out.extend(match t.tile_type {
            395 => contents(env, [x, y], at([16, 16]), 20, light, false),
            471 => contents(env, [x, y], at([24, 24]), 40, light, t.frame_x >= 54),
            _ => contents(env, [x, y], at([8, 18]), 0, light, t.frame_x == 0),
        });
        return;
    }
    let draw = TreeDraw { tex: Tex::Image("SunOrb"), src: [0, 0, 26, 26], pos: [(x * 16 + 8) as f32, (y * 16 - 36) as f32], rotation: 0.0, origin: [13.0; 2], color: [255; 4], paint: None, flip: false, scale: 1.0, lit: None };
    if t.tile_type == 237 {
        let p = env.anim.mouse_text_color;
        out.push(TreeDraw { color: [p, p, p, 0], rotation: env.anim.sun_circle, ..draw });
        return;
    }
    let n = env.anim.cage_frame(tile_data::Cage::Butterfly, 8, tile_data::water_animal_cage_frame(x, y, 0, 0));
    let draw = TreeDraw { tex: Tex::Image("Extra_202"), src: [0, 34 * n, 32, 32], pos: [(x * 16) as f32, (y * 16 + 2) as f32], origin: [0.0; 2], ..draw };
    out.push(draw);
    for j in 0..6 {
        let turn = j as f32 / 6.0;
        let rgb = super::liquid::hsl_to_rgb((env.anim.global_time_wrapped_hourly + turn) % 1.0, 1.0, 0.5);
        let half = |v: u8| (127 * v as i32 / 255) as u8;
        let mut color = color_mul([half(rgb[0]), half(rgb[1]), half(rgb[2]), 0], 0.5);
        color[3] = 0;
        let by = round(turn, 4.0);
        out.push(TreeDraw { color, pos: [draw.pos[0] + by[0], draw.pos[1] + by[1]], ..draw });
    }
    out.push(TreeDraw { color: color_mul([255, 255, 255, 0], 0.1), ..draw });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        let mut w = World::new(80, 80);
        w.world_surface = 60.0;
        w
    }

    fn put(w: &mut World, x: i32, y: i32, ty: u16, fx: i32, fy: i32) {
        let t = w.tile_mut(x, y);
        t.set_active(true);
        (t.tile_type, t.frame_x, t.frame_y) = (ty, fx as i16, fy as i16);
    }

    fn draw(w: &World, env: &DrawEnv, rows: &[std::ops::Range<i32>]) -> Vec<TreeDraw> {
        let area = Area { x0: 5, x1: 70, y0: 5, y1: 60 };
        join_specials(rows.iter().map(|r| draw_special_rows(w, env, area, r.clone())).collect())
    }

    fn walk(env: &mut DrawEnv, x: i32, y: i32, ticks: i32) {
        let at = [(x * 16 + 4) as f32, (y * 16 + 4) as f32];
        env.anim.advance_wind(0.0, std::iter::once((at, [2, 2], [3.0, 0.0])));
        (0..ticks).for_each(|_| env.anim.advance_wind(0.0, std::iter::empty()));
    }

    #[test]
    fn a_vine_is_drawn_once_whoever_meets_it() {
        let mut w = world();
        put(&mut w, 20, 9, 2, 0, 0);
        (10..18).for_each(|y| put(&mut w, 20, y, 52, 0, 0));
        let env = DrawEnv::default();
        let all = draw(&w, &env, &[5..60]);
        assert_eq!(all.len(), 8);
        // Straight down without wind, from two pixels above its first tile.
        assert!(all.iter().enumerate().all(|(i, d)| d.rotation == 0.0 && (d.pos[1] - (158 + 16 * i) as f32).abs() < 0.01 && (d.pos[0] - 328.0).abs() < 0.01));
        // In two parts of the view, or from the middle of the vine on: the same vine.
        assert_eq!(draw(&w, &env, &[5..14, 14..60]), all);
        let low = Area { x0: 5, x1: 70, y0: 14, y1: 60 };
        assert_eq!(join_specials(vec![draw_special_rows(&w, &env, low, 14..60)]), all);
        // In the wind the foot moves more than the root.
        let windy = DrawEnv { wind_for_visuals: 0.8, ..DrawEnv::default() };
        let out = draw(&w, &windy, &[5..60]);
        assert!(out[7].rotation.abs() > out[1].rotation.abs() && out[1].rotation != 0.0);
    }

    #[test]
    fn grass_gives_way_to_who_walks_by_and_comes_back() {
        let mut w = world();
        put(&mut w, 20, 20, 3, 0, 0);
        let mut env = DrawEnv::default();
        assert_eq!(draw(&w, &env, &[5..60])[0].rotation, 0.0);
        walk(&mut env, 20, 20, 5);
        assert!((draw(&w, &env, &[5..60])[0].rotation - 5.0 * 0.35 * 0.1).abs() < 1e-6);
        walk(&mut env, 20, 20, 25);
        assert_eq!(draw(&w, &env, &[5..60])[0].rotation, 0.0);
    }

    #[test]
    fn a_banner_hangs_from_its_nail() {
        let mut w = world();
        (0..3).for_each(|j| put(&mut w, 20, 20 + j, 91, 0, 18 * j));
        let mut env = DrawEnv::default();
        let still = draw(&w, &env, &[5..60]);
        assert_eq!(still.len(), 3);
        // Unturned, a tile lands two pixels above its place, as everything on this pass.
        for (j, d) in still.iter().enumerate() {
            assert_eq!([d.pos[0] - d.origin[0], d.pos[1] - d.origin[1]], [320.0, (320 + 16 * j) as f32 - 2.0 + tile_draw_data(&w, &env, 20, 20 + j as i32).top as f32]);
        }
        walk(&mut env, 20, 21, 5);
        let out = draw(&w, &env, &[5..60]);
        assert!(out[2].rotation.abs() > out[0].rotation.abs() && out[0].rotation != 0.0);
    }

    #[test]
    fn a_pylon_floats_with_its_halo() {
        let mut w = world();
        (0..3).for_each(|i| (0..4).for_each(|j| put(&mut w, 20 + i, 20 + j, 597, 54 + 18 * i, 18 * j)));
        let out = draw(&w, &DrawEnv::default(), &[5..60]);
        assert!((7..=8).contains(&out.len()));
        assert_eq!((out[0].tex, out[0].src[0], out[0].pos), (Tex::Image("Extra_181"), 120, [344.0, 344.0]));
    }
}
