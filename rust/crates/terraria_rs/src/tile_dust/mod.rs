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

pub mod ffi;
pub mod part1;
pub mod part2;
pub mod part3;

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

/// `variant`: no dust, the method returns 6000.
pub const SPAWN_NONE: i32 = 0;
/// `NewDust(.., num, 0, 0, 0, new Color(DiscoR, DiscoG, DiscoB))`; `noGravity = true; noLightEmittance = true`.
pub const SPAWN_DISCO_NO_EMIT: i32 = 1;
/// `NewDust(new Vector2(i * 16, j * 16 + dy), 16, 16, num)` (the tile with liquid, type 518).
pub const SPAWN_LIQUID_OFFSET: i32 = 2;
/// `NewDust(.., 5, 0, 0, 100)`; `scale = 1.5f; noGravity = true; velocity *= 1.65f; fadeIn = 1.6f` (type 352).
pub const SPAWN_WAX: i32 = 3;
/// `NewDust(.., 66, 0, 0, 100, new Color(DiscoR, DiscoG, DiscoB), 0.75f)`; `noGravity = true` (types 160, 692).
pub const SPAWN_DISCO_160: i32 = 4;
/// `NewDust(new Vector2(i * 16 + dx, j * 16), 16, 16, num)` (type 323).
pub const SPAWN_OFFSET_X: i32 = 5;
/// `NewDust(.., 213, vel_x, vel_y)`; `noGravity = true; fadeIn = scale + 1 + 0.01 * Next(0, 51); noGravity = true` (type 314; the
/// `Next(0, 51)` draw is made by the bridge right after the `NewDust` call, as vanilla does).
pub const SPAWN_314: i32 = 6;
/// `NewDust(.., num, 0, 0, 75, default, 0.75f)`; `noLight = true` (gem blocks, type 185 gems).
pub const SPAWN_NO_LIGHT: i32 = 7;
/// `NewDust(.., num, 0, 0, 75, new Color(0, 80, 255, 100), 0.75f)` (types 193, 18 and 19 with dust 4).
pub const SPAWN_BLUE_193: i32 = 8;
/// `NewDust(.., num, 0, 0, 75, new Color(97, 200, 255, 100), 0.75f)` (type 197).
pub const SPAWN_BLUE_197: i32 = 9;
/// `NewDust(.., num, 0, 0, 0, new Color(DiscoR / 255f, DiscoG / 255f, DiscoB / 255f))`; `noGravity = true` (torch with dust 66).
pub const SPAWN_DISCO_TORCH: i32 = 10;
/// `NewDust(.., type)` plain.
pub const SPAWN_PLAIN: i32 = 11;
/// `NewDust(.., num)`; `velocity *= 0.4f` (type 722).
pub const SPAWN_SLOW_722: i32 = 12;

/// The last statements of `KillTile_MakeTileDust` (pristine 69828-69940), after the per-type chain left `num`.
pub fn finish(c: &Ctx, env: &mut dyn DustEnv, num: i32) -> DustSpawn {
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

#[cfg(test)]
mod tests {
    use super::fake::*;
    use super::*;

    fn spawn(ty: i32, fx: i32, fy: i32, liq: i32, answers: &[i32], env_setup: impl FnOnce(&mut Fake)) -> (DustSpawn, Fake) {
        let mut env = Fake::new(answers);
        env_setup(&mut env);
        let mut c = ctx(ty, fx, fy);
        c.liq = liq;
        let s = choose(&c, &mut env);
        (s, env)
    }

    fn s(variant: i32, dust_type: i32) -> DustSpawn {
        DustSpawn { variant, dust_type, ..Default::default() }
    }

    #[test]
    fn every_newdust_variant() {
        // Plain: dirt.
        assert_eq!(spawn(0, 0, 0, 0, &[], |_| {}).0, s(SPAWN_PLAIN, 0));
        // No dust: a negative choice (clock) returns 6000.
        assert_eq!(spawn(104, 0, 0, 0, &[], |_| {}).0, s(SPAWN_NONE, -1));
        // Disco without light emittance: the dust-block tiles 627 and 628 (627 is moss: 267).
        assert_eq!(spawn(627, 0, 0, 0, &[], |_| {}).0, s(SPAWN_DISCO_NO_EMIT, 267));
        assert_eq!(spawn(184, 22 * 10, 0, 0, &[], |_| {}).0, s(SPAWN_DISCO_NO_EMIT, 267));
        // Liquid offset: 518 with liquid 255: 255/16 - 3 = 12; solid above clamps to 8.
        let (r, _) = spawn(518, 0, 0, 255, &[], |e| e.solid = false);
        assert_eq!((r.variant, r.dust_type, r.dy), (SPAWN_LIQUID_OFFSET, 3, -12));
        let (r, _) = spawn(518, 0, 0, 255, &[], |e| e.solid = true);
        assert_eq!(r.dy, -8);
        let (r, _) = spawn(518, 0, 18, 0, &[], |e| e.solid = true);
        assert_eq!((r.dust_type, r.dy), (47, 3)); // liquid 0: 0 - 3 = -3, so the dust is 3 pixels lower
        // Wax: type 352 with the dust 5 (Next(3) == 0 gives 5).
        assert_eq!(spawn(352, 0, 0, 0, &[0], |_| {}).0, s(SPAWN_WAX, 5));
        // 352 with another answer: plain 125.
        assert_eq!(spawn(352, 0, 0, 0, &[1], |_| {}).0, s(SPAWN_PLAIN, 125));
        // Disco 160.
        assert_eq!(spawn(160, 0, 0, 0, &[], |_| {}).0, s(SPAWN_DISCO_160, 0));
        // Palm trunk: x offset is frameY.
        let (r, _) = spawn(323, 0, 36, 0, &[], |_| {});
        assert_eq!((r.variant, r.dust_type, r.dx), (SPAWN_OFFSET_X, 215, 36));
        // Wiring dust 314: type 213, two draws Next(-2, 3), x then y.
        let (r, env) = spawn(314, 0, 0, 0, &[-1, 2], |_| {});
        assert_eq!((r.variant, r.dust_type, r.vel_x, r.vel_y), (SPAWN_314, 213, -1, 2));
        assert_eq!(env.draws, vec![(-2, 3), (-2, 3)]);
        // No light: a gem block (type 255 is 86, which is not flag2) is plain; the gem lock 426 is flag2.
        assert_eq!(spawn(255, 0, 0, 0, &[], |_| {}).0, s(SPAWN_PLAIN, 86));
        assert_eq!(spawn(426, 0, 0, 0, &[], |_| {}).0, s(SPAWN_NO_LIGHT, 90));
        assert_eq!(spawn(178, 0, 0, 0, &[], |_| {}).0, s(SPAWN_NO_LIGHT, 86));
        // 185 with a gem dust (frameY 18, frameX 36 * 20 -> 87).
        assert_eq!(spawn(185, 36 * 20, 18, 0, &[], |_| {}).0, s(SPAWN_NO_LIGHT, 87));
        // Blue: 193, and a workbench or platform with dust 4.
        assert_eq!(spawn(193, 0, 0, 0, &[], |_| {}).0, s(SPAWN_BLUE_193, 4));
        assert_eq!(spawn(18, 36 * 8, 0, 0, &[], |_| {}).0, s(SPAWN_BLUE_193, 4));
        assert_eq!(spawn(19, 0, 18 * 20, 0, &[], |_| {}).0, s(SPAWN_BLUE_193, 4));
        // Type 197.
        assert_eq!(spawn(197, 0, 0, 0, &[], |_| {}).0, s(SPAWN_BLUE_197, 4));
        // Disco torch: frameY 14 * 22 gives dust 66.
        assert_eq!(spawn(4, 0, 22 * 14, 0, &[], |_| {}).0, s(SPAWN_DISCO_TORCH, 66));
        // 139 family: num + Next(4); the draw happens in the choice. Type 454 gives 139.
        let (r, env) = spawn(454, 0, 0, 0, &[3], |_| {});
        assert_eq!((r.variant, r.dust_type), (SPAWN_PLAIN, 142));
        assert_eq!(env.draws, vec![(0, 4)]);
        // 722: slowed.
        assert_eq!(spawn(722, 0, 0, 0, &[], |_| {}).0, s(SPAWN_SLOW_722, 57));
    }

    #[test]
    fn draws_before_the_spawn_are_kept_even_when_no_dust_follows() {
        // Type 601 (a banner-like entry): Next(3) != 0 turns the dust off, but the draw is made.
        let (r, env) = spawn(601, 0, 0, 0, &[1], |_| {});
        assert_eq!(r.variant, SPAWN_NONE);
        assert_eq!(env.draws, vec![(0, 3)]);
        // Type 171 turns off on half of the draws.
        let (r, env) = spawn(171, 0, 0, 0, &[1], |_| {});
        assert_eq!((r.variant, r.dust_type), (SPAWN_NONE, -1));
        assert_eq!(env.draws.len(), 1);
        // Type 634: two draws even for a result of 36.
        let (r, env) = spawn(634, 0, 0, 0, &[4, 5], |_| {});
        assert_eq!((r.variant, r.dust_type), (SPAWN_PLAIN, 36));
        assert_eq!(env.draws, vec![(0, 10), (0, 12)]);
    }
}
