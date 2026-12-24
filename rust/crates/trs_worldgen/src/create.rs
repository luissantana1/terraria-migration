//! Makes a new world from the player's choices, the way the game does it: start, all passes, the world file (`WorldGen.GenerateWorld`, then
//! `WorldFile.SaveNewWorld`). The client calls [`create`]; the C# host runs the program `trs_worldgen` (bin/trs_worldgen.rs).

use crate::generated::statics::Gen;
use crate::given::enable_secret_seed;
use crate::progress::Watch;
use crate::run::{run, PassList, PassResult};
use crate::start::{self, Choices};
use crate::wld::{self, Header};
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

/// `Main.versionNumber`.
const VERSION: &str = "v1.4.5.8";

#[derive(Clone, Debug)]
pub struct NewWorld {
    pub choices: Choices,
    /// Secret seeds by the name of vanilla's field, in the order they were switched on.
    pub secret: Vec<String>,
    /// All of the header but the manifest, which the generation writes.
    pub header: Header,
    /// The words of names and signs in the player's language, by `<category>:<number>` and, for the fixed names of the anniversary, `<category>.<key>`.
    pub words: HashMap<String, String>,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    Stopped,
    /// What went wrong; no world was made.
    Broken(String),
}

/// The world file of a new world. `change` may change the list of passes before the run: the place for mods.
pub fn create(new: &NewWorld, watch: Arc<Watch>, change: impl FnOnce(&Gen, &mut PassList) + Send) -> Result<Vec<u8>, Failure> {
    // Frames of tiles call each other, one tile at a time: that needs a deep stack.
    std::thread::scope(|s| {
        let made = std::thread::Builder::new().name("worldgen".into()).stack_size(1 << 30).spawn_scoped(s, || generate(new, watch, change));
        let made = made.map_err(|e| Failure::Broken(format!("no thread: {e}")))?;
        made.join().unwrap_or_else(|e| Err(Failure::Broken(crate::run::message(&*e))))
    })
}

fn generate(new: &NewWorld, watch: Arc<Watch>, change: impl FnOnce(&Gen, &mut PassList)) -> Result<Vec<u8>, Failure> {
    if let Some(s) = new.choices.special.iter().find(|s| crate::given::SpecialSeeds::default().named(s).is_none()) {
        return Err(Failure::Broken(format!("no special seed {s}")));
    }
    let mut unknown = None;
    let g = start::start(&start::base(), &new.choices, |g| unknown = new.secret.iter().find(|s| !enable_secret_seed(g, s)).cloned());
    if let Some(s) = unknown {
        return Err(Failure::Broken(format!("no secret seed {s}")));
    }
    let _ = g.progress.watch.set(watch.clone());
    let mut list = PassList::vanilla(&g);
    change(&g, &mut list);
    let mut gap = None;
    let results = run(&g, &list, new.choices.seed, |r| {
        if let Some(e) = &r.error {
            eprintln!("world generation: {} ended early: {e}", r.name);
        }
        gap = r.not_ported.map(|what| format!("{}: not ported: {what}", r.name));
        gap.is_some() || watch.stop.load(Relaxed)
    });
    if let Some(gap) = gap {
        return Err(Failure::Broken(gap));
    }
    if watch.stop.load(Relaxed) {
        return Err(Failure::Stopped);
    }
    let header = Header { manifest: manifest(&results, hash(&g)), ..new.header.clone() };
    Ok(wld::write(&g, &header, &|s| new.words.get(s).cloned().unwrap_or_else(|| s.to_string())))
}

fn hash(g: &Gen) -> u32 {
    let (important, slopes) = (g.main.tile_frame_important.get(), g.tile_id_sets.save_slopes.get());
    let bools = |a: &crate::rt::Arr<bool>| (0..a.len() as usize).map(|i| a.at(i).get()).collect::<Vec<_>>();
    let columns = (0..g.grid.width()).map(|x| g.grid.column(x).iter().map(|t| t.data()).collect());
    crate::tile::hash_world(columns, &bools(&important), &bools(&slopes))
}

/// `WorldManifest.Serialize`: what each pass did, for finding out later which version made a world differently.
pub fn manifest(results: &[PassResult], hash: u32) -> String {
    let last = results.len().wrapping_sub(1);
    let one = |(i, r): (usize, &PassResult)| {
        let hash = if i == last { hash.to_string() } else { "null".into() };
        let name = r.name.replace('\\', "\\\\").replace('"', "\\\"");
        format!("{{\"Name\":\"{name}\",\"DurationMs\":{},\"RandNext\":{},\"Hash\":{hash},\"Skipped\":{}}}", r.millis as i64, r.rand_next.unwrap_or(0), r.rand_next.is_none())
    };
    let passes: Vec<_> = results.iter().enumerate().map(one).collect();
    let last = if results.is_empty() { "null".into() } else { hash.to_string() };
    format!("{{\"GenPassResults\":[{}],\"Version\":\"{VERSION}\",\"GitSHA\":\"\",\"FinalHash\":{last}}}", passes.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::tile;
    use crate::run::Pass;

    fn new(special: &[&str], secret: &[&str]) -> NewWorld {
        let choices = Choices { width: 4200, height: 1200, seed: 11, evil: 1, game_mode: 0, special: special.iter().map(|s| s.to_string()).collect(), today: (6, 1) };
        let header = Header { name: "Näme".into(), seed_text: "11".into(), ..Default::default() };
        NewWorld { choices, secret: secret.iter().map(|s| s.to_string()).collect(), header, words: Default::default() }
    }

    /// The client's own reader takes the file (trs_world).
    fn read(file: &[u8]) -> trs_world::World {
        trs_world::wld::read(file, &|_| true).unwrap()
    }

    #[test]
    fn a_mod_changes_the_list_and_its_pass_is_in_the_world() {
        let watch = Arc::new(Watch::default());
        let file = create(&new(&[], &[]), watch.clone(), |g, l| {
            assert!(g.world_gen.crimson.get() && l.passes.len() == 106);
            l.passes.truncate(1);
            let run = |g: &Gen| {
                g.progress.text("Mods.Test.Building");
                let t = g.grid.at(100, 50);
                t.type_.set(56);
                tile::active_bool(g, t, true);
                t.wall.set(300);
            };
            assert!(l.insert_after("Terrain", Pass { name: "Test: \"tower\"".into(), weight: 1.0, enabled: true, run }));
        })
        .unwrap();
        assert_eq!((watch.now().0.as_str(), watch.now().2), ("Mods.Test.Building", 1.0));
        let w = read(&file);
        assert_eq!(w.name, "Näme");
        let (a, b) = (w.tile(100, 50), w.tile(100, 51));
        assert!(a.active() && a.tile_type == 56 && a.wall == 300 && b.tile_type != 56);
        assert_eq!(world_id_at_the_start(&file), wld::world_id(&file));
        assert!(String::from_utf8_lossy(&file).contains(r#"{"Name":"Test: \"tower\"","DurationMs":0,"#));
    }

    fn world_id_at_the_start(f: &[u8]) -> i32 {
        let at = i32::from_le_bytes(f[26..30].try_into().unwrap()) as usize + "_Näme_11".len() + 8 + 16;
        i32::from_le_bytes(f[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn a_stop_and_nonsense_make_no_world() {
        let watch = Arc::new(Watch::default());
        watch.stop.store(true, Relaxed);
        assert_eq!(create(&new(&[], &[]), watch, |_, _| ()), Err(Failure::Stopped));
        for (a, b) in [(&["Nothing"][..], &[][..]), (&[], &["nothing"])] {
            assert!(matches!(create(&new(a, b), Default::default(), |_, _| ()), Err(Failure::Broken(_))));
        }
        // A pass that breaks off like a C# exception ends alone; one that needs the running game ends the generation.
        let with = |run: crate::run::PassFn| {
            create(&new(&[], &[]), Default::default(), move |_, l| {
                l.passes.truncate(1);
                l.passes.push(Pass { name: "x".into(), weight: 1.0, enabled: true, run });
            })
        };
        assert!(with(|_| crate::rt::throw("oh")).is_ok());
        assert_eq!(with(|_| crate::rt::cut("Player.Hurt")), Err(Failure::Broken("x: not ported: Player.Hurt".into())));
    }

    #[test]
    fn the_seeds_decide_the_list() {
        let count = |special: &[&str], secret: &[&str]| {
            let n = new(special, secret);
            let g = start::start(&start::base(), &n.choices, |g| assert!(n.secret.iter().all(|s| enable_secret_seed(g, s))));
            let l = PassList::vanilla(&g);
            (l.find("Skyblock").is_some(), l.find("Jungle").is_some(), l.find("Dual Dungeons Dither Snake").is_some(), l.passes.iter().filter(|p| p.enabled).count())
        };
        assert_eq!(count(&[], &[]), (false, true, false, 106));
        assert_eq!(count(&["Skyblock"], &[]), (true, false, false, 106));
        assert_eq!(count(&[], &["dualDungeons"]), (false, true, true, 95));
    }
}
