//! The map texture (`Terraria.MapRenderer` 1-392, `Terraria.WorldSections.GetNextMapDraw` 218-356 and `ClearMapDraw`; plan 70
//! part 8f3a6). Turns the copy (`map_world.rs`) into one RGBA texture the already-built map draws take as `Tex`.
//!
//! Output: one world-sized texture, pixel `(x, y)` is tile `(x, y)` (`(y * width + x) * 4` bytes). The draws of 8f1d and 8f2e
//! (`minimap.rs`, `map_full.rs`) take a single texture of the world's size, so the texture is one buffer, not vanilla's
//! 2000 by 1800 pieces. The piece grid is kept only for the per-piece change queues and the merge limits, which follow
//! vanilla's piece edges so the update budget counts the same.
//!
//! Frame order (as `Main.cs` 63229-63265): [`crate::map_world::MapUpdateQueue::update`], then [`MapRenderer::fill_sections`]
//! inside the 5 ms budget (the caller's `budget`), then [`MapRenderer::draw_to_map`] for the lighting area or for the queued
//! changes. [`MapRenderer::queue_change`] is the `QueueChange` of the queue's changed tiles.
//!
//! Blending: vanilla draws with `SpriteBatch` and `BlendState.AlphaBlend` (premultiplied source). A colour with alpha 255
//! overwrites, a transparent colour (alpha 0, the copy's empty tile) keeps the texel under it. Partial alpha is not in the
//! tables; it is blended as `src + dst * (1 - a)`, the premultiplied rule.

use crate::map_colour::{get_map_tile_xna_color, MapRect, MapTables};
use crate::map_world::{clamp_to_world, rect_bottom, rect_intersect, rect_right, WorldMap};

/// `WorldSections` section size in tiles (`Netplay.GetSectionX` / `GetSectionY`: 200 by 150).
pub const SECTION_W: i32 = 200;
pub const SECTION_H: i32 = 150;
/// `MapRenderer.textureMaxWidth` and `textureMaxHeight` (MapRenderer.cs 62-63): the piece size of vanilla's targets.
pub const PIECE_W: i32 = 2000;
pub const PIECE_H: i32 = 1800;
/// `Main.maxMapUpdates` (Main.cs 864).
pub const MAX_MAP_UPDATES: usize = 250_000;
/// `MapRenderer.ChangeRefreshThreshold` (2048): a piece's queue of changes that is full asks for a refresh.
pub const CHANGE_REFRESH_THRESHOLD: usize = 2048;

/// The world-sized RGBA texture (`0 0 0 0` is `Color.Transparent`, the cleared state).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapTexture {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
    /// The piece grid (`PIECE_W` by `PIECE_H` texels, vanilla's `textureMaxWidth` and `textureMaxHeight`): the columns and rows.
    cols: usize,
    rows: usize,
    /// Per piece: the bounding box `[x0, y0, x1, y1]` (piece-local texels, `x1` and `y1` exclusive) of the texels written since its last
    /// `take_piece_dirty` or `take_piece_dirty_rect` (the client uploads that region), `None` when none was.
    dirty: Vec<Option<[usize; 4]>>,
}

impl MapTexture {
    /// A cleared texture. No piece is dirty (a new texture is uploaded when the client registers it, plan 72, 10a.9 item 1).
    pub fn new(width: usize, height: usize) -> Self {
        let cols = width.div_ceil(PIECE_W as usize).max(1);
        let rows = height.div_ceil(PIECE_H as usize).max(1);
        Self { width, height, pixels: vec![0; width * height * 4], cols, rows, dirty: vec![None; cols * rows] }
    }

    /// The piece grid: (columns, rows).
    pub fn piece_count(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }

    /// The texels of piece `(i, j)` as `[x, y, w, h]` in the world texture (the last column and row are cut to the edge).
    pub fn piece_rect(&self, i: usize, j: usize) -> [usize; 4] {
        let x = i * PIECE_W as usize;
        let y = j * PIECE_H as usize;
        [x, y, (self.width - x).min(PIECE_W as usize), (self.height - y).min(PIECE_H as usize)]
    }

    /// The RGBA bytes of piece `(i, j)`, row-major, `w` by `h` of its rectangle.
    pub fn copy_piece(&self, i: usize, j: usize) -> Vec<u8> {
        let [x, y, w, h] = self.piece_rect(i, j);
        let mut out = Vec::with_capacity(w * h * 4);
        for row in y..y + h {
            let start = (row * self.width + x) * 4;
            out.extend_from_slice(&self.pixels[start..start + w * 4]);
        }
        out
    }

    /// Whether piece `(i, j)` changed since its last `take_piece_dirty`.
    pub fn piece_dirty(&self, i: usize, j: usize) -> bool {
        self.dirty[j * self.cols + i].is_some()
    }

    /// Clears the piece's dirty state and returns whether it was set.
    pub fn take_piece_dirty(&mut self, i: usize, j: usize) -> bool {
        self.dirty[j * self.cols + i].take().is_some()
    }

    /// Clears the piece's dirty state and returns the changed region as `[x, y, w, h]` in piece-local texels (the bounding box of every
    /// texel written since the last take), `None` when nothing was written (plan 72, 10a.11 follow-up 7e: dirty-region uploads).
    pub fn take_piece_dirty_rect(&mut self, i: usize, j: usize) -> Option<[usize; 4]> {
        self.dirty[j * self.cols + i].take().map(|[x0, y0, x1, y1]| [x0, y0, x1 - x0, y1 - y0])
    }

    /// The RGBA bytes of a region of piece `(i, j)` (`[x, y, w, h]`, piece-local), row-major.
    pub fn copy_region(&self, i: usize, j: usize, region: [usize; 4]) -> Vec<u8> {
        let [px, py, _, _] = self.piece_rect(i, j);
        let [x, y, w, h] = region;
        let mut out = Vec::with_capacity(w * h * 4);
        for row in py + y..py + y + h {
            let start = (row * self.width + px + x) * 4;
            out.extend_from_slice(&self.pixels[start..start + w * 4]);
        }
        out
    }

    fn mark(&mut self, x: usize, y: usize) {
        let (i, j) = (x / PIECE_W as usize, y / PIECE_H as usize);
        let (lx, ly) = (x - i * PIECE_W as usize, y - j * PIECE_H as usize);
        let d = &mut self.dirty[j * self.cols + i];
        *d = Some(match *d {
            None => [lx, ly, lx + 1, ly + 1],
            Some([x0, y0, x1, y1]) => [x0.min(lx), y0.min(ly), x1.max(lx + 1), y1.max(ly + 1)],
        });
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// The RGBA bytes, row-major.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]]
    }

    /// `GraphicsDevice.Clear(Color.Transparent)`.
    pub fn clear(&mut self) {
        self.pixels.iter_mut().for_each(|b| *b = 0);
        for j in 0..self.rows {
            for i in 0..self.cols {
                let [_, _, w, h] = self.piece_rect(i, j);
                self.dirty[j * self.cols + i] = Some([0, 0, w, h]);
            }
        }
    }

    /// One texel with `AlphaBlend` (see the module note).
    pub fn blend(&mut self, x: usize, y: usize, src: [u8; 4]) {
        self.mark(x, y);
        let i = (y * self.width + x) * 4;
        let a = src[3] as f32 / 255.0;
        for c in 0..4 {
            let dst = self.pixels[i + c] as f32;
            let out = src[c] as f32 + dst * (1.0 - a);
            self.pixels[i + c] = out.round().clamp(0.0, 255.0) as u8;
        }
    }

    /// A filled rectangle of `colour` (the `MagicPixel` draw of a merged change), blended per texel.
    pub fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, colour: [u8; 4]) {
        for j in y..y + h {
            for i in x..x + w {
                self.blend(i as usize, j as usize, colour);
            }
        }
    }
}

/// The section walk of `WorldSections` (`IterationState` `prevMap`, the drawn bit `data[..][2]`, `mapSectionsLeft`).
#[derive(Clone, Debug)]
pub struct SectionWalk {
    width: i32,
    height: i32,
    drawn: Vec<bool>,
    left: usize,
    prev: IterState,
}

#[derive(Clone, Copy, Debug)]
struct IterState {
    center: (f32, f32),
    x: i32,
    y: i32,
    leg: i32,
    x_dir: i32,
    y_dir: i32,
}

impl IterState {
    /// `IterationState.Reset()`: the centre at `(-3200, -2400)` tiles.
    fn reset() -> Self {
        Self { center: (-3200.0, -2400.0), x: 0, y: 0, leg: 0, x_dir: 0, y_dir: 0 }
    }
}

impl SectionWalk {
    /// `new WorldSections(maxTilesX / 200, maxTilesY / 150)`: the section grid of the world. `mapSectionsLeft` starts at the
    /// number of sections.
    pub fn new(sections_x: usize, sections_y: usize) -> Self {
        Self {
            width: sections_x as i32,
            height: sections_y as i32,
            drawn: vec![false; sections_x * sections_y],
            left: sections_x * sections_y,
            prev: IterState::reset(),
        }
    }

    /// `WorldSections.ClearMapDraw`: every section is due again, and the walk restarts.
    pub fn clear_map_draw(&mut self) {
        self.drawn.iter_mut().for_each(|d| *d = false);
        self.prev = IterState::reset();
        self.left = self.drawn.len();
    }

    /// Sections still to draw in this walk.
    pub fn left(&self) -> usize {
        self.left
    }

    /// `WorldSections.GetNextMapDraw(playerPos, out x, out y)`: the next undrawn section, spiralling out from the section of
    /// the player (`player` in pixels, scaled by 1/16 to tiles as in vanilla). `None` when every section is drawn.
    pub fn next(&mut self, player: (f32, f32)) -> Option<(i32, i32)> {
        if self.left == 0 {
            return None;
        }
        let mut num: i32 = 0;
        let mut num2: i32 = 0;
        let mut vector = self.prev.center;
        let p = (player.0 * 0.0625f32, player.1 * 0.0625f32);
        let section_x = (p.0 as i32) / SECTION_W;
        let section_y = (p.1 as i32) / SECTION_H;
        let mut num3 = (vector.0 as i32) / SECTION_W;
        let mut num4 = (vector.1 as i32) / SECTION_H;
        let mut num5: i32;
        let mut x: i32;
        let mut y: i32;
        if num3 != section_x || num4 != section_y {
            vector = p;
            num3 = section_x;
            num4 = section_y;
            num5 = 4;
            x = section_x;
            y = section_y;
        } else {
            num5 = self.prev.leg;
            x = self.prev.x;
            y = self.prev.y;
            num = self.prev.x_dir;
            num2 = self.prev.y_dir;
        }
        let mut num6 = (p.0 - (num3 as f32 + 0.5f32) * 200f32) as i32;
        let mut num7 = (p.1 - (num4 as f32 + 0.5f32) * 150f32) as i32;
        if num == 0 {
            num = if num6 <= 0 { 1 } else { -1 };
            num2 = if num7 <= 0 { 1 } else { -1 };
        }
        let mut num8: i32 = 0;
        let mut flag = false;
        let mut flag2 = false;
        loop {
            if num8 == 4 {
                if flag2 {
                    panic!("Infinite loop in WorldSections.GetNextMapDraw");
                }
                flag2 = true;
                x = num3;
                y = num4;
                num6 = (vector.0 - (num3 as f32 + 0.5f32) * 200f32) as i32;
                num7 = (vector.1 - (num4 as f32 + 0.5f32) * 150f32) as i32;
                num = if num6 <= 0 { 1 } else { -1 };
                num2 = if num7 <= 0 { 1 } else { -1 };
                num5 = 4;
                num8 = 0;
            }
            if y >= 0 && y < self.height && x >= 0 && x < self.width {
                flag = false;
                if !self.drawn[(y * self.width + x) as usize] {
                    break;
                }
            }
            let num9 = x - num3;
            let num10 = y - num4;
            if num9 == 0 || num10 == 0 {
                if num5 == 4 {
                    if num9 == 0 && num10 == 0 {
                        if num6.abs() > num7.abs() {
                            y -= num2;
                        } else {
                            x -= num;
                        }
                    } else {
                        if num9 != 0 {
                            x += num9 / num9.abs();
                        }
                        if num10 != 0 {
                            y += num10 / num10.abs();
                        }
                    }
                    num5 = 0;
                    num8 = -2;
                    flag = true;
                } else {
                    if num9 != 0 {
                        num = if num9 <= 0 { 1 } else { -1 };
                    } else {
                        num2 = if num10 <= 0 { 1 } else { -1 };
                    }
                    x += num;
                    y += num2;
                    num5 += 1;
                }
                if flag {
                    num8 += 1;
                } else {
                    flag = true;
                }
            } else {
                x += num;
                y += num2;
            }
        }
        self.drawn[(y * self.width + x) as usize] = true;
        self.left -= 1;
        self.prev = IterState { center: p, x, y, leg: num5, x_dir: num, y_dir: num2 };
        Some((x, y))
    }
}

/// The renderer's state (`MapRenderer` statics): the texture, the per-piece change queues and the two flags.
#[derive(Clone, Debug)]
pub struct MapRenderer {
    pub texture: MapTexture,
    pieces_x: i32,
    pieces_y: i32,
    change_queues: Vec<Vec<(i32, i32)>>,
    /// `Main.refreshMap`: a piece's queue overflowed (or the caller asked for a refresh).
    pub refresh_map: bool,
    /// `Main.clearMap`: the next draw clears the texture.
    pub clear_map: bool,
}

/// `++x >= max` of vanilla's `updateCount++ >= Main.maxMapUpdates`: the count goes up, and the test is on the old value.
fn bump_and_test(count: &mut usize, max: usize) -> bool {
    let old = *count;
    *count += 1;
    old >= max
}

impl MapRenderer {
    /// A renderer for a world of `max_tiles_x` by `max_tiles_y` tiles. The texture is cleared.
    pub fn new(max_tiles_x: usize, max_tiles_y: usize) -> Self {
        let pieces_x = max_tiles_x as i32 / PIECE_W + 1;
        let pieces_y = max_tiles_y as i32 / PIECE_H + 1;
        Self {
            texture: MapTexture::new(max_tiles_x, max_tiles_y),
            pieces_x,
            pieces_y,
            change_queues: vec![Vec::new(); (pieces_x * pieces_y) as usize],
            refresh_map: false,
            clear_map: false,
        }
    }

    fn piece_index(&self, rx: i32, ry: i32) -> usize {
        (rx * self.pieces_y + ry) as usize
    }

    /// `MapRenderer.ChangesQueued`: any piece has a change waiting.
    pub fn changes_queued(&self) -> bool {
        self.change_queues.iter().any(|q| !q.is_empty())
    }

    /// `MapRenderer.QueueChange(x, y)`: the tile's change waits in its piece's queue. A full queue asks for a refresh.
    pub fn queue_change(&mut self, x: i32, y: i32) {
        if self.refresh_map {
            return;
        }
        let i = self.piece_index(x / PIECE_W, y / PIECE_H);
        let list = &mut self.change_queues[i];
        if list.len() >= CHANGE_REFRESH_THRESHOLD {
            self.refresh_map = true;
        } else {
            list.push((x, y));
        }
    }

    /// `MapRenderer.DrawToMap_Section(secX, secY)`: the section's 200 by 150 colours, blended into the texture. Does not
    /// consume the copy's changed flags (vanilla does not either).
    pub fn fill_section(&mut self, map: &WorldMap, tables: &MapTables, sec_x: i32, sec_y: i32) {
        let x0 = sec_x * SECTION_W;
        let y0 = sec_y * SECTION_H;
        for i in y0..y0 + SECTION_H {
            for j in x0..x0 + SECTION_W {
                let colour = get_map_tile_xna_color(tables, map.tile(j, i));
                self.texture.blend(j as usize, i as usize, colour);
            }
        }
    }

    /// The section pump of `Main.cs` 63236-63249: while `budget()` is true and a section is due, `before_section` runs (the
    /// caller's debug unlock, `Map.UnlockMapSection`), then the section is filled. Returns the sections filled.
    pub fn fill_sections(
        &mut self,
        walk: &mut SectionWalk,
        map: &mut WorldMap,
        tables: &MapTables,
        player: (f32, f32),
        budget: &mut dyn FnMut() -> bool,
        before_section: &mut dyn FnMut(&mut WorldMap, i32, i32),
    ) -> usize {
        let mut n = 0;
        loop {
            if !budget() {
                break;
            }
            let Some((x, y)) = walk.next(player) else {
                break;
            };
            before_section(map, x, y);
            self.fill_section(map, tables, x, y);
            n += 1;
        }
        n
    }

    /// `MapRenderer.DrawToMap(area)`: the changed tiles of `area` (the copy's `IsChanged`) and the queued changes of every
    /// piece are drawn into the texture, up to `max_updates`. `enabled` is `Main.mapEnabled`. An empty `area` draws only the
    /// queues. Returns the updates counted.
    pub fn draw_to_map(&mut self, map: &mut WorldMap, tables: &MapTables, area: MapRect, enabled: bool, max_updates: usize) -> usize {
        if !enabled {
            return 0;
        }
        let area = clamp_to_world(area, map.width() as i32, map.height() as i32);
        if self.clear_map || self.refresh_map {
            for q in &mut self.change_queues {
                q.clear();
            }
        }
        if self.clear_map {
            self.texture.clear();
            self.clear_map = false;
        }
        let mut updates = 0usize;
        'pieces: for px in 0..self.pieces_x {
            if updates >= max_updates {
                break;
            }
            for py in 0..self.pieces_y {
                if updates >= max_updates {
                    break 'pieces;
                }
                let piece = MapRect { x: px * PIECE_W, y: py * PIECE_H, w: PIECE_W, h: PIECE_H };
                self.draw_area(map, tables, rect_intersect(area, piece), px, py, &mut updates, max_updates);
            }
        }
        updates
    }

    /// `MapRenderer.DrawAreaToMap`: the changed tiles of the area, then the piece's queue. Both stop at the budget.
    #[allow(clippy::too_many_arguments)]
    fn draw_area(
        &mut self,
        map: &mut WorldMap,
        tables: &MapTables,
        area: MapRect,
        rx: i32,
        ry: i32,
        updates: &mut usize,
        max_updates: usize,
    ) {
        for i in area.x..rect_right(area) {
            let mut j = area.y;
            while j < rect_bottom(area) {
                let mt = *map.tile(i, j);
                if mt.is_changed() {
                    if bump_and_test(updates, max_updates) {
                        return;
                    }
                    self.draw_changes(map, tables, rx, ry, i, &mut j, mt);
                }
                j += 1;
            }
        }
        let idx = self.piece_index(rx, ry);
        let list = std::mem::take(&mut self.change_queues[idx]);
        for k in 0..list.len() {
            let (x, y) = list[k];
            let mt2 = *map.tile(x, y);
            if mt2.is_changed() {
                if bump_and_test(updates, max_updates) {
                    self.change_queues[idx] = list[k..].to_vec();
                    return;
                }
                let mut j2 = y;
                self.draw_changes(map, tables, rx, ry, x, &mut j2, mt2);
            }
        }
    }

    /// `MapRenderer.DrawChangesToMap` reads `Main.Map[i, j + 1]` and `Main.Map[i + 1, j]` before it checks the piece edge,
    /// so a changed tile on the last row or column reads one tile past the copy. Vanilla throws there
    /// (IndexOutOfRangeException). DECIDED DIFFERENCE (plan 70 decision 124): such a read is the empty record, which is
    /// not changed, so the run stops at the edge and the tile is drawn alone.
    /// `MapRenderer.DrawChangesToMap`: one changed tile and the run of equal changed tiles after it (down, then right when
    /// the run is one tile high). The run is one rectangle. `j` is advanced past the downward run, as the C# `ref j`.
    #[allow(clippy::too_many_arguments)]
    fn draw_changes(&mut self, map: &mut WorldMap, tables: &MapTables, rx: i32, ry: i32, i: i32, j: &mut i32, mt: crate::map_colour::MapTile) {
        map.consume_update(i, *j);
        let j0 = *j;
        let colour = get_map_tile_xna_color(tables, &mt);
        let mut num3: i32 = 1;
        let mut num4: i32 = 1;
        let mut num5 = *j + 1;
        loop {
            let other = copy_or_empty(map, i, num5);
            if !other.is_changed() || !mt.equals(&other) || num5 / PIECE_H != ry {
                break;
            }
            map.consume_update(i, num5);
            num3 += 1;
            num5 += 1;
            *j += 1;
        }
        if num3 == 1 {
            let mut num5 = i + 1;
            loop {
                let other = copy_or_empty(map, num5, *j);
                if !other.is_changed() || !mt.equals(&other) || num5 / PIECE_W != rx {
                    break;
                }
                map.consume_update(num5, *j);
                num4 += 1;
                num5 += 1;
            }
        }
        self.texture.draw_rect(i, j0, num4, num3, colour);
    }
}

/// The copy's tile at `(x, y)`, or the empty record outside the copy (decision 124; see `draw_changes`).
fn copy_or_empty(map: &WorldMap, x: i32, y: i32) -> crate::map_colour::MapTile {
    if map.in_bounds(x, y) {
        *map.tile(x, y)
    } else {
        crate::map_colour::MapTile::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_colour::MapTile;

    fn tables() -> MapTables {
        MapTables::vanilla()
    }

    #[test]
    fn an_opaque_colour_overwrites_and_a_transparent_one_keeps_the_texel() {
        let mut t = MapTexture::new(4, 4);
        t.blend(1, 1, [10, 20, 30, 255]);
        assert_eq!(t.pixel(1, 1), [10, 20, 30, 255]);
        t.blend(1, 1, [0, 0, 0, 0]);
        assert_eq!(t.pixel(1, 1), [10, 20, 30, 255], "a transparent colour does not erase the texel");
        t.clear();
        assert_eq!(t.pixel(1, 1), [0, 0, 0, 0]);
    }

    #[test]
    fn the_walk_starts_at_the_player_section_and_visits_each_once() {
        let mut w = SectionWalk::new(3, 3);
        // The player at section (1, 1): pixels (1 * 200 + 50, 1 * 150 + 50) * 16 (the walk scales by 1/16).
        let player = ((250.0 * 16.0) as f32, (200.0 * 16.0) as f32);
        let first = w.next(player).unwrap();
        assert_eq!(first, (1, 1));
        let mut seen = vec![first];
        while let Some(s) = w.next(player) {
            seen.push(s);
        }
        assert_eq!(seen.len(), 9, "all nine sections");
        let mut sorted = seen.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 9, "no section twice");
        assert_eq!(w.left(), 0);
        assert_eq!(w.next(player), None, "nothing is left");
    }

    #[test]
    fn clearing_the_walk_makes_every_section_due_again() {
        let mut w = SectionWalk::new(2, 2);
        for _ in 0..4 {
            w.next((0.0, 0.0)).unwrap();
        }
        assert_eq!(w.left(), 0);
        w.clear_map_draw();
        assert_eq!(w.left(), 4);
        assert!(w.next((0.0, 0.0)).is_some());
    }

    #[test]
    fn the_section_pump_stops_at_the_budget() {
        let tb = tables();
        let mut map = WorldMap::new(400, 300);
        let mut r = MapRenderer::new(400, 300);
        let mut w = SectionWalk::new(2, 2);
        let mut ticks = 0;
        let mut budget = || {
            ticks += 1;
            ticks <= 2
        };
        let mut unlock = |_m: &mut WorldMap, _x: i32, _y: i32| {};
        let n = r.fill_sections(&mut w, &mut map, &tb, (0.0, 0.0), &mut budget, &mut unlock);
        assert_eq!(n, 2, "two sections while the budget holds");
        assert_eq!(w.left(), 2);
    }

    #[test]
    fn the_filled_texture_equals_the_colour_rule_for_every_tile() {
        let tb = tables();
        let mut map = WorldMap::new(400, 300);
        // A varied fixture: tile types and light in every section.
        for x in 0..400 {
            for y in 0..300 {
                let ty = ((x * 7 + y * 3) % 40) as u16;
                map.set_tile(x, y, MapTile::create(ty, ((x + y) % 256) as u8, 0));
            }
        }
        let mut r = MapRenderer::new(400, 300);
        let mut w = SectionWalk::new(2, 2);
        let mut none = |_m: &mut WorldMap, _x: i32, _y: i32| {};
        let mut all = || true;
        r.fill_sections(&mut w, &mut map, &tb, (0.0, 0.0), &mut all, &mut none);
        assert_eq!(w.left(), 0, "all four sections were filled");
        for x in 0..400 {
            for y in 0..300 {
                let want = get_map_tile_xna_color(&tb, map.tile(x, y));
                assert_eq!(r.texture.pixel(x as usize, y as usize), want, "tile ({x}, {y})");
            }
        }
    }

    #[test]
    fn a_changed_tile_is_drawn_once_and_its_flag_is_consumed() {
        let tb = tables();
        let mut map = WorldMap::new(100, 100);
        map.set_tile(10, 10, MapTile::create(1, 255, 0));
        let mut r = MapRenderer::new(100, 100);
        let n = r.draw_to_map(&mut map, &tb, MapRect { x: 0, y: 0, w: 100, h: 100 }, true, MAX_MAP_UPDATES);
        assert_eq!(n, 1);
        assert!(!map.tile(10, 10).is_changed());
        assert_eq!(r.texture.pixel(10, 10), get_map_tile_xna_color(&tb, map.tile(10, 10)));
        assert_eq!(r.texture.pixel(11, 10), [0, 0, 0, 0], "the neighbour is untouched");
    }

    #[test]
    fn a_run_of_equal_changed_tiles_is_one_update() {
        let tb = tables();
        let mut map = WorldMap::new(100, 100);
        for y in 20..23 {
            map.set_tile(30, y, MapTile::create(1, 255, 0));
        }
        let mut r = MapRenderer::new(100, 100);
        let n = r.draw_to_map(&mut map, &tb, MapRect { x: 0, y: 0, w: 100, h: 100 }, true, MAX_MAP_UPDATES);
        assert_eq!(n, 1, "three equal tiles down one column are one rectangle");
        for y in 20..23 {
            assert!(!map.tile(30, y).is_changed());
            assert_eq!(r.texture.pixel(30, y as usize), get_map_tile_xna_color(&tb, map.tile(30, y)));
        }
    }

    #[test]
    fn the_budget_limits_the_updates_and_leaves_the_rest_changed() {
        let tb = tables();
        let mut map = WorldMap::new(100, 100);
        for x in 0..5 {
            map.set_tile(x * 2, 50, MapTile::create(x as u16 + 1, 255, 0));
        }
        let mut r = MapRenderer::new(100, 100);
        let n = r.draw_to_map(&mut map, &tb, MapRect { x: 0, y: 0, w: 100, h: 100 }, true, 2);
        assert_eq!(n, 3, "the counter goes past the budget by one, as vanilla's post-increment does");
        let left: Vec<bool> = (0..5).map(|x| map.tile(x * 2, 50).is_changed()).collect();
        assert_eq!(left, vec![false, false, true, true, true], "the first two were drawn; the other three wait");
        assert_eq!(left.iter().filter(|c| **c).count(), 3, "three changed tiles remain for the next frame");
    }

    #[test]
    fn a_full_queue_asks_for_a_refresh() {
        let mut r = MapRenderer::new(100, 100);
        for i in 0..CHANGE_REFRESH_THRESHOLD {
            r.queue_change(i as i32 % 100, 0);
        }
        assert!(!r.refresh_map);
        r.queue_change(1, 0);
        assert!(r.refresh_map, "the queue held 2048 and the next change asks for a refresh");
        assert!(r.changes_queued());
    }

    #[test]
    fn the_queued_changes_are_drawn_in_order_on_a_frame_with_no_area() {
        let tb = tables();
        let mut map = WorldMap::new(100, 100);
        map.set_tile(5, 5, MapTile::create(2, 255, 0));
        let mut r = MapRenderer::new(100, 100);
        r.queue_change(5, 5);
        let n = r.draw_to_map(&mut map, &tb, MapRect::default(), true, MAX_MAP_UPDATES);
        assert_eq!(n, 1, "the queue is drained with an empty area");
        assert!(!r.changes_queued());
        assert_eq!(r.texture.pixel(5, 5), get_map_tile_xna_color(&tb, map.tile(5, 5)));
    }

    #[test]
    fn a_disabled_map_draws_nothing() {
        let tb = tables();
        let mut map = WorldMap::new(100, 100);
        map.set_tile(5, 5, MapTile::create(2, 255, 0));
        let mut r = MapRenderer::new(100, 100);
        assert_eq!(r.draw_to_map(&mut map, &tb, MapRect { x: 0, y: 0, w: 100, h: 100 }, false, MAX_MAP_UPDATES), 0);
        assert!(map.tile(5, 5).is_changed(), "the flag stays for a later frame");
    }

    #[test]
    fn a_changed_tile_on_the_last_row_or_column_draws_alone_past_the_edge() {
        // Decision 124: the merge's read one tile past the copy is empty, so no run is taken beyond the edge.
        let tb = tables();
        let mut map = WorldMap::new(100, 100);
        map.set_tile(99, 99, MapTile::create(2, 255, 0));
        map.set_tile(98, 99, MapTile::create(2, 255, 0));
        map.set_tile(99, 98, MapTile::create(3, 255, 0));
        let mut r = MapRenderer::new(100, 100);
        let n = r.draw_to_map(&mut map, &tb, MapRect { x: 0, y: 0, w: 100, h: 100 }, true, MAX_MAP_UPDATES);
        // (98, 99) takes (99, 99) with it as a run to the right; (99, 98) is then alone at the edge: two updates.
        assert_eq!(n, 2, "the run to the right stops at the copy's edge, and the last tile is its own update");
        for (x, y) in [(99, 99), (98, 99), (99, 98)] {
            assert!(!map.tile(x, y).is_changed(), "({x}, {y}) is consumed");
            assert_eq!(r.texture.pixel(x as usize, y as usize), get_map_tile_xna_color(&tb, map.tile(x, y)));
        }
    }

    #[test]
    fn copy_reads_outside_the_copy_are_empty() {
        let mut map = WorldMap::new(10, 10);
        map.set_tile(9, 9, MapTile::create(2, 255, 0));
        assert!(!copy_or_empty(&map, 10, 9).is_changed());
        assert_eq!(copy_or_empty(&map, 10, 9), MapTile::default());
        assert_eq!(copy_or_empty(&map, 9, 10), MapTile::default());
        assert_eq!(copy_or_empty(&map, 9, 9).tile_type, 2);
    }
}
