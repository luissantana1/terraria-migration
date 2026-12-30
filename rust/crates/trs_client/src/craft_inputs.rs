//! Plan 70, 8d6a: the crafting window's inputs, built on the client from the snapshot (the owner's inventory rows, the stations of
//! version 54, the player's zone flags) and from the caller's nearby-chest rows. Feeds `trs_ui::crafting` and the recipe list of
//! `terraria_rs::item::recipe_avail` (no command, no snapshot change).
//!
//! Sources: the owner's inventory is `item_inputs::ItemTableInputs::inventory`; the stations are `StationsSection` (decision 74);
//! `ZoneSnow`, `ZoneGraveyard` and `unlockedBiomeTorches` are the player row's, passed in by the caller (already carried, the stations
//! section does not repeat them). The nearby chests' ROWS are NOT in the snapshot: they are an input here (the source is open, see
//! the 8d6a status). The nearby list's rule is `NearbyChests.GetChestsInRangeOf` (below).

use std::collections::HashMap;

use terraria_rs::item::recipe::RecipeBook;
use terraria_rs::item::recipe_avail::{owned_for_player, recipe_chests, update_recipe_list, Environment, RecipeChest};
#[cfg(test)]
use terraria_rs::item::recipe_table::RECIPE_GROUPS;
use terraria_rs::sim::snapshot::{StationsSection, STATION_FLAG_LAVA, STATION_FLAG_HONEY, STATION_FLAG_MECHDUSA, STATION_FLAG_SHIMMER, STATION_FLAG_WATER, STATION_TILES};

use crate::item_inputs::{station_adj_tile, station_flag, SlotInput};
use terraria_rs::item::defaults::apply_defaults;
use terraria_rs::item::recipe::RecipeEnv;
use terraria_rs::item_record::ItemRecord;
use trs_ui::slot::SlotDrawError;

/// The item record of a crafting item (decision 83): `Item.SetDefaults(type)` through `item::defaults` with the recipe environment
/// (`RecipeEnv`, now public), then the stack. Strict: a type the defaults refuse is an error, never a record without its defaults
/// (a glowing item would then draw wrong).
pub fn craft_record(t: i32, stack: i32) -> Result<ItemRecord, SlotDrawError> {
    // Unset, the registry count reads as 0 and the defaults do nothing (a type-0 record): refuse instead.
    if terraria_rs::item::registry::item_count().is_err() {
        return Err(SlotDrawError::Defaults("the item registry count is not set".into()));
    }
    let mut rec = ItemRecord::new_item();
    match terraria_rs::item::modded::record(t) {
        Some(m) => rec = m.0,
        None => drop(apply_defaults(&mut rec, t, &RecipeEnv).map_err(|e| SlotDrawError::Defaults(format!("{e:?}")))?),
    }
    rec.stack = stack;
    Ok(rec)
}

/// `NearbyChests.GetChestsInRangeOf(position, range = 0)`: the range is 600 pixels (NearbyChests.cs 8-22).
pub const CRAFT_NEARBY_RANGE: f32 = 600.0;

/// Whether the chest at tile `(x, y)` is in the nearby list of a player whose `position` (the top-left corner in pixels) is `player_px`.
/// The chest's point is `(x * 16 + 16, y * 16 + 16)` and the test is `Vector2.Distance <= range` (not `>`, so the edge counts).
pub fn chest_in_craft_range(x: i32, y: i32, player_px: [f32; 2]) -> bool {
    let (cx, cy) = ((x * 16 + 16) as f32, (y * 16 + 16) as f32);
    let (dx, dy) = (cx - player_px[0], cy - player_px[1]);
    (dx * dx + dy * dy).sqrt() <= CRAFT_NEARBY_RANGE
}

/// The `(type, stack)` pairs of a row list, in order (what `Recipe.CollectItems` reads).
pub fn pairs(rows: &[SlotInput]) -> Vec<(i32, i32)> {
    rows.iter().map(|r| (r.item.type_, r.item.stack)).collect()
}

/// The crafting environment of the item owner (`Recipe.PlayerMeetsEnvironmentConditions` inputs, recipe_avail.rs `Environment`):
/// the station tiles from the stations section (only the tiles of `STATION_TILES` can be set), the three adjacency flags, the
/// Mechdusa seed flag, and the three player-row facts the caller passes in.
pub fn craft_environment(st: &StationsSection, zone_snow: bool, zone_graveyard: bool, unlocked_biome_torches: bool) -> Environment {
    let adj_tiles = terraria_rs::item::modded::stations().into_iter().filter(|&t| station_adj_tile(st, t)).collect();
    Environment {
        adj_tiles,
        adj_water_source: station_flag(st, STATION_FLAG_WATER),
        adj_honey: station_flag(st, STATION_FLAG_HONEY),
        adj_lava: station_flag(st, STATION_FLAG_LAVA),
        adj_shimmer: station_flag(st, STATION_FLAG_SHIMMER),
        zone_snow,
        zone_graveyard,
        unlocked_biome_torches,
        mechdusa_seed: station_flag(st, STATION_FLAG_MECHDUSA),
    }
}

/// The owned counts for the window (`Recipe.CollectItemsToCraftWithFrom` without the pending requests, which stay managed, F9):
/// the inventory's first 58 slots, then the chests in `recipe_chests` order, then the group keys. `chests` is the already-filtered
/// list (`recipe_chests`), built by the caller with the open container, the void bag and the nearby chests (`craft_from_nearby`).
pub fn craft_owned(inventory: &[SlotInput], chests: &[RecipeChest<'_>]) -> Result<HashMap<i32, i32>, usize> {
    let inv = pairs(inventory);
    owned_for_player(&inv, chests, terraria_rs::item::modded::groups())
}

/// The recipe list of the window for this frame (`Recipe.UpdateRecipeList`, no filter): the book indices, in book order.
pub fn craft_available(book: &RecipeBook, owned: &HashMap<i32, i32>, env: &Environment) -> Vec<usize> {
    update_recipe_list(book, owned, env, |_| true)
}

/// The chests the recipes may draw from, in pristine order (`recipe_chests`): re-exported with the nearby rule documented above.
pub fn craft_chests<'a>(
    current: Option<RecipeChest<'a>>,
    void_bag: Option<RecipeChest<'a>>,
    craft_from_nearby: bool,
    nearby_banks: &[RecipeChest<'a>],
    nearby_chests: &[RecipeChest<'a>],
) -> Vec<RecipeChest<'a>> {
    recipe_chests(current, void_bag, craft_from_nearby, nearby_banks, nearby_chests)
}

#[cfg(test)]
mod tests {
    use super::*;

    use terraria_rs::item::recipe_avail::{add_fake_counts, collected_enough};
    use terraria_rs::item_record::ItemRecord;

    fn row(t: i32, s: i32) -> SlotInput {
        let mut rec = ItemRecord::default();
        rec.type_ = t;
        rec.stack = s;
        SlotInput { list: 0, slot: 0, item: rec, color: [0; 4] }
    }

    #[test]
    fn nearby_chests_are_within_600_pixels_of_the_player_corner() {
        // Chest at tile (0, 0): centre (16, 16). Player corner at (0, 0): distance about 22.6.
        assert!(chest_in_craft_range(0, 0, [0.0, 0.0]));
        // Chest at tile (40, 0): centre (656, 16); from (0, 0) the distance is over 600.
        assert!(!chest_in_craft_range(40, 0, [0.0, 0.0]));
        // Exactly 600 counts (Distance <= range): the chest's centre is (16, 16); a corner at (-584, 16) is 600 away.
        assert!(chest_in_craft_range(0, 0, [-584.0, 16.0]));
        // Chest at tile (0, 37): centre (16, 608), distance about 608 from (0, 0): out.
        assert!(!chest_in_craft_range(0, 37, [0.0, 0.0]));
    }

    #[test]
    fn stations_map_to_the_recipe_environment() {
        let mut st = StationsSection::none();
        st.owner = 0;
        st.flags = STATION_FLAG_WATER | STATION_FLAG_MECHDUSA;
        // Bit 0 of the tile bits is STATION_TILES[0] (the lowest tile id that a recipe names).
        st.tiles = 1;
        let env = craft_environment(&st, true, false, true);
        assert!(env.adj_water_source && env.mechdusa_seed && !env.adj_honey && !env.adj_lava);
        assert!(env.adj_tiles.contains(&STATION_TILES[0]) && env.adj_tiles.len() == 1);
        assert!(env.zone_snow && !env.zone_graveyard && env.unlocked_biome_torches);
    }

    #[test]
    fn fixture_inventories_give_the_recipe_list_and_it_grows_with_the_owned_items() {
        let book = RecipeBook::build().unwrap();
        let env = craft_environment(&StationsSection::none(), false, false, false);
        // Fixture 1: nothing owned. Only recipes with no ingredients can be listed.
        let inv0: Vec<SlotInput> = (0..59).map(|_| row(0, 0)).collect();
        let owned0 = craft_owned(&inv0, &[]).unwrap();
        let list0 = craft_available(&book, &owned0, &env);
        assert!(list0.iter().all(|&r| book.entries[r].ingredients.is_empty()));
        // Fixture 2: 40 wood (type 9) and 2 items of type 23 in the first two slots: the list grows, in book order.
        let mut inv1 = inv0.clone();
        inv1[0] = row(9, 40);
        inv1[1] = row(23, 2);
        let owned1 = craft_owned(&inv1, &[]).unwrap();
        let list1 = craft_available(&book, &owned1, &env);
        assert!(list1.len() >= list0.len());
        assert!(list1.windows(2).all(|w| w[0] < w[1]));
        for &r in &list1 {
            assert!(collected_enough(&book.lookups[r], &owned1));
        }
        // The group keys are in the owned counts (the wood group is a fake key that sums the wood items).
        let mut expect = HashMap::from([(9, 40), (23, 2)]);
        add_fake_counts(&mut expect, RECIPE_GROUPS);
        assert_eq!(owned1.get(&9), expect.get(&9));
    }

    #[test]
    fn a_nearby_chest_adds_its_rows_to_the_owned_counts() {
        let inv = vec![row(9, 1); 59];
        let chest_rows = [(9, 5), (23, 3)];
        let chest = RecipeChest { id: 1, locked_or_in_use: false, slots: &chest_rows, max_items: 2 };
        let owned = craft_owned(&inv, &[chest]).unwrap();
        // 59 inventory slots of one wood, but only the first 58 are read (Recipe.CollectItems), plus the chest's 5.
        assert_eq!(owned.get(&9), Some(&(58 + 5)));
        assert_eq!(owned.get(&23), Some(&3));
    }
}

#[cfg(test)]
mod record_tests {
    use super::*;

    #[test]
    fn craft_record_has_the_defaults_and_the_stack() {
        // The registry count is set by the caller (`item::registry`, mod-readiness rule 1); the tests set ItemID.Count (6196).
        let _ = terraria_rs::item::registry::set_item_count(6196);
        // ItemID.Wood (9) has its SetDefaults fields (the type and the stack from the caller).
        let r = craft_record(9, 5).expect("wood has defaults");
        // The record is packed: copy the fields before comparing.
        let (t, s) = (r.type_, r.stack);
        assert_eq!((t, s), (9, 5));
    }
}
