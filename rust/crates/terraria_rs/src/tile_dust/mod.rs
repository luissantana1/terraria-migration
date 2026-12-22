//! `WorldGen.KillTile_MakeTileDust` (pristine `WorldGen.cs` 67340-69940), plan 72 10b-9a: the choice of the dust a broken
//! tile throws, with every `Main.rand` draw in vanilla's order and count. `WorldGen.genRand` is `Main.rand` (pristine
//! `WorldGen.cs` 4362), so the draws here are draws on the one shared stream; the host answers them (`DustEnv::rand_*`).
//!
//! The port is statement for statement. The long per-tile-type chain is in `part1`, `part2`, `part3` (generated from the
//! pristine statements by a mechanical translation, then read against them); the final `Dust.NewDust` selection is in
//! this file. What vanilla does after the choice (the `Dust.NewDust` call and the writes on `Main.dust[n]`) is described
//! by a [`DustSpawn`] and executed by the C# bridge, so the hit-feed windows still see real dust.
#![allow(unused_variables, unused_assignments, unused_mut, unused_parens, clippy::all)]

pub mod part1;
pub mod part2;

/// `WorldGen.beachDistance`.
pub const BEACH_DISTANCE: i32 = 380;

/// The fields of `Main.tile[x, y]` this function reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DustTile {
    /// `tile.active()`.
    pub active: bool,
    /// `tile.type`.
    pub ty: i32,
    /// `Main.tileSolid[tile.type]`.
    pub solid: bool,
}

/// What the function reads from the world and the random stream.
pub trait DustEnv {
    /// `Main.rand.Next(max)` (also `WorldGen.genRand.Next(max)`).
    fn rand_next(&mut self, max: i32) -> i32;
    /// `Main.rand.Next(min, max)`.
    fn rand_range(&mut self, min: i32, max: i32) -> i32;
    /// `Main.tile[x, y]`; `None` for a null entry or outside the grid.
    fn tile(&mut self, x: i32, y: i32) -> Option<DustTile>;
    /// `WorldGen.SolidTile(x, y)`.
    fn solid_tile(&mut self, x: i32, y: i32) -> bool;
    /// `Main.maxTilesX`.
    fn max_tiles_x(&self) -> i32;
}

/// The arguments of `KillTile_MakeTileDust(i, j, tileCache)`: the tile position and the fields of `tileCache` it reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ctx {
    pub i: i32,
    pub j: i32,
    /// `tileCache.type`.
    pub ty: i32,
    /// `tileCache.frameX`.
    pub fx: i32,
    /// `tileCache.frameY`.
    pub fy: i32,
    /// `tileCache.liquid`.
    pub liq: i32,
}

/// `Main.tileStone`.
pub fn tile_stone(ty: i32) -> bool {
    matches!(ty, 131 | 63 | 130 | 64..=68 | 566)
}

/// `Main.tileMoss`.
pub fn tile_moss(ty: i32) -> bool {
    matches!(ty, 179..=183 | 381 | 534 | 536 | 539 | 625 | 627)
}

/// `Main.tileAlch`.
pub fn tile_alch(ty: i32) -> bool {
    matches!(ty, 82..=84)
}

/// `(int)Main.tile[x, y].type`. A null tile would throw in vanilla; it reads as type 0 here.
pub fn tile_type(env: &mut dyn DustEnv, x: i32, y: i32) -> i32 {
    env.tile(x, y).map_or(0, |t| t.ty)
}

/// A test environment: queued random answers (every draw is logged), a small tile map, and `SolidTile` answers.
#[cfg(test)]
pub mod fake {
    use super::*;
    use std::collections::{HashMap, VecDeque};

    #[derive(Default)]
    pub struct Fake {
        pub answers: VecDeque<i32>,
        /// Every draw in order: `(min, max)`, with `Next(max)` as `(0, max)`.
        pub draws: Vec<(i32, i32)>,
        pub tiles: HashMap<(i32, i32), DustTile>,
        pub solid: bool,
        pub max_x: i32,
    }

    impl Fake {
        pub fn new(answers: &[i32]) -> Self {
            Fake { answers: answers.iter().copied().collect(), max_x: 4200, ..Default::default() }
        }
    }

    impl DustEnv for Fake {
        fn rand_next(&mut self, max: i32) -> i32 {
            self.draws.push((0, max));
            self.answers.pop_front().expect("a draw without a queued answer")
        }
        fn rand_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.answers.pop_front().expect("a draw without a queued answer")
        }
        fn tile(&mut self, x: i32, y: i32) -> Option<DustTile> {
            self.tiles.get(&(x, y)).copied()
        }
        fn solid_tile(&mut self, _x: i32, _y: i32) -> bool {
            self.solid
        }
        fn max_tiles_x(&self) -> i32 {
            self.max_x
        }
    }

    pub fn ctx(ty: i32, fx: i32, fy: i32) -> Ctx {
        Ctx { i: 100, j: 200, ty, fx, fy, liq: 0 }
    }
}
