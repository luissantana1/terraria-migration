//! One update of the world: `Main.DoUpdateInWorld_Inner`, phase by phase in vanilla's order. A phase without a body is not ported yet; `step` says
//! where plan 75 does it. The first 18 are `terraria_rs::sim::tick::HOST_PHASES`, whose last one is the block of ten behind them here.

use crate::game::Game;
use trs_worldgen::rt::{Rand, Ref, Str};

pub struct Phase {
    /// The statement in the C#, or the key of its `SwapRandom`.
    pub name: &'static str,
    /// The phase draws from a random stream of its own, kept by this name.
    pub own_random: bool,
    pub run: Option<fn(&Game)>,
    /// The sub-step of plan 75 that ports it.
    pub step: &'static str,
}

const fn own(name: &'static str, step: &'static str) -> Phase {
    Phase { name, own_random: true, run: None, step }
}
const fn plain(name: &'static str, step: &'static str) -> Phase {
    Phase { name, own_random: false, run: None, step }
}
const fn done(name: &'static str, run: fn(&Game)) -> Phase {
    Phase { name, own_random: false, run: Some(run), step: "15b-0" }
}

/// `DebugVisualizer`, the particles and the drawing of tiles and walls are the client's: on a server they do nothing.
fn nothing(_: &Game) {}

pub const PHASES: [Phase; 28] = [
    done("_gameUpdateCount++;", |g| g.main.game_update_count.set(g.main.game_update_count.get().wrapping_add(1))),
    done("WorldUpdateStepper.DrawnThisUpdate = false;", |g| g.world_update_stepper.drawn_this_update.set(false)),
    done("DebugVisualizer.PreWorldUpdate();", nothing),
    own("UpdateParticleSystems_World", "15b-9"),
    done("tileSolid[379] = false;", |g| g.main.tile_solid.get().at(379).set(false)),
    own("UpdatePlayers", "15b-8"),
    plain("NPC.RevengeManager.Update();", "15b-8"),
    own("SpawnNPCs", "15b-8"),
    own("UpdatePressurePlates", "15b-8"),
    own("UpdateNPCs", "15b-8"),
    own("UpdateGores", "15b-9"),
    own("UpdateProjectiles", "15b-8"),
    own("UpdateItems", "15b-8"),
    own("UpdateDust", "15b-9"),
    own("UpdateLeashedEntities", "15b-8"),
    own("UpdateFloatingText", "15b-9"),
    own("UpdateTime", "15b-8"),
    done("tileSolid[379] = true;", |g| g.main.tile_solid.get().at(379).set(true)),
    // if (!gameMenu || netMode == 2), always so here:
    own("UpdateWorldGen", "15b-4"),
    own("UpdateServerOrClient", "15b-9"),
    plain("Chest.UpdateChestFrames();", "15b-9"),
    plain("_ambientWindSys.Update();", "15b-9"),
    plain("TilesRenderer.Update();", "15b-9"),
    plain("WallsRenderer.Update();", "15b-9"),
    plain("UpdateCameraPan();", "15b-9"),
    plain("UpdateCameraLerp();", "15b-9"),
    plain("SceneState.Update(SceneMetrics);", "15b-5"),
    // if (netMode == 1): never.
    done("Ping.Update();", nothing),
];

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

    /// One update of the world. `each` is told every phase before it runs.
    pub fn tick(&self, mut each: impl FnMut(&Phase)) {
        for p in &PHASES {
            each(p);
            let run = || p.run.into_iter().for_each(|run| run(self));
            if p.own_random {
                self.swap_random(p.name, run);
            } else {
                run();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_worldgen::rt::{Arr, Map};

    #[test]
    fn the_order_is_the_one_the_host_checks_against_vanilla() {
        let host = terraria_rs::sim::tick::HOST_PHASES;
        assert_eq!(PHASES[..18].iter().map(|p| p.name).collect::<Vec<_>>(), host[..18]);
        assert_eq!(host[18], "if (!gameMenu || netMode == 2)");
    }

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

        let mut seen = 0;
        g.tick(|p| {
            seen += 1;
            if p.name == "UpdateNPCs" {
                assert!(!g.main.tile_solid.get().at(379).get());
            }
        });
        assert_eq!((seen, g.main.game_update_count.get(), g.main.tile_solid.get().at(379).get()), (28, 1, true));
    }
}
