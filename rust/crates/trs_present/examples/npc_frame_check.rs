//! Plan 69 (7c part 3): the port's draw-time frame selection (`npc_frame::advance_fx`) against vanilla's `FindFrame` for the
//! same inputs.
//!
//! `cargo run --release -p trs_present --example npc_frame_check -- <probe run log>`: reads the probe's `[frame-seq]` lines
//! (one per tick: the scripted `velocity`, `aiAction`, `ai[0]`..`ai[2]`, `direction`; then vanilla's frame index,
//! `frameCounter`, `spriteDirection` after its `FindFrame`, and the effects of the call: `fxdust`, `fxgore`, `fxemote`),
//! runs the port on the same inputs per NPC (and per scenario, `scen=`), and prints the mismatches per key and field.
//! Lines without `scen=` are the earlier scripts and keep their type as the key.

use std::collections::{HashMap, HashSet};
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
    /// `ai[0]` 16 pairs compared (vanilla's side and id ranges against the port's outcomes from the same entry counters).
    pair_checked: u32,
    /// Pairs whose side or id range (33-35 or 36-38, for each bubble) is not one the port's rule makes from those counters.
    pair_side: u32,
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
        // counters are the ones vanilla's FindFrame left on the line (`sl`, `nbl`: this NPC's and the neighbour's localAI[2],
        // [3] after the call), which is what a snapshot row carries for the tick (plan 69, 7c part 4, the counters are the sim's).
        let nb_type: i32 = kv.get("nbt").map_or(-1, |v| v.parse().unwrap());
        // The counters on entry to vanilla's FindFrame (`slp`, `nblp`: the probe's values just before the call, which is what
        // the snapshot's `emote_pre` carries). `PAIR_CONTROL=post` feeds the after-call values instead, as a control.
        let talk = Talk {
            can_talk: kv.get("ct") == Some(&"1"),
            local_ai: counters(kv.get("slp")),
            neighbour: (nb_type >= 0).then(|| Neighbour { npc_type: nb_type, can_talk: kv.get("nbct") == Some(&"1"), local_ai: counters(kv.get("nblp")) }),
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
            host: None,
            ai3: 0.0,
            local_ai0: 0.0,
            local_ai2: 0.0,

            local_ai3: 0.0,
            wet: false,
            extra: Default::default(),
        };
        let pre: i32 = kv["pre"].parse().unwrap();
        let first = !counts.contains_key(&key);
        let state = states.entry(key.clone()).or_default();
        if first {
            // The slot's spriteDirection before the first call (the probe's NPC): the port's state is seeded from it.
            state.sprite_direction = pre;
        }
        // The pair check: vanilla's side and id ranges (from the counter delta and the bubbles) against the port's outcomes
        // from the same entry state over 64 random streams. The port's rule is deterministic in its counters, so a vanilla
        // outcome outside that set is a difference of the rule itself.
        let self_slot_pc = if nb_type >= 0 { SELF_SLOT } else { 0 };
        let pair_vanilla = if nb_type >= 0 && kv.get("ai0") == Some(&"16") && kv.get("fxb").is_some_and(|b| *b != "-") {
            let pre_nb = counters(kv.get("nblp"));
            let post_nb = counters(kv.get("nbl"));
            // num106 == 0 increments the neighbour's localAI[3], num106 == 1 its localAI[2] (NPC.cs 70342, 70347).
            let side = if post_nb[1] == pre_nb[1] + 1 { 0 } else if post_nb[0] == pre_nb[0] + 1 { 1 } else { 2 };
            let (mut this_low, mut nb_low) = (None, None);
            let bubbles: Vec<&str> = kv["fxb"].split(';').collect();
            let ids: Vec<&str> = kv["fxe"].split(';').collect();
            for (b, id) in bubbles.iter().zip(ids.iter()) {
                let anc: i32 = b.split_once('@').unwrap().1.parse().unwrap();
                let low = id.parse::<i32>().unwrap() < 36;
                if anc == self_slot_pc { this_low = Some(low); } else if anc == NB_SLOT { nb_low = Some(low); }
            }
            this_low.zip(nb_low).map(|(a, b)| (side, a, b))
        } else {
            None
        };
        let mut pair_set: HashSet<(i32, bool, bool)> = HashSet::new();
        if pair_vanilla.is_some() {
            let mut entry = input;
            if std::env::var("PAIR_CONTROL").as_deref() == Ok("post") {
                entry.talk.local_ai = counters(kv.get("sl"));
                if let Some(n) = entry.talk.neighbour.as_mut() { n.local_ai = counters(kv.get("nbl")); }
            }
            for seed in 0..64 {
                let mut st = *state;
                let mut r = UnifiedRandom::new(seed);
                let mut f = FrameEffects::default();
                advance_fx(&entry, &mut st, &mut r, &mut f);
                if let Some(p) = f.pair {
                    pair_set.insert((p.side, p.this < 36, p.neighbour < 36));
                }
            }
            c_pair_mark(&mut counts, &key_for_reset(npc_type, &kv), pair_vanilla, &pair_set);
        }
        let mut fx = FrameEffects::default();
        let handled = advance_fx(&input, state, &mut rng, &mut fx);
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
        // vanilla never writes this NPC's own localAI[2] and [3] in the emote exchange (only the neighbour's): after the call
        // they equal the entry values (`slp`).
        if kv.get("sl") != kv.get("slp") && nb_type >= 0 {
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
    let (mut pair_checked, mut pair_side_total) = (0u32, 0u32);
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
        pair_checked += c.pair_checked;
        pair_side_total += c.pair_side;
    }
    println!(
        "TOTAL keys {} ticks {} index {} counter {} spriteDirection {} not handled {} dust {} gore {} emote {}",
        keys.len(), total.ticks, total.index, total.counter, total.sprite_dir, total.not_handled, total.dust, total.gore, total.emote
    );
    println!("random reset ticks (ai[0] 11, not compared) {reset_total}; dust candidates dropped by vanilla's NewDust (not compared) {culled_total}");
    println!("bubbles (ai[0] 7/19 and others, time compared, emote id by emote_pick_check): {bubbles_total}");
    println!("bubble sets (all bubbles per tick): anchor-only mismatches {anchor_total} (the emote total above also counts time mismatches)");
    println!("pair emote ids out of the fixed set: {pair_total}; vanilla writes to the NPC's own counters: {self_total}");
    println!("pairs (ai[0] 16): side or id range outside the port's outcomes from the entry counters: {pair_side_total} of {pair_checked} checked (PAIR_CONTROL={})", std::env::var("PAIR_CONTROL").unwrap_or_else(|_| "pre".into()));
    println!("gore spawns in ai[0] 11 bursts (random, not compared): vanilla {gore_v}, port {gore_p}");
}

/// A probe line's `a,b` counter pair (`-` or absent: none, as 0,0).
fn counters(v: Option<&&str>) -> [i32; 2] {
    match v.and_then(|x| x.split_once(',')) {
        Some((a, b)) => [a.parse::<f32>().unwrap() as i32, b.parse::<f32>().unwrap() as i32],
        None => [0, 0],
    }
}

/// Counts one pair check: vanilla's outcome must be one the port makes from the same entry state.
fn c_pair_mark(counts: &mut HashMap<String, Counts>, key: &str, vanilla: Option<(i32, bool, bool)>, port: &HashSet<(i32, bool, bool)>) {
    let Some(v) = vanilla else { return };
    let c = counts.entry(key.to_string()).or_default();
    c.pair_checked += 1;
    if !port.contains(&v) {
        c.pair_side += 1;
    }
}

/// The key of a probe line for the reset bookkeeping (the same key as the checker's).
fn key_for_reset(npc_type: i32, kv: &HashMap<&str, &str>) -> String {
    match kv.get("scen") {
        Some(scen) => format!("{npc_type}/{scen}"),
        None => npc_type.to_string(),
    }
}
