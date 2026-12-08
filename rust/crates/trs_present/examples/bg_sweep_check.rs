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
    let path = std::env::args().nth(1).expect("usage: bg_sweep_check <bg sweep run log>");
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
