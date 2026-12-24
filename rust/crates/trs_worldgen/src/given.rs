//! Questions the generator's code asks the running game, answered for a world that is being made. The translator's table `Given` names them.

use crate::generated::statics::Gen;
use crate::rt::Var;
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
