//! Plan 69, 7g4 s3: the port's vertex strips for every projectile state of the sweep (the 14 types of `strip_drawers::STRIP_TYPES`).
//!
//! `cargo run --release -p trs_present --example strip_check -- <sweep run log>`: reads the probe's `[draw-state] proj <label>`
//! lines and prints, per state, `{"mark":"proj <label>"}` then `{"strip":{...}}` in the record's format (`DrawRecorder.Strip`:
//! the misc pass, `n`, `v` (position, colour, uv as IEEE bits; the bits quoted), `i`). The uniforms (`u`) are not printed
//! (7g4 s4). `tools/strip-compare.py` compares it with vanilla's record of the same run.

use std::collections::HashMap;
use std::io::BufRead;

use trs_present::strip_drawers::{strip_draw, StripState, STRIP_TYPES};

fn pair(s: &str) -> [f32; 2] {
    let (a, b) = s.split_once(',').expect("pair");
    [a.parse().expect("a"), b.parse().expect("b")]
}

fn bits(f: f32) -> String {
    format!("\"{:08x}\"", f.to_bits())
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: strip_check <sweep run log>");
    for line in std::io::BufReader::new(std::fs::File::open(&path).expect("open log")).lines().map_while(Result::ok) {
        let Some(rest) = line.strip_prefix("[draw-state] proj ") else { continue };
        let mut tokens = rest.split_whitespace();
        let label = tokens.next().unwrap().to_string();
        let kv: HashMap<&str, &str> = tokens.filter_map(|t| t.split_once('=')).collect();
        let type_id: i32 = kv["type"].parse().expect("type");
        if !STRIP_TYPES.contains(&type_id) {
            continue;
        }
        let old_pos: Vec<[f32; 2]> = kv["oldpos"].split(';').map(pair_colon).collect();
        let old_rot: Vec<f32> = kv["oldrot"].split(';').map(|x| x.parse().expect("rot")).collect();
        let state = StripState {
            type_id,
            old_pos: &old_pos,
            old_rot: &old_rot,
            size: pair(kv["size"]),
            screen: pair(kv["screen"]),
            ai1: kv["ai1"].parse().expect("ai1"),
            local_ai0: kv["localAI0"].parse().expect("localAI0"),
            gt: kv["gt"].parse().expect("gt"),
        };
        println!("{{\"mark\":\"proj {label}\"}}");
        let Some(draw) = strip_draw(&state) else { continue };
        let v: Vec<String> = draw
            .verts
            .iter()
            .map(|x| {
                let c = x.color;
                format!("[{},{},{},{},{},{},{},{},{}]", bits(x.pos[0]), bits(x.pos[1]), c[0], c[1], c[2], c[3], bits(x.uv[0]), bits(x.uv[1]), bits(x.uv[2]))
            })
            .collect();
        let i: Vec<String> = draw.indices.iter().map(|x| x.to_string()).collect();
        println!("{{\"strip\":{{\"misc\":\"{}\",\"n\":{},\"v\":[{}],\"i\":[{}]}}}}", draw.misc, draw.verts.len(), v.join(","), i.join(","));
    }
}

/// `x:y` (the probe's `oldpos` entries).
fn pair_colon(s: &str) -> [f32; 2] {
    let (a, b) = s.split_once(':').expect("colon");
    [a.parse().expect("x"), b.parse().expect("y")]
}
