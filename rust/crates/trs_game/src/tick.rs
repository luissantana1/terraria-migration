//! `Main.SwapRandom`: each phase of `Main.DoUpdateInWorld_Inner` draws from a random stream of its own.

use crate::game::Game;
use trs_worldgen::rt::{Rand, Ref, Str};

/// `Main.RandomSwap`: puts the stream before back.
pub struct Swapped<'a> {
    g: &'a Game,
    before: Ref<Rand>,
}

impl Drop for Swapped<'_> {
    fn drop(&mut self) {
        self.g.main.rand.set(self.before.clone());
    }
}

impl Game {
    /// `using (SwapRandom(key))`: `Main.rand` is the stream of that name while `f` runs; a new one starts from the world's seed.
    pub fn swap_random(&self, key: &str, f: impl FnOnce()) {
        let _swapped = self.swapped(&Str::new(key));
        f();
    }

    /// The same until the guard goes out of scope.
    pub fn swapped(&self, key: &Str) -> Swapped<'_> {
        let streams = self.main.rngs.get();
        if !streams.contains_key(&key) {
            let seed = self.main.active_world_file_data.get().world_file_data_seed.get();
            streams.set(key.clone(), Ref::new(Rand::new(seed)));
        }
        self.swapped_for(streams.get(key))
    }

    pub fn swapped_for(&self, stream: Ref<Rand>) -> Swapped<'_> {
        let before = self.main.rand.get();
        self.main.rand.set(stream);
        Swapped { g: self, before }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_worldgen::rt::{Arr, Map};

    #[test]
    fn a_phase_draws_from_its_own_stream() {
        let g = Game::new(1, 1);
        g.main.rngs.set(Map::new());
        g.main.rand.set(Ref::new(Rand::new(5)));
        g.main.tile_solid.set(Arr::from_vec(vec![true; 400]));
        let w = Ref::new(crate::state::file_data::Object::default());
        w.world_file_data_seed.set(1234);
        g.main.active_world_file_data.set(w);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            g.swap_random("A", || drawn.push(g.main.rand.get().next()));
        }
        let (a, m) = (Rand::new(1234), Rand::new(5));
        assert_eq!(drawn, [a.next(), a.next()], "the stream goes on from tick to tick");
        assert_eq!(g.main.rand.get().next(), m.next(), "the main stream is untouched");
    }
}
