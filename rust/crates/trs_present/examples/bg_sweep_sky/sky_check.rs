//! Plan 69 (7f5): the sky's per-tick check. Included by `bg_sweep_check` as `mod sky_check` (the sweep's own state loop
//! drives it). It reads the probe's `[bg-sky-*]` lines (the same sweep log as the other gates), runs the port's stars and
//! clouds per tick from the probe's seeds, and compares: the star and cloud state (field hashes), the sun/moon, star and
//! cloud draw digests, and the sun/moon outputs. The inputs come from `[bg-sky-in]` (vanilla's values at the tick); the
//! sun and moon's decaying modY and starsHit are carried by the port, not read back.
//!
//! Seeds (the probe's `ProbeSkyStateSeed`): stars `FastRandom(20261209 + sn)` for `SpawnStars(-1)`; clouds
//! `UnifiedRandom(20261209 + sn)` (vanilla's private `Cloud.rand`); the cloud array reset in DrawBG's first call of the state.
//! A respawn of a hidden star (vanilla: a Guid-seeded `FastRandom`) cannot be reproduced by the sweep: it is not seeded, so a
//! state where one happens fails its star state field, which is reported, not masked.

use std::collections::BTreeMap;

use trs_present::bg_cloud::{self, Cloud, CloudDraw};
use trs_present::bg_draw::digest;
use trs_present::bg_sky::{SceneArea, SkyDraws, SkyIn, SkyRun, SkySizes, StarState};

use crate::kv_tokens;

/// One `[bg-sky-*]` line's keys and values, by (label, tick).
pub type Keyed = BTreeMap<(String, u32), BTreeMap<String, String>>;

/// The sky lines of a sweep log and the sky's sheet sizes (the first copy of each `[bg-sky-size]`).
pub struct SkyLog {
    pub sizes: SkySizes,
    pub input: Keyed,
    pub stars: Keyed,
    pub clouds: Keyed,
    pub draw: Keyed,
    pub out: Keyed,
}

fn int(m: &BTreeMap<String, String>, k: &str) -> i32 {
    m.get(k).unwrap_or_else(|| panic!("[bg-sky-in] has no {k}")).parse().unwrap_or_else(|_| panic!("{k} is not an int"))
}

fn flag(m: &BTreeMap<String, String>, k: &str) -> bool {
    int(m, k) != 0
}

fn hex_f32(m: &BTreeMap<String, String>, k: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(m.get(k).unwrap_or_else(|| panic!("no {k}")), 16).expect("hex bits"))
}

fn hex_f64_time(m: &BTreeMap<String, String>) -> f64 {
    f64::from_bits(u64::from_str_radix(m.get("time").expect("time"), 16).expect("time bits"))
}

fn rgba(m: &BTreeMap<String, String>, k: &str) -> [u8; 4] {
    let v: Vec<u8> = m.get(k).unwrap_or_else(|| panic!("no {k}")).split(',').map(|x| x.parse().expect("colour byte")).collect();
    [v[0], v[1], v[2], v[3]]
}

/// `"N/H"` (a count and a 16-digit hex digest) as the probe prints a draw digest.
fn parse_digest(s: &str) -> (usize, u64) {
    let (n, h) = s.split_once('/').expect("N/H");
    (n.parse().expect("count"), u64::from_str_radix(h, 16).expect("digest"))
}

impl SkyLog {
    pub fn read(path: &str) -> SkyLog {
        let text = std::fs::read_to_string(path).expect("read sweep log");
        let mut log = SkyLog {
            sizes: SkySizes {
                flares: [(1, 1); 2],
                sun: (0, 0),
                sun2: (0, 0),
                sun3: (0, 0),
                extra280: (0, 0),
                moon: [(0, 0); 9],
                smiley: (0, 0),
                pumpkin: (0, 0),
                snow: (0, 0),
                star: [(0, 0); 4],
                cloud: Vec::new(),
            },
            input: Keyed::new(),
            stars: Keyed::new(),
            clouds: Keyed::new(),
            draw: Keyed::new(),
            out: Keyed::new(),
        };
        let mut seen: BTreeMap<String, (i32, i32)> = BTreeMap::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("[bg-sky-size] ") {
                let v: Vec<&str> = rest.split_whitespace().collect();
                if v.len() == 3 {
                    seen.entry(v[0].to_string()).or_insert((v[1].parse().unwrap(), v[2].parse().unwrap()));
                }
            } else if line.starts_with("[bg-sky-in] ") {
                let (l, t, m) = kv_tokens(line);
                log.input.insert((l, t), m);
            } else if line.starts_with("[bg-sky-stars] ") {
                let (l, t, m) = kv_tokens(line);
                log.stars.insert((l, t), m);
            } else if line.starts_with("[bg-sky-clouds] ") {
                let (l, t, m) = kv_tokens(line);
                log.clouds.insert((l, t), m);
            } else if line.starts_with("[bg-sky-draw] ") {
                let (l, t, m) = kv_tokens(line);
                log.draw.insert((l, t), m);
            } else if line.starts_with("[bg-sky-out] ") {
                let (l, t, m) = kv_tokens(line);
                log.out.insert((l, t), m);
            }
        }
        let sz = |k: &str| *seen.get(k).unwrap_or_else(|| panic!("no [bg-sky-size] {k}"));
        log.sizes.sun = sz("sun");
        log.sizes.sun2 = sz("sun2");
        log.sizes.sun3 = sz("sun3");
        log.sizes.extra280 = sz("extra280");
        for i in 0..9 {
            log.sizes.moon[i] = sz(&format!("moon{i}"));
        }
        log.sizes.smiley = sz("smiley");
        log.sizes.pumpkin = sz("pumpkin");
        log.sizes.snow = sz("snow");
        for i in 0..4 {
            log.sizes.star[i] = sz(&format!("star{i}"));
        }
        let ncloud = seen.keys().filter_map(|k| k.strip_prefix("cloud")).filter_map(|n| n.parse::<usize>().ok()).max().map_or(0, |m| m + 1);
        log.sizes.cloud = (0..ncloud).map(|i| sz(&format!("cloud{i}"))).collect();
        log
    }
}

/// FNV-1a 64 over one 32-bit word, low byte first (the probe's `FnvWord`).
fn fnv_word(h: u64, w: u32) -> u64 {
    let mut h = h;
    for s in [0, 8, 16, 24] {
        h ^= ((w >> s) & 0xff) as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

const FNV_OFFSET: u64 = 14695981039346656037;

/// The probe's `[bg-sky-stars]` field hashes (`ProbeSkyStarLine`), over the first `numStars` stars.
pub fn star_fields(st: &StarState) -> Vec<(&'static str, u64)> {
    let mut h = [FNV_OFFSET; 13];
    for s in st.stars.iter().take(st.num_stars as usize) {
        h[0] = fnv_word(fnv_word(h[0], s.position[0].to_bits()), s.position[1].to_bits());
        h[1] = fnv_word(h[1], s.scale.to_bits());
        h[2] = fnv_word(h[2], s.rotation.to_bits());
        h[3] = fnv_word(h[3], s.twinkle.to_bits());
        h[4] = fnv_word(h[4], s.type_ as u32);
        h[5] = fnv_word(h[5], s.twinkle_speed.to_bits());
        h[6] = fnv_word(h[6], s.rotation_speed.to_bits());
        h[7] = fnv_word(h[7], s.falling as u32);
        h[8] = fnv_word(h[8], s.hidden as u32);
        h[9] = fnv_word(h[9], s.fade_in.to_bits());
        h[10] = fnv_word(fnv_word(h[10], s.velocity[0].to_bits()), s.velocity[1].to_bits());
        h[11] = fnv_word(fnv_word(h[11], s.fall_speed[0].to_bits()), s.fall_speed[1].to_bits());
        h[12] = fnv_word(h[12], s.fall_time as u32);
    }
    ["pos", "scale", "rot", "twk", "typ", "twkS", "rotS", "fall", "hid", "fade", "vel", "fspd", "ftime"].into_iter().zip(h).collect()
}

/// The probe's `[bg-sky-clouds]` field hashes (`ProbeSkyCloudLine`), over the whole cloud array.
pub fn cloud_fields(cl: &[Cloud]) -> Vec<(&'static str, u64)> {
    let mut h = [FNV_OFFSET; 12];
    for c in cl {
        h[0] = fnv_word(fnv_word(h[0], c.position[0].to_bits()), c.position[1].to_bits());
        h[1] = fnv_word(h[1], c.scale.to_bits());
        h[2] = fnv_word(h[2], c.rotation.to_bits());
        h[3] = fnv_word(h[3], c.r_speed.to_bits());
        h[4] = fnv_word(h[4], c.s_speed.to_bits());
        h[5] = fnv_word(h[5], c.alpha.to_bits());
        h[6] = fnv_word(h[6], c.type_ as u32);
        h[7] = fnv_word(h[7], c.width as u32);
        h[8] = fnv_word(h[8], c.height as u32);
        h[9] = fnv_word(h[9], c.sprite_dir as u32);
        h[10] = fnv_word(h[10], c.kill as u32);
        h[11] = fnv_word(h[11], c.active as u32);
    }
    ["pos", "scale", "rot", "rS", "sS", "alpha", "type", "width", "height", "dir", "kill", "active"].into_iter().zip(h).collect()
}

/// One failing check: the scope, the tick, the field and the two values.
pub struct Fail {
    pub scope: &'static str,
    pub tick: u32,
    pub field: String,
    pub reason: String,
}

/// A state's sky check (the failures and the carried state live in `SkyRun`, from `bg_sky`).
/// The sky's per-tick inputs from the probe's `[bg-sky-in]` line (`day_rate` is the surface line's `dayRate`), and the
/// vanilla sunMod/moonMod the line carries (checked against the port's carried values).
pub fn read_tick_in(m: &BTreeMap<String, String>, day_rate: i32) -> (SkyIn, (i32, i32)) {
    let db = m.get("db").expect("db").as_bytes().to_vec();
    let maxw: Vec<i32> = m.get("maxw").expect("maxw").split(',').map(|x| x.parse().unwrap()).collect();
    let inp = SkyIn {
        shimmer_alpha: 0.0,
        game_menu: false,
        horizon: Default::default(),
        mouse: None,
        gate_sky: flag(m, "gateSky"),
        gate_sun: flag(m, "gateSun"),
        day_time: flag(m, "day"),
        time: hex_f64_time(m),
        moon_type: int(m, "moonType"),
        moon_phase: int(m, "moonPhase"),
        pumpkin_moon: flag(m, "pumpkin"),
        snow_moon: flag(m, "snow"),
        eclipse: flag(m, "eclipse"),
        head12: flag(m, "head12"),
        cloud_alpha: hex_f32(m, "cloudAlpha"),
        atmo: hex_f32(m, "atmo"),
        wind: hex_f32(m, "wind"),
        player_velocity_x: hex_f32(m, "pvx"),
        cloud_bg_active: hex_f32(m, "cbg"),
        num_clouds: int(m, "numClouds"),
        downed: [db[0] == b'1', db[1] == b'1', db[2] == b'1'],
        hard_mode: flag(m, "hm"),
        crimson: flag(m, "crim"),
        dont_starve_world: flag(m, "dsw"),
        tenth_anniversary_world: flag(m, "tenth"),
        graveyard: hex_f32(m, "grav"),
        world_surface: m.get("ws").expect("ws").parse().expect("ws double"),
        max_world_view: [maxw[0], maxw[1]],
        sky_color: rgba(m, "sky"),
        sun_color: rgba(m, "sun"),
        moon_color: rgba(m, "moon"),
        remix_world: flag(m, "remix"),
        day_rate,
        scene: SceneArea { bg_top_y: int(m, "sceneTop"), total_width: int(m, "sceneW"), total_height: int(m, "sceneH") },
        temp_mushroom_influence: 0.0,
    };
    (inp, (int(m, "sunMod"), int(m, "moonMod")))
}

/// The per-tick comparison of the port's sky with the probe's lines. `cloud_draws` is the tick's DrawBG cloud draws.
/// Failures go to `fails` (scope, tick, field, reason).
#[allow(clippy::too_many_arguments)]
pub fn compare_tick(sky: &mut SkyRun, fails: &mut Vec<Fail>, label: &str, tick: u32, inp: &SkyIn, in_mods: (i32, i32), sizes: &SkySizes, log: &SkyLog, cloud_draws: &[CloudDraw]) {
    let key = (label.to_string(), tick);
    let mut fail = |scope: &'static str, field: &str, reason: String| fails.push(Fail { scope, tick, field: field.to_string(), reason });
    // The carried modY values against vanilla's at the tick's start.
    if sky.sky.sun_mod_y as i32 != in_mods.0 {
        fail("sky.in", "in.sunMod", format!("vanilla {} port {}", in_mods.0, sky.sky.sun_mod_y));
    }
    if sky.sky.moon_mod_y as i32 != in_mods.1 {
        fail("sky.in", "in.moonMod", format!("vanilla {} port {}", in_mods.1, sky.sky.moon_mod_y));
    }
    // Star state (`[bg-sky-stars]`): count, dayCheck and the 13 field hashes.
    let sl = log.stars.get(&key).expect("bg-sky-stars line");
    let st_n = sky.stars.num_stars;
    if sl.get("n").map(|s| s.as_str()) != Some(&st_n.to_string()) {
        fail("stars.state", "stars.n", format!("vanilla {:?} port {}", sl.get("n"), st_n));
    }
    let dc = if sky.stars.day_check { "1" } else { "0" };
    if sl.get("dc").map(|s| s.as_str()) != Some(dc) {
        fail("stars.state", "stars.dc", format!("vanilla {:?} port {}", sl.get("dc"), dc));
    }
    for (name, h) in star_fields(&sky.stars) {
        let want = sl.get(name).cloned().unwrap_or_default();
        if want != format!("{h:016x}") {
            fail("stars.state", &format!("stars.{name}"), format!("vanilla {want} port {h:016x}"));
        }
    }
    if tick == 0 && std::env::var("CLOUD_DUMP").is_ok() && label == "dawn.space.forest.x150" {
        for (i, c) in sky.clouds.iter().take(24).enumerate() {
            eprintln!("[port-cloud-dump] {label} i={i} pos={:08x},{:08x} scale={:08x} type={} active={} alpha={:08x} w={} h={}", c.position[0].to_bits(), c.position[1].to_bits(), c.scale.to_bits(), c.type_, c.active as i32, c.alpha.to_bits(), c.width, c.height);
        }
    }
    // Cloud state (`[bg-sky-clouds]`).
    let cl = log.clouds.get(&key).expect("bg-sky-clouds line");
    for (name, h) in cloud_fields(&sky.clouds) {
        let want = cl.get(name).cloned().unwrap_or_default();
        if want != format!("{h:016x}") {
            fail("clouds.state", &format!("clouds.{name}"), format!("vanilla {want} port {h:016x}"));
        }
    }
    // Draws: the sun/moon, star and cloud digests (a call that is not made digests as 0/0, as the probe's zeros).
    let sd: SkyDraws = sky.draw(inp, sizes);
    let (sun_n, sun_h) = if sd.sun_called { digest(&sd.sun) } else { (0, 0) };
    let (star_n, star_h) = if sd.stars_called { digest(&sd.stars) } else { (0, 0) };
    if tick == 0 && label == "dawn.space.forest.x150" && std::env::var("CLOUD_DUMP").is_ok() {
        for d in cloud_draws { eprintln!("[port-cloud-canon] {}", d.canonical()); }
    }
    let (cl_n, cl_h) = bg_cloud::cloud_digest(cloud_draws);
    let dl = log.draw.get(&key).expect("bg-sky-draw line");
    for (name, got, scope) in [("sun", (sun_n, sun_h), "draw.sun"), ("stars", (star_n, star_h), "draw.stars"), ("clouds", (cl_n, cl_h), "draw.clouds")] {
        let want = parse_digest(dl.get(name).expect("draw field"));
        if want != got {
            fail(scope, &format!("draw.{name}"), format!("vanilla {}/{:016x} port {}/{:016x}", want.0, want.1, got.0, got.1));
        }
    }
    // The outputs after the draws: modY after the decay, starsHit.
    let ol = log.out.get(&key).expect("bg-sky-out line");
    if ol.get("sunMod").map(|s| s.as_str()) != Some(&sky.sky.sun_mod_y.to_string()) {
        fail("out", "out.sunMod", format!("vanilla {:?} port {}", ol.get("sunMod"), sky.sky.sun_mod_y));
    }
    if ol.get("moonMod").map(|s| s.as_str()) != Some(&sky.sky.moon_mod_y.to_string()) {
        fail("out", "out.moonMod", format!("vanilla {:?} port {}", ol.get("moonMod"), sky.sky.moon_mod_y));
    }
    if ol.get("starsHit").map(|s| s.as_str()) != Some(&sky.sky.stars_hit.to_string()) {
        fail("out", "out.starsHit", format!("vanilla {:?} port {}", ol.get("starsHit"), sky.sky.stars_hit));
    }
}
