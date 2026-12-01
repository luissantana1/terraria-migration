//! Decrafting (plans/59-item-module-roadmap.md, module 7, step 5c, part 3): pristine `ShimmerTransforms` (the decraft
//! half: `GetDecraftingRecipeIndex`, `IsRecipeIndexDecraftLocked`, `IsItemDecraftableAndIsDecraftUnlocked`) and
//! `Item.FindDecraftAmount` / `Item.GetShimmerEquivalentType`, over a `RecipeBook` and explicit world flags. The
//! shimmer-equivalent sets are the generated `id_sets` tables (`ShimmerCountsAsItem`, `ShimmerCountsAsItemForDecraft`),
//! so no second table is generated here. The forward transforms (`GetTransformToItem`, the moon-phase lunar bricks) are
//! not ported in this step.

use super::id_sets::{SHIMMER_COUNTS_AS_ITEM, SHIMMER_COUNTS_AS_ITEM_FOR_DECRAFT};
use super::recipe::RecipeBook;
use super::recipe_table::RecipeGroupDef;

/// `Item.GetShimmerEquivalentType(forDecrafting)`.
pub fn shimmer_equivalent_type(t: i32, for_decrafting: bool) -> i32 {
    if for_decrafting {
        let v = SHIMMER_COUNTS_AS_ITEM_FOR_DECRAFT.get(t);
        if v != -1 {
            return v;
        }
    }
    let v = SHIMMER_COUNTS_AS_ITEM.get(t);
    if v != -1 {
        return v;
    }
    t
}

/// `ShimmerTransforms.GetDecraftingRecipeIndex(type)`: the crafted recipe index of `type`, preferring the crimson or
/// corruption recipe for the world's evil. -1 when no recipe crafts it.
pub fn decrafting_recipe_index(book: &RecipeBook, t: i32, crimson: bool) -> i32 {
    let Some(&num) = book.crafted.get(&t) else {
        return -1;
    };
    if crimson {
        if let Some(&i) = book.crafted_crimson.get(&t) {
            return i as i32;
        }
    } else if let Some(&i) = book.crafted_corruption.get(&t) {
        return i as i32;
    }
    num as i32
}

/// `ShimmerTransforms.IsRecipeIndexDecraftLocked`: a recipe that needs a boss the world has not defeated.
pub fn is_recipe_index_decraft_locked(book: &RecipeBook, index: i32, downed_boss3: bool, downed_golem: bool) -> bool {
    if index < 0 {
        return false;
    }
    let i = index as usize;
    (!downed_boss3 && book.post_skeletron[i]) || (!downed_golem && book.post_golem[i])
}

/// `Item.FindDecraftAmount()`: how many crafts of the decraft recipe the stack gives (-1: none).
pub fn find_decraft_amount(book: &RecipeBook, t: i32, stack: i32, crimson: bool) -> i32 {
    let index = decrafting_recipe_index(book, shimmer_equivalent_type(t, true), crimson);
    if index < 0 {
        return -1;
    }
    stack / book.entries[index as usize].result.1
}

/// `ShimmerTransforms.IsItemDecraftableAndIsDecraftUnlocked` for an item of `type` and `stack`.
pub fn is_decraftable_and_unlocked(
    book: &RecipeBook,
    t: i32,
    stack: i32,
    crimson: bool,
    downed_boss3: bool,
    downed_golem: bool,
) -> bool {
    let index = decrafting_recipe_index(book, shimmer_equivalent_type(t, true), crimson);
    if is_recipe_index_decraft_locked(book, index, downed_boss3, downed_golem) {
        return false;
    }
    if index < 0 {
        return false;
    }
    stack / book.entries[index as usize].result.1 > 0
}

/// `RecipeGroup.SortDecraftingEntries`: `DecraftItemId` is the first member (in `Items` order) with the lowest value.
/// `None` for an empty group (pristine's `First()` throws there).
pub fn decraft_item_id(group: &RecipeGroupDef, value: impl Fn(i32) -> i32) -> Option<i32> {
    let mut best: Option<(i32, i32)> = None;
    for &item in group.items {
        let v = value(item);
        match best {
            Some((bv, _)) if v >= bv => {}
            _ => best = Some((v, item)),
        }
    }
    best.map(|(_, item)| item)
}

#[cfg(test)]
mod tests {
    use super::super::recipe_table::RECIPE_GROUPS;
    use super::*;

    #[test]
    fn equivalent_types_use_the_generated_sets() {
        assert_eq!(shimmer_equivalent_type(5669, true), 4956);
        assert_eq!(shimmer_equivalent_type(5669, false), 5669); // only the decraft set maps it
        assert_eq!(shimmer_equivalent_type(5358, false), 5437);
        assert_eq!(shimmer_equivalent_type(5358, true), 5437); // no decraft entry: the general one
        assert_eq!(shimmer_equivalent_type(9, true), 9);
    }

    #[test]
    fn decraft_index_prefers_the_world_evil_recipe() {
        let book = RecipeBook::build().unwrap();
        // Item 8 (Torch) is crafted by the first recipe; that index is the default.
        let plain = decrafting_recipe_index(&book, 8, false);
        assert!(plain >= 0);
        assert_eq!(book.entries[plain as usize].result.0, 8);
        assert_eq!(decrafting_recipe_index(&book, 8, true), plain); // no crimson recipe for 8
        assert_eq!(decrafting_recipe_index(&book, 0x7fff_fff0, false), -1);
    }

    #[test]
    fn decraft_amount_divides_by_the_recipe_stack() {
        let book = RecipeBook::build().unwrap();
        let idx = decrafting_recipe_index(&book, 8, false) as usize;
        let per = book.entries[idx].result.1;
        assert_eq!(find_decraft_amount(&book, 8, per * 3 + 1, false), 3);
        assert_eq!(find_decraft_amount(&book, 0x7fff_fff0, 5, false), -1);
    }

    #[test]
    fn locks_follow_the_bosses_and_the_recipe_flags() {
        let book = RecipeBook::build().unwrap();
        for (i, &p) in book.post_skeletron.iter().enumerate() {
            if p {
                assert!(is_recipe_index_decraft_locked(&book, i as i32, false, true));
                assert!(!is_recipe_index_decraft_locked(&book, i as i32, true, true));
                break;
            }
        }
        assert!(!is_recipe_index_decraft_locked(&book, -1, false, false));
        // Torch (8): with enough for one craft it is decraftable when no boss gates its recipe; not with less than one.
        let idx = decrafting_recipe_index(&book, 8, false) as usize;
        let per = book.entries[idx].result.1;
        let gated = book.post_skeletron[idx] || book.post_golem[idx];
        assert_eq!(is_decraftable_and_unlocked(&book, 8, per, false, true, true), true);
        assert!(!is_decraftable_and_unlocked(&book, 8, per - 1, false, true, true));
        assert_eq!(is_decraftable_and_unlocked(&book, 8, per, false, false, false), !gated);
    }

    #[test]
    fn decraft_item_is_the_cheapest_member_first_on_ties() {
        let g = RecipeGroupDef { name: "t", items: &[5, 3, 4, 6] };
        // values: 5->2, 3->1, 4->1, 6->9: the first of the tied minimum in Items order is 3.
        let v = |i: i32| match i {
            5 => 2,
            3 | 4 => 1,
            _ => 9,
        };
        assert_eq!(decraft_item_id(&g, v), Some(3));
        let empty = RecipeGroupDef { name: "e", items: &[] };
        assert_eq!(decraft_item_id(&empty, v), None);
        // The real Wood group: every member has a value, so a decraft item exists.
        let wood = &RECIPE_GROUPS[25];
        assert!(decraft_item_id(wood, |i| i).is_some());
    }
}
