//! The player's inventory as a view of the world-item pump (plan 72 10b-8 GrabItems fix 2, part A; the user's answers of
//! 2026-12-21: option B, of which this is the first half).
//!
//! The view is the player's `inventory[0..59]` followed by `bank4.item[0..40]`, one [`ItemRecord`] per row, packed by the host
//! before a grab with the same record packer the player pump uses for its item rows. `ItemSpace` and `CanPullItem` read it
//! ([`item_space_view`], over [`super::inventory::item_space`]), so they run natively. The rows a managed call changes are
//! written back by the host and the view is packed again after it (part A: `PickupItem` is still the managed service).

use std::cell::{Cell, RefCell};

use super::inventory::{item_space, ItemSpaceStatus, INVENTORY_SLOTS};
use super::world_native::{NativeDefaults, PickupRecorder};
use crate::item_record::ItemRecord;

/// The bank4 rows the view carries (`Chest.CreateBank`: 40 slots).
pub const GRAB_BANK_ROWS: usize = 40;
/// Inventory rows then bank rows.
pub const GRAB_VIEW_ROWS: usize = INVENTORY_SLOTS + GRAB_BANK_ROWS;

/// The rows of the view a native step changed since the host last wrote them back (bit per view row).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InvDirty {
    pub bits: [u64; 2],
}

impl InvDirty {
    pub fn mark(&mut self, row: usize) {
        if row < GRAB_VIEW_ROWS {
            self.bits[row >> 6] |= 1 << (row & 63);
        }
    }

    pub fn contains(&self, row: usize) -> bool {
        row < GRAB_VIEW_ROWS && self.bits[row >> 6] & (1 << (row & 63)) != 0
    }

    pub fn is_empty(&self) -> bool {
        self.bits == [0, 0]
    }
}

/// The grab call's flags that the view reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickFacts {
    pub remix: bool,
    pub use_void_bag: bool,
    pub void_vault: bool,
}

/// `ItemSpace(item)` over the view (pristine Player.cs 39544): the status, with the void bag and the void vault as the grab
/// call reports them. A lookup with no native copy is an error (the grab then runs managed).
pub fn item_space_view(inv: &[ItemRecord], item: &ItemRecord, f: PickFacts) -> Result<ItemSpaceStatus, i32> {
    assert!(inv.len() == GRAB_VIEW_ROWS, "the view has {GRAB_VIEW_ROWS} rows");
    let fault = Cell::new(0);
    let log = RefCell::new(Vec::new());
    let env = NativeDefaults::recording(
        f.remix,
        &fault,
        PickupRecorder { log: &log, my_player: true, use_void_bag: f.use_void_bag, void_vault: Some(f.void_vault) },
    );
    let status = item_space(&env, &inv[..INVENTORY_SLOTS], &inv[INVENTORY_SLOTS..], item);
    if fault.get() != 0 {
        return Err(fault.get());
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::defaults_table::VANILLA_ITEM_COUNT;
    use crate::item::registry;

    fn view() -> Vec<ItemRecord> {
        registry::set_item_count(VANILLA_ITEM_COUNT).unwrap();
        vec![ItemRecord::new_item(); GRAB_VIEW_ROWS]
    }

    fn facts() -> PickFacts {
        PickFacts { remix: false, use_void_bag: false, void_vault: false }
    }

    /// A record as `SetDefaults` makes it (the max stack and the stacking fields come from the defaults table).
    fn stack_of(t: i32, n: i32) -> ItemRecord {
        let fault = Cell::new(0);
        let env = NativeDefaults::new(false, &fault);
        let mut r = ItemRecord::new_item();
        crate::item::defaults::apply_defaults(&mut r, t, &env).unwrap();
        r.stack = n;
        r
    }

    #[test]
    fn item_space_reports_the_view_and_refuses_a_unique_item_already_held() {
        let mut inv = view();
        inv[7] = stack_of(3, 1);
        let s = item_space_view(&inv, &stack_of(3, 1), facts()).unwrap();
        assert!(s.can_take_item, "dirt stacks into the occupied slot");
        let mut unique = stack_of(3, 1);
        unique.unique_stack = 1;
        let s = item_space_view(&inv, &unique, facts()).unwrap();
        assert!(!s.can_take_item, "a unique item already held is refused");
    }

    #[test]
    fn a_full_inventory_refuses_a_plain_item_and_takes_a_coin_into_the_coin_slots() {
        let mut inv = view();
        for row in inv.iter_mut().take(50) {
            *row = stack_of(1, 1);
        }
        assert!(!item_space_view(&inv, &stack_of(3, 1), facts()).unwrap().can_take_item);
        assert!(item_space_view(&inv, &stack_of(71, 5), facts()).unwrap().can_take_item, "the free coin slots take coins");
    }

    #[test]
    fn a_full_inventory_reports_the_void_vault_when_it_is_enabled() {
        let mut inv = view();
        for row in inv.iter_mut().take(INVENTORY_SLOTS) {
            *row = stack_of(1, 1);
        }
        let f = PickFacts { void_vault: true, ..facts() };
        let s = item_space_view(&inv, &stack_of(3, 2), f).unwrap();
        assert!(s.can_take_item && s.item_is_going_to_void_vault);
        let s = item_space_view(&inv, &stack_of(3, 2), facts()).unwrap();
        assert!(!s.can_take_item, "without the vault the same item stays on the floor");
    }
}
