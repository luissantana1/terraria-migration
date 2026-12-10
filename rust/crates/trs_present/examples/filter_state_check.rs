//! Plan 69, 7g5 s5: the port's screen filter state (`trs_present::filter_state`) against vanilla's own code, per input state and tick.
//!
//! Usage: `cargo run --release -p trs_present --example filter_state_check -- <filter sweep log>`
//!
//! The log is the probe's `FILTER_SWEEP=1` output (`reports/tmp-7c/bin/run-filter-probe.sh`): per state an `[fs-in]` line (the inputs,
//! floats as hex bits), then per tick `[fs-f]` lines (the filters in the active list: flags, opacity, the shader parameters),
//! `[fs-o]` (the overlays that are not idle) and one `[fs-s]` (the smoothed scene values). The port runs the same ticks in the frame's
//! order (`update_filters`, `update_overlays`, `apply_visuals`) and writes the same lines; every line must be equal as text (the
//! floats are compared as bits). Controls (each must produce mismatches): the tick length, the Noir clock, an input flipped.
//!
//! Prints the counts, the first mismatches, the stand-in list, and `PASS` or `FAIL`.

use std::collections::BTreeMap;
use trs_present::filter_state::*;

fn bits(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).expect("hex float"))
}

fn v2(s: &str) -> [f32; 2] {
    let (a, b) = s.split_once(',').expect("v2");
    [bits(a), bits(b)]
}

fn kv(line: &str) -> BTreeMap<String, String> {
    line.split_whitespace().filter_map(|t| t.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn inputs_of(m: &BTreeMap<String, String>) -> (FilterInputs, f32) {
    let _ = &m;
    let b = |k: &str| m[k] == "1";
    let i = |k: &str| m[k].parse::<i32>().unwrap();
    let tc: Vec<i32> = m["tc"].split(',').map(|v| v.parse().unwrap()).collect();
    let tile: Vec<u8> = m["tile"].split(',').map(|v| v.parse().unwrap()).collect();
    let w = FilterInputs {
        tile_center: [tc[0], tc[1]],
        center: v2(&m["center"]),
        zone_rain: b("rain"),
        zone_snow: b("snow"),
        zone_desert: b("desert"),
        sandstorm_visible: b("sandvis"),
        tower_stardust: v2(&m["st"]),
        tower_nebula: v2(&m["ne"]),
        tower_vortex: v2(&m["vo"]),
        tower_solar: v2(&m["so"]),
        moon_lord: v2(&m["ml"]),
        active_monolith: i("monolith"),
        blood_moon_monolith: b("bmm"),
        noir_monolith: b("nm"),
        crt_monolith: b("crt"),
        retro_monolith: b("retro"),
        radio_monolith: b("radio"),
        behind_backwall: b("behind"),
        graveyard_tiles: i("grave"),
        zone_shimmer: b("zshimmer"),
        p_vortex: b("pv"),
        p_nebula: b("pn"),
        p_stardust: b("ps"),
        p_solar: b("psol"),
        p_moon_lord: b("pml"),
        p_blood_moon: b("pbm"),
        p_dont_starve: b("pds"),
        p_noir: b("pnoir"),
        p_crt: b("pcrt"),
        p_retro: b("pretro"),
        sun_scorch: i("scorch"),
        blood_moon: b("bloodmoon"),
        day_time: b("day"),
        time: m["timeD"].parse().unwrap(),
        wind_speed_current: bits(&m["wind"]),
        cloud_alpha: bits(&m["cloud"]),
        max_raining: bits(&m["raining"]),
        sandstorm_severity: bits(&m["severity"]),
        use_storm_effects: b("storm"),
        use_heat_distortion: b("heat"),
        only_dont_starve_world: b("dsworld") && !b("remix"), // Main.onlyDontStarveWorld: no other special seed (the probe sets remix only)
        remix_world: b("remix"),
        wave_quality: i("wq"),
        moon_phase: i("moon"),
        screen_position: v2(&m["spos"]),
        screen_height: i("sh"),
        tile_color: [tile[0], tile[1], tile[2]],
        max_tiles_x: i("mx"),
        max_tiles_y: i("my"),
        world_surface: m["ws"].parse().unwrap(),
        rock_layer: m["rl"].parse().unwrap(),
        global_time: bits(&m["gt"]),
        update_visual_effects: b("active"),
        deerclops_near: false,
        shimmer_alpha_for_filters: 0.0,
    };
    (w, bits(&m["shalpha"]))
}

fn f(x: f32) -> String {
    format!("{:08x}", x.to_bits())
}
fn p2(v: [f32; 2]) -> String {
    format!("{},{}", f(v[0]), f(v[1]))
}
fn p3(v: [f32; 3]) -> String {
    format!("{},{},{}", f(v[0]), f(v[1]), f(v[2]))
}

fn shader_text(s: &ShaderData) -> String {
    let (tpos, wind) = match s.kind {
        ShaderKind::Sandstorm => (p2(s.texture_position), "-".to_string()),
        ShaderKind::Blizzard => (p2(s.texture_position), f(s.wind_speed)),
        _ => ("-".to_string(), "-".to_string()),
    };
    format!(
        " uop={} gop={} int={} prog={} col={} sec={} tgt={} dir={} img={} tpos={} wind={}",
        f(s.opacity),
        f(s.global_opacity),
        f(s.intensity),
        f(s.progress),
        p3(s.color),
        p3(s.secondary),
        p2(s.target),
        p2(s.direction),
        p2(s.image_offset),
        tpos,
        wind
    )
}

#[derive(Clone, Copy, Default)]
struct Knobs {
    dt_shift: f32,
    clock_shift: f32,
    flip_behind: bool,
}

/// The port's lines for one state, tick by tick: `(tick, text)` per line, tagged by its prefix.
fn run_state(label: &str, m: &BTreeMap<String, String>, dt: f32, ticks: usize, knobs: Knobs) -> Vec<String> {
    let (mut w, shimmer0) = inputs_of(m);
    w.global_time += knobs.clock_shift;
    if knobs.flip_behind {
        w.behind_backwall = !w.behind_backwall;
    }
    let dt = dt + knobs.dt_shift;
    let mut scene = FilterScene::vanilla();
    let mut keep = SceneKeep::new(shimmer0);
    let mut out = Vec::new();
    let ev: i32 = m.get("ev").map_or(0, |v| v.parse().unwrap());
    let mut moon_countdown = 100;
    for t in 0..ticks {
        // The event states (probe states past the random ones): the activation snippets of vanilla's Main.Update, the crystal
        // projectile and the Eternia crystal's draw, run before the manager's update as the probe runs them.
        match ev {
            1 => {
                scene.moon_lord_shake(moon_countdown, 3600, w.center);
                if moon_countdown > 0 {
                    moon_countdown -= 1;
                }
            }
            2 => scene.crystal_destruction(t as f32, w.center),
            3 if t < 120 => scene.crystal_win((t * 4) as f32, w.center),
            4 => {
                if t == 0 {
                    let _ = scene.activate("Vortex", w.center);
                }
                let strength = if t < 60 { if t < 20 { 0 } else { (t as i32 * 7) % 150 + 1 } } else { 0 };
                let ai3 = if (60..120).contains(&t) { (t as i32 - 59) as f32 } else if (10..30).contains(&t) { (t as i32 - 9) as f32 } else { 0f32 };
                scene.pillar_shield("Vortex", strength, ai3);
            }

            _ => {}
        }
        w.shimmer_alpha_for_filters = keep.shimmer_alpha;
        scene.update_filters(dt, &w);
        scene.update_overlays(dt, &w);
        scene.apply_visuals(&mut keep, &w);
        keep.skip_transitions = false;
        // the filters in vanilla's `_effects` dictionary order are printed by the probe in registration order: so are these
        for fi in &scene.filters {
            let Some(pos) = scene.list_position(&fi.name) else { continue };
            out.push(format!(
                "[fs-f] {label} t={t} pos={pos} name={} act={} op={} hid={} vis={}{}",
                fi.name,
                fi.active as i32,
                f(fi.opacity),
                fi.hidden as i32,
                fi.is_visible() as i32,
                shader_text(&fi.shader)
            ));
        }
        for o in &scene.overlays {
            if o.mode == OverlayMode::Inactive && o.opacity == 0.0 {
                continue;
            }
            let mode = match o.mode {
                OverlayMode::FadeIn => 0,
                OverlayMode::Active => 1,
                OverlayMode::FadeOut => 2,
                OverlayMode::Inactive => 3,
            };
            out.push(format!("[fs-o] {label} t={t} name={} mode={mode} op={} vis={}{}", o.name, f(o.opacity), o.is_visible() as i32, shader_text(&o.shader)));
        }
        out.push(format!(
            "[fs-s] {label} t={t} outside={} grave={} shalpha={} darken={} deer={}",
            f(keep.outside),
            f(keep.graveyard),
            f(keep.shimmer_alpha),
            f(keep.shimmer_darken),
            f(keep.deerclops_smoothed)
        ));
    }
    out
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: filter_state_check <filter sweep log>");
    let text = std::fs::read_to_string(&path).expect("read log");
    let mut dt = 1.0f32 / 60.0;
    let mut inputs: Vec<(String, BTreeMap<String, String>)> = Vec::new();
    let mut vanilla: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut ticks = 0usize;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("[fs-world] ") {
            let m = kv(rest);
            dt = bits(&m["dt"]);
        } else if let Some(rest) = line.strip_prefix("[fs-in] ") {
            let label = rest.split_whitespace().next().unwrap().to_string();
            inputs.push((label, kv(rest)));
        } else if line.starts_with("[fs-f] ") || line.starts_with("[fs-o] ") || line.starts_with("[fs-s] ") {
            let label = line.split_whitespace().nth(1).unwrap().to_string();
            if let Some(t) = line.split_whitespace().nth(2).and_then(|t| t.strip_prefix("t=")) {
                ticks = ticks.max(t.parse::<usize>().unwrap() + 1);
            }
            vanilla.entry(label).or_default().push(line.to_string());
        }
    }
    println!("log {path}: states {}, ticks per state {ticks}, dt {:08x}", inputs.len(), dt.to_bits());
    let mut lines = 0usize;
    let mut bad_lines = 0usize;
    let mut bad_states = 0usize;
    let mut shown = 0;
    let mut filter_names: BTreeMap<String, usize> = BTreeMap::new();
    for (label, m) in &inputs {
        let port = run_state(label, m, dt, ticks, Knobs::default());
        let want = vanilla.get(label).cloned().unwrap_or_default();
        lines += want.len().max(port.len());
        let mut state_bad = 0;
        for (i, (w, p)) in want.iter().zip(port.iter()).enumerate() {
            if let Some(name) = w.split_whitespace().find_map(|t| t.strip_prefix("name=")) {
                if w.starts_with("[fs-f]") {
                    *filter_names.entry(name.to_string()).or_insert(0) += 1;
                }
            }
            if w != p {
                state_bad += 1;
                if shown < 6 {
                    shown += 1;
                    println!("  state {label} line {i}:\n    vanilla {w}\n    port    {p}");
                }
            }
        }
        if want.len() != port.len() {
            state_bad += want.len().abs_diff(port.len());
            if shown < 6 {
                shown += 1;
                println!("  state {label}: vanilla {} lines, port {} lines", want.len(), port.len());
            }
        }
        bad_lines += state_bad;
        bad_states += (state_bad > 0) as usize;
    }
    println!("filter lines per name (vanilla records): {filter_names:?}");
    let names: Vec<&String> = filter_names.keys().collect();
    println!("filters seen active in the sweep: {} of 27; never active: {:?}", names.len(), vanilla_defs().0.iter().map(|d| d.name.clone()).filter(|n| !filter_names.contains_key(n)).collect::<Vec<_>>());
    println!("states {}, lines {lines}, mismatching lines {bad_lines}, mismatching states {bad_states}", inputs.len());
    // Controls: each perturbation of the port must produce mismatches.
    let controls: [(&str, Knobs); 3] = [
        ("tick length +1e-3", Knobs { dt_shift: 1e-3, ..Knobs::default() }),
        ("Noir clock +0.2", Knobs { clock_shift: 0.2, ..Knobs::default() }),
        ("BehindBackwall flipped", Knobs { flip_behind: true, ..Knobs::default() }),
    ];
    let mut controls_ok = true;
    for (name, k) in controls {
        let mut diff = 0usize;
        for (label, m) in &inputs {
            let port = run_state(label, m, dt, ticks, k);
            let want = vanilla.get(label).cloned().unwrap_or_default();
            diff += want.iter().zip(port.iter()).filter(|(a, b)| a != b).count() + want.len().abs_diff(port.len());
        }
        println!("control ({name}): {diff} mismatching lines: {}", if diff > 0 { "caught" } else { "NOT caught" });
        controls_ok &= diff > 0;
    }
    let ok = bad_lines == 0 && controls_ok && !inputs.is_empty();
    println!("stand-ins (not decided by the user, fed as the probe sets them): the scene metrics around the local player (zones, tower and Moon Lord positions, monolith state, centre, tile centre, behind-backwall), the perspective player's monolith shader flags and sun scorch, the camera position and height, the tile colour, the deerclops test (false), the focus flag, the tick length and the hourly clock");
    println!("{}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        std::process::exit(1);
    }
}
