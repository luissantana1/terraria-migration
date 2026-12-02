//! The production `DefaultsEnv` for `SetDefaults` (ABI 36, plans/59 step 1). The managed side pushes the registry
//! tables once (`trs_item_env_set`: the item count, `Main.projHook` and the two dye lookups for every item id); the
//! values that change per call (the four world conditions of the variants and `Main.infectedSeed`) come in with each
//! call (`trs_item_set_defaults`). An id outside a pushed table is an error, not a default: the lookup records it and the
//! export returns `ENV_RANGE`.

use std::cell::Cell;
use std::sync::RwLock;

use super::defaults::{apply_defaults_with_variant, DefaultsEnv, DefaultsError};
use crate::item_record::ItemRecord;

/// Return codes of the exports (0 is success).
pub const OK: i32 = 0;
pub const ERR_NULL: i32 = -1;
pub const ERR_ENV_NOT_SET: i32 = -2;
pub const ERR_ENV_RANGE: i32 = -3;
pub const ERR_RAW: i32 = -4;
pub const ERR_DEPTH: i32 = -5;
pub const ERR_DIVIDE_BY_ZERO: i32 = -6;
pub const ERR_KIND: i32 = -7;

/// The `UseSound` output kinds (`trs_item_set_defaults`): untouched, `null`, or a sound name.
pub const SOUND_NONE: i32 = 0;
pub const SOUND_NULL: i32 = 1;
pub const SOUND_NAME: i32 = 2;

/// The pushed registry tables.
#[derive(Clone, Default)]
pub struct EnvTables {
    pub item_count: i32,
    /// `Main.projHook[id] != false`, indexed by item id.
    pub proj_hook: Vec<u8>,
    /// `GameShaders.Armor.GetShaderIdFromItemId(id)`, indexed by item id.
    pub dye_armor: Vec<i32>,
    /// `GameShaders.Hair.GetShaderIdFromItemId(id)`, indexed by item id.
    pub dye_hair: Vec<i32>,
    /// `ItemID.Sets.IsAMaterial[id]` (a run-time set, indexed by item id).
    pub is_a_material: Vec<u8>,
}

static TABLES: RwLock<Option<EnvTables>> = RwLock::new(None);

/// Replaces the pushed tables. The lengths are the registry's, so they must cover every item id.
pub fn set_tables(tables: EnvTables) {
    *TABLES.write().unwrap_or_else(|e| e.into_inner()) = Some(tables);
}

/// One call's environment: the pushed tables and the per-call world values.
struct CallEnv<'a> {
    tables: &'a EnvTables,
    conditions: u32,
    infected_seed: bool,
    out_of_range: Cell<bool>,
}

impl CallEnv<'_> {
    fn lookup<T: Copy + Default>(&self, table: &[T], id: i32) -> T {
        match usize::try_from(id).ok().and_then(|i| table.get(i)) {
            Some(v) => *v,
            None => {
                self.out_of_range.set(true);
                T::default()
            }
        }
    }
}

impl DefaultsEnv for CallEnv<'_> {
    fn item_count(&self) -> i32 {
        self.tables.item_count
    }
    fn proj_hook(&self, id: i32) -> bool {
        self.lookup(&self.tables.proj_hook, id) != 0
    }
    fn variant_condition(&self, condition: u8) -> bool {
        // Condition k is bit k - 1 of the mask (`item::variant_table::CONDITION_*`).
        condition >= 1 && condition <= 32 && (self.conditions >> (condition - 1)) & 1 != 0
    }
    fn infected_seed(&self) -> bool {
        self.infected_seed
    }
    fn dye_armor(&self, id: i32) -> i32 {
        self.lookup(&self.tables.dye_armor, id)
    }
    fn dye_hair(&self, id: i32) -> i32 {
        self.lookup(&self.tables.dye_hair, id)
    }
    fn is_a_material(&self, id: i32) -> bool {
        self.lookup(&self.tables.is_a_material, id) != 0
    }
}

/// The result of one `SetDefaults` run: the chosen variant id (0 is none) and the sound output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DefaultsResult {
    pub variant: u8,
    pub sound_kind: i32,
    pub sound_name: &'static str,
}

/// `Item.SetDefaults(item_type, variant)` over `rec`, with the pushed tables. `variant_arg` is `None` for the
/// world-selected variant (C# `variant == null`). Errors are the export codes.
pub fn set_defaults(
    rec: &mut ItemRecord,
    item_type: i32,
    variant_arg: Option<u8>,
    conditions: u32,
    infected_seed: bool,
) -> Result<DefaultsResult, i32> {
    let guard = TABLES.read().unwrap_or_else(|e| e.into_inner());
    let tables = guard.as_ref().ok_or(ERR_ENV_NOT_SET)?;
    set_defaults_in(tables, rec, item_type, variant_arg, conditions, infected_seed)
}

/// `set_defaults` over the given tables (the tests use this; the exports use the pushed ones).
pub fn set_defaults_in(
    tables: &EnvTables,
    rec: &mut ItemRecord,
    item_type: i32,
    variant_arg: Option<u8>,
    conditions: u32,
    infected_seed: bool,
) -> Result<DefaultsResult, i32> {
    let env = CallEnv { tables, conditions, infected_seed, out_of_range: Cell::new(false) };
    let run = apply_defaults_with_variant(rec, item_type, &env, variant_arg);
    if env.out_of_range.get() {
        return Err(ERR_ENV_RANGE);
    }
    let (out, variant) = run.map_err(|e| match e {
        DefaultsError::Raw(_) => ERR_RAW,
        DefaultsError::Depth => ERR_DEPTH,
        DefaultsError::DivideByZero => ERR_DIVIDE_BY_ZERO,
        DefaultsError::Kind => ERR_KIND,
    })?;
    let (sound_kind, sound_name) = match out.sound {
        None => (SOUND_NONE, ""),
        Some(None) => (SOUND_NULL, ""),
        Some(Some(name)) => (SOUND_NAME, name),
    };
    Ok(DefaultsResult { variant, sound_kind, sound_name })
}

/// What `trs_item_set_defaults` returns besides the record: the variant id, the sound kind, and the sound name (a UTF-8
/// slice of static data, valid for the life of the process).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DefaultsOut {
    pub variant: i32,
    pub sound_kind: i32,
    pub sound_ptr: *const u8,
    pub sound_len: i32,
}

/// Pushes the registry tables (once at startup, and again if the registry changes). Each pointer has its length; the
/// data is copied. `proj_hook` is `Main.projHook` (one byte per projectile id, non-zero is true, its own length:
/// `ProjectileID.Count`); the dye arrays are one int per item id (`item_count` entries).
#[no_mangle]
pub extern "C" fn trs_item_env_set(
    item_count: i32,
    proj_hook: *const u8,
    proj_len: i32,
    dye_armor: *const i32,
    dye_hair: *const i32,
    dye_len: i32,
    is_a_material: *const u8,
    material_len: i32,
) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if item_count < 0 || proj_hook.is_null() || dye_armor.is_null() || dye_hair.is_null() || is_a_material.is_null() {
            return ERR_NULL;
        }
        if proj_len < 0 || dye_len != item_count || material_len != item_count {
            return ERR_ENV_RANGE;
        }
        let n = item_count as usize;
        // SAFETY: the caller passes arrays of the lengths given above, live for this call.
        let (hook, armor, hair, material) = unsafe {
            (
                std::slice::from_raw_parts(proj_hook, proj_len as usize).to_vec(),
                std::slice::from_raw_parts(dye_armor, n).to_vec(),
                std::slice::from_raw_parts(dye_hair, n).to_vec(),
                std::slice::from_raw_parts(is_a_material, n).to_vec(),
            )
        };
        set_tables(EnvTables { item_count, proj_hook: hook, dye_armor: armor, dye_hair: hair, is_a_material: material });
        OK
    }))
}

/// `SetDefaults(item_type, variant)` on `record` (in and out: the caller packs the managed item first). `variant_arg` is
/// -1 for the world-selected variant, else the variant id. `conditions` is a bit mask (bit k-1: condition k is met).
/// `infected_seed` is `Main.infectedSeed`. Writes `out`; returns OK or an `ERR_*` code.
#[no_mangle]
pub extern "C" fn trs_item_set_defaults(
    item_type: i32,
    variant_arg: i32,
    conditions: u32,
    infected_seed: i32,
    record: *mut ItemRecord,
    out: *mut DefaultsOut,
) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if record.is_null() || out.is_null() {
            return ERR_NULL;
        }
        let variant = match variant_arg {
            -1 => None,
            v if (0..=255).contains(&v) => Some(v as u8),
            _ => return ERR_KIND,
        };
        // SAFETY: the caller passes a valid, exclusive record and out pointer for this call.
        let rec = unsafe { &mut *record };
        match set_defaults(rec, item_type, variant, conditions, infected_seed != 0) {
            Ok(r) => {
                unsafe {
                    *out = DefaultsOut {
                        variant: r.variant as i32,
                        sound_kind: r.sound_kind,
                        sound_ptr: r.sound_name.as_ptr(),
                        sound_len: r.sound_name.len() as i32,
                    };
                }
                OK
            }
            Err(code) => code,
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::variant_table::{CONDITION_REMIX_WORLD, VARIANT_STRONGER};

    fn tables() -> EnvTables {
        EnvTables {
            item_count: 6196,
            proj_hook: vec![0; 6196],
            dye_armor: vec![0; 6196],
            dye_hair: vec![-1; 6196],
            is_a_material: vec![0; 6196],
        }
    }

    #[test]
    fn set_defaults_uses_the_tables_and_the_call_conditions() {
        let t = tables();
        let mut r = ItemRecord::default();
        let got = set_defaults_in(&t, &mut r, 112, None, 0, false).unwrap();
        assert_eq!(got.variant, 0);
        let mut r = ItemRecord::default();
        let got = set_defaults_in(&t, &mut r, 112, None, 1 << (CONDITION_REMIX_WORLD - 1), false).unwrap();
        assert_eq!(got.variant, VARIANT_STRONGER);
        assert_eq!({ r.type_ }, 112);
    }

    #[test]
    fn sound_outputs_are_reported_by_kind() {
        let mut r = ItemRecord::default();
        let got = set_defaults_in(&tables(), &mut r, 1, None, 0, false).unwrap();
        assert_eq!((got.sound_kind, got.sound_name), (SOUND_NAME, "SoundID.Item1"));
    }

    #[test]
    fn an_id_outside_a_table_is_an_error_not_a_default() {
        let mut small = tables();
        small.dye_armor.truncate(10);
        let env = CallEnv { tables: &small, conditions: 0, infected_seed: false, out_of_range: Cell::new(false) };
        assert_eq!(env.dye_armor(3), 0);
        assert!(!env.out_of_range.get());
        assert_eq!(env.dye_armor(10), 0);
        assert!(env.out_of_range.get(), "a lookup past the table is recorded, not silently a zero");
        let env = CallEnv { tables: &small, conditions: 0, infected_seed: false, out_of_range: Cell::new(false) };
        assert!(!env.proj_hook(5));
        assert!(!env.out_of_range.get());
    }

    #[test]
    fn type_3873_does_not_read_a_projectile_hook_past_the_table() {
        // Regression (the break fix in gen-item-defaults.py): `shoot = 541 + type - 3278` ran for 3873 and set shoot to
        // 1136, one past ProjectileID.Count, so the projHook lookup of the default run failed. Main.projHook has
        // ProjectileID.Count entries.
        let mut t = tables();
        t.proj_hook = vec![0; 1136];
        let mut r = ItemRecord::default();
        assert!(set_defaults_in(&t, &mut r, 3873, None, 0, false).is_ok());
        assert_eq!({ r.shoot }, 0);
    }

    #[test]
    fn exports_check_their_arguments() {
        let mut r = ItemRecord::default();
        let mut out = DefaultsOut { variant: 0, sound_kind: 0, sound_ptr: std::ptr::null(), sound_len: 0 };
        assert_eq!(trs_item_set_defaults(1, -1, 0, 0, std::ptr::null_mut(), &mut out), ERR_NULL);
        assert_eq!(trs_item_set_defaults(1, -7, 0, 0, &mut r, &mut out), ERR_KIND);
        let hook = vec![0u8; 3];
        let armor = vec![0i32; 3];
        let material = vec![0u8; 6196];
        assert_eq!(trs_item_env_set(6196, hook.as_ptr(), 3, armor.as_ptr(), armor.as_ptr(), 3, material.as_ptr(), 6196), ERR_ENV_RANGE);
        let armor = vec![0i32; 6196];
        assert_eq!(trs_item_env_set(6196, hook.as_ptr(), 3, armor.as_ptr(), armor.as_ptr(), 6196, material.as_ptr(), 6196), OK);
    }
}
