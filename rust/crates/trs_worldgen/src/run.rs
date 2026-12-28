//! The pass list and its runner (`WorldGenerator`): named passes in order, each with its own fresh random stream.

use crate::generated::statics::Gen;
use crate::rt::{Exception, NotPorted};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub type PassFn = fn(&Gen);

#[derive(Clone)]
pub struct Pass {
    pub name: String,
    /// The pass's share of the progress bar.
    pub weight: f64,
    pub enabled: bool,
    pub run: PassFn,
}

/// The passes of one generation. A mod can insert, replace, disable or remove passes by name before the run (PLATFORM_ARCHITECTURE.md §10).
#[derive(Clone, Default)]
pub struct PassList {
    pub passes: Vec<Pass>,
}

/// The names of all of vanilla's passes.
pub fn pass_names() -> impl Iterator<Item = &'static str> {
    include_str!("../data/passes.txt").lines().skip(1).filter_map(|l| l.split_once('\t')).map(|l| l.1)
}

impl PassList {
    /// `WorldGen.AddPasses` and `DisablePassesForSpecialSeeds`: vanilla's passes for a started world (the seeds are known after `Reset`).
    pub fn vanilla(g: &Gen) -> PassList {
        let (sky, dual) = (g.world_gen.skyblock_world_gen.get(), g.world_gen_secret_seed.dual_dungeons.get().enabled.get());
        let rows = include_str!("../data/passes.txt").lines().skip(1).map(|l| l.split_once('\t').unwrap());
        let there = |name: &str| match name {
            "Skyblock" => sky,
            "Jungle" => !sky,
            "Dual Dungeons Dither Snake" => dual && !sky,
            _ => true,
        };
        // A dungeon of all biomes takes the place of these.
        const NOT_DUAL: [&str; 12] = [
            "Generate Ice Biome", "Jungle", "Full Desert", "Corruption", "Shimmer", "Jungle Temple", "Hives", "Jungle Chests", "Jungle Chests Placement", "Temple", "Larva", "Lihzahrd Altars",
        ];
        let pass = |(weight, name): (&str, &str)| Pass {
            name: name.into(),
            weight: weight.parse().unwrap(),
            enabled: !dual || !NOT_DUAL.contains(&name),
            run: crate::generated::passes::native(name).unwrap_or_else(|| panic!("no pass {name}")),
        };
        PassList { passes: rows.filter(|r| there(r.1)).map(pass).collect() }
    }
    pub fn find(&self, name: &str) -> Option<usize> {
        self.passes.iter().position(|p| p.name == name)
    }
    pub fn insert_before(&mut self, name: &str, pass: Pass) -> bool {
        self.find(name).map(|i| self.passes.insert(i, pass)).is_some()
    }
    pub fn insert_after(&mut self, name: &str, pass: Pass) -> bool {
        self.find(name).map(|i| self.passes.insert(i + 1, pass)).is_some()
    }
    pub fn remove(&mut self, name: &str) -> Option<Pass> {
        self.find(name).map(|i| self.passes.remove(i))
    }
}

/// `GenPassResult`.
#[derive(Clone, Debug)]
pub struct PassResult {
    pub name: String,
    /// The random stream's next value after the pass: vanilla's own fingerprint of it. None: the pass was disabled.
    pub rand_next: Option<i32>,
    pub millis: f64,
    /// The exception that ended the pass early. Vanilla reports it and goes on with the next pass, and so does this.
    pub error: Option<String>,
    /// The pass reached code of the running game, which the generator does not have. Always a gap in the port.
    pub not_ported: Option<&'static str>,
}

/// What an unwinding call reported.
pub fn message(e: &(dyn std::any::Any + Send)) -> String {
    if let Some(e) = e.downcast_ref::<Exception>() {
        return e.0.clone();
    }
    if let Some(e) = e.downcast_ref::<NotPorted>() {
        return format!("not ported: {}", e.0);
    }
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

pub fn run_pass(g: &Gen, pass: &Pass, seed: i32) -> PassResult {
    let mut r = PassResult { name: pass.name.clone(), rand_next: None, millis: 0.0, error: None, not_ported: None };
    if !pass.enabled {
        return r;
    }
    let t = std::time::Instant::now();
    g.rand.reseed(seed);
    g.progress.start(pass.weight);
    if let Err(e) = catch_unwind(AssertUnwindSafe(|| (pass.run)(g))) {
        r.not_ported = e.downcast_ref::<NotPorted>().map(|e| e.0);
        r.error = Some(message(&*e));
    }
    g.progress.end();
    r.millis = t.elapsed().as_secs_f64() * 1e3;
    r.rand_next = Some(g.rand.next());
    r
}

/// Runs the whole list. `stop` is asked before every pass; true ends the run early.
pub fn run(g: &Gen, list: &PassList, seed: i32, mut stop: impl FnMut(&PassResult) -> bool) -> Vec<PassResult> {
    g.progress.total.set(list.passes.iter().filter(|p| p.enabled).map(|p| p.weight).sum());
    let mut out = Vec::new();
    for p in &list.passes {
        let r = run_pass(g, p, seed);
        let end = stop(&r);
        out.push(r);
        if end {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(name: &str, run: PassFn) -> Pass {
        Pass { name: name.into(), weight: 1.0, enabled: true, run }
    }

    #[test]
    fn every_pass_gets_a_fresh_stream_and_errors_do_not_stop_the_run() {
        let g = Gen::new(20, 10);
        let mut l = PassList::default();
        l.passes.push(pass("a", |g| {
            g.rand.next();
        }));
        l.passes.push(pass("b", |g| {
            g.grid.at(-1, 0);
        }));
        assert!(l.insert_before("b", pass("c", |g| {
            g.rand.next();
        })));
        assert!(l.insert_after("c", Pass { enabled: false, ..pass("d", |_| ()) }));
        assert!(!l.insert_after("nothing", pass("e", |_| ())));
        let r = run(&g, &l, 5, |_| false);
        assert_eq!(r.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["a", "c", "d", "b"]);
        assert_eq!(r[0].rand_next, r[1].rand_next);
        assert_eq!(r[2].rand_next, None);
        assert_eq!(r[3].rand_next, Some(terraria_rs::unified_random::UnifiedRandom::new(5).next()));
        assert!(r[3].error.as_deref().unwrap().contains("tile -1, 0"));
        assert!(l.remove("a").is_some() && l.find("a").is_none());
    }
}
