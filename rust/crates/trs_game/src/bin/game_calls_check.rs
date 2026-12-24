//! Plan 75, 15b-1: makes the calls of a scene the C# host played (csharp/common/PortDiag/StateScene.cs) and compares.
//!   game_calls_check DIR [--all] [--mistake]
//! `--mistake` takes one wire out of the world first: the check must find it.
//! After every call the random stream and the tiles around it must be vanilla's, after every group of calls the whole state. A group starts from
//! vanilla's state, so one mistake does not hide the next group's. Exit 0: everything is equal.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use trs_game::game::Game;
use trs_game::state::{entity_source_wiring, npc, te_logic_sensor, tile_entity, wiring};
use trs_worldgen::dump::State;
use trs_worldgen::vals::Point;
use trs_worldgen::rt::{Exception, NotPorted};

const PRIME: u64 = 1099511628211;

fn main() {
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(check).unwrap().join().unwrap_or_else(|e| {
        println!("outside a call: {:?} {:?}", e.downcast_ref::<NotPorted>().map(|n| n.0), e.downcast_ref::<Exception>().map(|x| &x.0));
        101
    });
    std::process::exit(code);
}

fn random(g: &Game) -> u64 {
    let (inext, seeds) = g.rand().state();
    seeds.iter().fold(14695981039346656037u64.wrapping_add(inext as i32 as u64), |h, s| (h ^ *s as u32 as u64).wrapping_mul(PRIME))
}

fn tiles(g: &Game, a: i32, b: i32) -> u64 {
    let mut h = 14695981039346656037u64;
    for x in (a - 12).max(0)..(a + 18).min(g.main.max_tiles_x.get()) {
        for y in (b - 12).max(0)..(b + 18).min(g.main.max_tiles_y.get()) {
            let t = g.grid.at(x, y);
            for v in [t.type_.get() as u32, t.wall.get() as u32, t.frame_x.get() as u16 as u32, t.frame_y.get() as u16 as u32, t.liquid.get() as u32, t.s_tile_header.get() as u16 as u32, t.b_tile_header.get() as u32] {
                h = (h ^ v as u64).wrapping_mul(PRIME);
            }
        }
    }
    h
}

fn call(g: &Game, kind: &str, a: [i32; 4]) {
    match kind {
        "T" => wiring::trip_wire(g, a[0], a[1], a[2], a[3]),
        "S" => wiring::hit_switch(g, a[0], a[1]),
        "M" => (0..a[0]).for_each(|_| wiring::update_mech(g)),
        "N" => drop(npc::new_npc(g, entity_source_wiring::new(g, a[1] / 16, a[2] / 16), a[1], a[2], a[0], 0, 0.0, 0.0, 0.0, 0.0, 255)),
        "O" => g.wires_ui_settings.tool_mode.set(a[0]),
        "G" => {
            let players = g.main.player.get();
            let p = (0..255).map(|i| players.at(i).get()).find(|p| p.active.get()).expect("somebody plays");
            wiring::mass_wire_operation(g, Point { x: a[0], y: a[1] }, Point { x: a[2], y: a[3] }, p)
        }
        "D" => g.main.day_time.set(a[0] != 0),
        "E" => {
            for _ in 0..a[0] {
                tile_entity::update_start(g);
                for (_, e) in g.tile_entity.by_id.get().to_vec() {
                    if te_logic_sensor::is(&e) {
                        te_logic_sensor::update(g, &e);
                    }
                }
                tile_entity::update_end(g);
            }
        }
        _ => panic!("a call of kind {kind}"),
    }
}

/// The calls of `STATE_SCENE=living` (csharp/common/PortDiag/StateLife.cs).
fn life(g: &Game, kind: &str, [a, b, c, d]: [i32; 4]) {
    use trs_game::state::world_gen as w;
    let m = &g.main;
    match kind {
        "K" => w::kill_tile(g, a, b, c != 0, false, false),
        "k" => w::kill_wall(g, a, b, false),
        "P" => drop(w::place_tile(g, a, b, c, false, false, -1, d)),
        "O" => drop(w::place_object(g, a, b, c, false, d, 0, -1, -1)),
        "w" => w::place_wall(g, a, b, c, false),
        "C" => w::convert_i32_i32_i32_i32_bool_bool(g, a, b, c, d, true, true),
        "R" => drop(w::replace_tile(g, a, b, c, d)),
        "r" => drop(w::replace_wall(g, a, b, c as u16)),
        "S" => drop(w::slope_tile(g, a, b, c, false, false)),
        "B" => drop(w::pound_tile(g, a, b)),
        "L" => drop(w::place_liquid(g, a, b, c as u8, d as u8)),
        "T" => drop(w::attempt_to_grow_tree_from_sapling(g, a, b, c != 0, 0, false)),
        "U" => (0..a).for_each(|_| w::update_world(g)),
        "M" => drop(w::drop_meteor(g, false)),
        "H" => w::initialize_hard_mode(g),
        "V" => match a {
            0 => m.day_time.set(b != 0),
            1 => {
                m.raining.set(b != 0);
                m.max_raining.set(b as f32 * 0.8);
            }
            2 => m.desired_world_tiles_update_rate.set(b),
            _ => m.hard_mode.set(b != 0),
        },
        _ => panic!("a call of kind {kind}"),
    }
}

fn check() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(args.iter().find(|a| !a.starts_with("--")).expect("usage: game_calls_check DIR [--all]"));
    let show = if args.iter().any(|a| a == "--all") { usize::MAX } else { 25 };
    let calls = std::fs::read_to_string(dir.join("calls.txt")).expect("calls.txt");
    let mut s = State::open(dir).expect("state_000.bin");
    let mut g = Game::load(&s);
    if g.main.net_mode.get() != 2 || g.main.game_menu.get() || !g.main.ded_serv.get() {
        println!("the state is not a running server's");
        return 1;
    }
    let living = calls.lines().any(|l| l.starts_with(['K', 'k']));
    if args.iter().any(|a| a == "--mistake") {
        let first: Vec<i32> = calls.lines().find(|l| l.starts_with(if living { "K " } else { "T " })).unwrap().split(' ').skip(1).take(2).map(|n| n.parse().unwrap()).collect();
        let t = g.grid.at(first[0], first[1]);
        if living {
            t.s_tile_header.set(t.s_tile_header.get() & !0x20);
        } else {
            t.s_tile_header.set(t.s_tile_header.get() & !0x80);
        }
    }
    let (mut good, mut bad, mut group, mut events, mut effects, mut lost) = (0, 0, 0, 0, 0, false);
    let mut stops: BTreeMap<String, usize> = BTreeMap::new();
    for (number, line) in calls.lines().enumerate() {
        let f: Vec<&str> = line.split(' ').collect();
        if living && f[0] == "N" {
            continue;
        }
        if f[0] == "W" {
            group += 1;
            if s.advance().is_err() {
                println!("group {group}: no state file");
                return 1;
            }
            let (mut d, missing) = g.compare(&s);
            // Names are kept as the category and the number until the texts are in (15b-7).
            d.retain(|d| !(d.to_lowercase().contains("givenname") && d.contains("Names")));
            println!("group {group}: {}", if d.is_empty() && missing.is_empty() { "the whole state is the same".into() } else { format!("{} DIFFERENCES", d.len() + missing.len()) });
            d.iter().chain(&missing).take(show).for_each(|d| println!("  {d:.220}"));
            bad += (!d.is_empty() || !missing.is_empty()) as usize;
            g = Game::load(&s);
            lost = false;
            continue;
        }
        let a = [1, 2, 3, 4].map(|k| f[k].parse::<i32>().unwrap());
        let r = catch_unwind(AssertUnwindSafe(|| if living { life(&g, f[0], a) } else { call(&g, f[0], a) }));
        let threw = match r {
            Ok(()) => None,
            Err(e) => Some(match (e.downcast_ref::<NotPorted>(), e.downcast_ref::<Exception>()) {
                (Some(n), _) => {
                    *stops.entry(n.0.to_string()).or_default() += 1;
                    format!("stopped: {}", n.0)
                }
                (_, Some(x)) => format!("threw {}", x.0),
                _ => "panicked".into(),
            }),
        };
        let sent = g.sync.take();
        let done = g.effects.take();
        if show > 25 && done.len() + sent.len() > 5000 {
            let mut names: BTreeMap<String, usize> = BTreeMap::new();
            done.iter().for_each(|e| *names.entry(format!("{:.60}", e.what)).or_default() += 1);
            println!("  {line:.40}: {} messages, {} effects: {names:?}", sent.len(), done.len());
        }
        events += sent.len();
        effects += done.len();
        let at = if living { 6 } else { 5 };
        let same_random = format!("{:x}", random(&g)) == f[at];
        let around = if living { a[0] > 12 && a[1] > 12 } else { matches!(f[0], "T" | "S") };
        let same_tiles = !around || format!("{:x}", tiles(&g, a[0], a[1])) == f[at + 1];
        let same_end = threw.as_ref().map(|t| t.starts_with("threw")).unwrap_or(false) == (f.len() > at + 2) && !threw.as_ref().is_some_and(|t| !t.starts_with("threw"));
        if same_random && same_tiles && same_end {
            good += 1;
        } else {
            bad += 1;
            // After the first lost random number everything in the group differs.
            if !lost {
                let t = if around { g.grid.at(a[0], a[1]) } else { g.grid.at(0, 0) };
                println!("  call {number}: {} {:?}: random {same_random}, tiles {same_tiles}, {} / vanilla {} (tile {} frame {} {})", f[0], a, threw.as_deref().unwrap_or("ended"), f.get(at + 2).unwrap_or(&"ended"), t.type_.get(), t.frame_x.get(), t.frame_y.get());
            }
            lost |= !same_random;
        }
    }
    stops.iter().for_each(|(n, k)| println!("{k} x {n:.200}"));
    println!("{good} calls the same, {bad} different; {events} messages for other players, {effects} effects");
    (bad > 0) as i32
}
