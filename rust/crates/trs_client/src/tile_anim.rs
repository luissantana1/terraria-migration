//! `Main.AnimateTiles`, `AnimateTiles_CritterCages`, `AnimateTiles_WeatherVane` and `DoUpdate_AnimateWalls` for the window (plan 80, V-1): the frames of the
//! tiles that move by themselves, the animals in their cages and the weather vane. The translated code runs on a small state of its own, with its
//! own random stream: the game's is never touched.

use std::collections::HashMap;

use trs_game::game::Game;
use trs_game::state::main as m;
use trs_world::draw::tile_data::Cage;
use trs_world::draw::DrawEnv;
use trs_worldgen::rt::{Rand, Ref};

const SEED: i32 = 490;
/// The weather vane.
const VANE: usize = 490;

fn vals(a: &trs_worldgen::rt::Arr<i32>) -> impl Iterator<Item = i32> + '_ {
    (0..a.len() as usize).map(|i| a.at(i).get())
}

pub struct TileAnim(Game);

impl Default for TileAnim {
    fn default() -> Self {
        let g = Game::start("");
        g.main.rand.set(Ref::new(Rand::new(SEED)));
        Self(g)
    }
}

impl TileAnim {
    /// One tick, in the order of `DoUpdate`.
    pub fn tick(&mut self, wind: f32) {
        let g = &self.0;
        g.main.wind_speed_current.set(wind);
        // Vanilla sets it when a cage was drawn; the animals nobody sees may as well move.
        g.main.critter_cage.set(true);
        m::do_update_animate_walls(g);
        m::animate_tiles(g);
    }

    /// Hands the frames to the draws.
    pub fn show(&self, env: &mut DrawEnv) {
        let g = &self.0.main;
        let put = |to: &mut HashMap<u16, i32>, from: &trs_worldgen::rt::Arr<i32>| {
            for (i, v) in vals(from).enumerate() {
                if v != 0 || to.contains_key(&(i as u16)) {
                    to.insert(i as u16, v);
                }
            }
        };
        put(&mut env.tile_frame, &g.tile_frame.get());
        put(&mut env.tile_frame_counter, &g.tile_frame_counter.get());
        let walls = g.wall_frame.get();
        for i in 0..walls.len() as usize {
            env.wall_frame.insert(i as u16, walls.at(i).get() as i32);
        }
        env.anim.weather_vane_bobframe = g.weather_vane_bobframe.get();
        let cages = &mut env.anim.cage_frames;
        for (cage, frames) in [
            (Cage::Bunny, &g.bunny_cage_frame),
            (Cage::Turtle, &g.turtle_cage_frame),
            (Cage::Owl, &g.owl_cage_frame),
            (Cage::Squirrel, &g.squirrel_cage_frame),
            (Cage::Mallard, &g.mallard_cage_frame),
            (Cage::Duck, &g.duck_cage_frame),
            (Cage::Grebe, &g.grebe_cage_frame),
            (Cage::Seagull, &g.seagull_cage_frame),
            (Cage::Bird, &g.bird_cage_frame),
            (Cage::BlueBird, &g.blue_bird_cage_frame),
            (Cage::RedBird, &g.red_bird_cage_frame),
            (Cage::Macaw, &g.macaw_cage_frame),
            (Cage::Penguin, &g.penguin_cage_frame),
            (Cage::Seahorse, &g.seahorse_cage_frame),
            (Cage::Pufferfish, &g.pufferfish_cage_frame),
            (Cage::Snail, &g.snail_cage_frame),
            (Cage::Snail2, &g.snail2_cage_frame),
            (Cage::Frog, &g.frog_cage_frame),
            (Cage::Grasshopper, &g.grasshopper_cage_frame),
            (Cage::Mouse, &g.mouse_cage_frame),
            (Cage::Worm, &g.worm_cage_frame),
            (Cage::Maggot, &g.maggot_cage_frame),
            (Cage::Rat, &g.rat_cage_frame),
            (Cage::Ladybug, &g.ladybug_cage_frame),
            (Cage::WaterStrider, &g.water_strider_cage_frame),
            (Cage::FishBowl, &g.fish_bowl_frame),
            (Cage::LavaFishBowl, &g.lava_fish_bowl_frame),
            (Cage::FairyJar, &g.fairy_jar_frame),
        ] {
            for (i, v) in vals(&frames.get()).enumerate() {
                cages.insert((cage, 0, i as i32), v);
            }
        }
        for (cage, frames) in [
            (Cage::Scorpion, &g.scorpion_cage_frame),
            (Cage::Slug, &g.slug_cage_frame),
            (Cage::Butterfly, &g.butterfly_cage_frame),
            (Cage::DragonflyJar, &g.dragonfly_jar_frame),
            (Cage::Jellyfish, &g.jellyfish_cage_frame),
        ] {
            let all = frames.get();
            for row in 0..all.get_length(0) {
                for i in 0..all.get_length(1) {
                    cages.insert((cage, row, i), all.at(row, i).get());
                }
            }
        }
    }

    pub fn vane_frame(&self) -> i32 {
        self.0.main.tile_frame.get().at(VANE).get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Main.cs 19531: tile 12 (the life crystal) goes to its next frame on every sixth tick, of ten.
    #[test]
    fn the_life_crystal_takes_a_step_every_six_ticks() {
        let mut a = TileAnim::default();
        let mut env = DrawEnv::default();
        let mut seen = Vec::new();
        for _ in 0..66 {
            a.tick(0.0);
            a.show(&mut env);
            seen.push(env.tile_frame.get(&12).copied().unwrap_or(0));
        }
        assert_eq!((seen[4], seen[5], seen[11], seen[53], seen[59], seen[65]), (0, 1, 2, 9, 0, 1));
        assert!(env.anim.cage_frames.len() > 28 * 20);
    }

    #[test]
    fn the_weather_vane_turns_with_the_wind() {
        let mut a = TileAnim::default();
        (0..60).for_each(|_| a.tick(0.5));
        assert_ne!(a.vane_frame(), 0);
    }
}
