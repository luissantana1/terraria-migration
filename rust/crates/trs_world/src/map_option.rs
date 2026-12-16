//! `GetTileBaseOption`, part 1 (`Terraria.Map.MapHelper`, pristine `Map/MapHelper.cs` 2085-2532, plan 70 part 8f3a3): the
//! option of a tile type from its frame and the scene, for the case labels 89 to 178 (and 160, 627, 628, 692, 461, 80,
//! 529, 530, 19, 15, 518, 519, 4, 572, 21, 441, 467, 468, 560, 28, 653, 27, 31, 696, 26, 695, 137, 82, 83, 84, 591,
//! 105, 133, 134, 149, 165, 693, 694, 178).
//!
//! The rest of the method (case labels 184 and on, lines 2533-3030) is part 8f3a4. Those labels are listed in
//! [`PART2_TYPES`]: for them [`get_tile_base_option`] returns `None`, so no option is made from a wrong default. A tile
//! type with no label in either part keeps the C# default of 0 (`baseOption` starts at 0 in `CreateMapTile`).
//!
//! The inputs come through [`MapEnv`]: the scene zones, the world layers (`maxTilesX`, `beachDistance`), the cactus
//! type and the biome influence (WorldGen helpers, caller inputs). The tile is the native [`Tile`].

use crate::map_colour::MapEnv;
use crate::tile::Tile;

/// The case labels of `GetTileBaseOption` that part 8f3a4 covers (lines 2533-3030): `None` until it is built.
pub const PART2_TYPES: &[i32] = &[
    184, 650, 649, 185, 186, 647, 187, 648, 227, 129, 240, 242, 440, 457, 453, 419, 428, 420, 423, 493, 548, 597,
];

/// `GetTileBaseOption(x, y, tileType, tileCache, ref baseOption)`, part 1. `None` when `tile_type` is a part 2 label.
pub fn get_tile_base_option<E: MapEnv + ?Sized>(env: &E, x: i32, y: i32, tile_type: i32, tc: &Tile) -> Option<i32> {
    if PART2_TYPES.contains(&tile_type) {
        return None;
    }
    Some(part1(env, x, y, tile_type, tc))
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
        get_tile_base_option(env, x, y, t, &tile(fx, fy)).expect("part 1 type")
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
    fn part_two_types_are_none_and_unlabelled_types_are_zero() {
        let e = Env::new();
        for t in [184, 227, 597] {
            assert_eq!(get_tile_base_option(&e, 0, 0, t, &tile(0, 0)), None, "type {t}");
        }
        // A type with no label in part 1 or part 2 keeps the default 0.
        assert_eq!(get_tile_base_option(&e, 0, 0, 3, &tile(0, 0)), Some(0));
        assert_eq!(get_tile_base_option(&e, 0, 0, 300, &tile(0, 0)), Some(0));
    }
}
