//! Plan 69 (7g3 h): the hair dyes that are CPU colour delegates. Vanilla `Initializers/DyeInitializer.cs` `LoadLegacyHairdyes`
//! binds 11 `LegacyHairShaderData` entries (1977-1986 and 2863). Each one is a delegate `(player, newColor, ref lighting)`
//! that computes the hair colour from the player's state and the world's; `LegacyHairShaderData.GetColor` runs it on
//! `player.hairColor` and, when `lighting` is still set, multiplies by the light sample (`GetHairColor`, Player.cs 56679).
//! 3259 (Twilight) is a GPU pass (`dye_table`, slice c), not here.
//!
//! This module is the delegates, one function each, in vanilla's arithmetic (f32 where vanilla's operands are float, f64
//! where they are double, the byte casts truncating). The inputs are explicit ([`HairInputs`]); the caller passes only
//! snapshot values, the client's own disco value, and the two stand-ins the user decided (plan 69, "7g3 h status"):
//! - 1980 (coins): the coins in the player's inventory are not in the snapshot. The stand-in is zero coins, which the
//!   delegate's own first branch takes for any positive threshold ([`HairInputs::coins`]).
//! - 1985 (disco): `Main.DiscoR/G/B` is a client-kept clock (the open item of 7d2b). The stand-in is the client's existing
//!   disco value as the view holds it, not a new clock.
//!
//! `net_mode` is `Main.netMode`: vanilla's team colour (1982) is read only when it is not 0. The port's client runs the
//! single-player path (`netMode` 0), so the team is not read there; the team field is carried for the networked case.

use crate::player_colour::{color_from_vector3, Rgba, WHITE};

/// The legacy hair dyes, by item id.
pub const LEGACY_HAIR_ITEMS: [i32; 11] = [1977, 1978, 1979, 1980, 1981, 1982, 1983, 1984, 1985, 1986, 2863];

/// `Main.teamColor[0..6]` (Main.cs 6802-6807).
pub const TEAM_COLOURS: [Rgba; 6] = [
    WHITE,
    Rgba { r: 218, g: 59, b: 59, a: 255 },
    Rgba { r: 59, g: 218, b: 85, a: 255 },
    Rgba { r: 59, g: 149, b: 218, a: 255 },
    Rgba { r: 242, g: 221, b: 100, a: 255 },
    Rgba { r: 224, g: 100, b: 242, a: 255 },
];

/// The inputs the delegates read. Each field names its vanilla source.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HairInputs {
    /// `player.statLife`, `player.statLifeMax2` (1977).
    pub stat_life: i32,
    pub stat_life_max2: i32,
    /// `player.statMana`, `player.statManaMax2` (1978).
    pub stat_mana: i32,
    pub stat_mana_max2: i32,
    /// `Main.worldSurface`, `Main.rockLayer`, `Main.maxTilesY` (1979).
    pub world_surface: f64,
    pub rock_layer: f64,
    pub max_tiles_y: i32,
    /// `player.Center` (1979).
    pub center: [f32; 2],
    /// `player.position`, `player.width`, `player.height` (2863).
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    /// `Main.time` (the snapshot's), `Main.dayTime` (1981).
    pub time: f64,
    pub day_time: bool,
    /// `Main.netMode` and `player.team` (1982).
    pub net_mode: i32,
    pub team: i32,
    /// `player.ZoneShimmer`, `Main.waterStyle`, `player.hairDyeColor` (1983).
    pub shimmer: bool,
    pub water_style: i32,
    pub hair_dye_color: Rgba,
    /// `Main.mouseTextColor` (1983's shimmer torch: `ShimmerTorchLight.GetRGB`).
    pub mouse_text_color: i32,
    /// `Main.DiscoR`, `Main.DiscoG`, `Main.DiscoB` (1985).
    pub disco: [i32; 3],
    /// The coins of the inventory in copper (1980): `Main.inventory` types 71-74 (stand-in 0, see the module doc).
    pub coins: i64,
    /// `player.velocity` (1986).
    pub velocity: [f32; 2],
    /// `player.hairColor`, the colour every delegate starts from (`GetColor`'s `player.hairColor`).
    pub hair_color: Rgba,
}

/// What a delegate returns: the colour and whether `GetColor` still multiplies by the light (`lighting` stays true).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HairColour {
    pub colour: Rgba,
    pub lighting: bool,
}

/// `(byte)` of a float: truncation toward zero (the Rust `as` cast saturates, which matches the in-range values here).
fn b(v: f32) -> u8 {
    v as u8
}

/// The delegate of hair item `item` run on `inp`, with `light_at(x, y)` as `Lighting.GetColor` for 2863. `None` for an
/// item that is not one of the 11 legacy hair dyes.
pub fn legacy_colour(item: i32, inp: &HairInputs, light_at: &dyn Fn(i32, i32) -> Rgba) -> Option<HairColour> {
    let base = inp.hair_color;
    let lit = |colour: Rgba| HairColour { colour, lighting: true };
    Some(match item {
        1977 => {
            let r = b(inp.stat_life as f32 / inp.stat_life_max2 as f32 * 235f32 + 20f32);
            lit(Rgba { r, g: 20, b: 20, a: base.a })
        }
        1978 => {
            let f = 1f32 - inp.stat_mana as f32 / inp.stat_mana_max2 as f32;
            lit(Rgba { r: b(f * 200f32 + 50f32), g: b(f * 180f32 + 75f32), b: 255, a: base.a })
        }
        1979 => lit(depth_colour(inp, base)),
        1980 => lit(coin_colour(inp.coins, base)),
        1981 => lit(day_colour(inp.day_time, inp.time, base)),
        1982 => {
            let num = if inp.net_mode != 0 { inp.team } else { 0 };
            let colour = if (0..TEAM_COLOURS.len() as i32).contains(&num) { TEAM_COLOURS[num as usize] } else { base };
            lit(colour)
        }
        1983 => lit(shimmer_colour(inp)),
        1984 => lit(Rgba { r: 244, g: 22, b: 175, a: 255 }),
        1985 => lit(Rgba { r: inp.disco[0] as u8, g: inp.disco[1] as u8, b: inp.disco[2] as u8, a: 255 }),
        1986 => {
            let num = (inp.velocity[0].abs() + inp.velocity[1].abs()).min(10f32);
            let t = num / 10f32;
            let u = 1f32 - t;
            let h = base;
            lit(Rgba {
                r: b(75f32 * t + h.r as f32 * u),
                g: b(255f32 * t + h.g as f32 * u),
                b: b(200f32 * t + h.b as f32 * u),
                a: base.a,
            })
        }
        2863 => {
            // `lighting = false`: the delegate's own light is used, not `GetColor`'s multiply.
            let x = (inp.position[0] as f64 + inp.width as f64 * 0.5) as i32 / 16;
            let y = ((inp.position[1] as f64 + inp.height as f64 * 0.25) / 16.0) as i32;
            let c = light_at(x, y);
            HairColour {
                colour: Rgba {
                    r: ((c.r as i32 + base.r as i32) >> 1) as u8,
                    g: ((c.g as i32 + base.g as i32) >> 1) as u8,
                    b: ((c.b as i32 + base.b as i32) >> 1) as u8,
                    a: base.a,
                },
                lighting: false,
            }
        }
        _ => return None,
    })
}

/// 1979: the depth gradient of the player's centre (sky blue, the surface's green, the rock layer's grey, the underworld's red).
fn depth_colour(inp: &HairInputs, base: Rgba) -> Rgba {
    let num = (inp.world_surface * 0.45) as f32 * 16f32;
    let num2 = (inp.world_surface + inp.rock_layer) as f32 * 8f32;
    let num3 = (inp.rock_layer + inp.max_tiles_y as f64) as f32 * 8f32;
    let num4 = (inp.max_tiles_y - 150) as f32 * 16f32;
    let y = inp.center[1];
    let (r, g, bl) = if y < num {
        let n5 = y / num;
        let n6 = 1f32 - n5;
        (b(116f32 * n6 + 28f32 * n5), b(160f32 * n6 + 216f32 * n5), b(249f32 * n6 + 94f32 * n5))
    } else if y < num2 {
        let n7 = num;
        let n8 = (y - n7) / (num2 - n7);
        let n9 = 1f32 - n8;
        (b(28f32 * n9 + 151f32 * n8), b(216f32 * n9 + 107f32 * n8), b(94f32 * n9 + 75f32 * n8))
    } else if y < num3 {
        let n10 = num2;
        let n11 = (y - n10) / (num3 - n10);
        let n12 = 1f32 - n11;
        (b(151f32 * n12 + 128f32 * n11), b(107f32 * n12 + 128f32 * n11), b(75f32 * n12 + 128f32 * n11))
    } else if y < num4 {
        let n13 = num3;
        let n14 = (y - n13) / (num4 - n13);
        let n15 = 1f32 - n14;
        (b(128f32 * n15 + 255f32 * n14), b(128f32 * n15 + 50f32 * n14), b(128f32 * n15 + 15f32 * n14))
    } else {
        (255, 50, 10)
    };
    Rgba { r, g, b: bl, a: base.a }
}

/// 1980: the coin count, copper through platinum, against the thresholds 5 gold, 50 gold and 2 platinum.
fn coin_colour(coins: i64, base: Rgba) -> Rgba {
    let num = coins as f32;
    let n2 = 50_000f32; // Item.buyPrice(0, 5)
    let n3 = 500_000f32; // Item.buyPrice(0, 50)
    let n4 = 2_000_000f32; // Item.buyPrice(2)
    let c1 = Rgba { r: 226, g: 118, b: 76, a: 255 };
    let c2 = Rgba { r: 174, g: 194, b: 196, a: 255 };
    let c3 = Rgba { r: 204, g: 181, b: 72, a: 255 };
    let c4 = Rgba { r: 161, g: 172, b: 173, a: 255 };
    let mix = |p: Rgba, q: Rgba, t: f32| {
        let u = 1f32 - t;
        (b(p.r as f32 * u + q.r as f32 * t), b(p.g as f32 * u + q.g as f32 * t), b(p.b as f32 * u + q.b as f32 * t))
    };
    if num < n2 {
        let (r, g, bl) = mix(c1, c2, num / n2);
        Rgba { r, g, b: bl, a: base.a }
    } else if num < n3 {
        let (r, g, bl) = mix(c2, c3, (num - n2) / (n3 - n2));
        Rgba { r, g, b: bl, a: base.a }
    } else if num < n4 {
        let (r, g, bl) = mix(c3, c4, (num - n3) / (n4 - n3));
        Rgba { r, g, b: bl, a: base.a }
    } else {
        c4
    }
}

/// 1981: the day and night cycle of `Main.time` (the day cycle 0-27000 and 27000-54000, the night 0-16200 and 16200-32400).
fn day_colour(day: bool, time: f64, base: Rgba) -> Rgba {
    let c1 = (1f32, 142f32, 255f32);
    let c2 = (255f32, 255f32, 0f32);
    let c3 = (211f32, 45f32, 127f32);
    let c4 = (67f32, 44f32, 118f32);
    let mix = |p: (f32, f32, f32), q: (f32, f32, f32), t: f32| {
        let u = 1f32 - t;
        (b(p.0 * u + q.0 * t), b(p.1 * u + q.1 * t), b(p.2 * u + q.2 * t))
    };
    let (r, g, bl) = if day {
        if time < 27000.0 {
            mix(c1, c2, (time / 27000.0) as f32)
        } else {
            let n4 = ((time - 27000.0) / (54000.0 - 27000.0)) as f32;
            mix(c2, c3, n4)
        }
    } else if time < 16200.0 {
        mix(c3, c4, (time / 16200.0) as f32)
    } else {
        let n9 = ((time - 16200.0) / (32400.0 - 16200.0)) as f32;
        mix(c4, c1, n9)
    };
    Rgba { r, g, b: bl, a: base.a }
}

/// 1983: the water colour of the water style (not the shimmer), or the shimmer torch's colour (`TorchID.TorchColor(23)`);
/// then the hair dye colour steps one unit per update toward it.
fn shimmer_colour(inp: &HairInputs) -> Rgba {
    let color = if !inp.shimmer {
        match inp.water_style {
            2 => Rgba { r: 124, g: 118, b: 242, a: 255 },
            3 => Rgba { r: 143, g: 215, b: 29, a: 255 },
            4 => Rgba { r: 78, g: 193, b: 227, a: 255 },
            5 => Rgba { r: 189, g: 231, b: 255, a: 255 },
            6 => Rgba { r: 230, g: 219, b: 100, a: 255 },
            7 => Rgba { r: 151, g: 107, b: 75, a: 255 },
            8 => Rgba { r: 128, g: 128, b: 128, a: 255 },
            9 => Rgba { r: 200, g: 0, b: 0, a: 255 },
            10 => Rgba { r: 208, g: 80, b: 80, a: 255 },
            12 => Rgba { r: 230, g: 219, b: 100, a: 255 },
            _ => Rgba { r: 28, g: 216, b: 94, a: 255 },
        }
    } else {
        // ShimmerTorchLight.GetRGB (TorchID.cs 50-60): the cursor's colour pulse moves the two factors.
        let mut num = 0.9f32;
        let mut num2 = 0.9f32;
        num += (270 - inp.mouse_text_color) as f32 / 900f32;
        num2 += (270 - inp.mouse_text_color) as f32 / 125f32;
        num = num.clamp(0f32, 1f32);
        num2 = num2.clamp(0f32, 1f32);
        color_from_vector3([num * 0.9f32, num2 * 0.55f32, num * 1.2f32])
    };
    let mut c2 = inp.hair_dye_color;
    if c2.a == 0 {
        c2 = color;
    }
    let step = |v: u8, target: u8| -> u8 {
        if v > target {
            v - 1
        } else if v < target {
            v + 1
        } else {
            v
        }
    };
    Rgba { r: step(c2.r, color.r), g: step(c2.g, color.g), b: step(c2.b, color.b), a: c2.a }
}

/// The legacy hair dyes the client wires (plan 69, 7g3 h): the ones whose inputs the snapshot and the client hold. The
/// other four (1978 mana, 1983 water and shimmer, 1986 velocity and raw hair colour, 2863 raw hair colour and the tile
/// light) keep the snapshot's `hair_color`, which is vanilla's own value; their snapshot fields are not carried yet.
pub const WIRED_LEGACY_ITEMS: [i32; 7] = [1977, 1979, 1980, 1981, 1982, 1984, 1985];

/// The colour the client uses for a wired legacy hair dye (`GetColor` before the light step), `None` for any other item.
pub fn wired_colour(item: i32, inp: &HairInputs) -> Option<Rgba> {
    if !WIRED_LEGACY_ITEMS.contains(&item) {
        return None;
    }
    legacy_colour(item, inp, &|_, _| WHITE).map(|c| c.colour)
}

/// The colour of a hair dye the client wires, with the tile light (plan 69, 7g3 g item 2). 2863 (`Lighting.GetColor` at the
/// player's tile, the same sample `player_head`'s mounted eyelid takes through `BodyEnv::light`) is wired when `light` is
/// `Some`: `light_at` is `lighting_get_color` of the raw engine vector, which is vanilla's `Lighting.GetColor` (times 1.2,
/// times 255, clamped). The other wired items are `wired_colour`. `None` for no sample and for any other item.
pub fn lit_colour(item: i32, inp: &HairInputs, light: Option<&dyn Fn(i32, i32) -> [f32; 3]>) -> Option<Rgba> {
    if item == 2863 {
        let f = light?;
        let light_at = |x: i32, y: i32| crate::player_colour::lighting_get_color(f(x, y));
        return legacy_colour(2863, inp, &light_at).map(|c| c.colour);
    }
    wired_colour(item, inp)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_LIGHT: &dyn Fn(i32, i32) -> Rgba = &|_, _| WHITE;

    fn base() -> HairInputs {
        HairInputs { hair_color: Rgba { r: 120, g: 60, b: 30, a: 255 }, ..HairInputs::default() }
    }

    fn get(item: i32, inp: &HairInputs) -> HairColour {
        legacy_colour(item, inp, NO_LIGHT).expect("a legacy hair item")
    }

    #[test]
    fn the_eleven_items_are_the_legacy_set() {
        for item in LEGACY_HAIR_ITEMS {
            assert!(legacy_colour(item, &base(), NO_LIGHT).is_some(), "{item}");
        }
        assert!(legacy_colour(3259, &base(), NO_LIGHT).is_none(), "3259 is the GPU pass");
    }

    #[test]
    fn life_1977_is_red_by_the_life_ratio() {
        // 1977: R = (float)life / (float)lifeMax2 * 235 + 20, G = B = 20.
        let inp = HairInputs { stat_life: 250, stat_life_max2: 500, ..base() };
        let c = get(1977, &inp).colour;
        // 250/500 * 235 + 20 = 137.5 -> 137.
        assert_eq!(c, Rgba { r: 137, g: 20, b: 20, a: 255 });
        let full = HairInputs { stat_life: 500, stat_life_max2: 500, ..base() };
        assert_eq!(get(1977, &full).colour.r, 255);
    }

    #[test]
    fn mana_1978_is_blue_by_the_missing_mana() {
        // 1978: f = 1 - mana/maxMana; R = f*200+50, G = f*180+75, B = 255.
        let inp = HairInputs { stat_mana: 100, stat_mana_max2: 200, ..base() };
        assert_eq!(get(1978, &inp).colour, Rgba { r: 150, g: 165, b: 255, a: 255 });
    }

    #[test]
    fn depth_1979_bands_follow_the_centre() {
        // worldSurface 100, rockLayer 200, maxTilesY 300: num = 45*16 = 720, num2 = 300*8 = 2400,
        // num3 = 500*8 = 4000, num4 = 150*16 = 2400 (equal to num2: the underworld band is empty below 2400).
        let mut inp = HairInputs { world_surface: 100.0, rock_layer: 200.0, max_tiles_y: 300, ..base() };
        inp.center = [0.0, 360.0]; // half of num: n5 = 0.5 -> R = 116*0.5 + 28*0.5 = 72
        assert_eq!(get(1979, &inp).colour, Rgba { r: 72, g: 188, b: 171, a: 255 });
        inp.center = [0.0, 0.0]; // top: R = 116, G = 160, B = 249
        assert_eq!(get(1979, &inp).colour, Rgba { r: 116, g: 160, b: 249, a: 255 });
        inp.center = [0.0, 3000.0]; // between num3 (4000) and num4: not here; 3000 is in band 3 (2400..4000)
        let c = get(1979, &inp).colour;
        // n11 = (3000-2400)/(4000-2400) = 0.375: R = 151*0.625 + 128*0.375 = 142.4375 -> 142.
        assert_eq!(c.r, 142);
        inp.center = [0.0, 5000.0]; // past num4 (the underworld): fixed red
        assert_eq!(get(1979, &inp).colour, Rgba { r: 255, g: 50, b: 10, a: 255 });
    }

    #[test]
    fn coins_1980_with_zero_coins_is_the_first_colour() {
        // The stand-in: zero coins take the first branch with n5 = 0, so the colour is (226, 118, 76).
        let inp = HairInputs { coins: 0, ..base() };
        assert_eq!(get(1980, &inp).colour, Rgba { r: 226, g: 118, b: 76, a: 255 });
        // Above 2 platinum the fourth branch is colour four (161, 172, 173).
        let rich = HairInputs { coins: 3_000_000, ..base() };
        assert_eq!(get(1980, &rich).colour, Rgba { r: 161, g: 172, b: 173, a: 255 });
        // 1 gold (10000 copper): n5 = 10000/50000 = 0.2: R = 226*0.8 + 174*0.2 = 215.6 -> 215.
        let one_gold = HairInputs { coins: 10_000, ..base() };
        assert_eq!(get(1980, &one_gold).colour.r, 215);
    }

    #[test]
    fn day_1981_at_noon_is_the_first_day_colour() {
        // Day, time 0: c1 = (1, 142, 255).
        let inp = HairInputs { day_time: true, time: 0.0, ..base() };
        assert_eq!(get(1981, &inp).colour, Rgba { r: 1, g: 142, b: 255, a: 255 });
        // Day, time 27000: c2 = (255, 255, 0).
        let dusk = HairInputs { day_time: true, time: 27000.0, ..base() };
        assert_eq!(get(1981, &dusk).colour, Rgba { r: 255, g: 255, b: 0, a: 255 });
        // Night, time 16200: the second night branch starts at c4 (67, 44, 118).
        let night = HairInputs { day_time: false, time: 16200.0, ..base() };
        assert_eq!(get(1981, &night).colour, Rgba { r: 67, g: 44, b: 118, a: 255 });
    }

    #[test]
    fn team_1982_is_white_on_the_single_player_path() {
        // netMode 0: the team is not read, teamColor[0] is white.
        let inp = HairInputs { net_mode: 0, team: 3, ..base() };
        assert_eq!(get(1982, &inp).colour, WHITE);
        // netMode 1 with team 3: teamColor[3].
        let net = HairInputs { net_mode: 1, team: 3, ..base() };
        assert_eq!(get(1982, &net).colour, TEAM_COLOURS[3]);
        let none = HairInputs { net_mode: 1, team: 9, ..base() };
        assert_eq!(get(1982, &none).colour, base().hair_color, "a team out of range keeps newColor");
    }

    #[test]
    fn water_1983_steps_the_dye_toward_the_style_colour() {
        // Water style 2 (124, 118, 242); the dye (0,0,0,0) takes the colour itself at once.
        let inp = HairInputs { water_style: 2, hair_dye_color: Rgba::default(), ..base() };
        assert_eq!(get(1983, &inp).colour, Rgba { r: 124, g: 118, b: 242, a: 255 });
        // A dye at (100, 200, 0, 255) steps one unit toward (124, 118, 242).
        let stepping = HairInputs { water_style: 2, hair_dye_color: Rgba { r: 100, g: 200, b: 0, a: 255 }, ..base() };
        assert_eq!(get(1983, &stepping).colour, Rgba { r: 101, g: 199, b: 1, a: 255 });
    }

    #[test]
    fn pink_1984_and_disco_1985() {
        assert_eq!(get(1984, &base()).colour, Rgba { r: 244, g: 22, b: 175, a: 255 });
        let inp = HairInputs { disco: [255, 0, 0], ..base() };
        assert_eq!(get(1985, &inp).colour, Rgba { r: 255, g: 0, b: 0, a: 255 });
        let zero = HairInputs { disco: [0, 0, 0], ..base() };
        assert_eq!(get(1985, &zero).colour, Rgba { r: 0, g: 0, b: 0, a: 255 });
    }

    #[test]
    fn speed_1986_mixes_toward_green_by_the_speed() {
        // |vx| + |vy| = 5 -> t = 0.5: R = 75*0.5 + 120*0.5 = 97.5 -> 97; G = 127.5 + 30 = 157.5 -> 157; B = 100 + 15 = 115.
        let inp = HairInputs { velocity: [3.0, -2.0], ..base() };
        let c = get(1986, &inp);
        assert_eq!(c.colour, Rgba { r: 97, g: 157, b: 115, a: 255 });
        // At 10 or more the speed is capped: t = 1, the colour is (75, 255, 200).
        let fast = HairInputs { velocity: [30.0, 0.0], ..base() };
        assert_eq!(get(1986, &fast).colour, Rgba { r: 75, g: 255, b: 200, a: 255 });
    }

    #[test]
    fn light_2863_averages_with_the_tile_light_and_turns_the_lighting_off() {
        let inp = HairInputs { position: [160.0, 320.0], width: 20, height: 40, ..base() };
        // x = (int)(160 + 10) / 16 = 10; y = (int)((320 + 10) / 16) = 20.
        let light = |x: i32, y: i32| if (x, y) == (10, 20) { Rgba { r: 200, g: 100, b: 50, a: 255 } } else { WHITE };
        let c = legacy_colour(2863, &inp, &light).expect("2863");
        assert!(!c.lighting);
        assert_eq!(c.colour, Rgba { r: 160, g: 80, b: 40, a: 255 });
    }

    #[test]
    fn the_team_table_is_vanilla_main_cs() {
        assert_eq!(TEAM_COLOURS[1], Rgba { r: 218, g: 59, b: 59, a: 255 });
        assert_eq!(TEAM_COLOURS[5], Rgba { r: 224, g: 100, b: 242, a: 255 });
    }
}
