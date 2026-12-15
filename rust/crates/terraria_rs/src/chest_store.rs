//! The native chest store (plan 70 8d2e part A; decisions 41-44, design D1 of the plan's section (b)).
//!
//! The store holds the world chests (`Main.chest[0..8000]`): for each, the index, x, y, the name (`MaxNameLength` 20 UTF-16
//! units), flags, the item rows (`ItemRecord`, 262 bytes each, plus a presence byte: vanilla's `item[i]` may be null before
//! `FillWithEmptyInstances`), an epoch (bumped by native writes) and a 256-bit dirty mask (rows a native write changed and
//! the managed handle has not applied yet). A coordinate map mirrors `Chest._chestsByCoords` (Chest.cs 86) with the same
//! keys and the same remove rule (remove the key of the chest's own x and y).
//!
//! Who writes what (part A, no behaviour change):
//! - managed to store: the managed `Chest` (rewriter mode `chest-handle`) pushes a chest's rows and name at each flush
//!   (`trs_chest_put`, the rows that differ are replaced; the epoch and dirty mask are not touched), and the registry hooks
//!   create, replace, resize and remove entries (`trs_chest_assign`, `trs_chest_remove`, `trs_chest_clear`);
//! - store to managed: a native write (`trs_chest_native_set_item`, used by the census fixture and by tests) sets the row,
//!   bumps the epoch and sets the dirty bit; the managed getter takes the dirty rows (`trs_chest_take_dirty`) and applies
//!   them to the same `Item` objects.
//!
//! The banks (plan 70 8d2e part B; `Player.bank` to `bank4`) are entries of the same table, under keys above the world
//! range: `bank_key(slot, bank)` = `WORLD_CHESTS + 4 * slot + bank` (bank 0 piggy, 1 safe, 2 defender's forge, 3 void
//! vault). A bank entry has x = y = 0, flags BANK, and no coordinate key. The C# side (`ChestBridge`) binds a bank to its
//! player's slot and occupant id; the store keeps no occupant (a new occupant is re-assigned in full by the bridge).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::ffi_slice::{is_bad, slice, slice_mut};
use crate::item_record::ItemRecord;

/// `Main.chest.Length` (Main.cs 1710).
pub const WORLD_CHESTS: usize = 8000;
/// `Chest.AbsoluteMaxItemsWeCanEverReachInAChestForNow` (Chest.cs 26-ish; 200 in pristine).
pub const MAX_ITEMS: usize = 200;
/// `Chest.MaxNameLength` (Chest.cs 64).
pub const NAME_LEN: usize = 20;
/// 200 rows fit in four 64-bit words.
pub const DIRTY_WORDS: usize = 4;
/// Player slots that can hold a bank (`Main.player` has 255 entries, as the native walk).
pub const BANK_SLOTS: usize = 255;
/// Banks per player: `Player.bank`, `bank2`, `bank3`, `bank4`.
pub const BANKS: usize = 4;
/// The first bank key (`WORLD_CHESTS`); the table holds the world chests, then the banks.
pub const BANK_BASE: i32 = WORLD_CHESTS as i32;
/// Every key the table holds: the world chests and every bank of every slot.
pub const KEYS: usize = WORLD_CHESTS + BANK_SLOTS * BANKS;
/// The void vault's bank number (`Player.bank4`, the fourth bank).
pub const BANK_VOID: i32 = 3;
/// `ChestRec.flags` bit 0: the entry is a bank (`Chest.bankChest`).
pub const FLAG_BANK: u8 = 1;

pub const OK: i32 = 0;
/// The index is outside `0..WORLD_CHESTS`.
pub const ERR_INDEX: i32 = -1;
/// No entry at the index.
pub const ERR_ABSENT: i32 = -2;
/// A row count, a slot or a name length does not fit the store.
pub const ERR_SIZE: i32 = -3;
/// A slot is outside the chest's rows.
pub const ERR_SLOT: i32 = -4;
/// A null pointer with a positive count, or a negative count.
pub const ERR_ARG: i32 = -5;

/// The key of bank `bank` (0..4) of player slot `slot` (0..255), or `ERR_INDEX`.
pub fn bank_key(slot: i32, bank: i32) -> Result<i32, i32> {
    if slot < 0 || slot as usize >= BANK_SLOTS || bank < 0 || bank as usize >= BANKS {
        Err(ERR_INDEX)
    } else {
        Ok(BANK_BASE + slot * BANKS as i32 + bank)
    }
}

/// One world chest. `items.len()` is the chest's `maxItems` (the managed array length).
#[derive(Clone, Debug)]
pub struct ChestRec {
    pub index: i32,
    pub x: i32,
    pub y: i32,
    pub flags: u8,
    pub name_len: u8,
    pub name: [u16; NAME_LEN],
    pub items: Vec<ItemRecord>,
    /// 0 where the managed `item[i]` is null.
    pub present: Vec<u8>,
    pub epoch: u32,
    pub dirty: [u64; DIRTY_WORDS],
}

/// The fixed-layout answer to `trs_chest_info` (8 words, 32 bytes; the C# mirror is `ChestInfoC`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChestInfoC {
    pub x: i32,
    pub y: i32,
    pub max_items: i32,
    pub flags: i32,
    pub name_len: i32,
    pub present: i32,
    pub epoch: u32,
    pub dirty: i32,
}

#[derive(Debug)]
pub struct ChestStore {
    chests: Vec<Option<ChestRec>>,
    coords: HashMap<(i32, i32), i32>,
    count: usize,
}

impl Default for ChestStore {
    fn default() -> Self {
        Self::new()
    }
}

fn slot_index(index: i32) -> Result<usize, i32> {
    if index < 0 || index as usize >= KEYS {
        Err(ERR_INDEX)
    } else {
        Ok(index as usize)
    }
}

impl ChestStore {
    pub fn new() -> Self {
        ChestStore { chests: vec![None; KEYS], coords: HashMap::new(), count: 0 }
    }

    /// `Chest.Assign` (Chest.cs 106): the entry at `index` is replaced, and the coordinate key is set. The rows and the
    /// name are the full managed state at the call.
    pub fn assign(
        &mut self,
        index: i32,
        x: i32,
        y: i32,
        flags: u8,
        items: &[ItemRecord],
        present: &[u8],
        name: &[u16],
    ) -> Result<(), i32> {
        let i = slot_index(index)?;
        if items.len() > MAX_ITEMS || items.len() != present.len() {
            return Err(ERR_SIZE);
        }
        if name.len() > NAME_LEN {
            return Err(ERR_SIZE);
        }
        let mut rec = ChestRec {
            index,
            x,
            y,
            flags,
            name_len: name.len() as u8,
            name: [0; NAME_LEN],
            items: items.to_vec(),
            present: present.to_vec(),
            epoch: 0,
            dirty: [0; DIRTY_WORDS],
        };
        rec.name[..name.len()].copy_from_slice(name);
        if let Some(old) = &self.chests[i] {
            rec.epoch = old.epoch.wrapping_add(1);
        } else {
            self.count += 1;
        }
        self.chests[i] = Some(rec);
        if (index as usize) < WORLD_CHESTS {
            self.coords.insert((x, y), index);
        }
        Ok(())
    }

    /// The managed flush of one chest (rows and name): a row that differs is replaced, and the number of replaced rows is
    /// returned. A row whose dirty bit is set (a native write the managed side has not applied yet) is NOT replaced: the
    /// flush must never overwrite a native write with a stale managed row, so such a row stays dirty and the census finds
    /// the difference. The epoch and the dirty mask are the native side's and are not touched. Absent entries are an error
    /// (the managed side only flushes chests it has assigned).
    pub fn put(&mut self, index: i32, items: &[ItemRecord], present: &[u8], name: &[u16]) -> Result<i32, i32> {
        let i = slot_index(index)?;
        let Some(rec) = self.chests[i].as_mut() else {
            return Err(ERR_ABSENT);
        };
        if items.len() != rec.items.len() || present.len() != rec.present.len() || name.len() > NAME_LEN {
            return Err(ERR_SIZE);
        }
        let mut changed = 0;
        for j in 0..items.len() {
            let dirty = rec.dirty[j / 64] & (1u64 << (j % 64)) != 0;
            if dirty {
                continue;
            }
            if rec.items[j] != items[j] || rec.present[j] != present[j] {
                rec.items[j] = items[j];
                rec.present[j] = present[j];
                changed += 1;
            }
        }
        if rec.name_len as usize != name.len() || rec.name[..name.len()] != *name {
            rec.name = [0; NAME_LEN];
            rec.name[..name.len()].copy_from_slice(name);
            rec.name_len = name.len() as u8;
        }
        Ok(changed)
    }

    /// `Chest.RemoveChest` (Chest.cs 126): the entry goes, and the coordinate key of the chest's own x and y is removed
    /// (vanilla removes the key whatever it maps to). An absent entry is not an error.
    pub fn remove(&mut self, index: i32) -> Result<(), i32> {
        let i = slot_index(index)?;
        if let Some(rec) = self.chests[i].take() {
            if (index as usize) < WORLD_CHESTS {
                self.coords.remove(&(rec.x, rec.y));
            }
            self.count -= 1;
        }
        Ok(())
    }

    /// `Chest.Clear` (Chest.cs 92): every entry and key goes.
    pub fn clear(&mut self) {
        for c in self.chests.iter_mut() {
            *c = None;
        }
        self.coords.clear();
        self.count = 0;
    }

    /// `Chest.Resize` (Chest.cs 112): the managed array was replaced; the caller passes the new full rows (the flush after
    /// the resize), so the store only checks the count and bumps the epoch.
    pub fn resized(&mut self, index: i32, items: &[ItemRecord], present: &[u8]) -> Result<(), i32> {
        let i = slot_index(index)?;
        let Some(rec) = self.chests[i].as_mut() else {
            return Err(ERR_ABSENT);
        };
        if items.len() > MAX_ITEMS || items.len() != present.len() {
            return Err(ERR_SIZE);
        }
        rec.items = items.to_vec();
        rec.present = present.to_vec();
        rec.dirty = [0; DIRTY_WORDS];
        rec.epoch = rec.epoch.wrapping_add(1);
        Ok(())
    }

    pub fn find(&self, x: i32, y: i32) -> i32 {
        self.coords.get(&(x, y)).copied().unwrap_or(-1)
    }

    /// `Chest.CanDestroyChest(x, y)` (Chest.cs 603-617, plan 70 8d2e part F): true when no chest is at (x, y) (the coordinate map
    /// misses, vanilla's `return true`); else false when a row that is present (`item[i] != null`) holds an item (type > 0 and
    /// stack > 0) among the chest's `maxItems` rows.
    pub fn can_destroy(&self, x: i32, y: i32) -> bool {
        let Ok(rec) = self.get(self.find(x, y)) else {
            return true;
        };
        !rec.items.iter().zip(rec.present.iter()).any(|(it, &p)| p != 0 && it.type_ > 0 && it.stack > 0)
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn get(&self, index: i32) -> Result<&ChestRec, i32> {
        let i = slot_index(index)?;
        self.chests[i].as_ref().ok_or(ERR_ABSENT)
    }

    /// A native write to one row: the row, the presence and the dirty bit; the epoch goes up.
    pub fn native_set(&mut self, index: i32, slot: i32, record: ItemRecord, present: u8) -> Result<(), i32> {
        let i = slot_index(index)?;
        let Some(rec) = self.chests[i].as_mut() else {
            return Err(ERR_ABSENT);
        };
        if slot < 0 || slot as usize >= rec.items.len() {
            return Err(ERR_SLOT);
        }
        let s = slot as usize;
        rec.items[s] = record;
        rec.present[s] = present;
        rec.dirty[s / 64] |= 1u64 << (s % 64);
        rec.epoch = rec.epoch.wrapping_add(1);
        Ok(())
    }

    pub fn dirty_count(&self, index: i32) -> i32 {
        match self.get(index) {
            Ok(rec) => rec.dirty.iter().map(|w| w.count_ones() as i32).sum(),
            Err(_) => 0,
        }
    }

    /// The dirty rows in slot order; the mask is cleared.
    pub fn take_dirty(&mut self, index: i32) -> Result<Vec<i32>, i32> {
        let i = slot_index(index)?;
        let Some(rec) = self.chests[i].as_mut() else {
            return Err(ERR_ABSENT);
        };
        let mut out = Vec::new();
        for (w, word) in rec.dirty.iter_mut().enumerate() {
            let mut bits = *word;
            while bits != 0 {
                let b = bits.trailing_zeros() as usize;
                out.push((w * 64 + b) as i32);
                bits &= bits - 1;
            }
            *word = 0;
        }
        Ok(out)
    }

    /// The row and presence of one bank slot (part B): `None` when the bank has no entry.
    pub fn bank_row(&self, slot: i32, bank: i32, row: i32) -> Option<(ItemRecord, u8)> {
        let key = bank_key(slot, bank).ok()?;
        let rec = self.get(key).ok()?;
        if row < 0 || row as usize >= rec.items.len() {
            return None;
        }
        Some((rec.items[row as usize], rec.present[row as usize]))
    }

    /// The row count of one bank (part B), 0 when the bank has no entry.
    pub fn bank_len(&self, slot: i32, bank: i32) -> usize {
        match bank_key(slot, bank).ok().and_then(|k| self.get(k).ok()) {
            Some(rec) => rec.items.len(),
            None => 0,
        }
    }

    pub fn info(&self, index: i32) -> Result<ChestInfoC, i32> {
        let rec = self.get(index)?;
        Ok(ChestInfoC {
            x: rec.x,
            y: rec.y,
            max_items: rec.items.len() as i32,
            flags: rec.flags as i32,
            name_len: rec.name_len as i32,
            present: rec.present.iter().filter(|&&p| p != 0).count() as i32,
            epoch: rec.epoch,
            dirty: rec.dirty.iter().map(|w| w.count_ones() as i32).sum(),
        })
    }
}

fn store() -> MutexGuard<'static, ChestStore> {
    static STORE: OnceLock<Mutex<ChestStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(ChestStore::new())).lock().unwrap_or_else(|e| e.into_inner())
}

/// Native readers (plan 70 8d2e part B): the row and presence of bank `bank` of player `slot`, `None` when absent.
/// Readers are the sim's units (u30, u14, u37) and the loot bridge; the managed side keeps the rows current by flushing
/// (`ChestBridge`) before each native walk segment.
pub fn bank_row(slot: i32, bank: i32, row: i32) -> Option<(ItemRecord, u8)> {
    store().bank_row(slot, bank, row)
}

/// Test helper (plan 70 8d2e B7): sets the rows of bank `bank` of player `slot` in the global store (all present).
#[cfg(test)]
pub fn test_set_bank(slot: i32, bank: i32, items: &[ItemRecord]) {
    let key = bank_key(slot, bank).expect("bank key");
    let present = vec![1u8; items.len()];
    store().assign(key, 0, 0, FLAG_BANK, items, &present, &[]).expect("assign bank");
}

/// Test helper (plan 70 8d2e B7): removes the entry of bank `bank` of player `slot` from the global store.
#[cfg(test)]
pub fn test_clear_bank(slot: i32, bank: i32) {
    let key = bank_key(slot, bank).expect("bank key");
    let _ = store().remove(key);
}

/// The row count of bank `bank` of player `slot` (0 when the bank has no entry).
pub fn bank_len(slot: i32, bank: i32) -> usize {
    store().bank_len(slot, bank)
}

/// Native container rows (plan 70 8d2e part D): the row and presence of `slot` of store entry `key` (a world chest, or a bank
/// key as `snapshot::container_key` gives it). `None` when the entry or the row does not exist.
pub fn container_row(key: i32, slot: i32) -> Option<(ItemRecord, u8)> {
    let guard = store();
    let rec = guard.get(key).ok()?;
    if slot < 0 || slot as usize >= rec.items.len() {
        return None;
    }
    Some((rec.items[slot as usize], rec.present[slot as usize]))
}

/// The row count of store entry `key` (0 when the entry does not exist).
pub fn container_len(key: i32) -> usize {
    store().get(key).map(|r| r.items.len()).unwrap_or(0)
}

/// A native write of one row of store entry `key` (plan 70 8d2e part D): the row, presence and dirty bit are set, and the
/// managed handle applies the row on its next read (`ChestBridge`).
pub fn container_set(key: i32, slot: i32, record: ItemRecord, present: u8) -> Result<(), i32> {
    store().native_set(key, slot, record, present)
}

/// Runs `f` on the store (plan 70 8d2e part C): the snapshot's container section reads its rows and name here.
pub fn with_store<R>(f: impl FnOnce(&ChestStore) -> R) -> R {
    f(&store())
}

fn shop_store() -> MutexGuard<'static, Vec<ItemRecord>> {
    static SHOP_ROWS: OnceLock<Mutex<Vec<ItemRecord>>> = OnceLock::new();
    SHOP_ROWS.get_or_init(|| Mutex::new(Vec::new())).lock().unwrap_or_else(|e| e.into_inner())
}

/// The open NPC shop's rows (plan 70 8d5c-2): `shop[npcShop].item` as the host pushed them with the snapshot this tick
/// (`trs_sim_snapshot_push_container`). Empty when no shop is open (`chest == -1` and `npcShop > 0` are the push's gate).
pub fn set_shop_rows(rows: &[ItemRecord]) {
    let mut guard = shop_store();
    guard.clear();
    guard.extend_from_slice(rows);
}

/// The open NPC shop's `shopCustomPrice` per row (plan 70 8d5d, decision 68), as the host pushed them with the rows.
fn shop_custom_store() -> MutexGuard<'static, crate::sim::snapshot::ShopCustomPrices> {
    static SHOP_CUSTOM: OnceLock<Mutex<crate::sim::snapshot::ShopCustomPrices>> = OnceLock::new();
    SHOP_CUSTOM.get_or_init(|| Mutex::new(crate::sim::snapshot::ShopCustomPrices::none())).lock().unwrap_or_else(|e| e.into_inner())
}

/// Sets the open NPC shop's custom prices (plan 70 8d5d); [`crate::sim::snapshot::ShopCustomPrices::none`] when no shop is open.
pub fn set_shop_custom(custom: crate::sim::snapshot::ShopCustomPrices) {
    *shop_custom_store() = custom;
}

/// The `shopCustomPrice` of row `slot` of the open NPC shop (`None` when the row has none, or no shop is open).
pub fn shop_custom_price(slot: i32) -> Option<i32> {
    usize::try_from(slot).ok().and_then(|k| shop_custom_store().price(k))
}

/// Row `slot` of the open NPC shop (`None` when no shop is open or the slot is past its rows).
pub fn shop_row(slot: i32) -> Option<ItemRecord> {
    usize::try_from(slot).ok().and_then(|i| shop_store().get(i).copied())
}

/// The row count of the open NPC shop (0 when no shop is open).
pub fn shop_len() -> usize {
    shop_store().len()
}

/// `trs_chest_layout`: writes `[size of ItemRecord, WORLD_CHESTS, MAX_ITEMS, NAME_LEN, DIRTY_WORDS * 64]` and returns the
/// number of words written. The C# side compares them before it uses the store.
#[no_mangle]
pub extern "C" fn trs_chest_layout(out: *mut i32, cap: i32) -> i32 {
    crate::guard(|| {
        let words = [
            std::mem::size_of::<ItemRecord>() as i32,
            WORLD_CHESTS as i32,
            MAX_ITEMS as i32,
            NAME_LEN as i32,
            (DIRTY_WORDS * 64) as i32,
        ];
        if out.is_null() || cap < words.len() as i32 {
            return ERR_ARG;
        }
        unsafe { slice_mut(out, words.len()).copy_from_slice(&words) };
        words.len() as i32
    })
}

/// `trs_chest_reset`: every entry and key goes (`Chest.Clear`).
#[no_mangle]
pub extern "C" fn trs_chest_reset() -> i32 {
    crate::guard(|| {
        store().clear();
        OK
    })
}

/// `trs_chest_assign`: the full state of one chest (`Chest.Assign`, `Chest.Resize` and the first flush of a new entry).
#[no_mangle]
pub extern "C" fn trs_chest_assign(
    index: i32,
    x: i32,
    y: i32,
    flags: i32,
    count: i32,
    items: *const ItemRecord,
    present: *const u8,
    name: *const u16,
    name_len: i32,
) -> i32 {
    crate::guard(|| {
        if count < 0 || name_len < 0 || is_bad(items, count) || is_bad(present, count) || is_bad(name, name_len) {
            return ERR_ARG;
        }
        let items = unsafe { slice(items, count as usize) };
        let present = unsafe { slice(present, count as usize) };
        let name = unsafe { slice(name, name_len as usize) };
        match store().assign(index, x, y, flags as u8, items, present, name) {
            Ok(()) => OK,
            Err(e) => e,
        }
    })
}

/// `trs_chest_put`: the managed flush of one entry. Returns the number of rows that changed, or an error below zero.
#[no_mangle]
pub extern "C" fn trs_chest_put(
    index: i32,
    items: *const ItemRecord,
    present: *const u8,
    count: i32,
    name: *const u16,
    name_len: i32,
) -> i32 {
    crate::guard(|| {
        if count < 0 || name_len < 0 || is_bad(items, count) || is_bad(present, count) || is_bad(name, name_len) {
            return ERR_ARG;
        }
        let items = unsafe { slice(items, count as usize) };
        let present = unsafe { slice(present, count as usize) };
        let name = unsafe { slice(name, name_len as usize) };
        match store().put(index, items, present, name) {
            Ok(n) => n,
            Err(e) => e,
        }
    })
}

/// `trs_chest_remove` (`Chest.RemoveChest`).
#[no_mangle]
pub extern "C" fn trs_chest_remove(index: i32) -> i32 {
    crate::guard(|| match store().remove(index) {
        Ok(()) => OK,
        Err(e) => e,
    })
}

/// `trs_chest_resized`: the rows of a chest whose managed array was resized.
#[no_mangle]
pub extern "C" fn trs_chest_resized(index: i32, items: *const ItemRecord, present: *const u8, count: i32) -> i32 {
    crate::guard(|| {
        if count < 0 || is_bad(items, count) || is_bad(present, count) {
            return ERR_ARG;
        }
        let items = unsafe { slice(items, count as usize) };
        let present = unsafe { slice(present, count as usize) };
        match store().resized(index, items, present) {
            Ok(()) => OK,
            Err(e) => e,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_chest_count() -> i32 {
    crate::guard(|| store().count() as i32)
}

#[no_mangle]
pub extern "C" fn trs_chest_find(x: i32, y: i32) -> i32 {
    crate::guard(|| store().find(x, y))
}

/// `trs_chest_can_destroy` (plan 70 8d2e part F): `Chest.CanDestroyChest(x, y)` over the native store, 1 or 0. Answers the
/// smart cursor's chest query natively (the host query 201012 is retired). The caller flushes the managed rows first
/// (`ChestBridge.BeforeNative`).
#[no_mangle]
pub extern "C" fn trs_chest_can_destroy(x: i32, y: i32) -> i32 {
    crate::guard(|| i32::from(store().can_destroy(x, y)))
}

/// `trs_chest_info`: the fixed fields of one entry (`ChestInfoC`); an absent entry is `ERR_ABSENT`.
#[no_mangle]
pub extern "C" fn trs_chest_info(index: i32, out: *mut ChestInfoC) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return ERR_ARG;
        }
        match store().info(index) {
            Ok(info) => {
                unsafe { *out = info };
                OK
            }
            Err(e) => e,
        }
    })
}

/// `trs_chest_get_item`: one row and its presence byte.
#[no_mangle]
pub extern "C" fn trs_chest_get_item(index: i32, slot: i32, out_record: *mut ItemRecord, out_present: *mut u8) -> i32 {
    crate::guard(|| {
        if out_record.is_null() || out_present.is_null() {
            return ERR_ARG;
        }
        let s = store();
        let rec = match s.get(index) {
            Ok(r) => r,
            Err(e) => return e,
        };
        if slot < 0 || slot as usize >= rec.items.len() {
            return ERR_SLOT;
        }
        unsafe {
            *out_record = rec.items[slot as usize];
            *out_present = rec.present[slot as usize];
        }
        OK
    })
}

/// `trs_chest_get_name`: the name's UTF-16 units into `out` (up to `cap`); returns the name's length.
#[no_mangle]
pub extern "C" fn trs_chest_get_name(index: i32, out: *mut u16, cap: i32) -> i32 {
    crate::guard(|| {
        if cap < 0 || is_bad(out as *const u16, cap) {
            return ERR_ARG;
        }
        let s = store();
        let rec = match s.get(index) {
            Ok(r) => r,
            Err(e) => return e,
        };
        let n = rec.name_len as usize;
        if n > cap as usize {
            return ERR_SIZE;
        }
        if n > 0 {
            unsafe { slice_mut(out, n).copy_from_slice(&rec.name[..n]) };
        }
        n as i32
    })
}

#[no_mangle]
pub extern "C" fn trs_chest_dirty_count(index: i32) -> i32 {
    crate::guard(|| store().dirty_count(index))
}

/// `trs_chest_take_dirty`: writes the dirty slots (in order) and clears the mask; returns their count.
#[no_mangle]
pub extern "C" fn trs_chest_take_dirty(index: i32, out: *mut i32, cap: i32) -> i32 {
    crate::guard(|| {
        if cap < 0 || is_bad(out as *const i32, cap) {
            return ERR_ARG;
        }
        let mut s = store();
        let slots = match s.take_dirty(index) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if slots.len() > cap as usize {
            return ERR_SIZE;
        }
        if !slots.is_empty() {
            unsafe { slice_mut(out, slots.len()).copy_from_slice(&slots) };
        }
        slots.len() as i32
    })
}

/// `trs_chest_native_set_item`: a native write to one row (bumps the epoch, sets the dirty bit).
#[no_mangle]
pub extern "C" fn trs_chest_native_set_item(index: i32, slot: i32, record: *const ItemRecord, present: u8) -> i32 {
    crate::guard(|| {
        if record.is_null() {
            return ERR_ARG;
        }
        let r = unsafe { *record };
        match store().native_set(index, slot, r, present) {
            Ok(()) => OK,
            Err(e) => e,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(t: i32, stack: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = stack;
        r
    }

    fn name(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn create_find_and_remove_by_coords() {
        let mut st = ChestStore::new();
        let items = vec![rec(0, 0); 40];
        let present = vec![1u8; 40];
        st.assign(3, 10, 20, 0, &items, &present, &name("Gold")).unwrap();
        assert_eq!(st.count(), 1);
        assert_eq!(st.find(10, 20), 3);
        assert_eq!(st.find(11, 20), -1);
        // A second entry at the same coordinates: the map points at the newer one (dictionary indexer set).
        st.assign(5, 10, 20, 0, &items, &present, &name("")).unwrap();
        assert_eq!(st.find(10, 20), 5);
        assert_eq!(st.count(), 2);
        // Remove of index 3 removes the key (10, 20) whatever it maps to (vanilla RemoveChest), so the find is -1.
        st.remove(3).unwrap();
        assert_eq!(st.count(), 1);
        assert_eq!(st.find(10, 20), -1);
        // Removing an absent entry is not an error.
        st.remove(3).unwrap();
        assert_eq!(st.count(), 1);
        assert_eq!(st.remove(KEYS as i32), Err(ERR_INDEX));
    }

    #[test]
    fn assign_replaces_and_resize_keeps_the_row_count_in_step() {
        let mut st = ChestStore::new();
        st.assign(0, 1, 1, 0, &vec![rec(0, 0); 40], &vec![1; 40], &[]).unwrap();
        let mut more = vec![rec(0, 0); 40];
        more.extend(vec![rec(8, 1); 10]);
        let mut present = vec![1u8; 50];
        present[49] = 0;
        st.resized(0, &more, &present).unwrap();
        let info = st.info(0).unwrap();
        assert_eq!((info.max_items, info.present, info.epoch), (50, 49, 1));
        let t45 = st.get(0).unwrap().items[45].type_;
        assert_eq!(t45, 8);
        assert_eq!(st.resized(0, &[], &[]), Ok(()));
        assert_eq!(st.info(0).unwrap().max_items, 0);
        assert_eq!(st.assign(1, 2, 2, 0, &vec![rec(0, 0); MAX_ITEMS + 1], &vec![1; MAX_ITEMS + 1], &[]), Err(ERR_SIZE));
        assert_eq!(st.assign(2, 2, 2, 0, &[], &[], &vec![7u16; NAME_LEN + 1]), Err(ERR_SIZE));
    }

    #[test]
    fn managed_flush_replaces_only_rows_that_differ() {
        let mut st = ChestStore::new();
        st.assign(7, 4, 4, 0, &vec![rec(0, 0); 40], &vec![1; 40], &[]).unwrap();
        let mut items = vec![rec(0, 0); 40];
        items[0] = rec(9, 3);
        items[39] = rec(9, 1);
        let present = vec![1u8; 40];
        assert_eq!(st.put(7, &items, &present, &name("Ruby")), Ok(2));
        // The same state again changes nothing.
        assert_eq!(st.put(7, &items, &present, &name("Ruby")), Ok(0));
        // A null slot (presence 0) is a change too.
        let mut p2 = present.clone();
        p2[0] = 0;
        assert_eq!(st.put(7, &items, &p2, &name("Ruby")), Ok(1));
        assert_eq!(st.put(9, &items, &p2, &[]), Err(ERR_ABSENT));
        assert_eq!(st.put(7, &items[..39], &p2[..39], &[]), Err(ERR_SIZE));
        // The managed flush does not set the dirty mask or the epoch.
        let info = st.info(7).unwrap();
        assert_eq!((info.dirty, info.epoch, info.name_len), (0, 0, 4));
    }

    #[test]
    fn a_managed_flush_does_not_overwrite_a_pending_native_row() {
        let mut st = ChestStore::new();
        st.assign(6, 1, 1, 0, &vec![rec(0, 0); 40], &vec![1; 40], &[]).unwrap();
        st.native_set(6, 5, rec(4, 9), 1).unwrap();
        // The managed side still holds air in slot 5 and a different row in slot 0.
        let mut items = vec![rec(0, 0); 40];
        items[0] = rec(3, 1);
        let present = vec![1u8; 40];
        assert_eq!(st.put(6, &items, &present, &[]), Ok(1));
        let t5 = st.get(6).unwrap().items[5].type_;
        assert_eq!(t5, 4);
        assert_eq!(st.dirty_count(6), 1);
        assert_eq!(st.take_dirty(6).unwrap(), vec![5]);
    }

    #[test]
    fn dirty_mask_marks_native_writes_and_take_clears_it() {
        let mut st = ChestStore::new();
        st.assign(2, 0, 0, 0, &vec![rec(0, 0); 200], &vec![1; 200], &[]).unwrap();
        st.native_set(2, 199, rec(5, 2), 1).unwrap();
        st.native_set(2, 0, rec(6, 2), 1).unwrap();
        st.native_set(2, 64, rec(7, 2), 1).unwrap();
        assert_eq!(st.dirty_count(2), 3);
        assert_eq!(st.info(2).unwrap().epoch, 3);
        assert_eq!(st.take_dirty(2).unwrap(), vec![0, 64, 199]);
        assert_eq!(st.dirty_count(2), 0);
        assert_eq!(st.take_dirty(2).unwrap(), Vec::<i32>::new());
        assert_eq!(st.native_set(2, 200, rec(1, 1), 1), Err(ERR_SLOT));
        assert_eq!(st.native_set(4, 0, rec(1, 1), 1), Err(ERR_ABSENT));
        // A managed flush does not clear the native mask.
        st.native_set(2, 1, rec(3, 1), 1).unwrap();
        let items = st.get(2).unwrap().items.clone();
        let present = st.get(2).unwrap().present.clone();
        st.put(2, &items, &present, &[]).unwrap();
        assert_eq!(st.dirty_count(2), 1);
    }

    #[test]
    fn name_and_clear() {
        let mut st = ChestStore::new();
        st.assign(1, 3, 3, 0, &[], &[], &name("Chest")).unwrap();
        assert_eq!(st.get(1).unwrap().name[..5], name("Chest")[..]);
        assert_eq!(st.info(1).unwrap().name_len, 5);
        st.put(1, &[], &[], &name("Big")).unwrap();
        assert_eq!(st.get(1).unwrap().name_len, 3);
        assert_eq!(st.get(1).unwrap().name[3], 0);
        st.clear();
        assert_eq!(st.count(), 0);
        assert_eq!(st.find(3, 3), -1);
        assert_eq!(st.info(1), Err(ERR_ABSENT));
    }

    #[test]
    fn ffi_rejects_null_and_bad_counts() {
        assert_eq!(trs_chest_put(0, std::ptr::null(), std::ptr::null(), 2, std::ptr::null(), 0), ERR_ARG);
        assert_eq!(trs_chest_put(0, std::ptr::null(), std::ptr::null(), -1, std::ptr::null(), 0), ERR_ARG);
        assert_eq!(trs_chest_info(0, std::ptr::null_mut()), ERR_ARG);
        let mut layout = [0i32; 8];
        assert_eq!(trs_chest_layout(layout.as_mut_ptr(), 8), 5);
        assert_eq!(layout[..5], [262, 8000, 200, 20, 256]);
        assert_eq!(trs_chest_layout(layout.as_mut_ptr(), 2), ERR_ARG);
    }

    #[test]
    fn bank_keys_sit_above_the_world_and_leave_its_coordinates_alone() {
        let mut st = ChestStore::new();
        // A world chest at (5, 6) and a bank at slot 2, bank 3: the bank has x = y = 0 and no coordinate key.
        st.assign(7, 5, 6, 0, &[rec(1, 1)], &[1], &name("w")).unwrap();
        let key = bank_key(2, 3).unwrap();
        assert_eq!(key, WORLD_CHESTS as i32 + 2 * 4 + 3);
        st.assign(key, 0, 0, FLAG_BANK, &[rec(4, 9); 40], &[1; 40], &[]).unwrap();
        assert_eq!(st.find(0, 0), -1);
        assert_eq!(st.find(5, 6), 7);
        assert_eq!(st.bank_len(2, 3), 40);
        let row39 = st.bank_row(2, 3, 39).unwrap().0;
        assert_eq!({ row39.type_ }, 4);
        assert_eq!(st.bank_row(2, 3, 40), None);
        assert_eq!(st.bank_len(2, 2), 0);
        assert_eq!(st.count(), 2);
        // Removing the bank keeps the world chest and its key.
        st.remove(key).unwrap();
        assert_eq!(st.count(), 1);
        assert_eq!(st.find(5, 6), 7);
        assert_eq!(st.bank_len(2, 3), 0);
    }

    #[test]
    fn bank_key_rejects_bad_slots_and_banks() {
        assert_eq!(bank_key(-1, 0), Err(ERR_INDEX));
        assert_eq!(bank_key(255, 0), Err(ERR_INDEX));
        assert_eq!(bank_key(0, 4), Err(ERR_INDEX));
        assert_eq!(bank_key(254, 3), Ok(WORLD_CHESTS as i32 + 254 * 4 + 3));
        assert_eq!(KEYS, WORLD_CHESTS + 255 * 4);
        let mut st = ChestStore::new();
        assert_eq!(st.assign(KEYS as i32, 0, 0, 0, &[], &[], &[]), Err(ERR_INDEX));
    }

    #[test]
    fn can_destroy_follows_vanilla_chest_can_destroy() {
        let mut st = ChestStore::new();
        // No chest at the coordinates: vanilla returns true.
        assert!(st.can_destroy(10, 20));
        // An empty chest: true.
        st.assign(3, 10, 20, 0, &vec![rec(0, 0); 40], &vec![1; 40], &[]).unwrap();
        assert!(st.can_destroy(10, 20));
        // A row with type > 0 and stack > 0 blocks it.
        let mut items = vec![rec(0, 0); 40];
        items[39] = rec(5, 2);
        st.assign(4, 30, 40, 0, &items, &vec![1; 40], &[]).unwrap();
        assert!(!st.can_destroy(30, 40));
        // The same row, but the managed slot is null (presence 0): not an item, true.
        let mut present = vec![1u8; 40];
        present[39] = 0;
        st.assign(5, 50, 60, 0, &items, &present, &[]).unwrap();
        assert!(st.can_destroy(50, 60));
        // A stack of 0, or a type of 0, does not block.
        let mut stack0 = vec![rec(0, 0); 40];
        stack0[0] = rec(7, 0);
        stack0[1] = rec(0, 3);
        st.assign(6, 70, 80, 0, &stack0, &vec![1; 40], &[]).unwrap();
        assert!(st.can_destroy(70, 80));
        // The same chest after its item is taken away (native write of an empty row): true again.
        st.native_set(4, 39, ItemRecord::new_item(), 1).unwrap();
        assert!(st.can_destroy(30, 40));
    }

    #[test]
    fn can_destroy_uses_the_coordinate_map_of_the_newest_chest() {
        let mut st = ChestStore::new();
        let mut items = vec![rec(0, 0); 40];
        items[0] = rec(9, 1);
        st.assign(1, 5, 5, 0, &items, &vec![1; 40], &[]).unwrap();
        assert!(!st.can_destroy(5, 5));
        // A second chest at the same coordinates (empty): the map points at it, so the answer is true.
        st.assign(2, 5, 5, 0, &vec![rec(0, 0); 40], &vec![1; 40], &[]).unwrap();
        assert_eq!(st.find(5, 5), 2);
        assert!(st.can_destroy(5, 5));
        // Removing the newer chest removes the key: no chest at (5, 5), true.
        st.remove(2).unwrap();
        assert!(st.can_destroy(5, 5));
    }

    #[test]
    fn can_destroy_ignores_banks_and_unknown_indexes() {
        let mut st = ChestStore::new();
        let mut items = vec![rec(0, 0); 40];
        items[0] = rec(9, 1);
        // A bank has no coordinate key (x = y = 0 in the table), so (0, 0) is not a chest here.
        st.assign(bank_key(0, 0).unwrap(), 0, 0, FLAG_BANK, &items, &vec![1; 40], &[]).unwrap();
        assert_eq!(st.find(0, 0), -1);
        assert!(st.can_destroy(0, 0));
        // The sentinel of `find` (-1) never reads a row.
        assert!(st.can_destroy(-1, -1));
    }

    #[test]
    fn find_is_the_coordinate_map_and_ffi_answers_one_or_zero() {
        // The native find of FindChest: the index of the chest at (x, y), -1 when none (the same map as `find`).
        let mut st = ChestStore::new();
        st.assign(12, 100, 200, 0, &vec![rec(0, 0); 40], &vec![1; 40], &[]).unwrap();
        assert_eq!(st.find(100, 200), 12);
        assert_eq!(st.find(200, 100), -1);
        // The FFI wrapper: no chest at a coordinate no test uses, so 1.
        assert_eq!(trs_chest_can_destroy(-30_000, -30_000), 1);
    }
}
