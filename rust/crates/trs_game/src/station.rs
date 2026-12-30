//! Kind 0x9D, only when there is something: a crafting station was used, or the one used last is out of reach. The window itself is the client's
//! (`trs_client/src/station.rs`), and it only shows less for a station: whether something can be made is still asked here.

use crate::game::Game;
use crate::state::player;
use trs_worldgen::rt::Ref;

pub const KIND: u8 = 0x9d;

/// `NewCraftingUI.TileBasedRecipeFilter`.
#[derive(Clone, Debug, PartialEq)]
pub struct Station {
    pub tile: i32,
    /// `MapHelper.GetTileBaseOption`: which of the names of its kind.
    pub style: i32,
    /// `WaterSourceRecipeFilter`: a sink.
    pub water: bool,
    /// The stations it stands for, itself first (`CraftStationRecipeFilter.AcceptTileType`).
    pub stands_for: Vec<i32>,
}

pub fn used(g: &Game, x: i32, y: i32) -> Option<Station> {
    let t = g.grid.at(x, y);
    let tile = t.type_.get() as i32;
    let style = match tile {
        26 => t.frame_x.get() >= 54,
        133 => t.frame_x.get() >= 52,
        134 => t.frame_x.get() >= 28,
        _ => false,
    };
    let water = !g.recipe.tile_used_in_recipes.get().at(tile as usize).get();
    let (mut stands_for, mut at) = (vec![tile], 0);
    while let Some(&next) = stands_for.get(at) {
        let more = g.recipe.tile_counts_as.get().at(next as usize).get();
        if !more.is_null() {
            more.to_vec().into_iter().for_each(|m| if !stands_for.contains(&m) { stands_for.push(m) });
        }
        at += 1;
    }
    Some(Station { tile, style: style.into(), water, stands_for })
}

/// The station used last, until he has left it.
#[derive(Default)]
pub struct Followed(Option<i32>);

impl Followed {
    /// The frame of this tick, if there is something to say. `TileBasedRecipeFilter.CanRemainOpen`: as long as it is in reach.
    pub fn follow(&mut self, p: &Ref<player::Object>, used: Option<Station>) -> Option<Vec<u8>> {
        let near = |tile: i32| p.adj_tile.get().at(tile as usize).get();
        if let Some(s) = used {
            self.0 = Some(s.tile);
            return Some(frame(Some(&s)));
        }
        if self.0.is_some_and(near) || self.0.take().is_none() {
            return None;
        }
        Some(frame(None))
    }
}

fn frame(s: Option<&Station>) -> Vec<u8> {
    let mut b = vec![KIND, s.is_some_and(|s| s.water).into()];
    b.extend(s.map_or(-1, |s| s.tile).to_le_bytes());
    b.extend(s.map_or(0, |s| s.style).to_le_bytes());
    s.iter().flat_map(|s| &s.stands_for).for_each(|n| b.extend(n.to_le_bytes()));
    b
}
