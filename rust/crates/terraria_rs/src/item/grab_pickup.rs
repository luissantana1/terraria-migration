//! `Player.PickupItem(item)` (pristine Player.cs 35387-35458) and the player's inventory view of the world-item pump
//! (plan 72 10b-8 GrabItems fix 2; the user's answers of 2026-12-21: option B, the effect queue).
//!
//! The view is the player's `inventory[0..59]` followed by `bank4.item[0..40]`, one [`ItemRecord`] per row, packed by the host
//! before a grab (the same record packer the player pump uses for its item rows). `ItemSpace` and `CanPullItem` read it
//! ([`super::inventory::item_space`]), and the pickup runs `GetItem` on it ([`super::inventory::get_item`], the ported copy:
//! not ported again). The rows a pickup changes are marked in [`InvDirty`]; the host writes them back to the managed
//! `Player.inventory` / `bank4` before any managed call of the same grab (order kept, see below).
//!
//! Order kept. A pickup is planned in one step: `get_item` makes its inventory changes and records its side effects (the
//! sounds, popups, logs, achievements, Lucy message: [`PickupEffect`], in the order pristine makes them) into the pick queue.
//! The pump then yields the queue one operation at a time, and each operation that reaches the managed side is a service
//! call. Before every such service the host writes the dirty inventory rows and the dirty world rows back and runs the
//! service, so a managed call always sees vanilla's state at that point, and each effect comes out in vanilla's order.
//! Operations: an effect ([`PK_EFFECT`], one service per effect, the record read from the queue), `Heal`, the mana star's
//! `statMana` block, the nebula levelup, `SyncItem`. The air and replace operations (`TurnToAir`, `ReplaceWith`) change the
//! world row natively at the place they occupy in the queue.
//!
//! No `Main.rand` draw (`GetItem` and `ItemSpace` draw none).

use std::cell::{Cell, RefCell};

use super::id_sets::NEBULA_PICKUP;
use super::inventory::{get_item, item_space, GetItemSettings, ItemSpaceStatus, LogTarget, INVENTORY_SLOTS};
use super::pump::{ITEM_ERR_UNSUPPORTED};
use super::world_native::{NativeDefaults, PickupEffect, PickupRecorder};
use crate::item_record::ItemRecord;

/// The bank4 rows the view carries (`Chest.CreateBank`: 40 slots).
pub const GRAB_BANK_ROWS: usize = 40;
/// Inventory rows then bank rows.
pub const GRAB_VIEW_ROWS: usize = INVENTORY_SLOTS + GRAB_BANK_ROWS;
/// The most operations one pickup queues (the effects of one `GetItem` plus its fixed steps).
pub const PICK_OPS: usize = 24;

/// Operation kinds (`PickOp::kind`).
pub const PK_EFFECT: i32 = 1;
pub const PK_HEAL: i32 = 2;
pub const PK_MANA: i32 = 3;
pub const PK_NEBULA: i32 = 4;
pub const PK_AIR: i32 = 5;
pub const PK_REPLACE: i32 = 6;
pub const PK_SYNC: i32 = 7;

/// Effect kinds of a [`PK_EFFECT`] operation (`ints[0]`).
pub const EF_SOUND: i32 = 1;
pub const EF_LOG: i32 = 2;
pub const EF_POPUP: i32 = 3;
pub const EF_NOTIFY: i32 = 4;
pub const EF_LUCY: i32 = 5;

/// The rows of the view the pickup or a pull changed since the last write-back (bit per view row).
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

/// One queued operation. `ints` carry the kind's values (an effect's kind and its ints, a heal's amount, ...); `record` is
/// the item an effect or a replace uses.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PickOp {
    pub kind: i32,
    pub ints: [i32; 5],
    pub record: ItemRecord,
}

impl Default for PickOp {
    fn default() -> Self {
        PickOp { kind: 0, ints: [0; 5], record: ItemRecord::new_item() }
    }
}

/// The queue of one pickup. The host keeps it in its own buffer for the whole grab (it is not part of the item state).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PickQueue {
    pub len: i32,
    pub pos: i32,
    pub ops: [PickOp; PICK_OPS],
}

impl Default for PickQueue {
    fn default() -> Self {
        PickQueue { len: 0, pos: 0, ops: [PickOp::default(); PICK_OPS] }
    }
}

/// The grab call's flags that the pickup and the view read (the rest of the grab flags are in `world_grab`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickFacts {
    pub remix: bool,
    pub use_void_bag: bool,
    pub void_vault: bool,
}

fn push(q: &mut PickQueue, kind: i32, ints: [i32; 5], record: ItemRecord) -> Result<(), i32> {
    let k = q.len as usize;
    if k >= PICK_OPS {
        return Err(ITEM_ERR_UNSUPPORTED);
    }
    q.ops[k] = PickOp { kind, ints, record };
    q.len += 1;
    Ok(())
}

fn sound(q: &mut PickQueue, id: i32) -> Result<(), i32> {
    push(q, PK_EFFECT, [EF_SOUND, id, 0, 0, 0], ItemRecord::new_item())
}

fn effect(q: &mut PickQueue, e: PickupEffect) -> Result<(), i32> {
    match e {
        PickupEffect::Sound(id) => sound(q, id),
        PickupEffect::Log { target, slot, context, count } => {
            let void = (target == LogTarget::Void) as i32;
            push(q, PK_EFFECT, [EF_LOG, void, slot as i32, context, count], ItemRecord::new_item())
        }
        PickupEffect::Popup { item, count, long_text, void } => {
            push(q, PK_EFFECT, [EF_POPUP, count, long_text as i32, void as i32, 0], item)
        }
        PickupEffect::Notify { item, count } => {
            let has = count.is_some() as i32;
            push(q, PK_EFFECT, [EF_NOTIFY, has, count.unwrap_or(0), 0, 0], item)
        }
        PickupEffect::LucyAxe => push(q, PK_EFFECT, [EF_LUCY, 0, 0, 0, 0], ItemRecord::new_item()),
    }
}

/// Plans `PickupItem(item)` for the player whose view is `inv` (`GRAB_VIEW_ROWS` rows). The queue is replaced. The view is
/// changed only when the whole plan succeeds (the rows that changed are marked in `changed`).
pub fn plan_pickup(q: &mut PickQueue, inv: &mut [ItemRecord], item: &ItemRecord, f: PickFacts, changed: &mut InvDirty) -> Result<(), i32> {
    assert!(inv.len() == GRAB_VIEW_ROWS, "the view has {GRAB_VIEW_ROWS} rows");
    *q = PickQueue::default();
    let t = item.type_;
    if NEBULA_PICKUP.get(t) != 0 {
        // pristine: sound; num = buffType; TurnToAir(); NebulaLevelup or SendData(102); SyncItem().
        sound(q, 7)?;
        push(q, PK_AIR, [0; 5], ItemRecord::new_item())?;
        push(q, PK_NEBULA, [item.buff_type, 0, 0, 0, 0], ItemRecord::new_item())?;
        return push(q, PK_SYNC, [0; 5], ItemRecord::new_item());
    }
    if t == 58 || t == 1734 || t == 1867 {
        // pristine: sound 7; Heal(20); TurnToAir(); SyncItem().
        sound(q, 7)?;
        push(q, PK_HEAL, [20, 0, 0, 0, 0], ItemRecord::new_item())?;
        push(q, PK_AIR, [0; 5], ItemRecord::new_item())?;
        return push(q, PK_SYNC, [0; 5], ItemRecord::new_item());
    }
    if t == 184 || t == 1735 || t == 1868 || t == 4143 {
        // pristine: sound 7; statMana += 100 (or 50 for 4143) with TryApplyManaHeat and ManaEffect; clamp; TurnToAir(); SyncItem().
        let amount = if t == 4143 { 50 } else { 100 };
        sound(q, 7)?;
        push(q, PK_MANA, [amount, 0, 0, 0, 0], ItemRecord::new_item())?;
        push(q, PK_AIR, [0; 5], ItemRecord::new_item())?;
        return push(q, PK_SYNC, [0; 5], ItemRecord::new_item());
    }
    // The GetItem branch: `stack = stack; item = GetItem(inner, PickupItemFromWorld); ReplaceWith(item); if (stack changed) SyncItem()`.
    let stack = item.stack;
    let fault = Cell::new(0);
    let log = RefCell::new(Vec::new());
    let mut work = inv.to_vec();
    let left = {
        let mut env = NativeDefaults::recording(
            f.remix,
            &fault,
            PickupRecorder { log: &log, my_player: true, use_void_bag: f.use_void_bag, void_vault: Some(f.void_vault) },
        );
        let (inventory, bank) = work.split_at_mut(INVENTORY_SLOTS);
        get_item(&mut env, inventory, bank, *item, GetItemSettings::PICKUP_ITEM_FROM_WORLD).map_err(|_| ITEM_ERR_UNSUPPORTED)?
    };
    if fault.get() != 0 {
        return Err(fault.get());
    }
    for e in log.into_inner() {
        effect(q, e)?;
    }
    push(q, PK_REPLACE, [0; 5], left)?;
    if left.stack != stack {
        push(q, PK_SYNC, [0; 5], ItemRecord::new_item())?;
    }
    for (row, (new, old)) in work.iter().zip(inv.iter()).enumerate() {
        if new != old {
            changed.mark(row);
        }
    }
    inv.copy_from_slice(&work);
    Ok(())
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
    use crate::item::pump::ItemState;
    use crate::item::registry;

    fn air() -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = 0;
        r.stack = 0;
        r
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

    fn view() -> Vec<ItemRecord> {
        registry::set_item_count(VANILLA_ITEM_COUNT).unwrap();
        (0..GRAB_VIEW_ROWS).map(|_| air()).collect()
    }

    fn kinds(q: &PickQueue) -> Vec<i32> {
        (0..q.len as usize).map(|k| q.ops[k].kind).collect()
    }

    fn effects(q: &PickQueue) -> Vec<i32> {
        (0..q.len as usize).filter(|&k| q.ops[k].kind == PK_EFFECT).map(|k| q.ops[k].ints[0]).collect()
    }

    fn facts() -> PickFacts {
        PickFacts { remix: false, use_void_bag: false, void_vault: false }
    }

    #[test]
    fn an_item_picked_into_an_empty_slot_is_changed_in_the_view_and_synced() {
        let mut inv = view();
        let mut q = PickQueue::default();
        let mut changed = InvDirty::default();
        plan_pickup(&mut q, &mut inv, &stack_of(3, 1), facts(), &mut changed).unwrap();
        // Dirt is a placeable block (use style 1): the first empty slot of the first ten takes it, row 0.
        assert_eq!({ inv[0].type_ }, 3);
        assert_eq!({ inv[0].stack }, 1);
        assert!(changed.contains(0));
        assert_eq!(changed.bits.iter().map(|w| w.count_ones()).sum::<u32>(), 1, "only the slot it went to changed");
        assert!(effects(&q).contains(&EF_POPUP), "the pickup pops its text");
        // The row ends as air with a sync: REPLACE(air) then SYNC.
        let n = q.len as usize;
        assert_eq!(q.ops[n - 2].kind, PK_REPLACE);
        assert_eq!({ q.ops[n - 2].record.stack }, 0);
        assert_eq!(q.ops[n - 1].kind, PK_SYNC);
    }

    #[test]
    fn a_stack_merges_into_the_occupied_slot_and_the_row_is_replaced_with_what_is_left() {
        let mut inv = view();
        inv[5] = stack_of(3, 10);
        let mut q = PickQueue::default();
        let mut changed = InvDirty::default();
        plan_pickup(&mut q, &mut inv, &stack_of(3, 4), facts(), &mut changed).unwrap();
        assert_eq!({ inv[5].stack }, 14);
        assert!(changed.contains(5));
        assert_eq!(changed.bits.iter().map(|w| w.count_ones()).sum::<u32>(), 1);
        assert_eq!(kinds(&q).last(), Some(&PK_SYNC));
    }

    #[test]
    fn a_full_inventory_refuses_a_plain_item_but_coins_still_go_in() {
        let mut inv = view();
        for row in inv.iter_mut().take(50) {
            *row = stack_of(1, 1);
        }
        inv[58] = stack_of(1, 1);
        // A plain item: nothing changes, the row is replaced with the same item and no sync follows.
        let mut q = PickQueue::default();
        let mut changed = InvDirty::default();
        plan_pickup(&mut q, &mut inv, &stack_of(3, 1), facts(), &mut changed).unwrap();
        assert!(changed.is_empty());
        assert!(!kinds(&q).contains(&PK_SYNC), "a refused pickup does not sync");
        assert!(effects(&q).is_empty());
        // A copper coin: the free coin slot (53) takes it, and the row becomes air with a sync.
        let mut q = PickQueue::default();
        let mut changed = InvDirty::default();
        plan_pickup(&mut q, &mut inv, &stack_of(71, 5), facts(), &mut changed).unwrap();
        assert_eq!({ inv[53].type_ }, 71);
        assert!(changed.contains(53));
        assert_eq!(kinds(&q).last(), Some(&PK_SYNC));
    }

    #[test]
    fn a_full_inventory_sends_a_plain_item_to_the_void_vault_when_it_is_enabled() {
        let mut inv = view();
        for row in inv.iter_mut().take(INVENTORY_SLOTS) {
            *row = stack_of(1, 1);
        }
        let mut q = PickQueue::default();
        let mut changed = InvDirty::default();
        let f = PickFacts { void_vault: true, ..facts() };
        plan_pickup(&mut q, &mut inv, &stack_of(3, 2), f, &mut changed).unwrap();
        // The bank's first row is view row 59 (bank4.item[0]).
        assert_eq!({ inv[INVENTORY_SLOTS].type_ }, 3);
        assert!(changed.contains(INVENTORY_SLOTS));
        assert!((0..INVENTORY_SLOTS).all(|r| !changed.contains(r)), "the inventory is full and unchanged");
        // Without the vault the same item stays on the floor.
        let mut inv = view();
        for row in inv.iter_mut().take(INVENTORY_SLOTS) {
            *row = stack_of(1, 1);
        }
        let mut q = PickQueue::default();
        let mut changed = InvDirty::default();
        plan_pickup(&mut q, &mut inv, &stack_of(3, 2), facts(), &mut changed).unwrap();
        assert!(changed.is_empty());
    }

    #[test]
    fn a_heart_heals_then_turns_to_air_and_syncs() {
        let mut inv = view();
        let mut q = PickQueue::default();
        let mut changed = InvDirty::default();
        plan_pickup(&mut q, &mut inv, &stack_of(58, 1), facts(), &mut changed).unwrap();
        let ks: Vec<i32> = (0..q.len as usize).map(|k| q.ops[k].kind).collect();
        assert_eq!(ks, vec![PK_EFFECT, PK_HEAL, PK_AIR, PK_SYNC]);
        assert_eq!(q.ops[0].ints[1], 7, "the heart plays sound 7 first");
        assert_eq!(q.ops[1].ints[0], 20, "Heal(20)");
        assert!(changed.is_empty(), "the heart does not go into the inventory");
    }

    #[test]
    fn a_mana_star_adds_its_mana_then_turns_to_air_and_syncs() {
        let mut inv = view();
        let mut q = PickQueue::default();
        let mut changed = InvDirty::default();
        plan_pickup(&mut q, &mut inv, &stack_of(184, 1), facts(), &mut changed).unwrap();
        let ks: Vec<i32> = (0..q.len as usize).map(|k| q.ops[k].kind).collect();
        assert_eq!(ks, vec![PK_EFFECT, PK_MANA, PK_AIR, PK_SYNC]);
        assert_eq!(q.ops[1].ints[0], 100);
        plan_pickup(&mut q, &mut inv, &stack_of(4143, 1), facts(), &mut changed).unwrap();
        assert_eq!(q.ops[1].ints[0], 50, "the fairy's mana is 50");
    }

    #[test]
    fn the_host_layout_of_the_grab_buffers_is_pinned() {
        // ClearGrabDirty and FlushGrabView (ItemBridge.cs) read the dirty set at `grab_inv`; the queue's ops are read at 8 with
        // the record at 24 of each op (NativePickOp). A change here needs the C# constants and trs_item_grab_layout checked.
        assert_eq!(std::mem::offset_of!(PickQueue, ops), 8);
        assert_eq!(std::mem::offset_of!(PickOp, record), 24);
        assert_eq!(std::mem::offset_of!(ItemState, grab_inv), 808);
        assert_eq!(std::mem::size_of::<ItemState>(), 824);
        assert_eq!(std::mem::size_of::<ItemRecord>(), 262);
        assert_eq!((PICK_OPS, GRAB_VIEW_ROWS), (24, 99));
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
}
