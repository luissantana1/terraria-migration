//! Framing: which sub-frame of its sheet each tile and wall draws, from its neighbours (PLATFORM_ARCHITECTURE.md §6.2;
//! plans/67-world-layers.md, 5c). A port of vanilla's display path: `WorldGen.Reframe` → `TileFrame(noBreak: true)`
//! → `TileFrameCosmetic`, and `Framing.WallFrame`, with vanilla's static state (`mergeUp` and the rest,
//! `tileReframeCount`) held in a [`Framer`].
//!
//! What vanilla's `TileFrame` also does and the client-side port leaves out, because it is simulation work that only
//! destroys or moves invalid tiles: `CheckOnTable1x1`, `CheckCactus`, `CheckVines`, `SpawnFallingBlockProjectile`,
//! `Liquid.AddWater`, and `TileFrameImportant` (frame-important tiles keep the frames the world stores). A valid
//! world frames the same either way; the simulation runs those checks on edits.
//!
//! - `cosmetic.rs`: `TileFrameCosmetic`, the `TileMergeAttempt*` helpers, `CactusFrame`, `IsRope`.
//! - `wall.rs`: `Framing` (`SelfFrame8Way`, `WallFrame` and their lookup tables).

use crate::rng::UnifiedRandom;
use crate::tables::main;
use crate::{Tile, World};

mod cosmetic;
mod wall;

/// Vanilla's sections (`Netplay.GetSectionX/Y`): the unit the client frames lazily.
pub const SECTION_W: i32 = 200;
pub const SECTION_H: i32 = 150;

/// `WorldGen.TileMergeCullCache`: neighbours whose invisible-block state differs from the centre's do not merge.
#[derive(Clone, Copy, Debug, Default)]
pub struct MergeCull {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
    pub top_left: bool,
    pub top_right: bool,
    pub bottom_left: bool,
    pub bottom_right: bool,
}

impl MergeCull {
    #[allow(clippy::too_many_arguments)]
    pub fn cull(
        &self,
        up: &mut i32,
        down: &mut i32,
        left: &mut i32,
        right: &mut i32,
        up_left: &mut i32,
        up_right: &mut i32,
        down_left: &mut i32,
        down_right: &mut i32,
    ) {
        for (on, v) in [
            (self.top, up),
            (self.bottom, down),
            (self.left, left),
            (self.right, right),
            (self.top_left, up_left),
            (self.top_right, up_right),
            (self.bottom_left, down_left),
            (self.bottom_right, down_right),
        ] {
            if on {
                *v = -1;
            }
        }
    }
}

/// Framing state over a world: vanilla's `WorldGen` statics used by framing, and the variant generator.
pub struct Framer<'w> {
    pub world: &'w mut World,
    pub rng: UnifiedRandom,
    /// `Main.ShouldShowInvisibleBlocksAndWalls()` (echo sight): invisible blocks then merge like visible ones.
    pub show_invisible: bool,
    pub(crate) merge_up: bool,
    pub(crate) merge_down: bool,
    pub(crate) merge_left: bool,
    pub(crate) merge_right: bool,
    pub(crate) tile_reframe_count: i32,
}

impl<'w> Framer<'w> {
    pub fn new(world: &'w mut World, rng: UnifiedRandom) -> Self {
        Self {
            world,
            rng,
            show_invisible: false,
            merge_up: false,
            merge_down: false,
            merge_left: false,
            merge_right: false,
            tile_reframe_count: 0,
        }
    }

    pub fn max_x(&self) -> i32 {
        self.world.width as i32
    }

    pub fn max_y(&self) -> i32 {
        self.world.height as i32
    }

    /// A copy of the tile at (i, j). Vanilla holds references to neighbours and sees later writes through them; the
    /// port re-reads after anything that can write, so reads are copies.
    pub fn t(&self, i: i32, j: i32) -> Tile {
        *self.world.tile(i, j)
    }

    pub fn t_mut(&mut self, i: i32, j: i32) -> &mut Tile {
        self.world.tile_mut(i, j)
    }

    /// `WorldGen.TileFrame` on the client's display path (see the module notes for what is left out).
    pub fn tile_frame(&mut self, i: i32, j: i32, reset_frame: bool, _no_break: bool) {
        if i <= 5 || j <= 5 || i >= self.max_x() - 5 || j >= self.max_y() - 5 {
            return;
        }
        let tile = self.t_mut(i, j);
        if !tile.active() {
            tile.set_half_brick(false);
            // ClearBlockPaintAndCoating.
            tile.set_color(0);
            tile.set_fullbright_block(false);
            tile.set_invisible_block(false);
            tile.set_slope(0);
            return;
        }
        let ty = tile.tile_type as u32;
        if main::TILE_FRAME_IMPORTANT.has(ty) {
            return;
        }
        // CheckOnTable1x1 decides whether a type-49 candle survives; it never reframes one.
        if !main::TILE_SOLID.has(ty) && ty == 49 {
            return;
        }
        self.tile_frame_cosmetic(i, j, reset_frame);
    }

    /// `WorldGen.GetTileMergeCulling` for the tile at (i, j) and its eight neighbours.
    pub fn merge_culling(&self, i: i32, j: i32) -> MergeCull {
        if self.show_invisible {
            return MergeCull::default();
        }
        let c = self.t(i, j).invisible_block();
        let d = |x: i32, y: i32| self.t(x, y).invisible_block() != c;
        MergeCull {
            top: d(i, j - 1),
            bottom: d(i, j + 1),
            left: d(i - 1, j),
            right: d(i + 1, j),
            top_left: d(i - 1, j - 1),
            top_right: d(i + 1, j - 1),
            bottom_left: d(i - 1, j + 1),
            bottom_right: d(i + 1, j + 1),
        }
    }

    /// `WorldGen.Reframe`: the tile, then the wall.
    pub fn reframe(&mut self, x: i32, y: i32, reset_frame: bool) {
        self.tile_frame(x, y, reset_frame, true);
        self.wall_frame(x, y, reset_frame);
    }

    /// `WorldGen.SectionTileFrame` for one section: `Reframe(resetFrame: true)` over the section and a one-tile
    /// border, column by column (x outer, y inner), clamped as `GetSectionBounds` clamps.
    pub fn frame_section(&mut self, sx: i32, sy: i32) {
        let (x0, x1, y0, y1) = section_bounds(sx, sy, self.max_x(), self.max_y());
        for i in x0 - 1..x1 + 1 {
            for j in y0 - 1..y1 + 1 {
                self.reframe(i, j, true);
            }
        }
    }

    /// `Reframe` over the tile rectangle `x0..x1` by `y0..y1` (ends exclusive) and a one-tile border, column by column, clamped as
    /// `GetSectionBounds` clamps (a section's frame, for a region of any size). The client's tile feed frames each chunk it receives
    /// with it (plan 72, 10a visual follow-up item 5): the host's tiles arrive unframed.
    pub fn frame_rect(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, reset_frame: bool) {
        let (max_x, max_y) = (self.max_x(), self.max_y());
        let (x0, x1) = (x0.max(1).min(max_x - 2), x1.min(max_x - 2));
        let (y0, y1) = (y0.max(1).min(max_y - 2), y1.min(max_y - 2));
        for i in x0 - 1..x1 + 1 {
            for j in y0 - 1..y1 + 1 {
                self.reframe(i, j, reset_frame);
            }
        }
    }

    /// Every section, column-major (section x outer): the order the framing check uses on both sides.
    pub fn frame_all(&mut self) {
        let sections_x = (self.max_x() + SECTION_W - 1) / SECTION_W;
        let sections_y = (self.max_y() + SECTION_H - 1) / SECTION_H;
        for sx in 0..sections_x {
            for sy in 0..sections_y {
                self.frame_section(sx, sy);
            }
        }
    }
}

/// `WorldGen.GetSectionBounds` for a single section: (start x, end x, start y, end y), ends exclusive. Starts clamp
/// to [1, max - 2]; ends clamp only from above, to max - 2.
pub fn section_bounds(sx: i32, sy: i32, max_x: i32, max_y: i32) -> (i32, i32, i32, i32) {
    let x0 = (sx * SECTION_W).max(1).min(max_x - 2);
    let y0 = (sy * SECTION_H).max(1).min(max_y - 2);
    let x1 = ((sx + 1) * SECTION_W).min(max_x - 2);
    let y1 = ((sy + 1) * SECTION_H).min(max_y - 2);
    (x0, x1, y0, y1)
}
