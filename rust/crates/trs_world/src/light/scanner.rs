//! `Terraria.Graphics.Light.TileLightScanner`: per cell, the mask and the emitted light. The wall and tile light
//! switches are in `tile_light.rs`.

use super::map::{LightMap, Mask};
use super::tile_light::{apply_tile_light, apply_wall_light};
use super::{FastRandom, LightEnv};
use crate::draw::DrawEnv;
use crate::tables::{main, tile_sets};
use crate::{Tile, World};

/// The scanner's flicker stream (vanilla seeds it at random; tests and the check seed it).
#[derive(Clone, Debug)]
pub struct Scanner {
    pub random: FastRandom,
}

impl Scanner {
    pub fn new(seed: u64) -> Self {
        Self { random: FastRandom::new(seed) }
    }

    /// `Update`: advances the flicker stream once per scan.
    pub fn update(&mut self) {
        self.random.advance();
    }

    /// `ExportTo(area, map, options)`: the mask and light of every cell of `area` (tile coordinates, ends exclusive)
    /// into `map` (already sized to the area).
    #[allow(clippy::too_many_arguments)]
    pub fn export_to(&self, w: &World, env: &DrawEnv, le: &LightEnv, x0: i32, y0: i32, width: i32, height: i32, map: &mut LightMap) {
        for i in x0..x0 + width {
            for j in y0..y0 + height {
                let (mx, my) = ((i - x0) as usize, (j - y0) as usize);
                let idx = map.index(mx, my);
                if !w.in_bounds(i - 1, j - 1) || !w.in_bounds(i + 1, j + 1) {
                    // IsTileNullOrTouchingNull: outside InWorld(x, y, 1).
                    map.mask[idx] = Mask::None;
                    map.colors[idx] = [0.0; 3];
                } else {
                    map.mask[idx] = tile_mask(w.tile(i, j), le);
                    map.colors[idx] = self.tile_light(w, env, le, i, j);
                }
            }
        }
    }

    /// `GetTileLight(x, y, out color)`.
    pub fn tile_light(&self, w: &World, env: &DrawEnv, le: &LightEnv, x: i32, y: i32) -> [f32; 3] {
        let mut c = [0.0f32; 3];
        let tile = *w.tile(x, y);
        let mut rng = self.random.with_modifier_xy(x, y);
        if y <= w.world_surface as i32 {
            surface_light(w, env, le, &tile, x, y, &mut c);
        } else if y > w.height as i32 - 200 {
            hell_light(w, env, le, &tile, x, y, &mut c);
        }
        apply_wall_light(w, env, le, &tile, x, y, &mut rng, &mut c);
        if tile.active() {
            let own = if w.own.is_empty() { None } else { (w.look(x, y).0 as usize).checked_sub(crate::tables::VANILLA_TILE_COUNT as usize) };
            match own.and_then(|n| w.own_lights.get(n).copied().flatten()) {
                Some(_) if own.and_then(|n| w.own_looks.get(n)).is_some_and(|l| l.0 > 0 && i32::from(tile.frame_x) >= l.0) => {}
                Some(l) => (0..3).for_each(|i| c[i] = c[i].max(l[i])),
                None => apply_tile_light(w, env, le, &tile, x, y, &mut rng, &mut c),
            }
        }
        liquid_light(env, &tile, &mut c);
        c
    }
}

/// `LightIsBlocked`.
fn light_is_blocked(t: &Tile, le: &LightEnv) -> bool {
    if t.active() && main::TILE_BLOCK_LIGHT.has(t.tile_type as u32) {
        if t.invisible_block() {
            return le.draw_invisible_walls;
        }
        return true;
    }
    false
}

/// `GetTileMask`.
pub fn tile_mask(t: &Tile, le: &LightEnv) -> Mask {
    if light_is_blocked(t, le) && t.tile_type != 131 && !t.in_active() && t.slope() == 0 {
        if tile_sets::CRACKED_BRICKS.has(t.tile_type as u32) {
            return Mask::CrackedBricks;
        }
        return Mask::Solid;
    }
    if !t.lava() && t.liquid > 128 {
        if !t.honey() {
            return Mask::Water;
        }
        return Mask::Honey;
    }
    Mask::None
}

/// Whether a wall lets sky (or hell) light through: `Main.wallLight`, 73, 227, or an invisible wall not drawn.
fn wall_lets_light(t: &Tile, le: &LightEnv) -> bool {
    main::WALL_LIGHT.has(t.wall as u32) || t.wall == 73 || t.wall == 227 || (t.invisible_wall() && !le.draw_invisible_walls)
}

/// The tinted glass walls (88-93, 241) under sky or hell light.
fn glass_tint(env: &DrawEnv, wall: u16, c: &mut [f32; 3]) {
    let kind = if wall == 241 { 6 } else { wall as i32 - 88 };
    let f = match kind {
        0 => [0.9, 0.15, 0.9],
        1 => [0.9, 0.9, 0.15],
        2 => [0.15, 0.15, 0.9],
        3 => [0.15, 0.9, 0.15],
        4 => [0.9, 0.15, 0.15],
        5 => {
            let d = env.disco();
            let (k, base) = (0.2f32, 0.7f32 - 0.2);
            [base + d[0] as f32 / 255.0 * k, base + d[1] as f32 / 255.0 * k, base + d[2] as f32 / 255.0 * k]
        }
        _ => [0.9, 0.5, 0.0],
    };
    for k in 0..3 {
        c[k] *= f[k];
    }
}

fn no_neighbour_liquid(w: &World, x: i32, y: i32) -> bool {
    w.tile(x, y - 1).liquid == 0 && w.tile(x, y + 1).liquid == 0 && w.tile(x - 1, y).liquid == 0 && w.tile(x + 1, y).liquid == 0
}

fn max_into(c: &mut [f32; 3], v: [f32; 3]) {
    for k in 0..3 {
        if c[k] < v[k] {
            c[k] = v[k];
        }
    }
}

/// `ApplySurfaceLight`.
fn surface_light(w: &World, env: &DrawEnv, le: &LightEnv, t: &Tile, x: i32, y: i32, c: &mut [f32; 3]) {
    let mut v = [0.0f32; 3];
    let sky = [le.tile_color[0] as f32 / 255.0, le.tile_color[1] as f32 / 255.0, le.tile_color[2] as f32 / 255.0];
    let avg = (sky[0] + sky[1] + sky[2]) / 3.0;
    let show = le.draw_invisible_walls;
    let ty = t.tile_type as u32;
    if t.active() && tile_sets::ALLOW_LIGHT_IN_WATER.has(ty) {
        if c[0] < avg && wall_lets_light(t, le) {
            v = sky;
        }
    } else if (!t.active()
        || !main::TILE_NO_SUN_LIGHT.has(ty)
        || ((t.slope() != 0 || t.half_brick() || (t.invisible_block() && !show)) && no_neighbour_liquid(w, x, y)))
        && c[0] < avg
        && wall_lets_light(t, le)
    {
        if t.liquid < 200 {
            if !t.half_brick() || w.tile(x, y - 1).liquid < 200 {
                v = sky;
            }
        } else if le.liquid_alpha[13] > 0.0 {
            // Vanilla draws Main.rand here (water style 13's tint); the port has no gameplay stream to draw from
            // and uses the stream's midpoint.
            v[2] = sky[2] * 0.175 * (1.0 + 0.5 * 0.13) * le.liquid_alpha[13];
        }
    }
    if (!t.active() || t.half_brick() || !main::TILE_NO_SUN_LIGHT.has(ty)) && ((88..=93).contains(&t.wall) || t.wall == 241) && t.liquid < 255 {
        v = sky;
        glass_tint(env, t.wall, &mut v);
    }
    let dark = 1.0 - le.shimmer_darken;
    v = [v[0] * dark, v[1] * dark, v[2] * dark];
    max_into(c, v);
}

/// `ApplyHellLight`.
fn hell_light(w: &World, env: &DrawEnv, le: &LightEnv, t: &Tile, x: i32, y: i32, c: &mut [f32; 3]) {
    let mut v = [0.0f32; 3];
    let base = 0.55 + (env.anim.global_time_wrapped_hourly * 2.0).sin() * 0.08;
    let ty = t.tile_type as u32;
    if (!t.active() || !main::TILE_NO_SUN_LIGHT.has(ty) || ((t.slope() != 0 || t.half_brick()) && no_neighbour_liquid(w, x, y)))
        && c[0] < base
        && wall_lets_light(t, le)
        && t.liquid < 200
        && (!t.half_brick() || w.tile(x, y - 1).liquid < 200)
    {
        v = [base, base * 0.6, base * 0.2];
    }
    if (!t.active() || t.half_brick() || !main::TILE_NO_SUN_LIGHT.has(ty)) && ((88..=93).contains(&t.wall) || t.wall == 241) && t.liquid < 255 {
        v = [base, base * 0.6, base * 0.2];
        glass_tint(env, t.wall, &mut v);
    }
    max_into(c, v);
}

/// `ApplyLiquidLight`.
fn liquid_light(env: &DrawEnv, t: &Tile, c: &mut [f32; 3]) {
    if t.liquid == 0 {
        return;
    }
    let pulse = 270 - env.anim.mouse_text_color as i32;
    if t.lava() {
        let n = 0.55 + pulse as f32 / 900.0;
        if c[0] < n {
            c[0] = n;
        }
        if c[1] < n {
            c[1] = n * 0.6;
        }
        if c[2] < n {
            c[2] = n * 0.2;
        }
    } else if t.shimmer() {
        let n2 = 0.7 + pulse as f32 / 900.0;
        let n3 = 0.7 + pulse as f32 / 125.0;
        if c[0] < n2 {
            c[0] = n2 * 0.6;
        }
        if c[1] < n3 {
            c[1] = n3 * 0.25;
        }
        if c[2] < n2 {
            c[2] = n2 * 0.9;
        }
    }
}
