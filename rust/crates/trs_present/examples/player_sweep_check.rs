//! Plan 69 (7e1): the census of the player sweep (`PLAYER_SWEEP_ALL`, `csharp/spike/headless/DrawRecordProbe.cs`) and the layer
//! order of the Rust registry. Usage:
//!   player_sweep_check <player-sweep-<label>.log> <player-record-<label>.jsonl>   census (stdout)
//!   player_sweep_check --layers                                                    the registry's order, one line per layer
//! The census: states, draw-sets, draw-states, throws (with their labels), the states by family (skin, hair, armor, vanity, acc,
//! held, mount), the draw records per state (quads with a texture, the buffer's texture names). The compare with the
//! two vanilla runs and the layer order against the generated table is `tools/player-sweep-compare.py`.

use std::collections::BTreeMap;
use std::fs;

use trs_present::player_layers::{LayerList, PlayerLayerRegistry};

fn family(label: &str) -> &str {
    for f in ["skin", "hair", "armor", "vanity", "acc", "held", "mount"] {
        if label.starts_with(f) {
            return f;
        }
    }
    "other"
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--layers") {
        let reg = PlayerLayerRegistry::vanilla();
        for (name, list) in [("main", LayerList::Main), ("head", LayerList::Head)] {
            for (i, l) in reg.list(list).iter().enumerate() {
                println!("{name} {i} {} | {} | {}", l.id, l.call, l.cond);
            }
        }
        return;
    }
    if args.len() != 2 {
        eprintln!("usage: player_sweep_check <log> <record.jsonl> | --layers");
        std::process::exit(2);
    }
    let log = fs::read_to_string(&args[0]).expect("read log");
    let record = fs::read_to_string(&args[1]).expect("read record");

    let mut states = 0usize;
    let mut draw_sets = 0usize;
    let mut draw_states = 0usize;
    let mut throws: Vec<String> = Vec::new();
    let mut by_family: BTreeMap<&str, usize> = BTreeMap::new();
    let mut sweep_line = String::new();
    for line in log.lines() {
        if let Some(rest) = line.strip_prefix("[draw-set] player ") {
            draw_sets += 1;
            let label = rest.split(' ').next().unwrap_or("");
            *by_family.entry(family(label)).or_insert(0) += 1;
        } else if let Some(rest) = line.strip_prefix("[draw-state] player ") {
            draw_states += 1;
            let _ = rest;
        } else if let Some(rest) = line.strip_prefix("[sweep-throw] player ") {
            throws.push(rest.split(' ').take(2).collect::<Vec<_>>().join(" "));
        } else if line.starts_with("[sweep] player states total=") {
            states = line
                .split("total=")
                .nth(1)
                .and_then(|s| s.split(' ').next())
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            sweep_line = line.to_string();
        }
    }

    // The draw records: the quads ("buf" lines) per mark ("player <label>"), and the textures they name.
    let mut quads_per_state: BTreeMap<String, usize> = BTreeMap::new();
    let mut textures: BTreeMap<String, usize> = BTreeMap::new();
    let mut current = String::new();
    for line in record.lines() {
        if let Some(rest) = line.strip_prefix("{\"mark\":\"player ") {
            current = rest.trim_end_matches("\"}").to_string();
            quads_per_state.entry(current.clone()).or_insert(0);
        } else if line.starts_with("{\"buf\":") {
            *quads_per_state.entry(current.clone()).or_insert(0) += 1;
            let tex = line
                .split("\"tex\":\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap_or("");
            *textures.entry(tex.to_string()).or_insert(0) += 1;
        }
    }
    let with_quads = quads_per_state.values().filter(|&&n| n > 0).count();
    let total_quads: usize = quads_per_state.values().sum();
    let max_quads = quads_per_state.values().copied().max().unwrap_or(0);

    println!("{sweep_line}");
    println!("census states={states} draw-sets={draw_sets} draw-states={draw_states} throws={}", throws.len());
    println!("census states-with-quads={with_quads} quads={total_quads} max-quads-per-state={max_quads} record-marks={}", quads_per_state.len());
    println!("census families {}", by_family.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "));
    println!("census distinct-textures={}", textures.len());
    for t in &throws {
        println!("census throw {t}");
    }
}
