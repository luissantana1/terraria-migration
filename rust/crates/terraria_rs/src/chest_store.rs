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

use crate::item_record::ItemRecord;

/// `Main.chest.Length` (Main.cs 1710).
pub(crate) const WORLD_CHESTS: usize = 8000;
/// `Chest.AbsoluteMaxItemsWeCanEverReachInAChestForNow` (Chest.cs 26-ish; 200 in pristine).
pub(crate) const MAX_ITEMS: usize = 200;
/// `Chest.MaxNameLength` (Chest.cs 64).
pub(crate) const NAME_LEN: usize = 20;
/// 200 rows fit in four 64-bit words.
pub(crate) const DIRTY_WORDS: usize = 4;
/// Player slots that can hold a bank (`Main.player` has 255 entries, as the native walk).
pub(crate) const BANK_SLOTS: usize = 255;
/// Banks per player: `Player.bank`, `bank2`, `bank3`, `bank4`.
pub(crate) const BANKS: usize = 4;
/// The first bank key (`WORLD_CHESTS`); the table holds the world chests, then the banks.
pub(crate) const BANK_BASE: i32 = WORLD_CHESTS as i32;
/// Every key the table holds: the world chests and every bank of every slot.
pub(crate) const KEYS: usize = WORLD_CHESTS + BANK_SLOTS * BANKS;

/// The index is outside `0..WORLD_CHESTS`.
pub(crate) const ERR_INDEX: i32 = -1;
/// No entry at the index.
pub(crate) const ERR_ABSENT: i32 = -2;

/// The key of bank `bank` (0..4) of player slot `slot` (0..255), or `ERR_INDEX`.
pub(crate) fn bank_key(slot: i32, bank: i32) -> Result<i32, i32> {
    if slot < 0 || slot as usize >= BANK_SLOTS || bank < 0 || bank as usize >= BANKS {
        Err(ERR_INDEX)
    } else {
        Ok(BANK_BASE + slot * BANKS as i32 + bank)
    }
}

/// One world chest. `items.len()` is the chest's `maxItems` (the managed array length).
#[derive(Clone, Debug)]
pub(crate) struct ChestRec {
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

    pub(crate) fn get(&self, index: i32) -> Result<&ChestRec, i32> {
        let i = slot_index(index)?;
        self.chests[i].as_ref().ok_or(ERR_ABSENT)
    }

}

fn store() -> MutexGuard<'static, ChestStore> {
    static STORE: OnceLock<Mutex<ChestStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(ChestStore::new())).lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs `f` on the store (plan 70 8d2e part C): the snapshot's container section reads its rows and name here.
pub(crate) fn with_store<R>(f: impl FnOnce(&ChestStore) -> R) -> R {
    f(&store())
}
