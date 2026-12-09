//! Plan 69 (7f6): the weather's visual parts, ported literally from vanilla (float order and branch order):
//!
//! - `Rain.cs`: `Rain.MakeRain` (the spawn of drops above the screen, DoUpdate), `NewRain` (the slot and the fall velocity),
//!   `Rain.Update` (the fall, the splash dust on a solid or wet tile: it runs inside `DrawRain`, at draw time), and the
//!   `DrawRain` loop (Main.cs 39833-39857: the sprite of each drop, lit at its tile and dimmed by 0.85).
//! - `Main.snowing` (Main.cs 13207-13294): the snow dust that falls over the surface (DoUpdate, the netMode != 2 block).
//! - `Sandstorm.EmitDust` (GameContent/Events/Sandstorm.cs 141-249): the sand dust of a sandstorm (DoUpdate, the same block).
//!
//! The random stream is `Main.rand` for all of them (the rule of VALIDATION_RULES.md: draw-time and tick-time presentation
//! spawns draw from the client's own stream; the sweep seeds it per state). `Dust.NewDust` draws from the same stream (it is
//! [`crate::dust::new_dust`]). The sandstorm's colour choice (`WeightedRandom<Color>`) draws from its own `UnifiedRandom()`
//! in vanilla, seeded by time, so it is not reproducible; the port uses [`WEIGHTED_SEED`]. The sweep gives one colour a
//! nonzero weight, which makes the choice independent of the stream (except a zero draw, which the walk also resolves to the
//! first element; see [`weighted_get`]).
//!
//! Not here: `Main.UpdateWeather` (lightning, the wind's drift, `maxRaining`), `Main.Ambience` (the waterfall and lava sounds),
//! `Dust.UpdateDust` (which sets `Main.snowDust` and `Dust.SandStormCount`; the caller passes their values), `NewRainForced`
//! (no caller in vanilla) and `AmbienceServer` (server-side spawn scheduling; the sky entities it spawns are 7f7a).

use trs_world::rng::UnifiedRandom;

use crate::bg_draw::{color_times, BgDraw, BgLightEnv, Dst, Sheet};
use crate::dust::{self, Color, DustEnv, DustPool, DustWorld, Spawn, TileFlags, Vec2};

/// `Main.maxRain` (`Rain.cs`; `Main.rain` has one more slot, which vanilla never activates).
pub const MAX_RAIN: i32 = 750;

/// The seed of the sandstorm colour walk's own stream (vanilla: `new UnifiedRandom()`, time-seeded).
pub const WEIGHTED_SEED: i32 = 20262210;

/// `Rain` (Rain.cs): one drop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rain {
    pub position: Vec2,
    pub velocity: Vec2,
    pub scale: f32,
    pub rotation: f32,
    pub alpha: i32,
    pub active: bool,
    /// `Rain.type` (the byte: `waterStyle * 3 + Next(3)`).
    pub kind: u8,
}

/// The tile reads the weather makes beyond the dust world's: `Main.tile[x, y].wall`. `None` where vanilla's tile is null.
pub trait WxWorld: DustWorld {
    fn wall(&self, x: i32, y: i32) -> Option<u16>;
}

/// The scalar inputs of the weather functions: `Main`, `Camera`, `SceneMetrics`, `Sandstorm` and `Dust` statics (the probe
/// prints every one of them per state as `[wx-in]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WxEnv {
    /// `FocusHelper.AllowRain` (`GameplayActive`): the DoUpdate spawn and the draw-time update.
    pub allow_rain: bool,
    pub game_paused: bool,
    pub game_menu: bool,
    pub remix_world: bool,
    /// `Main.netMode == 2`.
    pub server: bool,
    pub screen_position: Vec2,
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.MaxWorldViewSize.X`.
    pub max_world_view_x: i32,
    /// `Main.maxScreenW`.
    pub max_scr_w: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    /// `Main.cloudAlpha`.
    pub cloud_alpha: f32,
    /// `Main.windSpeedCurrent`.
    pub wind: f32,
    /// `Main.raining`.
    pub raining: bool,
    pub gfx_quality: f32,
    pub atmo: f32,
    pub water_style: i32,
    /// `SceneMetrics.SnowTileCount`, `SnowTileMax`, `SnowTileThreshold`.
    pub snow_tiles: i32,
    pub snow_tile_max: i32,
    pub snow_threshold: i32,
    /// `SceneMetrics.DesertSandTileCount`.
    pub desert_sand_tiles: i32,
    /// `SceneMetrics.SurfaceAtmospherics` and `ZoneRain`.
    pub surface_atmospherics: bool,
    pub zone_rain: bool,
    /// `Main.shimmerAlpha`.
    pub shimmer_alpha: f32,
    /// `NPC.AnyDanger(quickBossNPCCheck: true)`.
    pub any_danger: bool,
    /// `NPC.IsADeerclopsNearScreen()`.
    pub deerclops: bool,
    /// `Main.player[Main.myPlayer].velocity`.
    pub player_velocity: Vec2,
    /// `Camera.ScaledSize` and `Camera.ScaledPosition`.
    pub camera_scaled_size: Vec2,
    pub camera_scaled_pos: Vec2,
    /// `Sandstorm.ShowSandstormVisuals()` and `Sandstorm.Severity`.
    pub sandstorm_visuals: bool,
    pub severity: f32,
    /// The four colour weights of `EmitDust`: the tile count sums (sand, corruption-like, crimson-like, pearl-like).
    pub sand_weights: [f64; 4],
    /// `Main.maxDustToDraw`.
    pub max_dust_to_draw: i32,
}

impl WxEnv {
    fn dust_env(&self) -> DustEnv {
        DustEnv {
            game_menu: self.game_menu,
            game_paused: self.game_paused,
            generating_world: false,
            server: self.server,
            screen_position: self.screen_position,
            screen_width: self.screen_width,
            screen_height: self.screen_height,
            max_dust_to_draw: self.max_dust_to_draw,
            child_safety_enabled: false,
            sandstorm_visuals: self.sandstorm_visuals,
        }
    }
}

/// The weather's state of one world (or one sweep state): the drops, the stream `Main.rand`, the sandstorm colour walk's
/// stream, and the dust pool the weather spawns into (its statics: `dCount`, `snowDust`, `SandStormCount`).
pub struct WxState {
    pub rain: Vec<Rain>,
    pub rng: UnifiedRandom,
    pub weighted: UnifiedRandom,
    pub pool: DustPool,
}

impl WxState {
    /// A fresh state with `Main.rand` seeded with `seed` (the sweep's `20262209 + sn`).
    pub fn new(seed: i32) -> Self {
        Self {
            rain: vec![Rain::default(); MAX_RAIN as usize + 1],
            rng: UnifiedRandom::new(seed),
            weighted: UnifiedRandom::new(WEIGHTED_SEED),
            pool: DustPool::new(6000),
        }
    }

    /// `Rain.ClearRain()`: every drop inactive (slots below `Main.maxRain`).
    pub fn clear_rain(&mut self) {
        for r in self.rain.iter_mut().take(MAX_RAIN as usize) {
            r.active = false;
        }
    }
}

/// `Dust.dustWater()` (Dust.cs 405-420).
pub fn dust_water(water_style: i32) -> i32 {
    match water_style {
        2 => 98,
        3 => 99,
        4 => 100,
        5 => 101,
        6 => 102,
        7 => 103,
        8 => 104,
        9 => 105,
        10 => 123,
        12 => 288,
        _ => 33,
    }
}

/// `in_world(x, y, fluff)`: `WorldGen.InWorld` (WorldGen.cs 9653).
pub fn in_world(env: &WxEnv, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= env.max_tiles_x - fluff || y < fluff || y >= env.max_tiles_y - fluff)
}

/// `WorldGen.SolidTile(i, j)` (WorldGen.cs 70887): a null tile is solid.
pub fn solid_tile(w: &impl WxWorld, x: i32, y: i32) -> bool {
    match w.tile(x, y) {
        None => true,
        Some(t) => t.active && t.solid && !t.solid_top && !t.half_brick && t.slope == 0 && !t.in_active,
    }
}

/// `Tile.nactive()`: active and not inactive.
fn nactive(t: &TileFlags) -> bool {
    t.active && !t.in_active
}

/// `Rain.GetRainFallVelocity()`.
pub fn rain_fall_velocity(wind: f32) -> Vec2 {
    Vec2::new(wind * 18f32, 14f32)
}

/// `Rain.NewRain(Position, Velocity)` (Rain.cs 171-212; the private overload `MakeRain` calls). Returns the slot, or
/// `maxRain` when none was taken (vanilla's return value; the caller does not read it).
fn new_rain(st: &mut WxState, env: &WxEnv, position: Vec2, velocity: Vec2) -> i32 {
    let mut num2 = (MAX_RAIN as f32 * env.cloud_alpha) as i32;
    if num2 > MAX_RAIN {
        num2 = MAX_RAIN;
    }
    let num4 = (1f32 + env.gfx_quality) / 2f32;
    if f64::from(num4) < 0.9 {
        num2 = (num2 as f32 * num4) as i32;
    }
    let mut num5 = clamp01(env.snow_tiles as f32 / env.snow_threshold as f32);
    num5 *= num5;
    num2 = (num2 as f32 * (1f32 - num5)) as i32;
    num2 = (f64::from(num2) * f64::from(env.atmo).powf(9.0)) as i32;
    if f64::from(env.atmo) < 0.4 {
        num2 = 0;
    }
    let mut slot: Option<usize> = None;
    for i in 0..num2.max(0) as usize {
        if !st.rain[i].active {
            slot = Some(i);
            break;
        }
    }
    let Some(i) = slot else {
        return MAX_RAIN;
    };
    let scale = 1f32 + st.rng.next_range(-20, 21) as f32 * 0.01f32;
    let vel = Vec2::new(velocity.x * scale, velocity.y * scale);
    let kind = (env.water_style * 3 + st.rng.next_max(3)) as u8;
    let r = &mut st.rain[i];
    r.active = true;
    r.position = position;
    r.scale = scale;
    r.velocity = vel;
    r.rotation = (f64::from(vel.x)).atan2(f64::from(0f32 - vel.y)) as f32;
    r.kind = kind;
    i as i32
}

fn clamp01(v: f32) -> f32 {
    // Utils.Clamp(value, 0f, 1f): Math.Max(min, Math.Min(max, value)).
    f32::max(0f32, f32::min(1f32, v))
}

/// `Rain.MakeRain()` (Rain.cs 14-86), the DoUpdate call: the caller checks `FocusHelper.AllowRain && cloudAlpha > 0`.
pub fn make_rain<W: WxWorld>(st: &mut WxState, env: &WxEnv, w: &W) {
    if env.server || env.game_paused || env.game_menu || !env.zone_rain || env.shimmer_alpha > 0f32 {
        return;
    }
    let mut num = env.screen_width as f32 / env.max_world_view_x as f32;
    num *= 25f32;
    num *= 0.25f32 + 1f32 * env.cloud_alpha;
    if env.any_danger {
        let num2 = num;
        num *= 0.05f32;
        if num2 > 1f32 && num < 1f32 {
            num = 1f32;
        }
    }
    let mut i = 0i32;
    while (i as f32) < num {
        let mut num3 = 600i32;
        if env.player_velocity.y < 0f32 {
            num3 += (env.player_velocity.y.abs() * 30f32) as i32;
        }
        let mut v = Vec2::ZERO;
        v.x = st.rng.next_range(env.screen_position.x as i32 - num3, env.screen_position.x as i32 + env.screen_width + num3) as f32;
        v.y = env.screen_position.y - st.rng.next_range(20, 100) as f32;
        v.x -= env.wind * 15f32 * 40f32;
        v.x += env.player_velocity.x * 40f32;
        if v.x < 0f32 {
            v.x = 0f32;
        }
        if v.x > ((env.max_tiles_x - 1) * 16) as f32 {
            v.x = ((env.max_tiles_x - 1) * 16) as f32;
        }
        let mut num4 = v.x as i32 / 16;
        let mut num5 = v.y as i32 / 16;
        if num4 < 0 {
            num4 = 0;
        }
        if num4 > env.max_tiles_x - 1 {
            num4 = env.max_tiles_x - 1;
        }
        if num5 < 0 {
            num5 = 0;
        }
        if num5 > env.max_tiles_y - 1 {
            num5 = env.max_tiles_y - 1;
        }
        // `Main.remixWorld || Main.gameMenu || (!SolidTile && wall <= 0)`; a null tile is solid, so its wall is never read.
        if env.remix_world || env.game_menu || (!solid_tile(w, num4, num5) && w.wall(num4, num5).expect("a non-null tile") as i32 <= 0) {
            let vel = rain_fall_velocity(env.wind);
            new_rain(st, env, v, vel);
        }
        i += 1;
    }
}

/// `Rain.Update()` (Rain.cs 88-135): one drop's fall at draw time, and its splash dust when it hits a solid or wet tile.
fn rain_update<W: WxWorld>(st: &mut WxState, env: &WxEnv, w: &mut W, i: usize) {
    if env.game_paused {
        return;
    }
    let r = st.rain[i];
    let pos = Vec2::new(r.position.x + r.velocity.x, r.position.y + r.velocity.y);
    st.rain[i].position = pos;
    if env.game_menu {
        if pos.y > env.screen_position.y + env.screen_height as f32 + 2000f32 {
            st.rain[i].active = false;
        }
    } else if env.remix_world {
        if pos.y > env.screen_position.y + env.screen_height as f32 + 100f32 {
            st.rain[i].active = false;
        }
    } else if dust::solid_collision(&*w, pos, 2, 2)
        || pos.y > env.screen_position.y + env.screen_height as f32 + 100f32
        || w.wet_collision(pos, 2, 2)
    {
        st.rain[i].active = false;
        if (st.rng.next_max(100) as f32) < env.gfx_quality * 100f32 {
            let spawn = Spawn { position: Vec2::new(pos.x - r.velocity.x, pos.y - r.velocity.y), width: 2, height: 2, ..Spawn::at(Vec2::ZERO, dust_water(env.water_style)) };
            let num = dust::new_dust(&mut st.pool, &env.dust_env(), w, &mut st.rng, spawn);
            let d = &mut st.pool.dust[num];
            d.position.x -= 2f32;
            d.position.y += 2f32;
            d.alpha = 38;
            d.velocity = Vec2::new(d.velocity.x * 0.1f32, d.velocity.y * 0.1f32);
            let neg = Vec2::new(-r.velocity.x * 0.025f32, -r.velocity.y * 0.025f32);
            d.velocity = Vec2::new(d.velocity.x + neg.x, d.velocity.y + neg.y);
            d.velocity.y -= 2f32;
            d.scale = 0.6f32;
            d.no_gravity = true;
        }
    }
}

/// `DrawRain` (Main.cs 39833-39857): the drops in slot order, each drawn at its tile's light times 0.85, then updated
/// (when the focus allows rain). `light` is `Lighting.GetColor` of the tile (`BgLightEnv`'s engine light).
pub fn draw_rain<W: WxWorld>(st: &mut WxState, env: &WxEnv, w: &mut W, light: &dyn BgLightEnv, gb: f32, out: &mut Vec<BgDraw>) {
    for i in 0..MAX_RAIN as usize {
        let r = st.rain[i];
        if !r.active {
            continue;
        }
        let x = ((r.position.x + 4f32) as i32) >> 4;
        let y = ((r.position.y + 4f32) as i32) >> 4;
        let mut color = crate::bg_draw::light_color(light, gb, x, y);
        color = color_times(color, 0.85f32);
        if env.shimmer_alpha > 0f32 {
            color = color_times(color, 1f32 - env.shimmer_alpha);
        }
        out.push(BgDraw {
            sheet: Sheet::Rain,
            dst: Dst::Pos([r.position.x - env.screen_position.x, r.position.y - env.screen_position.y]),
            src: Some([i32::from(r.kind) * 4, 0, 2, 40]),
            color,
            rot: r.rotation,
            origin: [0f32, 0f32],
            scale: [r.scale, r.scale],
            fx: 0,
            depth: 0f32,
            corners: None,
        });
        if env.allow_rain {
            rain_update(st, env, w, i);
        }
    }
}

fn sign(v: f32) -> i32 {
    if v > 0f32 {
        1
    } else if v < 0f32 {
        -1
    } else {
        0
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Main.snowing()` (Main.cs 13207-13294): the snow dust over the surface (`snowing` runs in DoUpdate, netMode != 2).
pub fn snowing<W: WxWorld>(st: &mut WxState, env: &WxEnv, w: &mut W) {
    if env.remix_world {
        return;
    }
    let scaled_size = env.camera_scaled_size;
    let scaled_pos = env.camera_scaled_pos;
    if env.game_paused || env.snow_tiles <= 0 || !env.surface_atmospherics {
        return;
    }
    let mut num = env.snow_tiles as f32 / env.snow_tile_max as f32;
    let num2 = 4f32 - env.cloud_alpha * 3f32;
    num = f64::from(num).powf(f64::from(num2)) as f32;
    let num3 = env.camera_scaled_size.x / env.max_scr_w as f32;
    let mut num4 = (500f32 * num3) as i32;
    num4 = (num4 as f32 * (1f32 + 2f32 * env.cloud_alpha)) as i32;
    let num5 = 1f32 + 50f32 * env.cloud_alpha;
    let flag = env.deerclops;
    if flag {
        num /= 20f32;
        num4 /= 3;
    }
    let mut i = 0i32;
    while (i as f32) < num5 {
        if !((st.pool.statics.snow_dust as f32) < num4 as f32 * (env.gfx_quality / 2f32 + 0.5f32) + num4 as f32 * 0.1f32) {
            break;
        }
        if !(st.rng.next_float() < num) {
            i += 1;
            continue;
        }
        let mut num6 = st.rng.next_max(scaled_size.x as i32 + 1500) - 750;
        let mut num7 = scaled_pos.y as i32 - st.rng.next_max(50);
        if env.player_velocity.y > 0f32 {
            num7 -= env.player_velocity.y as i32;
        }
        if st.rng.next_max(5) == 0 {
            num6 = st.rng.next_max(500) - 500;
        } else if st.rng.next_max(5) == 0 {
            num6 = st.rng.next_max(500) + scaled_size.x as i32;
        }
        if num6 < 0 || num6 as f32 > scaled_size.x {
            num7 += st.rng.next_max((f64::from(scaled_size.y) * 0.8) as i32) + (f64::from(scaled_size.y) * 0.1) as i32;
        }
        num6 += scaled_pos.x as i32;
        let num8 = num6 / 16;
        let num9 = num7 / 16;
        let open = in_world(env, num8, num9, 0) && match w.tile(num8, num9) {
            None => false,
            Some(t) => !nactive(&t) && w.wall(num8, num9).expect("a non-null tile") == 0,
        };
        if open {
            let spawn = Spawn { width: 10, height: 10, ..Spawn::at(Vec2::new(num6 as f32, num7 as f32), 76) };
            let num10 = dust::new_dust(&mut st.pool, &env.dust_env(), w, &mut st.rng, spawn);
            let rng = &mut st.rng;
            let d = &mut st.pool.dust[num10];
            d.scale += env.cloud_alpha * 0.2f32;
            d.velocity.y = 3f32 + rng.next_max(30) as f32 * 0.1f32;
            d.velocity.y *= d.scale;
            if !env.raining {
                d.velocity.x = env.wind + rng.next_range(-10, 10) as f32 * 0.1f32;
                d.velocity.x += env.wind * 15f32;
            } else {
                let sq = (f64::from(env.wind.abs())).sqrt() as f32;
                d.velocity.x = sq * sign(env.wind) as f32 * (env.cloud_alpha + 0.5f32) * 10f32 + rng.next_float() * 0.2f32 - 0.1f32;
                d.velocity.y *= 0.5f32;
            }
            d.velocity.y *= 1f32 + 0.3f32 * env.cloud_alpha;
            d.scale += env.cloud_alpha * 0.2f32;
            if flag {
                d.scale -= 0.5f32;
            }
            d.velocity = Vec2::new(d.velocity.x * (1f32 + env.cloud_alpha * 0.5f32), d.velocity.y * (1f32 + env.cloud_alpha * 0.5f32));
        }
        i += 1;
    }
}

/// `WeightedRandom<Color>.Get()` (Utilities/WeightedRandom.cs 56-74) over the four sandstorm colours of `EmitDust`.
pub fn weighted_get(st: &mut WxState, weights: &[f64; 4]) -> Color {
    const COLORS: [Color; 4] = [Color::new(200, 160, 20, 180), Color::new(103, 98, 122, 180), Color::new(135, 43, 34, 180), Color::new(213, 196, 197, 180)];
    let total: f64 = weights.iter().sum();
    let mut num = st.weighted.next_double();
    num *= total;
    for (k, wgt) in weights.iter().enumerate() {
        if num > *wgt {
            num -= *wgt;
            continue;
        }
        return COLORS[k];
    }
    Color::default()
}

/// `Sandstorm.EmitDust()` (Sandstorm.cs 141-249), the DoUpdate call inside the netMode != 2 block.
pub fn emit_dust<W: WxWorld>(st: &mut WxState, env: &WxEnv, w: &mut W) {
    if env.game_paused {
        return;
    }
    let desert = env.desert_sand_tiles;
    if !env.sandstorm_visuals || desert < 100 {
        return;
    }
    let max_value = 1;
    if st.rng.next_max(max_value) != 0 {
        return;
    }
    let num = sign(env.wind);
    let num2 = env.wind.abs();
    if num2 < 0.01f32 {
        return;
    }
    let num3 = num as f32 * lerp(0.9f32, 1f32, num2);
    let num4 = 2000f32 / desert as f32;
    let mut value = 3f32 / num4;
    value = f32::max(0.77f32, f32::min(1f32, value));
    let num5 = num4 as i32;
    let num6 = env.screen_width as f32 / env.max_scr_w as f32;
    let num7 = (1000f32 * num6) as i32;
    let num8 = 20f32 * env.severity;
    let mut num9 = num7 as f32 * (env.gfx_quality * 0.5f32 + 0.5f32) + num7 as f32 * 0.1f32 - st.pool.statics.sandstorm_count as f32;
    if num9 <= 0f32 {
        return;
    }
    let num10 = env.screen_width as f32 + 1000f32;
    let num11 = env.screen_height as f32;
    let num12 = lerp(0.2f32, 0.35f32, env.severity);
    let num13 = lerp(0.5f32, 0.7f32, env.severity);
    let amount = (value - 0.77f32) / 0.23000002f32;
    let max_value2 = lerp(1f32, 10f32, amount) as i32;
    let mut i = 0i32;
    while (i as f32) < num8 {
        if st.rng.next_max(num5 / 4) != 0 {
            i += 1;
            continue;
        }
        let x0 = st.rng.next_float() * num10 - 500f32;
        let y0 = st.rng.next_float() * -50f32;
        let mut position = Vec2::new(x0, y0);
        if st.rng.next_max(3) == 0 && num == 1 {
            position.x = (st.rng.next_max(500) - 500) as f32;
        } else if st.rng.next_max(3) == 0 && num == -1 {
            position.x = (st.rng.next_max(500) + env.screen_width) as f32;
        }
        if position.x < 0f32 || position.x > env.screen_width as f32 {
            position.y += st.rng.next_float() * num11 * 0.9f32;
        }
        position = Vec2::new(position.x + env.screen_position.x, position.y + env.screen_position.y);
        let mut num14 = position.x as i32 / 16;
        let mut num15 = position.y as i32 / 16;
        if !in_world(env, num14, num15, 10) || w.tile(num14, num15).is_none() || w.wall(num14, num15).expect("a non-null tile") != 0 {
            i += 1;
            continue;
        }
        let mut j = 0i32;
        while j < 1 {
            let spawn = Spawn { width: 10, height: 10, ..Spawn::at(position, 268) };
            let idx = dust::new_dust(&mut st.pool, &env.dust_env(), w, &mut st.rng, spawn);
            // Vanilla's statements in order: the velocity draws (NextFloat, source order), then the colour walk, then the rest.
            let r1 = st.rng.next_float();
            let r2 = st.rng.next_float();
            {
                let d = &mut st.pool.dust[idx];
                d.velocity.y = 2f32 + r1 * 0.2f32;
                d.velocity.y *= d.scale;
                d.velocity.y *= 0.35f32;
                d.velocity.x = num3 * 5f32 + r2 * 1f32;
                d.velocity.x += num3 * num13 * 20f32;
                d.fade_in += num13 * 0.2f32;
                d.velocity = Vec2::new(d.velocity.x * (1f32 + num12 * 0.5f32), d.velocity.y * (1f32 + num12 * 0.5f32));
            }
            let c = weighted_get(st, &env.sand_weights);
            {
                let d = &mut st.pool.dust[idx];
                d.color = c;
                d.velocity = Vec2::new(d.velocity.x * (1f32 + num12), d.velocity.y * (1f32 + num12));
                d.velocity = Vec2::new(d.velocity.x * value, d.velocity.y * value);
                d.scale = 0.9f32;
            }
            num9 -= 1f32;
            if num9 <= 0f32 {
                break;
            }
            if st.rng.next_max(max_value2) != 0 {
                j -= 1;
                let rv = Vec2::new(
                    (10f32 - -10f32) * st.rng.next_double() as f32 + -10f32,
                    (10f32 - -10f32) * st.rng.next_double() as f32 + -10f32,
                );
                let vel = st.pool.dust[idx].velocity;
                position = Vec2::new(position.x + (rv.x + vel.x * -1.1f32), position.y + (rv.y + vel.y * -1.1f32));
                num14 = position.x as i32 / 16;
                num15 = position.y as i32 / 16;
                let _ = (num14, num15);
            }
            j += 1;
        }
        if num9 <= 0f32 {
            break;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Open;
    impl DustWorld for Open {
        fn max_tiles_x(&self) -> i32 {
            8401
        }
        fn max_tiles_y(&self) -> i32 {
            2401
        }
        fn tile(&self, _x: i32, _y: i32) -> Option<TileFlags> {
            Some(TileFlags::default())
        }
        fn light_color(&self, _x: i32, _y: i32) -> Color {
            Color::new(255, 255, 255, 255)
        }
        fn my_player(&self) -> usize {
            0
        }
        fn player(&self, _i: usize) -> dust::PlayerView {
            dust::PlayerView::default()
        }
        fn projectile(&self, _i: usize) -> dust::ProjectileView {
            dust::ProjectileView::default()
        }
        fn npc(&self, _i: usize) -> dust::NpcView {
            dust::NpcView::default()
        }
        fn add_light(&mut self, _i: i32, _j: i32, _r: f32, _g: f32, _b: f32) {}
        fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {}
    }
    impl WxWorld for Open {
        fn wall(&self, _x: i32, _y: i32) -> Option<u16> {
            Some(0)
        }
    }

    fn env() -> WxEnv {
        WxEnv {
            allow_rain: true,
            game_paused: false,
            game_menu: false,
            remix_world: false,
            server: false,
            screen_position: Vec2::new(2000.0, 2100.0),
            screen_width: 800,
            screen_height: 600,
            max_world_view_x: 1920,
            max_scr_w: 1920,
            max_tiles_x: 8401,
            max_tiles_y: 2401,
            cloud_alpha: 1.0,
            wind: 0.0,
            raining: true,
            gfx_quality: 1.0,
            atmo: 1.0,
            water_style: 0,
            snow_tiles: 0,
            snow_tile_max: 6000,
            snow_threshold: 1500,
            desert_sand_tiles: 0,
            surface_atmospherics: true,
            zone_rain: true,
            shimmer_alpha: 0.0,
            any_danger: false,
            deerclops: false,
            player_velocity: Vec2::ZERO,
            camera_scaled_size: Vec2::new(800.0, 600.0),
            camera_scaled_pos: Vec2::new(2000.0, 2100.0),
            sandstorm_visuals: false,
            severity: 0.0,
            sand_weights: [0.0; 4],
            max_dust_to_draw: 6000,
        }
    }

    #[test]
    fn rain_spawns_and_falls_on_a_clear_sky() {
        let mut st = WxState::new(7);
        let mut w = Open;
        let e = env();
        make_rain(&mut st, &e, &w);
        let active = st.rain.iter().filter(|r| r.active).count();
        assert!(active > 0, "a raining surface spawns drops");
        // The drops fall: the first drop's y grows by its velocity each draw.
        let mut out = Vec::new();
        let before = st.rain.iter().find(|r| r.active).unwrap().position.y;
        draw_rain(&mut st, &e, &mut w, &ZeroLight, 1.0, &mut out);
        let after = st.rain.iter().find(|r| r.active).unwrap().position.y;
        assert!(after > before, "the drop falls at draw time");
        assert_eq!(out.len(), active, "one draw per active drop");
        assert!(out.iter().all(|d| matches!(d.sheet, Sheet::Rain)));
    }

    #[test]
    fn no_rain_outside_the_rain_zone() {
        let mut st = WxState::new(7);
        let e = WxEnv { zone_rain: false, ..env() };
        make_rain(&mut st, &e, &Open);
        assert!(st.rain.iter().all(|r| !r.active));
    }

    #[test]
    fn no_sand_dust_without_the_sandstorm() {
        let mut st = WxState::new(9);
        let e = WxEnv { sandstorm_visuals: false, desert_sand_tiles: 500, wind: 0.8, ..env() };
        emit_dust(&mut st, &e, &mut Open);
        assert!(st.pool.dust.iter().all(|d| !d.active));
    }

    #[test]
    fn sandstorm_spawns_sand_dust_one_colour() {
        let mut st = WxState::new(9);
        let e = WxEnv { sandstorm_visuals: true, desert_sand_tiles: 500, wind: 0.8, severity: 0.9, sand_weights: [500.0, 0.0, 0.0, 0.0], ..env() };
        emit_dust(&mut st, &e, &mut Open);
        let spawned: Vec<&dust::Dust> = st.pool.dust.iter().filter(|d| d.active).collect();
        assert!(!spawned.is_empty(), "a sandstorm spawns dust");
        assert!(spawned.iter().all(|d| d.kind == 268 && d.color == Color::new(200, 160, 20, 180)));
    }

    #[test]
    fn dust_water_table() {
        assert_eq!(dust_water(0), 33);
        assert_eq!(dust_water(10), 123);
        assert_eq!(dust_water(11), 33);
        assert_eq!(dust_water(12), 288);
    }

    struct ZeroLight;
    impl BgLightEnv for ZeroLight {
        fn engine_light(&self, _x: i32, _y: i32) -> [f32; 3] {
            [0.0; 3]
        }
        fn in_world(&self, _x: i32, _y: i32, _f: i32) -> bool {
            true
        }
        fn tile_active(&self, _x: i32, _y: i32) -> bool {
            false
        }
        fn wall_light_at(&self, _x: i32, _y: i32) -> bool {
            false
        }
    }
}
