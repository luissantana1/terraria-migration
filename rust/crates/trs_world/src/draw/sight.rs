//! The colours a tile's light takes before it is drawn: Dangersense, Spelunker and Biome Sight (`DrawSingleTile`, TileDrawing.cs 905-975, and
//! `DrawAnimatedTile_AdjustForVisionChangers`, 8664), and `DrawTiles_GetLightOverride` (6747). Plan 80, V-4.

use super::DrawEnv;
use crate::tables::{main, tile_sets};
use crate::{Tile, World};

/// What of the local player and the world the colours read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sight {
    /// `dangerSense`, `findTreasure`, `biomeSight`, `iceSkate`, `fireWalk` of the player who looks.
    pub danger: bool,
    pub treasure: bool,
    pub biome: bool,
    pub ice_skate: bool,
    pub fire_walk: bool,
    /// `Main.getGoodWorld`, `Main.dontStarveWorld`.
    pub good_world: bool,
    pub dont_starve: bool,
}

/// `TileDrawing.IsTileDangerous`.
pub fn is_dangerous(s: &Sight, t: &Tile) -> bool {
    let ty = t.tile_type;
    let id = ty as u32;
    if matches!(ty, 135 | 137 | 141 | 210 | 442 | 443 | 444 | 411 | 485 | 85 | 654 | 58)
        || tile_sets::BOULDERS.has(id)
        || (ty == 314 && matches!(t.frame_x, 20 | 21))
        || (s.good_world && ty == 230)
    {
        return true;
    }
    t.slope() == 0
        && !t.in_active()
        && ((tile_sets::TOUCH_DAMAGE_IMMEDIATE.get(id) > 0 && (ty != 80 || s.dont_starve))
            || matches!(ty, 481..=483 | 51 | 229)
            || (tile_sets::TOUCH_DAMAGE_HOT.has(id) && !s.fire_walk)
            || (ty == 162 && !s.ice_skate))
}

/// `Main.IsTileSpelunkable`.
pub fn is_treasure(ty: u16, fx: i32, fy: i32) -> bool {
    main::TILE_SPELUNKER.has(ty as u32) || (ty == 185 && fy == 18 && (576..=882).contains(&fx)) || (ty == 186 && (864..=1170).contains(&fx))
}

/// `Main.IsTileBiomeSightable`: the colour of the biome the tile spreads.
pub fn biome_color(env: &DrawEnv, ty: u16) -> Option<[u8; 3]> {
    let (id, remix) = (ty as u32, env.anim.remix_world);
    if tile_sets::CORRUPT_BIOME_SIGHT.has(id) || (remix && ty == 474) {
        Some([200, 100, 240])
    } else if tile_sets::CRIMSON_BIOME_SIGHT.has(id) || (remix && ty == 195) {
        Some([255, 100, 100])
    } else if tile_sets::HALLOW_BIOME_SIGHT.has(id) {
        Some([255, 160, 240])
    } else {
        None
    }
}

fn at_least(c: &mut [u8; 4], least: [u8; 3]) {
    for (v, l) in c.iter_mut().zip(least) {
        *v = (*v).max(l);
    }
}

/// The light of a tile as the player sees it; `frame` is the one `GetTileDrawData` leaves.
pub fn seen_light(env: &DrawEnv, t: &Tile, frame: [i32; 2], mut c: [u8; 4]) -> [u8; 4] {
    let s = &env.anim.sight;
    if s.danger && is_dangerous(s, t) {
        at_least(&mut c, [255, 50, 50]);
    }
    if s.treasure && is_treasure(t.tile_type, frame[0], frame[1]) {
        at_least(&mut c, [200, 170, 0]);
    }
    biome_light(env, t.tile_type, &mut c);
    c
}

pub(super) fn biome_light(env: &DrawEnv, ty: u16, c: &mut [u8; 4]) {
    if env.anim.sight.biome {
        if let Some(b) = biome_color(env, ty) {
            at_least(c, b);
        }
    }
}

/// `WorldGen.IsAlchemyPlantHarvestable(style, y)`.
pub fn is_harvestable(w: &World, env: &DrawEnv, style: i32, y: i32) -> bool {
    let a = &env.anim;
    match style {
        0 => a.day_time,
        1 => !a.day_time,
        3 => !a.day_time && (a.blood_moon || a.moon_phase == 0),
        4 => a.raining || a.cloud_alpha > 0.0,
        5 => {
            let deep = if a.remix_world { y < w.height as i32 - 350 } else { y as f64 > w.world_surface };
            (!a.raining || deep) && a.time > 40500.0
        }
        _ => false,
    }
}

/// `TileDrawing.DrawTiles_GetLightOverride`.
pub(super) fn light_override(w: &World, env: &DrawEnv, y: i32, t: &Tile, frame: [i32; 2], mut c: [u8; 4]) -> [u8; 4] {
    if t.fullbright_block() {
        return [255; 4];
    }
    let pulse = env.anim.mouse_text_color;
    match t.tile_type {
        541 | 631 => return [255; 4],
        19 if frame[1] / 18 == 48 => return [255; 4],
        83 if frame[0] / 18 == 5 && is_harvestable(w, env, 5, y) => c = [c[0], pulse, pulse, pulse / 2],
        84 if frame[0] / 18 == 6 => {
            for v in &mut c[1..3] {
                *v = (*v).max(((pulse as i32 + *v as i32 * 2) / 3) as u8);
            }
        }
        61 | 703 if frame[0] == 144 => c = [(245.0 - pulse as f32 * 1.5) as i32 as u8; 4],
        481..=483 => {
            let n = 1.0 + ((env.anim.global_time_wrapped_hourly / 1.5 * std::f32::consts::TAU) as f64).sin() as f32 * 0.15;
            c = super::color_mul(c, n);
            c[3] = 255;
        }
        _ => {}
    }
    c
}

/// `DrawMultiTile*` and the grass: `Lighting.GetColor`, the vision colours and the override.
pub(super) fn tile_light(w: &World, env: &DrawEnv, x: i32, y: i32, t: &Tile, frame: [i32; 2]) -> [u8; 4] {
    light_override(w, env, y, t, frame, seen_light(env, t, frame, env.light(x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(ty: u16) -> Tile {
        let mut t = Tile::default();
        t.set_active(true);
        t.tile_type = ty;
        t
    }

    #[test]
    fn the_potions_colour_what_they_show() {
        let mut env = DrawEnv::default();
        let dark = [10, 10, 10, 255];
        assert_eq!(seen_light(&env, &tile(7), [0, 0], dark), dark);
        env.anim.sight = Sight { danger: true, treasure: true, biome: true, ..Sight::default() };
        assert_eq!(seen_light(&env, &tile(7), [0, 0], dark), [200, 170, 10, 255]);
        assert_eq!(seen_light(&env, &tile(135), [0, 0], dark), [255, 50, 50, 255]);
        assert_eq!(seen_light(&env, &tile(23), [0, 0], dark), [200, 100, 240, 255]);
        assert_eq!(seen_light(&env, &tile(1), [0, 0], dark), dark);
        // Hot tiles, but not to somebody who walks on fire; a cactus only where it hurts.
        assert!(is_dangerous(&env.anim.sight, &tile(58)) && is_dangerous(&env.anim.sight, &tile(76)));
        env.anim.sight.fire_walk = true;
        assert!(!is_dangerous(&env.anim.sight, &tile(76)) && !is_dangerous(&env.anim.sight, &tile(80)));
    }
}
