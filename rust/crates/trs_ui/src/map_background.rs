//! The fullscreen map background (plan 70, 8f2c): `Main.DrawMapFullscreenBackground` (pristine `Main.cs` 57543-57694, static).
//!
//! The background is one full-screen rectangle behind the fullscreen map. Its texture is `TextureAssets.MapBGs[n]` (asset
//! `Images/MapBG{n + 1}`, AssetInitializer.cs 642), chosen from the local player's zones, the wall at the player's tile, the
//! screen's depth and the world surface. In the sky the tint is `ColorOfTheSkies`, doubled during a blood moon. When the
//! player's tile is outside the world (`WorldGen.InWorld(x, y, 10)`) or the tile is null, nothing is drawn.
//!
//! Client-kept UI state: none. The screen position and size are the caller's (the fullscreen view's).
//!
//! Caller inputs (per frame): the screen position and size; the player's zone flags (`BgZones`); the wall id at the player's
//! tile (`None` when the tile is outside the world or null, which draws nothing); `maxTilesX` and `maxTilesY`; `worldSurface`;
//! `bloodMoon`; `ColorOfTheSkies` (`sky_colour`). Out events: none (the draw only).
//!
//! Colour: `color *= 2f` in the blood moon uses `color_mul`, the FNA truncation of decision 98 (as the sky tint does).

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{color_mul, Assets};
use crate::map_overlay::WHITE;

/// The player's zone flags the background reads (`Player.ZoneX`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BgZones {
    pub dungeon: bool,
    pub glowshroom: bool,
    pub corrupt: bool,
    pub crimson: bool,
    pub hallow: bool,
    pub desert: bool,
    pub snow: bool,
    pub jungle: bool,
    pub rock_layer_height: bool,
    pub sky_height: bool,
    pub graveyard: bool,
}

/// The caller's world and player inputs of the background. The screen position and size are passed to the draw fn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BgIn {
    /// The wall at the player's tile: `None` when the tile is outside the world (`InWorld(x, y, 10)`) or null, which draws
    /// nothing (vanilla returns before any draw).
    pub player_wall: Option<u16>,
    pub zones: BgZones,
    /// `Main.maxTilesX` and `Main.maxTilesY`.
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    /// `Main.worldSurface` (a double in vanilla).
    pub world_surface: f64,
    /// `Main.bloodMoon`.
    pub blood_moon: bool,
    /// `Main.ColorOfTheSkies` (RGBA bytes).
    pub sky_colour: [u8; 4],
}

/// The asset name of `TextureAssets.MapBGs[index]` (AssetInitializer.cs 642: `Images\MapBG` + (index + 1)).
pub fn bg_asset(index: i32) -> String {
    format!("Images/MapBG{}", index + 1)
}

/// The texture index (`-1` when no case matches: the draw then uses `MapBGs[0]`, the default `val`) and the tint, or `None`
/// when nothing is drawn. `screen_position` is the map's screen position (`screenPosition`), `screen_width` the screen's width.
pub fn background(input: &BgIn, screen_position: [f32; 2], screen_width: i32) -> Option<(i32, [u8; 4])> {
    let wall = input.player_wall? as i32;
    let z = input.zones;
    let sx = screen_position[0];
    let sy = screen_position[1];
    let mut colour = WHITE;
    let mut num: i32 = -1;
    if sy > ((input.max_tiles_y - 232) * 16) as f32 {
        num = 2;
    } else if z.dungeon {
        num = 4;
    } else if wall == 87 {
        num = 13;
    } else if (sy as f64) > input.world_surface * 16.0 {
        num = match wall {
            86 | 108 => 15,
            180 | 184 => 16,
            178 | 183 => 17,
            62 | 263 => 18,
            _ => {
                if z.glowshroom {
                    20
                } else if z.corrupt {
                    if z.desert {
                        39
                    } else if z.snow {
                        33
                    } else {
                        22
                    }
                } else if z.crimson {
                    if z.desert {
                        40
                    } else if z.snow {
                        34
                    } else {
                        23
                    }
                } else if z.hallow {
                    if z.desert {
                        41
                    } else if z.snow {
                        35
                    } else {
                        21
                    }
                } else if z.snow {
                    3
                } else if z.jungle {
                    12
                } else if z.desert {
                    14
                } else if z.rock_layer_height {
                    31
                } else {
                    1
                }
            }
        };
    } else if z.glowshroom {
        num = 19;
    } else {
        colour = input.sky_colour;
        // `(int)((screenPosition.X + (float)(screenWidth / 2)) / 16f)`: the half width is an integer division.
        let num2 = crate::map_overlay::cs_int((sx + (screen_width / 2) as f32) / 16.0);
        if z.sky_height {
            num = 32;
        } else if z.corrupt {
            num = if z.desert { 36 } else { 5 };
        } else if z.crimson {
            num = if z.desert { 37 } else { 6 };
        } else if z.hallow {
            num = if z.desert { 38 } else { 7 };
        } else if ((sy / 16.0) as f64) < input.world_surface + 10.0 && (num2 < 380 || num2 > input.max_tiles_x - 380) {
            num = 10;
        } else if z.snow {
            num = 11;
        } else if z.jungle {
            num = 8;
        } else if z.desert {
            num = 9;
        } else if input.blood_moon {
            colour = color_mul(colour, 2.0);
            num = 25;
        } else if z.graveyard {
            num = 26;
        }
    }
    Some((num, colour))
}

/// `Main.DrawMapFullscreenBackground`: the rectangle `(0, 0, screenWidth, screenHeight)` in the chosen texture and tint.
/// Draws nothing when `background` gives `None`.
pub fn draw_map_fullscreen_background(
    batch: &mut UiBatch,
    assets: &Assets,
    input: &BgIn,
    screen_position: [f32; 2],
    screen_width: i32,
    screen_height: i32,
) -> Result<(), UiError> {
    let Some((num, colour)) = background(input, screen_position, screen_width) else {
        return Ok(());
    };
    let tex = assets.get(&bg_asset(num.max(0)));
    batch.draw_rect(tex.id, tex.size, None, [0, 0, screen_width, screen_height], colour)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::{Blend, SpriteSampler};

    const SCREENS: [(i32, i32); 3] = [(1024, 768), (1920, 1080), (2560, 1440)];

    fn assets() -> Assets {
        let mut a = Assets::new();
        for n in 1..=41 {
            a.add(&format!("Images/MapBG{n}"), 1600, 900);
        }
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    /// A surface-free fixture: the world is 8400 wide and 2400 tall, the surface at 300 tiles.
    fn input(wall: Option<u16>) -> BgIn {
        BgIn {
            player_wall: wall,
            zones: BgZones::default(),
            max_tiles_x: 8400,
            max_tiles_y: 2400,
            world_surface: 300.0,
            blood_moon: false,
            sky_colour: [100, 150, 200, 255],
        }
    }

    #[test]
    fn nothing_is_drawn_outside_the_world_or_on_a_null_tile() {
        let a = assets();
        for (sw, sh) in SCREENS {
            let mut b = begun();
            draw_map_fullscreen_background(&mut b, &a, &input(None), [0.0, 0.0], sw, sh).unwrap();
            assert!(b.sprites().is_empty());
        }
    }

    #[test]
    fn the_sky_draws_the_sky_tint_over_the_whole_screen_at_three_sizes() {
        let a = assets();
        for (sw, sh) in SCREENS {
            let mut b = begun();
            // Y 0 is above the surface (300 * 16 = 4800 px) and X 6000 is in the middle (the edge band is under 380 tiles):
            // the sky with no zone gives index -1, which draws MapBG 1 (MapBGs[0]).
            draw_map_fullscreen_background(&mut b, &a, &input(Some(0)), [6000.0, 0.0], sw, sh).unwrap();
            assert_eq!(b.sprites().len(), 1);
            let s = b.sprites()[0];
            assert_eq!(s.texture, a.get(&bg_asset(0)).id, "MapBG1 (index -1 falls back to 0)");
            assert_eq!(s.dst, [0.0, 0.0, sw as f32, sh as f32]);
            assert_eq!(s.color.map(|c| (c * 255.0).round() as u8), [100, 150, 200, 255]);
        }
    }

    #[test]
    fn the_depth_and_wall_pick_the_texture() {
        let a = assets();
        let mut b = begun();
        // Below the surface (Y 6000 px = 375 tiles), wall 62: MapBG 19 (index 18).
        draw_map_fullscreen_background(&mut b, &a, &input(Some(62)), [4000.0, 6000.0], 1024, 768).unwrap();
        assert_eq!(b.sprites()[0].texture, a.get(&bg_asset(18)).id);
        // A dungeon zone under the surface (index 4) and the bottom band (index 2) beat the wall rules.
        let mut dz = input(Some(62));
        dz.zones.dungeon = true;
        assert_eq!(background(&dz, [4000.0, 6000.0], 1024), Some((4, WHITE)));
        assert_eq!(background(&input(Some(62)), [4000.0, 2400.0 * 16.0 - 232.0 * 16.0 + 1.0], 1024), Some((2, WHITE)));
    }

    #[test]
    fn the_blood_moon_doubles_the_sky_tint_with_truncation() {
        let mut i = input(Some(0));
        i.blood_moon = true;
        i.sky_colour = [200, 100, 60, 255];
        // Sky, no zone, blood moon, X 6000 (middle): index 25 (MapBG 26) with the tint doubled and clamped to 255.
        assert_eq!(background(&i, [6000.0, 0.0], 1024), Some((25, [255, 200, 120, 255])));
        // 0.5 steps: a channel of 3 times 2 is 6; the truncation is the point of decision 98 (10 * 2 = 20 stays 20).
        i.sky_colour = [3, 10, 0, 255];
        assert_eq!(background(&i, [6000.0, 0.0], 1024), Some((25, [6, 20, 0, 255])));
    }

    #[test]
    fn the_sky_near_the_edges_is_the_beach_texture() {
        // Sky, not in a zone, the screen's left column within 380 tiles of the edge and above the surface + 10: index 10.
        let i = input(Some(0));
        // 1024 wide: half is 512 px; X 0 gives (0 + 512) / 16 = 32 tiles, below 380.
        assert_eq!(background(&i, [0.0, 0.0], 1024), Some((10, [100, 150, 200, 255])));
        // In the middle, the same height: no case, index -1.
        assert_eq!(background(&i, [6000.0, 0.0], 1024), Some((-1, [100, 150, 200, 255])));
    }
}
