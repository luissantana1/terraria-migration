//! Plan 69 (7c part 3): the port's draw-time frame selection (`npc_frame::advance_fx`) against vanilla's `FindFrame` for the
//! same inputs.
//!
//! `cargo run --release -p trs_present --example npc_frame_check -- <probe run log>`: reads the probe's `[frame-seq]` lines
//! (one per tick: the scripted `velocity`, `aiAction`, `ai[0]`..`ai[2]`, `direction`; then vanilla's frame index,
//! `frameCounter`, `spriteDirection` after its `FindFrame`, and the effects of the call: `fxdust`, `fxgore`, `fxemote`),
//! runs the port on the same inputs per NPC (and per scenario, `scen=`), and prints the mismatches per key and field.
//! Lines without `scen=` are the earlier scripts and keep their type as the key.

use std::collections::HashMap;
use std::io::BufRead;

use trs_present::npc_frame::{advance_fx, FrameEffects, FrameInput, FrameState, Neighbour, Talk};
use trs_world::rng::UnifiedRandom;

/// Per key: ticks, index, counter, spriteDirection, not handled, effects (dust, gore, emote) mismatches.
#[derive(Default)]
struct Counts {
    ticks: u32,
    index: u32,
    counter: u32,
    sprite_dir: u32,
    not_handled: u32,
    dust: u32,
    gore: u32,
    emote: u32,
    /// Vanilla's bubbles (pick_bubble, time only): the count of those compared.
    emote_bubbles: u32,
    /// Vanilla's random reset of `ai[0]` 11 (`Main.rand`, at frameCounter 100 and up): the port draws another stream.
    random_reset: u32,
    gore_vanilla: u32,
    gore_port: u32,
    /// Dust the candidates of a burst that vanilla's `NewDust` dropped (its random culling by the pool's fill, not compared).
    culled: u32,
    /// Bubbles whose anchor (the NPC or its neighbour, `fxanc`) differs from the port's (plan 69, 7c part 4, step 1).
    anchor: u32,
    /// Pairs (`ai[0]` 16) whose emote ids leave the fixed set (36-38, 33-35).
    pair: u32,
    /// Ticks where vanilla wrote this NPC's own localAI[2] or [3] (must be none).
    self_written: u32,
}

/// The slots of the scenario NPC and its neighbour in the probe (`DrawRecordProbe.cs`, the `n` scenarios).
const SELF_SLOT: i32 = 191;
const NB_SLOT: i32 = 190;

fn main() {
    let path = std::env::args().nth(1).expect("usage: npc_frame_check <probe run log>");
    let file = std::fs::File::open(&path).expect("open log");
    let mut states: HashMap<String, FrameState> = HashMap::new();
    let mut counts: HashMap<String, Counts> = HashMap::new();
    // The previous tick's vanilla counter per key (the reset of ai[0] 11 draws when the counter reaches 100).
    let mut prev_counter: HashMap<String, f64> = HashMap::new();
    // The effects' random draws: the port's presentation stream (vanilla's draws differ by design).
    let mut rng = UnifiedRandom::new(20261207);
    // The presentation overlay of localAI[2], localAI[3] (`ai[0]` 16): per scenario key for the NPC and its neighbour.
    let mut overlay: HashMap<String, [i32; 2]> = HashMap::new();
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
        let key = match kv.get("scen") {
            Some(scen) => format!("{npc_type}/{scen}"),
            None => npc_type.to_string(),
        };
        let velocity = [kv["vx"].parse::<f32>().unwrap(), kv["vy"].parse::<f32>().unwrap()];
        // The emote exchange's inputs (`ct` CanTalk of this NPC, `nbt` the neighbour's type or -1, `nbct` its CanTalk). The
        // probe's neighbour has no local counters at the start, as the port's overlay (reset on spawn).
        let nb_type: i32 = kv.get("nbt").map_or(-1, |v| v.parse().unwrap());
        let nbkey = format!("{key}/nb");
        let self_local = overlay.get(&key).copied().unwrap_or([0, 0]);
        let nb_local = overlay.get(&nbkey).copied().unwrap_or([0, 0]);
        let talk = Talk {
            can_talk: kv.get("ct") == Some(&"1"),
            local_ai: self_local,
            neighbour: (nb_type >= 0).then(|| Neighbour { npc_type: nb_type, can_talk: kv.get("nbct") == Some(&"1"), local_ai: nb_local }),
        };
        let input = FrameInput {
            npc_type,
            ai_action: kv["ai"].parse().unwrap(),
            velocity,
            direction: kv["dirIn"].parse().unwrap(),
            ai2: kv.get("ai2").map_or(0.0, |v| v.parse().unwrap()),
            ai0: kv.get("ai0").map_or(0.0, |v| v.parse().unwrap()),
            ai1: kv.get("ai1").map_or(0.0, |v| v.parse().unwrap()),
            texture_loaded: true,
            talk,
        };
        let pre: i32 = kv["pre"].parse().unwrap();
        let first = !counts.contains_key(&key);
        let state = states.entry(key.clone()).or_default();
        if first {
            // The slot's spriteDirection before the first call (the probe's NPC): the port's state is seeded from it.
            state.sprite_direction = pre;
        }
        let mut fx = FrameEffects::default();
        let handled = advance_fx(&input, state, &mut rng, &mut fx);
        if let Some(k) = fx.neighbour_bump {
            overlay.entry(nbkey).or_insert([0, 0])[k] += 1;
        }
        let index: i32 = kv["index"].parse().unwrap();
        let counter: f64 = kv["counter"].parse().unwrap();
        let dir: i32 = kv["dir"].parse().unwrap();
        let c = counts.entry(key).or_default();
        c.ticks += 1;
        if !handled {
            c.not_handled += 1;
            continue;
        }
        // The random reset of ai[0] 11 (vanilla's Main.rand, the port's presentation stream) can differ at frameCounter 100
        // and up; the other ticks must match.
        let reset_zone = kv.get("scen") == Some(&"a11") && prev_counter.get(&key_for_reset(npc_type, &kv)).is_some_and(|p| *p >= 99.0);
        prev_counter.insert(key_for_reset(npc_type, &kv), counter);
        if state.frame != index || (state.frame_counter - counter).abs() > 1e-9 {
            if reset_zone {
                c.random_reset += 1;
            } else {
                if state.frame != index {
                    c.index += 1;
                }
                if (state.frame_counter - counter).abs() > 1e-9 {
                    c.counter += 1;
                }
            }
        }
        // spriteDirection: the fighter group, the zombies, the skeleton types and the town block (the grounded facing).
        // The flyer and walk groups' facing is not in the port yet and is not compared.
        let facing_checked = kv.contains_key("scen") || [3, 52, 132, 186, 430, 431, 432, 433, 434, 435, 436, 591, 21, 31, 73].contains(&npc_type);
        if facing_checked && state.sprite_direction != dir {
            c.sprite_dir += 1;
        }
        // Effects. The dust of a burst goes through vanilla's NewDust, which drops some of them at random when the pool is
        // more than half full (`Main.rand`); the port's candidates are the burst's eight (or the 3 to 6 of ai[0] 11). So
        // vanilla must spawn no more than the candidates, and only on the ticks the port spawns on. Gore is random (1 in 30).
        if let Some(d) = kv.get("fxdust") {
            let vanilla: u32 = d.parse().unwrap();
            let port = fx.dust + fx.burst.map_or(0, |_| 8);
            // ai[0] 11's count is 3 + Main.rand.Next(4), so vanilla's count is only bounded (6 at most); the burst has eight.
            let bound = if kv.get("scen") == Some(&"a11") { 6 } else { 8 };
            if vanilla > bound || (vanilla > 0 && port == 0) {
                c.dust += 1;
            } else if port > vanilla {
                c.culled += port - vanilla;
            }
        }
        if let Some(g) = kv.get("fxgore") {
            let vanilla: u32 = g.parse().unwrap();
            // The gore is 1 in 30 of the bursts on each side, from different streams: its count is reported, not compared.
            c.gore_vanilla += vanilla;
            c.gore_port += u32::from(fx.gore_type.is_some());
        }
        // Bubbles: every bubble of the tick (vanilla's `fxb`: time@anchor) against the port's (the fixed emote of 11 and 24,
        // the picked bubble of 3/4 and 7/19, the pair of 16). The anchors: the NPC's slot, the neighbour's slot (`n` scenarios)
        // or 0 (the scenario NPC is not in the array; its whoAmI is 0).
        let self_slot = if nb_type >= 0 { SELF_SLOT } else { 0 };
        if let Some(b) = kv.get("fxb") {
            let mut vanilla: Vec<(i32, i32)> = if *b == "-" {
                Vec::new()
            } else {
                b.split(';').map(|x| {
                    let (t, a) = x.split_once('@').expect("time@anchor");
                    (t.parse().unwrap(), a.parse().unwrap())
                }).collect()
            };
            let mut port: Vec<(i32, i32)> = Vec::new();
            if let Some((_, time)) = fx.emote {
                port.push((time, self_slot));
            }
            if let Some(pb) = fx.pick_bubble {
                port.push((pb.time, if pb.on_neighbour { NB_SLOT } else { self_slot }));
            }
            if let Some(p) = fx.pair {
                port.push((p.time, self_slot));
                port.push((p.time, NB_SLOT));
            }
            vanilla.sort();
            port.sort();
            c.emote_bubbles += vanilla.len() as u32;
            if vanilla != port {
                let times_v: Vec<i32> = vanilla.iter().map(|x| x.0).collect();
                let times_p: Vec<i32> = port.iter().map(|x| x.0).collect();
                if times_v == times_p {
                    c.anchor += 1;
                } else {
                    c.emote += 1;
                }
            }
        }
        // The emote ids of a pair are fixed (36-38, or 33-35 at the third counter); vanilla's and the port's must be in the set.
        if let (Some(ids), true) = (kv.get("fxe"), fx.pair.is_some()) {
            if *ids != "-" && !ids.split(';').all(|i| (33..=38).contains(&i.parse::<i32>().unwrap())) {
                c.pair += 1;
            }
        }
        // The emote ids of ai[0] 11 and 24 are fixed: the whole pair is exact.
        if let (Some((id, time)), Some(e)) = (fx.emote, kv.get("fxemote")) {
            if *e != format!("{id},{time}") {
                c.emote += 1;
            }
        }
        // vanilla never writes this NPC's own localAI[2] and [3] in the emote exchange (only the neighbour's).
        if kv.get("sl") != Some(&"0,0") && nb_type >= 0 {
            c.self_written += 1;
        }
    }
    let mut keys: Vec<String> = counts.keys().cloned().collect();
    keys.sort();
    let mut total = Counts::default();
    let mut culled_total = 0u32;
    let mut reset_total = 0u32;
    let mut bubbles_total = 0u32;
    let mut anchor_total = 0u32;
    let (mut pair_total, mut self_total) = (0u32, 0u32);
    let (mut gore_v, mut gore_p) = (0u32, 0u32);
    for k in &keys {
        let c = &counts[k];
        println!(
            "npc {k}: {} ticks; index {}; counter {}; spriteDirection {}; not handled {}; dust {}; gore {}; emote {}",
            c.ticks, c.index, c.counter, c.sprite_dir, c.not_handled, c.dust, c.gore, c.emote
        );
        total.ticks += c.ticks;
        total.index += c.index;
        total.counter += c.counter;
        total.sprite_dir += c.sprite_dir;
        total.not_handled += c.not_handled;
        total.dust += c.dust;
        total.gore += c.gore;
        gore_v += c.gore_vanilla;
        gore_p += c.gore_port;
        total.emote += c.emote;
        culled_total += c.culled;
        reset_total += c.random_reset;
        bubbles_total += c.emote_bubbles;
        anchor_total += c.anchor;
        pair_total += c.pair;
        self_total += c.self_written;
    }
    println!(
        "TOTAL keys {} ticks {} index {} counter {} spriteDirection {} not handled {} dust {} gore {} emote {}",
        keys.len(), total.ticks, total.index, total.counter, total.sprite_dir, total.not_handled, total.dust, total.gore, total.emote
    );
    println!("random reset ticks (ai[0] 11, not compared) {reset_total}; dust candidates dropped by vanilla's NewDust (not compared) {culled_total}");
    println!("bubbles (ai[0] 7/19 and others, time compared, emote id by emote_pick_check): {bubbles_total}");
    println!("bubble sets (all bubbles per tick): anchor-only mismatches {anchor_total} (the emote total above also counts time mismatches)");
    println!("pair emote ids out of the fixed set: {pair_total}; vanilla writes to the NPC's own counters: {self_total}");
    println!("gore spawns in ai[0] 11 bursts (random, not compared): vanilla {gore_v}, port {gore_p}");
}

/// The key of a probe line for the reset bookkeeping (the same key as the checker's).
fn key_for_reset(npc_type: i32, kv: &HashMap<&str, &str>) -> String {
    match kv.get("scen") {
        Some(scen) => format!("{npc_type}/{scen}"),
        None => npc_type.to_string(),
    }
}
