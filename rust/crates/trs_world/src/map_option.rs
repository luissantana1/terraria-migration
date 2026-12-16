//! `GetTileBaseOption`, part 1 (`Terraria.Map.MapHelper`, pristine `Map/MapHelper.cs` 2085-2532, plan 70 part 8f3a3): the
//! option of a tile type from its frame and the scene, for the case labels 89 to 178 (and 160, 627, 628, 692, 461, 80,
//! 529, 530, 19, 15, 518, 519, 4, 572, 21, 441, 467, 468, 560, 28, 653, 27, 31, 696, 26, 695, 137, 82, 83, 84, 591,
//! 105, 133, 134, 149, 165, 693, 694, 178).
//!
//! The rest of the method (case labels 184 and on, lines 2533-3030) is part 8f3a4, the `part2` functions below. Its
//! labels are listed in [`PART2_TYPES`]. A tile type with no label in either part keeps the C# default of 0
//! (`baseOption` starts at 0 in `CreateMapTile`).
//!
//! The inputs come through [`MapEnv`]: the scene zones, the world layers (`maxTilesX`, `beachDistance`), the cactus
//! type and the biome influence (WorldGen helpers, caller inputs). Part 2 reads only the tile's frame. The tile is the
//! native [`Tile`].

use crate::map_colour::MapEnv;
use crate::tile::Tile;

/// The case labels of `GetTileBaseOption` that part 8f3a4 covers (lines 2533-3030), dispatched to [`part2`].
pub const PART2_TYPES: &[i32] = &[
    184, 650, 649, 185, 186, 647, 187, 648, 227, 129, 240, 242, 440, 457, 453, 419, 428, 420, 423, 493, 548, 597,
];

/// `GetTileBaseOption(x, y, tileType, tileCache, ref baseOption)`: the option of a tile type (parts 1 and 2).
pub fn get_tile_base_option<E: MapEnv + ?Sized>(env: &E, x: i32, y: i32, tile_type: i32, tc: &Tile) -> i32 {
    if PART2_TYPES.contains(&tile_type) {
        part2(tile_type, tc)
    } else {
        part1(env, x, y, tile_type, tc)
    }
}

/// Cases 82, 83, 84 and 178: the `if`/`else` band chain over the frame X in steps of 18.
fn band_chain_x(fx: i32) -> i32 {
    if fx < 18 {
        0
    } else if fx < 36 {
        1
    } else if fx < 54 {
        2
    } else if fx < 72 {
        3
    } else if fx < 90 {
        4
    } else if fx < 108 {
        5
    } else {
        6
    }
}

/// Case 28 and 653: the frame Y bands (with the 900 to 1008 window that returns 2).
fn case28_band(fy: i32) -> i32 {
    if fy < 144 {
        0
    } else if fy < 252 {
        1
    } else if fy < 360 || (fy >= 900 && fy < 1008) {
        2
    } else if fy < 468 {
        3
    } else if fy < 576 {
        4
    } else if fy < 684 {
        5
    } else if fy < 792 {
        6
    } else if fy < 900 {
        8
    } else if fy < 1008 {
        7
    } else if fy < 1116 {
        0
    } else if fy < 1224 {
        3
    } else {
        7
    }
}

/// Cases 165, 693 and 694: the frame X bands.
fn case165_band(fx: i32) -> i32 {
    if fx < 54 {
        0
    } else if fx < 106 {
        1
    } else if fx >= 216 {
        1
    } else if fx < 162 {
        2
    } else {
        3
    }
}

/// The part 1 switch. The C# switch sets `baseOption` in every case that has a label; a type with no label keeps 0.
fn part1<E: MapEnv + ?Sized>(env: &E, x: i32, y: i32, tile_type: i32, tc: &Tile) -> i32 {
    let fx = tc.frame_x as i32;
    let fy = tc.frame_y as i32;
    match tile_type {
        89 => match fx / 54 {
            0 | 21 | 23 => 0,
            43 => 2,
            _ => 1,
        },
        160 | 627 | 628 | 692 => (x + y) % 9,
        461 => {
            let z = env.zones();
            if z.corrupt {
                1
            } else if z.crimson {
                2
            } else if z.hallow {
                3
            } else {
                0
            }
        }
        80 => {
            let c = env.cactus_type(x, y, fx, fy);
            if c.evil {
                1
            } else if c.good {
                2
            } else if c.crimson {
                3
            } else {
                0
            }
        }
        529 => {
            let num9 = y + 1;
            let b = env.biome_influence(x, x, num9, num9);
            let lay = env.layers();
            let mut num10 = b.corrupt;
            if num10 < b.crimson {
                num10 = b.crimson;
            }
            if num10 < b.hallowed {
                num10 = b.hallowed;
            }
            if b.corrupt == 0 && b.crimson == 0 && b.hallowed == 0 {
                if x < lay.beach_distance || x > lay.max_tiles_x - lay.beach_distance {
                    1
                } else {
                    0
                }
            } else if b.hallowed == num10 {
                2
            } else if b.crimson != num10 {
                4
            } else {
                3
            }
        }
        530 => {
            let num2 = y - fy % 36 / 18 + 2;
            let num3 = x - fx % 54 / 18;
            let b = env.biome_influence(num3, num3 + 3, num2, num2);
            let mut num4 = b.corrupt;
            if num4 < b.crimson {
                num4 = b.crimson;
            }
            if num4 < b.hallowed {
                num4 = b.hallowed;
            }
            if b.corrupt != 0 || b.crimson != 0 || b.hallowed != 0 {
                if b.hallowed == num4 {
                    1
                } else if b.crimson != num4 {
                    3
                } else {
                    2
                }
            } else {
                0
            }
        }
        19 => {
            if fy / 18 == 48 {
                1
            } else {
                0
            }
        }
        15 => {
            let num8 = fy / 40;
            if num8 == 1 || num8 == 20 {
                1
            } else {
                0
            }
        }
        518 | 519 => fy / 18,
        4 => {
            // C# sets 1 for frameX < 66 and then overwrites it with 0: the value is always 0. Kept as in vanilla.
            0
        }
        572 => fy / 36,
        21 | 441 => match fx / 36 {
            1 | 2 | 10 | 13 | 15 => 1,
            3 | 4 => 2,
            6 => 3,
            11 | 17 => 4,
            _ => 0,
        },
        467 | 468 => {
            let num = fx / 36;
            match num {
                0..=11 => num,
                12 | 13 | 15 | 18 => 10,
                14 | 17 => 7,
                16 => 3,
                _ => 12,
            }
        }
        560 => {
            let num = fx / 36;
            if (0..=2).contains(&num) {
                num
            } else {
                0
            }
        }
        28 | 653 => case28_band(fy),
        27 => {
            if fy < 34 {
                1
            } else {
                0
            }
        }
        31 | 696 => {
            if fx >= 36 {
                1
            } else {
                0
            }
        }
        26 | 695 => {
            if fx >= 54 {
                1
            } else {
                0
            }
        }
        137 => match fy / 18 {
            1..=4 => 1,
            5 => 2,
            _ => 0,
        },
        82 | 83 | 84 | 178 => band_chain_x(fx),
        591 => fx / 36,
        105 => {
            if (1548..=1654).contains(&fx) {
                1
            } else if (1656..=1798).contains(&fx) {
                2
            } else {
                0
            }
        }
        133 => {
            if fx < 52 {
                0
            } else {
                1
            }
        }
        134 => {
            if fx < 28 {
                0
            } else {
                1
            }
        }
        149 => y % 3,
        165 | 693 | 694 => case165_band(fx),
        _ => 0,
    }
}

/// Case 650, and case 185 when frame Y is below 18: the frame X / 18 groups.
fn case650(num: i32) -> i32 {
    if num < 6 || (28..=32).contains(&num) {
        0
    } else if num < 12 || (33..=35).contains(&num) {
        1
    } else if num < 28 {
        2
    } else if num < 48 {
        3
    } else if num < 54 {
        4
    } else if num < 72 {
        0
    } else if num == 72 {
        1
    } else if num < 78 {
        11
    } else {
        0
    }
}

/// Case 649, and case 185 when frame Y is 18 or more: the group number from frame X / 36 and frame Y / 18 - 1.
fn case649(num: i32) -> i32 {
    if num < 6 || matches!(num, 19..=24 | 33 | 38 | 39 | 40) {
        0
    } else if num < 16 {
        2
    } else if num < 19 || num == 31 || num == 32 {
        1
    } else if num < 31 {
        3
    } else if num < 38 {
        4
    } else if num < 59 {
        0
    } else if num < 62 {
        1
    } else if num < 65 {
        11
    } else {
        0
    }
}

/// Case 186 and 647: the group from frame X / 54.
fn case186(num: i32) -> i32 {
    if num < 7 {
        2
    } else if num < 22 || (33..=35).contains(&num) {
        0
    } else if num < 25 {
        1
    } else if num == 25 {
        5
    } else if num < 32 {
        3
    } else {
        0
    }
}

/// Case 187 and 648: the group from frame X / 54 plus frame Y / 36 times 36.
fn case187(num: i32) -> i32 {
    if num < 3 || (14..=16).contains(&num) {
        0
    } else if num < 6 {
        6
    } else if num < 9 {
        7
    } else if num < 14 {
        4
    } else if num < 18 {
        4
    } else if num < 23 {
        8
    } else if num < 25 {
        0
    } else if num < 29 {
        1
    } else if num < 47 {
        0
    } else if num < 50 {
        1
    } else if num < 52 {
        10
    } else if num < 55 {
        2
    } else {
        0
    }
}

/// Case 240: the group from frame X / 54 plus frame Y / 54 times 36. The `return`s of the C# switch are early exits
/// with the value set so far, which is 0 for a number with no label (the C# default of `baseOption`).
fn case240(num: i32) -> i32 {
    if (0..=11).contains(&num) || (47..=53).contains(&num) || matches!(num, 72 | 73 | 75) {
        0
    } else if !(12..=15).contains(&num) && !(18..=35).contains(&num) && !(63..=71).contains(&num) {
        match num {
            // The C# `break` of the inner switch: the value falls to the `baseOption = 1` after the block.
            74 | 76..=100 => 1,
            16 | 17 => 2,
            41..=45 => 3,
            46 => 4,
            _ => 0,
        }
    } else {
        1
    }
}

/// `GetTileBaseOption` cases 184 and on (lines 2533-3030): the option from the frame and the type, no inputs from the
/// world. `tile_type` is one of [`PART2_TYPES`].
fn part2(tile_type: i32, tc: &Tile) -> i32 {
    let fx = tc.frame_x as i32;
    let fy = tc.frame_y as i32;
    match tile_type {
        // `frameX < 22` gives 0 (and every negative frame X); the steps of 22 end at 242 (10); from 242 on, no branch.
        184 => {
            if fx < 242 {
                (fx / 22).max(0)
            } else {
                0
            }
        }
        650 => case650(fx / 18),
        649 => case649(fx / 36 + (fy / 18 - 1) * 18),
        185 => {
            if fy < 18 {
                case650(fx / 18)
            } else {
                case649(fx / 36 + (fy / 18 - 1) * 18)
            }
        }
        186 | 647 => case186(fx / 54),
        187 | 648 => case187(fx / 54 + (fy / 36) * 36),
        227 => fx / 34,
        129 => {
            if fx >= 324 {
                1
            } else {
                0
            }
        }
        240 => case240(fx / 54 + (fy / 54) * 36),
        242 => {
            if fx / 106 == 0 && (22..=24).contains(&(fy / 72)) {
                1
            } else {
                0
            }
        }
        440 => (fx / 54).min(6),
        457 => (fx / 36).min(4),
        453 => (fx / 36).min(2),
        419 => (fx / 18).min(2),
        428 => (fy / 18).min(3),
        420 => (fy / 18).min(5),
        423 => (fy / 18).min(6),
        493 => {
            if fx < 18 {
                0
            } else if fx < 36 {
                1
            } else if fx < 54 {
                2
            } else if fx < 72 {
                3
            } else if fx < 90 {
                4
            } else {
                5
            }
        }
        548 => {
            if fx / 54 < 7 {
                0
            } else {
                1
            }
        }
        597 => {
            let num = fx / 54;
            // C# `(uint)num <= 10u`: a negative number is out of range.
            if (0..=10).contains(&num) {
                num
            } else {
                0
            }
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_colour::{BiomeInfluence, Cactus, MapTables, SceneCapture, SceneZones, WorldLayers};

    /// Env for the option rules: the zones, the cactus and biome answers, and the layers are fields.
    struct Env {
        zones: SceneZones,
        cactus: Cactus,
        biome: BiomeInfluence,
        layers: WorldLayers,
        tables: MapTables,
    }

    impl Env {
        fn new() -> Self {
            Self {
                zones: SceneZones::default(),
                cactus: Cactus::default(),
                biome: BiomeInfluence::default(),
                layers: WorldLayers {
                    max_tiles_x: 4200,
                    world_surface: 1000.0,
                    rock_layer: 1500.0,
                    underworld_layer: 2000,
                    remix_world: false,
                    generating_world: false,
                    beach_distance: 380,
                    show_unbreakable_wall: false,
                },
                tables: MapTables::default(),
            }
        }
    }

    impl MapEnv for Env {
        fn tables(&self) -> &MapTables {
            &self.tables
        }
        fn layers(&self) -> WorldLayers {
            self.layers
        }
        fn zones(&self) -> SceneZones {
            self.zones
        }
        fn scene(&self) -> SceneCapture {
            SceneCapture::default()
        }
        fn map_type(&self, _x: i32, _y: i32) -> u16 {
            0
        }
        fn is_mushroom_tree(&self, _x: i32, _y: i32) -> bool {
            false
        }
        fn cactus_type(&self, _x: i32, _y: i32, _fx: i32, _fy: i32) -> Cactus {
            self.cactus
        }
        fn biome_influence(&self, _a: i32, _b: i32, _c: i32, _d: i32) -> BiomeInfluence {
            self.biome
        }
        // The default body (map_option) is the rule under test: not overridden.
    }

    fn tile(fx: i32, fy: i32) -> Tile {
        Tile { frame_x: fx as i16, frame_y: fy as i16, ..Tile::default() }
    }

    fn opt(env: &Env, x: i32, y: i32, t: i32, fx: i32, fy: i32) -> i32 {
        get_tile_base_option(env, x, y, t, &tile(fx, fy))
    }

    #[test]
    fn case_89_by_frame_x_steps_of_54() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 89, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 89, 21 * 54, 0), 0);
        assert_eq!(opt(&e, 0, 0, 89, 23 * 54, 0), 0);
        assert_eq!(opt(&e, 0, 0, 89, 43 * 54, 0), 2);
        assert_eq!(opt(&e, 0, 0, 89, 5 * 54, 0), 1);
    }

    #[test]
    fn case_160_627_628_692_use_x_plus_y_mod_nine() {
        let e = Env::new();
        for t in [160, 627, 628, 692] {
            assert_eq!(opt(&e, 4, 5, t, 0, 0), 0);
            assert_eq!(opt(&e, 3, 4, t, 0, 0), 7);
            assert_eq!(opt(&e, 9, 9, t, 0, 0), 0);
        }
    }

    #[test]
    fn case_461_by_zone_order_corrupt_crimson_hallow() {
        let mut e = Env::new();
        assert_eq!(opt(&e, 0, 0, 461, 0, 0), 0);
        e.zones = SceneZones { corrupt: false, crimson: false, hallow: true };
        assert_eq!(opt(&e, 0, 0, 461, 0, 0), 3);
        e.zones = SceneZones { corrupt: true, crimson: true, hallow: true };
        assert_eq!(opt(&e, 0, 0, 461, 0, 0), 1);
        e.zones = SceneZones { corrupt: false, crimson: true, hallow: true };
        assert_eq!(opt(&e, 0, 0, 461, 0, 0), 2);
    }

    #[test]
    fn case_80_cactus_flags_in_order() {
        let mut e = Env::new();
        e.cactus = Cactus { evil: true, good: true, crimson: true };
        assert_eq!(opt(&e, 0, 0, 80, 0, 0), 1);
        e.cactus = Cactus { evil: false, good: true, crimson: true };
        assert_eq!(opt(&e, 0, 0, 80, 0, 0), 2);
        e.cactus = Cactus { evil: false, good: false, crimson: true };
        assert_eq!(opt(&e, 0, 0, 80, 0, 0), 3);
        e.cactus = Cactus::default();
        assert_eq!(opt(&e, 0, 0, 80, 0, 0), 0);
    }

    #[test]
    fn case_529_biome_and_beach_rules() {
        let mut e = Env::new();
        // No influence: beach columns (x < 380 or x > 4200 - 380) give 1, else 0.
        assert_eq!(opt(&e, 100, 0, 529, 0, 0), 1);
        assert_eq!(opt(&e, 2000, 0, 529, 0, 0), 0);
        assert_eq!(opt(&e, 4000, 0, 529, 0, 0), 1);
        // Hallowed is the max: 2.
        e.biome = BiomeInfluence { corrupt: 3, crimson: 3, hallowed: 9 };
        assert_eq!(opt(&e, 2000, 0, 529, 0, 0), 2);
        // Corrupt is the max and crimson is not: 4.
        e.biome = BiomeInfluence { corrupt: 9, crimson: 2, hallowed: 2 };
        assert_eq!(opt(&e, 2000, 0, 529, 0, 0), 4);
        // Crimson is the max: 3.
        e.biome = BiomeInfluence { corrupt: 1, crimson: 9, hallowed: 2 };
        assert_eq!(opt(&e, 2000, 0, 529, 0, 0), 3);
    }

    #[test]
    fn case_530_biome_rules_from_the_frame_offset() {
        let mut e = Env::new();
        assert_eq!(opt(&e, 0, 0, 530, 0, 0), 0);
        e.biome = BiomeInfluence { corrupt: 0, crimson: 0, hallowed: 4 };
        assert_eq!(opt(&e, 0, 0, 530, 0, 0), 1);
        // Corrupt is the max: hallowed is not, and crimson is not: 3.
        e.biome = BiomeInfluence { corrupt: 5, crimson: 0, hallowed: 0 };
        assert_eq!(opt(&e, 0, 0, 530, 0, 0), 3);
        e.biome = BiomeInfluence { corrupt: 2, crimson: 6, hallowed: 6 };
        assert_eq!(opt(&e, 0, 0, 530, 0, 0), 1);
        // Crimson is the max: 2.
        e.biome = BiomeInfluence { corrupt: 1, crimson: 6, hallowed: 2 };
        assert_eq!(opt(&e, 0, 0, 530, 0, 0), 2);
        e.biome = BiomeInfluence { corrupt: 6, crimson: 1, hallowed: 2 };
        assert_eq!(opt(&e, 0, 0, 530, 0, 0), 3);
    }

    #[test]
    fn case_19_15_and_the_plain_divisions() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 19, 0, 48 * 18), 1);
        assert_eq!(opt(&e, 0, 0, 19, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 15, 0, 40), 1);
        assert_eq!(opt(&e, 0, 0, 15, 0, 20 * 40), 1);
        assert_eq!(opt(&e, 0, 0, 15, 0, 2 * 40), 0);
        assert_eq!(opt(&e, 0, 0, 518, 0, 36), 2);
        assert_eq!(opt(&e, 0, 0, 519, 0, 36), 2);
        assert_eq!(opt(&e, 0, 0, 572, 0, 72), 2);
    }

    #[test]
    fn case_4_is_always_zero() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 4, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 4, 10, 0), 0);
        assert_eq!(opt(&e, 0, 0, 4, 100, 0), 0);
    }

    #[test]
    fn case_21_441_frame_x_groups() {
        let e = Env::new();
        for fxg in [1, 2, 10, 13, 15] {
            assert_eq!(opt(&e, 0, 0, 21, fxg * 36, 0), 1);
        }
        assert_eq!(opt(&e, 0, 0, 441, 3 * 36, 0), 2);
        assert_eq!(opt(&e, 0, 0, 21, 6 * 36, 0), 3);
        assert_eq!(opt(&e, 0, 0, 21, 11 * 36, 0), 4);
        assert_eq!(opt(&e, 0, 0, 21, 17 * 36, 0), 4);
        assert_eq!(opt(&e, 0, 0, 21, 7 * 36, 0), 0);
    }

    #[test]
    fn case_467_468_frame_x_map() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 467, 5 * 36, 0), 5);
        assert_eq!(opt(&e, 0, 0, 468, 11 * 36, 0), 11);
        assert_eq!(opt(&e, 0, 0, 467, 12 * 36, 0), 10);
        assert_eq!(opt(&e, 0, 0, 467, 14 * 36, 0), 7);
        assert_eq!(opt(&e, 0, 0, 467, 16 * 36, 0), 3);
        assert_eq!(opt(&e, 0, 0, 467, 19 * 36, 0), 12);
    }

    #[test]
    fn case_560_small_frame_groups_else_zero() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 560, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 560, 2 * 36, 0), 2);
        assert_eq!(opt(&e, 0, 0, 560, 3 * 36, 0), 0);
    }

    #[test]
    fn case_28_frame_y_bands_including_the_900_window() {
        let e = Env::new();
        let cases = [
            (0, 0),
            (143, 0),
            (144, 1),
            (251, 1),
            (252, 2),
            (359, 2),
            (360, 3),
            (467, 3),
            (468, 4),
            (575, 4),
            (576, 5),
            (683, 5),
            (684, 6),
            (791, 6),
            (792, 8),
            (899, 8),
            (900, 2),
            (1007, 2),
            (1008, 0),
            (1115, 0),
            (1116, 3),
            (1223, 3),
            (1224, 7),
        ];
        for (fy, want) in cases {
            assert_eq!(opt(&e, 0, 0, 28, 0, fy), want, "fy {fy}");
            assert_eq!(opt(&e, 0, 0, 653, 0, fy), want, "fy {fy} (653)");
        }
    }

    #[test]
    fn case_31_26_133_134_and_27_thresholds() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 31, 35, 0), 0);
        assert_eq!(opt(&e, 0, 0, 31, 36, 0), 1);
        assert_eq!(opt(&e, 0, 0, 696, 36, 0), 1);
        assert_eq!(opt(&e, 0, 0, 26, 53, 0), 0);
        assert_eq!(opt(&e, 0, 0, 26, 54, 0), 1);
        assert_eq!(opt(&e, 0, 0, 695, 54, 0), 1);
        assert_eq!(opt(&e, 0, 0, 133, 51, 0), 0);
        assert_eq!(opt(&e, 0, 0, 133, 52, 0), 1);
        assert_eq!(opt(&e, 0, 0, 134, 27, 0), 0);
        assert_eq!(opt(&e, 0, 0, 134, 28, 0), 1);
        assert_eq!(opt(&e, 0, 0, 27, 0, 33), 1);
        assert_eq!(opt(&e, 0, 0, 27, 0, 34), 0);
    }

    #[test]
    fn case_137_and_591_frame_groups() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 137, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 137, 0, 18), 1);
        assert_eq!(opt(&e, 0, 0, 137, 0, 4 * 18), 1);
        assert_eq!(opt(&e, 0, 0, 137, 0, 5 * 18), 2);
        assert_eq!(opt(&e, 0, 0, 591, 3 * 36, 0), 3);
    }

    #[test]
    fn case_82_83_84_178_frame_x_steps_of_18() {
        let e = Env::new();
        let cases = [(0, 0), (17, 0), (18, 1), (35, 1), (36, 2), (53, 2), (54, 3), (71, 3), (72, 4), (89, 4), (90, 5), (107, 5), (108, 6)];
        for (fx, want) in cases {
            for t in [82, 83, 84, 178] {
                assert_eq!(opt(&e, 0, 0, t, fx, 0), want, "type {t} fx {fx}");
            }
        }
    }

    #[test]
    fn case_105_ranges() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 105, 1547, 0), 0);
        assert_eq!(opt(&e, 0, 0, 105, 1548, 0), 1);
        assert_eq!(opt(&e, 0, 0, 105, 1654, 0), 1);
        assert_eq!(opt(&e, 0, 0, 105, 1655, 0), 0);
        assert_eq!(opt(&e, 0, 0, 105, 1656, 0), 2);
        assert_eq!(opt(&e, 0, 0, 105, 1798, 0), 2);
        assert_eq!(opt(&e, 0, 0, 105, 1799, 0), 0);
    }

    #[test]
    fn case_149_is_y_mod_three() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 7, 149, 0, 0), 1);
        assert_eq!(opt(&e, 0, 9, 149, 0, 0), 0);
    }

    #[test]
    fn case_165_693_694_bands() {
        let e = Env::new();
        let cases = [(0, 0), (53, 0), (54, 1), (105, 1), (106, 2), (161, 2), (162, 3), (215, 3), (216, 1), (300, 1)];
        for (fx, want) in cases {
            for t in [165, 693, 694] {
                assert_eq!(opt(&e, 0, 0, t, fx, 0), want, "type {t} fx {fx}");
            }
        }
    }

    #[test]
    fn part_two_types_are_built_and_unlabelled_types_are_zero() {
        let e = Env::new();
        assert_eq!(PART2_TYPES.len(), 22);
        // A type with no label in part 1 or part 2 keeps the default 0.
        assert_eq!(opt(&e, 0, 0, 3, 216, 36), 0);
        assert_eq!(opt(&e, 0, 0, 300, 216, 36), 0);
    }

    #[test]
    fn case_184_steps_of_22_up_to_242() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 184, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 184, 21, 0), 0);
        assert_eq!(opt(&e, 0, 0, 184, 22, 0), 1);
        assert_eq!(opt(&e, 0, 0, 184, 241, 0), 10);
        assert_eq!(opt(&e, 0, 0, 184, 242, 0), 0);
        assert_eq!(opt(&e, 0, 0, 184, -5, 0), 0);
    }

    #[test]
    fn case_650_and_185_frame_x_groups_of_18() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 650, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 650, 216, 0), 2); // num 12
        assert_eq!(opt(&e, 0, 0, 650, 504, 0), 0); // num 28
        assert_eq!(opt(&e, 0, 0, 650, 594, 0), 1); // num 33
        assert_eq!(opt(&e, 0, 0, 650, 1080, 0), 0); // num 60
        assert_eq!(opt(&e, 0, 0, 650, 1296, 0), 1); // num 72
        assert_eq!(opt(&e, 0, 0, 650, 1350, 0), 11); // num 75
        assert_eq!(opt(&e, 0, 0, 650, 1440, 0), 0); // num 80
        // 185 with frame Y below 18 is the 650 chain; from 18 on it is the 649 chain.
        assert_eq!(opt(&e, 0, 0, 185, 216, 0), 2);
        assert_eq!(opt(&e, 0, 0, 185, 0, 36), 1); // 649 num 18
    }

    #[test]
    fn case_649_uses_frame_y_rows() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 649, 0, 18), 0); // num 0
        assert_eq!(opt(&e, 0, 0, 649, 0, 36), 1); // num 18
        assert_eq!(opt(&e, 0, 0, 649, 0, 54), 4); // num 36
    }

    #[test]
    fn case_186_and_647_and_187_and_648() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 186, 0, 0), 2);
        assert_eq!(opt(&e, 0, 0, 186, 54 * 25, 0), 5);
        assert_eq!(opt(&e, 0, 0, 186, 54 * 26, 0), 3);
        assert_eq!(opt(&e, 0, 0, 186, 54 * 32, 0), 0);
        assert_eq!(opt(&e, 0, 0, 647, 54 * 25, 0), 5);
        assert_eq!(opt(&e, 0, 0, 187, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 187, 54 * 6, 0), 7);
        assert_eq!(opt(&e, 0, 0, 187, 54 * 11, 36), 1); // num 47
        assert_eq!(opt(&e, 0, 0, 187, 54 * 5, 36), 0); // num 41: 29 to 46 give 0
        assert_eq!(opt(&e, 0, 0, 648, 54 * 11, 36), 1);
    }

    #[test]
    fn case_240_by_group_and_default_zero() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 240, 0, 0), 0); // num 0
        assert_eq!(opt(&e, 0, 0, 240, 13 * 54, 0), 1); // num 13: 12 to 15 are 1
        assert_eq!(opt(&e, 0, 0, 240, 16 * 54, 0), 2); // num 16
        assert_eq!(opt(&e, 0, 0, 240, 270, 54), 3); // num 41
        assert_eq!(opt(&e, 0, 0, 240, 540, 54), 4); // num 46
        assert_eq!(opt(&e, 0, 0, 240, 2052, 54), 1); // num 74
        assert_eq!(opt(&e, 0, 0, 240, 1404, 54), 0); // num 62: no label
        assert_eq!(opt(&e, 0, 0, 240, 65 * 54, 54), 0); // num 101: no label
    }

    #[test]
    fn case_242_frame_y_rows_22_to_24_in_the_first_column() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 242, 0, 22 * 72), 1);
        assert_eq!(opt(&e, 0, 0, 242, 106, 22 * 72), 0);
        assert_eq!(opt(&e, 0, 0, 242, 0, 25 * 72), 0);
    }

    #[test]
    fn case_227_129_493_548_597_and_the_min_cases() {
        let e = Env::new();
        assert_eq!(opt(&e, 0, 0, 227, 340, 0), 10);
        assert_eq!(opt(&e, 0, 0, 129, 323, 0), 0);
        assert_eq!(opt(&e, 0, 0, 129, 324, 0), 1);
        assert_eq!(opt(&e, 0, 0, 493, 0, 0), 0);
        assert_eq!(opt(&e, 0, 0, 493, 36, 0), 2);
        assert_eq!(opt(&e, 0, 0, 493, 100, 0), 5);
        assert_eq!(opt(&e, 0, 0, 548, 54 * 6, 0), 0);
        assert_eq!(opt(&e, 0, 0, 548, 54 * 7, 0), 1);
        assert_eq!(opt(&e, 0, 0, 597, 54 * 10, 0), 10);
        assert_eq!(opt(&e, 0, 0, 597, 54 * 11, 0), 0);
        assert_eq!(opt(&e, 0, 0, 440, 54 * 9, 0), 6);
        assert_eq!(opt(&e, 0, 0, 457, 36 * 10, 0), 4);
        assert_eq!(opt(&e, 0, 0, 453, 36 * 5, 0), 2);
        assert_eq!(opt(&e, 0, 0, 419, 18 * 2, 0), 2);
        assert_eq!(opt(&e, 0, 0, 428, 0, 18 * 5), 3);
        assert_eq!(opt(&e, 0, 0, 420, 0, 18 * 9), 5);
        assert_eq!(opt(&e, 0, 0, 423, 0, 18 * 6), 6);
    }
}
