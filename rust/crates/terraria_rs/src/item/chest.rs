//! Chest item operations (plans/59 ABI 41; pristine `Chest.cs` `IsEmpty` 160, `FillWithEmptyInstances` 151,
//! `Resize` 112, `CloneWithSeparateItems` 209, `AddItemToShop` 664). The chest's `item` array is a slice (or a `Vec` for
//! `Resize`); the world, UI and network parts of `Chest.cs` (locks, placement, the particles, the sync) stay managed.

use super::stacking::{can_stack, is_air};
use crate::item_record::ItemRecord;
use std::ops::Range;

/// `Chest.IsEmpty()`: every slot up to `maxItems` (the slice length) is air.
pub fn is_empty(items: &[ItemRecord]) -> bool {
    items.iter().all(|s| is_air(s.type_, s.stack))
}

/// `Chest.FillWithEmptyInstances()`: every slot becomes a new air item. Returns `true` for `_itemsGotSet` (the caller
/// sets it).
pub fn fill_with_empty_instances(items: &mut [ItemRecord]) -> bool {
    for slot in items.iter_mut() {
        *slot = ItemRecord::new_item();
    }
    true
}

/// `Chest.CloneWithSeparateItems()`: the item copies (`Item.Clone` per slot) and `_itemsGotSet = true` for the clone.
pub fn clone_with_separate_items(items: &[ItemRecord]) -> (Vec<ItemRecord>, bool) {
    (items.to_vec(), true)
}

/// `Chest.Resize(newSize)`: `Array.Resize` keeps the first slots and pads new ones. When `_itemsGotSet`, the padding is
/// new air items; otherwise pristine's padding is `null` (no item object). The `Vec` cannot hold null, so the returned
/// range names the slots that are null in pristine, and the caller must treat them as absent.
pub fn resize(items: &mut Vec<ItemRecord>, new_size: usize, got_set: bool) -> Range<usize> {
    let old = items.len();
    items.resize(new_size, ItemRecord::new_item());
    if got_set {
        return new_size..new_size;
    }
    old.min(new_size)..new_size
}

/// `Chest.AddItemToShop(newItem)`: the sellback helper's count (`Main.shopSellbackHelper.Remove(newItem)`) is an input.
/// The rest is pristine: the buy-once stacks of the same kind first (slots 0..39), then the first empty slot (0..39)
/// takes a copy, not favourited, buy-once, with the rest of the stack.
pub fn add_item_to_shop(shop: &mut [ItemRecord], sellback_removed: i32, new_item: ItemRecord) -> Result<(), usize> {
    if sellback_removed >= new_item.stack {
        return Ok(());
    }
    let mut num2 = new_item.stack - sellback_removed;
    if shop.len() < 39 {
        return Err(shop.len());
    }
    for i in 0..39 {
        if num2 <= 0 {
            break;
        }
        let s = shop[i];
        if s.buy_once != 0 && can_stack(s.type_, s.prefix, new_item.type_, new_item.prefix) {
            let num3 = num2.min(s.max_stack - s.stack);
            shop[i].stack += num3;
            num2 -= num3;
        }
    }
    for j in 0..39 {
        if num2 <= 0 {
            break;
        }
        if is_air(shop[j].type_, shop[j].stack) {
            let mut copy = new_item;
            copy.favorited = 0;
            copy.buy_once = 1;
            copy.stack = num2;
            shop[j] = copy;
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(t: i32, stack: i32, max: i32, buy_once: u8) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = stack;
        r.max_stack = max;
        r.buy_once = buy_once;
        r.prefix = 0;
        r
    }

    #[test]
    fn empty_and_fill_and_clone() {
        let mut items = vec![ItemRecord::new_item(); 4];
        assert!(is_empty(&items));
        items[2] = rec(8, 1, 999, 0);
        assert!(!is_empty(&items));
        let (copy, got) = clone_with_separate_items(&items);
        assert!(got && copy.len() == 4 && copy[2].type_ == 8);
        assert!(fill_with_empty_instances(&mut items));
        assert!(is_empty(&items));
    }

    #[test]
    fn resize_pads_with_air_or_names_the_null_slots() {
        let mut a = vec![ItemRecord::new_item(); 2];
        assert_eq!(resize(&mut a, 4, true), 4..4);
        let mut b = vec![ItemRecord::new_item(); 2];
        assert_eq!(resize(&mut b, 4, false), 2..4);
        assert_eq!(resize(&mut b, 1, false), 1..1);
        assert_eq!(b.len(), 1);
    }

    #[test]
    fn a_shop_stacks_buy_once_items_then_takes_an_empty_slot() {
        let mut shop = vec![ItemRecord::new_item(); 40];
        shop[0] = rec(8, 5, 10, 1);
        // 3 come back from the sellback helper, so 6 - 3 = 3 are added: 5 + 3 = 8 in slot 0.
        add_item_to_shop(&mut shop, 3, rec(8, 6, 10, 0)).unwrap();
        let s0 = shop[0].stack;
        assert_eq!(s0, 8);
        // 10 more: 2 fit into slot 0 (max 10), 8 go into the first empty slot as a buy-once copy.
        add_item_to_shop(&mut shop, 0, rec(8, 10, 10, 0)).unwrap();
        let (s0, s1, b1, f1) = (shop[0].stack, shop[1].stack, shop[1].buy_once, shop[1].favorited);
        assert_eq!((s0, s1, b1, f1), (10, 8, 1, 0));
    }
}
