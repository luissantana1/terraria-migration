//! `WorldGen.TileFrameCosmetic` and its helpers: the `TileMergeAttempt*` overloads, `CactusFrame` and `IsRope`
//! (plans/67-world-layers.md, 5c). A line-for-line port: same branches, same order of recursive framing and RNG draws.
//!
//! Vanilla holds `Tile` references to the centre and its eight neighbours and sees writes that recursive framing makes
//! through them; the port re-reads a tile (`self.t`) at every use instead, which reads the same values.

use super::{Framer, MergeCull};
use crate::idset::IdSet;
use crate::tables::{main, tile_merge, tile_sets, VANILLA_TILE_COUNT};
use crate::Tile;

/// Vanilla's `Main.tile` array is allocated once at `Main.maxTilesX` × `Main.maxTilesY` of the largest world
/// (`rightWorld / 16 + 1`, `bottomWorld / 16 + 1`); outside the loaded world its entries are null.
const TILE_ARRAY_W: i32 = 8401;
const TILE_ARRAY_H: i32 = 2401;

/// The merge values of the eight neighbours (vanilla's `up`, `down`, ... locals): a tile type, -1 for none, or a
/// marker (-2) that the framing tables read as "blends into the merge type".
#[derive(Clone, Copy, Debug)]
struct Nb {
    up: i32,
    down: i32,
    left: i32,
    right: i32,
    up_left: i32,
    up_right: i32,
    down_left: i32,
    down_right: i32,
}

/// `TileMergeCullCache.Cull`.
fn cull(c: &MergeCull, n: &mut Nb) {
    c.cull(
        &mut n.up,
        &mut n.down,
        &mut n.left,
        &mut n.right,
        &mut n.up_left,
        &mut n.up_right,
        &mut n.down_left,
        &mut n.down_right,
    );
}

/// `TileMergeAttempt(int myType, int lookfor, ref up, ref down, ref left, ref right)`.
fn merge4(n: &mut Nb, my_type: i32, lookfor: i32) {
    if lookfor == n.up {
        n.up = my_type;
    }
    if lookfor == n.down {
        n.down = my_type;
    }
    if lookfor == n.left {
        n.left = my_type;
    }
    if lookfor == n.right {
        n.right = my_type;
    }
}

/// `TileMergeAttempt(int myType, bool[] lookfor, ref up, ref down, ref left, ref right)`.
fn merge_set4(n: &mut Nb, my_type: i32, lookfor: &IdSet) {
    let l = |t: i32| t > -1 && lookfor.has(t as u32);
    if l(n.up) {
        n.up = my_type;
    }
    if l(n.down) {
        n.down = my_type;
    }
    if l(n.left) {
        n.left = my_type;
    }
    if l(n.right) {
        n.right = my_type;
    }
}

/// `TileMergeAttempt(int myType, int lookfor, ref up, ... ref downRight)`.
fn merge8(n: &mut Nb, my_type: i32, lookfor: i32) {
    merge4(n, my_type, lookfor);
    if lookfor == n.up_left {
        n.up_left = my_type;
    }
    if lookfor == n.up_right {
        n.up_right = my_type;
    }
    if lookfor == n.down_left {
        n.down_left = my_type;
    }
    if lookfor == n.down_right {
        n.down_right = my_type;
    }
}

/// `TileMergeAttempt(int myType, bool[] lookfor, ref up, ... ref downRight)` with `lookfor[t]` given as a predicate
/// (it is only asked for t > -1).
fn merge_pred8(n: &mut Nb, my_type: i32, lookfor: impl Fn(i32) -> bool) {
    for v in [
        &mut n.up,
        &mut n.down,
        &mut n.left,
        &mut n.right,
        &mut n.up_left,
        &mut n.up_right,
        &mut n.down_left,
        &mut n.down_right,
    ] {
        if *v > -1 && lookfor(*v) {
            *v = my_type;
        }
    }
}

/// `TileMergeAttempt(int myType, bool[] lookfor, ref up, ... ref downRight)`.
fn merge_set8(n: &mut Nb, my_type: i32, lookfor: &IdSet) {
    merge_pred8(n, my_type, |t| lookfor.has(t as u32));
}

/// `TileMergeAttempt(int myType, bool[] lookfor, int exclude, ref up, ... ref downRight)`.
fn merge_set_exclude(n: &mut Nb, my_type: i32, lookfor: &IdSet, exclude: i32) {
    merge_pred8(n, my_type, |t| t != exclude && lookfor.has(t as u32));
}

/// `TileMergeAttempt(int myType, bool[] lookfor, bool[] exclude, ref up, ... ref downRight)`.
fn merge_set_exclude_set(n: &mut Nb, my_type: i32, lookfor: &IdSet, exclude: &IdSet) {
    merge_pred8(n, my_type, |t| !exclude.has(t as u32) && lookfor.has(t as u32));
}

/// `TileMergeAttemptWeird(int myType, int changeTo, bool[] exclude, ref up, ... ref downRight)`.
fn merge_weird(n: &mut Nb, my_type: i32, change_to: i32, exclude: &IdSet) {
    merge_pred8(n, change_to, |t| !exclude.has(t as u32) && t != my_type);
}

impl Framer<'_> {
    /// `Main.rockLayer`, the world header's rock layer depth.
    fn rock_layer(&self) -> f64 {
        self.world.rock_layer
    }

    /// `TileMergeAttemptFrametest(i, j, myType, int lookfor, ref up, ... ref downRight)`: a side neighbour of the
    /// looked-for type is framed first, and merges only if its own framing merged towards this tile.
    fn merge_frametest(&mut self, i: i32, j: i32, my_type: i32, lookfor: i32, n: &mut Nb) {
        self.merge_frametest_pred(i, j, my_type, &|t| t == lookfor, n);
    }

    /// `TileMergeAttemptFrametest(i, j, myType, bool[] lookfor, ref up, ... ref downRight)`.
    fn merge_frametest_set(&mut self, i: i32, j: i32, my_type: i32, lookfor: &IdSet, n: &mut Nb) {
        self.merge_frametest_pred(i, j, my_type, &|t| t > -1 && lookfor.has(t as u32), n);
    }

    fn merge_frametest_pred(&mut self, i: i32, j: i32, my_type: i32, l: &dyn Fn(i32) -> bool, n: &mut Nb) {
        if l(n.up) {
            self.tile_frame(i, j - 1, false, false);
            if self.merge_down {
                n.up = my_type;
            }
        }
        if l(n.down) {
            self.tile_frame(i, j + 1, false, false);
            if self.merge_up {
                n.down = my_type;
            }
        }
        if l(n.left) {
            self.tile_frame(i - 1, j, false, false);
            if self.merge_right {
                n.left = my_type;
            }
        }
        if l(n.right) {
            self.tile_frame(i + 1, j, false, false);
            if self.merge_left {
                n.right = my_type;
            }
        }
        if l(n.up_left) {
            n.up_left = my_type;
        }
        if l(n.up_right) {
            n.up_right = my_type;
        }
        if l(n.down_left) {
            n.down_left = my_type;
        }
        if l(n.down_right) {
            n.down_right = my_type;
        }
    }

    /// `WorldGen.TileFrameCosmetic(i, j, Main.tile[i, j], resetFrame)`.
    pub fn tile_frame_cosmetic(&mut self, i: i32, j: i32, reset_frame: bool) {
        if !self.world.in_bounds(i, j) {
            return;
        }
        let tile_cache = self.t(i, j);
        if !tile_cache.active() || i <= 0 || j <= 0 || i >= self.max_x() - 1 || j >= self.max_y() - 1 {
            return;
        }
        let num = tile_cache.tile_type as i32;
        if main::TILE_FRAME_IMPORTANT.has(num as u32) {
            return;
        }
        match num {
            80 => self.cactus_frame(i, j),
            385 | 446 | 447 | 448 | 255..=268 => self.self_frame_8way(i, j, reset_frame),
            _ => self.frame_block(i, j, reset_frame, num),
        }
    }

    /// The `default` branch of `TileFrameCosmetic`: a block framed from its neighbours' merge values.
    #[allow(unused_assignments, clippy::if_same_then_else, clippy::ifs_same_cond)]
    fn frame_block(&mut self, i: i32, j: i32, reset_frame: bool, mut num: i32) {
        if main::TILE_STONE.has(num as u32) {
            num = 1;
        }
        let frame_x = self.t(i, j).frame_x as i32;
        let frame_y = self.t(i, j).frame_y as i32;
        let mut rx: i32 = -1;
        let mut ry: i32 = -1;
        let culling = self.merge_culling(i, j);
        let mut n =
            Nb { up: -1, down: -1, left: -1, right: -1, up_left: -1, up_right: -1, down_left: -1, down_right: -1 };
        let merge_type = |t: Tile| if main::TILE_STONE.has(t.tile_type as u32) { 1 } else { t.tile_type as i32 };
        let tile3 = self.t(i - 1, j);
        if tile3.active() {
            n.left = merge_type(tile3);
            if tile3.slope() == 1 || tile3.slope() == 3 {
                n.left = -1;
            }
        }
        let tile4 = self.t(i + 1, j);
        if tile4.active() {
            n.right = merge_type(tile4);
            if tile4.slope() == 2 || tile4.slope() == 4 {
                n.right = -1;
            }
        }
        let tile = self.t(i, j - 1);
        if tile.active() {
            n.up = merge_type(tile);
            if tile.slope() == 3 || tile.slope() == 4 {
                n.up = -1;
            }
        }
        let tile2 = self.t(i, j + 1);
        if tile2.active() {
            n.down = merge_type(tile2);
            if tile2.slope() == 1 || tile2.slope() == 2 {
                n.down = -1;
            }
        }
        let tile7 = self.t(i - 1, j - 1);
        if tile7.active() {
            n.up_left = merge_type(tile7);
        }
        let tile8 = self.t(i + 1, j - 1);
        if tile8.active() {
            n.up_right = merge_type(tile8);
        }
        let tile5 = self.t(i - 1, j + 1);
        if tile5.active() {
            n.down_left = merge_type(tile5);
        }
        let tile6 = self.t(i + 1, j + 1);
        if tile6.active() {
            n.down_right = merge_type(tile6);
        }
        let slope = self.t(i, j).slope();
        if slope == 2 {
            n.up = -1;
            n.left = -1;
        }
        if slope == 1 {
            n.up = -1;
            n.right = -1;
        }
        if slope == 4 {
            n.down = -1;
            n.left = -1;
        }
        if slope == 3 {
            n.down = -1;
            n.right = -1;
        }
        if num == 668 {
            num = 0;
        }
        if num == 697 {
            num = 51;
        }
        merge_set8(&mut n, 0, &tile_sets::DIRT);
        match num {
            147 => {
                merge_set_exclude_set(&mut n, num, &main::TILE_BRICK, &tile_sets::DONT_MERGE_WITH_SNOW);
            }
            161 | 163 | 164 | 200 => {
                merge_set_exclude_set(&mut n, num, &main::TILE_BRICK, &tile_sets::SNOW);
            }
            162 => {
                merge_set_exclude_set(&mut n, num, &main::TILE_BRICK, &tile_sets::ICES_SNOW);
            }
            738 => {
                merge_set_exclude_set(&mut n, num, &main::TILE_BRICK, &tile_sets::SNOW);
            }
            747 => {
                merge_set_exclude(&mut n, num, &main::TILE_BRICK, 53);
            }
            _ => {
                if main::TILE_BRICK.has(num as u32) {
                    match num {
                        60 | 70 | 661 | 662 => {
                            merge_set_exclude_set(&mut n, num, &main::TILE_BRICK, &tile_sets::MUD);
                        }
                        633 => {
                            merge_set_exclude_set(&mut n, num, &main::TILE_BRICK, &tile_sets::ASH);
                        }
                        _ => {
                            merge_set8(&mut n, num, &main::TILE_BRICK);
                        }
                    }
                } else if main::TILE_PILE.has(num as u32) {
                    merge_set8(&mut n, num, &main::TILE_PILE);
                }
            }
        }
        let num2 = self.t(i, j + 1).frame_y as i32;
        let num3 = self.t(i, j - 1).frame_y as i32;
        let mut flag = matches!(num, 1 | 25 | 117 | 147 | 161 | 163 | 164 | 200 | 203 | 225);
        if main::TILE_MOSS.has(num as u32) {
            flag = true;
        }
        let flag2 = num2 == 0 || num2 == 72;
        let flag3 = num3 == 54 || num3 == 90;
        if (n.down == 165) & flag & flag2 {
            n.down = num;
        }
        if (n.up == 165) & flag & flag3 {
            n.up = num;
        }
        let num4 = self.t(i, j + 1).frame_y as i32;
        let num5 = self.t(i, j - 1).frame_y as i32;
        let mut flag4 = matches!(num, 1 | 25 | 117 | 147 | 161 | 163 | 164 | 200 | 203 | 225);
        if main::TILE_MOSS.has(num as u32) {
            flag4 = true;
        }
        let flag5 = num4 == 0;
        let flag6 = if n.up == 693 { num5 >= 18 } else { num5 >= 36 };
        if (n.down == 693 || n.down == 694) & flag4 & flag5 {
            n.down = num;
        }
        if (n.up == 693 || n.up == 694) & flag4 & flag6 {
            n.up = num;
        }
        if (self.t(i, j).slope() == 1 || self.t(i, j).slope() == 2)
            && n.down > -1
            && !tile_sets::PLATFORMS.has(n.down as u32)
        {
            n.down = num;
        }
        if n.up > -1
            && (self.t(i, j - 1).slope() == 1 || self.t(i, j - 1).slope() == 2)
            && !tile_sets::PLATFORMS.has(n.up as u32)
        {
            n.up = num;
        }
        if (self.t(i, j).slope() == 3 || self.t(i, j).slope() == 4)
            && n.up > -1
            && !tile_sets::PLATFORMS.has(n.up as u32)
        {
            n.up = num;
        }
        if n.down > -1
            && (self.t(i, j + 1).slope() == 3 || self.t(i, j + 1).slope() == 4)
            && !tile_sets::PLATFORMS.has(n.down as u32)
        {
            n.down = num;
        }
        if num == 124 {
            if n.up > -1 && main::TILE_SOLID.has(n.up as u32) && !tile_sets::PLATFORMS.has(n.up as u32) {
                n.up = num;
            }
            if n.down > -1 && main::TILE_SOLID.has(n.down as u32) && !tile_sets::PLATFORMS.has(n.down as u32) {
                n.down = num;
            }
        }
        if n.up > -1 && self.t(i, j - 1).half_brick() && !tile_sets::PLATFORMS.has(n.up as u32) {
            n.up = num;
        }
        if n.left > -1 && self.t(i - 1, j).half_brick() {
            if self.t(i, j).half_brick() {
                n.left = num;
            } else if self.t(i - 1, j).tile_type as i32 != num {
                n.left = -1;
            }
        }
        if n.right > -1 && self.t(i + 1, j).half_brick() {
            if self.t(i, j).half_brick() {
                n.right = num;
            } else if self.t(i + 1, j).tile_type as i32 != num {
                n.right = -1;
            }
        }
        if self.t(i, j).half_brick() {
            if n.left != num {
                n.left = -1;
            }
            if n.right != num {
                n.right = -1;
            }
            n.up = -1;
        }
        if self.t(i, j + 1).half_brick() {
            n.down = -1;
        }
        self.merge_up = false;
        self.merge_down = false;
        self.merge_left = false;
        self.merge_right = false;
        let mut num6;
        if reset_frame {
            num6 = self.rng.next_range(0, 3);
            self.t_mut(i, j).set_frame_number(num6 as u8);
        } else {
            num6 = self.t(i, j).frame_number() as i32;
        }
        if main::TILE_LARGE_FRAMES.get(num as u32) == 1 {
            const LARGE: [[i32; 3]; 4] = [[2, 4, 2], [1, 3, 1], [2, 2, 4], [1, 1, 3]];
            let num7 = j % 4;
            let num8 = i % 3;
            num6 = LARGE[num7 as usize][num8 as usize] - 1;
        }
        if main::TILE_LARGE_FRAMES.get(num as u32) == 2 {
            let num9 = i % 2;
            let num10 = j % 2;
            num6 = num9 + num10 * 2;
        }
        if !main::TILE_ROPE.has(num as u32) && tile_sets::BLOCK_MERGES_WITH_MERGE_ALL_BLOCK.has(num as u32) {
            merge_set8(&mut n, num, &main::TILE_BLEND_ALL);
        }
        if main::TILE_BLEND_ALL.has(num as u32) {
            merge_set8(&mut n, num, &tile_sets::BLOCK_MERGES_WITH_MERGE_ALL_BLOCK);
        }
        if tile_sets::FORCED_DIRT_MERGING.has(num as u32) {
            merge_set8(&mut n, num, &tile_sets::DIRT);
        }
        if tile_sets::DIRT.has(num as u32) {
            if n.up > -1 && main::TILE_MERGE_DIRT.has(n.up as u32) {
                self.tile_frame(i, j - 1, false, false);
                if self.merge_down {
                    n.up = num;
                }
            } else if n.up == 147 {
                self.tile_frame(i, j - 1, false, false);
                if self.merge_down {
                    n.up = num;
                }
            }
            if n.down > -1 && main::TILE_MERGE_DIRT.has(n.down as u32) {
                self.tile_frame(i, j + 1, false, false);
                if self.merge_up {
                    n.down = num;
                }
            } else if n.down == 147 {
                self.tile_frame(i, j + 1, false, false);
                if self.merge_up {
                    n.down = num;
                }
            }
            if n.left > -1 && main::TILE_MERGE_DIRT.has(n.left as u32) {
                self.tile_frame(i - 1, j, false, false);
                if self.merge_right {
                    n.left = num;
                }
            } else if n.left == 147 {
                self.tile_frame(i - 1, j, false, false);
                if self.merge_right {
                    n.left = num;
                }
            }
            if n.right > -1 && main::TILE_MERGE_DIRT.has(n.right as u32) {
                self.tile_frame(i + 1, j, false, false);
                if self.merge_left {
                    n.right = num;
                }
            } else if n.right == 147 {
                self.tile_frame(i + 1, j, false, false);
                if self.merge_left {
                    n.right = num;
                }
            }
            if n.up > -1 && tile_sets::conversion::MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(n.up as u32) {
                n.up = num;
            }
            if n.down > -1 && tile_sets::conversion::MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(n.down as u32) {
                n.down = num;
            }
            if n.left > -1 && tile_sets::conversion::MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(n.left as u32) {
                n.left = num;
            }
            if n.right > -1 && tile_sets::conversion::MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(n.right as u32) {
                n.right = num;
            }
            if n.up_left > -1 && main::TILE_MERGE_DIRT.has(n.up_left as u32) {
                n.up_left = num;
            } else if n.up_left > -1 && tile_sets::conversion::MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(n.up_left as u32) {
                n.up_left = num;
            }
            if n.up_right > -1 && main::TILE_MERGE_DIRT.has(n.up_right as u32) {
                n.up_right = num;
            } else if n.up_right > -1 && tile_sets::conversion::MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(n.up_right as u32)
            {
                n.up_right = num;
            }
            if n.down_left > -1 && main::TILE_MERGE_DIRT.has(n.down_left as u32) {
                n.down_left = num;
            } else if n.down_left > -1
                && tile_sets::conversion::MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(n.down_left as u32)
            {
                n.down_left = num;
            }
            if n.down_right > -1 && main::TILE_MERGE_DIRT.has(n.down_right as u32) {
                n.down_right = num;
            } else if n.down_right > -1
                && tile_sets::conversion::MERGES_WITH_DIRT_IN_A_SPECIAL_WAY.has(n.down_right as u32)
            {
                n.down_right = num;
            }
            merge_set8(&mut n, 0, &tile_sets::DIRT);
            merge_set8(&mut n, -2, &tile_sets::MUD);
            merge8(&mut n, 0, 191);
            if n.up > -1 && tile_sets::FORCED_DIRT_MERGING.has(n.up as u32) {
                n.up = num;
            }
            if n.down > -1 && tile_sets::FORCED_DIRT_MERGING.has(n.down as u32) {
                n.down = num;
            }
            if n.left > -1 && tile_sets::FORCED_DIRT_MERGING.has(n.left as u32) {
                n.left = num;
            }
            if n.right > -1 && tile_sets::FORCED_DIRT_MERGING.has(n.right as u32) {
                n.right = num;
            }
            if n.up_left > -1 && tile_sets::FORCED_DIRT_MERGING.has(n.up_left as u32) {
                n.up_left = num;
            }
            if n.up_right > -1 && tile_sets::FORCED_DIRT_MERGING.has(n.up_right as u32) {
                n.up_right = num;
            }
            if n.down_left > -1 && tile_sets::FORCED_DIRT_MERGING.has(n.down_left as u32) {
                n.down_left = num;
            }
            if n.down_right > -1 && tile_sets::FORCED_DIRT_MERGING.has(n.down_right as u32) {
                n.down_right = num;
            }
        } else if main::TILE_ROPE.has(num as u32) {
            if num != 504 && n.up != num && self.is_rope(i, j - 1) {
                n.up = num;
            }
            if n.down != num && (self.is_rope(i, j + 1) || n.down == 698) {
                n.down = num;
            }
            if num != 504 && n.up > -1 && main::TILE_SOLID.has(n.up as u32) && !main::TILE_SOLID_TOP.has(n.up as u32) {
                n.up = num;
            }
            if n.down > -1 && main::TILE_SOLID.has(n.down as u32) {
                n.down = num;
            }
            if num != 504 && n.up != num {
                if n.left > -1 && main::TILE_SOLID.has(n.left as u32) {
                    n.left = num;
                }
                if n.right > -1 && main::TILE_SOLID.has(n.right as u32) {
                    n.right = num;
                }
            }
            if n.up == -1 {
                self.tile_frame(i, j - 1, false, false);
            }
            if n.down == -1 {
                self.tile_frame(i, j + 1, false, false);
            }
        } else {
            match num {
                53 => {
                    self.merge_frametest(i, j, num, 397, &mut n);
                    self.merge_frametest(i, j, num, 396, &mut n);
                }
                234 => {
                    self.merge_frametest(i, j, num, 399, &mut n);
                    self.merge_frametest(i, j, num, 401, &mut n);
                }
                112 => {
                    self.merge_frametest(i, j, num, 398, &mut n);
                    self.merge_frametest(i, j, num, 400, &mut n);
                }
                116 => {
                    self.merge_frametest(i, j, num, 402, &mut n);
                    self.merge_frametest(i, j, num, 403, &mut n);
                }
                _ => {}
            }
        }
        if main::TILE_MERGE_DIRT.has(num as u32) {
            merge_set8(&mut n, -2, &tile_sets::DIRT);
            if num == 1 {
                if f64::from(j) > self.rock_layer() {
                    self.merge_frametest_set(i, j, num, &tile_sets::MUD, &mut n);
                }
                self.merge_frametest_set(i, j, num, &tile_sets::ASH, &mut n);
            }
        } else {
            match num {
                58 | 75 | 76 => {
                    merge_set8(&mut n, -2, &tile_sets::ASH);
                }
                57 => {
                    merge8(&mut n, -2, 1);
                    merge8(&mut n, num, 633);
                    self.merge_frametest_set(i, j, num, &tile_sets::HELL_SPECIAL, &mut n);
                }
                59 => {
                    if f64::from(j) > self.rock_layer() {
                        merge8(&mut n, -2, 1);
                    }
                    merge_set8(&mut n, num, &tile_sets::GRASS_SPECIAL);
                    self.merge_frametest_set(i, j, num, &tile_sets::JUNGLE_SPECIAL, &mut n);
                    if f64::from(j) < self.rock_layer() {
                        self.merge_frametest_set(i, j, num, &tile_sets::DIRT, &mut n);
                    } else {
                        merge_set4(&mut n, num, &tile_sets::DIRT);
                    }
                }
                211 => {
                    merge4(&mut n, 59, 60);
                    merge_set8(&mut n, -2, &tile_sets::MUD);
                }
                225 | 226 => {
                    merge_set8(&mut n, -2, &tile_sets::MUD);
                }
                60 => {
                    merge4(&mut n, 59, 211);
                }
                189 => {
                    self.merge_frametest_set(i, j, num, &tile_sets::MERGES_WITH_CLOUDS, &mut n);
                }
                196 => {
                    merge8(&mut n, -2, 189);
                    merge8(&mut n, num, 460);
                }
                460 => {
                    merge8(&mut n, -2, 189);
                    merge8(&mut n, num, 196);
                }
                717 => {
                    merge8(&mut n, -2, 189);
                    merge8(&mut n, num, 717);
                }
                718 => {
                    merge8(&mut n, -2, 189);
                    merge8(&mut n, num, 718);
                }
                719 => {
                    merge8(&mut n, -2, 189);
                    merge8(&mut n, num, 719);
                }
                147 => {
                    self.merge_frametest_set(i, j, num, &tile_sets::ICES_SLUSH, &mut n);
                }
                161 | 163 | 164 | 200 | 224 => {
                    merge8(&mut n, -2, 147);
                }
                162 => {
                    merge_set8(&mut n, -2, &tile_sets::ICES_SNOW);
                }
                32 => {
                    if n.down == 23 {
                        n.down = num;
                    }
                }
                352 => {
                    if n.down == 199 {
                        n.down = num;
                    }
                }
                69 => {
                    if n.down == 60 {
                        n.down = num;
                    }
                }
                655 => {
                    if n.down == 60 {
                        n.down = num;
                    }
                }
                51 => {
                    merge_set_exclude_set(&mut n, num, &tile_sets::ALL_TILES, &main::TILE_NO_ATTACH);
                }
                192 => {
                    self.merge_frametest(i, j, num, 191, &mut n);
                }
                191 => {
                    merge8(&mut n, -2, 192);
                    merge_set8(&mut n, num, &tile_sets::DIRT);
                }
                384 => {
                    self.merge_frametest(i, j, num, 383, &mut n);
                }
                383 => {
                    merge8(&mut n, -2, 384);
                    merge_set8(&mut n, num, &tile_sets::MUD);
                }
                407 => {
                    merge8(&mut n, -2, 404);
                }
                404 => {
                    merge8(&mut n, -2, 396);
                    self.merge_frametest(i, j, num, 407, &mut n);
                }
                397 => {
                    merge8(&mut n, -2, 53);
                    self.merge_frametest(i, j, num, 396, &mut n);
                }
                396 => {
                    merge8(&mut n, -2, 397);
                    merge8(&mut n, -2, 53);
                    self.merge_frametest(i, j, num, 404, &mut n);
                }
                398 => {
                    merge8(&mut n, -2, 112);
                    self.merge_frametest(i, j, num, 400, &mut n);
                }
                400 => {
                    merge8(&mut n, -2, 398);
                    merge8(&mut n, -2, 112);
                }
                399 => {
                    merge8(&mut n, -2, 234);
                    self.merge_frametest(i, j, num, 401, &mut n);
                }
                401 => {
                    merge8(&mut n, -2, 399);
                    merge8(&mut n, -2, 234);
                }
                402 => {
                    merge8(&mut n, -2, 116);
                    self.merge_frametest(i, j, num, 403, &mut n);
                }
                403 => {
                    merge8(&mut n, -2, 402);
                    merge8(&mut n, -2, 116);
                }
                _ => {}
            }
        }
        if num == 0 {
            merge_set8(&mut n, num, &main::TILE_MOSS);
            merge_set8(&mut n, num, &tile_sets::TILE_MOSS_BRICK);
        } else if main::TILE_MOSS.has(num as u32) || tile_sets::TILE_MOSS_BRICK.has(num as u32) {
            merge_set8(&mut n, num, &tile_sets::DIRT);
        } else if main::TILE_STONE.has(num as u32) || num == 1 {
            merge_set8(&mut n, num, &main::TILE_MOSS);
        } else if num == 38 {
            merge_set8(&mut n, num, &tile_sets::TILE_MOSS_BRICK);
        }
        if tile_sets::conversion::GRASS.has(num as u32) {
            merge_set8(&mut n, num, &tile_sets::ORE);
        } else if tile_sets::ORE.has(num as u32) {
            merge_set8(&mut n, num, &tile_sets::conversion::GRASS);
        }
        match num {
            53 => {
                self.merge_frametest(i, j, num, 747, &mut n);
            }
            747 => {
                merge8(&mut n, -2, 53);
            }
            _ => {}
        }
        if tile_sets::SNOW.has(num as u32) {
            self.merge_frametest(i, j, num, 170, &mut n);
        } else if num == 170 {
            merge_set8(&mut n, -2, &tile_sets::SNOW);
        }
        if tile_sets::SNOW.has(num as u32) {
            self.merge_frametest(i, j, num, 738, &mut n);
        } else if num == 738 {
            merge_set8(&mut n, -2, &tile_sets::SNOW);
        }
        if num >= 0 && num < VANILLA_TILE_COUNT as i32 && tile_sets::MUD.has(num as u32) {
            merge_set8(&mut n, num, &tile_sets::ORE_MERGES_WITH_MUD);
        } else if tile_sets::ORE_MERGES_WITH_MUD.has(num as u32) {
            merge_set8(&mut n, num, &tile_sets::MUD);
        }
        let mut flag7 = false;
        if num == 2
            || num == 23
            || num == 661
            || num == 662
            || num == 60
            || num == 477
            || num == 492
            || num == 70
            || num == 109
            || num == 199
            || main::TILE_MOSS.has(num as u32)
            || tile_sets::NEEDS_GRASS_FRAMING.has(num as u32)
            || tile_sets::TILE_MOSS_BRICK.has(num as u32)
        {
            flag7 = true;
            merge_weird(&mut n, num, -1, &main::TILE_SOLID);
            let mut num11 = tile_sets::NEEDS_GRASS_FRAMING_DIRT.get(num as u32);
            if num == 60 || num == 70 || num == 661 || num == 662 {
                num11 = 59;
            } else if main::TILE_MOSS.has(num as u32) {
                num11 = 1;
            } else if tile_sets::TILE_MOSS_BRICK.has(num as u32) {
                num11 = 38;
            } else {
                match num {
                    2 | 477 => {
                        merge8(&mut n, num11, 23);
                    }
                    23 => {
                        merge8(&mut n, num11, 2);
                    }
                    _ => {}
                }
            }
            cull(&culling, &mut n);
            if n.up != num && n.up != num11 && (n.down == num || n.down == num11) {
                if n.left == num11 && n.right == num {
                    match num6 {
                        0 => {
                            rx = 0;
                            ry = 198;
                        }
                        1 => {
                            rx = 18;
                            ry = 198;
                        }
                        _ => {
                            rx = 36;
                            ry = 198;
                        }
                    }
                } else if n.left == num && n.right == num11 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 198;
                        }
                        1 => {
                            rx = 72;
                            ry = 198;
                        }
                        _ => {
                            rx = 90;
                            ry = 198;
                        }
                    }
                }
            } else if n.down != num && n.down != num11 && (n.up == num || n.up == num11) {
                if n.left == num11 && n.right == num {
                    match num6 {
                        0 => {
                            rx = 0;
                            ry = 216;
                        }
                        1 => {
                            rx = 18;
                            ry = 216;
                        }
                        _ => {
                            rx = 36;
                            ry = 216;
                        }
                    }
                } else if n.left == num && n.right == num11 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 216;
                        }
                        1 => {
                            rx = 72;
                            ry = 216;
                        }
                        _ => {
                            rx = 90;
                            ry = 216;
                        }
                    }
                }
            } else if n.left != num && n.left != num11 && (n.right == num || n.right == num11) {
                if n.up == num11 && n.down == num {
                    match num6 {
                        0 => {
                            rx = 72;
                            ry = 144;
                        }
                        1 => {
                            rx = 72;
                            ry = 162;
                        }
                        _ => {
                            rx = 72;
                            ry = 180;
                        }
                    }
                } else if n.down == num && n.up == num11 {
                    match num6 {
                        0 => {
                            rx = 72;
                            ry = 90;
                        }
                        1 => {
                            rx = 72;
                            ry = 108;
                        }
                        _ => {
                            rx = 72;
                            ry = 126;
                        }
                    }
                }
            } else if n.right != num && n.right != num11 && (n.left == num || n.left == num11) {
                if n.up == num11 && n.down == num {
                    match num6 {
                        0 => {
                            rx = 90;
                            ry = 144;
                        }
                        1 => {
                            rx = 90;
                            ry = 162;
                        }
                        _ => {
                            rx = 90;
                            ry = 180;
                        }
                    }
                } else if n.down == num && n.right == n.up {
                    match num6 {
                        0 => {
                            rx = 90;
                            ry = 90;
                        }
                        1 => {
                            rx = 90;
                            ry = 108;
                        }
                        _ => {
                            rx = 90;
                            ry = 126;
                        }
                    }
                }
            } else if n.up == num && n.down == num && n.left == num && n.right == num {
                if n.up_left != num && n.up_right != num && n.down_left != num && n.down_right != num {
                    if n.down_right == num11 {
                        match num6 {
                            0 => {
                                rx = 108;
                                ry = 324;
                            }
                            1 => {
                                rx = 126;
                                ry = 324;
                            }
                            _ => {
                                rx = 144;
                                ry = 324;
                            }
                        }
                    } else if n.up_right == num11 {
                        match num6 {
                            0 => {
                                rx = 108;
                                ry = 342;
                            }
                            1 => {
                                rx = 126;
                                ry = 342;
                            }
                            _ => {
                                rx = 144;
                                ry = 342;
                            }
                        }
                    } else if n.down_left == num11 {
                        match num6 {
                            0 => {
                                rx = 108;
                                ry = 360;
                            }
                            1 => {
                                rx = 126;
                                ry = 360;
                            }
                            _ => {
                                rx = 144;
                                ry = 360;
                            }
                        }
                    } else if n.up_left == num11 {
                        match num6 {
                            0 => {
                                rx = 108;
                                ry = 378;
                            }
                            1 => {
                                rx = 126;
                                ry = 378;
                            }
                            _ => {
                                rx = 144;
                                ry = 378;
                            }
                        }
                    } else {
                        match num6 {
                            0 => {
                                rx = 144;
                                ry = 234;
                            }
                            1 => {
                                rx = 198;
                                ry = 234;
                            }
                            _ => {
                                rx = 252;
                                ry = 234;
                            }
                        }
                    }
                } else if n.up_left != num && n.down_right != num {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 306;
                        }
                        1 => {
                            rx = 54;
                            ry = 306;
                        }
                        _ => {
                            rx = 72;
                            ry = 306;
                        }
                    }
                } else if n.up_right != num && n.down_left != num {
                    match num6 {
                        0 => {
                            rx = 90;
                            ry = 306;
                        }
                        1 => {
                            rx = 108;
                            ry = 306;
                        }
                        _ => {
                            rx = 126;
                            ry = 306;
                        }
                    }
                } else if n.up_left != num && n.up_right == num && n.down_left == num && n.down_right == num {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 108;
                        }
                        1 => {
                            rx = 54;
                            ry = 144;
                        }
                        _ => {
                            rx = 54;
                            ry = 180;
                        }
                    }
                } else if n.up_left == num && n.up_right != num && n.down_left == num && n.down_right == num {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 108;
                        }
                        1 => {
                            rx = 36;
                            ry = 144;
                        }
                        _ => {
                            rx = 36;
                            ry = 180;
                        }
                    }
                } else if n.up_left == num && n.up_right == num && n.down_left != num && n.down_right == num {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 90;
                        }
                        1 => {
                            rx = 54;
                            ry = 126;
                        }
                        _ => {
                            rx = 54;
                            ry = 162;
                        }
                    }
                } else if n.up_left == num && n.up_right == num && n.down_left == num && n.down_right != num {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 90;
                        }
                        1 => {
                            rx = 36;
                            ry = 126;
                        }
                        _ => {
                            rx = 36;
                            ry = 162;
                        }
                    }
                }
            } else if n.up == num
                && n.down == num11
                && n.left == num
                && n.right == num
                && n.up_left == -1
                && n.up_right == -1
            {
                match num6 {
                    0 => {
                        rx = 108;
                        ry = 18;
                    }
                    1 => {
                        rx = 126;
                        ry = 18;
                    }
                    _ => {
                        rx = 144;
                        ry = 18;
                    }
                }
            } else if n.up == num11
                && n.down == num
                && n.left == num
                && n.right == num
                && n.down_left == -1
                && n.down_right == -1
            {
                match num6 {
                    0 => {
                        rx = 108;
                        ry = 36;
                    }
                    1 => {
                        rx = 126;
                        ry = 36;
                    }
                    _ => {
                        rx = 144;
                        ry = 36;
                    }
                }
            } else if n.up == num
                && n.down == num
                && n.left == num11
                && n.right == num
                && n.up_right == -1
                && n.down_right == -1
            {
                match num6 {
                    0 => {
                        rx = 198;
                        ry = 0;
                    }
                    1 => {
                        rx = 198;
                        ry = 18;
                    }
                    _ => {
                        rx = 198;
                        ry = 36;
                    }
                }
            } else if n.up == num
                && n.down == num
                && n.left == num
                && n.right == num11
                && n.up_left == -1
                && n.down_left == -1
            {
                match num6 {
                    0 => {
                        rx = 180;
                        ry = 0;
                    }
                    1 => {
                        rx = 180;
                        ry = 18;
                    }
                    _ => {
                        rx = 180;
                        ry = 36;
                    }
                }
            } else if n.up == num && n.down == num11 && n.left == num && n.right == num {
                if n.up_right != -1 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 108;
                        }
                        1 => {
                            rx = 54;
                            ry = 144;
                        }
                        _ => {
                            rx = 54;
                            ry = 180;
                        }
                    }
                } else if n.up_left != -1 {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 108;
                        }
                        1 => {
                            rx = 36;
                            ry = 144;
                        }
                        _ => {
                            rx = 36;
                            ry = 180;
                        }
                    }
                }
            } else if n.up == num11 && n.down == num && n.left == num && n.right == num {
                if n.down_right != -1 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 90;
                        }
                        1 => {
                            rx = 54;
                            ry = 126;
                        }
                        _ => {
                            rx = 54;
                            ry = 162;
                        }
                    }
                } else if n.down_left != -1 {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 90;
                        }
                        1 => {
                            rx = 36;
                            ry = 126;
                        }
                        _ => {
                            rx = 36;
                            ry = 162;
                        }
                    }
                }
            } else if n.up == num && n.down == num && n.left == num && n.right == num11 {
                if n.up_left != -1 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 90;
                        }
                        1 => {
                            rx = 54;
                            ry = 126;
                        }
                        _ => {
                            rx = 54;
                            ry = 162;
                        }
                    }
                } else if n.down_left != -1 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 108;
                        }
                        1 => {
                            rx = 54;
                            ry = 144;
                        }
                        _ => {
                            rx = 54;
                            ry = 180;
                        }
                    }
                }
            } else if n.up == num && n.down == num && n.left == num11 && n.right == num {
                if n.up_right != -1 {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 90;
                        }
                        1 => {
                            rx = 36;
                            ry = 126;
                        }
                        _ => {
                            rx = 36;
                            ry = 162;
                        }
                    }
                } else if n.down_right != -1 {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 108;
                        }
                        1 => {
                            rx = 36;
                            ry = 144;
                        }
                        _ => {
                            rx = 36;
                            ry = 180;
                        }
                    }
                }
            } else if (n.up == num11 && n.down == num && n.left == num && n.right == num)
                || (n.up == num && n.down == num11 && n.left == num && n.right == num)
                || (n.up == num && n.down == num && n.left == num11 && n.right == num)
                || (n.up == num && n.down == num && n.left == num && n.right == num11)
            {
                match num6 {
                    0 => {
                        rx = 18;
                        ry = 18;
                    }
                    1 => {
                        rx = 36;
                        ry = 18;
                    }
                    _ => {
                        rx = 54;
                        ry = 18;
                    }
                }
            }
            if (n.up == num || n.up == num11)
                && (n.down == num || n.down == num11)
                && (n.left == num || n.left == num11)
                && (n.right == num || n.right == num11)
            {
                if n.up_left != num
                    && n.up_left != num11
                    && (n.up_right == num || n.up_right == num11)
                    && (n.down_left == num || n.down_left == num11)
                    && (n.down_right == num || n.down_right == num11)
                {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 108;
                        }
                        1 => {
                            rx = 54;
                            ry = 144;
                        }
                        _ => {
                            rx = 54;
                            ry = 180;
                        }
                    }
                } else if n.up_right != num
                    && n.up_right != num11
                    && (n.up_left == num || n.up_left == num11)
                    && (n.down_left == num || n.down_left == num11)
                    && (n.down_right == num || n.down_right == num11)
                {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 108;
                        }
                        1 => {
                            rx = 36;
                            ry = 144;
                        }
                        _ => {
                            rx = 36;
                            ry = 180;
                        }
                    }
                } else if n.down_left != num
                    && n.down_left != num11
                    && (n.up_left == num || n.up_left == num11)
                    && (n.up_right == num || n.up_right == num11)
                    && (n.down_right == num || n.down_right == num11)
                {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 90;
                        }
                        1 => {
                            rx = 54;
                            ry = 126;
                        }
                        _ => {
                            rx = 54;
                            ry = 162;
                        }
                    }
                } else if n.down_right != num
                    && n.down_right != num11
                    && (n.up_left == num || n.up_left == num11)
                    && (n.down_left == num || n.down_left == num11)
                    && (n.up_right == num || n.up_right == num11)
                {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 90;
                        }
                        1 => {
                            rx = 36;
                            ry = 126;
                        }
                        _ => {
                            rx = 36;
                            ry = 162;
                        }
                    }
                }
            }
            if n.up != num11
                && n.up != num
                && n.down == num
                && n.left != num11
                && n.left != num
                && n.right == num
                && n.down_right != num11
                && n.down_right != num
            {
                match num6 {
                    0 => {
                        rx = 90;
                        ry = 270;
                    }
                    1 => {
                        rx = 108;
                        ry = 270;
                    }
                    _ => {
                        rx = 126;
                        ry = 270;
                    }
                }
            } else if n.up != num11
                && n.up != num
                && n.down == num
                && n.left == num
                && n.right != num11
                && n.right != num
                && n.down_left != num11
                && n.down_left != num
            {
                match num6 {
                    0 => {
                        rx = 144;
                        ry = 270;
                    }
                    1 => {
                        rx = 162;
                        ry = 270;
                    }
                    _ => {
                        rx = 180;
                        ry = 270;
                    }
                }
            } else if n.down != num11
                && n.down != num
                && n.up == num
                && n.left != num11
                && n.left != num
                && n.right == num
                && n.up_right != num11
                && n.up_right != num
            {
                match num6 {
                    0 => {
                        rx = 90;
                        ry = 288;
                    }
                    1 => {
                        rx = 108;
                        ry = 288;
                    }
                    _ => {
                        rx = 126;
                        ry = 288;
                    }
                }
            } else if n.down != num11
                && n.down != num
                && n.up == num
                && n.left == num
                && n.right != num11
                && n.right != num
                && n.up_left != num11
                && n.up_left != num
            {
                match num6 {
                    0 => {
                        rx = 144;
                        ry = 288;
                    }
                    1 => {
                        rx = 162;
                        ry = 288;
                    }
                    _ => {
                        rx = 180;
                        ry = 288;
                    }
                }
            } else if n.up != num
                && n.up != num11
                && n.down == num
                && n.left == num
                && n.right == num
                && n.down_left != num
                && n.down_left != num11
                && n.down_right != num
                && n.down_right != num11
            {
                match num6 {
                    0 => {
                        rx = 144;
                        ry = 216;
                    }
                    1 => {
                        rx = 198;
                        ry = 216;
                    }
                    _ => {
                        rx = 252;
                        ry = 216;
                    }
                }
            } else if n.down != num
                && n.down != num11
                && n.up == num
                && n.left == num
                && n.right == num
                && n.up_left != num
                && n.up_left != num11
                && n.up_right != num
                && n.up_right != num11
            {
                match num6 {
                    0 => {
                        rx = 144;
                        ry = 252;
                    }
                    1 => {
                        rx = 198;
                        ry = 252;
                    }
                    _ => {
                        rx = 252;
                        ry = 252;
                    }
                }
            } else if n.left != num
                && n.left != num11
                && n.down == num
                && n.up == num
                && n.right == num
                && n.up_right != num
                && n.up_right != num11
                && n.down_right != num
                && n.down_right != num11
            {
                match num6 {
                    0 => {
                        rx = 126;
                        ry = 234;
                    }
                    1 => {
                        rx = 180;
                        ry = 234;
                    }
                    _ => {
                        rx = 234;
                        ry = 234;
                    }
                }
            } else if n.right != num
                && n.right != num11
                && n.down == num
                && n.up == num
                && n.left == num
                && n.up_left != num
                && n.up_left != num11
                && n.down_left != num
                && n.down_left != num11
            {
                match num6 {
                    0 => {
                        rx = 162;
                        ry = 234;
                    }
                    1 => {
                        rx = 216;
                        ry = 234;
                    }
                    _ => {
                        rx = 270;
                        ry = 234;
                    }
                }
            } else if n.up != num11
                && n.up != num
                && (n.down == num11 || n.down == num)
                && n.left == num11
                && n.right == num11
            {
                match num6 {
                    0 => {
                        rx = 36;
                        ry = 270;
                    }
                    1 => {
                        rx = 54;
                        ry = 270;
                    }
                    _ => {
                        rx = 72;
                        ry = 270;
                    }
                }
            } else if n.down != num11
                && n.down != num
                && (n.up == num11 || n.up == num)
                && n.left == num11
                && n.right == num11
            {
                match num6 {
                    0 => {
                        rx = 36;
                        ry = 288;
                    }
                    1 => {
                        rx = 54;
                        ry = 288;
                    }
                    _ => {
                        rx = 72;
                        ry = 288;
                    }
                }
            } else if n.left != num11
                && n.left != num
                && (n.right == num11 || n.right == num)
                && n.up == num11
                && n.down == num11
            {
                match num6 {
                    0 => {
                        rx = 0;
                        ry = 270;
                    }
                    1 => {
                        rx = 0;
                        ry = 288;
                    }
                    _ => {
                        rx = 0;
                        ry = 306;
                    }
                }
            } else if n.right != num11
                && n.right != num
                && (n.left == num11 || n.left == num)
                && n.up == num11
                && n.down == num11
            {
                match num6 {
                    0 => {
                        rx = 18;
                        ry = 270;
                    }
                    1 => {
                        rx = 18;
                        ry = 288;
                    }
                    _ => {
                        rx = 18;
                        ry = 306;
                    }
                }
            } else if n.up == num && n.down == num11 && n.left == num11 && n.right == num11 {
                match num6 {
                    0 => {
                        rx = 198;
                        ry = 288;
                    }
                    1 => {
                        rx = 216;
                        ry = 288;
                    }
                    _ => {
                        rx = 234;
                        ry = 288;
                    }
                }
            } else if n.up == num11 && n.down == num && n.left == num11 && n.right == num11 {
                match num6 {
                    0 => {
                        rx = 198;
                        ry = 270;
                    }
                    1 => {
                        rx = 216;
                        ry = 270;
                    }
                    _ => {
                        rx = 234;
                        ry = 270;
                    }
                }
            } else if n.up == num11 && n.down == num11 && n.left == num && n.right == num11 {
                match num6 {
                    0 => {
                        rx = 198;
                        ry = 306;
                    }
                    1 => {
                        rx = 216;
                        ry = 306;
                    }
                    _ => {
                        rx = 234;
                        ry = 306;
                    }
                }
            } else if n.up == num11 && n.down == num11 && n.left == num11 && n.right == num {
                match num6 {
                    0 => {
                        rx = 144;
                        ry = 306;
                    }
                    1 => {
                        rx = 162;
                        ry = 306;
                    }
                    _ => {
                        rx = 180;
                        ry = 306;
                    }
                }
            }
            if n.up != num && n.up != num11 && n.down == num && n.left == num && n.right == num {
                if (n.down_left == num11 || n.down_left == num) && n.down_right != num11 && n.down_right != num {
                    match num6 {
                        0 => {
                            rx = 0;
                            ry = 324;
                        }
                        1 => {
                            rx = 18;
                            ry = 324;
                        }
                        _ => {
                            rx = 36;
                            ry = 324;
                        }
                    }
                } else if (n.down_right == num11 || n.down_right == num) && n.down_left != num11 && n.down_left != num {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 324;
                        }
                        1 => {
                            rx = 72;
                            ry = 324;
                        }
                        _ => {
                            rx = 90;
                            ry = 324;
                        }
                    }
                }
            } else if n.down != num && n.down != num11 && n.up == num && n.left == num && n.right == num {
                if (n.up_left == num11 || n.up_left == num) && n.up_right != num11 && n.up_right != num {
                    match num6 {
                        0 => {
                            rx = 0;
                            ry = 342;
                        }
                        1 => {
                            rx = 18;
                            ry = 342;
                        }
                        _ => {
                            rx = 36;
                            ry = 342;
                        }
                    }
                } else if (n.up_right == num11 || n.up_right == num) && n.up_left != num11 && n.up_left != num {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 342;
                        }
                        1 => {
                            rx = 72;
                            ry = 342;
                        }
                        _ => {
                            rx = 90;
                            ry = 342;
                        }
                    }
                }
            } else if n.left != num && n.left != num11 && n.up == num && n.down == num && n.right == num {
                if (n.up_right == num11 || n.up_right == num) && n.down_right != num11 && n.down_right != num {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 360;
                        }
                        1 => {
                            rx = 72;
                            ry = 360;
                        }
                        _ => {
                            rx = 90;
                            ry = 360;
                        }
                    }
                } else if (n.down_right == num11 || n.down_right == num) && n.up_right != num11 && n.up_right != num {
                    match num6 {
                        0 => {
                            rx = 0;
                            ry = 360;
                        }
                        1 => {
                            rx = 18;
                            ry = 360;
                        }
                        _ => {
                            rx = 36;
                            ry = 360;
                        }
                    }
                }
            } else if n.right != num && n.right != num11 && n.up == num && n.down == num && n.left == num {
                if (n.up_left == num11 || n.up_left == num) && n.down_left != num11 && n.down_left != num {
                    match num6 {
                        0 => {
                            rx = 0;
                            ry = 378;
                        }
                        1 => {
                            rx = 18;
                            ry = 378;
                        }
                        _ => {
                            rx = 36;
                            ry = 378;
                        }
                    }
                } else if (n.down_left == num11 || n.down_left == num) && n.up_left != num11 && n.up_left != num {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 378;
                        }
                        1 => {
                            rx = 72;
                            ry = 378;
                        }
                        _ => {
                            rx = 90;
                            ry = 378;
                        }
                    }
                }
            }
            if (n.up == num || n.up == num11)
                && (n.down == num || n.down == num11)
                && (n.left == num || n.left == num11)
                && (n.right == num || n.right == num11)
                && n.up_left != -1
                && n.up_right != -1
                && n.down_left != -1
                && n.down_right != -1
            {
                if (i + j) % 2 == 1 {
                    match num6 {
                        0 => {
                            rx = 108;
                            ry = 198;
                        }
                        1 => {
                            rx = 126;
                            ry = 198;
                        }
                        _ => {
                            rx = 144;
                            ry = 198;
                        }
                    }
                } else {
                    match num6 {
                        0 => {
                            rx = 18;
                            ry = 18;
                        }
                        1 => {
                            rx = 36;
                            ry = 18;
                        }
                        _ => {
                            rx = 54;
                            ry = 18;
                        }
                    }
                }
            }
            if num11 >= 0 && num11 < VANILLA_TILE_COUNT as i32 && tile_sets::DIRT.has(num11 as u32) {
                merge_set8(&mut n, -2, &tile_sets::DIRT);
            } else if num11 >= 0 && num11 < VANILLA_TILE_COUNT as i32 && tile_sets::MUD.has(num11 as u32) {
                merge_set8(&mut n, -2, &tile_sets::MUD);
            } else {
                merge8(&mut n, -2, num11);
            }
            cull(&culling, &mut n);
        }
        merge_pred8(&mut n, num, |t| tile_merge(num as u16, t as u16));
        if rx == -1
            && ry == -1
            && (main::TILE_MERGE_DIRT.has(num as u32) || (num > -1 && tile_sets::CHECKS_FOR_MERGE.has(num as u32)))
        {
            if !flag7 {
                flag7 = true;
                merge_weird(&mut n, num, -1, &main::TILE_SOLID);
            }
            if n.up > -1 && n.up != num {
                n.up = -1;
            }
            if n.down > -1 && n.down != num {
                n.down = -1;
            }
            if n.left > -1 && n.left != num {
                n.left = -1;
            }
            if n.right > -1 && n.right != num {
                n.right = -1;
            }
            cull(&culling, &mut n);
            if n.up != -1 && n.down != -1 && n.left != -1 && n.right != -1 {
                if n.up == -2 && n.down == num && n.left == num && n.right == num {
                    match num6 {
                        0 => {
                            rx = 144;
                            ry = 108;
                        }
                        1 => {
                            rx = 162;
                            ry = 108;
                        }
                        _ => {
                            rx = 180;
                            ry = 108;
                        }
                    }
                    self.merge_up = true;
                } else if n.up == num && n.down == -2 && n.left == num && n.right == num {
                    match num6 {
                        0 => {
                            rx = 144;
                            ry = 90;
                        }
                        1 => {
                            rx = 162;
                            ry = 90;
                        }
                        _ => {
                            rx = 180;
                            ry = 90;
                        }
                    }
                    self.merge_down = true;
                } else if n.up == num && n.down == num && n.left == -2 && n.right == num {
                    match num6 {
                        0 => {
                            rx = 162;
                            ry = 126;
                        }
                        1 => {
                            rx = 162;
                            ry = 144;
                        }
                        _ => {
                            rx = 162;
                            ry = 162;
                        }
                    }
                    self.merge_left = true;
                } else if n.up == num && n.down == num && n.left == num && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 144;
                            ry = 126;
                        }
                        1 => {
                            rx = 144;
                            ry = 144;
                        }
                        _ => {
                            rx = 144;
                            ry = 162;
                        }
                    }
                    self.merge_right = true;
                } else if n.up == -2 && n.down == num && n.left == -2 && n.right == num {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 90;
                        }
                        1 => {
                            rx = 36;
                            ry = 126;
                        }
                        _ => {
                            rx = 36;
                            ry = 162;
                        }
                    }
                    self.merge_up = true;
                    self.merge_left = true;
                } else if n.up == -2 && n.down == num && n.left == num && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 90;
                        }
                        1 => {
                            rx = 54;
                            ry = 126;
                        }
                        _ => {
                            rx = 54;
                            ry = 162;
                        }
                    }
                    self.merge_up = true;
                    self.merge_right = true;
                } else if n.up == num && n.down == -2 && n.left == -2 && n.right == num {
                    match num6 {
                        0 => {
                            rx = 36;
                            ry = 108;
                        }
                        1 => {
                            rx = 36;
                            ry = 144;
                        }
                        _ => {
                            rx = 36;
                            ry = 180;
                        }
                    }
                    self.merge_down = true;
                    self.merge_left = true;
                } else if n.up == num && n.down == -2 && n.left == num && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 108;
                        }
                        1 => {
                            rx = 54;
                            ry = 144;
                        }
                        _ => {
                            rx = 54;
                            ry = 180;
                        }
                    }
                    self.merge_down = true;
                    self.merge_right = true;
                } else if n.up == num && n.down == num && n.left == -2 && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 180;
                            ry = 126;
                        }
                        1 => {
                            rx = 180;
                            ry = 144;
                        }
                        _ => {
                            rx = 180;
                            ry = 162;
                        }
                    }
                    self.merge_left = true;
                    self.merge_right = true;
                } else if n.up == -2 && n.down == -2 && n.left == num && n.right == num {
                    match num6 {
                        0 => {
                            rx = 144;
                            ry = 180;
                        }
                        1 => {
                            rx = 162;
                            ry = 180;
                        }
                        _ => {
                            rx = 180;
                            ry = 180;
                        }
                    }
                    self.merge_up = true;
                    self.merge_down = true;
                } else if n.up == -2 && n.down == num && n.left == -2 && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 198;
                            ry = 90;
                        }
                        1 => {
                            rx = 198;
                            ry = 108;
                        }
                        _ => {
                            rx = 198;
                            ry = 126;
                        }
                    }
                    self.merge_up = true;
                    self.merge_left = true;
                    self.merge_right = true;
                } else if n.up == num && n.down == -2 && n.left == -2 && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 198;
                            ry = 144;
                        }
                        1 => {
                            rx = 198;
                            ry = 162;
                        }
                        _ => {
                            rx = 198;
                            ry = 180;
                        }
                    }
                    self.merge_down = true;
                    self.merge_left = true;
                    self.merge_right = true;
                } else if n.up == -2 && n.down == -2 && n.left == num && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 216;
                            ry = 144;
                        }
                        1 => {
                            rx = 216;
                            ry = 162;
                        }
                        _ => {
                            rx = 216;
                            ry = 180;
                        }
                    }
                    self.merge_up = true;
                    self.merge_down = true;
                    self.merge_right = true;
                } else if n.up == -2 && n.down == -2 && n.left == -2 && n.right == num {
                    match num6 {
                        0 => {
                            rx = 216;
                            ry = 90;
                        }
                        1 => {
                            rx = 216;
                            ry = 108;
                        }
                        _ => {
                            rx = 216;
                            ry = 126;
                        }
                    }
                    self.merge_up = true;
                    self.merge_down = true;
                    self.merge_left = true;
                } else if n.up == -2 && n.down == -2 && n.left == -2 && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 108;
                            ry = 198;
                        }
                        1 => {
                            rx = 126;
                            ry = 198;
                        }
                        _ => {
                            rx = 144;
                            ry = 198;
                        }
                    }
                    self.merge_up = true;
                    self.merge_down = true;
                    self.merge_left = true;
                    self.merge_right = true;
                } else if n.up == num && n.down == num && n.left == num && n.right == num {
                    if n.up_left == -2 {
                        match num6 {
                            0 => {
                                rx = 18;
                                ry = 108;
                            }
                            1 => {
                                rx = 18;
                                ry = 144;
                            }
                            _ => {
                                rx = 18;
                                ry = 180;
                            }
                        }
                    }
                    if n.up_right == -2 {
                        match num6 {
                            0 => {
                                rx = 0;
                                ry = 108;
                            }
                            1 => {
                                rx = 0;
                                ry = 144;
                            }
                            _ => {
                                rx = 0;
                                ry = 180;
                            }
                        }
                    }
                    if n.down_left == -2 {
                        match num6 {
                            0 => {
                                rx = 18;
                                ry = 90;
                            }
                            1 => {
                                rx = 18;
                                ry = 126;
                            }
                            _ => {
                                rx = 18;
                                ry = 162;
                            }
                        }
                    }
                    if n.down_right == -2 {
                        match num6 {
                            0 => {
                                rx = 0;
                                ry = 90;
                            }
                            1 => {
                                rx = 0;
                                ry = 126;
                            }
                            _ => {
                                rx = 0;
                                ry = 162;
                            }
                        }
                    }
                }
            } else {
                if num != 2
                    && num != 23
                    && num != 60
                    && num != 70
                    && num != 109
                    && num != 199
                    && num != 477
                    && num != 492
                    && num != 633
                    && num != 661
                    && num != 662
                {
                    if n.up == -1 && n.down == -2 && n.left == num && n.right == num {
                        match num6 {
                            0 => {
                                rx = 234;
                                ry = 0;
                            }
                            1 => {
                                rx = 252;
                                ry = 0;
                            }
                            _ => {
                                rx = 270;
                                ry = 0;
                            }
                        }
                        self.merge_down = true;
                    } else if n.up == -2 && n.down == -1 && n.left == num && n.right == num {
                        match num6 {
                            0 => {
                                rx = 234;
                                ry = 18;
                            }
                            1 => {
                                rx = 252;
                                ry = 18;
                            }
                            _ => {
                                rx = 270;
                                ry = 18;
                            }
                        }
                        self.merge_up = true;
                    } else if n.up == num && n.down == num && n.left == -1 && n.right == -2 {
                        match num6 {
                            0 => {
                                rx = 234;
                                ry = 36;
                            }
                            1 => {
                                rx = 252;
                                ry = 36;
                            }
                            _ => {
                                rx = 270;
                                ry = 36;
                            }
                        }
                        self.merge_right = true;
                    } else if n.up == num && n.down == num && n.left == -2 && n.right == -1 {
                        match num6 {
                            0 => {
                                rx = 234;
                                ry = 54;
                            }
                            1 => {
                                rx = 252;
                                ry = 54;
                            }
                            _ => {
                                rx = 270;
                                ry = 54;
                            }
                        }
                        self.merge_left = true;
                    }
                }
                if n.up != -1 && n.down != -1 && n.left == -1 && n.right == num {
                    if n.up == -2 && n.down == num {
                        match num6 {
                            0 => {
                                rx = 72;
                                ry = 144;
                            }
                            1 => {
                                rx = 72;
                                ry = 162;
                            }
                            _ => {
                                rx = 72;
                                ry = 180;
                            }
                        }
                        self.merge_up = true;
                    } else if n.down == -2 && n.up == num {
                        match num6 {
                            0 => {
                                rx = 72;
                                ry = 90;
                            }
                            1 => {
                                rx = 72;
                                ry = 108;
                            }
                            _ => {
                                rx = 72;
                                ry = 126;
                            }
                        }
                        self.merge_down = true;
                    }
                } else if n.up != -1 && n.down != -1 && n.left == num && n.right == -1 {
                    if n.up == -2 && n.down == num {
                        match num6 {
                            0 => {
                                rx = 90;
                                ry = 144;
                            }
                            1 => {
                                rx = 90;
                                ry = 162;
                            }
                            _ => {
                                rx = 90;
                                ry = 180;
                            }
                        }
                        self.merge_up = true;
                    } else if n.down == -2 && n.up == num {
                        match num6 {
                            0 => {
                                rx = 90;
                                ry = 90;
                            }
                            1 => {
                                rx = 90;
                                ry = 108;
                            }
                            _ => {
                                rx = 90;
                                ry = 126;
                            }
                        }
                        self.merge_down = true;
                    }
                } else if n.up == -1 && n.down == num && n.left != -1 && n.right != -1 {
                    if n.left == -2 && n.right == num {
                        match num6 {
                            0 => {
                                rx = 0;
                                ry = 198;
                            }
                            1 => {
                                rx = 18;
                                ry = 198;
                            }
                            _ => {
                                rx = 36;
                                ry = 198;
                            }
                        }
                        self.merge_left = true;
                    } else if n.right == -2 && n.left == num {
                        match num6 {
                            0 => {
                                rx = 54;
                                ry = 198;
                            }
                            1 => {
                                rx = 72;
                                ry = 198;
                            }
                            _ => {
                                rx = 90;
                                ry = 198;
                            }
                        }
                        self.merge_right = true;
                    }
                } else if n.up == num && n.down == -1 && n.left != -1 && n.right != -1 {
                    if n.left == -2 && n.right == num {
                        match num6 {
                            0 => {
                                rx = 0;
                                ry = 216;
                            }
                            1 => {
                                rx = 18;
                                ry = 216;
                            }
                            _ => {
                                rx = 36;
                                ry = 216;
                            }
                        }
                        self.merge_left = true;
                    } else if n.right == -2 && n.left == num {
                        match num6 {
                            0 => {
                                rx = 54;
                                ry = 216;
                            }
                            1 => {
                                rx = 72;
                                ry = 216;
                            }
                            _ => {
                                rx = 90;
                                ry = 216;
                            }
                        }
                        self.merge_right = true;
                    }
                } else if n.up != -1 && n.down != -1 && n.left == -1 && n.right == -1 {
                    if n.up == -2 && n.down == -2 {
                        match num6 {
                            0 => {
                                rx = 108;
                                ry = 216;
                            }
                            1 => {
                                rx = 108;
                                ry = 234;
                            }
                            _ => {
                                rx = 108;
                                ry = 252;
                            }
                        }
                        self.merge_up = true;
                        self.merge_down = true;
                    } else if n.up == -2 {
                        match num6 {
                            0 => {
                                rx = 126;
                                ry = 144;
                            }
                            1 => {
                                rx = 126;
                                ry = 162;
                            }
                            _ => {
                                rx = 126;
                                ry = 180;
                            }
                        }
                        self.merge_up = true;
                    } else if n.down == -2 {
                        match num6 {
                            0 => {
                                rx = 126;
                                ry = 90;
                            }
                            1 => {
                                rx = 126;
                                ry = 108;
                            }
                            _ => {
                                rx = 126;
                                ry = 126;
                            }
                        }
                        self.merge_down = true;
                    }
                } else if n.up == -1 && n.down == -1 && n.left != -1 && n.right != -1 {
                    if n.left == -2 && n.right == -2 {
                        match num6 {
                            0 => {
                                rx = 162;
                                ry = 198;
                            }
                            1 => {
                                rx = 180;
                                ry = 198;
                            }
                            _ => {
                                rx = 198;
                                ry = 198;
                            }
                        }
                        self.merge_left = true;
                        self.merge_right = true;
                    } else if n.left == -2 {
                        match num6 {
                            0 => {
                                rx = 0;
                                ry = 252;
                            }
                            1 => {
                                rx = 18;
                                ry = 252;
                            }
                            _ => {
                                rx = 36;
                                ry = 252;
                            }
                        }
                        self.merge_left = true;
                    } else if n.right == -2 {
                        match num6 {
                            0 => {
                                rx = 54;
                                ry = 252;
                            }
                            1 => {
                                rx = 72;
                                ry = 252;
                            }
                            _ => {
                                rx = 90;
                                ry = 252;
                            }
                        }
                        self.merge_right = true;
                    }
                } else if n.up == -2 && n.down == -1 && n.left == -1 && n.right == -1 {
                    match num6 {
                        0 => {
                            rx = 108;
                            ry = 144;
                        }
                        1 => {
                            rx = 108;
                            ry = 162;
                        }
                        _ => {
                            rx = 108;
                            ry = 180;
                        }
                    }
                    self.merge_up = true;
                } else if n.up == -1 && n.down == -2 && n.left == -1 && n.right == -1 {
                    match num6 {
                        0 => {
                            rx = 108;
                            ry = 90;
                        }
                        1 => {
                            rx = 108;
                            ry = 108;
                        }
                        _ => {
                            rx = 108;
                            ry = 126;
                        }
                    }
                    self.merge_down = true;
                } else if n.up == -1 && n.down == -1 && n.left == -2 && n.right == -1 {
                    match num6 {
                        0 => {
                            rx = 0;
                            ry = 234;
                        }
                        1 => {
                            rx = 18;
                            ry = 234;
                        }
                        _ => {
                            rx = 36;
                            ry = 234;
                        }
                    }
                    self.merge_left = true;
                } else if n.up == -1 && n.down == -1 && n.left == -1 && n.right == -2 {
                    match num6 {
                        0 => {
                            rx = 54;
                            ry = 234;
                        }
                        1 => {
                            rx = 72;
                            ry = 234;
                        }
                        _ => {
                            rx = 90;
                            ry = 234;
                        }
                    }
                    self.merge_right = true;
                }
            }
        }
        let num12 = self.t(i, j).block_type();
        if tile_sets::HAS_SLOPE_FRAMES.has(num as u32) {
            if num12 == 0 {
                let tile = self.t(i, j - 1);
                let tile2 = self.t(i, j + 1);
                let tile3 = self.t(i - 1, j);
                let tile4 = self.t(i + 1, j);
                let flag8 = num == n.up && tile.top_slope();
                let flag9 = num == n.left && tile3.left_slope();
                let flag10 = num == n.right && tile4.right_slope();
                let flag11 = num == n.down && tile2.bottom_slope();
                let mut num13 = 0;
                let mut num14 = 0;
                if flag8 as i32 + flag9 as i32 + flag10 as i32 + flag11 as i32 > 2 {
                    let num15 = (tile.slope() == 1) as i32
                        + (tile4.slope() == 1) as i32
                        + (tile2.slope() == 4) as i32
                        + (tile3.slope() == 4) as i32;
                    let num16 = (tile.slope() == 2) as i32
                        + (tile4.slope() == 3) as i32
                        + (tile2.slope() == 3) as i32
                        + (tile3.slope() == 2) as i32;
                    if num15 == num16 {
                        num13 = 2;
                        num14 = 4;
                    } else if num15 > num16 {
                        let num17 = num == n.up_left && self.t(i - 1, j - 1).slope() == 0;
                        let flag12 = num == n.down_right && self.t(i + 1, j + 1).slope() == 0;
                        if num17 & flag12 {
                            num14 = 4;
                        } else if flag12 {
                            num13 = 6;
                        } else {
                            num13 = 7;
                            num14 = 1;
                        }
                    } else {
                        let num18 = num == n.up_right && self.t(i + 1, j - 1).slope() == 0;
                        let flag13 = num == n.down_left && self.t(i - 1, j + 1).slope() == 0;
                        if num18 & flag13 {
                            num14 = 4;
                            num13 = 1;
                        } else if flag13 {
                            num13 = 7;
                        } else {
                            num13 = 6;
                            num14 = 1;
                        }
                    }
                    rx = (18 + num13) * 18;
                    ry = num14 * 18;
                } else {
                    if (flag8 & flag9) && num == n.down && num == n.right {
                        num14 = 2;
                    } else if (flag8 & flag10) && num == n.down && num == n.left {
                        num13 = 1;
                        num14 = 2;
                    } else if (flag10 & flag11) && num == n.up && num == n.left {
                        num13 = 1;
                        num14 = 3;
                    } else if (flag11 & flag9) && num == n.up && num == n.right {
                        num14 = 3;
                    }
                    if num13 != 0 || num14 != 0 {
                        rx = (18 + num13) * 18;
                        ry = num14 * 18;
                    }
                }
            }
            if num12 >= 2 && (rx < 0 || ry < 0) {
                let mut num19 = -1;
                let mut num20 = -1;
                let mut num21 = -1;
                let mut num22 = 0;
                let mut num23 = 0;
                match num12 {
                    2 => {
                        num19 = n.left;
                        num20 = n.down;
                        num21 = n.down_left;
                        num22 += 1;
                    }
                    3 => {
                        num19 = n.right;
                        num20 = n.down;
                        num21 = n.down_right;
                    }
                    4 => {
                        num19 = n.left;
                        num20 = n.up;
                        num21 = n.up_left;
                        num22 += 1;
                        num23 += 1;
                    }
                    5 => {
                        num19 = n.right;
                        num20 = n.up;
                        num21 = n.up_right;
                        num23 += 1;
                    }
                    _ => {}
                }
                if num != num19 || num != num20 || num != num21 {
                    if num == num19 && num == num20 {
                        num22 += 2;
                    } else if num == num19 {
                        num22 += 4;
                    } else if num == num20 {
                        num22 += 4;
                        num23 += 2;
                    } else {
                        num22 += 2;
                        num23 += 2;
                    }
                }
                rx = (18 + num22) * 18;
                ry = num23 * 18;
            }
        }
        if rx < 0 || ry < 0 {
            if !flag7 {
                flag7 = true;
                merge_weird(&mut n, num, -1, &main::TILE_SOLID);
                cull(&culling, &mut n);
            }
            if num == 2
                || num == 23
                || num == 60
                || num == 70
                || num == 109
                || num == 199
                || num == 477
                || num == 492
                || num == 633
                || num == 661
                || num == 662
                || main::TILE_MOSS.has(num as u32)
                || tile_sets::TILE_MOSS_BRICK.has(num as u32)
            {
                merge8(&mut n, num, -2);
                cull(&culling, &mut n);
            }
            if n.up == num && n.down == num && n.left == num && n.right == num {
                if n.up_left != num && n.up_right != num {
                    match num6 {
                        0 => {
                            rx = 108;
                            ry = 18;
                        }
                        1 => {
                            rx = 126;
                            ry = 18;
                        }
                        _ => {
                            rx = 144;
                            ry = 18;
                        }
                    }
                } else if n.down_left != num && n.down_right != num {
                    match num6 {
                        0 => {
                            rx = 108;
                            ry = 36;
                        }
                        1 => {
                            rx = 126;
                            ry = 36;
                        }
                        _ => {
                            rx = 144;
                            ry = 36;
                        }
                    }
                } else if n.up_left != num && n.down_left != num {
                    match num6 {
                        0 => {
                            rx = 180;
                            ry = 0;
                        }
                        1 => {
                            rx = 180;
                            ry = 18;
                        }
                        _ => {
                            rx = 180;
                            ry = 36;
                        }
                    }
                } else if n.up_right != num && n.down_right != num {
                    match num6 {
                        0 => {
                            rx = 198;
                            ry = 0;
                        }
                        1 => {
                            rx = 198;
                            ry = 18;
                        }
                        _ => {
                            rx = 198;
                            ry = 36;
                        }
                    }
                } else {
                    match num6 {
                        0 => {
                            rx = 18;
                            ry = 18;
                        }
                        1 => {
                            rx = 36;
                            ry = 18;
                        }
                        _ => {
                            rx = 54;
                            ry = 18;
                        }
                    }
                }
            } else if n.up != num && n.down == num && n.left == num && n.right == num {
                match num6 {
                    0 => {
                        rx = 18;
                        ry = 0;
                    }
                    1 => {
                        rx = 36;
                        ry = 0;
                    }
                    _ => {
                        rx = 54;
                        ry = 0;
                    }
                }
            } else if n.up == num && n.down != num && n.left == num && n.right == num {
                match num6 {
                    0 => {
                        rx = 18;
                        ry = 36;
                    }
                    1 => {
                        rx = 36;
                        ry = 36;
                    }
                    _ => {
                        rx = 54;
                        ry = 36;
                    }
                }
            } else if n.up == num && n.down == num && n.left != num && n.right == num {
                match num6 {
                    0 => {
                        rx = 0;
                        ry = 0;
                    }
                    1 => {
                        rx = 0;
                        ry = 18;
                    }
                    _ => {
                        rx = 0;
                        ry = 36;
                    }
                }
            } else if n.up == num && n.down == num && n.left == num && n.right != num {
                match num6 {
                    0 => {
                        rx = 72;
                        ry = 0;
                    }
                    1 => {
                        rx = 72;
                        ry = 18;
                    }
                    _ => {
                        rx = 72;
                        ry = 36;
                    }
                }
            } else if n.up != num && n.down == num && n.left != num && n.right == num {
                match num6 {
                    0 => {
                        rx = 0;
                        ry = 54;
                    }
                    1 => {
                        rx = 36;
                        ry = 54;
                    }
                    _ => {
                        rx = 72;
                        ry = 54;
                    }
                }
            } else if n.up != num && n.down == num && n.left == num && n.right != num {
                match num6 {
                    0 => {
                        rx = 18;
                        ry = 54;
                    }
                    1 => {
                        rx = 54;
                        ry = 54;
                    }
                    _ => {
                        rx = 90;
                        ry = 54;
                    }
                }
            } else if n.up == num && n.down != num && n.left != num && n.right == num {
                match num6 {
                    0 => {
                        rx = 0;
                        ry = 72;
                    }
                    1 => {
                        rx = 36;
                        ry = 72;
                    }
                    _ => {
                        rx = 72;
                        ry = 72;
                    }
                }
            } else if n.up == num && n.down != num && n.left == num && n.right != num {
                match num6 {
                    0 => {
                        rx = 18;
                        ry = 72;
                    }
                    1 => {
                        rx = 54;
                        ry = 72;
                    }
                    _ => {
                        rx = 90;
                        ry = 72;
                    }
                }
            } else if n.up == num && n.down == num && n.left != num && n.right != num {
                match num6 {
                    0 => {
                        rx = 90;
                        ry = 0;
                    }
                    1 => {
                        rx = 90;
                        ry = 18;
                    }
                    _ => {
                        rx = 90;
                        ry = 36;
                    }
                }
            } else if n.up != num && n.down != num && n.left == num && n.right == num {
                match num6 {
                    0 => {
                        rx = 108;
                        ry = 72;
                    }
                    1 => {
                        rx = 126;
                        ry = 72;
                    }
                    _ => {
                        rx = 144;
                        ry = 72;
                    }
                }
            } else if n.up != num && n.down == num && n.left != num && n.right != num {
                match num6 {
                    0 => {
                        rx = 108;
                        ry = 0;
                    }
                    1 => {
                        rx = 126;
                        ry = 0;
                    }
                    _ => {
                        rx = 144;
                        ry = 0;
                    }
                }
            } else if n.up == num && n.down != num && n.left != num && n.right != num {
                match num6 {
                    0 => {
                        rx = 108;
                        ry = 54;
                    }
                    1 => {
                        rx = 126;
                        ry = 54;
                    }
                    _ => {
                        rx = 144;
                        ry = 54;
                    }
                }
            } else if n.up != num && n.down != num && n.left != num && n.right == num {
                match num6 {
                    0 => {
                        rx = 162;
                        ry = 0;
                    }
                    1 => {
                        rx = 162;
                        ry = 18;
                    }
                    _ => {
                        rx = 162;
                        ry = 36;
                    }
                }
            } else if n.up != num && n.down != num && n.left == num && n.right != num {
                match num6 {
                    0 => {
                        rx = 216;
                        ry = 0;
                    }
                    1 => {
                        rx = 216;
                        ry = 18;
                    }
                    _ => {
                        rx = 216;
                        ry = 36;
                    }
                }
            } else if n.up != num && n.down != num && n.left != num && n.right != num {
                match num6 {
                    0 => {
                        rx = 162;
                        ry = 54;
                    }
                    1 => {
                        rx = 180;
                        ry = 54;
                    }
                    _ => {
                        rx = 198;
                        ry = 54;
                    }
                }
            }
        }
        if rx <= -1 || ry <= -1 {
            if num6 <= 0 {
                rx = 18;
                ry = 18;
            } else if num6 == 1 {
                rx = 36;
                ry = 18;
            }
            if num6 >= 2 {
                rx = 54;
                ry = 18;
            }
        }
        if main::TILE_LARGE_FRAMES.get(num as u32) == 1 && num6 == 3 {
            ry += 90;
        }
        if main::TILE_LARGE_FRAMES.get(num as u32) == 2 && num6 == 3 {
            ry += 90;
        }
        let centre = self.t_mut(i, j);
        centre.frame_x = rx as i16;
        centre.frame_y = ry as i16;
        if rx != frame_x && ry != frame_y && frame_x >= 0 && frame_y >= 0 {
            self.tile_reframe_count += 1;
            if self.tile_reframe_count < 25 {
                let flag14 = self.merge_up;
                let flag15 = self.merge_down;
                let flag16 = self.merge_left;
                let flag17 = self.merge_right;
                self.tile_frame_cosmetic(i - 1, j, false);
                self.tile_frame_cosmetic(i + 1, j, false);
                self.tile_frame_cosmetic(i, j - 1, false);
                self.tile_frame_cosmetic(i, j + 1, false);
                self.merge_up = flag14;
                self.merge_down = flag15;
                self.merge_left = flag16;
                self.merge_right = flag17;
            }
            self.tile_reframe_count -= 1;
        }
    }

    /// `Main.tile[x, y]` as `CactusFrame` sees it: `Err` where vanilla throws (an index outside the array), `None`
    /// where the entry is null (inside the array, outside the loaded world).
    fn cactus_tile(&self, x: i32, y: i32) -> Result<Option<Tile>, ()> {
        if x < 0 || y < 0 || x >= TILE_ARRAY_W.max(self.max_x()) || y >= TILE_ARRAY_H.max(self.max_y()) {
            return Err(());
        }
        if !self.world.in_bounds(x, y) {
            return Ok(None);
        }
        Ok(Some(self.t(x, y)))
    }

    /// `Main.tile[x, y].member`: a null entry throws too.
    fn cactus_at(&self, x: i32, y: i32) -> Result<Tile, ()> {
        self.cactus_tile(x, y)?.ok_or(())
    }

    /// `WorldGen.CactusFrame`. Its `CheckCactus` (which kills a cactus block with no valid base) is left out, as the
    /// module notes say; on a valid cactus it returns false. Vanilla's `catch` (an access outside the tile array, or
    /// to a null entry) zeroes the frame.
    fn cactus_frame(&mut self, i: i32, j: i32) {
        match self.cactus_frame_compute(i, j) {
            Err(()) => {
                let t = self.t_mut(i, j);
                t.frame_x = 0;
                t.frame_y = 0;
            }
            Ok(None) => {}
            Ok(Some((num11, num12))) => {
                let t = self.t(i, j);
                if num11 != t.frame_x || num12 != t.frame_y {
                    let t = self.t_mut(i, j);
                    t.frame_x = num11;
                    t.frame_y = num12;
                    self.tile_frame_cosmetic(i - 1, j, false);
                    self.tile_frame_cosmetic(i, j - 1, false);
                    self.tile_frame_cosmetic(i, j + 1, false);
                    self.tile_frame_cosmetic(i + 1, j, false);
                }
            }
        }
    }

    /// The body of `CactusFrame` up to the write: the new frame, `None` where vanilla returns early.
    fn cactus_frame_compute(&self, i: i32, j: i32) -> Result<Option<(i16, i16)>, ()> {
        let at = |x: i32, y: i32| self.cactus_at(x, y);
        let is80 = |t: Tile| t.active() && t.tile_type == 80;
        let mut num = j;
        let mut num2 = i;
        while is80(at(num2, num)?) {
            num += 1;
            if self.cactus_tile(num2, num)?.is_none() {
                return Ok(None);
            }
            if !is80(at(num2, num)?) {
                if self.cactus_tile(num2 - 1, num)?.is_some()
                    && is80(at(num2 - 1, num)?)
                    && is80(at(num2 - 1, num - 1)?)
                    && num2 >= i
                {
                    num2 -= 1;
                }
                if self.cactus_tile(num2 + 1, num)?.is_some()
                    && is80(at(num2 + 1, num)?)
                    && is80(at(num2 + 1, num - 1)?)
                    && num2 <= i
                {
                    num2 += 1;
                }
            }
        }
        let num3 = i - num2;
        if self.cactus_tile(i - 2, j)?.is_none() {
            return Ok(None);
        }
        let mut num4 = at(i - 2, j)?.tile_type as i32;
        if self.cactus_tile(i - 1, j)?.is_none() {
            return Ok(None);
        }
        let mut num5 = at(i - 1, j)?.tile_type as i32;
        if self.cactus_tile(i + 1, j)?.is_none() {
            return Ok(None);
        }
        let mut num6 = at(i + 1, j)?.tile_type as i32;
        if self.cactus_tile(i, j - 1)?.is_none() {
            return Ok(None);
        }
        let mut num7 = at(i, j - 1)?.tile_type as i32;
        if num7 == 227 {
            num7 = 80;
        }
        let mut num8 = at(i, j + 1)?.tile_type as i32;
        let mut num9 = at(i - 1, j + 1)?.tile_type as i32;
        let mut num10 = at(i + 1, j + 1)?.tile_type as i32;
        if !at(i - 2, j)?.active() {
            num4 = -1;
        }
        if !at(i - 1, j)?.active() {
            num5 = -1;
        }
        if !at(i + 1, j)?.active() {
            num6 = -1;
        }
        if !at(i, j - 1)?.active() {
            num7 = -1;
        }
        if !at(i, j + 1)?.active() {
            num8 = -1;
        }
        if !at(i - 1, j + 1)?.active() {
            num9 = -1;
        }
        if !at(i + 1, j + 1)?.active() {
            num10 = -1;
        }
        let mut num11 = at(i, j)?.frame_x;
        let mut num12 = at(i, j)?.frame_y;
        match num3 {
            0 => {
                if num7 != 80 {
                    if num5 == 80 && num6 == 80 && num9 != 80 && num10 != 80 && num4 != 80 {
                        num11 = 90;
                        num12 = 0;
                    } else if num5 == 80 && num9 != 80 && num4 != 80 {
                        num11 = 72;
                        num12 = 0;
                    } else if num6 == 80 && num10 != 80 {
                        num11 = 18;
                        num12 = 0;
                    } else {
                        num11 = 0;
                        num12 = 0;
                    }
                } else if num5 == 80 && num6 == 80 && num9 != 80 && num10 != 80 && num4 != 80 {
                    num11 = 90;
                    num12 = 36;
                } else if num5 == 80 && num9 != 80 && num4 != 80 {
                    num11 = 72;
                    num12 = 36;
                } else if num6 == 80 && num10 != 80 {
                    num11 = 18;
                    num12 = 36;
                } else if num8 >= 0 && main::TILE_SOLID.has(num8 as u32) {
                    num11 = 0;
                    num12 = 36;
                } else {
                    num11 = 0;
                    num12 = 18;
                }
            }
            -1 => {
                if num6 == 80 {
                    if num7 != 80 && num8 != 80 {
                        num11 = 108;
                        num12 = 36;
                    } else if num8 != 80 {
                        num11 = 54;
                        num12 = 36;
                    } else if num7 != 80 {
                        num11 = 54;
                        num12 = 0;
                    } else {
                        num11 = 54;
                        num12 = 18;
                    }
                } else if num7 != 80 {
                    num11 = 54;
                    num12 = 0;
                } else {
                    num11 = 54;
                    num12 = 18;
                }
            }
            1 => {
                if num5 == 80 {
                    if num7 != 80 && num8 != 80 {
                        num11 = 108;
                        num12 = 18;
                    } else if num8 != 80 {
                        num11 = 36;
                        num12 = 36;
                    } else if num7 != 80 {
                        num11 = 36;
                        num12 = 0;
                    } else {
                        num11 = 36;
                        num12 = 18;
                    }
                } else if num7 != 80 {
                    num11 = 36;
                    num12 = 0;
                } else {
                    num11 = 36;
                    num12 = 18;
                }
            }
            _ => {}
        }
        Ok(Some((num11, num12)))
    }

    /// `WorldGen.IsRope(x, y, rangeToCheck: 5)`.
    fn is_rope(&self, x: i32, y: i32) -> bool {
        let tile = self.t(x, y);
        if !tile.active() {
            return false;
        }
        let ty = tile.tile_type as u32;
        if main::TILE_ROPE.has(ty) {
            return true;
        }
        if ty != 314 && ty != 380 && !tile_sets::PLATFORMS.has(ty) {
            return false;
        }
        let (top_rope_y, bottom_rope_y) = self.get_rope_ends(x, y, false, 5);
        if top_rope_y != -1 {
            return bottom_rope_y != -1;
        }
        false
    }

    /// `WorldGen.GetRopeEnds`: (topRopeY, bottomRopeY).
    fn get_rope_ends(&self, x: i32, y: i32, treat_empty_as_the_rope_end: bool, range_to_check: i32) -> (i32, i32) {
        let in_world = |x: i32, y: i32| x >= 0 && x < self.max_x() && y >= 0 && y < self.max_y();
        let mut top_rope_y = -1;
        let mut bottom_rope_y = -1;
        let mut k = 1;
        while k <= range_to_check && in_world(x, y - k) {
            let tile = self.t(x, y - k);
            if !tile.active() {
                if treat_empty_as_the_rope_end {
                    top_rope_y = y - k;
                }
                break;
            }
            if main::TILE_ROPE.has(tile.tile_type as u32) {
                top_rope_y = y - k;
                break;
            }
            k += 1;
        }
        let num = y - top_rope_y;
        let mut l = 1 + num;
        while l <= range_to_check + 1 && in_world(x, top_rope_y + l) {
            let tile2 = self.t(x, top_rope_y + l);
            if !tile2.active() {
                if treat_empty_as_the_rope_end {
                    bottom_rope_y = top_rope_y + l;
                }
                break;
            }
            if main::TILE_ROPE.has(tile2.tile_type as u32) {
                bottom_rope_y = top_rope_y + l;
                break;
            }
            l += 1;
        }
        (top_rope_y, bottom_rope_y)
    }
}

#[cfg(test)]
mod tests {
    use crate::rng::UnifiedRandom;
    use crate::{frame::Framer, World};

    fn world_with(tiles: &[(i32, i32, u16)]) -> World {
        let mut w = World::new(16, 16);
        for &(x, y, ty) in tiles {
            let t = w.tile_mut(x, y);
            t.set_active(true);
            t.tile_type = ty;
        }
        w
    }

    fn frame(w: &World, x: i32, y: i32) -> (i16, i16) {
        let t = w.tile(x, y);
        (t.frame_x, t.frame_y)
    }

    #[test]
    fn isolated_dirt_block() {
        let mut w = world_with(&[(8, 8, 0)]);
        Framer::new(&mut w, UnifiedRandom::new(1)).tile_frame(8, 8, false, false);
        assert_eq!(frame(&w, 8, 8), (162, 54));
    }

    #[test]
    fn flat_dirt_floor() {
        let tiles: Vec<_> = (0..16).flat_map(|x| (8..16).map(move |y| (x, y, 0))).collect();
        let mut w = world_with(&tiles);
        let mut f = Framer::new(&mut w, UnifiedRandom::new(1));
        f.tile_frame(8, 8, false, false);
        f.tile_frame(8, 9, false, false);
        assert_eq!(frame(&w, 8, 8), (18, 0));
        assert_eq!(frame(&w, 8, 9), (18, 18));
    }

    #[test]
    fn dirt_beside_stone_merges() {
        let mut w = world_with(&[(8, 8, 0), (9, 8, 1)]);
        Framer::new(&mut w, UnifiedRandom::new(1)).tile_frame(8, 8, false, false);
        // The stone is framed first and blends into the dirt on its left (mergeLeft); the dirt then counts it as its
        // own kind.
        assert_eq!(frame(&w, 9, 8), (0, 234));
        assert_eq!(frame(&w, 8, 8), (162, 0));
    }

    #[test]
    fn two_wide_column() {
        let tiles: Vec<_> = (6..13).flat_map(|y| [(7, y, 0), (8, y, 0)]).collect();
        let mut w = world_with(&tiles);
        let mut f = Framer::new(&mut w, UnifiedRandom::new(1));
        f.tile_frame(7, 8, false, false);
        f.tile_frame(8, 8, false, false);
        f.tile_frame(7, 6, false, false);
        assert_eq!(frame(&w, 7, 8), (0, 0));
        assert_eq!(frame(&w, 8, 8), (72, 0));
        assert_eq!(frame(&w, 7, 6), (0, 54));
    }

    #[test]
    fn reset_frame_draws_the_variant() {
        let mut w = world_with(&[(8, 8, 0)]);
        Framer::new(&mut w, UnifiedRandom::new(1)).tile_frame(8, 8, true, false);
        let variant = UnifiedRandom::new(1).next_range(0, 3);
        assert_eq!(w.tile(8, 8).frame_number() as i32, variant);
        assert_eq!(frame(&w, 8, 8), (162 + 18 * variant as i16, 54));
    }

    #[test]
    fn mixed_world_frames_without_panicking() {
        const TYPES: [u16; 16] = [0, 1, 2, 23, 53, 59, 60, 80, 147, 161, 189, 196, 213, 270, 396, 504];
        let mut w = World::new(60, 60);
        let mut r = UnifiedRandom::new(7);
        for x in 0..60 {
            for y in 0..60 {
                if r.next_max(3) > 0 {
                    let t = w.tile_mut(x, y);
                    t.set_active(true);
                    t.tile_type = TYPES[r.next_max(TYPES.len() as i32) as usize];
                    match r.next_max(8) {
                        0 => t.set_half_brick(true),
                        1 => t.set_slope(1 + r.next_max(4) as u8),
                        _ => {}
                    }
                }
            }
        }
        let mut f = Framer::new(&mut w, UnifiedRandom::new(1));
        f.frame_all();
        assert_eq!(f.tile_reframe_count, 0);
    }
}
