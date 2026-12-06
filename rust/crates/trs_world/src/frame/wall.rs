//! `Terraria.Framing`: `SelfFrame8Way` (gemspark and other blocks that frame against all eight neighbours), `WallFrame`
//! and their lookup tables (`Framing.Initialize`).

use super::Framer;
use crate::tables::{main, tile_sets, VANILLA_WALL_COUNT};
use crate::Tile;

/// `BlockStyle`: which sides of a block are full, by `blockType()` (solid, half brick, the four slopes).
#[derive(Clone, Copy, Default)]
struct BlockStyle {
    top: bool,
    bottom: bool,
    left: bool,
    right: bool,
}

const BLOCK_STYLES: [BlockStyle; 6] = [
    BlockStyle { top: true, bottom: true, left: true, right: true },
    BlockStyle { top: false, bottom: true, left: true, right: true },
    BlockStyle { top: false, bottom: true, left: true, right: false },
    BlockStyle { top: false, bottom: true, left: false, right: true },
    BlockStyle { top: true, bottom: false, left: true, right: false },
    BlockStyle { top: true, bottom: false, left: false, right: true },
];

fn block_style(t: &Tile) -> BlockStyle {
    BLOCK_STYLES[t.block_type() as usize]
}

/// `selfFrame8WayLookup`: neighbour mask → three variants as (column, row) in 18 px cells. Masks vanilla never adds
/// are `None` (vanilla's lookup is null there and the frame write throws inside `TileFrame`'s catch, leaving the
/// frame as it was).
const SELF_FRAME_8WAY: &[(u8, [(i16, i16); 3])] = &[
    (0, [(9, 3), (10, 3), (11, 3)]),
    (1, [(6, 3), (7, 3), (8, 3)]),
    (2, [(12, 0), (12, 1), (12, 2)]),
    (3, [(15, 2), (15, 2), (15, 2)]),
    (4, [(9, 0), (9, 1), (9, 2)]),
    (5, [(13, 2), (13, 2), (13, 2)]),
    (6, [(6, 4), (7, 4), (8, 4)]),
    (7, [(14, 2), (14, 2), (14, 2)]),
    (8, [(6, 0), (7, 0), (8, 0)]),
    (9, [(5, 0), (5, 1), (5, 2)]),
    (10, [(15, 0), (15, 0), (15, 0)]),
    (11, [(15, 1), (15, 1), (15, 1)]),
    (12, [(13, 0), (13, 0), (13, 0)]),
    (13, [(13, 1), (13, 1), (13, 1)]),
    (14, [(14, 0), (14, 0), (14, 0)]),
    (15, [(14, 1), (14, 1), (14, 1)]),
    (19, [(1, 4), (3, 4), (5, 4)]),
    (23, [(16, 3), (16, 3), (16, 3)]),
    (27, [(17, 0), (17, 0), (17, 0)]),
    (31, [(13, 4), (13, 4), (13, 4)]),
    (37, [(0, 4), (2, 4), (4, 4)]),
    (39, [(17, 3), (17, 3), (17, 3)]),
    (45, [(16, 0), (16, 0), (16, 0)]),
    (47, [(12, 4), (12, 4), (12, 4)]),
    (55, [(1, 2), (2, 2), (3, 2)]),
    (63, [(6, 2), (7, 2), (8, 2)]),
    (74, [(1, 3), (3, 3), (5, 3)]),
    (75, [(17, 1), (17, 1), (17, 1)]),
    (78, [(16, 2), (16, 2), (16, 2)]),
    (79, [(13, 3), (13, 3), (13, 3)]),
    (91, [(4, 0), (4, 1), (4, 2)]),
    (95, [(11, 0), (11, 1), (11, 2)]),
    (111, [(17, 4), (17, 4), (17, 4)]),
    (127, [(14, 3), (14, 3), (14, 3)]),
    (140, [(0, 3), (2, 3), (4, 3)]),
    (141, [(16, 1), (16, 1), (16, 1)]),
    (142, [(17, 2), (17, 2), (17, 2)]),
    (143, [(12, 3), (12, 3), (12, 3)]),
    (159, [(16, 4), (16, 4), (16, 4)]),
    (173, [(0, 0), (0, 1), (0, 2)]),
    (175, [(10, 0), (10, 1), (10, 2)]),
    (191, [(15, 3), (15, 3), (15, 3)]),
    (206, [(1, 0), (2, 0), (3, 0)]),
    (207, [(6, 1), (7, 1), (8, 1)]),
    (223, [(14, 4), (14, 4), (14, 4)]),
    (239, [(15, 4), (15, 4), (15, 4)]),
    (255, [(1, 1), (2, 1), (3, 1)]),
];

/// `wallFrameLookup`: neighbour mask (plus the centre lookup for mask 15) → four variants as (column, row) in 36 px
/// cells.
const WALL_FRAMES: [[(i32, i32); 4]; 20] = [
    [(9, 3), (10, 3), (11, 3), (6, 6)],
    [(6, 3), (7, 3), (8, 3), (4, 6)],
    [(12, 0), (12, 1), (12, 2), (12, 5)],
    [(1, 4), (3, 4), (5, 4), (3, 6)],
    [(9, 0), (9, 1), (9, 2), (9, 5)],
    [(0, 4), (2, 4), (4, 4), (2, 6)],
    [(6, 4), (7, 4), (8, 4), (5, 6)],
    [(1, 2), (2, 2), (3, 2), (3, 5)],
    [(6, 0), (7, 0), (8, 0), (6, 5)],
    [(5, 0), (5, 1), (5, 2), (5, 5)],
    [(1, 3), (3, 3), (5, 3), (1, 6)],
    [(4, 0), (4, 1), (4, 2), (4, 5)],
    [(0, 3), (2, 3), (4, 3), (0, 6)],
    [(0, 0), (0, 1), (0, 2), (0, 5)],
    [(1, 0), (2, 0), (3, 0), (1, 5)],
    [(1, 1), (2, 1), (3, 1), (2, 5)],
    [(6, 1), (7, 1), (8, 1), (7, 5)],
    [(6, 2), (7, 2), (8, 2), (8, 5)],
    [(10, 0), (10, 1), (10, 2), (10, 5)],
    [(11, 0), (11, 1), (11, 2), (11, 5)],
];

const PHLEBAS_FRAME_NUMBERS: [[i32; 3]; 4] = [[2, 4, 2], [1, 3, 1], [2, 2, 4], [1, 1, 3]];
const LAZURE_FRAME_NUMBERS: [[i32; 2]; 2] = [[1, 3], [2, 4]];
const CENTER_WALL_FRAMES: [[usize; 3]; 3] = [[2, 0, 0], [0, 1, 4], [0, 3, 0]];

/// `Framing.WillItBlend`.
fn will_it_blend(my: u16, other: u16) -> bool {
    let (my, other) = (my as u32, other as u32);
    if tile_sets::FORCED_DIRT_MERGING.has(my) && other == 0 {
        return true;
    }
    if main::TILE_BRICK.has(my) && main::TILE_BRICK.has(other) {
        return true;
    }
    tile_sets::GEMSPARK_FRAMING_TYPES.get(other) == tile_sets::GEMSPARK_FRAMING_TYPES.get(my)
}

impl Framer<'_> {
    /// `Framing.GetTileSafely`: the tile, or an empty one outside the world.
    fn tile_safely(&self, i: i32, j: i32) -> Tile {
        if self.world.in_bounds(i, j) {
            self.t(i, j)
        } else {
            Tile::default()
        }
    }

    /// `Framing.SelfFrame8Way(i, j, Main.tile[i, j], resetFrame)`.
    pub fn self_frame_8way(&mut self, i: i32, j: i32, reset_frame: bool) {
        let center = self.t(i, j);
        if !center.active() {
            return;
        }
        let style = block_style(&center);
        let blend = |t: &Tile| t.active() && will_it_blend(center.tile_type, t.tile_type);
        let mut mask = 0u8;
        let side = |this: &Self, x: i32, y: i32, wanted: fn(&BlockStyle) -> bool, bit: u8, mask: &mut u8| -> BlockStyle {
            let t = this.tile_safely(x, y);
            if blend(&t) {
                let s = block_style(&t);
                if wanted(&s) {
                    *mask |= bit;
                    return s;
                }
            }
            BlockStyle::default()
        };
        let top = if style.top { side(self, i, j - 1, |s| s.bottom, 1, &mut mask) } else { BlockStyle::default() };
        let left = if style.left { side(self, i - 1, j, |s| s.right, 2, &mut mask) } else { BlockStyle::default() };
        let right = if style.right { side(self, i + 1, j, |s| s.left, 4, &mut mask) } else { BlockStyle::default() };
        let bottom = if style.bottom { side(self, i, j + 1, |s| s.top, 8, &mut mask) } else { BlockStyle::default() };
        let corner = |this: &Self, x: i32, y: i32, a: fn(&BlockStyle) -> bool, b: fn(&BlockStyle) -> bool| -> bool {
            let t = this.tile_safely(x, y);
            blend(&t) && {
                let s = block_style(&t);
                a(&s) && b(&s)
            }
        };
        if top.left && left.top && corner(self, i - 1, j - 1, |s| s.right, |s| s.bottom) {
            mask |= 0x10;
        }
        if top.right && right.top && corner(self, i + 1, j - 1, |s| s.left, |s| s.bottom) {
            mask |= 0x20;
        }
        if bottom.left && left.bottom && corner(self, i - 1, j + 1, |s| s.right, |s| s.top) {
            mask |= 0x40;
        }
        if bottom.right && right.bottom && corner(self, i + 1, j + 1, |s| s.left, |s| s.top) {
            mask |= 0x80;
        }
        if reset_frame {
            let n = self.rng.next_range(0, 3) as u8;
            self.t_mut(i, j).set_frame_number(n);
        }
        let Some(cells) = SELF_FRAME_8WAY.iter().find(|(m, _)| *m == mask).map(|(_, c)| c) else { return };
        let tile = self.t_mut(i, j);
        let (cx, cy) = cells[tile.frame_number() as usize];
        tile.frame_x = cx * 18;
        tile.frame_y = cy * 18;
    }

    /// `Framing.WallFrame(i, j, resetFrame)`.
    pub fn wall_frame(&mut self, i: i32, j: i32, reset_frame: bool) {
        if i <= 0 || j <= 0 || i >= self.max_x() - 1 || j >= self.max_y() - 1 {
            return;
        }
        if self.t(i, j).wall as u32 >= VANILLA_WALL_COUNT {
            self.t_mut(i, j).wall = 0;
        }
        let tile = self.t(i, j);
        if tile.wall == 0 {
            // wallColor(0) and ClearWallPaintAndCoating.
            let t = self.t_mut(i, j);
            t.set_wall_color(0);
            t.set_fullbright_wall(false);
            t.set_invisible_wall(false);
            return;
        }
        let show = self.show_invisible;
        let joins = |t: Tile| {
            (t.wall > 0 || (t.active() && tile_sets::TRUNCATES_WALLS.has(t.tile_type as u32))) && (show || !t.invisible_wall())
        };
        let mut mask = 0usize;
        if j - 1 >= 0 && joins(self.t(i, j - 1)) {
            mask = 1;
        }
        if i - 1 >= 0 && joins(self.t(i - 1, j)) {
            mask |= 2;
        }
        if i + 1 <= self.max_x() - 1 && joins(self.t(i + 1, j)) {
            mask |= 4;
        }
        if j + 1 <= self.max_y() - 1 && joins(self.t(i, j + 1)) {
            mask |= 8;
        }
        let large = main::WALL_LARGE_FRAMES.get(tile.wall as u32);
        let variant = if large == 1 {
            let v = PHLEBAS_FRAME_NUMBERS[(j % 4) as usize][(i % 3) as usize] - 1;
            self.t_mut(i, j).set_wall_frame_number(v as u8);
            v
        } else if large == 2 {
            let v = LAZURE_FRAME_NUMBERS[(i % 2) as usize][(j % 2) as usize] - 1;
            self.t_mut(i, j).set_wall_frame_number(v as u8);
            v
        } else if reset_frame {
            let mut v = self.rng.next_range(0, 3);
            if tile.wall == 21 && self.rng.next_max(2) == 0 {
                v = 2;
            }
            self.t_mut(i, j).set_wall_frame_number(v as u8);
            v
        } else {
            tile.wall_frame_number() as i32
        };
        if mask == 15 {
            mask += CENTER_WALL_FRAMES[(i % 3) as usize][(j % 3) as usize];
        }
        let (cx, cy) = WALL_FRAMES[mask][variant as usize];
        let t = self.t_mut(i, j);
        t.set_wall_frame_x(cx * 36);
        t.set_wall_frame_y(cy * 36);
    }
}

#[cfg(test)]
mod tests {
    use crate::frame::Framer;
    use crate::rng::UnifiedRandom;
    use crate::World;

    #[test]
    fn walls_frame_from_their_neighbours() {
        let mut w = World::new(16, 16);
        // A 3×3 block of wall 1 at (6..9, 6..9) and a lone wall at (12, 12).
        for x in 6..9 {
            for y in 6..9 {
                w.tile_mut(x, y).wall = 1;
            }
        }
        w.tile_mut(12, 12).wall = 1;
        let mut f = Framer::new(&mut w, UnifiedRandom::new(5));
        for x in 1..15 {
            for y in 1..15 {
                f.wall_frame(x, y, true);
            }
        }
        // Centre: all four neighbours (mask 15) plus CENTER_WALL_FRAMES[7 % 3][7 % 3] = [1][1] = 1 → entry 16,
        // (6..8, 1) or (7, 5).
        let c = f.t(7, 7);
        let v = c.wall_frame_number() as usize;
        assert!(v < 3, "random variants are 0..3");
        assert_eq!((c.wall_frame_x(), c.wall_frame_y()), ([6, 7, 8][v] * 36, 36));
        // Lone wall: mask 0 → (9..11, 3).
        let lone = f.t(12, 12);
        assert_eq!(lone.wall_frame_y(), 3 * 36);
        assert_eq!(lone.wall_frame_x(), [9, 10, 11, 6][lone.wall_frame_number() as usize] * 36);
        // No wall: paint cleared.
        f.t_mut(3, 3).set_wall_color(4);
        f.wall_frame(3, 3, true);
        assert_eq!(f.t(3, 3).wall_color(), 0);
    }
}
