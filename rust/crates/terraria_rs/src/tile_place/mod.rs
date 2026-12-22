//! `WorldGen.PlaceTile` (pristine `WorldGen.cs` 59953-60906) and `WorldGen.KillTile_PlaySounds` (67079-67227), plan 72 10b-9c: the decision logic
//! of placing a single tile and of the break sound, with every `Main.rand` draw in vanilla's order. The port is statement for statement
//! (`place.rs` and `sounds.rs` are generated from the pristine text by `tools/gen-tile-place.py`, then checked by `tools/tile-place-diff.sh`).
//!
//! Everything the methods touch outside their own locals is one host operation (`PlaceEnv::call`): the tile fields (`Main.tile[x, y]` reads and
//! the setter writes, through the same managed `Tile` setters the game uses, which write the native grid when it is live), the content sets,
//! the world flags, and the managed helpers (`SquareTileFrame`, the `Place*` multi-tile helpers, `PlaceObject`, `PlaceChest`, ... `h::*`), the
//! sound engine and the dust call. Helpers run in place on the same `Main.rand`, so vanilla's draw order is exact.
#![allow(unused_variables, unused_assignments, unused_mut, unused_parens, unused_labels, clippy::all)]

pub mod ffi;
pub mod h;
pub mod place;
pub mod sounds;

/// `TileID.Count`.
pub const TILE_COUNT: i32 = 754;
/// `WallID.Count`.
pub const WALL_COUNT: i32 = 367;

/// Host operations (the first argument of `call`); `a` is the argument slice.
pub mod op {
    pub const RAND_NEXT: i32 = 1; // [max]
    pub const RAND_RANGE: i32 = 2; // [min, max]
    /// `Main.tile[x, y].<field>`: [x, y, field] with the `field` codes below.
    pub const TILE_GET: i32 = 3;
    /// Tile setter: [x, y, field, value] (fields ACTIVE 2, TYPE 1, HALF 8, SLOPE 9, FRAMEX 6, FRAMEY 7, COLOR 12).
    pub const TILE_SET: i32 = 4;
    /// `Main.tile[x, y] != null`: [x, y].
    pub const TILE_EXISTS: i32 = 5;
    /// `Main.tile[x, y] = new Tile()`: [x, y].
    pub const NEW_TILE: i32 = 6;
    /// A content set: [set id, index] (see `SETS` in the generator).
    pub const SET: i32 = 7;
    /// A world flag or value: [flag id] (1 isGeneratingOrLoadingWorld, 2 remixWorld, 3 remixWorldGen, 4 notTheBeesWorld, 5 dontStarveWorld, 6 tenthAnniversaryWorld, 7 RainbowSandAndBlackSandWalls, 8 maxTilesX, 9 maxTilesY).
    pub const FLAG: i32 = 8;
    /// `(double)j > Main.rockLayer` ([1, j]) or `> Main.worldSurface` ([2, j]).
    pub const J_GT: i32 = 9;
    /// `Main.player[plr].direction`: [plr].
    pub const PLAYER_DIR: i32 = 10;
    /// `tile.Clear(Tile | TilePaint | Slope)`: [x, y].
    pub const TILE_CLEAR: i32 = 11;
    /// `TileObjectData.GetTileData(type, style)` is non-null and its `WaterPlacement != Allowed`: [type, style].
    pub const WATER_NOT_ALLOWED: i32 = 12;
    /// `SoundEngine.PlaySound(SoundID.<name>, x, y)`: [sound id, x, y].
    pub const SOUND_STYLE: i32 = 13;
    /// `SoundEngine.PlaySound(type, x, y, style)`: [type, x, y, style].
    pub const SOUND_INT: i32 = 14;
    /// `Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 14)`: [i, j].
    pub const DUST14: i32 = 15;
    /// `Minecart.PlaceTrack(Main.tile[i, j], style)`: [i, j, style].
    pub const PLACE_TRACK: i32 = 16;
    /// `Collision.EmptyTile(i, j)`: [i, j].
    pub const EMPTY_TILE: i32 = 17;
    /// The k-th output of the last helper that has outputs: [k].
    pub const OUT: i32 = 90;
}

/// The host.
pub trait PlaceEnv {
    /// One host operation.
    fn call(&self, op: i32, a: &[i32]) -> i32;
    /// `Main.rand.Next(max)` (also `WorldGen.genRand`).
    fn rand_next(&self, max: i32) -> i32 {
        self.call(op::RAND_NEXT, &[max])
    }
    /// `Main.rand.Next(min, max)`.
    fn rand_range(&self, min: i32, max: i32) -> i32 {
        self.call(op::RAND_RANGE, &[min, max])
    }
    /// The k-th output of the last helper.
    fn out(&self, k: i32) -> i32 {
        self.call(op::OUT, &[k])
    }
}

/// `genRand.NextFromList<int>(list)`: one `Next(len)` draw.
pub fn nfl(env: &dyn PlaceEnv, list: &[i32]) -> i32 {
    let k = env.rand_next(list.len() as i32);
    list[k as usize]
}

/// `WorldGen.PlaceTile(i, j, Type, mute, forced, plr, style)`.
pub fn place_tile(env: &dyn PlaceEnv, i: i32, j: i32, ty: i32, mute: bool, forced: bool, plr: i32, style: i32) -> bool {
    place::run(env, i, j, ty, mute, forced, plr, style)
}

/// `WorldGen.KillTile_PlaySounds(i, j, fail, tileCache)`.
pub fn kill_tile_play_sounds(env: &dyn PlaceEnv, i: i32, j: i32, fail: bool, tile_type: i32, frame_x: i32) {
    sounds::run(env, i, j, fail, tile_type, frame_x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::{HashMap, VecDeque};

    #[derive(Default, Clone)]
    struct T {
        ty: i32,
        active: bool,
        wall: i32,
        liquid: i32,
        fx: i32,
        fy: i32,
    }

    #[derive(Default)]
    struct Fake {
        tiles: RefCell<HashMap<(i32, i32), T>>,
        answers: RefCell<VecDeque<i32>>,
        events: RefCell<Vec<(i32, Vec<i32>)>>,
        solid: Vec<i32>,
        empty: bool,
    }

    impl PlaceEnv for Fake {
        fn call(&self, op: i32, a: &[i32]) -> i32 {
            match op {
                op::RAND_NEXT | op::RAND_RANGE => {
                    self.events.borrow_mut().push((op, a.to_vec()));
                    self.answers.borrow_mut().pop_front().expect("draw without answer")
                }
                op::TILE_GET => {
                    let t = self.tiles.borrow().get(&(a[0], a[1])).cloned().unwrap_or_default();
                    match a[2] {
                        1 => t.ty,
                        2 | 3 => t.active as i32,
                        4 => t.wall,
                        5 => t.liquid,
                        6 => t.fx,
                        7 => t.fy,
                        _ => 0,
                    }
                }
                op::TILE_SET => {
                    let mut m = self.tiles.borrow_mut();
                    let t = m.entry((a[0], a[1])).or_default();
                    match a[2] {
                        1 => t.ty = a[3],
                        2 => t.active = a[3] != 0,
                        6 => t.fx = a[3],
                        7 => t.fy = a[3],
                        _ => {}
                    }
                    0
                }
                op::TILE_EXISTS => 1,
                op::SET => (a[0] == 1 && self.solid.contains(&a[1])) as i32,
                op::FLAG => match a[0] {
                    8 => 4200,
                    9 => 1200,
                    _ => 0,
                },
                op::EMPTY_TILE => self.empty as i32,
                op::OUT => 0,
                _ => {
                    self.events.borrow_mut().push((op, a.to_vec()));
                    0
                }
            }
        }
    }

    fn calls(f: &Fake) -> Vec<(i32, Vec<i32>)> {
        f.events.borrow().iter().filter(|(o, _)| *o >= 100 || (13..=16).contains(o)).cloned().collect()
    }

    #[test]
    fn plain_tile_sets_fields_frames_and_plays_the_sound() {
        let f = Fake { empty: true, ..Default::default() };
        assert!(place_tile(&f, 10, 20, 1, false, false, -1, 0));
        let t = f.tiles.borrow()[&(10, 20)].clone();
        assert_eq!((t.ty, t.active), (1, true));
        // the frame helper, then the generic placing sound (type 0)
        let ev = calls(&f);
        assert_eq!(ev[ev.len() - 2].0, h::SQUARE_TILE_FRAME_2);
        assert_eq!(ev[ev.len() - 1], (op::SOUND_INT, vec![0, 160, 320, 1]));
        // muted: no sound
        let f = Fake { empty: true, ..Default::default() };
        assert!(place_tile(&f, 10, 20, 1, true, false, -1, 0));
        assert!(calls(&f).iter().all(|(o, _)| *o != op::SOUND_INT));
        // out of range types and positions place nothing
        let f = Fake { empty: true, ..Default::default() };
        assert!(!place_tile(&f, 10, 20, TILE_COUNT, false, false, -1, 0));
        assert!(!place_tile(&f, -1, 20, 1, false, false, -1, 0));
        assert!(f.tiles.borrow().is_empty());
    }

    #[test]
    fn solid_tiles_need_an_empty_cell_unless_forced() {
        let f = Fake { solid: vec![1], empty: false, ..Default::default() };
        assert!(!place_tile(&f, 5, 5, 1, false, false, -1, 0));
        assert!(place_tile(&f, 5, 5, 1, false, true, -1, 0));
        // grass only goes on dirt
        let f = Fake { solid: vec![2], empty: true, ..Default::default() };
        assert!(!place_tile(&f, 5, 5, 2, false, false, -1, 0));
        f.tiles.borrow_mut().insert((5, 5), T { ty: 0, active: true, ..Default::default() });
        assert!(place_tile(&f, 5, 5, 2, false, false, -1, 0));
    }

    #[test]
    fn multi_tile_types_call_their_helper_then_frame_and_sound() {
        // 16 (an anvil) goes through Place2x1 with the style; the helper decides whether the tile is active afterwards.
        let f = Fake { empty: true, ..Default::default() };
        let r = place_tile(&f, 3, 4, 16, false, false, -1, 2);
        assert!(!r); // the fake helper does not activate the tile
        let ev = calls(&f);
        assert_eq!(ev[0], (h::PLACE2X1_4, vec![3, 4, 16, 2]));
        assert_eq!(ev[1], (h::SQUARE_TILE_FRAME_2, vec![3, 4]));
        assert_eq!(ev.len(), 2);
    }

    #[test]
    fn plants_draw_in_vanilla_order() {
        // A weed (3) in an acceptable spot: IsFitToPlaceFlowerIn (fake answer 0) stops before any draw.
        let f = Fake { empty: true, ..Default::default() };
        place_tile(&f, 3, 4, 3, false, false, -1, 0);
        assert!(f.events.borrow().iter().all(|(o, _)| *o != op::RAND_NEXT));
        // Underwater plants and trees are helpers: no draw in PlaceTile itself.
        let f = Fake { empty: true, ..Default::default() };
        place_tile(&f, 3, 4, 549, false, false, -1, 0);
        assert_eq!(calls(&f)[0], (h::PLACE_UNDERWATER_PLANT_3, vec![549, 3, 4]));
    }

    #[test]
    fn break_sounds() {
        let f = Fake::default();
        kill_tile_play_sounds(&f, 1, 2, false, 127, 0);
        assert_eq!(calls(&f), vec![(op::SOUND_STYLE, vec![3, 16, 32])]);
        // type 147 draws Next(2) to pick one of two sounds
        let f = Fake::default();
        f.answers.borrow_mut().push_back(0);
        kill_tile_play_sounds(&f, 1, 2, false, 147, 0);
        assert_eq!(f.events.borrow().len(), 2);
        assert_eq!(f.events.borrow()[0], (op::RAND_NEXT, vec![2]));
        // a plant gives the grass sound (6); a failed hit of ore the plain 21; type 13 also adds sound 13 when not failing
        let f = Fake::default();
        kill_tile_play_sounds(&f, 1, 2, false, 3, 0);
        assert_eq!(calls(&f), vec![(op::SOUND_INT, vec![6, 16, 32, 1])]);
        let f = Fake::default();
        kill_tile_play_sounds(&f, 1, 2, true, 6, 0);
        assert_eq!(calls(&f), vec![(op::SOUND_INT, vec![21, 16, 32, 1])]);
        let f = Fake::default();
        kill_tile_play_sounds(&f, 1, 2, false, 13, 0);
        assert_eq!(calls(&f), vec![(op::SOUND_INT, vec![0, 16, 32, 1]), (op::SOUND_INT, vec![13, 16, 32, 1])]);
        // nothing while the world is generating
        struct Gen;
        impl PlaceEnv for Gen {
            fn call(&self, op: i32, a: &[i32]) -> i32 {
                assert_eq!((op, a), (op::FLAG, &[1][..]));
                1
            }
        }
        kill_tile_play_sounds(&Gen, 1, 2, false, 1, 0);
    }
}
