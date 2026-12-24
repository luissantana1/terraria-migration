//! Starts a world: the state before the first pass, without a running game. Vanilla's `clearWorld` leaves the same state for every world of a size;
//! that state, with the content tables, is one file (`base.bin`, made from `cleared.bin` by `worldgen_check --write-base`). The rest is `Reset`,
//! which is translated.

use crate::check::Loader;
use crate::dump::{Object, State, Value};
use crate::generated::{statics::Gen, world_gen};
use std::collections::{BTreeMap, BTreeSet};

/// What the player chooses, and the day.
#[derive(Clone, Debug)]
pub struct Choices {
    pub width: i32,
    pub height: i32,
    pub seed: i32,
    /// `WorldGenParam_Evil`: -1 random, 0 corruption, 1 crimson.
    pub evil: i32,
    /// `Main.GameMode`: 0 classic, 1 expert, 2 master, 3 journey.
    pub game_mode: i32,
    /// Special seeds by the name of vanilla's class without `WorldSeedOption_`.
    pub special: Vec<String>,
    /// Month and day.
    pub today: (i32, i32),
}

/// The base state file, deflated.
static BASE: &[u8] = include_bytes!("../data/base.bin");

pub fn base() -> State {
    let mut data = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(BASE), &mut data).expect("base.bin");
    State::from_bytes(&data)
}

/// The state before the first pass. `secret` runs after the world is cleared and before `Reset`: there the secret seeds are switched on.
pub fn start(base: &State, c: &Choices, secret: impl FnOnce(&Gen)) -> Gen {
    let g = Gen::new(c.width, c.height);
    let mut l = Loader::new(base);
    g.visit(&mut |n, var| var.load(&base.static_field(n).unwrap_or_else(|| panic!("base.bin has no {n}: write it again")), &mut l));
    g.main.max_tiles_x.set(c.width);
    g.main.max_tiles_y.set(c.height);
    g.world_gen.world_gen_param_evil.set(c.evil);
    g.game_mode.set(c.game_mode);
    g.seed.set(c.seed);
    g.today.set(c.today);
    for s in &c.special {
        g.special.named(s).unwrap_or_else(|| panic!("no special seed {s}")).set(true);
    }
    secret(&g);
    world_gen::reset(&g);
    g
}

/// The part of a state that a [`Gen`] uses, as the bytes of a state file without tiles.
pub fn write_base(s: &State) -> Vec<u8> {
    let mut names = BTreeSet::new();
    Gen::new(1, 1).visit(&mut |n, _| drop(names.insert(n.to_string())));
    let (mut objects, mut todo) = (BTreeMap::new(), Vec::new());
    let ids = |v: &Value, todo: &mut Vec<i32>| each_id(v, &mut |i| todo.push(i));
    names.iter().for_each(|n| ids(&s.static_field(n).unwrap_or_else(|| panic!("the state has no {n}")), &mut todo));
    while let Some(id) = todo.pop() {
        if objects.contains_key(&id) {
            continue;
        }
        objects.insert(id, s.object_bytes(id));
        match &*s.object(id) {
            Object::Class(_, f) => f.iter().for_each(|(_, v)| ids(v, &mut todo)),
            Object::Array(_, l) | Object::List(l) | Object::Set(l) | Object::Queue(l) => l.iter().for_each(|v| ids(v, &mut todo)),
            Object::Map(l) => l.iter().for_each(|(k, v)| {
                ids(k, &mut todo);
                ids(v, &mut todo)
            }),
        }
    }
    let mut out = b"TRSWGEN1".to_vec();
    let int = |out: &mut Vec<u8>, n: usize| out.extend((n as i32).to_le_bytes());
    int(&mut out, 4);
    out.extend(b"base");
    int(&mut out, names.len());
    for n in &names {
        let b = s.static_bytes(n);
        int(&mut out, n.len());
        out.extend(n.as_bytes());
        int(&mut out, b.len());
        out.extend(b);
    }
    int(&mut out, objects.len());
    for (id, b) in &objects {
        int(&mut out, *id as usize);
        int(&mut out, b.len());
        out.extend(*b);
    }
    // No columns: width, height, count.
    (0..3).for_each(|_| int(&mut out, 0));
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    std::io::Write::write_all(&mut z, &out).unwrap();
    z.finish().unwrap()
}

fn each_id(v: &Value, f: &mut dyn FnMut(i32)) {
    match v {
        Value::Object(id) => f(*id),
        Value::Struct(l) => l.iter().for_each(|(_, v)| each_id(v, f)),
        _ => (),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices() -> Choices {
        Choices { width: 4200, height: 1200, seed: 1234567, evil: -1, game_mode: 0, special: vec![], today: (6, 1) }
    }

    #[test]
    fn the_choices_and_the_day_reach_the_world() {
        let b = base();
        let g = start(&b, &choices(), |_| ());
        assert!(!g.main.halloween.get() && !g.main.drunk_world.get() && g.main.max_tiles_x.get() == 4200);
        let c = Choices { evil: 1, special: vec!["Drunk".into()], today: (10, 31), ..choices() };
        let h = start(&b, &c, |_| ());
        assert!(h.main.halloween.get() && h.main.drunk_world.get() && h.world_gen.crimson.get());
        let h = start(&b, &Choices { evil: 0, ..c }, |_| ());
        assert!(!h.world_gen.crimson.get());
    }

    #[test]
    fn the_same_choices_give_the_same_world_and_worlds_share_nothing() {
        let b = base();
        let (g, h) = (start(&b, &choices(), |_| ()), start(&b, &choices(), |_| ()));
        assert_eq!((g.world_id.get(), g.gen_vars.jungle_origin_x.get()), (h.world_id.get(), h.gen_vars.jungle_origin_x.get()));
        g.main.tile_solid.get().at(0).set(false);
        assert!(h.main.tile_solid.get().at(0).get() && start(&b, &choices(), |_| ()).main.tile_solid.get().at(0).get());
        assert_eq!(g.rand.next(), h.rand.next());
        let o = start(&b, &Choices { seed: 1, ..choices() }, |_| ());
        assert_ne!(o.world_id.get(), h.world_id.get());
    }

    #[test]
    #[should_panic(expected = "no special seed Nothing")]
    fn an_unknown_special_seed_is_refused() {
        start(&base(), &Choices { special: vec!["Nothing".into()], ..choices() }, |_| ());
    }

    #[test]
    fn the_base_file_is_whole() {
        // Written again from itself, it is the same file: nothing in it is unused, nothing it needs is missing.
        assert_eq!(write_base(&base()), BASE);
    }
}
