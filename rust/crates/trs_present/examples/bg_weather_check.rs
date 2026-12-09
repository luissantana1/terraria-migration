//! Plan 69 (7f6): the weather check. Reads the vanilla weather sweep (`[wx-]` lines of `ProbeWeatherSweep`, WX_SWEEP=1), runs
//! the port's rain, snow and sandstorm dust (`trs_present::bg_weather`) per state and tick from the probe's inputs and seeds,
//! and compares, exactly: the active rain after MakeRain (`[wx-make]`), the active dust after snowing and EmitDust
//! (`[wx-dust]`), the DrawRain draws (`[wx-draw]`) and the active rain after DrawRain (`[wx-rain]`). Every failing state is
//! listed with its field and reason; nothing is masked.
//!
//! Usage: bg_weather_check <wx sweep log> [--port OUT.json]
//!
//! The tile world is the probe's `BgPattern` over x < 800 and y in 90..280 (the probe fills exactly that; a read outside it
//! is a null tile for the port, and the sweep has no such read: a vanilla throw would show as `[wx-throw]`).

use std::collections::{BTreeMap, BTreeSet};

use trs_present::bg_draw::{BgDraw, BgLightEnv};
use trs_present::bg_weather::{self, WxEnv, WxState, WxWorld};
use trs_present::dust::{Color, DustEnv, DustWorld, NpcView, PlayerView, ProjectileView, TileFlags, Vec2};

/// The probe's tile pattern (`BgPattern`): active on (5x + 11y) % 6 == 0, solid dirt, wall on (x + y) % 3 == 0.
struct PatternWorld {
    max_tiles_x: i32,
    max_tiles_y: i32,
    player_velocity: Vec2,
    add_light_calls: usize,
}

const X_MAX: i32 = 800;
const Y_MIN: i32 = 90;
const Y_MAX: i32 = 280;

impl PatternWorld {
    fn covered(x: i32, y: i32) -> bool {
        (0..X_MAX).contains(&x) && (Y_MIN..Y_MAX).contains(&y)
    }
}

impl DustWorld for PatternWorld {
    fn max_tiles_x(&self) -> i32 {
        self.max_tiles_x
    }
    fn max_tiles_y(&self) -> i32 {
        self.max_tiles_y
    }
    fn tile(&self, x: i32, y: i32) -> Option<TileFlags> {
        if !Self::covered(x, y) {
            return None;
        }
        Some(TileFlags {
            active: (x * 5 + y * 11) % 6 == 0,
            solid: true,
            ..TileFlags::default()
        })
    }
    fn light_color(&self, _x: i32, _y: i32) -> Color {
        Color::new(0, 0, 0, 0)
    }
    fn my_player(&self) -> usize {
        0
    }
    fn player(&self, i: usize) -> PlayerView {
        if i == 0 {
            PlayerView { velocity: self.player_velocity, active: true, ..PlayerView::default() }
        } else {
            PlayerView::default()
        }
    }
    fn projectile(&self, _i: usize) -> ProjectileView {
        ProjectileView::default()
    }
    fn npc(&self, _i: usize) -> NpcView {
        NpcView::default()
    }
    fn add_light(&mut self, _i: i32, _j: i32, _r: f32, _g: f32, _b: f32) {
        self.add_light_calls += 1;
    }
    fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {
        self.add_light_calls += 1;
    }
}

impl WxWorld for PatternWorld {
    fn wall(&self, x: i32, y: i32) -> Option<u16> {
        if !Self::covered(x, y) {
            return None;
        }
        Some(if (x + y) % 3 == 0 { 1 } else { 0 })
    }
}

/// `Lighting.GetColor` of the sweep: no lights (the engine's light is zero), so every lit colour is black and opaque.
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

type Kv = BTreeMap<String, String>;

/// One state's inputs (`[wx-in]`), the constants (`[wx-const]`) and the per-tick digests of the vanilla run.
#[derive(Default)]
struct StateLog {
    input: Kv,
    make: Vec<(usize, u64, usize)>,
    dust: Vec<(usize, u64, usize)>,
    draw: Vec<(usize, u64, usize)>,
    rain: Vec<(usize, u64, usize)>,
}

struct Log {
    consts: Kv,
    states: BTreeMap<String, StateLog>,
    order: Vec<String>,
    throws: Vec<String>,
    sweep: String,
}

fn parse_kv(tokens: &[&str]) -> Kv {
    tokens
        .iter()
        .filter_map(|t| t.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn digest_of(tokens: &[&str]) -> (usize, u64, usize) {
    let mut t = 0usize;
    let mut n = 0usize;
    let mut fnv = 0u64;
    for tok in tokens {
        if let Some(v) = tok.strip_prefix("t=") {
            t = v.parse().expect("tick");
        } else if let Some(v) = tok.strip_prefix("n=") {
            n = v.parse().expect("count");
        } else if let Some(v) = tok.strip_prefix("fnv=") {
            fnv = u64::from_str_radix(v, 16).expect("digest");
        }
    }
    (t, fnv, n)
}

fn read_log(path: &str) -> Log {
    let text = std::fs::read_to_string(path).expect("the weather sweep log");
    let mut log = Log { consts: Kv::new(), states: BTreeMap::new(), order: Vec::new(), throws: Vec::new(), sweep: String::new() };
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(tag) = tokens.first().copied() else { continue };
        match tag {
            "[wx-const]" => log.consts = parse_kv(&tokens[1..]),
            "[wx-in]" => {
                let label = tokens[1].to_string();
                if !log.states.contains_key(&label) {
                    log.order.push(label.clone());
                }
                log.states.entry(label).or_default().input = parse_kv(&tokens[2..]);
            }
            "[wx-make]" | "[wx-dust]" | "[wx-draw]" | "[wx-rain]" => {
                let label = tokens[1].to_string();
                let d = digest_of(&tokens[2..]);
                let s = log.states.entry(label).or_default();
                match tag {
                    "[wx-make]" => s.make.push(d),
                    "[wx-dust]" => s.dust.push(d),
                    "[wx-draw]" => s.draw.push(d),
                    _ => s.rain.push(d),
                }
            }
            "[wx-throw]" => log.throws.push(line.to_string()),
            "[wx-sweep]" => log.sweep = line.to_string(),
            _ => {}
        }
    }
    log
}

fn bits(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).expect("hex bits"))
}

fn vec_bits(s: &str) -> Vec2 {
    let (a, b) = s.split_once(',').expect("x,y");
    Vec2::new(bits(a), bits(b))
}

fn int(m: &Kv, k: &str) -> i64 {
    m.get(k).unwrap_or_else(|| panic!("[wx-in] has no {k}")).parse().unwrap_or_else(|_| panic!("{k} is not an int"))
}

fn flag(m: &Kv, k: &str) -> bool {
    int(m, k) != 0
}

fn hex(m: &Kv, k: &str) -> f32 {
    bits(m.get(k).unwrap_or_else(|| panic!("[wx-in] has no {k}")))
}

/// The FNV-1a digests of the port, as the probe writes them (words of 32 bits, little-endian bytes).
fn fnv_word(h: &mut u64, w: u32) {
    for s in [0u32, 8, 16, 24] {
        *h ^= u64::from((w >> s) as u8);
        *h = h.wrapping_mul(1099511628211);
    }
}

fn rain_digest(rain: &[bg_weather::Rain]) -> (usize, u64) {
    let mut h = 14695981039346656037u64;
    let mut n = 0;
    for (i, r) in rain.iter().enumerate().take(bg_weather::MAX_RAIN as usize) {
        if !r.active {
            continue;
        }
        n += 1;
        fnv_word(&mut h, i as u32);
        fnv_word(&mut h, u32::from(r.kind));
        fnv_word(&mut h, r.position.x.to_bits());
        fnv_word(&mut h, r.position.y.to_bits());
        fnv_word(&mut h, r.velocity.x.to_bits());
        fnv_word(&mut h, r.velocity.y.to_bits());
        fnv_word(&mut h, r.scale.to_bits());
        fnv_word(&mut h, r.rotation.to_bits());
        fnv_word(&mut h, r.alpha as u32);
    }
    (n, h)
}

fn dust_digest(pool: &trs_present::dust::DustPool) -> (usize, u64) {
    let mut h = 14695981039346656037u64;
    let mut n = 0;
    for i in 0..6000usize {
        let d = &pool.dust[i];
        if !d.active {
            continue;
        }
        n += 1;
        fnv_word(&mut h, i as u32);
        fnv_word(&mut h, d.kind as u32);
        fnv_word(&mut h, d.position.x.to_bits());
        fnv_word(&mut h, d.position.y.to_bits());
        fnv_word(&mut h, d.velocity.x.to_bits());
        fnv_word(&mut h, d.velocity.y.to_bits());
        fnv_word(&mut h, d.fade_in.to_bits());
        fnv_word(&mut h, u32::from(d.no_gravity));
        fnv_word(&mut h, d.scale.to_bits());
        fnv_word(&mut h, d.rotation.to_bits());
        fnv_word(&mut h, u32::from(d.no_light));
        fnv_word(&mut h, u32::from(d.no_light_emittance));
        fnv_word(&mut h, u32::from(d.full_bright));
        fnv_word(&mut h, u32::from(d.color.r));
        fnv_word(&mut h, u32::from(d.color.g));
        fnv_word(&mut h, u32::from(d.color.b));
        fnv_word(&mut h, u32::from(d.color.a));
        fnv_word(&mut h, d.alpha as u32);
        fnv_word(&mut h, d.frame.x as u32);
        fnv_word(&mut h, d.frame.y as u32);
        fnv_word(&mut h, d.frame.width as u32);
        fnv_word(&mut h, d.frame.height as u32);
        fnv_word(&mut h, u32::from(d.first_frame));
    }
    (n, h)
}

fn env_of(s: &StateLog, consts: &Kv) -> WxEnv {
    let m = &s.input;
    let scr: Vec<i32> = m["screen"].split('x').map(|v| v.parse().unwrap()).collect();
    let tiles: Vec<i32> = consts["maxTiles"].split('x').map(|v| v.parse().unwrap()).collect();
    let cnt = int(m, "cnt") as f64;
    let wx = WxEnv {
        allow_rain: flag(m, "allowRain"),
        game_paused: false,
        game_menu: false,
        remix_world: consts["remix"] != "0",
        server: false,
        screen_position: vec_bits(&m["screenPos"]),
        screen_width: scr[0],
        screen_height: scr[1],
        max_world_view_x: consts["maxWorldView"].split('x').next().unwrap().parse().unwrap(),
        max_scr_w: consts["maxScreenW"].parse().unwrap(),
        max_tiles_x: tiles[0],
        max_tiles_y: tiles[1],
        cloud_alpha: hex(m, "ca"),
        wind: hex(m, "wsc"),
        raining: flag(m, "raining"),
        gfx_quality: hex(m, "gfx"),
        atmo: hex(m, "atmo"),
        water_style: int(m, "waterStyle") as i32,
        snow_tiles: int(m, "snowTiles") as i32,
        snow_tile_max: consts["snowMax"].parse().unwrap(),
        snow_threshold: consts["snowThreshold"].parse().unwrap(),
        desert_sand_tiles: int(m, "desertSand") as i32,
        surface_atmospherics: flag(m, "surfAtmo"),
        zone_rain: flag(m, "zoneRain"),
        shimmer_alpha: hex(m, "shimmer"),
        any_danger: flag(m, "danger"),
        deerclops: flag(m, "deerclops"),
        player_velocity: vec_bits(&m["pvel"]),
        camera_scaled_size: vec_bits(&m["scaledSize"]),
        camera_scaled_pos: vec_bits(&m["scaledPos"]),
        sandstorm_visuals: flag(m, "sandVis"),
        severity: hex(m, "sev"),
        sand_weights: [cnt, 0.0, 0.0, 0.0],
        max_dust_to_draw: consts["maxDustToDraw"].parse().unwrap(),
    };
    wx
}

#[derive(Default)]
struct Tally {
    pass: usize,
    fail: usize,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: bg_weather_check <wx sweep log> [--port OUT.json]");
    let log = read_log(path);
    let sn_of = |label: &str| -> i32 {
        log.states[label].input["sn"].parse().expect("sn")
    };
    let mut fails: Vec<String> = Vec::new();
    let mut failing: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
    let mut tally: BTreeMap<&'static str, Tally> = BTreeMap::new();
    let mut ticks_checked = 0usize;
    let mut port_lines: Vec<String> = Vec::new();

    for label in &log.order {
        let s = &log.states[label];
        let env = env_of(s, &log.consts);
        let sn = sn_of(label);
        let mut st = WxState::new(20262209 + sn);
        st.pool.statics.d_count = f32::from_bits(u32::from_str_radix(&s.input["dCount"], 16).unwrap());
        st.pool.statics.sandstorm_count = int(&s.input, "sandCount") as i32;
        st.pool.statics.snow_dust = int(&s.input, "snowDust") as i32;
        let mut world = PatternWorld {
            max_tiles_x: env.max_tiles_x,
            max_tiles_y: env.max_tiles_y,
            player_velocity: env.player_velocity,
            add_light_calls: 0,
        };
        let mut state_fails: Vec<(&'static str, String)> = Vec::new();
        let n = s.make.len();
        if s.dust.len() != n || s.draw.len() != n || s.rain.len() != n {
            state_fails.push(("record", format!("the log has {} make, {} dust, {} draw, {} rain lines", n, s.dust.len(), s.draw.len(), s.rain.len())));
        }
        st.clear_rain();
        for k in 0..n {
            // Vanilla's DoUpdate: MakeRain when `FocusHelper.AllowRain && cloudAlpha > 0`.
            if env.allow_rain && env.cloud_alpha > 0.0 {
                bg_weather::make_rain(&mut st, &env, &world);
            }
            let (rn, rh) = rain_digest(&st.rain);
            let (_, wh, wn) = s.make[k];
            if rn != wn || rh != wh {
                state_fails.push(("make", format!("t={k}: port {rn}/{rh:016x}, vanilla {wn}/{wh:016x}")));
            }
            // DoUpdate's netMode != 2 block: snowing, then Sandstorm.EmitDust.
            bg_weather::snowing(&mut st, &env, &mut world);
            bg_weather::emit_dust(&mut st, &env, &mut world);
            let (dn, dh) = dust_digest(&st.pool);
            let (_, vdh, vdn) = s.dust[k];
            if dn != vdn || dh != vdh {
                state_fails.push(("dust", format!("t={k}: port {dn}/{dh:016x}, vanilla {vdn}/{vdh:016x}")));
            }
            // DoDraw: DrawRain (its draws, then the drops' update when the focus allows).
            let mut draws: Vec<BgDraw> = Vec::new();
            bg_weather::draw_rain(&mut st, &env, &mut world, &ZeroLight, 1.0, &mut draws);
            let (drn, drh) = trs_present::bg_draw::digest(&draws);
            let (_, vrh, vrn) = s.draw[k];
            if drn != vrn || drh != vrh {
                state_fails.push(("draw", format!("t={k}: port {drn}/{drh:016x}, vanilla {vrn}/{vrh:016x}")));
            }
            let (rn2, rh2) = rain_digest(&st.rain);
            let (_, vrnh, vrn2) = s.rain[k];
            let vrnh_digest = vrnh;
            if rn2 != vrn2 || rh2 != vrnh_digest {
                state_fails.push(("rain", format!("t={k}: port {rn2}/{rh2:016x}, vanilla {vrn2}/{vrnh_digest:016x}")));
            }
            ticks_checked += 1;
            if std::env::args().any(|a| a == "--ticks") {
                port_lines.push(format!("{label} t={k} make={rn}/{rh:016x} dust={dn}/{dh:016x} draw={drn}/{drh:016x} rain={rn2}/{rh2:016x}"));
            }
        }
        // The tally per scope: a state passes a scope when none of its ticks fails it.
        for scope in ["make", "dust", "draw", "rain", "record"] {
            let bad = state_fails.iter().any(|(sc, _)| *sc == scope);
            let t = tally.entry(scope).or_default();
            if bad {
                t.fail += 1;
                failing.entry(scope).or_default().insert(label.clone());
            } else {
                t.pass += 1;
            }
        }
        for (sc, reason) in state_fails {
            fails.push(format!("FAIL {label} {sc}: {reason}"));
        }
        let _ = world.add_light_calls;
    }

    let total = log.order.len();
    println!("[wx-check] states {total}, ticks {ticks_checked}, vanilla throws {}", log.throws.len());
    println!("[wx-check] vanilla: {}", log.sweep);
    for scope in ["make", "dust", "draw", "rain"] {
        let t = &tally[scope];
        println!("weather {scope} PASS {}/{}", t.pass, total);
    }
    let all_pass = tally.values().all(|t| t.fail == 0) && log.throws.is_empty();
    println!("weather all PASS {}/{}", if all_pass { total } else { tally.values().map(|t| t.pass).min().unwrap_or(0) }, total);
    for f in &fails {
        println!("{f}");
    }
    for l in &log.throws {
        println!("vanilla {l}");
    }
    if let Some(i) = args.iter().position(|a| a == "--port") {
        let out = args.get(i + 1).expect("--port OUT.json");
        std::fs::write(out, port_lines.join("\n") + "\n").expect("write port lines");
    }
    if !all_pass {
        std::process::exit(1);
    }
}
