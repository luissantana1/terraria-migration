//! Plan 75, 15b-2: `Game::start()` against the start states the C# host wrote (tools/start-state.sh).
//!   game_start_check [--all] [--initialize]
//! First the static fields when every class has started, then with the empty entities. `--initialize`: against the state after vanilla's whole
//! `Main.Initialize` instead. The meter is the number of static fields that are not the same yet, by class. Exit 0: only the ones on `LATER` differ.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use trs_game::game::Game;
use trs_worldgen::dump::State;

/// Values that differ from one start to the next in vanilla too, with the reason.
const OWN: [(&str, &str); 10] = [
    ("Terraria.Main._drawRand.", "a random stream seeded by the clock"),
    ("Terraria.Main._tempSeededRandom.", "a random stream seeded by the clock"),
    ("Terraria.Main.UnpausedUpdateSeed", "a new GUID, made with the window"),
    (".crackStyle", "a number of the stream of HitTile"),
    ("Terraria.GameContent.FlexibleTileWand.*._random.", "a random stream seeded by the clock"),
    ("Terraria.Cloud.rand.", "a random stream seeded by the clock"),
    ("Terraria.Projectile._context.Random.", "a random stream seeded by the clock"),
    ("Terraria.HitTile.rand.", "a random stream seeded by the clock"),
    ("Terraria.HitTile.lastCrack", "the first number of that stream"),
    ("Terraria.Main.TileFrameSeed", "a new GUID"),
];

fn main() {
    // Long chains of objects are walked by recursion.
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(check).unwrap().join().unwrap_or_else(|e| {
        use trs_worldgen::rt::{Exception, NotPorted};
        println!(
            "the check ended: {}",
            e.downcast_ref::<Exception>().map(|e| e.0.as_str()).or(e.downcast_ref::<NotPorted>().map(|e| e.0)).unwrap_or("a panic")
        );
        101
    });
    std::process::exit(code);
}

/// Start values that belong to a later part of 15b-2.
const LATER: [(&str, &str); 2] = [
    ("Terraria.GameContent.Creative.CreativePowerManager.Instance", "15b-2d: the journey mode powers, objects behind an interface"),
    ("Terraria.GameContent.TownNPCProfiles.Instance", "15b-2d: the townspeople's looks, objects behind an interface"),
];

fn check() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let on = |f: &str| args.iter().any(|a| a == f);
    let whole = on("--initialize");
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".cache/trs-state").join(if whole { "initialize" } else { "start" });
    let mut s = State::open(&dir).expect("no state; write it with tools/start-state.sh");
    // The save folder is what the host was started with.
    let players = match s.static_field("Terraria.Main.PlayerPath") {
        Some(trs_worldgen::dump::Value::Str(p)) => p.to_string(),
        v => panic!("no player path: {v:?}"),
    };
    let t = std::time::Instant::now();
    let g = Game::start(players.strip_suffix("/Players").expect("a path that ends in /Players"));
    println!("started in {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    let mut bad = false;
    if !whole {
        println!("every class has started:");
        bad |= compare(&g, &s, on("--all"));
    }
    s.advance().expect("state_001.bin");
    if whole {
        // The host's stream for this (StateDump.Start).
        g.initialize(trs_worldgen::rt::Rand::new(12345));
    } else {
        g.starting("Terraria.Main.Initialize_Entities", || trs_game::state::main::initialize_entities(&g, &trs_worldgen::rt::Cut));
    }
    println!("{}", if whole { "vanilla's Main.Initialize has run:" } else { "the empty entities are there:" });
    bad |= compare(&g, &s, on("--all"));
    if whole {
        let count = || g.differences(&s).len();
        // Vanilla's stream goes on after the last stage that is here: the same stream, only behind.
        let behind = |d: &[String]| d.iter().any(|d| d.starts_with("Terraria.Main.rand."));
        let steps = (0..100_000).find(|_| {
            let mut c = trs_worldgen::check::Checker::new(&s);
            let same = {
                let v = s.static_field("Terraria.Main.rand").expect("Main.rand");
                trs_worldgen::check::Val::check(&g.main.rand.get(), &v, &mut c, "Terraria.Main.rand");
                !behind(&c.differences)
            };
            if !same {
                g.rand().next();
            }
            same
        });
        match steps {
            Some(n) => println!("  Main.rand is vanilla's stream, {n} draws behind"),
            None => println!("  Main.rand is ANOTHER STREAM than vanilla's"),
        }
        bad |= steps.is_none();
        // One wrong value at a time must be found as exactly one more difference.
        let was = count();
        let mut found = |what: &str, spoil: &dyn Fn(), mend: &dyn Fn()| {
            spoil();
            let ok = count() == was + 1;
            mend();
            println!("  {what} spoiled: {}", if ok { "found" } else { "NOT FOUND" });
            bad |= !ok;
        };
        let hooks = (0..g.tile_object_data.data.get().count())
            .map(|i| g.tile_object_data.data.get().get(i))
            .filter(|o| !o.is_null() && !o.placement_hooks.get().is_null())
            .map(|o| o.placement_hooks.get())
            .find(|h| h.check.get().hook != trs_worldgen::rt::Fun::Null)
            .expect("a tile with a check hook");
        let kept = hooks.check.get();
        let mut other = kept.clone();
        other.hook = trs_worldgen::rt::Fun::Null;
        found("a tile's placement hook", &|| hooks.check.set(other.clone()), &|| hooks.check.set(kept.clone()));
        let set = g.armor_set_bonuses.all.get().get(100);
        let effect = set.effect.get();
        found("what an armour set does", &|| set.effect.set(trs_worldgen::rt::Fun::Null), &|| set.effect.set(effect.clone()));
        let how = g.mount.mounts.get().at(6).get().delegations.get();
        let dust = how.minecart_dust.get();
        found("a minecart's dust", &|| how.minecart_dust.set(trs_worldgen::rt::Fun::Null), &|| how.minecart_dust.set(dust.clone()));
        let made = g.main.recipe.get().at(3000).get().create_item.get();
        let stack = made.stack.get();
        found("how many a recipe makes", &|| made.stack.set(stack + 1), &|| made.stack.set(stack));
    } else {
        // One wrong value at a time must be found as exactly one more difference.
        let count = || g.differences(&s).len();
        let was = count();
        let (solid, scale) = (g.tile_id_sets.falling.get(), g.main.projectile.get().at(1000).get());
        let mut found = |what: &str, spoil: &dyn Fn()| {
            spoil();
            let ok = count() == was + 1;
            spoil();
            println!("  {what} spoiled: {}", if ok { "found" } else { "NOT FOUND" });
            bad |= !ok;
        };
        found("one entry of TileID.Sets.Falling", &|| solid.at(1).set(!solid.at(1).get()));
        found("the last projectile's owner", &|| scale.owner.set(scale.owner.get() ^ 1));
    }
    let un = g.unstarted.borrow();
    let mut waiting = 0;
    for (name, why) in un.iter().filter(|(n, _)| !LATER.iter().any(|l| l.0 == *n)) {
        if why.starts_with("later: ") || why.contains(": a field of the window") {
            waiting += 1;
            if on("--all") {
                println!("a later part: {name}: {why:.120}");
            }
            continue;
        }
        println!("a start value stopped on the way: {name}: {why:.160}");
        bad = true;
    }
    for l in include_str!("../state/unstarted.txt").lines().filter(|l| !LATER.iter().any(|x| l.starts_with(x.0))) {
        println!("a start value that is not translated: {l:.200}");
        bad = true;
    }
    bad as i32
}

/// Whether something differs that should not.
fn compare(g: &Game, s: &State, all: bool) -> bool {
    let (mut d, missing) = g.compare(s);
    let total = d.len();
    d.retain(|d| !OWN.iter().any(|(at, _)| at.split('*').try_fold(d.as_str(), |rest, part| rest.find(part).map(|i| &rest[i + part.len()..])).is_some()));
    let own = total - d.len();
    let mut names = Vec::new();
    g.statics.visit(&mut |n, _| names.push(n.to_string()));
    names.sort();
    // A difference begins with the static field it was found under.
    let field = |d: &str| {
        names
            .iter()
            .rev()
            .find(|n| d.starts_with(n.as_str()) && !d[n.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
            .cloned()
            .unwrap_or_else(|| "?".into())
    };
    let mut by: BTreeMap<String, (BTreeSet<String>, usize, String)> = BTreeMap::new();
    for d in &d {
        let f = field(d);
        let class = f.rsplit_once('.').map_or(f.clone(), |x| x.0.to_string());
        let e = by.entry(class).or_insert_with(|| (BTreeSet::new(), 0, d.clone()));
        e.0.insert(f);
        e.1 += 1;
    }
    let fields: BTreeSet<&String> = by.values().flat_map(|c| &c.0).collect();
    let later = fields.iter().filter(|f| LATER.iter().any(|l| l.0 == **f)).count();
    println!(
        "  {} of {} static fields differ ({} of them wait for a later part), in {} classes, {} differences; {own} more in values that are never the same twice",
        fields.len(),
        names.len(),
        later,
        by.len(),
        d.len()
    );
    if all {
        d.iter().for_each(|d| println!("    {d:.220}"));
    } else {
        by.iter().for_each(|(c, (f, n, first))| println!("    {c}: {} fields, {n} differences, e.g. {first:.170}", f.len()));
    }
    missing.iter().for_each(|m| println!("    neither native nor on the list: {m}"));
    fields.len() > later || !missing.is_empty()
}
