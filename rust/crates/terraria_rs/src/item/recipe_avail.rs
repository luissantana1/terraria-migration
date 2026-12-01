//! Recipe availability (plans/59-item-module-roadmap.md, module 7, step 5c, part 2). Pristine `Recipe.cs` computes these
//! from static state (`_ownedItems`, `Main.recipe`, the local player, `_recipeChests`); here each takes its inputs
//! explicitly, so the rules are testable without a player or a world. Presentation (`Main.craftingUI`, the guide item,
//! `CraftingRequests`) stays with the caller.

use super::recipe::{Lookup, RecipeBook, RecipeEntry, FAKE_ITEM_ID_OFFSET};
use super::recipe_table::{RecipeGroupDef, RECIPE_ALCHEMY};
use super::recipe_table::{
    RECIPE_NEED_GRAVEYARD_BIOME, RECIPE_NEED_HONEY, RECIPE_NEED_LAVA, RECIPE_NEED_MECHDUSA, RECIPE_NEED_SNOW_BIOME,
    RECIPE_NEED_TORCH_GODS_FAVOR, RECIPE_NEED_WATER,
};
use std::collections::{BTreeSet, HashMap};

/// `Recipe.CollectItems`: each slot with a stack adds its stack to the owned count of its type.
/// `slots[..cap]` is read in order (pristine reads `currentInventory[i]` for `i < slotCap`).
pub fn collect_items(owned: &mut HashMap<i32, i32>, slots: &[(i32, i32)], cap: usize) -> Result<(), usize> {
    if cap > slots.len() {
        return Err(slots.len());
    }
    for &(item, stack) in &slots[..cap] {
        if stack > 0 {
            let num = stack + owned.get(&item).copied().unwrap_or(0);
            owned.insert(item, num);
        }
    }
    Ok(())
}

/// `AddFakeCountsForItemGroups`: each group's key holds the sum of its members' owned counts (0 when none), in
/// registration order.
pub fn add_fake_counts(owned: &mut HashMap<i32, i32>, groups: &[RecipeGroupDef]) {
    for (g, group) in groups.iter().enumerate() {
        let mut members: Vec<i32> = group.items.to_vec();
        members.sort_unstable();
        members.dedup();
        let total: i32 = members.iter().map(|m| owned.get(m).copied().unwrap_or(0)).sum();
        owned.insert(FAKE_ITEM_ID_OFFSET + g as i32, total);
    }
}

/// `Recipe.SubtractOwnedItem`: takes `stack` from an owned key that exists, down to 0.
pub fn subtract_owned(owned: &mut HashMap<i32, i32>, key: i32, stack: i32) {
    if let Some(v) = owned.get_mut(&key) {
        *v = (*v - stack).max(0);
    }
}

/// `Recipe.HowManyTimesCanRecipeBeCrafted(requiredItems)`. A missing key is 0; every stack is positive (the table test
/// checks it), so the division is exact C# int division.
pub fn how_many_times(required: &[Lookup], owned: &HashMap<i32, i32>) -> i32 {
    let mut num = i32::MAX;
    for l in required {
        let Some(&value) = owned.get(&l.key) else {
            return 0;
        };
        num = num.min(value / l.stack);
        if num == 0 {
            break;
        }
    }
    num
}

/// `Recipe.CollectedEnoughItemsToCraft`.
pub fn collected_enough(required: &[Lookup], owned: &HashMap<i32, i32>) -> bool {
    how_many_times(required, owned) > 0
}

/// `Recipe.GetAvailableItemCount`.
pub fn available_item_count(key: i32, owned: &HashMap<i32, i32>) -> i32 {
    owned.get(&key).copied().unwrap_or(0)
}

/// What the local player has around them, for `PlayerMeetsEnvironmentConditions`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    /// `player.adjTile[tile]`: the tiles adjacent to the player.
    pub adj_tiles: BTreeSet<i32>,
    pub adj_water_source: bool,
    pub adj_honey: bool,
    pub adj_lava: bool,
    pub zone_snow: bool,
    pub zone_graveyard: bool,
    /// `player.unlockedBiomeTorches`.
    pub unlocked_biome_torches: bool,
    /// `SpecialSeedFeatures.Mechdusa`.
    pub mechdusa_seed: bool,
}

/// A missing condition, in the order pristine adds them (`AddMissing`). Language keys are the caller's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// A crafting station (`requiredTile`), by tile id.
    Tile(i32),
    Water,
    Honey,
    Lava,
    SnowBiome,
    GraveyardBiome,
    TorchGodsFavor,
}

/// `Recipe.PlayerMeetsEnvironmentConditions`: every check runs (no early exit), so `missing` lists all unmet ones.
pub fn player_meets_environment(entry: &RecipeEntry, env: &Environment, mut missing: Option<&mut Vec<Missing>>) -> bool {
    let mut push = |m: Missing, missing: &mut Option<&mut Vec<Missing>>| {
        if let Some(list) = missing.as_deref_mut() {
            list.push(m);
        }
    };
    let mut ok = true;
    if entry.station >= 0 && !env.adj_tiles.contains(&entry.station) {
        push(Missing::Tile(entry.station), &mut missing);
        ok = false;
    }
    if entry.has_flag(RECIPE_NEED_WATER) && !env.adj_water_source {
        push(Missing::Water, &mut missing);
        ok = false;
    }
    if entry.has_flag(RECIPE_NEED_HONEY) && !env.adj_honey {
        push(Missing::Honey, &mut missing);
        ok = false;
    }
    if entry.has_flag(RECIPE_NEED_LAVA) && !env.adj_lava {
        push(Missing::Lava, &mut missing);
        ok = false;
    }
    if entry.has_flag(RECIPE_NEED_SNOW_BIOME) && !env.zone_snow {
        push(Missing::SnowBiome, &mut missing);
        ok = false;
    }
    if entry.has_flag(RECIPE_NEED_GRAVEYARD_BIOME) && !env.zone_graveyard {
        push(Missing::GraveyardBiome, &mut missing);
        ok = false;
    }
    if entry.has_flag(RECIPE_NEED_MECHDUSA) && !env.mechdusa_seed {
        ok = false; // no missing-object text for the seed
    }
    if entry.has_flag(RECIPE_NEED_TORCH_GODS_FAVOR) && !env.unlocked_biome_torches {
        push(Missing::TorchGodsFavor, &mut missing);
        ok = false;
    }
    ok
}

/// `Recipe.UpdateRecipeList` over explicit inputs: the indices of the recipes the player can craft now, in `Main.recipe`
/// order. The list stops at the first recipe with no result (`createItem.type == 0`), as pristine does. `accepts` is the
/// crafting UI's filter (`RecipeFilterHack`); pass `|_| true` when there is none.
pub fn update_recipe_list(
    book: &RecipeBook,
    owned: &HashMap<i32, i32>,
    env: &Environment,
    accepts: impl Fn(&RecipeEntry) -> bool,
) -> Vec<usize> {
    let mut available = Vec::new();
    for (i, entry) in book.entries.iter().enumerate() {
        if entry.result.0 == 0 {
            break;
        }
        if accepts(entry)
            && player_meets_environment(entry, env, None)
            && collected_enough(&book.lookups[i], owned)
        {
            available.push(i);
        }
    }
    available
}

/// A chest the recipes may draw from: its id (for the de-duplication of `_recipeChests`), whether it is locked or in use
/// (a nearby chest that is), its slots, and its `maxItems`.
#[derive(Clone, Copy, Debug)]
pub struct RecipeChest<'a> {
    pub id: u32,
    pub locked_or_in_use: bool,
    pub slots: &'a [(i32, i32)],
    pub max_items: usize,
}

/// `Recipe.CollectItemsFromChests`'s list, in pristine order: the player's current container, the void bag (already
/// filtered by its own conditions by the caller), then, when `craft_from_nearby`, the nearby banks (de-duplicated by id)
/// and the nearby chests that are not locked or in use (not de-duplicated, as pristine does not).
pub fn recipe_chests<'a>(
    current: Option<RecipeChest<'a>>,
    void_bag: Option<RecipeChest<'a>>,
    craft_from_nearby: bool,
    nearby_banks: &[RecipeChest<'a>],
    nearby_chests: &[RecipeChest<'a>],
) -> Vec<RecipeChest<'a>> {
    let mut list: Vec<RecipeChest<'a>> = Vec::new();
    if let Some(c) = current {
        list.push(c);
    }
    if let Some(v) = void_bag {
        list.push(v);
    }
    if craft_from_nearby {
        for b in nearby_banks {
            if !list.iter().any(|c| c.id == b.id) {
                list.push(*b);
            }
        }
        for c in nearby_chests {
            if !c.locked_or_in_use {
                list.push(*c);
            }
        }
    }
    list
}

/// `Recipe.CollectItemsToCraftWithFrom` without the presentation and the pending requests: clear, the inventory's first
/// 58 slots, the chests in `recipe_chests` order, then the group keys. The caller subtracts pending requests with
/// `subtract_owned`.
pub fn owned_for_player(
    inventory: &[(i32, i32)],
    chests: &[RecipeChest<'_>],
    groups: &[RecipeGroupDef],
) -> Result<HashMap<i32, i32>, usize> {
    let mut owned = HashMap::new();
    collect_items(&mut owned, inventory, 58)?;
    for c in chests {
        collect_items(&mut owned, c.slots, c.max_items)?;
    }
    add_fake_counts(&mut owned, groups);
    Ok(owned)
}

/// `RECIPE_ALCHEMY`: recipes at station 13. Re-exported for the callers that filter by station kind.
pub const ALCHEMY_FLAG: u16 = RECIPE_ALCHEMY;

#[cfg(test)]
mod tests {
    use super::super::recipe::{RecipeBook, RecipeEntry};
    use super::super::recipe_table::RECIPE_GROUPS;
    use super::*;

    fn owned(pairs: &[(i32, i32)]) -> HashMap<i32, i32> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn collect_items_counts_stacks_and_respects_the_cap() {
        let mut o = HashMap::new();
        collect_items(&mut o, &[(5, 3), (5, 2), (0, 0), (7, -1), (9, 4)], 4).unwrap();
        assert_eq!(o.get(&5), Some(&5));
        assert_eq!(o.get(&7), None); // stack -1 is not an item
        assert_eq!(o.get(&9), None); // beyond the cap
        assert_eq!(collect_items(&mut o, &[(1, 1)], 2), Err(1));
    }

    #[test]
    fn group_keys_sum_their_members() {
        let mut o = owned(&[(9, 4), (619, 2), (23, 7)]);
        add_fake_counts(&mut o, RECIPE_GROUPS);
        // Wood is RegisteredId 25 (9, 619, 620, 621, 911, 1729, 2504, 2503, 5215).
        assert_eq!(o.get(&(FAKE_ITEM_ID_OFFSET + 25)), Some(&6));
        // A group with no owned members is still a key, at 0.
        assert_eq!(o.get(&(FAKE_ITEM_ID_OFFSET + 0)), Some(&0));
    }

    #[test]
    fn how_many_takes_the_scarcest_ingredient() {
        let book = RecipeBook::build().unwrap();
        // Recipe 0: 23 x1 and the Wood group x1.
        let req = &book.lookups[0];
        let o = owned(&[(23, 3), (9, 2)]);
        let mut o = o;
        add_fake_counts(&mut o, RECIPE_GROUPS);
        assert_eq!(how_many_times(req, &o), 2); // Wood has 2
        o.insert(23, 0);
        assert_eq!(how_many_times(req, &o), 0);
        assert_eq!(how_many_times(req, &owned(&[])), 0);
        assert!(!collected_enough(req, &owned(&[])));
    }

    #[test]
    fn how_many_divides_by_the_stack() {
        let req = [Lookup { key: 5, stack: 4 }, Lookup { key: 6, stack: 2 }];
        assert_eq!(how_many_times(&req, &owned(&[(5, 9), (6, 7)])), 2); // min(9/4, 7/2) = min(2, 3)
    }

    #[test]
    fn environment_lists_every_missing_condition_in_pristine_order() {
        let entry = RecipeEntry {
            result: (1, 1),
            ingredients: vec![(2, 1)],
            groups: vec![],
            station: 18,
            flags: RECIPE_NEED_WATER | RECIPE_NEED_TORCH_GODS_FAVOR,
            shimmer: vec![],
        };
        let mut missing = Vec::new();
        assert!(!player_meets_environment(&entry, &Environment::default(), Some(&mut missing)));
        assert_eq!(missing, vec![Missing::Tile(18), Missing::Water, Missing::TorchGodsFavor]);
        let env = Environment {
            adj_tiles: [18].into_iter().collect(),
            adj_water_source: true,
            unlocked_biome_torches: true,
            ..Environment::default()
        };
        assert!(player_meets_environment(&entry, &env, None));
    }

    #[test]
    fn mechdusa_has_no_missing_text() {
        let entry = RecipeEntry {
            result: (1, 1),
            ingredients: vec![(2, 1)],
            groups: vec![],
            station: -1,
            flags: RECIPE_NEED_MECHDUSA,
            shimmer: vec![],
        };
        let mut missing = Vec::new();
        assert!(!player_meets_environment(&entry, &Environment::default(), Some(&mut missing)));
        assert!(missing.is_empty());
    }

    #[test]
    fn update_list_keeps_recipe_order_and_filters() {
        let book = RecipeBook::build().unwrap();
        let mut o = owned(&[(23, 1), (9, 1)]);
        add_fake_counts(&mut o, RECIPE_GROUPS);
        let list = update_recipe_list(&book, &o, &Environment::default(), |_| true);
        // Recipe 0 needs no station and is affordable. Every entry in the list is affordable and environment-ok.
        assert_eq!(list.first(), Some(&0));
        for &i in &list {
            assert!(collected_enough(&book.lookups[i], &o));
        }
        let none = update_recipe_list(&book, &o, &Environment::default(), |_| false);
        assert!(none.is_empty());
    }

    #[test]
    fn chest_order_and_dedup_follow_pristine() {
        let slots = [(1, 2)];
        let c = |id, locked| RecipeChest { id, locked_or_in_use: locked, slots: &slots, max_items: 1 };
        let current = Some(c(10, false));
        let banks = [c(10, false), c(11, false)];
        let nearby = [c(12, true), c(12, false), c(13, false)];
        let list = recipe_chests(current, None, true, &banks, &nearby);
        let ids: Vec<u32> = list.iter().map(|c| c.id).collect();
        // Current 10; banks: 10 is already there (skipped), 11 added; nearby: 12 locked (skipped), 12 added (no dedup), 13.
        assert_eq!(ids, vec![10, 11, 12, 13]);
        let off = recipe_chests(current, None, false, &banks, &nearby);
        assert_eq!(off.iter().map(|c| c.id).collect::<Vec<_>>(), vec![10]);
    }

    #[test]
    fn owned_for_player_sums_inventory_then_chests_then_groups() {
        let mut inv = vec![(0, 0); 58];
        inv[0] = (9, 3);
        inv[1] = (23, 1);
        let slots = [(9, 4)];
        let chests = [RecipeChest { id: 1, locked_or_in_use: false, slots: &slots, max_items: 1 }];
        let o = owned_for_player(&inv, &chests, RECIPE_GROUPS).unwrap();
        assert_eq!(o.get(&9), Some(&7));
        assert_eq!(o.get(&(FAKE_ITEM_ID_OFFSET + 25)), Some(&7));
        assert_eq!(o.get(&23), Some(&1));
    }

    #[test]
    fn alchemy_flag_is_the_table_bit() {
        assert_eq!(ALCHEMY_FLAG, RECIPE_ALCHEMY);
    }
}
