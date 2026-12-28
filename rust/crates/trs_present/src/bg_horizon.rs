//! The colours of the sky near sunrise and sunset: `NextHorizonRenderer.DrawHorizon`, `DrawSun` and `DrawSurfaceLayer`, and the
//! `BackgroundGradientDrawer`s of `SunGradients`. The lens flare (`DrawLensFlare`) is not here.

use crate::bg_draw::{BgDraw, Sheet};
use crate::bg_surface::{should_draw_surface_background, SurfaceEnv, SurfaceIds};
use trs_world::draw::color_mul;

/// `Main.HorizonPhase` and `GetVisibilities`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Horizon {
    pub phase: i32,
    pub sunset: f32,
    pub sunrise: f32,
    pub celestial: f32,
}

const SUNRISE: [&str; 4] = [
    "Images/Misc/Sunrise/Sunrise_Blue",
    "Images/Misc/Sunrise/Sunrise_Violet",
    "Images/Misc/Sunrise/Sunrise_Yellow",
    "Images/Misc/Sunrise/Sunrise_Aluminum",
];
const SUNSET: [&str; 4] = [
    "Images/Misc/Sunset/Sunset_Blue",
    "Images/Misc/Sunset/Sunset_Dark",
    "Images/Misc/Sunset/Sunset_Pink",
    "Images/Misc/Sunset/Sunset_Red",
];
const GRADIENT: &str = "Images/Misc/Sunflare/colorgradient";
const GRADIENT_DITHER: &str = "Images/Misc/Sunflare/colorgradientdither";
pub const FLARE_1: &str = "Images/Misc/Sunflare/flare1";
pub const FLARE_2: &str = "Images/Misc/Sunflare/flare2";
/// All of them, to be asked for before the first evening.
pub fn sheets() -> impl Iterator<Item = &'static str> {
    SUNRISE.into_iter().chain(SUNSET).chain([GRADIENT, GRADIENT_DITHER, FLARE_1, FLARE_2])
}
/// The first colour of each of `SunGradients.Sunrises` and `Sunsets`.
const SUNRISE_FIRST: [[u8; 4]; 4] = [[17, 35, 67, 255], [37, 42, 58, 255], [15, 18, 28, 255], [42, 85, 135, 255]];
const SUNSET_FIRST: [[u8; 4]; 4] = [[67, 80, 117, 255], [16, 15, 33, 255], [72, 48, 93, 255], [27, 24, 39, 255]];

/// `NextHorizonRenderer.GetGradientRect`.
fn gradient_rect(env: &SurfaceEnv) -> [i32; 4] {
    let lerp = (f64::from(env.screen_y / 16f32) - 40.0) / (env.world_surface - 40.0);
    let y = (((1.0 - lerp) * 400.0) as i32).max(0) - 400;
    [0, y, env.screen_width, env.screen_height + 400]
}

/// `BackgroundGradientDrawer.GetGradientRect`.
fn drawer_rect(env: &SurfaceEnv) -> [i32; 4] {
    let y = (((env.world_surface * 16.0 - f64::from(env.screen_y) - 2400.0) * f64::from(0.1f32)) as i32).max(0) - 400;
    [0, y, env.screen_width, env.screen_height + 400]
}

/// `DrawHorizon`: `front` is `bgAlphaFrontLayer`, `base` is `ColorOfSurfaceBackgroundsBase`, both of the frame before.
pub fn draw_horizon(h: &Horizon, env: &SurfaceEnv, ids: &SurfaceIds, front: &[f32; 16], base: [u8; 4], out: &mut Vec<BgDraw>) {
    if !should_draw_surface_background(env) {
        return;
    }
    let t = &ids.tree_bg_set;
    let drawers: [([u8; 3], f32, bool); 13] = [
        ([116, 191, 255], front[0], t[0].contains(&176)),
        ([157, 192, 255], front[0], t[0].contains(&179)),
        ([116, 191, 255], front[10], t[1].contains(&176)),
        ([157, 192, 255], front[10], t[1].contains(&179)),
        ([116, 191, 255], front[11], t[2].contains(&176)),
        ([157, 192, 255], front[11], t[2].contains(&179)),
        ([116, 191, 255], front[12], t[3].contains(&176)),
        ([157, 192, 255], front[12], t[3].contains(&179)),
        ([184, 211, 245], front[2], ids.desert_pure.backgrounds.contains(&248)),
        ([169, 241, 255], front[7], [263, 268, 269].iter().any(|n| ids.snow_bg.contains(n))),
        ([220, 255, 109], front[3], ids.jungle_bg.contains(&59)),
        ([141, 232, 131], front[3], ids.jungle_bg.contains(&284)),
        ([157, 192, 255], front[4], ids.ocean_bg == 283),
    ];
    for (color, weight, shown) in drawers {
        if weight > 0f32 && shown && env.background_enabled {
            let c: [u8; 3] = std::array::from_fn(|i| (f32::from(color[i]) / 255f32 * (f32::from(base[i]) / 255f32) * 255f32) as u8);
            out.push(BgDraw::rect(Sheet::Event(GRADIENT_DITHER), drawer_rect(env), color_mul([c[0], c[1], c[2], 255], weight)));
        }
    }
    let k = h.phase as usize % 4;
    for (sheets, seen) in [(SUNRISE, h.sunrise), (SUNSET, h.sunset)] {
        if seen != 0f32 {
            out.push(BgDraw::rect(Sheet::Event(sheets[k]), gradient_rect(env), color_mul([255; 4], seen)));
        }
    }
}

/// `DrawSurfaceLayer(3)`, the only layer that draws: the haze over the hills.
pub fn draw_haze(h: &Horizon, env: &SurfaceEnv, out: &mut Vec<BgDraw>) {
    if !should_draw_surface_background(env) {
        return;
    }
    let k = h.phase as usize % 4;
    for (color, seen, fx) in [(SUNRISE_FIRST[k], h.sunrise, 1), (SUNSET_FIRST[k], h.sunset, 0)] {
        if seen != 0f32 {
            let c = color_mul(color_mul(color_mul(color, 1f32), seen), 0.6f32);
            out.push(BgDraw { fx, ..BgDraw::rect(Sheet::Event(GRADIENT), gradient_rect(env), c) });
        }
    }
}

/// `DrawSun`: the glow around the sun. `flares` are the sizes of its two pictures.
pub fn draw_sun_glow(h: &Horizon, at: [f32; 2], flares: [(i32, i32); 2], out: &mut Vec<BgDraw>) {
    let (sunset, sunrise) = (h.sunset * h.celestial, h.sunrise * h.celestial);
    let white = [255, 255, 255, 0];
    let half = |c: [u8; 4]| color_mul(c, 0.5f32);
    let rise = |k: f32| half(color_mul(color_mul(white, sunrise), k));
    let glows = [
        (0, color_mul(color_mul(white, sunset), 0.75f32), 3f32),
        (0, color_mul(color_mul(white, sunset), 0.35f32), 2f32),
        (1, rise(0.7f32), 2f32),
        (1, rise(0.3f32), 1.5f32),
        (1, rise(0.2f32), 1f32),
    ];
    for (i, color, scale) in glows.into_iter().filter(|g| g.1 != [0; 4]) {
        let (w, th) = flares[i];
        let sheet = Sheet::Event([FLARE_1, FLARE_2][i]);
        out.push(BgDraw { src: None, origin: [w as f32 / 2f32, th as f32 / 2f32], ..BgDraw::sprite_scaled(sheet, at, [0; 4], color, scale) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_is_there_only_around_sunrise_and_sunset() {
        let at = |sunrise, sunset| {
            let mut out = vec![];
            draw_sun_glow(&Horizon { phase: 0, sunset, sunrise, celestial: 1.0 }, [10.0, 20.0], [(100, 100); 2], &mut out);
            out
        };
        assert!(at(0.0, 0.0).is_empty());
        assert_eq!(at(0.0, 1.0).iter().map(|d| (d.color, d.scale[0])).collect::<Vec<_>>(), [([191, 191, 191, 0], 3.0), ([89, 89, 89, 0], 2.0)]);
        assert_eq!(at(1.0, 0.0).len(), 3);
    }
}
