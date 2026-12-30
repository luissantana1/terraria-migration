//! `TileLightScanner.ApplyWallLight` and `ApplyTileLight` (plans/68-lighting.md, 6a): the light a wall and a tile
//! emit, raised into the cell's colour channel by channel. `ApplyTileLight` is a mechanical translation of vanilla's
//! switch (same case order, same `localRandom` draws in the same order, same f32/f64 arithmetic and truncation).
//!
//! Scene state the scanner reads that neither [`LightEnv`] nor [`DrawEnv`] carries yet is in [`SceneDefaults`], at
//! vanilla's resting values (the field initialisers); see its fields. `Main.rand` is never read by these two methods.

use super::{FastRandom, LightEnv};
use crate::draw::tile_data::CAGE_FRAMES;
use crate::draw::{color_mul, DrawEnv};
use crate::tables::main;
use crate::{Tile, World};

/// The `Main`/world state `ApplyTileLight` reads that the envs do not have yet, at vanilla's resting values. Each field
/// is a placeholder until the update drives it (then it belongs in [`LightEnv`] or [`DrawEnv`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SceneDefaults {
    /// `Main.demonTorch` (pulses 0-1 in `DoUpdate_AnimateDemonTorch`); field initialiser 1.
    pub demon_torch: f32,
    /// `Main.dayTime`; initialiser true.
    pub day_time: bool,
    /// `Main.time` (ticks into the day or night); initialiser 13500.
    pub time: f64,
    /// `Main.raining`; false.
    pub raining: bool,
    /// `Main.timeForVisualEffects`; 0 (the same still frame `draw::liquid` uses).
    pub time_for_visual_effects: f64,
    /// `Main.sundialCooldown` / `Main.moondialCooldown`; 0.
    pub sundial_cooldown: i32,
    pub moondial_cooldown: i32,
    /// `Main.netMode` (0 single player: `PortalHelper.GetPortalColor` uses the fixed orange/blue pair); 0.
    pub net_mode: i32,
    /// `Main.myPlayer`; 0.
    pub my_player: i32,
}

/// [`SceneDefaults`] at vanilla's resting values.
pub(crate) const SCENE_DEFAULTS: SceneDefaults = SceneDefaults {
    demon_torch: 1.0,
    day_time: true,
    time: 13500.0,
    raining: false,
    time_for_visual_effects: 0.0,
    sundial_cooldown: 0,
    moondial_cooldown: 0,
    net_mode: 0,
    my_player: 0,
};

impl SceneDefaults {
    /// The values the update drives (`env.anim`), the resting values for the rest.
    fn of(env: &DrawEnv) -> SceneDefaults {
        let a = &env.anim;
        SceneDefaults { demon_torch: a.demon_torch, time_for_visual_effects: a.time_for_visual_effects, day_time: a.day_time, time: a.time, raining: a.raining, ..SCENE_DEFAULTS }
    }

    /// `Main.jellyfishCageMode[type - 316, frame]` (a `byte[3, cageFrames]`, zeroed; only `UpdateTime`'s jellyfish
    /// cage animation, which draws from `Main.rand`, sets it): 0.
    fn jellyfish_cage_mode(&self, _kind: i32, _frame: i32) -> u8 {
        0
    }
}

/// `TileLightScanner.LightIsBlocked`.
fn light_is_blocked(t: &Tile, le: &LightEnv) -> bool {
    if t.active() && main::TILE_BLOCK_LIGHT.has(t.tile_type as u32) {
        if t.invisible_block() {
            return le.draw_invisible_walls;
        }
        return true;
    }
    false
}

/// `Lighting.AddLight(i, j, torchID, lightAmount)`'s colour: `TorchID.TorchColor` times the amount (vanilla's
/// `Lighting.cs` 149-153), with the scene defaults the scanner uses.
pub fn torch_light(env: &DrawEnv, torch_id: i32, amount: f32) -> [f32; 3] {
    let c = torch_color(env, &SceneDefaults::of(env), torch_id);
    [c[0] * amount, c[1] * amount, c[2] * amount]
}

/// `TorchID.TorchColor(torchID, out R, out G, out B)` (the `_lights` table from `TorchID.Initialize`).
fn torch_color(env: &DrawEnv, vs: &SceneDefaults, torch_id: i32) -> [f32; 3] {
    let dt = vs.demon_torch;
    match torch_id {
        0 => [1.0, 0.95, 0.8],
        1 => [0.0, 0.1, 1.3],
        2 => [1.0, 0.1, 0.1],
        3 => [0.0, 1.0, 0.1],
        4 => [0.9, 0.0, 0.9],
        5 => [1.4, 1.4, 1.4],
        6 => [0.9, 0.9, 0.0],
        // DemonTorchLight.
        7 => [0.5 * dt + (1.0 - dt), 0.3, dt + 0.5 * (1.0 - dt)],
        8 => [1.0, 1.6, 0.5],
        9 => [0.75, 0.85, 1.4],
        10 => [1.0, 0.5, 0.0],
        11 => [1.4, 1.4, 0.7],
        12 => [0.75, 1.3499999, 1.5],
        13 => [0.95, 0.75, 1.3],
        // DiscoTorchLight.
        14 => [
            env.anim.disco[0] as f32 / 255.0,
            env.anim.disco[1] as f32 / 255.0,
            env.anim.disco[2] as f32 / 255.0,
        ],
        15 => [1.0, 0.0, 1.0],
        16 => [1.4, 0.85, 0.55],
        17 => [0.25, 1.3, 0.8],
        18 => [0.95, 0.4, 1.4],
        19 => [1.4, 0.7, 0.5],
        20 => [1.25, 0.6, 1.2],
        21 => [0.75, 1.45, 0.9],
        22 => [0.3, 0.78, 1.2],
        // ShimmerTorchLight.
        23 => {
            let mut num = 0.9f32;
            let mut num2 = 0.9f32;
            num += (270 - env.anim.mouse_text_color as i32) as f32 / 900.0;
            num2 += (270 - env.anim.mouse_text_color as i32) as f32 / 125.0;
            num = xna_clamp(num, 0.0, 1.0);
            num2 = xna_clamp(num2, 0.0, 1.0);
            [num * 0.9, num2 * 0.55, num * 1.2]
        }
        _ => [0.0, 0.0, 0.0],
    }
}

/// `MathHelper.Clamp(value, min, max)` (FNA: max first, then min).
fn xna_clamp(value: f32, min: f32, max: f32) -> f32 {
    let value = if value > max { max } else { value };
    if value < min {
        min
    } else {
        value
    }
}

/// `Main.hue2rgb`.
fn hue2rgb(mut c: f64, t1: f64, t2: f64) -> f64 {
    if c < 0.0 {
        c += 1.0;
    }
    if c > 1.0 {
        c -= 1.0;
    }
    if 6.0 * c < 1.0 {
        return t1 + (t2 - t1) * 6.0 * c;
    }
    if 2.0 * c < 1.0 {
        return t2;
    }
    if 3.0 * c < 2.0 {
        return t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0;
    }
    t1
}

/// `Main.hslToRgb(hue, saturation, luminosity)` with alpha 255 (`Math.Round` is banker's rounding).
fn hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32) -> [u8; 4] {
    if saturation == 0.0 {
        let v = (luminosity as f64 * 255.0).round_ties_even() as u8;
        return [v, v, v, 255];
    }
    let num = hue as f64;
    let num2 = if (luminosity as f64) < 0.5 {
        luminosity as f64 * (1.0 + saturation as f64)
    } else {
        (luminosity + saturation - luminosity * saturation) as f64
    };
    let t = 2.0 * luminosity as f64 - num2;
    let r = hue2rgb(num + 1.0 / 3.0, t, num2);
    let g = hue2rgb(num, t, num2);
    let b = hue2rgb(num - 1.0 / 3.0, t, num2);
    [
        (r * 255.0).round_ties_even() as u8,
        (g * 255.0).round_ties_even() as u8,
        (b * 255.0).round_ties_even() as u8,
        255,
    ]
}

/// `Color.ToVector3()`.
fn to_vector3(c: [u8; 4]) -> [f32; 3] {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]
}

/// `Vector3 * float`, `Vector4 * float`.
fn scale<const N: usize>(v: [f32; N], s: f32) -> [f32; N] {
    v.map(|x| x * s)
}

/// `Utils.MultiplyRGBA(first, second)`.
fn multiply_rgba(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    std::array::from_fn(|i| ((a[i] as i32 * b[i] as i32) as f32 / 255.0) as u8)
}

/// `WorldGen.paintColor(color)`.
pub(crate) fn paint_color(color: i32) -> [u8; 4] {
    let mut white = [255u8, 255, 255, 255];
    let mut set = |r: u8, g: u8, b: u8| {
        white[0] = r;
        white[1] = g;
        white[2] = b;
    };
    match color {
        1 | 13 => set(255, 0, 0),
        2 | 14 => set(255, 127, 0),
        3 | 15 => set(255, 255, 0),
        4 | 16 => set(127, 255, 0),
        5 | 17 => set(0, 255, 0),
        6 | 18 => set(0, 255, 127),
        7 | 19 => set(0, 255, 255),
        8 | 20 => set(0, 127, 255),
        9 | 21 => set(0, 0, 255),
        10 | 22 => set(127, 0, 255),
        11 | 23 => set(255, 0, 255),
        12 | 24 => set(255, 0, 127),
        25 => set(75, 75, 75),
        26 => set(255, 255, 255),
        27 => set(175, 175, 175),
        28 => set(255, 178, 125),
        29 => set(25, 25, 25),
        30 => {
            set(200, 200, 200);
            white[3] = 150;
        }
        _ => {}
    }
    white
}

/// `WorldGen.SolidTile3(i, j)`: in the world (fluff 1), `nactive`, solid and not solid-top.
fn solid_tile3(w: &World, i: i32, j: i32) -> bool {
    // InWorld(i, j, 1): 1 <= i < maxTilesX - 1, 1 <= j < maxTilesY - 1.
    if i < 1 || j < 1 || i >= w.width as i32 - 1 || j >= w.height as i32 - 1 {
        return false;
    }
    let t = w.tile(i, j);
    t.nactive() && main::TILE_SOLID.has(t.tile_type as u32) && !main::TILE_SOLID_TOP.has(t.tile_type as u32)
}

/// `LiquidRenderer.GetShimmerBaseColor(x, y)` (with `GetShimmerWave`), at `vs.time_for_visual_effects`.
fn shimmer_base_color(vs: &SceneDefaults, x: f32, y: f32) -> [f32; 4] {
    let wave = ((((x + y / 6.0) / 10.0) as f64 - vs.time_for_visual_effects / 360.0) * 6.2831854820251465).sin() as f32;
    let a = [165.0 / 255.0, 130.0 / 255.0, 14.0 / 15.0, 1.0f32];
    let b = [205.0 / 255.0, 205.0 / 255.0, 1.0, 1.0f32];
    let t = 0.1 + wave * 0.4;
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// `PortalHelper.GetPortalColor(player, portal)` (the alpha it sets to 66 is dropped by `ToVector3`).
pub(crate) fn portal_color(vs: &SceneDefaults, player: i32, portal: i32) -> [u8; 4] {
    let mut c = if vs.net_mode == 0 {
        if portal != 0 {
            hsl_to_rgb(0.52, 1.0, 0.6)
        } else {
            hsl_to_rgb(0.12, 1.0, 0.5)
        }
    } else {
        let num = 0.08f32;
        hsl_to_rgb(
            (0.5 + player as f32 * (num * 2.0) + portal as f32 * num) % 1.0,
            1.0,
            0.5,
        )
    };
    c[3] = 66;
    c
}

/// `TileLightScanner.ApplyWallLight(tile, x, y, ref localRandom, ref lightColor)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_wall_light(
    _w: &World,
    env: &DrawEnv,
    le: &LightEnv,
    tile: &Tile,
    _x: i32,
    _y: i32,
    rng: &mut FastRandom,
    c: &mut [f32; 3],
) {
    let mut num = 0.0f32;
    let mut num2 = 0.0f32;
    let mut num3 = 0.0f32;
    let mut flag = false;
    let disco = env.anim.disco;
    match tile.wall {
        357 => {
            if !light_is_blocked(tile, le) {
                num = 0.15;
                num2 = 0.27;
                num3 = 0.3;
                flag = true;
            }
        }
        182 => {
            if !light_is_blocked(tile, le) {
                num = 0.24;
                num2 = 0.12;
                num3 = 0.089999996;
            }
        }
        33 => {
            if !light_is_blocked(tile, le) {
                num = 0.089999996;
                num2 = 0.052500002;
                num3 = 0.24;
            }
        }
        174 => {
            if !light_is_blocked(tile, le) {
                num = 0.2975;
            }
        }
        175 => {
            if !light_is_blocked(tile, le) {
                if tile.wall_color() == 0 {
                    num = 0.075;
                    num2 = 0.15;
                    num3 = 0.4;
                } else {
                    flag = true;
                }
            }
        }
        176 => {
            if !light_is_blocked(tile, le) {
                num = 0.1;
                num2 = 0.1;
                num3 = 0.1;
            }
        }
        137 => {
            if !light_is_blocked(tile, le) {
                let mut num4 = 0.4f32;
                num4 += (270 - env.anim.mouse_text_color as i32) as f32 / 1500.0;
                num4 += rng.next_range(0, 50) as f32 * 0.0005;
                num = 1.0 * num4;
                num2 = 0.5 * num4;
                num3 = 0.1 * num4;
            }
        }
        44 => {
            if !light_is_blocked(tile, le) {
                num = disco[0] as f32 / 255.0 * 0.15;
                num2 = disco[1] as f32 / 255.0 * 0.15;
                num3 = disco[2] as f32 / 255.0 * 0.15;
            }
        }
        154 => {
            num = 0.6;
            num3 = 0.6;
        }
        166 => {
            num = 0.6;
            num2 = 0.6;
        }
        165 => num3 = 0.6,
        156 => num2 = 0.6,
        164 => num = 0.6,
        155 => {
            num = 0.6;
            num2 = 0.6;
            num3 = 0.6;
        }
        153 => {
            num = 0.6;
            num2 = 0.3;
        }
        341 => {
            if !light_is_blocked(tile, le) {
                num = 0.25;
                num2 = 0.1;
                num3 = 0.0;
            }
        }
        343 => {
            if !light_is_blocked(tile, le) {
                num = 0.0;
                num2 = 0.25;
                num3 = 0.0;
            }
        }
        344 => {
            if !light_is_blocked(tile, le) {
                num = 0.0;
                num2 = 0.16;
                num3 = 0.34;
            }
        }
        342 => {
            if !light_is_blocked(tile, le) {
                num = 0.3;
                num2 = 0.0;
                num3 = 0.17;
            }
        }
        345 => {
            if !light_is_blocked(tile, le) {
                num = 0.3;
                num2 = 0.0;
                num3 = 0.35;
            }
        }
        346 => {
            if !light_is_blocked(tile, le) {
                num = disco[0] as f32 / 255.0 * 0.25;
                num2 = disco[1] as f32 / 255.0 * 0.25;
                num3 = disco[2] as f32 / 255.0 * 0.25;
            }
        }
        _ => {}
    }
    if flag && tile.wall_color() != 0 {
        let color = paint_color(tile.wall_color() as i32);
        num = color[0] as i32 as f32 / 765.0;
        num2 = color[1] as i32 as f32 / 765.0;
        num3 = color[2] as i32 as f32 / 765.0;
    }
    if le.added != [0.0; 3] {
        // `WallLoader.ModifyLight` stands here, also where there is no wall.
        [num, num2, num3] = [num + le.added[0], num2 + le.added[1], num3 + le.added[2]].map(|v| v.clamp(0.0, 1.0));
    }
    if c[0] < num {
        c[0] = num;
    }
    if c[1] < num2 {
        c[1] = num2;
    }
    if c[2] < num3 {
        c[2] = num3;
    }
}

/// `TileLightScanner.ApplyTileLight(tile, x, y, ref localRandom, ref lightColor)`: vanilla's switch on the tile type
/// (only `Main.tileLighted` types), then the paint override (`flag`: paint colour / 255) and the channel-wise raise.
/// `x` and `y` are reassigned by case 171 (the Christmas tree reads its top-left tile), as in vanilla.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_tile_light(
    w: &World,
    env: &DrawEnv,
    _le: &LightEnv,
    tile: &Tile,
    mut x: i32,
    mut y: i32,
    rng: &mut FastRandom,
    c: &mut [f32; 3],
) {
    let vs = &SceneDefaults::of(env);
    let mut r: f32 = 0.0;
    let mut g: f32 = 0.0;
    let mut b: f32 = 0.0;
    let mut flag: bool = false;
    if main::TILE_LIGHTED.has(tile.tile_type as i32 as u32) {
        match tile.tile_type as i32 {
            658 => {
                if !tile.invisible_block() {
                    let t = torch_color(env, vs, 23);
                    r = t[0];
                    g = t[1];
                    b = t[2];
                    match tile.frame_y as i32 / 54 {
                        1 => {
                            r *= 0.3;
                            g *= 0.3;
                            b *= 0.3;
                        }
                        2 => {
                            r *= 0.1;
                            g *= 0.1;
                            b *= 0.1;
                        }
                        _ => {
                            r *= 0.2;
                            g *= 0.2;
                            b *= 0.2;
                        }
                    }
                }
            }
            356 => {
                if vs.sundial_cooldown == 0 {
                    r = 0.45;
                    g = 0.25;
                    b = 0.0;
                }
            }
            663 => {
                if vs.moondial_cooldown == 0 {
                    r = 0.0;
                    g = 0.25;
                    b = 0.45;
                }
            }
            656 => {
                r = 0.2;
                g = 0.55;
                b = 0.5;
            }
            20 => {
                let num27: i32 = tile.frame_x as i32 / 18;
                if num27 >= 30 && num27 <= 32 {
                    r = 0.325;
                    g = 0.15;
                    b = 0.05;
                }
            }
            634 => {
                r = 0.65;
                g = 0.3;
                b = 0.1;
            }
            633 | 637 | 638 => {
                r = 0.325;
                g = 0.15;
                b = 0.05;
            }
            463 => {
                r = 0.2;
                g = 0.4;
                b = 0.8;
            }
            491 => {
                r = 0.5;
                g = 0.4;
                b = 0.7;
            }
            209 => {
                if tile.frame_x as i32 == 234 || tile.frame_x as i32 == 252 {
                    let vector11: [f32; 3] = scale(to_vector3(portal_color(vs, vs.my_player, 0)), 0.65);
                    r = vector11[0];
                    g = vector11[1];
                    b = vector11[2];
                } else if tile.frame_x as i32 == 306 || tile.frame_x as i32 == 324 {
                    let vector12: [f32; 3] = scale(to_vector3(portal_color(vs, vs.my_player, 1)), 0.65);
                    r = vector12[0];
                    g = vector12[1];
                    b = vector12[2];
                }
            }
            415 => {
                r = 0.7;
                g = 0.5;
                b = 0.1;
            }
            500 => {
                r = 0.525;
                g = 0.375;
                b = 0.075;
            }
            416 => {
                r = 0.0;
                g = 0.6;
                b = 0.7;
            }
            501 => {
                r = 0.0;
                g = 0.45;
                b = 0.525;
            }
            417 => {
                r = 0.6;
                g = 0.2;
                b = 0.6;
            }
            502 => {
                r = 0.45;
                g = 0.15;
                b = 0.45;
            }
            418 => {
                r = 0.6;
                g = 0.6;
                b = 0.9;
            }
            503 => {
                r = 0.45;
                g = 0.45;
                b = 0.675;
            }
            390 => {
                r = 0.4;
                g = 0.2;
                b = 0.1;
            }
            597 => {
                match tile.frame_x as i32 / 54 {
                    0 => {
                        r = 0.05;
                        g = 0.8;
                        b = 0.3;
                    }
                    1 => {
                        r = 0.7;
                        g = 0.8;
                        b = 0.05;
                    }
                    2 => {
                        r = 0.7;
                        g = 0.5;
                        b = 0.9;
                    }
                    3 => {
                        r = 0.6;
                        g = 0.6;
                        b = 0.8;
                    }
                    4 => {
                        r = 0.4;
                        g = 0.4;
                        b = 1.15;
                    }
                    5 => {
                        r = 0.85;
                        g = 0.45;
                        b = 0.1;
                    }
                    6 => {
                        r = 0.8;
                        g = 0.8;
                        b = 1.0;
                    }
                    7 => {
                        r = 0.5;
                        g = 0.8;
                        b = 1.2;
                    }
                    _ => {}
                }
                r *= 0.75;
                g *= 0.75;
                b *= 0.75;
            }
            564 => {
                if (tile.frame_x as i32) < 36 {
                    r = 0.05;
                    g = 0.3;
                    b = 0.55;
                }
            }
            568 => {
                r = 1.0;
                g = 0.61;
                b = 0.65;
            }
            569 => {
                r = 0.12;
                g = 1.0;
                b = 0.66;
            }
            570 => {
                r = 0.57;
                g = 0.57;
                b = 1.0;
            }
            580 => {
                r = 0.7;
                g = 0.3;
                b = 0.2;
            }
            391 => {
                r = 0.3;
                g = 0.1;
                b = 0.25;
            }
            381 | 517 | 687 => {
                r = 0.25;
                g = 0.1;
                b = 0.0;
            }
            534 | 535 | 689 => {
                r = 0.0;
                g = 0.25;
                b = 0.0;
            }
            536 | 537 | 690 => {
                r = 0.0;
                g = 0.16;
                b = 0.34;
            }
            539 | 540 | 688 => {
                r = 0.3;
                g = 0.0;
                b = 0.17;
            }
            625 | 626 | 691 => {
                r = 0.3;
                g = 0.0;
                b = 0.35;
            }
            627 | 628 | 692 => {
                r = ((env.anim.disco[0] as f32) / 255.0) * 0.25;
                g = ((env.anim.disco[1] as f32) / 255.0) * 0.25;
                b = ((env.anim.disco[2] as f32) / 255.0) * 0.25;
            }
            184 => {
                if tile.frame_x as i32 == 110 {
                    r = 0.25;
                    g = 0.1;
                    b = 0.0;
                }
                if tile.frame_x as i32 == 132 {
                    r = 0.0;
                    g = 0.25;
                    b = 0.0;
                }
                if tile.frame_x as i32 == 154 {
                    r = 0.0;
                    g = 0.16;
                    b = 0.34;
                }
                if tile.frame_x as i32 == 176 {
                    r = 0.3;
                    g = 0.0;
                    b = 0.17;
                }
                if tile.frame_x as i32 == 198 {
                    r = 0.3;
                    g = 0.0;
                    b = 0.35;
                }
                if tile.frame_x as i32 == 220 {
                    r = ((env.anim.disco[0] as f32) / 255.0) * 0.25;
                    g = ((env.anim.disco[1] as f32) / 255.0) * 0.25;
                    b = ((env.anim.disco[2] as f32) / 255.0) * 0.25;
                }
            }
            370 => {
                r = 0.32;
                g = 0.16;
                b = 0.12;
            }
            659 | 667 | 708 => {
                let shimmer_base: [f32; 4] = shimmer_base_color(vs, x as f32, y as f32);
                r = shimmer_base[0];
                g = shimmer_base[1];
                b = shimmer_base[2];
            }
            711 => {
                r = 0.01;
                g = 0.01;
                b = 0.01;
            }
            27 => {
                if (tile.frame_y as i32) < 36 {
                    r = 0.3;
                    g = 0.27;
                }
            }
            336 => {
                r = 0.85;
                g = 0.5;
                b = 0.3;
            }
            340 => {
                r = 0.45;
                g = 1.0;
                b = 0.45;
            }
            341 => {
                r = (0.4 * vs.demon_torch) + (0.6 * (1.0 - vs.demon_torch));
                g = 0.35;
                b = (1.0 * vs.demon_torch) + (0.6 * (1.0 - vs.demon_torch));
            }
            342 => {
                r = 0.5;
                g = 0.5;
                b = 1.1;
            }
            343 => {
                r = 0.85;
                g = 0.85;
                b = 0.3;
            }
            344 => {
                r = 0.6;
                g = 1.026;
                b = 0.96000004;
            }
            327 => {
                let mut num12: f32 = 0.5;
                num12 += ((270 - env.anim.mouse_text_color as i32) as f32) / 1500.0;
                num12 += (rng.next_range(0, 50) as f32) * 0.0005;
                r = 1.0 * num12;
                g = 0.5 * num12;
                b = 0.1 * num12;
            }
            316 | 317 | 318 => {
                let num18: i32 = x - (tile.frame_x as i32 / 18);
                let num19: i32 = y - (tile.frame_y as i32 / 18);
                let mut num20: i32 = (num18 / 3) * (num19 / 3);
                num20 %= CAGE_FRAMES;
                let num21: i32 = tile.tile_type as i32 - 316;
                let flag6: bool = (vs.jellyfish_cage_mode(num21, num20) as i32) == 2;
                if tile.tile_type as i32 == 316 {
                    if flag6 {
                        r = 0.2;
                        g = 0.3;
                        b = 0.8;
                    } else {
                        r = 0.1;
                        g = 0.2;
                        b = 0.5;
                    }
                }
                if tile.tile_type as i32 == 317 {
                    if flag6 {
                        r = 0.2;
                        g = 0.7;
                        b = 0.3;
                    } else {
                        r = 0.05;
                        g = 0.45;
                        b = 0.1;
                    }
                }
                if tile.tile_type as i32 == 318 {
                    if flag6 {
                        r = 0.7;
                        g = 0.2;
                        b = 0.5;
                    } else {
                        r = 0.4;
                        g = 0.1;
                        b = 0.25;
                    }
                }
            }
            719 => {
                let num14: i32 = ((x + y) + ((env.anim.global_time_wrapped_hourly * 15.0) as i32)) % 14;
                let mut num15: f32 = 0.0;
                let mut num16: f32 = 0.0;
                let mut num17: f32 = 0.0;
                match num14 {
                    0 => {
                        num15 = 255.0;
                        num16 = 171.0;
                        num17 = 183.0;
                    }
                    1 => {
                        num15 = 255.0;
                        num16 = 170.0;
                        num17 = 220.0;
                    }
                    2 => {
                        num15 = 252.0;
                        num16 = 171.0;
                        num17 = 255.0;
                    }
                    3 => {
                        num15 = 224.0;
                        num16 = 171.0;
                        num17 = 255.0;
                    }
                    4 => {
                        num15 = 192.0;
                        num16 = 171.0;
                        num17 = 255.0;
                    }
                    5 => {
                        num15 = 174.0;
                        num16 = 178.0;
                        num17 = 255.0;
                    }
                    6 => {
                        num15 = 168.0;
                        num16 = 195.0;
                        num17 = 255.0;
                    }
                    7 => {
                        num15 = 167.0;
                        num16 = 224.0;
                        num17 = 255.0;
                    }
                    8 => {
                        num15 = 168.0;
                        num16 = 255.0;
                        num17 = 252.0;
                    }
                    9 => {
                        num15 = 162.0;
                        num16 = 255.0;
                        num17 = 233.0;
                    }
                    10 => {
                        num15 = 158.0;
                        num16 = 255.0;
                        num17 = 198.0;
                    }
                    11 => {
                        num15 = 207.0;
                        num16 = 255.0;
                        num17 = 173.0;
                    }
                    12 => {
                        num15 = 255.0;
                        num16 = 213.0;
                        num17 = 186.0;
                    }
                    13 => {
                        num15 = 255.0;
                        num16 = 192.0;
                        num17 = 182.0;
                    }
                    _ => {}
                }
                r = num15 / 255.0;
                g = num16 / 255.0;
                b = num17 / 255.0;
            }
            718 => {
                if !vs.day_time && !solid_tile3(w, x, y - 1) {
                    r = ((rng.next_float() * 0.04) + 0.1) + ((env.anim.disco[0] as f32) / 800.0);
                    g = ((rng.next_float() * 0.04) + 0.1) + ((env.anim.disco[1] as f32) / 800.0);
                    b = ((rng.next_float() * 0.04) + 0.1) + ((env.anim.disco[2] as f32) / 800.0);
                }
            }
            717 => {
                let mut num12: f32 = 0.55;
                num12 += ((270 - env.anim.mouse_text_color as i32) as f32) / 800.0;
                num12 += rng.next_float() * 0.03;
                num12 *= 0.5;
                r = num12 * 1.1;
                g = num12 * 0.4;
                b = num12 * 0.1;
            }
            429 => {
                let num8: i32 = tile.frame_x as i32 / 18;
                let flag2: bool = (num8 % 2) >= 1;
                let flag3: bool = (num8 % 4) >= 2;
                let flag4: bool = (num8 % 8) >= 4;
                let flag5: bool = (num8 % 16) >= 8;
                if flag2 {
                    r += 0.5;
                }
                if flag3 {
                    g += 0.5;
                }
                if flag4 {
                    b += 0.5;
                }
                if flag5 {
                    r += 0.2;
                    g += 0.2;
                }
            }
            286 | 619 => {
                r = 0.1;
                g = 0.2;
                b = 0.7;
            }
            620 => {
                let mut color: [u8; 4] = multiply_rgba(
                    [230, 230, 230, 0],
                    hsl_to_rgb((env.anim.global_time_wrapped_hourly * 0.5) % 1.0, 1.0, 0.5),
                );
                color = color_mul(color, 0.4);
                r = ((color[0] as i32) as f32) / 255.0;
                g = ((color[1] as i32) as f32) / 255.0;
                b = ((color[2] as i32) as f32) / 255.0;
            }
            582 | 598 => {
                r = 0.7;
                g = 0.2;
                b = 0.1;
            }
            270 => {
                r = 0.73;
                g = 1.0;
                b = 0.41;
            }
            271 => {
                r = 0.45;
                g = 0.95;
                b = 1.0;
            }
            581 => {
                r = 1.0;
                g = 0.75;
                b = 0.5;
            }
            660 => {
                let t = torch_color(env, vs, 23);
                r = t[0];
                g = t[1];
                b = t[2];
            }
            572 => match tile.frame_y as i32 / 36 {
                0 => {
                    r = 0.9;
                    g = 0.5;
                    b = 0.7;
                }
                1 => {
                    r = 0.7;
                    g = 0.55;
                    b = 0.96;
                }
                2 => {
                    r = 0.45;
                    g = 0.96;
                    b = 0.95;
                }
                3 => {
                    r = 0.5;
                    g = 0.96;
                    b = 0.62;
                }
                4 => {
                    r = 0.47;
                    g = 0.69;
                    b = 0.95;
                }
                5 => {
                    r = 0.92;
                    g = 0.57;
                    b = 0.51;
                }
                _ => {}
            },
            262 => {
                r = 0.75;
                b = 0.75;
            }
            263 => {
                r = 0.75;
                g = 0.75;
            }
            264 => {
                b = 0.75;
            }
            265 => {
                g = 0.75;
            }
            266 => {
                r = 0.75;
            }
            267 => {
                r = 0.75;
                g = 0.75;
                b = 0.75;
            }
            268 => {
                r = 0.75;
                g = 0.375;
            }
            237 => {
                r = 0.1;
                g = 0.1;
            }
            238 => {
                if (c[0] as f64) < 0.5 {
                    c[0] = 0.5;
                }
                if (c[2] as f64) < 0.5 {
                    c[2] = 0.5;
                }
            }
            235 => {
                if (c[0] as f64) < 0.6 {
                    c[0] = 0.6;
                }
                if (c[1] as f64) < 0.6 {
                    c[1] = 0.6;
                }
            }
            405 => {
                if (tile.frame_x as i32) < 54 {
                    let mut num26: f32 = (rng.next_range(28, 42) as f32) * 0.005;
                    num26 += ((270 - env.anim.mouse_text_color as i32) as f32) / 700.0;
                    match tile.frame_x as i32 / 54 {
                        1 => {
                            r = 0.7;
                            g = 1.0;
                            b = 0.5;
                        }
                        2 => {
                            r = (0.5 * vs.demon_torch) + (1.0 * (1.0 - vs.demon_torch));
                            g = 0.3;
                            b = (1.0 * vs.demon_torch) + (0.5 * (1.0 - vs.demon_torch));
                        }
                        3 => {
                            r = 0.45;
                            g = 0.75;
                            b = 1.0;
                        }
                        4 => {
                            r = 1.15;
                            g = 1.15;
                            b = 0.5;
                        }
                        5 => {
                            r = (env.anim.disco[0] as f32) / 255.0;
                            g = (env.anim.disco[1] as f32) / 255.0;
                            b = (env.anim.disco[2] as f32) / 255.0;
                        }
                        _ => {
                            r = 0.9;
                            g = 0.3;
                            b = 0.1;
                        }
                    }
                    r += num26;
                    g += num26;
                    b += num26;
                }
            }
            215 => {
                if (tile.frame_y as i32) < 36 {
                    let mut num25: f32 = (rng.next_range(28, 42) as f32) * 0.005;
                    num25 += ((270 - env.anim.mouse_text_color as i32) as f32) / 700.0;
                    match tile.frame_x as i32 / 54 {
                        1 => {
                            r = 0.7;
                            g = 1.0;
                            b = 0.5;
                        }
                        2 => {
                            r = (0.5 * vs.demon_torch) + (1.0 * (1.0 - vs.demon_torch));
                            g = 0.3;
                            b = (1.0 * vs.demon_torch) + (0.5 * (1.0 - vs.demon_torch));
                        }
                        3 => {
                            r = 0.45;
                            g = 0.75;
                            b = 1.0;
                        }
                        4 => {
                            r = 1.15;
                            g = 1.15;
                            b = 0.5;
                        }
                        5 => {
                            r = (env.anim.disco[0] as f32) / 255.0;
                            g = (env.anim.disco[1] as f32) / 255.0;
                            b = (env.anim.disco[2] as f32) / 255.0;
                        }
                        6 => {
                            r = 0.75;
                            g = 1.2824999;
                            b = 1.2;
                        }
                        7 => {
                            r = 0.95;
                            g = 0.65;
                            b = 1.3;
                        }
                        8 => {
                            r = 1.4;
                            g = 0.85;
                            b = 0.55;
                        }
                        9 => {
                            r = 0.25;
                            g = 1.3;
                            b = 0.8;
                        }
                        10 => {
                            r = 0.95;
                            g = 0.4;
                            b = 1.4;
                        }
                        11 => {
                            r = 1.4;
                            g = 0.7;
                            b = 0.5;
                        }
                        12 => {
                            r = 1.25;
                            g = 0.6;
                            b = 1.2;
                        }
                        13 => {
                            r = 0.75;
                            g = 1.45;
                            b = 0.9;
                        }
                        14 => {
                            r = 0.25;
                            g = 0.65;
                            b = 1.0;
                        }
                        15 => {
                            let t = torch_color(env, vs, 23);
                            r = t[0];
                            g = t[1];
                            b = t[2];
                        }
                        _ => {
                            r = 0.9;
                            g = 0.3;
                            b = 0.1;
                        }
                    }
                    r += num25;
                    g += num25;
                    b += num25;
                }
            }
            92 => {
                if tile.frame_y as i32 <= 18 && tile.frame_x as i32 == 0 {
                    r = 1.0;
                    g = 1.0;
                    b = 1.0;
                }
            }
            592 => {
                if tile.frame_y as i32 > 0 {
                    let mut num24: f32 = (rng.next_range(28, 42) as f32) * 0.005;
                    num24 += ((270 - env.anim.mouse_text_color as i32) as f32) / 700.0;
                    r = 1.35;
                    g = 0.45;
                    b = 0.15;
                    r += num24;
                    g += num24;
                    b += num24;
                }
            }
            593 => {
                if (tile.frame_x as i32) < 18 {
                    r = 0.8;
                    g = 0.3;
                    b = 0.1;
                }
            }
            594 => {
                if (tile.frame_x as i32) < 36 {
                    r = 0.8;
                    g = 0.3;
                    b = 0.1;
                }
            }
            548 => {
                if (tile.frame_x as i32 / 54) >= 7 {
                    r = 0.7;
                    g = 0.3;
                    b = 0.2;
                }
            }
            613 | 614 => {
                r = 0.7;
                g = 0.3;
                b = 0.2;
            }
            93 => 's128: {
                if tile.frame_x as i32 != 0 {
                    break 's128;
                }
                match tile.frame_y as i32 / 54 {
                    1 => {
                        r = 0.95;
                        g = 0.95;
                        b = 0.5;
                    }
                    2 => {
                        r = 0.85;
                        g = 0.6;
                        b = 1.0;
                    }
                    3 => {
                        r = 0.75;
                        g = 1.0;
                        b = 0.6;
                    }
                    4 | 5 => {
                        r = 0.75;
                        g = 0.85;
                        b = 1.0;
                    }
                    6 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    7 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    9 => {
                        r = 1.0;
                        g = 1.0;
                        b = 0.7;
                    }
                    10 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    12 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    13 => {
                        r = 1.0;
                        g = 1.0;
                        b = 0.6;
                    }
                    14 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    18 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    19 => {
                        if tile.color() as i32 == 0 {
                            r = 0.37;
                            g = 0.8;
                            b = 1.0;
                        } else {
                            flag = true;
                        }
                    }
                    20 => {
                        r = 0.0;
                        g = 0.9;
                        b = 1.0;
                    }
                    21 => {
                        r = 0.25;
                        g = 0.7;
                        b = 1.0;
                    }
                    23 => {
                        r = (0.5 * vs.demon_torch) + (1.0 * (1.0 - vs.demon_torch));
                        g = 0.3;
                        b = (1.0 * vs.demon_torch) + (0.5 * (1.0 - vs.demon_torch));
                    }
                    24 => {
                        r = 0.35;
                        g = 0.5;
                        b = 0.3;
                    }
                    25 => {
                        r = 0.34;
                        g = 0.4;
                        b = 0.31;
                    }
                    26 => {
                        r = 0.25;
                        g = 0.32;
                        b = 0.5;
                    }
                    29 => {
                        r = 0.9;
                        g = 0.75;
                        b = 1.0;
                    }
                    30 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    31 => {
                        let vector10: [f32; 3] =
                            scale(to_vector3(hsl_to_rgb((vs.demon_torch * 0.12) + 0.69, 1.0, 0.75)), 1.2);
                        r = vector10[0];
                        g = vector10[1];
                        b = vector10[2];
                    }
                    32 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    33 => {
                        r = 0.55;
                        g = 0.45;
                        b = 0.95;
                    }
                    34 => {
                        r = 1.0;
                        g = 0.6;
                        b = 0.1;
                    }
                    35 => {
                        r = 0.3;
                        g = 0.75;
                        b = 0.55;
                    }
                    36 => {
                        r = 0.9;
                        g = 0.55;
                        b = 0.7;
                    }
                    37 => {
                        r = 0.55;
                        g = 0.85;
                        b = 1.0;
                    }
                    38 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    39 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    40 => {
                        r = 0.4;
                        g = 0.8;
                        b = 0.9;
                    }
                    41 => {
                        r = 1.0;
                        g = 1.0;
                        b = 1.0;
                    }
                    42 => {
                        r = 0.95;
                        g = 0.5;
                        b = 0.4;
                    }
                    43 => {
                        let vector9: [f32; 4] = scale(shimmer_base_color(vs, x as f32, y as f32), 1.5);
                        r = xna_clamp(vector9[0], 0.0, 1.0);
                        g = xna_clamp(vector9[1], 0.0, 1.0);
                        b = xna_clamp(vector9[2], 0.0, 1.0);
                    }
                    44 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    45 => {
                        r = 1.0;
                        g = 2.0 / 3.0;
                        b = 198.0 / 255.0;
                    }
                    46 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    47 => {
                        r = 243.0 / 255.0;
                        g = 231.0 / 255.0;
                        b = 92.0 / 255.0;
                    }
                    48 => {
                        r = 162.0 / 255.0;
                        g = 128.0 / 255.0;
                        b = 1.0;
                    }
                    49 => {
                        r = 1.0;
                        g = 100.0 / 255.0;
                        b = 100.0 / 255.0;
                    }
                    50 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    51 => {
                        r = 2.0 / 3.0;
                        g = 180.0 / 255.0;
                        b = 1.0;
                    }
                    52 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    53 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.75;
                    }
                    54 => {
                        r = 1.0;
                        g = 0.85499996;
                        b = 0.585;
                    }
                    55 => {
                        r = 0.5;
                        g = 0.9;
                        b = 1.0;
                        flag = true;
                    }
                    56 => {
                        r = 1.0;
                        g = 0.9;
                        b = 0.9;
                    }
                    57 => {
                        r = 180.0 / 255.0;
                        g = 230.0 / 255.0;
                        b = 1.0;
                    }
                    58 => {
                        r = 150.0 / 255.0;
                        g = 235.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    59 => {
                        r = 2.0 / 3.0;
                        g = 245.0 / 255.0;
                        b = 1.0;
                    }
                    60 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    61 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    62 => {
                        r = 235.0 / 255.0;
                        g = 105.0 / 255.0;
                        b = 1.0;
                    }
                    63 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    64 => {
                        r = 215.0 / 255.0;
                        g = 175.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    _ => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                }
            }
            96 => {
                if tile.frame_x as i32 >= 36 {
                    r = 0.5;
                    g = 0.35;
                    b = 0.1;
                }
            }
            98 => {
                if tile.frame_y as i32 == 0 {
                    r = 1.0;
                    g = 0.97;
                    b = 0.85;
                }
            }
            4 => {
                if (tile.frame_x as i32) < 66 {
                    let t = torch_color(env, vs, tile.frame_y as i32 / 22);
                    r = t[0];
                    g = t[1];
                    b = t[2];
                }
            }
            372 => {
                if tile.frame_x as i32 == 0 {
                    r = 0.9;
                    g = 0.1;
                    b = 0.75;
                }
            }
            646 => {
                if tile.frame_x as i32 == 0 {
                    r = 0.2;
                    g = 0.3;
                    b = 0.32;
                }
            }
            33 => 's190: {
                if tile.frame_x as i32 != 0 {
                    break 's190;
                }
                match tile.frame_y as i32 / 22 {
                    0 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    1 => {
                        r = 0.55;
                        g = 0.85;
                        b = 0.35;
                    }
                    2 => {
                        r = 0.65;
                        g = 0.95;
                        b = 0.5;
                    }
                    3 => {
                        r = 0.2;
                        g = 0.75;
                        b = 1.0;
                    }
                    5 => {
                        r = 0.85;
                        g = 0.6;
                        b = 1.0;
                    }
                    7 | 8 => {
                        r = 0.75;
                        g = 0.85;
                        b = 1.0;
                    }
                    9 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    10 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    14 => {
                        r = 1.0;
                        g = 1.0;
                        b = 0.6;
                    }
                    15 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    18 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    19 => {
                        if tile.color() as i32 == 0 {
                            r = 0.37;
                            g = 0.8;
                            b = 1.0;
                        } else {
                            flag = true;
                        }
                    }
                    20 => {
                        r = 0.0;
                        g = 0.9;
                        b = 1.0;
                    }
                    21 => {
                        r = 0.25;
                        g = 0.7;
                        b = 1.0;
                    }
                    23 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    24 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    25 => {
                        r = (0.5 * vs.demon_torch) + (1.0 * (1.0 - vs.demon_torch));
                        g = 0.3;
                        b = (1.0 * vs.demon_torch) + (0.5 * (1.0 - vs.demon_torch));
                    }
                    28 => {
                        r = 0.9;
                        g = 0.75;
                        b = 1.0;
                    }
                    29 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    30 => {
                        let vector8: [f32; 3] =
                            scale(to_vector3(hsl_to_rgb((vs.demon_torch * 0.12) + 0.69, 1.0, 0.75)), 1.2);
                        r = vector8[0];
                        g = vector8[1];
                        b = vector8[2];
                    }
                    31 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    32 => {
                        r = 0.55;
                        g = 0.45;
                        b = 0.95;
                    }
                    33 => {
                        r = 1.0;
                        g = 0.6;
                        b = 0.1;
                    }
                    34 => {
                        r = 0.3;
                        g = 0.75;
                        b = 0.55;
                    }
                    35 => {
                        r = 0.9;
                        g = 0.55;
                        b = 0.7;
                    }
                    36 => {
                        r = 0.55;
                        g = 0.85;
                        b = 1.0;
                    }
                    37 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    38 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    39 => {
                        r = 0.4;
                        g = 0.8;
                        b = 0.9;
                    }
                    40 => {
                        r = 1.0;
                        g = 1.0;
                        b = 1.0;
                    }
                    41 => {
                        r = 0.95;
                        g = 0.5;
                        b = 0.4;
                    }
                    42 => {
                        let vector7: [f32; 4] = scale(shimmer_base_color(vs, x as f32, y as f32), 1.5);
                        r = xna_clamp(vector7[0], 0.0, 1.0);
                        g = xna_clamp(vector7[1], 0.0, 1.0);
                        b = xna_clamp(vector7[2], 0.0, 1.0);
                    }
                    43 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    44 => {
                        r = 1.0;
                        g = 2.0 / 3.0;
                        b = 198.0 / 255.0;
                    }
                    45 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    46 => {
                        r = 243.0 / 255.0;
                        g = 231.0 / 255.0;
                        b = 92.0 / 255.0;
                    }
                    47 => {
                        r = 162.0 / 255.0;
                        g = 128.0 / 255.0;
                        b = 1.0;
                    }
                    48 => {
                        r = 1.0;
                        g = 100.0 / 255.0;
                        b = 100.0 / 255.0;
                    }
                    49 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    50 => {
                        r = 2.0 / 3.0;
                        g = 180.0 / 255.0;
                        b = 1.0;
                    }
                    51 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    52 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.75;
                    }
                    53 => {
                        r = 1.0;
                        g = 0.85499996;
                        b = 0.585;
                    }
                    54 => {
                        r = 0.5;
                        g = 0.9;
                        b = 1.0;
                        flag = true;
                    }
                    55 => {
                        r = 1.0;
                        g = 0.9;
                        b = 0.9;
                    }
                    56 => {
                        r = 180.0 / 255.0;
                        g = 230.0 / 255.0;
                        b = 1.0;
                    }
                    57 => {
                        r = 150.0 / 255.0;
                        g = 235.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    58 => {
                        r = 2.0 / 3.0;
                        g = 245.0 / 255.0;
                        b = 1.0;
                    }
                    59 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    60 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    61 => {
                        r = 235.0 / 255.0;
                        g = 105.0 / 255.0;
                        b = 1.0;
                    }
                    62 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    63 => {
                        r = 215.0 / 255.0;
                        g = 175.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    _ => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                }
            }
            174 => {
                if tile.frame_x as i32 == 0 {
                    r = 1.0;
                    g = 0.95;
                    b = 0.65;
                }
            }
            100 | 173 => 's246: {
                if tile.frame_x as i32 >= 36 {
                    break 's246;
                }
                match tile.frame_y as i32 / 36 {
                    1 => {
                        r = 0.95;
                        g = 0.95;
                        b = 0.5;
                    }
                    2 => {
                        r = 0.85;
                        g = 0.6;
                        b = 1.0;
                    }
                    3 => {
                        r = 1.0;
                        g = 0.6;
                        b = 0.6;
                    }
                    5 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    6 | 7 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    8 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    9 => {
                        r = 0.75;
                        g = 0.85;
                        b = 1.0;
                    }
                    11 => {
                        r = 1.0;
                        g = 1.0;
                        b = 0.7;
                    }
                    12 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    13 => {
                        r = 1.0;
                        g = 1.0;
                        b = 0.6;
                    }
                    14 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    18 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    19 => {
                        if tile.color() as i32 == 0 {
                            r = 0.37;
                            g = 0.8;
                            b = 1.0;
                        } else {
                            flag = true;
                        }
                    }
                    20 => {
                        r = 0.0;
                        g = 0.9;
                        b = 1.0;
                    }
                    21 => {
                        r = 0.25;
                        g = 0.7;
                        b = 1.0;
                    }
                    25 => {
                        r = (0.5 * vs.demon_torch) + (1.0 * (1.0 - vs.demon_torch));
                        g = 0.3;
                        b = (1.0 * vs.demon_torch) + (0.5 * (1.0 - vs.demon_torch));
                    }
                    22 => {
                        r = 0.35;
                        g = 0.5;
                        b = 0.3;
                    }
                    23 => {
                        r = 0.34;
                        g = 0.4;
                        b = 0.31;
                    }
                    24 => {
                        r = 0.25;
                        g = 0.32;
                        b = 0.5;
                    }
                    29 => {
                        r = 0.9;
                        g = 0.75;
                        b = 1.0;
                    }
                    30 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    31 => {
                        let vector6: [f32; 3] =
                            scale(to_vector3(hsl_to_rgb((vs.demon_torch * 0.12) + 0.69, 1.0, 0.75)), 1.2);
                        r = vector6[0];
                        g = vector6[1];
                        b = vector6[2];
                    }
                    32 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    33 => {
                        r = 0.55;
                        g = 0.45;
                        b = 0.95;
                    }
                    34 => {
                        r = 1.0;
                        g = 0.6;
                        b = 0.1;
                    }
                    35 => {
                        r = 0.3;
                        g = 0.75;
                        b = 0.55;
                    }
                    36 => {
                        r = 0.9;
                        g = 0.55;
                        b = 0.7;
                    }
                    37 => {
                        r = 0.55;
                        g = 0.85;
                        b = 1.0;
                    }
                    38 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    39 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    40 => {
                        r = 0.4;
                        g = 0.8;
                        b = 0.9;
                    }
                    41 => {
                        r = 1.0;
                        g = 1.0;
                        b = 1.0;
                    }
                    42 => {
                        r = 0.95;
                        g = 0.5;
                        b = 0.4;
                    }
                    43 => {
                        let vector5: [f32; 4] = scale(shimmer_base_color(vs, x as f32, y as f32), 1.5);
                        r = xna_clamp(vector5[0], 0.0, 1.0);
                        g = xna_clamp(vector5[1], 0.0, 1.0);
                        b = xna_clamp(vector5[2], 0.0, 1.0);
                    }
                    44 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    45 => {
                        r = 1.0;
                        g = 2.0 / 3.0;
                        b = 198.0 / 255.0;
                    }
                    46 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    47 => {
                        r = 243.0 / 255.0;
                        g = 231.0 / 255.0;
                        b = 92.0 / 255.0;
                    }
                    48 => {
                        r = 162.0 / 255.0;
                        g = 128.0 / 255.0;
                        b = 1.0;
                    }
                    49 => {
                        r = 1.0;
                        g = 100.0 / 255.0;
                        b = 100.0 / 255.0;
                    }
                    50 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    51 => {
                        r = 2.0 / 3.0;
                        g = 180.0 / 255.0;
                        b = 1.0;
                    }
                    52 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    53 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.75;
                    }
                    54 => {
                        r = 1.0;
                        g = 0.85499996;
                        b = 0.585;
                    }
                    55 => {
                        r = 0.5;
                        g = 0.9;
                        b = 1.0;
                        flag = true;
                    }
                    56 => {
                        r = 1.0;
                        g = 0.9;
                        b = 0.9;
                    }
                    57 => {
                        r = 180.0 / 255.0;
                        g = 230.0 / 255.0;
                        b = 1.0;
                    }
                    58 => {
                        r = 150.0 / 255.0;
                        g = 235.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    59 => {
                        r = 2.0 / 3.0;
                        g = 245.0 / 255.0;
                        b = 1.0;
                    }
                    60 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    61 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    62 => {
                        r = 235.0 / 255.0;
                        g = 105.0 / 255.0;
                        b = 1.0;
                    }
                    63 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    64 => {
                        r = 215.0 / 255.0;
                        g = 175.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    _ => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                }
            }
            34 => 's303: {
                if (tile.frame_x as i32 % 108) >= 54 {
                    break 's303;
                }
                let num23: i32 = tile.frame_y as i32 / 54;
                match num23 + (37 * (tile.frame_x as i32 / 108)) {
                    7 => {
                        r = 0.95;
                        g = 0.95;
                        b = 0.5;
                    }
                    8 => {
                        r = 0.85;
                        g = 0.6;
                        b = 1.0;
                    }
                    9 => {
                        r = 1.0;
                        g = 0.6;
                        b = 0.6;
                    }
                    12 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    13 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    11 | 17 => {
                        r = 0.75;
                        g = 0.85;
                        b = 1.0;
                    }
                    15 => {
                        r = 1.0;
                        g = 1.0;
                        b = 0.7;
                    }
                    16 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    18 => {
                        r = 1.0;
                        g = 1.0;
                        b = 0.6;
                    }
                    19 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    23 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    24 => {
                        if tile.color() as i32 == 0 {
                            r = 0.37;
                            g = 0.8;
                            b = 1.0;
                        } else {
                            flag = true;
                        }
                    }
                    25 => {
                        r = 0.0;
                        g = 0.9;
                        b = 1.0;
                    }
                    26 => {
                        r = 0.25;
                        g = 0.7;
                        b = 1.0;
                    }
                    27 => {
                        r = 0.55;
                        g = 0.85;
                        b = 0.35;
                    }
                    28 => {
                        r = 0.65;
                        g = 0.95;
                        b = 0.5;
                    }
                    29 => {
                        r = 0.2;
                        g = 0.75;
                        b = 1.0;
                    }
                    30 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    32 => {
                        r = (0.5 * vs.demon_torch) + (1.0 * (1.0 - vs.demon_torch));
                        g = 0.3;
                        b = (1.0 * vs.demon_torch) + (0.5 * (1.0 - vs.demon_torch));
                    }
                    35 => {
                        r = 0.9;
                        g = 0.75;
                        b = 1.0;
                    }
                    36 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    37 => {
                        let vector4: [f32; 3] =
                            scale(to_vector3(hsl_to_rgb((vs.demon_torch * 0.12) + 0.69, 1.0, 0.75)), 1.2);
                        r = vector4[0];
                        g = vector4[1];
                        b = vector4[2];
                    }
                    38 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    39 => {
                        r = 0.55;
                        g = 0.45;
                        b = 0.95;
                    }
                    40 => {
                        r = 1.0;
                        g = 0.6;
                        b = 0.1;
                    }
                    41 => {
                        r = 0.3;
                        g = 0.75;
                        b = 0.55;
                    }
                    42 => {
                        r = 0.9;
                        g = 0.55;
                        b = 0.7;
                    }
                    43 => {
                        r = 0.55;
                        g = 0.85;
                        b = 1.0;
                    }
                    44 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    45 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    46 => {
                        r = 0.4;
                        g = 0.8;
                        b = 0.9;
                    }
                    47 => {
                        r = 1.0;
                        g = 1.0;
                        b = 1.0;
                    }
                    48 => {
                        r = 0.95;
                        g = 0.5;
                        b = 0.4;
                    }
                    49 => {
                        let vector3: [f32; 4] = scale(shimmer_base_color(vs, x as f32, y as f32), 1.5);
                        r = xna_clamp(vector3[0], 0.0, 1.0);
                        g = xna_clamp(vector3[1], 0.0, 1.0);
                        b = xna_clamp(vector3[2], 0.0, 1.0);
                    }
                    50 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    51 => {
                        r = 1.0;
                        g = 2.0 / 3.0;
                        b = 198.0 / 255.0;
                    }
                    52 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    53 => {
                        r = 243.0 / 255.0;
                        g = 231.0 / 255.0;
                        b = 92.0 / 255.0;
                    }
                    54 => {
                        r = 162.0 / 255.0;
                        g = 128.0 / 255.0;
                        b = 1.0;
                    }
                    55 => {
                        r = 1.0;
                        g = 100.0 / 255.0;
                        b = 100.0 / 255.0;
                    }
                    56 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    57 => {
                        r = 2.0 / 3.0;
                        g = 180.0 / 255.0;
                        b = 1.0;
                    }
                    58 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    59 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.75;
                    }
                    60 => {
                        r = 1.0;
                        g = 0.85499996;
                        b = 0.585;
                    }
                    61 => {
                        r = 0.5;
                        g = 0.9;
                        b = 1.0;
                        flag = true;
                    }
                    62 => {
                        r = 1.0;
                        g = 0.9;
                        b = 0.9;
                    }
                    63 => {
                        r = 180.0 / 255.0;
                        g = 230.0 / 255.0;
                        b = 1.0;
                    }
                    64 => {
                        r = 150.0 / 255.0;
                        g = 235.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    65 => {
                        r = 2.0 / 3.0;
                        g = 245.0 / 255.0;
                        b = 1.0;
                    }
                    66 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    67 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    68 => {
                        r = 235.0 / 255.0;
                        g = 105.0 / 255.0;
                        b = 1.0;
                    }
                    69 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    70 => {
                        r = 215.0 / 255.0;
                        g = 175.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    _ => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.8;
                    }
                }
            }
            35 => {
                if (tile.frame_x as i32) < 36 {
                    r = 0.75;
                    g = 0.6;
                    b = 0.3;
                }
            }
            95 => {
                if (tile.frame_x as i32) < 36 {
                    r = 1.0;
                    g = 0.95;
                    b = 0.8;
                }
            }
            17 | 133 | 302 => {
                r = 0.83;
                g = 0.6;
                b = 0.5;
            }
            77 => {
                r = 0.75;
                g = 0.45;
                b = 0.25;
            }
            37 => {
                let num22: f32 = (rng.next_range(95, 106) as f32) * 0.01;
                r = 0.56 * num22;
                g = 0.43 * num22;
                b = 0.15 * num22;
            }
            22 | 140 => {
                if tile.color() as i32 != 27 && tile.color() as i32 != 26 {
                    r = 0.12;
                }
                g = 0.07;
                b = 0.32;
            }
            171 => {
                if (tile.frame_x as i32) < 10 {
                    x -= tile.frame_x as i32;
                    y -= tile.frame_y as i32;
                }
                match (w.tile(x, y).frame_y as i32 & 0x3C00) >> 10 {
                    1 => {
                        r = 0.1;
                        g = 0.1;
                        b = 0.1;
                    }
                    2 => {
                        r = 0.2;
                    }
                    3 => {
                        g = 0.2;
                    }
                    4 => {
                        b = 0.2;
                    }
                    5 => {
                        r = 0.125;
                        g = 0.125;
                    }
                    6 => {
                        r = 0.2;
                        g = 0.1;
                    }
                    7 => {
                        r = 0.125;
                        g = 0.125;
                    }
                    8 => {
                        r = 0.08;
                        g = 0.175;
                    }
                    9 => {
                        g = 0.125;
                        b = 0.125;
                    }
                    10 => {
                        r = 0.125;
                        b = 0.125;
                    }
                    11 => {
                        r = 0.1;
                        g = 0.1;
                        b = 0.2;
                    }
                    _ => {
                        b = 0.0;
                        g = b;
                        r = g;
                    }
                }
                r *= 0.5;
                g *= 0.5;
                b *= 0.5;
            }
            204 | 347 => {
                if tile.color() as i32 != 27 && tile.color() as i32 != 26 {
                    r = 0.35;
                }
            }
            42 => 's380: {
                if tile.frame_x as i32 != 0 {
                    break 's380;
                }
                match tile.frame_y as i32 / 36 {
                    0 => {
                        r = 0.7;
                        g = 0.65;
                        b = 0.55;
                    }
                    1 => {
                        r = 0.9;
                        g = 0.75;
                        b = 0.6;
                    }
                    2 => {
                        r = 0.8;
                        g = 0.6;
                        b = 0.6;
                    }
                    3 => {
                        r = 0.65;
                        g = 0.5;
                        b = 0.2;
                    }
                    4 => {
                        r = 0.5;
                        g = 0.7;
                        b = 0.4;
                    }
                    5 => {
                        r = 0.9;
                        g = 0.4;
                        b = 0.2;
                    }
                    6 => {
                        r = 0.7;
                        g = 0.75;
                        b = 0.3;
                    }
                    7 => {
                        let num13: f32 = vs.demon_torch * 0.2;
                        r = 0.9 - num13;
                        g = 0.9 - num13;
                        b = 0.7 + num13;
                    }
                    8 => {
                        r = 0.75;
                        g = 0.6;
                        b = 0.3;
                    }
                    9 => {
                        r = 1.0;
                        g = 0.3;
                        b = 0.5;
                        b += vs.demon_torch * 0.2;
                        r -= vs.demon_torch * 0.1;
                        g -= vs.demon_torch * 0.2;
                    }
                    11 => {
                        r = 0.85;
                        g = 0.6;
                        b = 1.0;
                    }
                    14 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    15 | 16 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    17 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    18 => {
                        r = 0.75;
                        g = 0.85;
                        b = 1.0;
                    }
                    21 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    22 => {
                        r = 1.0;
                        g = 1.0;
                        b = 0.6;
                    }
                    23 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    27 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    28 => {
                        if tile.color() as i32 == 0 {
                            r = 0.37;
                            g = 0.8;
                            b = 1.0;
                        } else {
                            flag = true;
                        }
                    }
                    29 => {
                        r = 0.0;
                        g = 0.9;
                        b = 1.0;
                    }
                    30 => {
                        r = 0.25;
                        g = 0.7;
                        b = 1.0;
                    }
                    32 => {
                        r = (0.5 * vs.demon_torch) + (1.0 * (1.0 - vs.demon_torch));
                        g = 0.3;
                        b = (1.0 * vs.demon_torch) + (0.5 * (1.0 - vs.demon_torch));
                    }
                    35 => {
                        r = 0.7;
                        g = 0.6;
                        b = 0.9;
                    }
                    36 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    37 => {
                        let vector2: [f32; 3] =
                            scale(to_vector3(hsl_to_rgb((vs.demon_torch * 0.12) + 0.69, 1.0, 0.75)), 1.2);
                        r = vector2[0];
                        g = vector2[1];
                        b = vector2[2];
                    }
                    38 => {
                        r = 1.0;
                        g = 0.97;
                        b = 0.85;
                    }
                    39 => {
                        r = 0.55;
                        g = 0.45;
                        b = 0.95;
                    }
                    40 => {
                        r = 1.0;
                        g = 0.6;
                        b = 0.1;
                    }
                    41 => {
                        r = 0.3;
                        g = 0.75;
                        b = 0.55;
                    }
                    42 => {
                        r = 0.9;
                        g = 0.55;
                        b = 0.7;
                    }
                    43 => {
                        r = 0.55;
                        g = 0.85;
                        b = 1.0;
                    }
                    44 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    45 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    46 => {
                        r = 0.4;
                        g = 0.8;
                        b = 0.9;
                    }
                    47 => {
                        r = 1.0;
                        g = 1.0;
                        b = 1.0;
                    }
                    48 => {
                        r = 0.95;
                        g = 0.5;
                        b = 0.4;
                    }
                    49 => {
                        let vector: [f32; 4] = scale(shimmer_base_color(vs, x as f32, y as f32), 1.5);
                        r = xna_clamp(vector[0], 0.0, 1.0);
                        g = xna_clamp(vector[1], 0.0, 1.0);
                        b = xna_clamp(vector[2], 0.0, 1.0);
                    }
                    50 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    51 => {
                        r = 1.0;
                        g = 2.0 / 3.0;
                        b = 198.0 / 255.0;
                    }
                    52 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    53 => {
                        r = 243.0 / 255.0;
                        g = 231.0 / 255.0;
                        b = 92.0 / 255.0;
                    }
                    54 => {
                        r = 162.0 / 255.0;
                        g = 128.0 / 255.0;
                        b = 1.0;
                    }
                    55 => {
                        r = 1.0;
                        g = 100.0 / 255.0;
                        b = 100.0 / 255.0;
                    }
                    56 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    57 => {
                        r = 2.0 / 3.0;
                        g = 180.0 / 255.0;
                        b = 1.0;
                    }
                    58 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    59 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.75;
                    }
                    60 => {
                        r = 1.0;
                        g = 0.85499996;
                        b = 0.585;
                    }
                    61 => {
                        r = 0.5;
                        g = 0.9;
                        b = 1.0;
                        flag = true;
                    }
                    62 => {
                        r = 1.0;
                        g = 0.9;
                        b = 0.9;
                    }
                    63 => {
                        r = 180.0 / 255.0;
                        g = 230.0 / 255.0;
                        b = 1.0;
                    }
                    64 => {
                        r = 150.0 / 255.0;
                        g = 235.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    65 => {
                        r = 2.0 / 3.0;
                        g = 245.0 / 255.0;
                        b = 1.0;
                    }
                    66 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    67 => {
                        r = 1.0;
                        g = 0.95;
                        b = 0.65;
                    }
                    68 => {
                        r = 235.0 / 255.0;
                        g = 105.0 / 255.0;
                        b = 1.0;
                    }
                    69 => {
                        r = 190.0 / 255.0;
                        g = 190.0 / 255.0;
                        b = 1.0;
                    }
                    70 => {
                        r = 215.0 / 255.0;
                        g = 175.0 / 255.0;
                        b = 245.0 / 255.0;
                    }
                    _ => {
                        r = 1.0;
                        g = 1.0;
                        b = 1.0;
                    }
                }
            }
            49 => {
                if tile.frame_x as i32 == 0 {
                    r = 0.0;
                    g = 0.35;
                    b = 0.8;
                }
            }
            519 => {
                if tile.frame_y as i32 == 90 {
                    if tile.color() as i32 == 0 {
                        let mut num11: f32 = (rng.next_range(28, 42) as f32) * 0.005;
                        num11 += ((270 - env.anim.mouse_text_color as i32) as f32) / 1000.0;
                        r = 0.1;
                        g = 0.2 + (num11 / 2.0);
                        b = 0.7 + num11;
                    } else {
                        flag = true;
                    }
                }
            }
            70 | 71 | 72 | 190 | 348 | 349 | 528 | 578 => {
                if tile.tile_type as i32 != 349 || tile.frame_x as i32 >= 36 {
                    let mut num10: f32 = (rng.next_range(28, 42) as f32) * 0.005;
                    num10 += ((270 - env.anim.mouse_text_color as i32) as f32) / 1000.0;
                    if tile.color() as i32 == 0 {
                        r = 0.0;
                        g = 0.2 + (num10 / 2.0);
                        b = 1.0;
                    } else {
                        flag = true;
                    }
                }
            }
            739 => {
                r = 0.35;
                g = 0.63;
                b = 0.7;
                flag = true;
            }
            350 => {
                let num9: f64 = vs.time_for_visual_effects * 0.08;
                r = ((0.0 - (if ((num9 / 6.283) as i32) % 3 == 1 { num9 } else { 0.0 }).cos()) * 0.1 + 0.1) as f32;
                g = r;
                b = g;
            }
            61 | 703 => {
                if tile.frame_x as i32 == 144 {
                    let num6: f32 = 1.0 + (((270 - env.anim.mouse_text_color as i32) as f32) / 400.0);
                    let num7: f32 = 0.8 - (((270 - env.anim.mouse_text_color as i32) as f32) / 400.0);
                    r = 0.42 * num7;
                    g = 0.81 * num6;
                    b = 0.52 * num7;
                }
            }
            26 | 31 | 695 | 696 => {
                if (tile.tile_type as i32 == 31 || tile.tile_type as i32 == 696) && tile.frame_x as i32 >= 36
                    || (tile.tile_type as i32 == 26 || tile.tile_type as i32 == 695) && tile.frame_x as i32 >= 54
                {
                    let num4: f32 = (rng.next_range(-5, 6) as f32) * 0.0025;
                    r = 0.5 + (num4 * 2.0);
                    g = 0.2 + num4;
                    b = 0.1;
                } else {
                    let num5: f32 = (rng.next_range(-5, 6) as f32) * 0.0025;
                    r = 0.31 + num5;
                    g = 0.1;
                    b = 0.44 + (num5 * 2.0);
                }
            }
            699 => {
                r = 0.4;
                g = 0.2;
                b = 0.15;
            }
            84 => {
                let num2: i32 = tile.frame_x as i32 / 18;
                // Vanilla initialises num3 to 0 although every reading case assigns it first.
                #[allow(unused_assignments)]
                let mut num3: f32 = 0.0;
                match num2 {
                    2 => {
                        num3 = ((270 - env.anim.mouse_text_color as i32) as f32) / 400.0;
                        if num3 > 1.0 {
                            num3 = 1.0;
                        } else if num3 < 0.0 {
                            num3 = 0.0;
                        }
                        r = num3 * 1.4;
                        g = num3 * 1.2;
                        b = num3 / 2.0;
                    }
                    5 => {
                        num3 = 0.9;
                        r = num3;
                        g = num3 * 0.8;
                        b = num3 * 0.2;
                    }
                    6 => {
                        num3 = 0.08;
                        g = num3 * 0.8;
                        b = num3;
                    }
                    _ => {}
                }
            }
            83 => {
                if tile.frame_x as i32 == 18 && !vs.day_time {
                    r = 0.1;
                    g = 0.4;
                    b = 0.6;
                }
                if tile.frame_x as i32 == 90 && !vs.raining && vs.time > 40500.0 {
                    r = 0.9;
                    g = 0.72;
                    b = 0.18;
                }
            }
            126 => {
                if (tile.frame_x as i32) < 36 {
                    r = (env.anim.disco[0] as f32) / 255.0;
                    g = (env.anim.disco[1] as f32) / 255.0;
                    b = (env.anim.disco[2] as f32) / 255.0;
                }
            }
            125 => {
                let mut num: f32 = (rng.next_range(28, 42) as f32) * 0.01;
                num += ((270 - env.anim.mouse_text_color as i32) as f32) / 800.0;
                c[1] = 0.3 * num;
                g = c[1];
                c[2] = 0.6 * num;
                b = c[2];
            }
            129 => match (tile.frame_x as i32 / 18) % 3 {
                0 => {
                    r = 0.0;
                    g = 0.05;
                    b = 0.25;
                }
                1 => {
                    r = 0.2;
                    g = 0.0;
                    b = 0.15;
                }
                2 => {
                    r = 0.1;
                    g = 0.0;
                    b = 0.2;
                }
                _ => {}
            },
            149 => {
                if tile.frame_x as i32 <= 36 {
                    match tile.frame_x as i32 / 18 {
                        0 => {
                            r = 0.1;
                            g = 0.2;
                            b = 0.5;
                        }
                        1 => {
                            r = 0.5;
                            g = 0.1;
                            b = 0.1;
                        }
                        2 => {
                            r = 0.2;
                            g = 0.5;
                            b = 0.1;
                        }
                        _ => {}
                    }
                    r *= (rng.next_range(970, 1031) as f32) * 0.001;
                    g *= (rng.next_range(970, 1031) as f32) * 0.001;
                    b *= (rng.next_range(970, 1031) as f32) * 0.001;
                }
            }
            160 => {
                r = ((env.anim.disco[0] as f32) / 255.0) * 0.25;
                g = ((env.anim.disco[1] as f32) / 255.0) * 0.25;
                b = ((env.anim.disco[2] as f32) / 255.0) * 0.25;
            }
            354 => {
                r = 0.65;
                g = 0.35;
                b = 0.15;
            }
            _ => {}
        }
    }
    if flag && tile.color() as i32 != 0 {
        let color2: [u8; 4] = paint_color(tile.color() as i32);
        r = ((color2[0] as i32) as f32) / 255.0;
        g = ((color2[1] as i32) as f32) / 255.0;
        b = ((color2[2] as i32) as f32) / 255.0;
    }
    if c[0] < r {
        c[0] = r;
    }
    if c[1] < g {
        c[1] = g;
    }
    if c[2] < b {
        c[2] = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(w: &World, t: Tile, x: i32, y: i32, rng: &mut FastRandom) -> [f32; 3] {
        let (env, le) = (DrawEnv::default(), LightEnv::default());
        let mut c = [0.0f32; 3];
        apply_wall_light(w, &env, &le, &t, x, y, rng, &mut c);
        if t.active() {
            apply_tile_light(w, &env, &le, &t, x, y, rng, &mut c);
        }
        c
    }

    fn block(ty: u16, frame_x: i16, frame_y: i16) -> Tile {
        let mut t = Tile {
            tile_type: ty,
            frame_x,
            frame_y,
            ..Tile::default()
        };
        t.set_active(true);
        t
    }

    #[test]
    fn torch_emits_its_torch_id_colour() {
        let w = World::new(20, 20);
        let mut rng = FastRandom::new(5);
        // Frame row 0 is the plain torch (TorchID 0), row 2 the red torch.
        assert_eq!(lit(&w, block(4, 0, 0), 5, 5, &mut rng), [1.0, 0.95, 0.8]);
        assert_eq!(lit(&w, block(4, 0, 44), 5, 5, &mut rng), [1.0, 0.1, 0.1]);
        // frameX >= 66 is the torch turned off.
        assert_eq!(lit(&w, block(4, 66, 0), 5, 5, &mut rng), [0.0; 3]);
        assert_eq!(rng, FastRandom::new(5), "torches draw nothing");
    }

    #[test]
    fn plain_dirt_emits_nothing() {
        let w = World::new(20, 20);
        let mut rng = FastRandom::new(5);
        assert_eq!(lit(&w, block(0, 0, 0), 5, 5, &mut rng), [0.0; 3]);
        assert_eq!(lit(&w, Tile::default(), 5, 5, &mut rng), [0.0; 3]);
    }

    #[test]
    fn lit_walls() {
        let w = World::new(20, 20);
        let mut rng = FastRandom::new(5);
        let wall = |n: u16| Tile {
            wall: n,
            ..Tile::default()
        };
        assert_eq!(lit(&w, wall(155), 5, 5, &mut rng), [0.6, 0.6, 0.6]);
        // 44 is the disco wall: Main.Disco* rests at (255, 0, 0).
        assert_eq!(lit(&w, wall(44), 5, 5, &mut rng), [0.15, 0.0, 0.0]);
        // 175 painted: the paint colour / 765.
        let mut painted = wall(175);
        painted.set_wall_color(1);
        assert_eq!(lit(&w, painted, 5, 5, &mut rng), [255.0 / 765.0, 0.0, 0.0]);
        // A light-blocking tile in front of 182 hides it; a wall light never lowers the colour.
        let mut blocked = block(1, 0, 0);
        blocked.wall = 182;
        assert_eq!(lit(&w, blocked, 5, 5, &mut rng), [0.0; 3]);
        let mut c = [0.5f32, 0.0, 0.0];
        apply_wall_light(
            &w,
            &DrawEnv::default(),
            &LightEnv::default(),
            &wall(182),
            5,
            5,
            &mut rng,
            &mut c,
        );
        assert_eq!(c, [0.5, 0.12, 0.089999996]);
    }

    #[test]
    fn flickering_types_draw_from_the_local_stream() {
        let w = World::new(20, 20);
        // 149 (Christmas lights, frame 0): three Next(970, 1031) factors.
        let mut rng = FastRandom::new(77).with_modifier_xy(5, 5);
        let mut expect = rng;
        let c = lit(&w, block(149, 0, 0), 5, 5, &mut rng);
        let f: Vec<f32> = (0..3).map(|_| expect.next_range(970, 1031) as f32 * 0.001).collect();
        assert_eq!(c, [0.1 * f[0], 0.2 * f[1], 0.5 * f[2]]);
        assert_eq!(rng, expect);
        // Wall 137 (lava wall): one Next(0, 50) before the tile.
        let mut rng = FastRandom::new(3);
        let mut expect = rng;
        let c = lit(
            &w,
            Tile {
                wall: 137,
                ..Tile::default()
            },
            5,
            5,
            &mut rng,
        );
        let mut n = 0.4f32;
        n += (270 - 255) as f32 / 1500.0;
        n += expect.next_range(0, 50) as f32 * 0.0005;
        assert_eq!(c, [n, 0.5 * n, 0.1 * n]);
        assert_eq!(rng, expect);
    }

    #[test]
    fn the_demon_torch_follows_the_pulse() {
        // Main.demonTorch 1 and 0: the two ends of TorchID's demon torch.
        let mut env = DrawEnv::default();
        assert_eq!(torch_light(&env, 7, 1.0), [0.5, 0.3, 1.0]);
        env.anim.demon_torch = 0.0;
        assert_eq!(torch_light(&env, 7, 1.0), [1.0, 0.3, 0.5]);
    }

    #[test]
    fn helpers_match_vanilla() {
        // hslToRgb(0.12, 1, 0.5): the single-player orange portal.
        assert_eq!(portal_color(&SCENE_DEFAULTS, 0, 0), [255, 184, 0, 66]);
        assert_eq!(paint_color(28), [255, 178, 125, 255]);
        assert_eq!(multiply_rgba([230, 230, 230, 0], [255, 0, 128, 255]), [230, 0, 115, 0]);
        assert_eq!(xna_clamp(1.5, 0.0, 1.0), 1.0);
    }
}
