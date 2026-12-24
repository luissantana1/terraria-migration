//! The Rust host (plan 75). Today an empty one: it takes a world from a state the C# host wrote (tools/state-dump.sh) and runs the tick, of which only
//! the phases in `tick.rs` with a body do something. From 15b-10 it takes the C# host's place.
//!   trs_host DIR [--ticks N] [--phases]     N ticks at 60 a second (0, the default: until Ctrl-C or the end of the input)
//!   trs_host DIR --twin                     one tick from every state whose next one is the tick after it, compared with that one: what is left to port

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use trs_game::game::Game;
use trs_game::tick::PHASES;
use trs_worldgen::dump::State;

static STOP: AtomicBool = AtomicBool::new(false);

fn main() {
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap_or(101);
    std::process::exit(code);
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let dir = args.first().filter(|a| !a.starts_with("--")).expect("usage: trs_host DIR [--ticks N] [--phases] | DIR --twin");
    let ticks: u64 = args.iter().position(|a| a == "--ticks").map_or(0, |i| args[i + 1].parse().expect("--ticks N"));
    let mut s = State::open(Path::new(dir)).expect("state_000.bin");
    if has("--twin") {
        return twin(&mut s);
    }
    let g = Game::load(&s);
    drop(s);
    println!("world loaded, {} x {} tiles; {} of {} phases have a body", g.grid.width(), g.grid.height(), PHASES.iter().filter(|p| p.run.is_some()).count(), PHASES.len());
    if ticks == 0 {
        // The one who started the host ends it by closing its input; Ctrl-C ends the process as always, there is nothing to save yet.
        std::thread::spawn(|| {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            STOP.store(true, Ordering::Relaxed);
        });
    }
    let (start, mut n, mut busy) = (Instant::now(), 0u64, Duration::ZERO);
    while !STOP.load(Ordering::Relaxed) && (ticks == 0 || n < ticks) {
        let t = Instant::now();
        g.tick(|p| {
            if n == 0 && has("--phases") {
                println!("  {}{}", p.name, if p.run.is_some() { String::new() } else { format!("   (empty: {})", p.step) });
            }
        });
        // Single player: nobody to tell.
        g.sync.take();
        busy += t.elapsed();
        n += 1;
        std::thread::sleep((start + Duration::from_nanos(n * 1_000_000_000 / 60)).saturating_duration_since(Instant::now()));
    }
    println!("stopped after {n} ticks in {:.2} s, {:.1} us a tick, update count {}", start.elapsed().as_secs_f64(), busy.as_secs_f64() * 1e6 / n.max(1) as f64, g.main.game_update_count.get());
    0
}

fn number(s: &State) -> Option<i64> {
    s.pass.strip_prefix("tick ")?.parse().ok()
}

/// Exit 0: every tick ended in the C# host's state.
fn twin(s: &mut State) -> i32 {
    let (mut pairs, mut bad) = (0, false);
    loop {
        let at = number(s);
        let g = Game::load(s);
        if s.advance().is_err() {
            break;
        }
        if number(s) != at.map(|n| n + 1) {
            continue;
        }
        pairs += 1;
        let still = g.differences(s).len();
        g.tick(|_| {});
        let d = g.differences(s);
        println!("{}: {} differences after the tick ({} without it)", s.pass, d.len(), still);
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        d.iter().for_each(|d| *by.entry(d.split([':', '[']).next().unwrap_or("")).or_default() += 1);
        by.iter().for_each(|(n, k)| println!("  {k:6} {n}"));
        bad |= !d.is_empty();
    }
    if pairs == 0 {
        println!("no two states of ticks in a row (tools/state-dump.sh NAME WORLD 60,61)");
    }
    (bad || pairs == 0) as i32
}
