//! Native `ItemSorting`, part 3 (plan 70, 8d2e E2-3): the sort tables built natively, and the startup names push.
//!
//! - `netDefaults(-48..ItemID.Count)` (vanilla `SetupWhiteLists`, ItemSorting.cs 1333): a fresh `Item` per id, `netDefaults(id)`.
//!   A negative id runs `SetDefaults` of the id `NET_DEFAULTS_NEG` maps it to (Item.cs 1212-1368). The defaults run through the
//!   native interpreter with the native lookups (`native_lookups`: `Main.projHook`, `IsAMaterial`, the dyes) and the registry
//!   (item count, world conditions). The table is built once per world word and cached per thread.
//! - The item names (`Lang.GetItemNameValue`): pushed once at startup by `trs_item_sort_names_push` (decision 47). They have no
//!   native copy. Without them the sort declines (the caller runs the host sort).
//!
//! Nothing here writes a row. The caller (`player/u56_slot.rs`) decides whether a native sort may complete (see
//! [`completes_natively`]).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use crate::item::defaults::{apply_defaults_with_variant, DefaultsEnv};
use crate::item::native_lookups;
use crate::item::registry;
use crate::item::variant_table::CONDITION_REMIX_WORLD;
use crate::item_record::ItemRecord;
use crate::item_sorting::{setup_white_lists, NativeSortLookups, WhiteLists, TYPE_OFFSET as TYPE_OFFSET_FOR_NAMES};
use crate::item_sorting_layers::SortEffects;

/// Return codes of the names export (0 is success; the values of `item::defaults_env`).
const OK: i32 = 0;
const ERR_NULL: i32 = -1;
const ERR_ENV_NOT_SET: i32 = -2;
const ERR_ENV_RANGE: i32 = -3;
const ERR_RAW: i32 = -4;

/// `Item.netDefaults(-k)` for k = 1..=48 is `SetDefaults(NET_DEFAULTS_NEG[k - 1])` (Item.cs 1212-1368, read in E2-3).
pub const NET_DEFAULTS_NEG: [i32; 48] = [
    3521, 3520, 3519, 3518, 3517, 3516, 3515, 3514, 3513, 3512, 3511, 3510, 3509, 3508, 3507, 3506, 3505, 3504, 3764, 3765,
    3766, 3767, 3768, 3769, 3503, 3502, 3501, 3500, 3499, 3498, 3497, 3496, 3495, 3494, 3493, 3492, 3491, 3490, 3489, 3488,
    3487, 3486, 3485, 3484, 3483, 3482, 3481, 3480,
];

/// `netDefaults(id)` for id in -48..count: the type the record is built from.
pub fn net_defaults_source(id: i32) -> Option<i32> {
    if id < 0 {
        NET_DEFAULTS_NEG.get((-id - 1) as usize).copied()
    } else {
        Some(id)
    }
}

/// The environment of the table build: the registry's count and world word, the native lookups, the remix flag of the run.
struct TableEnv {
    item_count: i32,
    remix: bool,
    conditions: u32,
    infected: bool,
}

impl DefaultsEnv for TableEnv {
    fn item_count(&self) -> i32 {
        self.item_count
    }
    fn proj_hook(&self, id: i32) -> bool {
        native_lookups::proj_hook(id)
    }
    fn variant_condition(&self, condition: u8) -> bool {
        if condition == CONDITION_REMIX_WORLD {
            self.remix
        } else {
            (1..=16).contains(&condition) && (self.conditions >> (condition - 1)) & 1 != 0
        }
    }
    fn infected_seed(&self) -> bool {
        self.infected
    }
    fn is_a_material(&self, id: i32) -> bool {
        native_lookups::is_a_material(id).unwrap_or(false)
    }
    fn dye_armor(&self, id: i32) -> i32 {
        native_lookups::dye_armor(id)
    }
    fn dye_hair(&self, id: i32) -> i32 {
        native_lookups::dye_hair(id)
    }
}

/// The sort's record table and white lists. `records[k]` is `netDefaults(k - 48)`, as `SortTables::records` expects.
pub struct SortTableSet {
    pub records: Vec<ItemRecord>,
    pub white: WhiteLists,
    key: (bool, u32, i32),
}

/// The key of a cached table: the remix flag, the world word and the item count.
type Key = (bool, u32, i32);

thread_local! {
    static CACHE: RefCell<Option<Rc<SortTableSet>>> = const { RefCell::new(None) };
}

/// The table for the current world: built on first use, reused while the remix flag, the world word and the count are the same.
pub fn sort_tables(remix: bool) -> Result<Rc<SortTableSet>, i32> {
    let item_count = registry::item_count()?;
    let word = registry::world_word().ok_or(ERR_ENV_NOT_SET)?;
    let key: Key = (remix, word, item_count);
    if let Some(hit) = CACHE.with(|c| c.borrow().as_ref().filter(|t| t.key == key).cloned()) {
        return Ok(hit);
    }
    let built = Rc::new(build(key)?);
    CACHE.with(|c| *c.borrow_mut() = Some(built.clone()));
    Ok(built)
}

/// `Item.SetDefaults(t)` on an existing row for the native inventory sort (plan 70 8d4b): the sort's `SetDefaultsFn`, with the
/// same environment as the tables (`TableEnv`) and the world variant (`variant == null`). Err is the export code of the run.
pub fn sort_set_defaults(remix: bool, rec: &mut ItemRecord, t: i32) -> Result<(), i32> {
    let item_count = registry::item_count()?;
    let word = registry::world_word().ok_or(ERR_ENV_NOT_SET)?;
    let env = TableEnv {
        item_count,
        remix,
        conditions: word & 0xFFFF,
        infected: word & registry::WORLD_INFECTED_SEED != 0,
    };
    apply_defaults_with_variant(rec, t, &env, None).map(|_| ()).map_err(|_| ERR_RAW)
}

fn build((remix, word, item_count): Key) -> Result<SortTableSet, i32> {
    // The lookups the defaults read must exist (the recipe book behind IsAMaterial); otherwise the table is not built.
    native_lookups::is_a_material(0)?;
    let env = TableEnv {
        item_count,
        remix,
        conditions: word & 0xFFFF,
        infected: word & registry::WORLD_INFECTED_SEED != 0,
    };
    let mut records = Vec::with_capacity((item_count + TYPE_OFFSET_FOR_NAMES) as usize);
    for id in -TYPE_OFFSET_FOR_NAMES..item_count {
        let src = net_defaults_source(id).ok_or(ERR_ENV_RANGE)?;
        let mut rec = ItemRecord::new_item();
        apply_defaults_with_variant(&mut rec, src, &env, None).map_err(|_| ERR_RAW)?;
        records.push(rec);
    }
    let lk = NativeSortLookups { item_count };
    let white = setup_white_lists(&lk, &records, item_count as usize).map_err(|_| ERR_ENV_RANGE)?;
    Ok(SortTableSet { records, white, key: (remix, word, item_count) })
}

static NAMES: Mutex<Option<Arc<Vec<String>>>> = Mutex::new(None);

/// The pushed names, indexed `type + 48` (the first 48 entries are empty), or `None` before the startup push.
pub fn names() -> Option<Arc<Vec<String>>> {
    NAMES.lock().ok().and_then(|g| g.clone())
}

/// Builds the names table from the pushed parts: `blob` is the UTF-8 names of the types 0..count back to back, and
/// `offsets` (count + 1 entries, `offsets[0] == 0`, non-decreasing, the last one `blob.len()`) bounds each name.
pub fn names_from_parts(count: usize, blob: &[u8], offsets: &[i32]) -> Result<Vec<String>, i32> {
    if offsets.len() != count + 1 || offsets.first() != Some(&0) {
        return Err(ERR_ENV_RANGE);
    }
    let mut out = vec![String::new(); count + TYPE_OFFSET_FOR_NAMES as usize];
    for t in 0..count {
        let (a, b) = (offsets[t], offsets[t + 1]);
        if a < 0 || b < a || b as usize > blob.len() {
            return Err(ERR_ENV_RANGE);
        }
        let s = std::str::from_utf8(&blob[a as usize..b as usize]).map_err(|_| ERR_ENV_RANGE)?;
        out[t + TYPE_OFFSET_FOR_NAMES as usize] = s.to_string();
    }
    Ok(out)
}

/// The native run completes when every effect has a route: glow goes through CALL 866 op 10 (`SLOT_FX_SET_GLOW`, decision 48);
/// overflow spawns and sync slots have no route, so either one declines the whole sort to the host call (rows unchanged).
pub fn completes_natively(e: &SortEffects) -> bool {
    e.overflow_spawns.is_empty() && e.sync_slots.is_empty()
}

/// Test helpers (plan 70 8d2e E2-3, decision 48): the names table is process-global, so a test that sets it or needs it unset holds
/// `TEST_NAMES_LOCK` for its whole run.
#[cfg(test)]
pub static TEST_NAMES_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub fn test_set_names(v: Option<Vec<String>>) {
    if let Ok(mut g) = NAMES.lock() {
        *g = v.map(Arc::new);
    }
}

/// `trs_item_sort_names_push`: the startup push of the item names (decision 47). `count` must be the registry's count.
/// `blob` and `offsets` as [`names_from_parts`]. Returns 0, or an `ERR_*` code; a second push replaces the first.
#[no_mangle]
pub extern "C" fn trs_item_sort_names_push(count: i32, blob: *const u8, blob_len: i32, offsets: *const i32, offsets_len: i32) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if blob.is_null() || offsets.is_null() {
            return ERR_NULL;
        }
        match registry::item_count() {
            Ok(n) if n == count => {}
            Ok(_) => return ERR_ENV_RANGE,
            Err(e) => return e,
        }
        if blob_len < 0 || offsets_len < 0 {
            return ERR_ENV_RANGE;
        }
        // SAFETY: the caller passes `blob_len` bytes and `offsets_len` ints, valid for this call only.
        let (b, o) = unsafe {
            (std::slice::from_raw_parts(blob, blob_len as usize), std::slice::from_raw_parts(offsets, offsets_len as usize))
        };
        match names_from_parts(count as usize, b, o) {
            Ok(v) => {
                if let Ok(mut g) = NAMES.lock() {
                    *g = Some(Arc::new(v));
                }
                OK
            }
            Err(e) => e,
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_ids_map_like_item_net_defaults() {
        // Item.cs: case -1 SetDefaults(3521); case -18 SetDefaults(3504); case -19 SetDefaults(3764); case -48 SetDefaults(3480).
        assert_eq!(net_defaults_source(-1), Some(3521));
        assert_eq!(net_defaults_source(-18), Some(3504));
        assert_eq!(net_defaults_source(-19), Some(3764));
        assert_eq!(net_defaults_source(-25), Some(3503));
        assert_eq!(net_defaults_source(-48), Some(3480));
        assert_eq!(net_defaults_source(-49), None);
        assert_eq!(net_defaults_source(0), Some(0));
        assert_eq!(net_defaults_source(5), Some(5));
    }

    #[test]
    fn names_are_bounded_by_offsets_and_indexed_by_type_plus_48() {
        let v = names_from_parts(3, b"abcde", &[0, 2, 5, 5]).unwrap();
        assert_eq!(v.len(), 3 + 48);
        assert_eq!(v[48], "ab");
        assert_eq!(v[49], "cde");
        assert_eq!(v[50], "");
        assert_eq!(names_from_parts(3, b"abcde", &[0, 2, 5]), Err(ERR_ENV_RANGE), "one offset short");
        assert_eq!(names_from_parts(1, b"ab", &[1, 2]), Err(ERR_ENV_RANGE), "must start at 0");
        assert_eq!(names_from_parts(1, b"ab", &[0, 3]), Err(ERR_ENV_RANGE), "past the blob");
        assert_eq!(names_from_parts(2, b"ab", &[0, 2]), Err(ERR_ENV_RANGE), "count mismatch");
        assert_eq!(names_from_parts(1, &[0xff], &[0, 1]), Err(ERR_ENV_RANGE), "not UTF-8");
    }

    #[test]
    fn glow_completes_natively_but_spawn_or_sync_declines() {
        use crate::item_sorting_layers::GlowEffect;
        let mut e = SortEffects::default();
        assert!(completes_natively(&e));
        e.glow.push(GlowEffect { slot: 0, value: 0.5, chest: true });
        assert!(completes_natively(&e), "glow has a route (decision 48)");
        let e = SortEffects { overflow_spawns: vec![(71, 1)], ..Default::default() };
        assert!(!completes_natively(&e));
        let e = SortEffects { sync_slots: vec![3], ..Default::default() };
        assert!(!completes_natively(&e));
    }

    #[test]
    fn the_table_holds_netdefaults_of_every_id_at_the_vanilla_count() {
        // The registry count is set-once and shared by the tests of the process: the vanilla count, as the other tests use.
        assert!(registry::set_item_count(6196).is_ok());
        registry::set_world_conditions(0);
        let t = sort_tables(false).expect("table");
        assert_eq!(t.records.len(), 6196 + 48);
        assert_eq!({ t.records[48 + 1].type_ }, 1, "netDefaults(1) is the copper shortsword");
        assert_eq!({ t.records[48 - 1].type_ }, 3521, "netDefaults(-1) is SetDefaults(3521)");
        assert_eq!(t.white.layer_index_for_type.len(), 6196);
    }
}
