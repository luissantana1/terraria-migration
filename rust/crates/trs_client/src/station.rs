//! Kind 0x9D (written by `trs_game/src/station.rs`): a crafting station was used, or the one used last is out of reach. The recipes shown while the
//! crafting window belongs to a station (`NewCraftingUI.TileBasedRecipeFilter`).

use terraria_rs::item::recipe::RecipeEntry;
use terraria_rs::item::recipe_table::{RECIPE_NEED_HONEY, RECIPE_NEED_LAVA, RECIPE_NEED_SHIMMER, RECIPE_NEED_WATER};

pub const STATION_KIND: u8 = 0x9d;

#[derive(Clone, Debug, PartialEq)]
pub struct Station {
    pub tile: i32,
    /// Which of the names of its kind.
    pub style: i32,
    /// A sink: what needs water.
    pub water: bool,
    /// The stations it stands for, itself among them.
    pub stands_for: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StationNews {
    Used(Station),
    OutOfReach,
}

impl Station {
    /// `RecipeFilter.Matches`.
    pub fn same(&self, other: &Station) -> bool {
        (self.tile, self.style) == (other.tile, other.style)
    }

    /// `RecipeFilter.Accepts`: what is made at it, and what needs nothing (`Recipe.DoesNotNeedTileOrLiquid`).
    pub fn accepts(&self, r: &RecipeEntry) -> bool {
        let liquids = RECIPE_NEED_HONEY | RECIPE_NEED_WATER | RECIPE_NEED_LAVA | RECIPE_NEED_SHIMMER;
        if r.station < 0 && r.flags & liquids == 0 {
            return true;
        }
        if self.water { r.flags & RECIPE_NEED_WATER != 0 } else { self.stands_for.contains(&r.station) }
    }
}

pub fn decode(b: &[u8]) -> Result<StationNews, String> {
    let bad = || "not a frame of kind 0x9D".to_string();
    let (head, rows) = b.split_at_checked(10).ok_or_else(bad)?;
    if head[0] != STATION_KIND || rows.len() % 4 != 0 {
        return Err(bad());
    }
    let int = |b: &[u8]| i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let tile = int(&head[2..6]);
    if tile < 0 {
        return Ok(StationNews::OutOfReach);
    }
    Ok(StationNews::Used(Station { tile, style: int(&head[6..10]), water: head[1] != 0, stands_for: rows.chunks_exact(4).map(int).collect() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_is_read_and_says_what_is_made_at_it() {
        let mut b = vec![STATION_KIND, 0];
        [77i32, 0, 77, 17].iter().for_each(|n| b.extend(n.to_le_bytes()));
        let Ok(StationNews::Used(hellforge)) = decode(&b) else { panic!("a station") };
        assert_eq!(hellforge, Station { tile: 77, style: 0, water: false, stands_for: vec![77, 17] });
        let recipe = |station: i32, flags: u16| RecipeEntry { result: (1, 1), ingredients: vec![], groups: vec![], station, flags, shimmer: vec![] };
        assert!(hellforge.accepts(&recipe(17, 0)) && hellforge.accepts(&recipe(-1, 0)));
        assert!(!hellforge.accepts(&recipe(16, 0)) && !hellforge.accepts(&recipe(-1, RECIPE_NEED_WATER)));
        let sink = Station { tile: 172, style: 0, water: true, stands_for: vec![172] };
        assert!(sink.accepts(&recipe(-1, RECIPE_NEED_WATER)) && !sink.accepts(&recipe(17, 0)));
        b.truncate(9);
        assert!(decode(&b).is_err());
        let mut gone = vec![STATION_KIND, 0];
        [-1i32, 0].iter().for_each(|n| gone.extend(n.to_le_bytes()));
        assert_eq!(decode(&gone), Ok(StationNews::OutOfReach));
    }
}
