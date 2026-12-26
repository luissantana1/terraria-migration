//! `TileDrawing.DrawSingleTile_Flames`: the unlit overlays a tile draws right after its own sprite, on the same layer: the flames of
//! `Main.tileFlame` (torches, candles, chandeliers, lamps, lanterns), the campfire, and the glows of some stations and cages.
//! The hanging tiles (chandeliers 34, lanterns 42, the bug jars) are asked for by [`super::specials`], which turns the flames with them.
//!
//! Vanilla has a flame for the tombstones of a graveyard (85), but `GetTileFlameData` has no flames for that type (`Main.tileFlame` is not
//! set), so nothing is ever drawn; here neither.

use super::flame_tables;
use super::{color_mul, DrawEnv, Tex};
use crate::tables::main;

/// The jittered copies of one flame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Flame {
    pub count: i32,
    pub color: FlameColor,
    /// `Utils.RandomInt` ranges, and what the rolls are multiplied with.
    pub x: (i32, i32),
    pub y: (i32, i32),
    pub mult: (f32, f32),
    /// The source rectangle includes the tile's animation offsets (`addFrX`, `addFrY`).
    pub add: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum FlameColor {
    Rgba([u8; 4]),
    /// `GetFallenStarFurnitureFlameColor`.
    FallenStar,
    /// `GetHallowedFurnitureFlameColor`.
    Hallowed,
    /// `GetCloudFurnitureFlameColor`: white, 0.75 to 1.
    Cloud,
    /// `GetLibrarian/Forbidden/BoulderFurnitureFlameColor`: white, 0.25 to 1.
    Pulse,
    /// Three rolls of 90-110 from the flame's seed, after the position's.
    Random,
}

/// `Utils.RandomNextSeed`: the 48-bit linear congruential step.
pub fn random_next_seed(seed: u64) -> u64 {
    seed.wrapping_mul(25214903917).wrapping_add(11) & 0xFFFF_FFFF_FFFF
}

/// `Utils.RandomNext(ref seed, bits)`.
fn random_next(seed: &mut u64, bits: i32) -> i32 {
    *seed = random_next_seed(*seed);
    (*seed >> (48 - bits)) as i32
}

/// `Utils.RandomInt(ref seed, min, max)`, with vanilla's unchecked `int` arithmetic.
pub fn random_int(seed: &mut u64, min: i32, max: i32) -> i32 {
    let max_ = max.wrapping_sub(min);
    if (max_ & max_.wrapping_neg()) == max_ {
        return ((i64::from(max_) * i64::from(random_next(seed, 31))) >> 31) as i32 + min;
    }
    loop {
        let num = random_next(seed, 31);
        let num2 = num % max_;
        if num.wrapping_sub(num2).wrapping_add(max_ - 1) >= 0 {
            return num2 + min;
        }
    }
}

/// `Main.TileFrameSeed` and `Main._drawCycleCounter` as `Main.DoDraw` steps them: on every fifth drawn frame, starting with the
/// first, the seed takes one `Utils.RandomNextSeed` step. Vanilla starts the seed from a `Guid` hash once per session; the native
/// client starts it from [`TileFrameSeed::START`] (`VALIDATION_RULES.md`, the 2026-12-08 row on `TileFrameSeed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileFrameSeed {
    pub seed: u64,
    pub draw_cycle_counter: u64,
}

impl TileFrameSeed {
    /// The client's start value (fixed, so headless runs repeat).
    pub const START: u64 = 20261208;

    /// The start of one `DoDraw`.
    pub fn on_draw(&mut self) {
        if self.draw_cycle_counter == 0 {
            self.seed = random_next_seed(self.seed);
        }
        self.draw_cycle_counter = (self.draw_cycle_counter + 1) % 5;
    }
}

impl Default for TileFrameSeed {
    fn default() -> Self {
        Self { seed: Self::START, draw_cycle_counter: 0 }
    }
}

/// What the overlays read of the tile being drawn.
pub(super) struct FlameTile {
    pub x: i32,
    pub y: i32,
    pub ty: u16,
    /// The tile's own frame, before `GetTileDrawData` changed it.
    pub raw_frame: [i32; 2],
    pub frame: [i32; 2],
    pub add: [i32; 2],
    pub size: [i32; 2],
}

/// The sheet of a `Main.tileFlame` type (`Images/Flame_{n}`).
fn sheet(ty: u16) -> u16 {
    match ty {
        33 | 174 => 1,
        100 | 173 => 2,
        34 => 3,
        93 => 4,
        49 => 5,
        372 => 16,
        646 => 17,
        98 => 6,
        35 => 7,
        42 => 13,
        _ => 0,
    }
}

fn seed_at(env: &DrawEnv, x: i32, y: i32) -> u64 {
    env.anim.tile_frame_seed.seed ^ (((x as i64) << 32) | i64::from(y as u32)) as u64
}

fn rgba(env: &DrawEnv, color: FlameColor, seed: &mut u64) -> [u8; 4] {
    // `Utils.WrappedLerp(min, 1, GlobalTimeWrappedHourly % 2 / 2)`.
    let wave = |min: f32| {
        let n = env.anim.global_time_wrapped_hourly % 2.0 / 2.0 * 2.0;
        min + (1.0 - min) * if n > 1.0 { 2.0 - n } else { n }
    };
    match color {
        FlameColor::Rgba(c) => c,
        FlameColor::FallenStar => {
            let n = (150.0 * wave(0.5)) as u8;
            [150, n, n, 50]
        }
        FlameColor::Hallowed => {
            let n = (170.0 * wave(0.5)) as u8;
            [170, n, n, 75]
        }
        FlameColor::Cloud => color_mul([255, 255, 255, 0], wave(0.75)),
        FlameColor::Pulse => color_mul([255, 255, 255, 0], wave(0.25)),
        FlameColor::Random => {
            let mut roll = || random_int(seed, 90, 111) as u8;
            [roll(), roll(), roll(), 0]
        }
    }
}

/// Calls `draw(texture, source, offset, colour)` for every overlay quad of the tile, in vanilla's order.
pub(super) fn draw(env: &DrawEnv, t: &FlameTile, mut draw: impl FnMut(Tex, [i32; 4], [f32; 2], [u8; 4])) {
    let [fx, fy] = t.frame;
    let [ax, ay] = t.add;
    let [w, h] = t.size;
    let (plain, add_y, added) = ([fx, fy, w, h], [fx, fy + ay, w, h], [fx + ax, fy + ay, w, h]);
    let none = [0.0; 2];
    let disco = env.disco();
    let disco = [disco[0], disco[1], disco[2], 0];
    let soft = [200, 200, 200, 0];
    let pulse = env.anim.mouse_text_color;
    match t.ty {
        548 if fx / 54 > 6 => draw(Tex::Glow(297), added, none, [255; 4]),
        613 => draw(Tex::Glow(298), added, none, [255; 4]),
        614 => draw(Tex::Glow(299), added, none, [255; 4]),
        593 => draw(Tex::Glow(295), added, none, [255; 4]),
        594 => draw(Tex::Glow(296), added, none, [255; 4]),
        215 if fy < 36 => {
            let color = match fx / 54 {
                5 => disco,
                14 => [50, 50, 100, 20],
                15 => [255, 255, 255, 200],
                _ => [255, 255, 255, 0],
            };
            draw(Tex::Flame(15), add_y, none, color);
        }
        286 => draw(Tex::Image("GlowSnail"), added, none, [75, 100, 255, 0]),
        582 => draw(Tex::Glow(293), added, none, [200, 100, 100, 0]),
        391 => draw(Tex::Glow(131), added, none, [250, 250, 250, 200]),
        619 => draw(Tex::Glow(300), added, none, [75, 100, 255, 0]),
        // The bug jars hang: `GetTileFlameData`'s colours, and the hanging pass's source.
        270 => draw(Tex::Image("FireflyJar"), added, none, soft),
        271 => draw(Tex::Image("LightningBugJar"), added, none, soft),
        581 => draw(Tex::Glow(291), added, none, [200, 100, 100, 0]),
        316 => draw(Tex::Image("jellyfishBowl1"), added, none, soft),
        317 => draw(Tex::Image("jellyfishBowl2"), added, none, soft),
        318 => draw(Tex::Image("jellyfishBowl3"), added, none, soft),
        149 if fx < 54 => draw(Tex::Image("XmasLight"), plain, none, soft),
        300 => draw(Tex::Flame(9), add_y, none, soft),
        302 => draw(Tex::Flame(10), add_y, none, soft),
        303 => draw(Tex::Flame(11), add_y, none, soft),
        306 => draw(Tex::Flame(12), add_y, none, soft),
        144 => draw(Tex::Image("Timer"), plain, none, soft),
        // `TextureAssets.GlowMask[325]`, `[335]`: the dials when they can be used.
        356 if env.anim.dials_ready[0] => {
            let mut seed = seed_at(env, t.x - fx / 18, t.y - fy / 18);
            for _ in 0..7 {
                let dx = random_int(&mut seed, -10, 11) as f32 * 0.15;
                let dy = random_int(&mut seed, -10, 1) as f32 * 0.35;
                draw(Tex::Glow(325), add_y, [dx, dy], [100, 100, 100, 0]);
            }
        }
        663 if env.anim.dials_ready[1] => {
            let moon = [fx, fy + ay + 54 * env.anim.moon_phase, w, h];
            draw(Tex::Glow(335), moon, none, color_mul([255; 4], pulse as f32 / 255.0));
        }
        237 => draw(Tex::Image("SunAltar"), plain, none, [pulse / 2, pulse / 2, pulse / 2, 0]),
        ty if main::TILE_FLAME.has(ty as u32) => {
            let [raw_x, raw_y] = t.raw_frame;
            let num = sheet(ty);
            let mut seed = seed_at(env, t.x, t.y);
            let flame = match num {
                1 => flame_tables::standing(1, raw_y / 22),
                2 => flame_tables::standing(2, raw_y / 36),
                4 => flame_tables::standing(4, raw_y / 54),
                7 => flame_tables::data(7, 0),
                // The hanging pass: every tile of the object shares the top-left tile's seed, so the flame moves as one.
                3 => {
                    seed = seed_at(env, t.x - raw_x % 54 / 18, t.y - raw_y % 54 / 18);
                    let style = raw_y / 54 + if raw_x >= 108 { 37 * (raw_x / 108) } else { 0 };
                    flame_tables::data(3, style).map(|f| Flame { add: true, ..f })
                }
                13 => {
                    seed = seed_at(env, t.x, t.y - raw_y % 36 / 18);
                    flame_tables::data(13, raw_y / 36).map(|f| Flame { add: true, ..f })
                }
                _ => {
                    let color = match (ty, raw_y / 22) {
                        (4, 14) => disco,
                        (4, 22) => [50, 50, 100, 20],
                        (4, 23) => [255, 255, 255, 200],
                        (646, _) => [100, 100, 100, 150],
                        _ => [100, 100, 100, 0],
                    };
                    Some(Flame { count: 7, color: FlameColor::Rgba(color), x: (-10, 11), y: (-10, 1), mult: (0.15, 0.35), add: false })
                }
            };
            let Some(f) = flame else { return };
            for _ in 0..f.count {
                let dx = random_int(&mut seed, f.x.0, f.x.1) as f32 * f.mult.0;
                let dy = random_int(&mut seed, f.y.0, f.y.1) as f32 * f.mult.1;
                let color = rgba(env, f.color, &mut seed);
                draw(Tex::Flame(num), if f.add { added } else { plain }, [dx, dy], color);
            }
        }
        _ => {}
    }
}
