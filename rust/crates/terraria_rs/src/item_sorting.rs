//! Native `ItemSorting` building blocks (plan 70, 8d2e E2-1). Vanilla: `pristine/Terraria/UI/ItemSorting.cs`.
//!
//! E2-1 holds, as pure functions over `ItemRecord` rows:
//! - the layer membership of `SetupWhiteLists` (1272-1354): the `Where` predicate of each layer, in the
//!   `SetupWhiteLists` layer order, with each item taken by the first layer that matches (the removal chain). The
//!   comparators of the layers are NOT here (E2-2); membership does not depend on them;
//! - `Validate` (the white-list filter), `GetSortingLayer` / `GetSortingLayerIndex`;
//! - `SortCoins` (1715), `FillAmmoFromInventory` (1632), `ClearAmmoSlotSpaces` (1694), `RefillItemStack` (1826),
//!   `TrySlidingUp` (1858), `SortAmmo` (1626);
//! - the comparison helpers the layers use: `SortIndicesStable` (1142, index tie-break), `CompareWithPrioritySet`
//!   (1155), `Descending` (1371, the damage ranking), `MemoryStamp` equality (1186) and the changed-slot scan of
//!   `SortInventory(Chest...)` (1599-1624), plus C#'s `CompareTo` for `int` and `float`, and `string.Compare` with
//!   `OrdinalIgnoreCase` (the names of the `LastTiles` and `LastNotTrash` comparators).
//!
//! Not here (E2-2 and E2-3): `Sort` (1436), the layer comparators and the layer list order of `SetupSortingPriorities`
//! (1381), `SortInventory` and `SortChest` (the sync and the glow effects), and the host call wiring.
//!
//! The defaults are `SetDefaults` on an existing record, as the callers pass it (`set_defaults(rec, t)`): vanilla
//! `SetDefaults` does not reset every field, so a helper never replaces a record with a fresh one.

use crate::item_record::ItemRecord;

/// `Utils.CoinsCount(out _, inv, ignore)`: copper 1, silver 100, gold 10000, platinum 1000000 times the stack, over
/// all slots not in `ignore`. Overflow is never set (as in C#).
pub fn coins_count(inv: &[ItemRecord], ignore: &[usize]) -> i64 {
    let mut num: i64 = 0;
    for (i, r) in inv.iter().enumerate() {
        if ignore.contains(&i) {
            continue;
        }
        let s = r.stack as i64;
        match r.type_ {
            71 => num += s,
            72 => num += s * 100,
            73 => num += s * 10000,
            74 => num += s * 1000000,
            _ => {}
        }
    }
    num
}

/// `Utils.CoinsSplit(count)`: `[copper, silver, gold, platinum]` counts (each coin's own unit).
pub fn coins_split(count: i64) -> [i32; 4] {
    let mut array = [0i32; 4];
    let mut num: i64 = 0;
    let mut num2: i64 = 1000000;
    for k in (0..4).rev() {
        array[k] = ((count - num) / num2) as i32;
        num += array[k] as i64 * num2;
        num2 /= 100;
    }
    array
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of type `t` with the vanilla air-type defaults for the slots the predicates read.
    fn row(t: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = if t == 0 { 0 } else { 1 };
        r.max_stack = 1;
        r.mount_type = -1;
        r.create_tile = -1;
        r.create_wall = 0;
        r.rare = 0;
        r
    }

    #[test]
    fn coins_split_and_count_by_hand() {
        // 360 copper = 3 silver and 60 copper; 1,000,000 is one platinum.
        assert_eq!(coins_split(360), [60, 3, 0, 0]);
        assert_eq!(coins_split(1000000), [0, 0, 0, 1]);
        let mut inv = vec![row(0); 59];
        inv[0].type_ = 71;
        inv[0].stack = 150;
        inv[1].type_ = 72;
        inv[1].stack = 2;
        inv[58].type_ = 74;
        inv[58].stack = 1;
        assert_eq!(coins_count(&inv, &[58]), 150 + 200);
    }

}
