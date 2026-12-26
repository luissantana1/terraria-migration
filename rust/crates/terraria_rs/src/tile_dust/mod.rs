//! `WorldGen.KillTile_MakeTileDust` (pristine `WorldGen.cs` 67340-69940), plan 72 10b-9a: the choice of the dust a broken
//! tile throws, with every `Main.rand` draw in vanilla's order and count. `WorldGen.genRand` is `Main.rand` (pristine
//! `WorldGen.cs` 4362), so the draws here are draws on the one shared stream; the host answers them (`DustEnv::rand_*`).
//!
//! The port is statement for statement. The long per-tile-type chain is in `part1`, `part2`, `part3` (generated from the
//! pristine statements by a mechanical translation, then read against them); the final `Dust.NewDust` selection is in
//! this file. What vanilla does after the choice (the `Dust.NewDust` call and the writes on `Main.dust[n]`) is described
//! by a [`DustSpawn`] and executed by the C# bridge, so the hit-feed windows still see real dust.
#![allow(
    unused_variables,
    unused_assignments,
    unused_mut,
    unused_parens,
    clippy::all
)]

pub(crate) mod part1;
pub(crate) mod part2;
pub mod part3;

/// `WorldGen.beachDistance`.
pub(crate) const BEACH_DISTANCE: i32 = 380;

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
pub(crate) fn tile_stone(ty: i32) -> bool {
    matches!(ty, 131 | 63 | 130 | 64..=68 | 566)
}

/// `Main.tileMoss`.
pub(crate) fn tile_moss(ty: i32) -> bool {
    matches!(ty, 179..=183 | 381 | 534 | 536 | 539 | 625 | 627)
}

/// `Main.tileAlch`.
pub(crate) fn tile_alch(ty: i32) -> bool {
    matches!(ty, 82..=84)
}

/// `(int)Main.tile[x, y].type`. A null tile would throw in vanilla; it reads as type 0 here.
pub(crate) fn tile_type(env: &mut dyn DustEnv, x: i32, y: i32) -> i32 {
    env.tile(x, y).map_or(0, |t| t.ty)
}

/// What `KillTile_MakeTileDust` does after the choice: which `Dust.NewDust` call (and writes on `Main.dust[n]`) to make.
/// `variant` 0 is "no dust" (the method returns 6000). The C# bridge executes the variant exactly as vanilla's statements.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DustSpawn {
    pub variant: i32,
    /// The dust type (`num`, or `num + Main.rand.Next(4)` for the 139 family).
    pub dust_type: i32,
    /// Added to `i * 16` (the palm trunk: `tileCache.frameY`).
    pub dx: i32,
    /// Added to `j * 16` (the liquid-filled tile: `-num20`).
    pub dy: i32,
    /// The two draws of the wiring-dust variant (`genRand.Next(-2, 3)` twice, in argument order).
    pub vel_x: i32,
    pub vel_y: i32,
}

/// `NewDust(.., num, 0, 0, 0, new Color(DiscoR, DiscoG, DiscoB))`; `noGravity = true; noLightEmittance = true`.
pub const SPAWN_DISCO_NO_EMIT: i32 = 1;
/// `NewDust(new Vector2(i * 16, j * 16 + dy), 16, 16, num)` (the tile with liquid, type 518).
pub(crate) const SPAWN_LIQUID_OFFSET: i32 = 2;
/// `NewDust(.., 5, 0, 0, 100)`; `scale = 1.5f; noGravity = true; velocity *= 1.65f; fadeIn = 1.6f` (type 352).
pub(crate) const SPAWN_WAX: i32 = 3;
/// `NewDust(.., 66, 0, 0, 100, new Color(DiscoR, DiscoG, DiscoB), 0.75f)`; `noGravity = true` (types 160, 692).
pub(crate) const SPAWN_DISCO_160: i32 = 4;
/// `NewDust(new Vector2(i * 16 + dx, j * 16), 16, 16, num)` (type 323).
pub(crate) const SPAWN_OFFSET_X: i32 = 5;
/// `NewDust(.., 213, vel_x, vel_y)`; `noGravity = true; fadeIn = scale + 1 + 0.01 * Next(0, 51); noGravity = true` (type 314; the
/// `Next(0, 51)` draw is made by the bridge right after the `NewDust` call, as vanilla does).
pub(crate) const SPAWN_314: i32 = 6;
/// `NewDust(.., num, 0, 0, 75, default, 0.75f)`; `noLight = true` (gem blocks, type 185 gems).
pub const SPAWN_NO_LIGHT: i32 = 7;
/// `NewDust(.., num, 0, 0, 75, new Color(0, 80, 255, 100), 0.75f)` (types 193, 18 and 19 with dust 4).
pub const SPAWN_BLUE_193: i32 = 8;
/// `NewDust(.., num, 0, 0, 75, new Color(97, 200, 255, 100), 0.75f)` (type 197).
pub const SPAWN_BLUE_197: i32 = 9;
/// `NewDust(.., num, 0, 0, 0, new Color(DiscoR / 255f, DiscoG / 255f, DiscoB / 255f))`; `noGravity = true` (torch with dust 66).
pub(crate) const SPAWN_DISCO_TORCH: i32 = 10;
/// `NewDust(.., type)` plain.
pub const SPAWN_PLAIN: i32 = 11;
/// `NewDust(.., num)`; `velocity *= 0.4f` (type 722).
pub(crate) const SPAWN_SLOW_722: i32 = 12;

/// The last statements of `KillTile_MakeTileDust` (pristine 69828-69940), after the per-type chain left `num`.
pub(crate) fn finish(c: &Ctx, env: &mut dyn DustEnv, num: i32) -> DustSpawn {
    let (i, j, ty, fx, fy) = (c.i, c.j, c.ty, c.fx, c.fy);
    let mut flag2 = ty == 178 || ty == 440;
    match ty {
        178 | 426 | 427 | 430 | 431 | 432 | 433 | 434 | 435 | 436 | 437 | 438 | 439 | 440 | 727
        | 728 | 729 | 730 | 731 | 732 => {
            flag2 = true;
        }
        _ => {}
    }
    let mut s = DustSpawn {
        dust_type: num,
        ..Default::default()
    };
    if num < 0 {
        return s;
    }
    if ty == 627 || ty == 628 || (ty == 184 && fx / 22 == 10) {
        s.variant = SPAWN_DISCO_NO_EMIT;
        return s;
    }
    if ty == 518 {
        let mut num20 = c.liq / 16;
        num20 -= 3;
        if env.solid_tile(i, j - 1) && num20 > 8 {
            num20 = 8;
        }
        s.variant = SPAWN_LIQUID_OFFSET;
        s.dy = -num20;
        return s;
    }
    if ty == 352 && num == 5 {
        s.variant = SPAWN_WAX;
        return s;
    }
    if ty == 160 || ty == 692 {
        s.variant = SPAWN_DISCO_160;
        return s;
    }
    if ty == 323 {
        s.variant = SPAWN_OFFSET_X;
        s.dx = fy;
        return s;
    }
    if ty == 314 {
        s.variant = SPAWN_314;
        s.dust_type = 213;
        s.vel_x = env.rand_range(-2, 3);
        s.vel_y = env.rand_range(-2, 3);
        return s;
    }
    if flag2 {
        s.variant = SPAWN_NO_LIGHT;
        return s;
    }
    if ty == 193 || (ty == 18 && num == 4) || (ty == 19 && num == 4) {
        s.variant = SPAWN_BLUE_193;
        return s;
    }
    if ty == 197 {
        s.variant = SPAWN_BLUE_197;
        return s;
    }
    if ty == 185 && num >= 86 && num <= 91 {
        s.variant = SPAWN_NO_LIGHT;
        return s;
    }
    if ty == 4 && num == 66 {
        s.variant = SPAWN_DISCO_TORCH;
        return s;
    }
    if num == 139 {
        s.variant = SPAWN_PLAIN;
        s.dust_type = num + env.rand_next(4);
        return s;
    }
    if ty == 722 {
        s.variant = SPAWN_SLOW_722;
        return s;
    }
    s.variant = SPAWN_PLAIN;
    s
}

/// `WorldGen.KillTile_MakeTileDust(i, j, tileCache)` up to (not including) the `Dust.NewDust` call: every `Main.rand` draw in
/// vanilla's order, and the description of the spawn. `variant == SPAWN_NONE` means vanilla returns 6000.
pub fn choose(c: &Ctx, env: &mut dyn DustEnv) -> DustSpawn {
    let mut num = part1::run(c, env);
    num = part2::run(c, env, num);
    num = part3::run(c, env, num);
    finish(c, env, num)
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
            Fake {
                answers: answers.iter().copied().collect(),
                max_x: 4200,
                ..Default::default()
            }
        }
    }

    impl DustEnv for Fake {
        fn rand_next(&mut self, max: i32) -> i32 {
            self.draws.push((0, max));
            self.answers
                .pop_front()
                .expect("a draw without a queued answer")
        }
        fn rand_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.answers
                .pop_front()
                .expect("a draw without a queued answer")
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
        Ctx {
            i: 100,
            j: 200,
            ty,
            fx,
            fy,
            liq: 0,
        }
    }
}
