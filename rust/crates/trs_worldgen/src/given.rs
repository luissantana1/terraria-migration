//! Questions the generator's code asks the running game, answered for a world that is being made. The translator's table `Given` names them.

use crate::generated::statics::Gen;
use crate::rt::{Ref, Str, Var};
use crate::vals::Rectangle;

/// `Main.ShouldShowInvisibleBlocksAndWalls`: whether the player at the screen sees echo-coated blocks (an accessory or the Echo Monolith). It
/// decides how a wall joins its neighbours on screen. Nobody is in the world yet, so the answer is no.
#[inline(always)]
pub fn show_invisible_blocks_and_walls() -> bool {
    false
}

/// `Dust.NewDust`, `Gore.NewGore`: during generation vanilla returns the spare entry at the end of the array and makes nothing.
pub const NO_DUST: i32 = 6000;
pub const NO_GORE: i32 = 600;
/// `Item.NewItem`: during generation vanilla returns 0 before it does anything.
pub const NO_ITEM: i32 = 0;

/// `Projectile.NewProjectile` (a trapped boulder that falls while the world is made): vanilla makes it, but it is gone when the finished world is
/// loaded. What counts is that making it draws no random numbers; the few kinds that do are not made by tiles.
pub fn new_projectile(kind: i32) -> i32 {
    match kind {
        206 | 221 | 249 | 335 | 358 | 406 | 729 | 976 | 977 | 1001 | 1045 => crate::rt::cut("Projectile.NewProjectile of a kind that draws random numbers"),
        _ => 1000,
    }
}

/// Someone who lives in the new world: what a world file keeps of an NPC. Where they stand is in `Gen::npc_boxes`.
#[derive(Default)]
pub struct Townsperson {
    pub kind: Var<i32>,
    pub given_name: Var<Str>,
    pub homeless: Var<bool>,
    pub home_tile_x: Var<i32>,
    pub home_tile_y: Var<i32>,
}

/// `NPC.NewNPC` for the people the generator places; returns the slot. Only the Old Man so far: he has no name and draws no random number.
pub fn new_npc(g: &Gen, x: i32, y: i32, kind: i32) -> i32 {
    let (w, h) = match kind {
        37 => (18, 40),
        _ => crate::rt::cut("NPC.NewNPC of another kind"),
    };
    // "For the worthy" draws before it looks whether the kind is one it swaps (a bunny, a demon).
    if g.main.get_good_world.get() {
        g.rand.next_i32(3);
    }
    let boxes = g.npc_boxes.get();
    let slot = g.townsfolk.count();
    g.npc.spawn_slot_protected.get().at(slot as usize).set(2);
    // `Bottom = (x, y)` in floats, written to the check as whole pixels.
    let (left, top) = (x as f32 - (w / 2) as f32, y as f32 - h as f32);
    boxes.at(slot as usize).set(Rectangle::new(left as i32, top as i32, w, h));
    let who = Townsperson { kind: Var::new(kind), given_name: Var::new(Str::new("")), ..Default::default() };
    g.townsfolk.add(Ref::new(who));
    slot
}

pub fn townsperson(g: &Gen, slot: i32) -> Ref<Townsperson> {
    g.townsfolk.get(slot)
}

/// `Collision.EmptyTile`: no tile there, and no NPC in the way (the starting townsfolk stand in the world while later passes build). Nobody plays yet.
pub fn empty_tile(g: &Gen, i: i32, j: i32, ignore_tiles: bool) -> bool {
    let r = Rectangle::new(i.wrapping_mul(16), j.wrapping_mul(16), 16, 16);
    if g.grid.at(i, j).s_tile_header.get() & 32 != 0 && !ignore_tiles {
        return false;
    }
    let npc = g.npc_boxes.get();
    !(0..npc.len() as usize).map(|k| npc.at(k).get()).any(|n| n.width > 0 && r.intersects_rectangle(n))
}

/// `TileEntity.TryGetAt`: the generator never makes a tile entity (the check compares vanilla's list after every pass: it stays empty).
#[inline(always)]
pub fn tile_entity_at(_x: i32, _y: i32) -> bool {
    false
}

/// The special seeds of `WorldGenerationOptions`, chosen in the menu or by the seed's text.
#[derive(Default)]
pub struct SpecialSeeds {
    pub drunk: Var<bool>,
    pub not_the_bees: Var<bool>,
    pub no_traps: Var<bool>,
    pub for_the_worthy: Var<bool>,
    pub anniversary: Var<bool>,
    pub dont_starve: Var<bool>,
    pub remix: Var<bool>,
    pub everything: Var<bool>,
    pub skyblock: Var<bool>,
}

impl SpecialSeeds {
    /// By the name of vanilla's class, `WorldSeedOption_<name>`. None: `Normal` or no such option.
    pub fn named(&self, name: &str) -> Option<&Var<bool>> {
        Some(match name {
            "Drunk" => &self.drunk,
            "NotTheBees" => &self.not_the_bees,
            "NoTraps" => &self.no_traps,
            "ForTheWorthy" => &self.for_the_worthy,
            "Anniversary" => &self.anniversary,
            "DontStarve" => &self.dont_starve,
            "Remix" => &self.remix,
            "Everything" => &self.everything,
            "Skyblock" => &self.skyblock,
            _ => return None,
        })
    }
}

/// `SecretSeed.Enable`: a secret seed by the name of vanilla's field (its text is only known scrambled). False: no such seed.
pub fn enable_secret_seed(g: &Gen, name: &str) -> bool {
    let s = &g.world_gen_secret_seed;
    let seed = match name {
        "actuallyNoTraps" => &s.actually_no_traps,
        "digExtraHoles" => &s.dig_extra_holes,
        "dualDungeons" => &s.dual_dungeons,
        "endlessChristmas" => &s.endless_christmas,
        "endlessHalloween" => &s.endless_halloween,
        "errorWorld" => &s.error_world,
        "extraFloatingIslands" => &s.extra_floating_islands,
        "extraLiquid" => &s.extra_liquid,
        "extraLivingTrees" => &s.extra_living_trees,
        "hallowOnTheSurface" => &s.hallow_on_the_surface,
        "halloweenGen" => &s.halloween_gen,
        "moreLightning" => &s.more_lightning,
        "noInfection" => &s.no_infection,
        "noLightning" => &s.no_lightning,
        "noSpiderCaves" => &s.no_spider_caves,
        "noSurface" => &s.no_surface,
        "pooEverywhere" => &s.poo_everywhere,
        "rainbowStuff" => &s.rainbow_stuff,
        "rainsForAYear" => &s.rains_for_a_year,
        "roundLandmasses" => &s.round_landmasses,
        "surfaceIsDesert" => &s.surface_is_desert,
        "surfaceIsInSpace" => &s.surface_is_in_space,
        "surfaceIsMushrooms" => &s.surface_is_mushrooms,
        "teamBasedSpawns" => &s.team_based_spawns,
        "vampirism" => &s.vampirism,
        "worldIsFrozen" => &s.world_is_frozen,
        "worldIsInfected" => &s.world_is_infected,
        _ => return false,
    };
    if !seed.get().enabled.get() {
        seed.get().enabled.set(true);
        s.active_secret_seed_count.set(s.active_secret_seed_count.get() + 1);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::start::{base, start, Choices};

    fn world(secret: &str) -> Gen {
        let c = Choices { width: 4200, height: 1200, seed: 5, evil: 0, game_mode: 0, special: vec![], today: (6, 1) };
        start(&base(), &c, |g| assert!(secret.is_empty() || enable_secret_seed(g, secret)))
    }

    #[test]
    fn the_old_man_stands_on_his_tile_and_takes_a_slot() {
        let g = world("");
        let before = g.rand.state();
        let slot = new_npc(&g, 1000, 640, 37);
        assert!(slot == 0 && g.rand.state() == before && g.npc.spawn_slot_protected.get().at(0).get() == 2);
        assert_eq!(g.npc_boxes.get().at(0).get(), Rectangle::new(991, 600, 18, 40));
        g.main.get_good_world.set(true);
        assert!(new_npc(&g, 0, 0, 37) == 1 && g.rand.state() != before);
        townsperson(&g, 0).home_tile_x.set(62);
        assert_eq!((townsperson(&g, 0).home_tile_x.get(), townsperson(&g, 1).home_tile_x.get()), (62, 0));
    }

    #[test]
    fn a_secret_seed_counts_once() {
        let g = world("dualDungeons");
        assert!(g.main.dual_dungeons_seed.get());
        assert!(enable_secret_seed(&g, "dualDungeons") && g.world_gen_secret_seed.active_secret_seed_count.get() == 1);
        assert!(!enable_secret_seed(&g, "no such seed") && !world("").main.dual_dungeons_seed.get());
    }
}
