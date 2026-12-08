//! Plan 69 (7f1a): the background sweep's record, loaded and censused.
//!
//! `cargo run --release -p trs_present --example bg_sweep_check -- <bg sweep run log>`: reads the probe's `BG_SWEEP_ALL`
//! output (`[bg-state] <label> t=<tick> tod=.. depth=.. biome=.. col=.. pref=<style> <field>=<value> ...` lines, and
//! `[bg-throw]`), and prints a census: the states and ticks, the distinct fields, how often each field is `missing`, the
//! value histogram of the style fields, and the ticks that threw. It does not compare: `tools/bg-sweep-compare.py` compares
//! two runs and writes the status. The port's background state machine (7f1b) is not here yet, so this reads only.

use std::collections::BTreeMap;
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

use trs_present::bg_state::{tick, BgState, BgWorld, DesertSets, Screen, Scene};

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
const UNPORTED_FIELDS: [&str; 7] = [
    "bgTopY", "bgStartX", "bgStartY", "bgScale", "bgParallax", "bgWidthScaled", "ColorOfSurfaceBackgroundsModified",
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

fn run_port_compare(path: &str, status_out: Option<&str>) {
    let reader = std::io::BufReader::new(std::fs::File::open(path).expect("open log"));
    // Vanilla ticks per label, in log order.
    let mut vanilla: Vec<BgTick> = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        if let Some(t) = parse_state(&line) {
            vanilla.push(t);
        }
    }
    let mut state_order: Vec<String> = Vec::new();
    for t in &vanilla {
        if state_order.last() != Some(&t.label) {
            state_order.push(t.label.clone());
        }
    }
    let mut passing = 0usize;
    let mut total_tick_fields_fail = 0usize;
    let mut total_tick_fields_pass = 0usize;
    let mut json_states: Vec<String> = Vec::new();
    let mut st = BgState::default();
    let w = world();
    let mut idx = 0usize;
    for label in &state_order {
        if idx % 100 == 0 {
            st.bg_frame_counter = [0; 16];
            st.bg_frame = [0; 16];
        }
        // The probe's per-state reset (ProbeBgSweepAll): the forest sets to style 0, the style fields, the alpha layers,
        // ColorOfTheSkies (90, 120, 200), the brightness.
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
        let (scene, screen) = label_inputs(label);
        let mut ported_ok_ticks = 0usize;
        let mut state_pass_ticks = 0usize;
        let mut state_fail_ticks = 0usize;
        let mut fail_fields: std::collections::BTreeMap<String, (u32, String)> = Default::default();
        for van in vanilla.iter().filter(|t| &t.label == label) {
            let pref = tick(&mut st, &w, &scene, &screen, 0.0);
            let port = port_fields(&st, pref);
            let mut tick_ok = true;
            for (name, pv) in &port {
                let Some(vv) = van.fields.get(name) else { continue };
                if !same_value(name, vv, pv) {
                    tick_ok = false;
                    total_tick_fields_fail += 1;
                    let e = fail_fields.entry(name.clone()).or_insert((0, format!("tick {} vanilla {} port {}", van.tick, vv, pv)));
                    e.0 += 1;
                } else {
                    total_tick_fields_pass += 1;
                }
            }
            for name in UNPORTED_FIELDS.iter() {
                if van.fields.contains_key(*name) {
                    tick_ok = false;
                    total_tick_fields_fail += 1;
                    fail_fields.entry((*name).to_string()).or_insert((0, "not ported (DrawSurfaceBG / DrawBackground layer geometry)".to_string())).0 += 1;
                }
            }
            if tick_ok { state_pass_ticks += 1 } else { state_fail_ticks += 1 }
            if port.iter().all(|(n, pv)| van.fields.get(n).map_or(true, |vv| same_value(n, vv, pv))) { ported_ok_ticks += 1 }
        }
        let pass = state_fail_ticks == 0;
        if pass { passing += 1; }
        let fails: Vec<String> = fail_fields
            .iter()
            .map(|(k, (n, why))| format!("{{\"field\":\"{k}\",\"ticks\":{n},\"first\":\"{}\"}}", why.replace('"', "'")))
            .collect();
        json_states.push(format!(
            "{{\"state\":\"{label}\",\"status\":\"{}\",\"ticks_pass\":{state_pass_ticks},\"ticks_fail\":{state_fail_ticks},\"ported_ticks_ok\":{ported_ok_ticks},\"fields_failing\":[{}]}}",
            if pass { "PASS" } else { "FAIL" },
            fails.join(",")
        ));
        idx += 1;
    }
    println!("port states {} PASS {} FAIL {}", state_order.len(), passing, state_order.len() - passing);
    println!("port field-ticks pass {total_tick_fields_pass} fail {total_tick_fields_fail}");
    println!("ported fields: {} + extra {}; not ported: {}", PORTED_FIELDS.len(), EXTRA_PORTED.len(), UNPORTED_FIELDS.len());
    if let Some(out) = status_out {
        let body = format!(
            "{{\"states\":{},\"pass\":{},\"fail\":{},\"ported\":{:?},\"not_ported\":{:?},\"per_state\":[{}]}}\n",
            state_order.len(), passing, state_order.len() - passing, PORTED_FIELDS.iter().chain(EXTRA_PORTED.iter()).collect::<Vec<_>>(), UNPORTED_FIELDS, json_states.join(",\n")
        );
        std::fs::write(out, body).expect("write status");
        println!("wrote {out}");
    }
}
