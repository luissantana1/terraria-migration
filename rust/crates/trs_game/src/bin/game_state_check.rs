//! Plan 75, 15b-0: loads the states the recorder wrote (tools/state-dump.sh) and compares them with what the native state holds of them.
//!   game_state_check DIR [--changes]
//! For every file: the state is loaded and compared field by field, object by object, tile by tile. Then one file is held against the next, which must
//! show differences: time went on. Exit 0: everything held, and every static field of the host is either in the native state or on its list of
//! fields left out.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use trs_game::game::{Game, LEFT_OUT};
use trs_worldgen::dump::State;

fn main() {
    // Long chains of objects are walked by recursion.
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(check).unwrap().join().unwrap_or(101);
    std::process::exit(code);
}

/// One wrong value at a time, in places far apart: each must be reported as exactly one difference.
fn spoiled(s: &State) -> bool {
    let g = Game::load(s);
    let mut good = true;
    let mut one = |what: &str, spoil: &dyn Fn(), restore: &dyn Fn()| {
        spoil();
        let d = g.differences(s);
        restore();
        // Different tiles give a line with their number and one for each.
        let ok = d.iter().filter(|d| !d.contains("tiles differ")).count() == 1;
        good &= ok;
        println!("  {what} spoiled: {}", if ok { format!("found ({:.110})", d.last().unwrap()) } else { format!("{} DIFFERENCES", d.len()) });
    };
    let time = g.main.time.get();
    one("the time", &|| g.main.time.set(time + 1.0), &|| g.main.time.set(time));
    let n = g.main.npc.get().at(7).get();
    let life = n.life.get();
    one("an NPC's life", &|| n.life.set(life ^ 1), &|| n.life.set(life));
    let chests = g.main.chest.get();
    let slot = (0..chests.len() as usize).map(|i| chests.at(i).get()).filter(|c| !c.is_null()).last().map(|c| c.item.get().at(39).get());
    if let Some(i) = slot.filter(|i| !i.is_null()) {
        let stack = i.stack.get();
        one("a stack in the last chest", &|| i.stack.set(stack + 1), &|| i.stack.set(stack));
    }
    let t = g.grid.at(s.width - 3, s.height - 3);
    let wall = t.wall.get();
    one("a wall in the last corner", &|| t.wall.set(wall ^ 1), &|| t.wall.set(wall));
    good
}

fn check() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.iter().find(|a| !a.starts_with("--")).expect("usage: game_state_check DIR [--changes]");
    let mut s = State::open(Path::new(dir)).expect("state_000.bin");
    let left: HashMap<&str, &str> = LEFT_OUT.lines().filter_map(|l| l.split_once('\t')).collect();
    let mut bad = false;

    let mut held = std::collections::HashSet::new();
    Game::new(1, 1).visit(&mut |n, _| drop(held.insert(n.to_string())));
    let mut unknown: Vec<&String> = s.static_names().filter(|n| !held.contains(*n) && !left.contains_key(n.as_str())).collect();
    unknown.sort();
    println!("{} static fields in the host, {} native, {} on the list of fields left out", s.static_names().count(), held.len(), left.len());
    unknown.iter().for_each(|n| println!("  neither native nor on the list: {n} = {:.100}", format!("{:?}", s.static_field(n))));
    bad |= !unknown.is_empty();

    let mut before: Option<Game> = None;
    loop {
        let t = std::time::Instant::now();
        let g = Game::load(&s);
        let loaded = t.elapsed();
        let (d, missing) = g.compare(&s);
        println!("{}: {} ({} x {} tiles; loaded in {} ms, compared in {} ms)", s.pass, if d.is_empty() { "same".into() } else { format!("{} DIFFERENCES", d.len()) }, s.width, s.height, loaded.as_millis(), (t.elapsed() - loaded).as_millis());
        d.iter().take(40).for_each(|d| println!("    {d}"));
        missing.iter().for_each(|m| println!("    neither native nor on the list: {m}"));
        bad |= !d.is_empty() || !missing.is_empty();
        if before.is_none() {
            bad |= !spoiled(&s);
        }
        if let Some(b) = before.replace(g) {
            let d = b.differences(&s);
            println!("  the state before against this one: {} differences", d.len());
            bad |= d.is_empty();
            if args.iter().any(|a| a == "--changes") {
                let mut by: BTreeMap<String, usize> = BTreeMap::new();
                d.iter().for_each(|d| *by.entry(d.split([':', '[']).next().unwrap_or("").to_string()).or_default() += 1);
                by.iter().for_each(|(n, k)| println!("    {k:6} {n}"));
            }
        }
        if s.advance().is_err() {
            return bad as i32;
        }
    }
}
