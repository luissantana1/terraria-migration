//! Checks the native world generation against vanilla's states (tools/worldgen-dump.sh).
//!   worldgen_check DIR [--pass NAME]... [--changes] [--break tile|rand|field]
//! Runs every native pass from vanilla's state before it and compares the whole state after it. Also checks the state files themselves: the last
//! state's hash must be the one vanilla wrote. `--changes` lists what each vanilla pass changed; `--break` spoils the native result on purpose.

use std::collections::HashSet;
use std::path::Path;
use trs_worldgen::check::{check_tiles, Checker, Loader};
use trs_worldgen::dump::State;
use trs_worldgen::generated::{passes, statics::Gen};
use trs_worldgen::run::{run_pass, Pass};

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut dir, mut only, mut changes, mut spoil) = (None, HashSet::new(), false, String::new());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--pass" => drop(only.insert(args.next().expect("--pass NAME"))),
            "--changes" => changes = true,
            "--break" => spoil = args.next().expect("--break KIND"),
            _ => dir = Some(a),
        }
    }
    let dir = dir.expect("usage: worldgen_check DIR [--pass NAME]... [--changes] [--break tile|rand|field]");
    let dir = Path::new(&dir);
    let text = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
    let seed: i32 = text("seed.txt").trim().parse().unwrap();
    let list: Vec<(bool, f64, String)> = text("passes.txt").lines().map(|l| l.split('\t').collect::<Vec<_>>()).map(|p| (p[1] == "1", p[2].parse().unwrap(), p[3].to_string())).collect();
    let manifest: Vec<Vec<String>> = text("manifest.txt").lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    // The passes report C#'s exceptions as panics; the check prints them itself.
    std::panic::set_hook(Box::new(|_| ()));

    let mut s = State::open(dir).expect("state_000.bin");
    let (mut good, mut bad, mut missing) = (0, 0, 0);
    for (i, (enabled, weight, name)) in list.iter().enumerate() {
        if !enabled {
            continue;
        }
        let run = passes::native(name).filter(|_| only.is_empty() || only.contains(name));
        missing += run.is_none() as usize;
        let done = run.map(|run| {
            let g = Gen::new(s.width, s.height);
            for x in 0..s.width {
                for (t, d) in g.grid.column(x).iter().zip(&s.tiles[(x * s.height) as usize..]) {
                    t.set_data(*d);
                }
            }
            let mut l = Loader::new(&s);
            g.visit(&mut |n, var| var.load(&s.static_field(n).unwrap_or_else(|| panic!("the state has no {n}")), &mut l));
            let mut r = run_pass(&g, &Pass { name: name.clone(), weight: *weight, enabled: true, run }, seed);
            match spoil.as_str() {
                "tile" => g.grid.at(s.width / 2, s.height / 2).wall.set(999),
                "rand" => r.rand_next = Some(g.rand.next()),
                "field" => g.main.world_surface.set(g.main.world_surface.get() + 1.0),
                _ => (),
            }
            (g, r)
        });
        let ch = s.advance().unwrap_or_else(|e| panic!("the state after {name}: {e}"));
        assert_eq!(&s.pass, name, "the state files and passes.txt do not fit together");
        if changes {
            println!("{:3} {name}: {} tiles; {}", i + 1, ch.tiles, ch.statics.join(" "));
        }
        let Some((g, r)) = done else { continue };
        let mut c = Checker::new(&s);
        let mut known = HashSet::from(["Terraria.Main.rand".to_string()]);
        check_tiles(&g.grid, &s, &mut c.differences);
        g.visit(&mut |n, var| {
            known.insert(n.to_string());
            var.check(&s.static_field(n).unwrap(), &mut c, n)
        });
        c.unknown_changes(&ch, &known);
        let (mine, vanilla) = (format!("{:08X}", r.rand_next.unwrap()), manifest[i][2].clone());
        if mine != vanilla {
            c.differ("random stream", mine, vanilla);
        }
        if let Some(e) = r.error {
            println!("    exception in {name}: {e}");
        }
        println!("{} {name}: {:.0} ms, {} tiles changed", if c.differences.is_empty() { "same     " } else { "DIFFERENT" }, r.millis, ch.tiles);
        c.differences.iter().take(12).for_each(|d| println!("    {d}"));
        if c.differences.len() > 12 {
            println!("    and {} more", c.differences.len() - 12);
        }
        *(if c.differences.is_empty() { &mut good } else { &mut bad }) += 1;
    }
    let (mine, vanilla) = (format!("{:08X}", s.hash()), &manifest.last().unwrap()[1]);
    println!("world hash of the last state: {mine}, vanilla {vanilla}");
    println!("{good} passes same, {bad} different, {missing} not native");
    std::process::exit((bad > 0 || &mine != vanilla) as i32);
}
