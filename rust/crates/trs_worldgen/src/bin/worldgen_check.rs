//! Checks the native world generation against vanilla's states (tools/worldgen-dump.sh).
//! First it starts the same world from data/base.bin (start.rs; `--pass start` alone) and runs all passes up to the first that is not native in a row.
//! `--write-base CLEARED.BIN OUT` makes that file: needed when the generator reads a new static field.
//! A probe world (WORLDGEN_CALLS) has one pass per shared method instead: see probe.rs.
//!   worldgen_check DIR [--pass NAME]... [--changes] [--break tile|rand|field]
//! Runs every native pass from vanilla's state before it and compares the whole state after it. Also checks the state files themselves: the last
//! state's hash must be the one vanilla wrote. `--changes` lists what each vanilla pass changed; `--break` spoils the native result on purpose.

use std::collections::HashSet;
use std::path::Path;
use trs_worldgen::check::{check_tiles, Checker, Loader};
use trs_worldgen::given;
use trs_worldgen::rt::Ref;
use trs_worldgen::dump::{Object, State, Value};
use trs_worldgen::generated::{passes, statics::{Gen, FACTS}};
use trs_worldgen::probe;
use trs_worldgen::create;
use trs_worldgen::run::{message, run_pass, Pass, PassList, PassResult};
use trs_worldgen::wld::{self, Header};
use trs_worldgen::start::{self, Choices};

fn main() {
    // Frames of tiles call each other, one tile at a time; vanilla's thread has room for that, Rust's default has not.
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(check).unwrap().join().unwrap_or(101);
    std::process::exit(code);
}

fn check() -> i32 {
    let mut args = std::env::args().skip(1);
    let (mut dir, mut only, mut changes, mut spoil) = (None, HashSet::new(), false, String::new());
    let (mut ends, mut with_a_mod) = (false, false);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--pass" => drop(only.insert(args.next().expect("--pass NAME"))),
            "--changes" => changes = true,
            "--ends" => ends = true,
            "--with-a-mod" => with_a_mod = true,
            "--write-base" => {
                let from = args.next().expect("--write-base CLEARED.BIN OUT");
                let data = start::write_base(&State::from_bytes(&std::fs::read(&from).unwrap()));
                std::fs::write(args.next().expect("--write-base CLEARED.BIN OUT"), data).unwrap();
                return 0;
            }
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

    let mut s = State::open(dir).expect("state_000.bin");
    let mut lost = Vec::new();
    Gen::new(1, 1).visit(&mut |n, _| if s.static_field(n).is_none() { lost.push(n.to_string()) });
    if !lost.is_empty() {
        println!("the state has no {}; the dump program must learn them", lost.join(", "));
        return 2;
    }
    let (mut good, mut part, mut bad, mut missing) = (0, 0, 0, 0);
    // The world that starts natively and goes on through all passes up to the first that is not native, without vanilla's state in between.
    let mut chain = None;
    // A probe world's first state is a finished world.
    let probes = list.first().is_some_and(|p| p.2.starts_with("probe "));
    if !probes && (only.is_empty() || only.contains("start")) {
        match check_start(dir, &s, seed, &spoil) {
            None => println!("no cleared.bin: the start of this world is not checked"),
            Some((g, d)) => {
                chain = g.filter(|_| only.is_empty()).map(|g| (g, 0));
                println!("{} the start of the world", if d.is_empty() { "same     " } else { "DIFFERENT" });
                d.iter().take(40).for_each(|d| println!("    {d}"));
                *(if d.is_empty() { &mut good } else { &mut bad }) += 1;
            }
        }
    }
    if ends {
        return bad as i32 | check_ends(dir, &mut s, chain.map(|c| c.0), &list, &manifest, seed, with_a_mod);
    }
    for (i, (enabled, weight, name)) in list.iter().enumerate() {
        if !enabled {
            continue;
        }
        if let Some((g, passed)) = chain.take() {
            if let Some(run) = passes::native(name) {
                run_pass(&g, &Pass { name: name.clone(), weight: *weight, enabled: true, run }, seed);
                chain = Some((g, passed + 1));
            } else if passed > 0 {
                let (same, different) = check_chain(dir, &s, &g, &format!("the native start and {passed} passes in a row, until {name}"), list[..i].iter().any(|p| p.2 == "Guide"));
                (good, bad) = (good + same, bad + different);
            }
        }
        let run = passes::native(name).or_else(|| probe::native(name)).filter(|_| only.is_empty() || only.contains(name));
        missing += run.is_none() as usize;
        if run.is_none() && only.is_empty() && name.starts_with("probe ") {
            println!("DIFFERENT {name}: the list of methods has changed, make this world again (tools/worldgen-check.sh --make)");
            bad += 1;
        }
        let done = run.map(|run| {
            let g = Gen::new(s.width, s.height);
            g.seed.set(seed);
            g.game_mode.set(std::fs::read_to_string(dir.join("mode.txt")).map_or(0, |t| t.trim().parse().unwrap()));
            for x in 0..s.width {
                for (t, d) in g.grid.column(x).iter().zip(&s.tiles[(x * s.height) as usize..]) {
                    t.set_data(*d);
                }
            }
            let mut l = Loader::new(&s);
            g.visit(&mut |n, var| var.load(&s.static_field(n).unwrap(), &mut l));
            // The state has only the places of the people; who they are comes from people.txt.
            for line in std::fs::read_to_string(dir.join("people.txt")).unwrap_or_default().lines().filter(|l| l.starts_with("person")) {
                let p: Vec<&str> = line.split('\t').collect();
                if g.npc_boxes.get().at(p[1].parse().unwrap()).get().width > 0 {
                    let who = given::Townsperson::default();
                    who.kind.set(p[2].parse().unwrap());
                    g.townsfolk.add(Ref::new(who));
                }
            }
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
        for (n, v) in FACTS {
            let is = s.static_field(n);
            if !matches!(is, Some(Value::Plain(_, b)) if b as i32 == *v) {
                println!("DIFFERENT {name}: the translator takes {n} as {v}, vanilla has {is:?}");
                bad += 1;
            }
        }
        let Some((g, r)) = done else { continue };
        let mut c = Checker::new(&s);
        // The text on the loading screen is the caller's.
        let mut known = HashSet::from(["Terraria.Main.rand", "Terraria.Main.statusText", "Terraria.Main.oldStatusText"].map(String::from));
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
        if name.starts_with("probe ") {
            let (mine, vanilla) = (probe::take_trace(), text(&format!("trace_{:03}.txt", i + 1)));
            if let Some((n, last)) = mine.lines().enumerate().last().filter(|l| l.1.contains("= not ported: ")) {
                if mine.lines().take(n).eq(vanilla.lines().take(n)) {
                    println!("same      {name}: until call {n} of {}, {}", vanilla.lines().count(), last.split(" = ").nth(1).unwrap().split(" rand ").next().unwrap());
                    part += 1;
                    continue;
                }
            }
            if let Some((a, b)) = mine.lines().zip(vanilla.lines()).find(|(a, b)| a != b) {
                c.differences.insert(0, format!("a call\n        native  {a}\n        vanilla {b}"));
            }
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
    if let Some((g, passed)) = chain.filter(|c| c.1 > 0) {
        let (same, different) = check_chain(dir, &s, &g, &format!("the finished world: the native start and all {passed} passes"), true);
        (good, bad) = (good + same, bad + different);
    }
    let (mine, vanilla) = (format!("{:08X}", s.hash()), &manifest.last().unwrap()[1]);
    println!("world hash of the last state: {mine}, vanilla {vanilla}");
    let until = if part > 0 { format!("{part} same until a call the generator has no part for, ") } else { String::new() };
    println!("{good} same, {until}{bad} different, {missing} not native");
    (bad > 0 || &mine != vanilla) as i32
}

/// A world of which only the start and the end are written (WORLDGEN_ENDS=1): all passes in a row. Vanilla's random fingerprints name the first pass that goes another way.
fn check_ends(dir: &Path, s: &mut State, g: Option<Gen>, list: &[(bool, f64, String)], manifest: &[Vec<String>], seed: i32, with_a_mod: bool) -> i32 {
    let Some(g) = g else { return 1 };
    let vanilla_errors = std::fs::read_to_string(dir.join("exceptions.txt")).unwrap_or_default();
    let (mut bad, mut first, mut passed, mut ms) = (0, true, 0, 0.0);
    let mut skip = 0;
    // The game's own list of passes.
    let mine = PassList::vanilla(&g);
    if !mine.passes.iter().map(|p| (p.enabled, p.weight, &p.name)).eq(list.iter().map(|p| (p.0, p.1, &p.2))) {
        println!("DIFFERENT the list of passes");
        return 1;
    }
    if with_a_mod {
        // A pass of a mod in the middle that draws random numbers and builds nothing: every pass has a stream of its own, so vanilla's world stays the same.
        let mut l = mine.clone();
        assert!(l.insert_after("Dirt Layer Caves", Pass { name: "A mod's pass".into(), weight: 5.0, enabled: true, run: |g| drop((0..99).map(|_| g.rand.next()).max()) }));
        let i = l.find("A mod's pass").unwrap();
        l.passes[..i].iter().for_each(|p| drop(run_pass(&g, p, seed)));
        let r = run_pass(&g, &l.passes[i], seed);
        println!("same      a mod's pass ran, {:?}", r.error);
        skip = i;
    }
    let mut results = Vec::new();
    for (i, pass) in mine.passes.iter().enumerate() {
        let name = &pass.name;
        if i < skip {
            let r = manifest[i][2].clone();
            results.push(PassResult { name: name.clone(), rand_next: u32::from_str_radix(&r, 16).ok().map(|r| r as i32), millis: 0.0, error: None, not_ported: None });
            continue;
        }
        let r = run_pass(&g, pass, seed);
        results.push(r.clone());
        if !pass.enabled {
            continue;
        }
        passed += 1;
        ms += r.millis;
        let threw = vanilla_errors.lines().any(|l| l.split('\t').next() == Some(name));
        if r.not_ported.is_some() || r.error.is_some() != threw {
            println!("DIFFERENT {name}: native ended with {:?}, vanilla {}", r.error, if threw { "with an exception" } else { "normally" });
            bad += 1;
        }
        let mine = format!("{:08X}", r.rand_next.unwrap());
        if mine != manifest[i][2] && first {
            println!("DIFFERENT {name}: the first pass with another random stream, native {mine}, vanilla {}", manifest[i][2]);
            first = false;
            bad += 1;
        }
    }
    s.advance().expect("the finished world");
    bad += check_chain(dir, s, &g, &format!("the finished world: the native start and all {passed} passes ({ms:.0} ms)"), true).1;
    let d = check_file(dir, &g, create::manifest(&results, s.hash()));
    println!("{} the world file", if d.is_empty() { "same     " } else { "DIFFERENT" });
    d.iter().for_each(|d| println!("    {d}"));
    bad += !d.is_empty() as usize;
    let (mine, vanilla) = (format!("{:08X}", s.hash()), &manifest.last().unwrap()[1]);
    println!("{}", if bad == 0 && &mine == vanilla { "all same".into() } else { format!("{bad} different, hash {mine}, vanilla {vanilla}") });
    (bad > 0 || &mine != vanilla) as i32
}

/// The world file, byte for byte. The name, the seed's text, the times and the number of the file are taken from vanilla's; passes take another time.
fn check_file(dir: &Path, g: &Gen, manifest: String) -> Vec<String> {
    let Ok(v) = std::fs::read(dir.join("world.wld")) else { return vec!["no world.wld: tools/worldgen-seeds.sh --make makes it".into()] };
    let int = |at: usize| i32::from_le_bytes(v[at..at + 4].try_into().unwrap()) as usize;
    let long = |at: usize| i64::from_le_bytes(v[at..at + 8].try_into().unwrap());
    let ends: Vec<usize> = (0..11).map(|i| int(26 + 4 * i)).collect();
    let mut at = ends[0];
    // The two texts are short: one byte of length.
    let mut text = || {
        let s = String::from_utf8(v[at + 1..at + 1 + v[at] as usize].to_vec()).unwrap();
        at += 1 + s.len();
        s
    };
    let (name, seed_text) = (text(), text());
    let json = ends[0] + v[ends[0]..ends[1]].windows(2).position(|w| w == b"{\"").unwrap();
    let theirs = String::from_utf8(v[json..ends[1]].to_vec()).unwrap();
    let times = at + 8 + 16 + 4 + 16 + 8 + 4 + 9;
    let words: std::collections::HashMap<String, String> = ["people.txt", "texts.txt"].iter().flat_map(|f| {
        let t = std::fs::read_to_string(dir.join(f)).unwrap();
        t.lines().filter(|l| !l.starts_with("names")).flat_map(|l| {
            let l: Vec<&str> = l.split('\t').collect();
            if l[0] == "person" {
                let mut names = l[7].split('|');
                let name = names.next().unwrap();
                return names.map(|n| (n.to_string(), name.to_string())).collect();
            }
            vec![(l[0].to_string(), l[1].replace("\\n", "\n"))]
        }).collect::<Vec<_>>()
    }).collect();
    let header = Header { name, seed_text, id: v[at + 8..at + 24].try_into().unwrap(), created: long(times), saved: long(times + 8), manifest: theirs.clone() };
    let n = wld::write(g, &header, &|s| words.get(s).cloned().unwrap_or_else(|| format!("no words for {s}")));
    let mut d = Vec::new();
    // Without the time each pass took.
    let timeless = |s: &str| s.split("\"DurationMs\":").map(|p| p.trim_start_matches(|c: char| c.is_ascii_digit()).to_string()).collect::<Vec<_>>();
    if let Some((a, b)) = timeless(&manifest).iter().zip(&timeless(&theirs)).find(|(a, b)| a != b) {
        d.push(format!("manifest: native {a}, vanilla {b}"));
    }
    if n != v {
        // The table of places at the start only follows from the rest.
        let i = n.iter().zip(&v).enumerate().position(|(i, (a, b))| a != b && !(26..70).contains(&i)).unwrap_or(n.len().min(v.len()));
        let part = ends.iter().take_while(|&&e| e <= i).count();
        let show = |b: &[u8]| b[i.saturating_sub(4).min(b.len())..(i + 12).min(b.len())].iter().map(|b| format!("{b:02x}")).collect::<String>();
        d.push(format!("{} bytes, vanilla {}; first difference at {i}, section {part} (from {}): native {}, vanilla {}", n.len(), v.len(), ends[part.max(1) - 1], show(&n), show(&v)));
    }
    d
}

/// The world that came from the native start alone against vanilla's state at this point; the numbers of equal and different answers.
fn check_chain(dir: &Path, s: &State, g: &Gen, what: &str, people: bool) -> (usize, usize) {
    let mut c = Checker::new(s);
    check_tiles(&g.grid, s, &mut c.differences);
    g.visit(&mut |n, var| var.check(&s.static_field(n).unwrap(), &mut c, n));
    let mut all = vec![(what.to_string(), c.differences)];
    if people {
        all.push((format!("the {} people of the new world", g.townsfolk.count()), check_people(dir, g)));
    }
    for (what, d) in &all {
        println!("{} {what}", if d.is_empty() { "same     " } else { "DIFFERENT" });
        d.iter().take(12).for_each(|d| println!("    {d}"));
    }
    let good = all.iter().filter(|a| a.1.is_empty()).count();
    (good, all.len() - good)
}

/// Starts the same world from the base state and compares it with vanilla's state before the first pass.
fn check_start(dir: &Path, s: &State, seed: i32, spoil: &str) -> Option<(Option<Gen>, Vec<String>)> {
    let cleared = State::from_bytes(&std::fs::read(dir.join("cleared.bin")).ok()?);
    let plain = |s: &State, n: &str| match s.static_field(n) {
        Some(Value::Plain(_, b)) => b as i32,
        v => panic!("{n}: {v:?}"),
    };
    let flag = |f: &[(String, Value)], n: &str| f.iter().any(|(k, v)| k == n && *v == Value::Plain(1, 1));
    let Some(Value::Object(id)) = cleared.static_field("Terraria.WorldBuilding.WorldGenerationOptions._options") else { panic!("no special seeds in cleared.bin") };
    let options = cleared.object(id);
    let Object::List(options) = &*options else { panic!("no special seeds in cleared.bin") };
    let special = options.iter().filter_map(|o| match o {
        Value::Object(id) => match &*cleared.object(*id) {
            Object::Class(n, f) if flag(f, "_enabled") => n.split('_').nth(1).filter(|n| *n != "Normal").map(String::from),
            _ => None,
        },
        _ => None,
    });
    // The day the world was made on is not written down; what it decided is.
    let today = if plain(s, "Terraria.Main.xMas") != 0 { (12, 25) } else if plain(s, "Terraria.Main.halloween") != 0 { (10, 31) } else { (1, 1) };
    let game_mode = std::fs::read_to_string(dir.join("mode.txt")).map_or(0, |t| t.trim().parse().unwrap());
    let c = Choices { width: s.width, height: s.height, seed, evil: plain(s, "Terraria.WorldGen.WorldGenParam_Evil"), game_mode, special: special.collect(), today };
    let secret: Vec<String> = std::fs::read_to_string(dir.join("secret.txt")).map(|t| t.trim().split(',').map(String::from).collect()).unwrap_or_default();
    println!("    {c:?}{}", if secret.is_empty() { String::new() } else { format!(", secret seeds {secret:?}") });
    let g = match std::panic::catch_unwind(|| start::start(&start::base(), &c, |g| secret.iter().for_each(|n| assert!(given::enable_secret_seed(g, n), "no secret seed {n}")))) {
        Ok(g) => g,
        Err(e) => return Some((None, vec![format!("Reset ended early: {}", message(&*e))])),
    };
    match spoil {
        "tile" => g.grid.at(s.width / 2, s.height / 2).wall.set(999),
        "rand" => drop(g.rand.next()),
        "field" => g.gen_vars.sky_lakes.set(9),
        _ => (),
    }
    let mut k = Checker::new(s);
    check_tiles(&g.grid, s, &mut k.differences);
    let mut known = HashSet::from(["Terraria.Main.rand".to_string(), "Terraria.WorldGen.Manifest".into(), "Terraria.WorldGen._generator".into()]);
    // Set by `clearWorld` from the clock: different in every run of vanilla too.
    known.extend(["windCounter", "extremeWindCounter", "numStars"].map(|n| format!("Terraria.Main.{n}")));
    // The secret seeds that are on changed since `cleared.bin`; each is compared by its own field, this list has the same objects.
    if !secret.is_empty() {
        known.insert("Terraria.WorldGen+SecretSeed.AllSecretSeeds".into());
    }
    g.visit(&mut |n, var| {
        known.insert(n.to_string());
        var.check(&s.static_field(n).unwrap(), &mut k, n)
    });
    // Every draw of `Reset`: the stream stands where vanilla's stands.
    let Some(Value::Object(id)) = s.static_field("Terraria.Main.rand") else { panic!("no random stream in the state") };
    let stream = s.object(id);
    let Object::Class(_, f) = &*stream else { panic!("no random stream in the state") };
    let part = |n: &str| f.iter().find(|f| f.0 == n).map(|f| f.1.clone()).unwrap_or_else(|| panic!("no {n} in the random stream"));
    let Value::Object(table) = part("SeedArray") else { panic!("no table in the random stream") };
    let (next, mine) = g.rand.state();
    let mine = Object::Array(vec![56], mine.iter().map(|&x| Value::Plain(6, x as i64 as u64)).collect());
    if part("inext") != Value::Plain(7, next as u64) || *s.object(table) != mine {
        k.differ("random stream", next, format!("{:?}, or another table", part("inext")));
    }
    let mut names: Vec<_> = s.static_names().filter(|n| !known.contains(*n)).collect();
    names.sort();
    for n in names {
        let (Some(a), Some(b)) = (cleared.static_field(n), s.static_field(n)) else { continue };
        if !cleared.same(&a, s, &b, &mut HashSet::new()) {
            k.differ(n, "does not have it", format!("changed it in Reset, {:.80}", format!("{b:?}")));
        }
    }
    let d = k.differences;
    Some((Some(g), d))
}

/// Vanilla's people.txt against the people of the native world: who they are, their home and name.
fn check_people(dir: &Path, g: &Gen) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(dir.join("people.txt")) else { return vec!["no people.txt: tools/worldgen-check.sh --people makes it".into()] };
    let mut d = Vec::new();
    let mut found = 0;
    // Someone replaced by another keeps their slot, without a place.
    let there = |slot: i32| slot < g.townsfolk.count() && g.npc_boxes.get().at(slot as usize).get().width > 0;
    let here = (0..g.townsfolk.count()).filter(|&i| there(i)).count();
    for line in text.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        if p[0] == "names" {
            if given::name_count(p[1]).to_string() != p[2] {
                d.push(format!("{}: native {} names, vanilla {}", p[1], given::name_count(p[1]), p[2]));
            }
            continue;
        }
        let slot: i32 = p[1].parse().unwrap();
        found += 1;
        if !there(slot) {
            continue;
        }
        let who = given::townsperson(g, slot);
        let mine = [slot, who.kind.get(), who.town_npc_variation_index.get(), who.homeless.get() as i32, who.home_tile_x.get(), who.home_tile_y.get()].map(|n| n.to_string());
        let name = who.given_name.get().0.map_or(String::new(), |s| s.to_string());
        if mine[..] != p[1..7] || !p[7].split('|').any(|n| n == name) {
            d.push(format!("native {} {name}, vanilla {}", mine.join(" "), p[1..].join(" ")));
        }
    }
    if found != here {
        d.push(format!("native {here} people, vanilla {found}"));
    }
    d
}
