//! Plan 69 (7c part 3 step 3b): the port's draw-time frame selection (`npc_frame::advance`) against vanilla's `FindFrame`
//! for the same inputs.
//!
//! `cargo run --release -p trs_present --example npc_frame_check -- <probe run log>`: reads the probe's `[frame-seq]`
//! lines (one per tick: the scripted `velocity` and `aiAction`, then vanilla's frame index and `frameCounter` after its
//! `FindFrame`), runs `advance` on the same inputs per type, and prints the mismatches per type and field.

use std::collections::HashMap;
use std::io::BufRead;

use trs_present::npc_frame::{advance, FrameInput, FrameState};

fn main() {
    let path = std::env::args().nth(1).expect("usage: npc_frame_check <probe run log>");
    let file = std::fs::File::open(&path).expect("open log");
    let mut states: HashMap<i32, FrameState> = HashMap::new();
    let mut ticks: HashMap<i32, u32> = HashMap::new();
    // (index, counter, handled, spriteDirection)
    let mut mismatches: HashMap<i32, (u32, u32, u32, u32)> = HashMap::new();
    for line in std::io::BufReader::new(file).lines().map_while(Result::ok) {
        let Some(rest) = line.strip_prefix("[frame-seq] npc ") else { continue };
        let mut tokens = rest.split(' ');
        let npc_type: i32 = tokens.next().unwrap().parse().unwrap();
        let mut kv = HashMap::new();
        for t in tokens {
            if let Some((k, v)) = t.split_once('=') {
                kv.insert(k, v);
            }
        }
        let velocity = [kv["vx"].parse::<f32>().unwrap(), kv["vy"].parse::<f32>().unwrap()];
        let input = FrameInput {
            npc_type,
            ai_action: kv["ai"].parse().unwrap(),
            velocity,
            direction: kv["dirIn"].parse().unwrap(),
            ai2: kv.get("ai2").map_or(0.0, |v| v.parse().unwrap()),
            ai0: kv.get("ai0").map_or(0.0, |v| v.parse().unwrap()),
            texture_loaded: true,
        };
        let pre: i32 = kv["pre"].parse().unwrap();
        let first = !ticks.contains_key(&npc_type);
        let state = states.entry(npc_type).or_default();
        if first {
            // The slot's spriteDirection before the first call (the probe's NPC): the port's state is seeded from it.
            state.sprite_direction = pre;
        }
        let handled = advance(&input, state);
        let index: i32 = kv["index"].parse().unwrap();
        let counter: f64 = kv["counter"].parse().unwrap();
        let dir: i32 = kv["dir"].parse().unwrap();
        let entry = mismatches.entry(npc_type).or_insert((0, 0, 0, 0));
        *ticks.entry(npc_type).or_insert(0) += 1;
        if !handled {
            entry.2 += 1;
        }
        if state.frame != index {
            entry.0 += 1;
        }
        if (state.frame_counter - counter).abs() > 1e-9 {
            entry.1 += 1;
        }
        // spriteDirection is compared for the fighter group only (the walk and flyer groups' writes are not ported yet).
        if [3, 52, 132, 186, 677, 430, 431, 432, 433, 434, 435, 436, 591].contains(&npc_type)
            && state.sprite_direction != dir
        {
            entry.3 += 1;
        }
    }
    let mut types: Vec<i32> = ticks.keys().copied().collect();
    types.sort();
    let mut total = (0u32, 0u32, 0u32, 0u32, 0u32);
    for t in types {
        let (i, c, h, d) = mismatches[&t];
        let n = ticks[&t];
        println!("npc {t}: {n} ticks; index mismatches {i}; counter mismatches {c}; spriteDirection mismatches {d}; not handled {h}");
        total = (total.0 + n, total.1 + i, total.2 + c, total.3 + h, total.4 + d);
    }
    println!(
        "TOTAL ticks {} index mismatches {} counter mismatches {} spriteDirection mismatches {} not handled {}",
        total.0, total.1, total.2, total.4, total.3
    );
}
