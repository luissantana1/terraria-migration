//! Plan 69 (7f2): the world's background ids, from the world file's `setBG` bytes. Vanilla's `WorldGen.setBG(bg, style)`
//! (WorldGen.cs 7176-7600) and `SetForestBGSet` (7600-7720) set the `Main` arrays the background reads: the forest sets
//! (`treeMntBGSet1..4`, `treeBGSet1..4`), the surface sheets (`snowMntBG`, `snowBG`, `corruptBG`, `crimsonBG`, `hallowBG`,
//! `jungleBG`, `mushroomBG`, `oceanBG`, `underworldBG`) and `Main.desertBackgroundSet`, with the style scalars
//! `WorldGen.treeBG1..4`, `desertBG`, `jungleBG`, ... `WorldFile.LoadWorldFlags` calls `setBG(0..12, style)` for the bytes
//! the file holds, in the file's order (`WorldFile.cs` 2160-2167, 2313-2337, 3660).
//!
//! Each case is ported literally from the table (the same numbers, the same `-1` for "no sheet"). The defaults of the
//! `Main` arrays before the first call are zeros, and `desertBackgroundSet` starts cleared (`-1` everywhere); `cloudBG`
//! is not set by `setBG`: it is `Main.cloudBG = { 112, 113 }` (Main.cs 630), and `Main.background` is 0 (Main.cs 49362).

use crate::bg_surface::{DesertVariant, SurfaceIds};
use crate::bg_state::DesertSets;

/// `Main.cloudBG` (Main.cs 630): not a world value.
pub const CLOUD_BG: [i32; 2] = [112, 113];

/// The world's background ids, as `setBG` leaves them. Field names follow the vanilla statics; the `*_style` fields
/// are the `WorldGen` scalars (the style numbers) and the others are the `Main` arrays and ids.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldBgIds {
    /// `WorldGen.treeBG1`, `treeBG2`, `treeBG3`, `treeBG4`: the styles of bg 0, 10, 11, 12.
    pub tree_bg: [i32; 4],
    /// `Main.treeMntBGSet1..4` (the mountain sheets of each forest, animated by the state).
    pub tree_mnt_bg_set: [[i32; 2]; 4],
    /// `Main.treeBGSet1..4` (the tree sheets of each forest).
    pub tree_bg_set: [[i32; 3]; 4],
    pub snow_mnt_bg: [i32; 2],
    pub snow_bg: [i32; 3],
    pub corrupt_bg: [i32; 3],
    pub crimson_bg: [i32; 3],
    pub hallow_bg: [i32; 3],
    pub jungle_bg: [i32; 3],
    pub mushroom_bg: [i32; 3],
    pub underworld_bg: [i32; 5],
    /// `Main.oceanBG` (a sheet, not a triple).
    pub ocean_bg: i32,
    /// `Main.desertBackgroundSet`: Pure, Corrupt, Hallow, Crimson, in that order here.
    pub desert: [DesertVariant; 4],
    /// `WorldGen.desertBG`, `crimsonBG`, `hallowBG`, `corruptBG`, `jungleBG`, `snowBG`, `mushroomBG`, `oceanBG`,
    /// `underworldBG`: the styles last set by `setBG`.
    pub desert_style: i32,
    pub crimson_style: i32,
    pub hallow_style: i32,
    pub corrupt_style: i32,
    pub jungle_style: i32,
    pub snow_style: i32,
    pub mushroom_style: i32,
    pub ocean_style: i32,
    pub underworld_style: i32,
}

const CLEARED: DesertVariant = DesertVariant { backgrounds: [-1, -1, -1], has_any: false };

impl Default for WorldBgIds {
    fn default() -> Self {
        WorldBgIds {
            tree_bg: [0; 4],
            tree_mnt_bg_set: [[0; 2]; 4],
            tree_bg_set: [[0; 3]; 4],
            snow_mnt_bg: [0; 2],
            snow_bg: [0; 3],
            corrupt_bg: [0; 3],
            crimson_bg: [0; 3],
            hallow_bg: [0; 3],
            jungle_bg: [0; 3],
            mushroom_bg: [0; 3],
            underworld_bg: [0; 5],
            ocean_bg: 0,
            desert: [CLEARED; 4],
            desert_style: 0,
            crimson_style: 0,
            hallow_style: 0,
            corrupt_style: 0,
            jungle_style: 0,
            snow_style: 0,
            mushroom_style: 0,
            ocean_style: 0,
            underworld_style: 0,
        }
    }
}

/// `BackgroundVariant.HasAny`: the first two sheets, else the third.
fn has_any(b: [i32; 3]) -> bool {
    if b[0] == -1 && b[1] == -1 {
        return b[2] != -1;
    }
    true
}

fn variant(far: i32, middle: i32, near: i32) -> DesertVariant {
    let backgrounds = [far, middle, near];
    DesertVariant { backgrounds, has_any: has_any(backgrounds) }
}

/// `SetForestBGSet` (WorldGen.cs 7600-7720): the mountain sheets start at 7 and 8; the case sets the mountain and the
/// tree sheets; the default is the tree sheets 9, 10, 11.
fn forest_bg_set(style: i32, mountain: &mut [i32; 2], tree: &mut [i32; 3]) {
    mountain[0] = 7;
    mountain[1] = 8;
    let (m, t): (Option<[i32; 2]>, [i32; 3]) = match style {
        1 => (None, [50, 51, 52]),
        2 => (None, [53, 54, 55]),
        3 => (Some([7, 90]), [91, -1, 92]),
        31 => (Some([7, 90]), [91, -1, 11]),
        4 => (Some([93, 94]), [-1, -1, -1]),
        5 => (Some([93, 94]), [-1, -1, 55]),
        51 => (Some([93, 94]), [-1, -1, 11]),
        6 => (Some([171, 172]), [173, -1, -1]),
        7 => (Some([176, 177]), [178, -1, -1]),
        71 => (Some([176, 177]), [178, -1, 11]),
        72 => (Some([176, 177]), [178, -1, 52]),
        73 => (Some([176, 177]), [178, -1, 55]),
        8 => (Some([179, 180]), [184, -1, -1]),
        9 => (Some([277, 278]), [279, -1, -1]),
        10 => (Some([280, 281]), [282, -1, -1]),
        // Cases 11-13 set only the second mountain sheet (`mountainSet[1]`), and 13 sets it to -1.
        11 => (Some([7, 331]), [330, 329, 328]),
        12 => (Some([7, 336]), [335, 334, 333]),
        13 => (Some([7, -1]), [343, 342, 341]),
        _ => (None, [9, 10, 11]),
    };
    // The cases that set the mountain sheets write both entries (or only entry 1, where entry 0 is the 7 set above).
    if let Some(m) = m {
        mountain[0] = m[0];
        mountain[1] = m[1];
    }
    *tree = t;
}

impl WorldBgIds {
    /// The ids the file's `setBG` bytes give, applied in the file's order (bg 0 to 12).
    pub fn from_set_bg(set_bg: &[u8; 13]) -> Self {
        let mut ids = WorldBgIds::default();
        for (bg, &style) in set_bg.iter().enumerate() {
            ids.set_bg(bg as i32, i32::from(style));
        }
        ids
    }

    /// `WorldGen.setBG(bg, style)`.
    pub fn set_bg(&mut self, bg: i32, style: i32) {
        match bg {
            0 | 10 | 11 | 12 => {
                let i = match bg {
                    0 => 0,
                    10 => 1,
                    11 => 2,
                    _ => 3,
                };
                self.tree_bg[i] = style;
                let (mut mnt, mut tree) = (self.tree_mnt_bg_set[i], self.tree_bg_set[i]);
                forest_bg_set(style, &mut mnt, &mut tree);
                self.tree_mnt_bg_set[i] = mnt;
                self.tree_bg_set[i] = tree;
            }
            1 => {
                self.corrupt_style = style;
                self.corrupt_bg = match style {
                    1 => [56, 57, 58],
                    2 => [211, 212, 213],
                    3 => [225, 226, 227],
                    4 => [240, 241, 242],
                    51 => [324, 323, 322],
                    52 => [324, 226, 322],
                    _ => [12, 13, 14],
                };
            }
            2 => {
                self.jungle_style = style;
                self.jungle_bg = match style {
                    1 => [59, 60, 61],
                    2 => [222, 223, 224],
                    3 => [237, 238, 239],
                    4 => [284, 285, 286],
                    5 => [271, 272, 273],
                    6 => [302, 301, 300],
                    _ => [15, 16, 17],
                };
            }
            3 => {
                self.snow_style = style;
                // Set before the switch: the mountain sheets 35 and 36 unless the case changes them.
                self.snow_mnt_bg = [35, 36];
                let (mnt, snow): (Option<[i32; 2]>, [i32; 3]) = match style {
                    1 => (None, [97, 96, 95]),
                    2 => (Some([98, 99]), [-1, -1, -1]),
                    21 => (Some([98, 99]), [95, 96, 97]),
                    22 => (Some([98, 99]), [37, 38, 39]),
                    3 => (Some([98, 100]), [-1, -1, -1]),
                    31 => (Some([98, 100]), [95, 96, 97]),
                    32 => (Some([98, 100]), [37, 38, 39]),
                    4 => (Some([98, 101]), [-1, -1, -1]),
                    41 => (Some([98, 101]), [95, 96, 97]),
                    42 => (Some([98, 101]), [37, 38, 39]),
                    5 => (Some([-1, -1]), [258, 259, 260]),
                    6 => (Some([-1, -1]), [263, 264, 265]),
                    7 => (Some([269, 270]), [267, 266, 268]),
                    // Case 8 sets only the snow sheets, and the third is -1.
                    8 => (None, [299, 298, -1]),
                    _ => (None, [37, 38, 39]),
                };
                if let Some(m) = mnt {
                    self.snow_mnt_bg = m;
                }
                self.snow_bg = snow;
            }
            4 => {
                self.hallow_style = style;
                self.hallow_bg = match style {
                    1 => [102, 103, 104],
                    2 => [219, 220, 221],
                    3 => [243, 244, 245],
                    4 => [-1, 261, 262],
                    5 => [327, 326, 325],
                    _ => [29, 30, 31],
                };
            }
            5 => {
                self.crimson_style = style;
                self.crimson_bg = match style {
                    1 => [105, 106, 107],
                    2 => [174, -1, 175],
                    3 => [214, 215, 216],
                    4 => [-1, 229, 230],
                    5 => [255, 256, 257],
                    6 => [339, 338, 337],
                    _ => [43, 44, 45],
                };
            }
            6 => {
                self.desert_style = style;
                // `Clear()` first, then the variants the case names.
                self.desert = [CLEARED; 4];
                match style {
                    51 => {
                        self.desert[0] = variant(306, 303, -1);
                        self.desert[1] = variant(310, 307, -1);
                        self.desert[2] = variant(314, 311, -1);
                        self.desert[3] = variant(318, 315, -1);
                    }
                    52 => {
                        self.desert[0] = variant(306, 304, -1);
                        self.desert[1] = variant(310, 308, -1);
                        self.desert[2] = variant(314, 312, -1);
                        self.desert[3] = variant(318, 316, -1);
                    }
                    53 => {
                        self.desert[0] = variant(306, 305, -1);
                        self.desert[1] = variant(310, 309, -1);
                        self.desert[2] = variant(314, 313, -1);
                        self.desert[3] = variant(318, 317, -1);
                    }
                    _ => {
                        let pure = match style {
                            1 => [108, 109, -1],
                            2 => [207, 208, -1],
                            3 => [217, 218, -1],
                            4 => [248, 249, 250],
                            _ => [21, 20, -1],
                        };
                        self.desert[0] = variant(pure[0], pure[1], pure[2]);
                    }
                }
            }
            7 => {
                self.ocean_style = style;
                self.ocean_bg = match style {
                    1 => 110,
                    2 => 111,
                    3 => 209,
                    4 => 210,
                    5 => 283,
                    6 => 332,
                    7 => 340,
                    _ => 28,
                };
            }
            8 => {
                self.mushroom_style = style;
                self.mushroom_bg = match style {
                    1 => [231, 232, 233],
                    2 => [234, 235, 236],
                    3 => [287, 288, 289],
                    4 => [321, 320, 319],
                    _ => [46, 47, 48],
                };
            }
            9 => {
                self.underworld_style = style;
                self.underworld_bg = match style {
                    1 => [5, 6, 7, 8, 9],
                    2 => [10, 11, 12, 13, 9],
                    _ => [0, 1, 2, 3, 4],
                };
            }
            _ => {}
        }
    }

    /// The `WorldGen` scalars and the sets the background state reads (`bg_state::BgWorld`'s world fields).
    pub fn desert_sets(&self) -> DesertSets {
        DesertSets {
            pure: self.desert[0].has_any,
            corrupt: self.desert[1].has_any,
            hallow: self.desert[2].has_any,
            crimson: self.desert[3].has_any,
        }
    }

    /// The ids the surface draw reads (`bg_surface::SurfaceIds`), with the constant `cloudBG` and `Main.background`.
    pub fn surface_ids(&self) -> SurfaceIds {
        SurfaceIds {
            tree_bg_set: self.tree_bg_set,
            cloud_bg: CLOUD_BG,
            snow_mnt_bg: self.snow_mnt_bg,
            ocean_bg: self.ocean_bg,
            background: 0,
            mushroom_bg: self.mushroom_bg,
            corrupt_bg: self.corrupt_bg,
            crimson_bg: self.crimson_bg,
            hallow_bg: self.hallow_bg,
            snow_bg: self.snow_bg,
            jungle_bg: self.jungle_bg,
            desert_pure: self.desert[0],
            desert_corrupt: self.desert[1],
            desert_hallow: self.desert[2],
            desert_crimson: self.desert[3],
            world_desert_bg: self.desert_style,
            world_crimson_bg: self.crimson_style,
            world_hallow_bg: self.hallow_style,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The forest default (style 0) is the tree sheets 9, 10, 11 with the mountain 7, 8: the values the vanilla probe
    /// records for every state (`[bg-surface]` `treeBGSet1=9,10,11`, `[bg-state]` `treeMntBGSet1=7,8`).
    #[test]
    fn forest_style_zero_is_the_probe_value() {
        let ids = WorldBgIds::from_set_bg(&[0; 13]);
        assert_eq!(ids.tree_bg_set, [[9, 10, 11]; 4]);
        assert_eq!(ids.tree_mnt_bg_set, [[7, 8]; 4]);
        assert_eq!(ids.tree_bg, [0; 4]);
    }

    #[test]
    fn forest_cases_set_their_sheets() {
        let mut ids = WorldBgIds::default();
        ids.set_bg(0, 3);
        assert_eq!(ids.tree_mnt_bg_set[0], [7, 90]);
        assert_eq!(ids.tree_bg_set[0], [91, -1, 92]);
        ids.set_bg(11, 13);
        assert_eq!(ids.tree_mnt_bg_set[2], [7, -1]);
        assert_eq!(ids.tree_bg_set[2], [343, 342, 341]);
        assert_eq!(ids.tree_bg[2], 13);
    }

    #[test]
    fn surface_cases_match_the_table() {
        let mut ids = WorldBgIds::default();
        ids.set_bg(1, 52);
        assert_eq!(ids.corrupt_bg, [324, 226, 322]);
        ids.set_bg(2, 6);
        assert_eq!(ids.jungle_bg, [302, 301, 300]);
        ids.set_bg(3, 2);
        assert_eq!((ids.snow_mnt_bg, ids.snow_bg), ([98, 99], [-1, -1, -1]));
        // Case 8 leaves the mountain at the 35, 36 that `setBG` sets before its switch.
        ids.set_bg(3, 8);
        assert_eq!((ids.snow_mnt_bg, ids.snow_bg), ([35, 36], [299, 298, -1]));
        ids.set_bg(4, 4);
        assert_eq!(ids.hallow_bg, [-1, 261, 262]);
        ids.set_bg(7, 7);
        assert_eq!(ids.ocean_bg, 340);
        ids.set_bg(9, 2);
        assert_eq!(ids.underworld_bg, [10, 11, 12, 13, 9]);
    }

    #[test]
    fn desert_variants_follow_clear_and_has_any() {
        let mut ids = WorldBgIds::default();
        ids.set_bg(6, 0);
        assert!(ids.desert[0].has_any);
        assert_eq!(ids.desert[0].backgrounds, [21, 20, -1]);
        assert!(!ids.desert[1].has_any && !ids.desert[2].has_any && !ids.desert[3].has_any);
        ids.set_bg(6, 4);
        assert_eq!(ids.desert[0].backgrounds, [248, 249, 250]);
        ids.set_bg(6, 51);
        assert_eq!(ids.desert_sets(), DesertSets { pure: true, corrupt: true, hallow: true, crimson: true });
        assert_eq!(ids.desert[3].backgrounds, [318, 315, -1]);
    }

    #[test]
    fn surface_ids_carry_the_constants() {
        let s = WorldBgIds::default().surface_ids();
        assert_eq!(s.cloud_bg, [112, 113]);
        assert_eq!(s.background, 0);
    }
}
