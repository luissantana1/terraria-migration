//! The state of the running game. Everything is C#'s: static fields by class (`state/`), objects behind shared references, the tiles in one grid.
//!
//! Like the generator's state it is always shared and never `&mut` (trs_worldgen's rt.rs says why), and it belongs to one thread. The native gameplay
//! modules work on plain records; the host copies an object into its record and back around them, as the C# host does today.

use crate::state::statics::Statics;
use std::ops::Deref;
use trs_worldgen::check::{Checker, Loader};
use trs_worldgen::dump::State;
use trs_worldgen::tile::Grid;

pub struct Game {
    pub grid: Grid,
    pub statics: Statics,
    /// What step 13 will tell other players.
    pub sync: crate::sync::SyncEvents,
    /// Sounds, dust and the like, for the client that draws them.
    pub effects: crate::given::Effects,
    /// Tiles that are not in the world (`new Tile()`).
    pub loose: trs_worldgen::tile::LooseTiles,
}

impl Deref for Game {
    type Target = Statics;
    fn deref(&self) -> &Statics {
        &self.statics
    }
}

impl Game {
    /// `Main.rand`, which `WorldGen.genRand` also is.
    pub fn rand(&self) -> trs_worldgen::rt::Ref<trs_worldgen::rt::Rand> {
        self.statics.main.rand.get()
    }

    /// An empty world; every static field is zero or null.
    pub fn new(width: i32, height: i32) -> Game {
        Game { grid: Grid::new(width, height), statics: Statics::default(), sync: Default::default(), effects: Default::default(), loose: Default::default() }
    }

    /// The state the C# host wrote.
    pub fn load(s: &State) -> Game {
        let g = Game::new(s.width, s.height);
        for x in 0..s.width {
            let from = &s.tiles[(x * s.height) as usize..][..s.height as usize];
            g.grid.column(x).iter().zip(from).for_each(|(t, v)| trs_worldgen::tile::TileRef::new(t).set_data(*v));
        }
        let mut l = Loader::new(s);
        g.statics.visit(&mut |name, field| {
            if let Some(v) = s.static_field(name) {
                field.load(&v, &mut l);
            }
        });
        // The state file leaves the slots closed where nobody plays. Vanilla has a player there who is not active.
        let players = g.main.player.get();
        let cracks = (g.hit_tile.rand.get(), g.hit_tile.last_crack.get());
        for i in (0..if players.is_null() { 0 } else { players.len() }).filter(|i| players.at(*i as usize).get().is_null()) {
            let p = crate::state::player::new(&g);
            p.who_am_i.set(i);
            players.at(i as usize).set(p);
        }
        g.hit_tile.rand.set(cracks.0);
        g.hit_tile.last_crack.set(cracks.1);
        g
    }

    /// Where this state differs from the one the C# host wrote.
    pub fn differences(&self, s: &State) -> Vec<String> {
        self.compare(s).0
    }

    /// The differences, and the fields of the host's objects that the native classes do not have.
    pub fn compare(&self, s: &State) -> (Vec<String>, Vec<String>) {
        let mut c = Checker::new(s);
        self.statics.visit(&mut |name, field| match s.static_field(name) {
            Some(v) => field.check(&v, &mut c, name),
            None => c.differ(name, "a field", "not in the state file"),
        });
        let left: std::collections::HashSet<&str> = LEFT_OUT.lines().filter_map(|l| l.split('\t').next()).collect();
        let mut missing = Vec::new();
        let all = s.classes();
        for (class, known) in c.compared() {
            missing.extend(all[class].iter().filter(|f| !known.contains(*f)).map(|f| format!("{class}.{f}")).filter(|f| !left.contains(f.as_str())));
        }
        missing.sort();
        let mut d = c.differences;
        trs_worldgen::check::check_tiles(&self.grid, s, &mut d);
        (d, missing)
    }
}

/// The fields of vanilla the state leaves out, with the reason: tables behind interfaces, delegates, locks, drawing (written by the translator).
pub const LEFT_OUT: &str = include_str!("state/left_out.txt");
