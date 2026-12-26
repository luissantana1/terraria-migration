//! Plan 69 (7f1a): the background sweep's record, loaded and censused.
//!
//! `cargo run --release -p trs_present --example bg_sweep_check -- <bg sweep run log>`: reads the probe's `BG_SWEEP_ALL`
//! output (`[bg-state] <label> t=<tick> tod=.. depth=.. biome=.. col=.. pref=<style> <field>=<value> ...` lines, and
//! `[bg-throw]`), and prints a census: the states and ticks, the distinct fields, how often each field is `missing`, the
//! value histogram of the style fields, and the ticks that threw. It does not compare: `tools/bg-sweep-compare.py` compares
//! two runs and writes the status. The port's background state machine (7f1b) is not here yet, so this reads only.

use std::collections::BTreeMap;

// Plan 69 (7f5): the sky's per-tick check (stars, clouds, sun/moon draws); see bg_sky_check.rs.
#[path = "bg_sweep_sky/sky_check.rs"]
mod sky_check;
// Plan 69 (7f7a part D1b): the BG_AMB scope's lines (the ambient sky of each state, for the registry).
#[path = "bg_sweep_amb/amb_world.rs"]
mod amb_world;
use std::io::BufRead;

struct BgTick {
    label: String,
    tick: u32,
    fields: BTreeMap<String, String>,
}

fn parse_state(line: &str) -> Option<BgTick> {
    let rest = line.strip_prefix("[bg-state] ")?;
    let mut tokens = rest.split_whitespace();
    let label = tokens.next()?.to_string();
    let mut tick = 0u32;
    let mut fields = BTreeMap::new();
    for tok in tokens {
        let Some((k, v)) = tok.split_once('=') else { continue };
        if k == "t" {
            tick = v.parse().ok()?;
        } else {
            fields.insert(k.to_string(), v.to_string());
        }
    }
    Some(BgTick { label, tick, fields })
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: bg_sweep_check <bg sweep run log> [--port OUT.json]");
    if std::env::args().nth(2).as_deref() == Some("--port") {
        let out = std::env::args().nth(3);
        run_port_compare(&path, out.as_deref());
        return;
    }
    let reader = std::io::BufReader::new(std::fs::File::open(&path).expect("open log"));
    let mut ticks: Vec<BgTick> = Vec::new();
    let mut throws = 0usize;
    let mut sweep_line = String::new();
    for line in reader.lines().map_while(Result::ok) {
        if line.starts_with("[bg-throw] ") {
            throws += 1;
        } else if line.starts_with("[sweep] bg states") {
            sweep_line = line.clone();
        } else if let Some(t) = parse_state(&line) {
            ticks.push(t);
        }
    }
    let mut labels: Vec<&str> = ticks.iter().map(|t| t.label.as_str()).collect();
    labels.dedup();
    let distinct_states = {
        let mut v = labels.clone();
        v.sort_unstable();
        v.dedup();
        v.len()
    };
    println!("states {distinct_states} ticks {} throws {throws}", ticks.len());
    if !sweep_line.is_empty() {
        println!("probe: {sweep_line}");
    }
    // Per field: how many ticks carry it, how many say `missing`, and the value histogram for the style-like fields.
    let mut missing: BTreeMap<&str, usize> = BTreeMap::new();
    let mut present: BTreeMap<&str, usize> = BTreeMap::new();
    let mut hist: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for t in &ticks {
        for (k, v) in &t.fields {
            *present.entry(k.as_str()).or_default() += 1;
            if v == "missing" {
                *missing.entry(k.as_str()).or_default() += 1;
            }
        }
        for key in ["bgStyle", "undergroundBackground", "oldUndergroundBackground", "pref", "instantBGTransitionCounter"] {
            let v = if key == "pref" { t.fields.get("pref") } else { t.fields.get(key) };
            if let Some(v) = v {
                *hist.entry(key).or_default().entry(v.as_str()).or_default() += 1;
            }
        }
    }
    println!("fields: {}", present.len());
    for (k, n) in &present {
        let m = missing.get(k).copied().unwrap_or(0);
        println!("  {k}: ticks {n}, missing {m}");
    }
    for (k, h) in &hist {
        let parts: Vec<String> = h.iter().map(|(v, n)| format!("{v}:{n}")).collect();
        println!("hist {k}: {}", parts.join(" "));
    }
    // The first and the last tick of the first state, as a sample of the record.
    if let Some(first) = ticks.first() {
        println!("sample {} t={}: {}", first.label, first.tick, first.fields.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "));
    }
}

// ---- Plan 69 (7f1b): the port over the same 600 states x 40 ticks, compared field by field with the vanilla log. ----
//
// The inputs are rebuilt from each state's label, as `ProbeBgSweepAll` sets them: the four times (no effect on the
// state part), the five depth rows (screen top at tile rows 20, 150, 200, 300 and maxTilesY - 120; the default
// maxTilesY 2401 of Main.cs 1090 with no world loaded), the ten zone sets, and the three camera columns (x = col*16 - 400).
// The probe's per-state reset is mirrored; the forest animation counters persist within a slice of 100 states (the probe
// runs six processes) and restart at each slice start.

use trs_present::bg_state::{animate_backgrounds, draw_background_state, draw_bg_state, get_preferred_bg_style, BgState, BgWorld, DesertSets, Screen, Scene};
use trs_present::bg_surface::{draw_bg_prelude, draw_surface_bg, underworld_flash_overlay, SkyCalls};
use trs_present::bg_layers::{draw_background_layers, DrawCtx, LayerEnv};
use trs_present::bg_draw::{self, digest, BgDraw, BgLightEnv, UnderworldEnv};

const DEPTHS: [&str; 5] = ["space", "surface", "underground", "cavern", "underworld"];
const DEPTH_ROWS: [i32; 4] = [20, 150, 200, 300];
const BIOMES: [&str; 10] = ["forest", "desert", "snow", "jungle", "corruption", "crimson", "hallow", "beach", "glowshroom", "undergroundDesert"];
const COLUMNS: [i32; 3] = [150, 320, 600];
const MAX_TILES_Y: i32 = 2401;

/// The fields the port computes, and the ones it does not (vanilla writes them in the geometry of the draws).
const PORTED_FIELDS: [&str; 16] = [
    "bgStyle", "bgDelay", "instantBGTransitionCounter", "backgroundLayerTransitionSpeed", "undergroundBackground",
    "oldUndergroundBackground", "ugBackTransition", "bgAlphaFrontLayer", "bgAlphaFarBackLayer", "bgScroll",
    "treeMntBGSet1", "treeMntBGSet2", "treeMntBGSet3", "treeMntBGSet4", "_drawBackground_backTexture",
    "_drawBackground_oldBackTexture",
];
const EXTRA_PORTED: [&str; 3] = ["ColorOfTheSkies", "ColorOfSurfaceBackgroundsBase", "globalBrightness"];
/// The final values, after `DrawBackground` (7f1b-geo-layers): the seven geometry fields, the loop counts the layers
/// carry, and `hellBlackBoxBottom`. The port's layers write them (`bg_layers`); the check compares them bit for bit.
const FINAL_FIELDS: [&str; 10] = [
    "bgTopY", "bgStartX", "bgStartY", "bgScale", "bgParallax", "bgWidthScaled", "ColorOfSurfaceBackgroundsModified",
    "bgLoops", "bgLoopsY", "hellBlackBoxBottom",
];

fn label_inputs(label: &str) -> (Scene, Screen) {
    let parts: Vec<&str> = label.split('.').collect();
    let (depth, biome, col) = (parts[1], parts[2], parts[3].trim_start_matches('x').parse::<i32>().unwrap());
    let row = match depth {
        "space" => DEPTH_ROWS[0],
        "surface" => DEPTH_ROWS[1],
        "underground" => DEPTH_ROWS[2],
        "cavern" => DEPTH_ROWS[3],
        _ => MAX_TILES_Y - 120,
    };
    let mut s = Scene { snow_tile_threshold: 1500, jungle_tile_threshold: 140, ..Default::default() };
    let bi = BIOMES.iter().position(|b| *b == biome).unwrap();
    match bi {
        1 => s.zone_desert = true,
        2 => { s.zone_snow = true; s.snow_tile_count = 500; }
        3 => { s.zone_jungle = true; s.jungle_tile_count = 500; }
        4 => { s.zone_corrupt = true; s.evil_tile_count = 500; }
        5 => { s.zone_crimson = true; s.blood_tile_count = 500; }
        6 => { s.zone_hallow = true; s.holy_tile_count = 500; }
        7 => s.zone_beach = true,
        8 => s.zone_glowshroom = true,
        9 => { s.zone_desert = true; }
        _ => {}
    }
    let screen = Screen { x: col as f32 * 16.0 - 400.0, y: row as f32 * 16.0 - 300.0, width: 800, height: 600 };
    (s, screen)
}

fn world() -> BgWorld {
    BgWorld {
        menu_day: None,
        world_surface: 150.0,
        rock_layer: 230.0,
        max_tiles_y: MAX_TILES_Y,
        cave_back_x: [200, 400, 600, 800],
        cave_back_style: [0, 1, 2, 3],
        tree_x: [250, 400, 550, 700],
        ice_back_style: 0,
        jungle_back_style: 0,
        hell_back_style: 0,
        world_id: 0,
        jungle_bg: 0,
        hallow_bg: 0,
        tree_bg: [0, 0, 0, 0],
        desert: DesertSets::default(),
        background_enabled: true,
    }
}

/// One tick of the port as the log writes it: field -> value text (the same format as the probe's `BgDump`).
fn port_fields(st: &BgState, pref: i32) -> Vec<(String, String)> {
    let f = |v: f32| format!("{}", v);
    let arr_f = |a: &[f32]| a.iter().map(|v| f(*v)).collect::<Vec<_>>().join(",");
    let arr_i = |a: &[i32]| a.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
    let mut out = vec![
        ("pref".to_string(), pref.to_string()),
        ("globalBrightness".to_string(), f(st.global_brightness)),
        ("bgStyle".to_string(), st.bg_style.to_string()),
        ("bgDelay".to_string(), st.bg_delay.to_string()),
        ("instantBGTransitionCounter".to_string(), st.instant_bg_transition_counter.to_string()),
        ("backgroundLayerTransitionSpeed".to_string(), f(st.background_layer_transition_speed)),
        ("undergroundBackground".to_string(), st.underground_background.to_string()),
        ("oldUndergroundBackground".to_string(), st.old_underground_background.to_string()),
        ("ugBackTransition".to_string(), f(st.ug_back_transition)),
        ("bgAlphaFrontLayer".to_string(), arr_f(&st.alpha_front_layer)),
        ("bgAlphaFarBackLayer".to_string(), arr_f(&st.alpha_far_back_layer)),
        ("bgScroll".to_string(), st.bg_scroll.to_string()),
    ];
    for (k, set) in st.tree_mnt_bg_set.iter().enumerate() {
        out.push((format!("treeMntBGSet{}", k + 1), arr_i(set)));
    }
    out.push(("_drawBackground_backTexture".to_string(), arr_i(&st.draw_background_back_texture)));
    out.push(("_drawBackground_oldBackTexture".to_string(), arr_i(&st.draw_background_old_back_texture)));
    out.push(("ColorOfTheSkies".to_string(), st.color_of_the_skies.to_string()));
    out.push(("ColorOfSurfaceBackgroundsBase".to_string(), st.color_of_surface_backgrounds_base.to_string()));
    out
}

/// Compare one field: f32 values bit for bit (both parsed as f32), everything else as text.
fn same_value(field: &str, vanilla: &str, port: &str) -> bool {
    if field == "globalBrightness" || field == "backgroundLayerTransitionSpeed" || field == "ugBackTransition" || field.starts_with("bgAlpha") {
        let parse = |s: &str| -> Vec<u32> { s.split(',').map(|x| x.parse::<f32>().unwrap().to_bits()).collect() };
        return parse(vanilla) == parse(port);
    }
    vanilla == port
}

/// The seven geometry fields the surface draw writes (7f1b-geo, surface part), compared with the `[bg-surface]` line
/// (the values after `DrawBG`, before `DrawBackground`), and the cloud state and `scAdj` the surface reads.
const SURFACE_FIELDS: [&str; 10] = [
    "bgTopY", "bgStartX", "bgStartY", "bgScale", "bgParallax", "bgWidthScaled", "ColorOfSurfaceBackgroundsModified",
    "cloudBGAlpha", "cloudBGX", "scAdj",
];

/// The bit pattern of a vanilla field value (the probe's text), per field type.
fn vanilla_bits(field: &str, text: &str) -> Vec<u64> {
    let f32s = |t: &str| t.parse::<f32>().expect("f32").to_bits() as u64;
    match field {
        "bgParallax" => vec![text.parse::<f64>().expect("f64").to_bits()],
        "bgStartX" | "bgStartY" | "bgWidthScaled" | "bgLoops" | "bgLoopsY" => vec![text.parse::<i64>().expect("int") as u64],
        "ColorOfSurfaceBackgroundsModified" => vec![text.parse::<u64>().expect("color")],
        "cloudBGX" => text.split(',').map(f32s).collect(),
        _ => vec![f32s(text)],
    }
}

/// The port's bit pattern for the same field.
fn port_bits(field: &str, g: &trs_present::bg_surface::SurfaceGeo) -> Vec<u64> {
    match field {
        "bgTopY" => vec![g.bg_top_y.to_bits() as u64],
        "bgStartX" => vec![g.bg_start_x as i64 as u64],
        "bgStartY" => vec![g.bg_start_y as i64 as u64],
        "bgScale" => vec![g.bg_scale.to_bits() as u64],
        "bgParallax" => vec![g.bg_parallax.to_bits()],
        "bgWidthScaled" => vec![g.bg_width_scaled as i64 as u64],
        "ColorOfSurfaceBackgroundsModified" => vec![g.color_modified as u64],
        "cloudBGAlpha" => vec![g.cloud_bg_alpha.to_bits() as u64],
        "cloudBGX" => vec![g.cloud_bg_x[0].to_bits() as u64, g.cloud_bg_x[1].to_bits() as u64],
        "scAdj" => vec![g.sc_adj.to_bits() as u64],
        "bgLoops" => vec![g.bg_loops as i64 as u64],
        "bgLoopsY" => vec![g.bg_loops_y as i64 as u64],
        "hellBlackBoxBottom" => vec![g.hell_black_box_bottom.to_bits() as u64],
        _ => unreachable!("{field}"),
    }
}

/// Parses `key=value` tokens of a `[bg-surface]` or `[bg-state]` line (after the label and `t=`).
fn kv_tokens(line: &str) -> (String, u32, BTreeMap<String, String>) {
    let mut tokens = line.split_whitespace();
    tokens.next();
    let label = tokens.next().unwrap().to_string();
    let mut tick = 0u32;
    let mut map = BTreeMap::new();
    for tok in tokens {
        let Some((k, v)) = tok.split_once('=') else { continue };
        if k == "t" {
            tick = v.parse().unwrap();
        } else {
            map.insert(k.to_string(), v.to_string());
        }
    }
    (label, tick, map)
}

fn ints(r: &BTreeMap<String, String>, key: &str) -> Vec<i32> {
    r[key].split(',').map(|x| x.parse().unwrap()).collect()
}

fn arr3(r: &BTreeMap<String, String>, key: &str) -> [i32; 3] {
    let v = ints(r, key);
    [v[0], v[1], v[2]]
}

fn flag(r: &BTreeMap<String, String>, key: &str) -> bool {
    r[key] == "1"
}

/// The layers' inputs the `[bg-surface]` line carries (`drawToScreen`, `offScreenRange`, `caveParallax`, the camera's
/// scaled Y): the probe's `SurfaceDump` (plan 69, 7f1b-geo-layers).
fn layer_inputs(r: &BTreeMap<String, String>) -> LayerEnv {
    LayerEnv {
        cave_parallax: r["caveParallax"].parse::<f32>().unwrap(),
        draw_to_screen: flag(r, "drawToScreen"),
        off_screen_range: r["offScreenRange"].parse().unwrap(),
        camera_scaled_y: r["camScaledY"].parse::<f32>().unwrap(),
    }
}

fn surface_inputs(r: &BTreeMap<String, String>, screen: &Screen, sizes: &trs_present::bg_surface::SheetSizes) -> (trs_present::bg_surface::SurfaceEnv, trs_present::bg_surface::SurfaceIds) {
    use trs_present::bg_surface::{DesertVariant, SurfaceEnv, SurfaceIds};
    let f = |k: &str| r[k].parse::<f32>().unwrap();
    let tree = |n: &str| arr3(r, n);
    let tm = [tree("treeBGSet1"), tree("treeBGSet2"), tree("treeBGSet3"), tree("treeBGSet4")];
    let variant = |p: &str| DesertVariant { backgrounds: { let v = ints(r, p); [v[0], v[1], v[2]] }, has_any: flag(r, &format!("{p}Any")) };
    let env = SurfaceEnv {
        horizon: Default::default(),
        screen_x: screen.x,
        screen_y: screen.y,
        screen_width: screen.width,
        screen_height: screen.height,
        world_surface: 150.0,
        max_tiles_y: MAX_TILES_Y,
        atmo: f("atmo"),
        day_rate: r["dayRate"].parse().unwrap(),
        wind_speed_current: f("windSpeedCurrent"),
        cloud_bg_active: f("cloudBGActive"),
        process_cloud_alpha: f("processCloudAlpha"),
        cloud_alpha: f("cloudAlpha"),
        graveyard_visual_intensity: f("GraveyardVisualIntensity"),
        mouse_text_color: r["mouseTextColor"].parse().unwrap(),
        allow_sky_movement: flag(r, "allowSkyMovement"),
        game_menu: flag(r, "gameMenu"),
        map_fullscreen: flag(r, "mapFullscreen"),
        remix_world: flag(r, "remixWorld"),
        remix_world_gen: flag(r, "WG.remixWorldGen"),
        drunk_world_gen: flag(r, "WG.drunkWorldGen"),
        only_shimmer_ocean_worlds_generation: false,
        vampire_seed: false,
        not_the_bees_world: false,
        background_enabled: true,
        sizes: sizes.clone(),
        // Set per tick from the `[bg-surf]` line by the caller.
        background_counter: 0,
        holy_tile_count: 0,
        flash_power: [0.0; 13],
    };
    let ids = SurfaceIds {
        tree_bg_set: tm,
        cloud_bg: { let v = ints(r, "cloudBG"); [v[0], v[1]] },
        snow_mnt_bg: { let v = ints(r, "snowMntBG"); [v[0], v[1]] },
        ocean_bg: r["oceanBG"].parse().unwrap(),
        background: r["background"].parse().unwrap(),
        mushroom_bg: arr3(r, "mushroomBG"),
        corrupt_bg: arr3(r, "corruptBG"),
        crimson_bg: arr3(r, "crimsonBG"),
        hallow_bg: arr3(r, "hallowBG"),
        snow_bg: arr3(r, "snowBG"),
        jungle_bg: arr3(r, "jungleBG"),
        desert_pure: variant("desertPure"),
        desert_corrupt: variant("desertCorrupt"),
        desert_crimson: variant("desertCrimson"),
        desert_hallow: variant("desertHallow"),
        world_desert_bg: r["WG.desertBG"].parse().unwrap(),
        world_crimson_bg: r["WG.crimsonBG"].parse().unwrap(),
        world_hallow_bg: r["WG.hallowBG"].parse().unwrap(),
    };
    (env, ids)
}

/// Plan 69 (7f3): the probe's tile pattern (`BgPattern`): tiles only in its five bands (x 100..760, rows -40..+80 around
/// rows 20, 150, 200, 300 and maxTilesY-120). Active where (x*5+y*11)%6 == 0; the wall is 1 where (x+y)%3 == 0, else 0.
fn pattern_region(x: i32, y: i32) -> bool {
    if !(100..760).contains(&x) || !(0..MAX_TILES_Y).contains(&y) {
        return false;
    }
    [20, 150, 200, 300, MAX_TILES_Y - 120].iter().any(|&r| y >= (r - 40).max(0) && y < (r + 80).min(MAX_TILES_Y))
}

/// The probe's lighting is the no-lights stub (`Lighting.Initialize`, no light sources), so the engine light is 0 on every
/// cell: the vanilla draws record black (and the 0.75 fade as alpha 191). Walls: wall 0 is a light wall (`wallLight[0]`),
/// wall 1 is not.
struct PatternEnv;

impl BgLightEnv for PatternEnv {
    fn engine_light(&self, _x: i32, _y: i32) -> [f32; 3] {
        [0.0; 3]
    }
    fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool {
        x >= fluff && x < MAX_TILES_X - fluff && y >= fluff && y < MAX_TILES_Y - fluff
    }
    fn tile_active(&self, x: i32, y: i32) -> bool {
        pattern_region(x, y) && (x * 5 + y * 11) % 6 == 0
    }
    fn wall_light_at(&self, x: i32, y: i32) -> bool {
        let wall = if pattern_region(x, y) && (x + y) % 3 == 0 { 1 } else { 0 };
        wall == 0
    }
}

/// `Main.maxTilesX` of the probe's sweep world (only the `InWorld` bound uses it; the bands stay below 760).
const MAX_TILES_X: i32 = 4200;

/// The scopes the draw comparison covers (7f3). Surface and space are 7f4.
const DRAW_SCOPE: [&str; 3] = ["underground", "cavern", "underworld"];

fn run_port_compare(path: &str, status_out: Option<&str>) {
    let reader = std::io::BufReader::new(std::fs::File::open(path).expect("open log"));
    // Vanilla ticks per label, in log order; the surface records and the sheet sizes (the first copy of each).
    let mut vanilla: Vec<BgTick> = Vec::new();
    let mut surface: BTreeMap<(String, u32), BTreeMap<String, String>> = BTreeMap::new();
    let mut size_w: BTreeMap<usize, i32> = BTreeMap::new();
    let mut size_h: BTreeMap<usize, i32> = BTreeMap::new();
    // Vanilla's per-tick draw digest: (label, tick) -> (count, fnv).
    let mut draw_map: BTreeMap<(String, u32), (usize, u64)> = BTreeMap::new();
    // Plan 69 (7f4a): vanilla's surface digest and its inputs per tick: (count, fnv, GetBackgroundCounter, HolyTileCount, flash bits).
    let mut surf_map: BTreeMap<(String, u32), (usize, u64, u32, i32, [f32; 13])> = BTreeMap::new();
    // The underworld constants of the sweep: underworldBG and the sheet sizes (`[bg-uw]`, `[bg-uw-size]`).
    let mut uw_bg: [i32; 5] = [10, 11, 12, 13, 9];
    let mut uw_w: BTreeMap<usize, i32> = BTreeMap::new();
    let mut uw_h: BTreeMap<usize, i32> = BTreeMap::new();
    for line in reader.lines().map_while(Result::ok) {
        if let Some(t) = parse_state(&line) {
            vanilla.push(t);
        } else if line.starts_with("[bg-surface] ") {
            let (label, tick, map) = kv_tokens(&line);
            surface.insert((label, tick), map);
        } else if let Some(rest) = line.strip_prefix("[bg-draws] ") {
            // "<label> t=<k> n=<count> fnv=<hex16> json=<lines>"
            let v: Vec<&str> = rest.split_whitespace().collect();
            let tick: u32 = v[1].trim_start_matches("t=").parse().unwrap();
            let n: usize = v[2].trim_start_matches("n=").parse().unwrap();
            let h = u64::from_str_radix(v[3].trim_start_matches("fnv="), 16).unwrap();
            draw_map.insert((v[0].to_string(), tick), (n, h));
        } else if let Some(rest) = line.strip_prefix("[bg-surf] ") {
            // "<label> t=<k> n=<count> fnv=<hex16> counter=<u32> holy=<i32> flash=<13 x hex32 float bits>"
            let v: Vec<&str> = rest.split_whitespace().collect();
            let tick: u32 = v[1].trim_start_matches("t=").parse().unwrap();
            let n: usize = v[2].trim_start_matches("n=").parse().unwrap();
            let h = u64::from_str_radix(v[3].trim_start_matches("fnv="), 16).unwrap();
            let counter: u32 = v[4].trim_start_matches("counter=").parse().unwrap();
            let holy: i32 = v[5].trim_start_matches("holy=").parse().unwrap();
            let mut flash = [0f32; 13];
            for (i, bits) in v[6].trim_start_matches("flash=").split(',').enumerate() {
                flash[i] = f32::from_bits(u32::from_str_radix(bits, 16).unwrap());
            }
            surf_map.insert((v[0].to_string(), tick), (n, h, counter, holy, flash));
        } else if let Some(rest) = line.strip_prefix("[bg-uw] underworldBG=") {
            let list = rest.split_whitespace().next().unwrap_or("");
            for (i, part) in list.split(',').enumerate().take(5) {
                uw_bg[i] = part.parse().unwrap();
            }
        } else if let Some(rest) = line.strip_prefix("[bg-uw-size] ") {
            let v: Vec<&str> = rest.split_whitespace().collect();
            let i: usize = v[0].parse().unwrap();
            uw_w.entry(i).or_insert(v[1].parse().unwrap());
            uw_h.entry(i).or_insert(v[2].parse().unwrap());
        } else if let Some(rest) = line.strip_prefix("[bg-size] ") {
            let v: Vec<&str> = rest.split_whitespace().collect();
            let i: usize = v[0].parse().unwrap();
            size_w.entry(i).or_insert(v[1].parse().unwrap());
            size_h.entry(i).or_insert(v[2].parse().unwrap());
        }
    }
    let n_sizes = size_w.keys().max().map_or(0, |m| m + 1);
    let sizes = trs_present::bg_surface::SheetSizes {
        width: (0..n_sizes).map(|i| *size_w.get(&i).unwrap_or(&0)).collect(),
        height: (0..n_sizes).map(|i| *size_h.get(&i).unwrap_or(&0)).collect(),
    };
    let mut state_order: Vec<String> = Vec::new();
    for t in &vanilla {
        if state_order.last() != Some(&t.label) {
            state_order.push(t.label.clone());
        }
    }
    let mut passing = 0usize;
    let mut surf_states_pass = 0usize;
    let mut total_tick_fields_fail = 0usize;
    let mut total_tick_fields_pass = 0usize;
    let mut surf_field_fail: BTreeMap<String, usize> = BTreeMap::new();
    let mut final_field_fail: BTreeMap<String, usize> = BTreeMap::new();
    let mut json_states: Vec<String> = Vec::new();
    // Draw comparison per scope: [states pass, states fail, ticks pass, ticks fail], and the first mismatches.
    let mut draw_scope: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    let mut draw_mismatches: Vec<String> = Vec::new();
    // Plan 69 (7f4a): the surface draw comparison: per depth [states pass, states fail, ticks pass, ticks fail] over the states
    // in scope, the states skipped with their reason, and the first mismatches.
    let mut surf_scope: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    let mut surf_skip: BTreeMap<String, usize> = BTreeMap::new();
    let mut surf_mismatches: Vec<String> = Vec::new();
    let uw_sizes: Vec<(i32, i32)> = (0..uw_w.keys().max().map_or(0, |m| m + 1)).map(|i| (*uw_w.get(&i).unwrap_or(&0), *uw_h.get(&i).unwrap_or(&0))).collect();
    let mut st = BgState::default();
    let mut geo = trs_present::bg_surface::SurfaceGeo::default();
    let w = world();
    // Plan 69 (7f5): the sky lines, and every failing sky check (state label, check).
    let sky_log = sky_check::SkyLog::read(path);
    let mut sky_all: Vec<(String, sky_check::Fail)> = Vec::new();
    let mut idx = 0usize;
    // Plan 69 (7f7a part D1b): the BG_AMB scope (a log with [bg-amb-spawn] lines runs the sky; without it the sky is None).
    let amb = amb_world::read(path);
    let amb_mode = !amb.spawn.is_empty();
    let (mut amb_spawn_fail, mut amb_active_ok, mut amb_active_fail) = (0usize, 0usize, 0usize);
    for label in &state_order {
        if idx % 100 == 0 {
            st.bg_frame_counter = [0; 16];
            st.bg_frame = [0; 16];
            geo = trs_present::bg_surface::SurfaceGeo::default();
        }
        // The probe's per-state reset (ProbeBgSweepAll): the forest sets to style 0, the style fields, the alpha layers,
        // ColorOfTheSkies (90, 120, 200), the brightness. The surface geometry and the clouds carry, as vanilla's statics do.
        st.tree_mnt_bg_set = [[7, 8]; 4];
        st.bg_style = 0;
        st.bg_delay = 0;
        st.instant_bg_transition_counter = 2;
        st.underground_background = 0;
        st.old_underground_background = 0;
        st.ug_back_transition = 0.0;
        st.bg_scroll = 0;
        st.alpha_front_layer = [0.0; 16];
        st.alpha_far_back_layer = [0.0; 16];
        st.color_of_the_skies = 4291328090;
        st.global_brightness = 1.0;
        // The state's random stream (ProbeBgSweepAll: `rand = new UnifiedRandom(20261209 + sn)`).
        let mut rand = trs_world::rng::UnifiedRandom::new(20261209 + idx as i32);
        // The sky's seeds for this state (the probe's ProbeSkyStateSeed).
        let mut sky = trs_present::bg_sky::SkyRun::for_sweep_state(idx as i32);
        // The state's sky registry: the ambient sky bound and spawned as the probe did (`[bg-amb-spawn]`), before its ticks.
        let mut amb_reg = trs_present::sky_registry::SkyRegistry::new();
        let amb_w = amb.input.get(label).map(amb_world::world).unwrap_or_default();
        if amb_mode {
            let mut asky = trs_present::sky_ambient::AmbientSky::new();
            asky.sizes = amb_world::sizes(&amb);
            amb_reg.bind("Ambience", Box::new(asky));
            amb_reg.reset();
            let sp = amb.spawn.get(label).expect("bg-amb-spawn line for every state");
            let lookup = amb_reg.snapshot_lookup();
            let activate = {
                let s = amb_reg.get_as_mut::<trs_present::sky_ambient::AmbientSky>("Ambience").expect("bound sky");
                s.spawn(&amb_w, 0, sp.ty, sp.seed, &|n| lookup.get(n))
            };
            if activate {
                amb_reg.activate("Ambience", [0.0, 0.0]).expect("activate");
            }
            if amb_reg.is_active("Ambience") != sp.active {
                amb_spawn_fail += 1;
            }
        }
        let mut sky_fails: Vec<sky_check::Fail> = Vec::new();
        let (scene, screen) = label_inputs(label);
        let mut ported_ok_ticks = 0usize;
        let mut state_pass_ticks = 0usize;
        let mut state_fail_ticks = 0usize;
        let mut surf_ok_ticks = 0usize;
        let mut fail_fields: BTreeMap<String, (u32, String)> = Default::default();
        let depth = label.split('.').nth(1).unwrap_or("").to_string();
        let in_draw_scope = DRAW_SCOPE.contains(&depth.as_str());
        let mut state_draw_ok = true;
        let mut state_draw_ticks = [0usize; 2];
        // Plan 69 (7f4b): every zone set is in the surface scope: the biome draws and the hallow block are ported, so no
        // state is skipped (the 7f4a skip rules are gone). A state whose draws differ is listed below as a FAIL.
        let surf_reason: Option<String> = None;
        let mut state_surf_ok = true;
        let mut state_surf_ticks = [0usize; 2];
        for van in vanilla.iter().filter(|t| &t.label == label) {
            // The tick, in vanilla's order: DoUpdate_AnimateBackgrounds, DrawBG (prelude, style, visibility, surface),
            // DrawBackground's state. (Cloud.UpdateClouds and resetClouds are not ported: see bg_surface's notes.)
            animate_backgrounds(&mut st);
            // The probe's SkyManager.Update before DrawBG (the BG_AMB scope).
            if amb_mode {
                amb_reg.update(&amb_w);
            }
            // `bgStartX` / `bgStartY` at the start of DrawBG are the values the layers left on the previous tick: the
            // port's own geometry carries them (no vanilla value is supplied).
            let rec = surface.get(&(label.clone(), van.tick)).expect("bg-surface line for every tick");
            let (mut env, ids) = surface_inputs(rec, &screen, &sizes);
            let sv = surf_map.get(&(label.clone(), van.tick)).expect("bg-surf line for every tick");
            env.background_counter = sv.2;
            env.holy_tile_count = sv.3;
            env.flash_power = sv.4;
            // Plan 69 (7f5): DoUpdate's stars and clouds (before DrawBG), then DrawBG's cloud reset.
            let sky_rec_in = sky_log.input.get(&(label.clone(), van.tick)).expect("bg-sky-in line");
            let (tin, in_mods) = sky_check::read_tick_in(sky_rec_in, rec["dayRate"].parse().expect("dayRate"));
            sky.update(&tin, st.alpha_front_layer[4], &sky_log.sizes);
            sky.begin_draw_bg(&tin, st.alpha_front_layer[4], &sky_log.sizes);
            let mut cloud_draws: Vec<trs_present::bg_cloud::CloudDraw> = Vec::new();
            draw_bg_prelude(&st, &mut geo, &env);
            draw_bg_state(&mut st, &w, &scene, &screen);
            let mut surf_draws: Vec<BgDraw> = Vec::new();
            let mut sky_opt: Option<SkyCalls> = if amb_mode { Some(SkyCalls { reg: &mut amb_reg, w: &amb_w }) } else { None };
            let surf_mask = draw_surface_bg(&st, &mut geo, &env, &ids, &mut rand, &mut sky_opt, &mut surf_draws, &sky.clouds, &mut cloud_draws);
            // DrawUnderworldBackground's overlay (area 12) is a DrawSurfaceBG* draw too (in the surface digest).
            underworld_flash_overlay(&env, &mut surf_draws);
            // The surface values (the `[bg-surface]` line) against the port.
            let mut surf_ok = true;
            for name in SURFACE_FIELDS.iter() {
                let vv = vanilla_bits(name, &rec[*name]);
                let pv = port_bits(name, &geo);
                if vv != pv {
                    surf_ok = false;
                    *surf_field_fail.entry((*name).to_string()).or_default() += 1;
                    fail_fields.entry(format!("surface {name}")).or_insert((van.tick, format!("vanilla {} port {:?}", rec[*name], pv)));
                }
            }
            if surf_ok { surf_ok_ticks += 1 }
            draw_background_state(&mut st, &w, &scene, &screen, 0.0);
            // Plan 69 (7f5): the sun, moon and star draws, and the comparison with the probe's sky lines.
            sky_check::compare_tick(&mut sky, &mut sky_fails, label, van.tick, &tin, in_mods, &sky_log.sizes, &sky_log, &cloud_draws);
            for f in sky_fails.drain(..) {
                sky_all.push((label.clone(), f));
            }
            let layer_env = layer_inputs(rec);
            // The draw list of the tick: DrawBG's DrawUnderworldBackground (always called by DrawBG), then DrawBackground.
            let mut draws: Vec<BgDraw> = Vec::new();
            let uw = UnderworldEnv {
                map_fullscreen: env.map_fullscreen,
                underworld_bg: uw_bg,
                sheets: uw_sizes.clone(),
                max_tiles_y: MAX_TILES_Y,
                screen_x: screen.x,
                screen_y: screen.y,
                screen_width: screen.width,
                screen_height: screen.height,
                global_time_hourly: 45.5,
                zoom: 1.0,
            };
            bg_draw::draw_underworld_background(&uw, &mut sky_opt, &mut draws);
            // The probe's [bg-amb-state] active flag of this tick, against the registry's.
            if amb_mode {
                let on = amb_reg.is_active("Ambience");
                match amb.active.get(&(label.clone(), van.tick)) {
                    Some(&v) if v == on => amb_active_ok += 1,
                    _ => amb_active_fail += 1,
                }
            }
            let magma_frame: i32 = rec.get("magmaBGFrame").and_then(|v| v.parse().ok()).unwrap_or(0);
            let pattern = PatternEnv;
            {
                // The light is zero, so GlobalBrightness does not change the colours (the first-line value is 1 here).
                let mut dc = Some(DrawCtx {
                    out: &mut draws,
                    light: &pattern,
                    gb: 1.0,
                    gfx_quality: 1.0,
                    magma_frame,
                    shimmer: 0.0,
                    max_tiles_x: MAX_TILES_X,
                    remix_world: false,
                });
                draw_background_layers(&st, &mut geo, &w, &screen, &layer_env, &sizes, 0.0, &mut dc);
            }
            // Plan 69 (7f7a D1b): the recorder files a draw by its direct caller: an ambient sky draw (called from the entities, not
            // from DrawSurfaceBG*) is in the general digest, first (the surface's calls precede the underworld's and the background's),
            // not in the surface digest. With the sky off there are no ambient draws and the lists are unchanged.
            let is_amb = |d: &BgDraw| matches!(d.sheet, trs_present::bg_draw::Sheet::Ambient(_));
            let surf_amb: Vec<BgDraw> = surf_draws.iter().filter(|d| is_amb(d)).cloned().collect();
            let surf_plain: Vec<BgDraw> = surf_draws.iter().filter(|d| !is_amb(d)).cloned().collect();
            let mut general: Vec<BgDraw> = surf_amb;
            general.extend(draws.iter().cloned());
            let (port_n, port_h) = digest(&general);
            if surf_reason.is_none() {
                // Plan 69 (7f4a): the surface draws of this tick against vanilla's `[bg-surf]` digest.
                let (sn, sh) = digest(&surf_plain);
                let ok = sn == sv.0 && sh == sv.1 && surf_mask == 0;
                if ok {
                    state_surf_ticks[0] += 1;
                } else {
                    state_surf_ok = false;
                    state_surf_ticks[1] += 1;
                    if surf_mismatches.len() < 12 {
                        surf_mismatches.push(format!("{label} t={} port n={sn} fnv={sh:016x} mask={surf_mask:#x} vanilla n={} fnv={:016x}", van.tick, sv.0, sv.1));
                    }
                }
            }
            // Debug: BG_DUMP="<label> <tick>" writes the port's draws of that tick (one JSON line each) to stdout.
            if let Ok(want) = std::env::var("BG_DUMP") {
                if want == format!("{label} {}", van.tick) {
                    for d in &general {
                        println!("PORT {}", d.json());
                    }
                }
            }
            if in_draw_scope {
                match draw_map.get(&(label.clone(), van.tick)) {
                    Some(&(vn, vh)) if vn == port_n && vh == port_h => state_draw_ticks[0] += 1,
                    Some(&(vn, vh)) => {
                        state_draw_ok = false;
                        state_draw_ticks[1] += 1;
                        if draw_mismatches.len() < 12 {
                            draw_mismatches.push(format!("{label} t={} port n={port_n} fnv={port_h:016x} vanilla n={vn} fnv={vh:016x}", van.tick));
                        }
                    }
                    None => {
                        state_draw_ok = false;
                        state_draw_ticks[1] += 1;
                    }
                }
            }
            let pref = get_preferred_bg_style(&st, &scene, &w, &screen);
            let port = port_fields(&st, pref);
            let mut tick_ok = true;
            for (name, pv) in &port {
                let Some(vv) = van.fields.get(name) else { continue };
                if !same_value(name, vv, pv) {
                    tick_ok = false;
                    total_tick_fields_fail += 1;
                    let e = fail_fields.entry(name.clone()).or_insert((van.tick, format!("tick {} vanilla {} port {}", van.tick, vv, pv)));
                    e.0 += 1;
                } else {
                    total_tick_fields_pass += 1;
                }
            }
            // The final geometry: vanilla's `[bg-state]` value is after DrawBackground's layers (the port's, `bg_layers`).
            for name in FINAL_FIELDS.iter() {
                if van.fields.contains_key(*name) {
                    let vv = &van.fields[*name];
                    let same = match *name {
                        "ColorOfSurfaceBackgroundsModified" => vanilla_bits(name, vv) == port_bits(name, &geo),
                        _ => vanilla_bits(name, vv) == port_bits(name, &geo),
                    };
                    if !same {
                        tick_ok = false;
                        total_tick_fields_fail += 1;
                        *final_field_fail.entry((*name).to_string()).or_default() += 1;
                        fail_fields.entry((*name).to_string()).or_insert((van.tick, "final value after DrawBackground (the port's layers) differs".to_string())).0 += 1;
                    }
                }
            }
            if tick_ok { state_pass_ticks += 1 } else { state_fail_ticks += 1 }
            if port.iter().all(|(n, pv)| van.fields.get(n).map_or(true, |vv| same_value(n, vv, pv))) { ported_ok_ticks += 1 }
        }
        match &surf_reason {
            None => {
                let e = surf_scope.entry(depth.clone()).or_insert([0; 4]);
                e[0] += usize::from(state_surf_ok);
                e[1] += usize::from(!state_surf_ok);
                e[2] += state_surf_ticks[0];
                e[3] += state_surf_ticks[1];
            }
            Some(r) => *surf_skip.entry(r.clone()).or_default() += 1,
        }
        if in_draw_scope {
            let e = draw_scope.entry(depth.clone()).or_insert([0; 4]);
            e[0] += usize::from(state_draw_ok);
            e[1] += usize::from(!state_draw_ok);
            e[2] += state_draw_ticks[0];
            e[3] += state_draw_ticks[1];
        }
        let pass = state_fail_ticks == 0;
        if pass { passing += 1; }
        let surf_pass = surf_ok_ticks == vanilla.iter().filter(|t| &t.label == label).count();
        if surf_pass { surf_states_pass += 1; }
        let fails: Vec<String> = fail_fields
            .iter()
            .map(|(k, (n, why))| format!("{{\"field\":\"{k}\",\"first_tick\":{n},\"first\":\"{}\"}}", why.replace('"', "'")))
            .collect();
        json_states.push(format!(
            "{{\"state\":\"{label}\",\"status\":\"{}\",\"surface\":\"{}\",\"ticks_pass\":{state_pass_ticks},\"ticks_fail\":{state_fail_ticks},\"ported_ticks_ok\":{ported_ok_ticks},\"surface_ticks_ok\":{surf_ok_ticks},\"fields_failing\":[{}]}}",
            if pass { "PASS" } else { "FAIL" },
            if surf_pass { "PASS" } else { "FAIL" },
            fails.join(",")
        ));
        idx += 1;
    }
    if amb_mode {
        println!("BG_AMB: spawn active mismatches {amb_spawn_fail}; tick active PASS {amb_active_ok} FAIL {amb_active_fail}");
    }
    println!("port states {} PASS {} FAIL {}", state_order.len(), passing, state_order.len() - passing);
    println!("surface states {} PASS {} FAIL {}", state_order.len(), surf_states_pass, state_order.len() - surf_states_pass);
    println!("surface field-ticks failing: {:?}", surf_field_fail);
    println!("final (after DrawBackground) field-ticks failing: {:?}", final_field_fail);
    println!("port field-ticks pass {total_tick_fields_pass} fail {total_tick_fields_fail}");
    println!("ported fields: {} + extra {}; final fields: {}", PORTED_FIELDS.len(), EXTRA_PORTED.len(), FINAL_FIELDS.len());
    let mut draw_parts: Vec<String> = Vec::new();
    let (mut sp_all, mut sn_all) = (0usize, 0usize);
    for scope in DRAW_SCOPE.iter() {
        let c = draw_scope.get(*scope).copied().unwrap_or([0; 4]);
        sp_all += c[0];
        sn_all += c[1];
        println!("draw {scope}: states PASS {} FAIL {}; ticks PASS {} FAIL {}", c[0], c[1], c[2], c[3]);
        draw_parts.push(format!("\"{scope}\":{{\"states_pass\":{},\"states_fail\":{},\"ticks_pass\":{},\"ticks_fail\":{}}}", c[0], c[1], c[2], c[3]));
    }
    println!("draw PASS {} / {} in scope", sp_all, sp_all + sn_all);
    // Plan 69 (7f5): the sky, per scope: a state passes a scope when none of its ticks fails it.
    let n_states_sky = state_order.len();
    for (group, scopes) in [
        ("star state (count, dayCheck, 13 field hashes per tick)", &["stars.state"][..]),
        ("cloud state (12 field hashes of the 200 slots per tick)", &["clouds.state"][..]),
        ("sun/moon draw (sun digest, sunMod/moonMod/starsHit outputs)", &["draw.sun", "out"][..]),
        ("star draw (DrawStarsInBackground digest)", &["draw.stars"][..]),
        ("cloud draw (DrawBG cloud digest)", &["draw.clouds"][..]),
        ("sky input check (the port's carried sunMod/moonMod against vanilla)", &["sky.in"][..]),
    ] {
        let failing: std::collections::BTreeSet<&str> = sky_all.iter().filter(|(_, f)| scopes.contains(&f.scope)).map(|(l, _)| l.as_str()).collect();
        println!("sky {group}: PASS {} / {} states; FAIL {}", n_states_sky - failing.len(), n_states_sky, failing.len());
    }
    // The first failure of each state and scope (never masked: every failing state is listed).
    let mut first: BTreeMap<(String, &str), (u32, String, String)> = BTreeMap::new();
    for (l, f) in &sky_all {
        first.entry((l.clone(), f.scope)).or_insert((f.tick, f.field.clone(), f.reason.clone()));
    }
    for ((l, scope), (t, field, reason)) in &first {
        println!("sky FAIL {l} {scope} t={t} field={field}: {reason}");
    }
    for m in &draw_mismatches {
        println!("draw mismatch: {m}");
    }
    // Plan 69 (7f4a): the surface draws over the forest/default states (the scope above).
    let (mut ssp, mut ssn) = (0usize, 0usize);
    let mut surf_parts: Vec<String> = Vec::new();
    for (depth, c) in &surf_scope {
        ssp += c[0];
        ssn += c[1];
        println!("surface draw {depth}: states PASS {} FAIL {}; ticks PASS {} FAIL {}", c[0], c[1], c[2], c[3]);
        surf_parts.push(format!("\"{depth}\":{{\"states_pass\":{},\"states_fail\":{},\"ticks_pass\":{},\"ticks_fail\":{}}}", c[0], c[1], c[2], c[3]));
    }
    let skipped: usize = surf_skip.values().sum();
    println!("surface draw PASS {ssp} / {} in scope; skipped {skipped} states: {:?}", ssp + ssn, surf_skip);
    for m in &surf_mismatches {
        println!("surface draw mismatch: {m}");
    }
    let surf_json = format!(
        "{{\"line\":\"surface draw PASS {ssp}/{} in scope\",\"states_pass\":{ssp},\"states_fail\":{ssn},\"skipped\":{skipped},\"skip_reasons\":{:?},{}}}",
        ssp + ssn,
        surf_skip,
        surf_parts.join(",")
    );
    let draw_json = format!(
        "{{\"line\":\"draw PASS {sp_all}/{} in scope\",\"scope\":[\"underground\",\"cavern\",\"underworld\"],\"states_pass\":{sp_all},\"states_fail\":{sn_all},{}}}",
        sp_all + sn_all,
        draw_parts.join(",")
    );
    if let Some(out) = status_out {
        let body = format!(
            "{{\"draw\":{},\"surface_draw\":{},\"states\":{},\"pass\":{},\"fail\":{},\"surface_pass\":{},\"surface_fail\":{},\"surface_fields\":{:?},\"surface_field_fail_ticks\":{:?},\"ported\":{:?},\"final_fields\":{:?},\"per_state\":[{}]}}\n",
            draw_json, surf_json, state_order.len(), passing, state_order.len() - passing, surf_states_pass, state_order.len() - surf_states_pass, SURFACE_FIELDS, surf_field_fail,
            PORTED_FIELDS.iter().chain(EXTRA_PORTED.iter()).collect::<Vec<_>>(), FINAL_FIELDS, json_states.join(",\n")
        );
        std::fs::write(out, body).expect("write status");
        println!("wrote {out}");
    }
}
