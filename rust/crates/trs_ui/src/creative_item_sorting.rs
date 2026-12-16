//! The creative item sort steps (plan 70, 8g8e): `GameContent/Creative/SortingSteps.cs` (152) and the `EntrySorter` they run in
//! (`DataStructures/EntrySorter.cs`). Pure fns over [`ItemEntry`] (see `creative_item_filters.rs`).
//!
//! The infinite items window sorts with [`WINDOW_STEPS`] and the prioritized step 0 (`EntrySorter._prioritizedStep` defaults to 0):
//! `ByUnlockStatus`, then `ByCreativeSortingId`, then `Alphabetical`. The window's `List.Sort` is .NET's introsort, which is not
//! stable, so [`sort_entries`] runs [`crate::list::dotnet_sort`] over the indices.
//!
//! Vanilla quirks kept: the fitting steps (`Blocks`, `Walls`, `PlaceableObjects`) return 1 when both entries fit or both do not (their
//! `CompareWhenBothFit` is never called); `Alphabetical` is `string.CompareTo` under the active culture (`culture_compare.rs`).

use crate::creative_item_filters::ItemEntry;
use crate::list::dotnet_sort;

/// The sort steps (`SortingSteps.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortStep {
    Blocks,
    Walls,
    PlaceableObjects,
    ByUnlockStatus,
    ByCreativeSortingId,
    Alphabetical,
}

/// The steps of the infinite items window in vanilla's order (`AddSortSteps`).
pub const WINDOW_STEPS: [SortStep; 3] = [SortStep::ByUnlockStatus, SortStep::ByCreativeSortingId, SortStep::Alphabetical];
/// The prioritized step of the window (`EntrySorter._prioritizedStep`, 0 by default).
pub const WINDOW_PRIORITIZED: usize = 0;

impl SortStep {
    /// `GetDisplayNameKey` (the caller localizes it).
    pub fn display_key(self) -> &'static str {
        match self {
            SortStep::Blocks => "CreativePowers.Sort_Blocks",
            SortStep::Walls => "CreativePowers.Sort_Walls",
            SortStep::PlaceableObjects => "CreativePowers.Sort_PlaceableObjects",
            SortStep::ByUnlockStatus => "CreativePowers.Sort_UnlockedFirst",
            SortStep::ByCreativeSortingId => "CreativePowers.Sort_SortingID",
            SortStep::Alphabetical => "CreativePowers.Sort_Alphabetical",
        }
    }

    /// `Compare(x, y)` of the step, with the sign `CompareTo` gives.
    pub fn compare(self, x: &ItemEntry, y: &ItemEntry) -> i32 {
        match self {
            SortStep::Blocks => compare_fitting(fits_blocks(x), fits_blocks(y)),
            SortStep::Walls => compare_fitting(x.create_wall >= 0, y.create_wall >= 0),
            SortStep::PlaceableObjects => compare_fitting(fits_placeable(x), fits_placeable(y)),
            SortStep::ByUnlockStatus => compare_unlock(x, y),
            SortStep::ByCreativeSortingId => {
                let num = x.creative_group.cmp(&y.creative_group) as i32;
                if num == 0 {
                    x.creative_order.cmp(&y.creative_order) as i32
                } else {
                    num
                }
            }
            SortStep::Alphabetical => crate::culture_compare::compare_active(&x.name, &y.name),
        }
    }
}

/// `AStepByFittingFilter.Compare`: `FitsFilter(x).CompareTo(FitsFilter(y))`, and 1 when that is 0.
fn compare_fitting(fx: bool, fy: bool) -> i32 {
    let num = (fx as i32) - (fy as i32);
    if num == 0 {
        1
    } else {
        num.signum()
    }
}

/// `Blocks.FitsFilter`: a tile that is not a furniture-type frame.
fn fits_blocks(e: &ItemEntry) -> bool {
    if e.create_tile >= 0 {
        return !e.tile_frame_important;
    }
    false
}

/// `PlaceableObjects.FitsFilter`: a tile with a furniture-type frame.
fn fits_placeable(e: &ItemEntry) -> bool {
    if e.create_tile >= 0 {
        return e.tile_frame_important;
    }
    false
}

/// `ByUnlockStatus.Compare`: the newly researched first, then the fully researched, else 0.
fn compare_unlock(x: &ItemEntry, y: &ItemEntry) -> i32 {
    if x.newly_researched != y.newly_researched {
        return if !x.newly_researched { 1 } else { -1 };
    }
    if x.fully_researched != y.fully_researched {
        return if !x.fully_researched { 1 } else { -1 };
    }
    0
}

/// `EntrySorter.Compare`: the prioritized step first (when it is not 0), then the other steps in order, skipping the prioritized one.
pub fn compare_entries(steps: &[SortStep], prioritized: usize, x: &ItemEntry, y: &ItemEntry) -> i32 {
    let mut num = 0;
    if let Some(&p) = steps.get(prioritized) {
        num = p.compare(x, y);
        if num != 0 {
            return num;
        }
    }
    for (i, step) in steps.iter().enumerate() {
        if i != prioritized {
            num = step.compare(x, y);
            if num != 0 {
                return num;
            }
        }
    }
    num
}

/// `List<Item>.Sort(sorter)`: sorts the entries in place as .NET's introsort does (the same order for ties).
pub fn sort_entries(items: &mut Vec<ItemEntry>, steps: &[SortStep], prioritized: usize) {
    let mut order: Vec<usize> = (0..items.len()).collect();
    {
        let view: &[ItemEntry] = items;
        dotnet_sort(&mut order, &|a: usize, b: usize| compare_entries(steps, prioritized, &view[a], &view[b]));
    }
    let sorted: Vec<ItemEntry> = order.into_iter().map(|i| items[i].clone()).collect();
    *items = sorted;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(item_type: i32, name: &str) -> ItemEntry {
        ItemEntry::new(item_type, name)
    }

    fn tile(item_type: i32, name: &str, frame: bool) -> ItemEntry {
        ItemEntry { create_tile: 5, tile_frame_important: frame, ..named(item_type, name) }
    }

    #[test]
    fn the_fitting_steps_put_the_fitting_entries_last_and_repeat_one_on_a_tie() {
        let block = tile(1, "Dirt", false);
        let chair = tile(2, "Chair", true);
        assert_eq!(SortStep::Blocks.compare(&block, &chair), 1);
        assert_eq!(SortStep::Blocks.compare(&chair, &block), -1);
        assert_eq!(SortStep::Blocks.compare(&chair, &chair), 1, "a tie is 1, as vanilla returns");
        assert_eq!(SortStep::PlaceableObjects.compare(&chair, &block), 1);
        let wall = ItemEntry { create_wall: 2, ..named(3, "Wall") };
        assert_eq!(SortStep::Walls.compare(&wall, &block), 1);
    }

    #[test]
    fn unlock_status_puts_new_then_full_research_first() {
        let new = ItemEntry { newly_researched: true, ..named(1, "A") };
        let full = ItemEntry { fully_researched: true, ..named(2, "B") };
        let none = named(3, "C");
        assert_eq!(SortStep::ByUnlockStatus.compare(&new, &none), -1);
        assert_eq!(SortStep::ByUnlockStatus.compare(&none, &new), 1);
        assert_eq!(SortStep::ByUnlockStatus.compare(&full, &none), -1);
        assert_eq!(SortStep::ByUnlockStatus.compare(&none, &none), 0);
    }

    #[test]
    fn the_sorting_id_compares_the_group_then_the_order() {
        let a = ItemEntry { creative_group: 1, creative_order: 9, ..named(1, "A") };
        let b = ItemEntry { creative_group: 2, creative_order: 0, ..named(2, "B") };
        let c = ItemEntry { creative_group: 1, creative_order: 3, ..named(3, "C") };
        assert_eq!(SortStep::ByCreativeSortingId.compare(&a, &b), -1);
        assert_eq!(SortStep::ByCreativeSortingId.compare(&c, &a), -1);
    }

    #[test]
    fn the_window_sort_puts_new_items_first_then_by_group_then_by_name() {
        let mut items = vec![
            ItemEntry { creative_group: 2, ..named(1, "Zeta") },
            ItemEntry { creative_group: 1, ..named(2, "Beta") },
            ItemEntry { creative_group: 1, newly_researched: true, ..named(3, "Gamma") },
            ItemEntry { creative_group: 1, ..named(4, "Alpha") },
        ];
        sort_entries(&mut items, &WINDOW_STEPS, WINDOW_PRIORITIZED);
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["Gamma", "Alpha", "Beta", "Zeta"]);
    }

    #[test]
    fn the_prioritized_step_runs_first_and_is_skipped_later() {
        let x = ItemEntry { creative_group: 1, ..named(1, "B") };
        let y = ItemEntry { creative_group: 2, ..named(2, "A") };
        assert_eq!(compare_entries(&WINDOW_STEPS, 0, &x, &y), -1, "the sorting id decides; the name is not reached");
        assert_eq!(compare_entries(&WINDOW_STEPS, 2, &x, &y), 1, "the name is prioritized: B after A");
    }

    #[test]
    fn alphabetical_uses_the_culture_compare() {
        let a = named(1, "apple");
        let b = named(2, "Apple");
        // Lower case first (Mono and the fallback agree), and the names are not compared by byte order any more.
        assert_eq!(SortStep::Alphabetical.compare(&a, &b), -1);
        assert_eq!(SortStep::Alphabetical.compare(&named(3, "b"), &named(4, "A")), 1);
        if crate::culture_compare::tables_present() {
            assert_eq!(SortStep::Alphabetical.compare(&named(5, "\u{e9}clair"), &named(6, "Fish")), -1, "accents rank with their letter");
        }
    }
}
