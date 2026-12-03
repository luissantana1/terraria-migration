//! The production `DefaultsEnv` for `SetDefaults` (ABI 36, plans/59 step 1). Every registry value the run reads is passed
//! in with the call (`trs_item_set_defaults`): the item count, `Main.projHook` and `ItemID.Sets.IsAMaterial` as the
//! managed bool arrays (pinned for the call, not copied, so a value set after startup is seen), the two dye lookups for
//! the call's own type, the four world conditions of the variants and `Main.infectedSeed`. A lookup outside an array, or
//! a dye lookup for another type, is recorded and the export returns `ERR_ENV_RANGE`: an error, not a default.

use std::cell::Cell;

use super::defaults::{apply_defaults_with_variant, ColorSource, ColorValue, DefaultsEnv, DefaultsError};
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
/// The run read a dye lookup for another type (the record's `type` changed, e.g. `this.type = 227`): the caller answers
/// with that type's dye values and runs again (`DefaultsOut::dye_request`).
pub const ERR_DYE_REQUEST: i32 = -9;

/// The `UseSound` output kinds (`trs_item_set_defaults`): untouched, `null`, or a sound name.
pub const SOUND_NONE: i32 = 0;
pub const SOUND_NULL: i32 = 1;
pub const SOUND_NAME: i32 = 2;

/// The registry values of one call.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// `ItemID.Count`.
    pub item_count: i32,
    /// `Main.projHook` (one byte per projectile id; non-zero is true).
    pub proj_hook: &'a [u8],
    /// `ItemID.Sets.IsAMaterial` (one byte per item id).
    pub is_a_material: &'a [u8],
    /// Bit k-1 is `CONDITION_*` k (`item::variant_table`): Remix, Get Good, Mechdusa, Skyblock.
    pub conditions: u32,
    pub infected_seed: bool,
    /// Two item types whose dye values are given: the call's own and the one a nested `SetDefaults` needs (the answer to
    /// an `ERR_DYE_REQUEST`). `dye` is `GameShaders.Armor` and `GameShaders.Hair` `GetShaderIdFromItemId` of each type.
    pub dye_types: [i32; 2],
    pub dye: [(i32, i32); 2],
}

/// One call's environment: the inputs, the call's type, and whether a lookup went outside its array.
struct CallEnv<'a> {
    inputs: Inputs<'a>,
    call_type: i32,
    out_of_range: Cell<bool>,
    /// The type of a dye lookup that is not the call's (the first one; see `ERR_DYE_REQUEST`).
    dye_request: Cell<Option<i32>>,
}

impl CallEnv<'_> {
    fn array_at(&self, table: &[u8], id: i32) -> bool {
        match usize::try_from(id).ok().and_then(|i| table.get(i)) {
            Some(v) => *v != 0,
            None => {
                self.out_of_range.set(true);
                false
            }
        }
    }
    /// The dye value of `id` (`hair` picks the second member of each pair): a given type answers, another asks.
    fn dye_of(&self, id: i32, hair: bool) -> i32 {
        match self.inputs.dye_types.iter().position(|t| *t == id) {
            Some(k) => {
                let (armor, hair_value) = self.inputs.dye[k];
                if hair { hair_value } else { armor }
            }
            None => {
                if self.dye_request.get().is_none() {
                    self.dye_request.set(Some(id));
                }
                0
            }
        }
    }
}

impl DefaultsEnv for CallEnv<'_> {
    fn item_count(&self) -> i32 {
        self.inputs.item_count
    }
    fn proj_hook(&self, id: i32) -> bool {
        self.array_at(self.inputs.proj_hook, id)
    }
    fn variant_condition(&self, condition: u8) -> bool {
        condition >= 1 && condition <= 32 && (self.inputs.conditions >> (condition - 1)) & 1 != 0
    }
    fn infected_seed(&self) -> bool {
        self.inputs.infected_seed
    }
    fn dye_armor(&self, id: i32) -> i32 {
        self.dye_of(id, false)
    }
    fn dye_hair(&self, id: i32) -> i32 {
        self.dye_of(id, true)
    }
    fn is_a_material(&self, id: i32) -> bool {
        self.array_at(self.inputs.is_a_material, id)
    }
}

/// The result of one `SetDefaults` run: the chosen variant id (0 is none), the sound output, and the two presentation
/// flags (a colour write, `RebuildTooltip`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DefaultsResult {
    pub variant: u8,
    pub sound_kind: i32,
    pub sound_name: &'static str,
    pub color: ColorValue,
    pub rebuild_tooltip: bool,
}

/// `Item.SetDefaults(item_type, variant)` over `rec` with the call's inputs. `variant_arg` is `None` for the world-selected
/// variant (C# `variant == null`). Errors are the export codes.
pub fn set_defaults(
    inputs: &Inputs,
    rec: &mut ItemRecord,
    item_type: i32,
    variant_arg: Option<u8>,
) -> Result<DefaultsResult, i32> {
    run_defaults(inputs, rec, item_type, variant_arg).0
}

/// `set_defaults`, and the dye type the run asked for when it read a dye lookup of another type (`ERR_DYE_REQUEST`).
pub fn run_defaults(
    inputs: &Inputs,
    rec: &mut ItemRecord,
    item_type: i32,
    variant_arg: Option<u8>,
) -> (Result<DefaultsResult, i32>, Option<i32>) {
    let env = CallEnv {
        inputs: *inputs,
        call_type: item_type,
        out_of_range: Cell::new(false),
        dye_request: Cell::new(None),
    };
    let run = apply_defaults_with_variant(rec, item_type, &env, variant_arg);
    if let Some(id) = env.dye_request.get() {
        return (Err(ERR_DYE_REQUEST), Some(id));
    }
    if env.out_of_range.get() {
        return (Err(ERR_ENV_RANGE), None);
    }
    (finish(run), None)
}

fn finish(
    run: Result<(super::defaults::Outputs, u8), DefaultsError>,
) -> Result<DefaultsResult, i32> {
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
    Ok(DefaultsResult {
        variant,
        sound_kind,
        sound_name,
        color: out.color,
        rebuild_tooltip: out.rebuild_tooltip,
    })
}

/// The export's encoding of `ColorValue` (see `DefaultsOut::color_kind`).
fn color_kind(c: ColorValue) -> i32 {
    match c {
        ColorValue::Default => 0,
        ColorValue::Literal(..) => 1,
        ColorValue::Player(ColorSource::Hair) => 2,
        ColorValue::Player(ColorSource::Pants) => 3,
        ColorValue::Player(ColorSource::Shirt) => 4,
        ColorValue::Player(ColorSource::Skin) => 5,
    }
}

fn color_part(c: ColorValue, k: usize) -> i32 {
    match c {
        ColorValue::Literal(r, g, b, a) => [r, g, b, a][k],
        _ => 0,
    }
}

/// Sets the item registry's count (`ItemID.Count` of the running content). The C# bridge calls it once, when the
/// Rust library comes up. Returns 0, or `ERR_ENV_RANGE` for a count that is not positive or disagrees with an earlier one.
#[no_mangle]
pub extern "C" fn trs_item_registry_set_count(count: i32) -> i32 {
    crate::guard(|| match super::registry::set_item_count(count) {
        Ok(()) => 0,
        Err(e) => e,
    })
}

/// Pushes the world's variant conditions (bit k-1 is `CONDITION` k of `item::variant_table`) and `Main.infectedSeed`
/// (bit 16) for the native envs that set item defaults outside `trs_item_set_defaults` (world items, loot, drops, the
/// player's pickups). Returns 0.
#[no_mangle]
pub extern "C" fn trs_item_set_world_conditions(bits: u32) -> i32 {
    crate::guard(|| {
        super::registry::set_world_conditions(bits);
        0
    })
}

/// What `trs_item_set_defaults` returns besides the record: the variant id, the sound kind and name (a UTF-8 slice of
/// static data), and the presentation flags. `presentation` 1 means the caller runs the managed body instead.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DefaultsOut {
    pub variant: i32,
    pub sound_kind: i32,
    pub sound_ptr: *const u8,
    pub sound_len: i32,
    /// The colour: 0 default, 1 literal (`color_r..color_a`), 2 hair, 3 pants, 4 shirt, 5 skin of the local player.
    pub color_kind: i32,
    pub color_r: i32,
    pub color_g: i32,
    pub color_b: i32,
    pub color_a: i32,
    pub rebuild_tooltip: i32,
    /// With `ERR_DYE_REQUEST`: the type whose dye values the caller passes on the next try.
    pub dye_request: i32,
}

/// `SetDefaults(item_type, variant)` on `record` (in and out: the caller packs the managed item first). `variant_arg` is
/// -1 for the world-selected variant, else the variant id. `conditions` is a bit mask (bit k-1: condition k is met).
/// `proj_hook` and `is_a_material` are the managed bool arrays, read for the call only (pinned by the caller). `dye_armor`
/// and `dye_hair` are the dye lookups of `item_type`. Writes `out`; returns OK or an `ERR_*` code.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_item_set_defaults(
    item_type: i32,
    variant_arg: i32,
    conditions: u32,
    infected_seed: i32,
    dye_type: i32,
    dye_armor: i32,
    dye_hair: i32,
    dye_type2: i32,
    dye_armor2: i32,
    dye_hair2: i32,
    item_count: i32,
    proj_hook: *const u8,
    proj_len: i32,
    is_a_material: *const u8,
    material_len: i32,
    record: *mut ItemRecord,
    out: *mut DefaultsOut,
) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if record.is_null() || out.is_null() || proj_hook.is_null() || is_a_material.is_null() {
            return ERR_NULL;
        }
        // The count is the registry's (set once by `trs_item_registry_set_count`): a call that disagrees is an error.
        match super::registry::item_count() {
            Ok(n) if n == item_count => {}
            _ => return ERR_ENV_RANGE,
        }
        if proj_len < 0 || material_len != item_count {
            return ERR_ENV_RANGE;
        }
        let variant = match variant_arg {
            -1 => None,
            v if (0..=255).contains(&v) => Some(v as u8),
            _ => return ERR_KIND,
        };
        // SAFETY: the caller passes arrays of the given lengths, valid for this call only, and a valid exclusive record
        // and out pointer.
        let (hook, material, rec) = unsafe {
            (
                std::slice::from_raw_parts(proj_hook, proj_len as usize),
                std::slice::from_raw_parts(is_a_material, material_len as usize),
                &mut *record,
            )
        };
        let inputs = Inputs {
            item_count,
            proj_hook: hook,
            is_a_material: material,
            conditions,
            infected_seed: infected_seed != 0,
            dye_types: [dye_type, dye_type2],
            dye: [(dye_armor, dye_hair), (dye_armor2, dye_hair2)],
        };
        match run_defaults(&inputs, rec, item_type, variant) {
            (Err(ERR_DYE_REQUEST), Some(id)) => {
                // SAFETY: `out` is valid (checked above).
                unsafe { (*out).dye_request = id };
                ERR_DYE_REQUEST
            }
            (Err(code), _) => code,
            (Ok(r), _) => {
                // SAFETY: `out` is a valid pointer (checked above).
                unsafe {
                    *out = DefaultsOut {
                        variant: r.variant as i32,
                        sound_kind: r.sound_kind,
                        sound_ptr: r.sound_name.as_ptr(),
                        sound_len: r.sound_name.len() as i32,
                        color_kind: color_kind(r.color),
                        color_r: color_part(r.color, 0),
                        color_g: color_part(r.color, 1),
                        color_b: color_part(r.color, 2),
                        color_a: color_part(r.color, 3),
                        rebuild_tooltip: r.rebuild_tooltip as i32,
                        dye_request: 0,
                    };
                }
                OK
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::variant_table::{CONDITION_REMIX_WORLD, VARIANT_STRONGER};

    /// The inputs of a call of type `t` (its dye values are the test's: armor 0, hair -1).
    fn at<'a>(t: i32, hook: &'a [u8], material: &'a [u8]) -> Inputs<'a> {
        Inputs { dye_types: [t, -1], dye: [(0, -1), (0, -1)], ..inputs(hook, material) }
    }

    fn inputs<'a>(hook: &'a [u8], material: &'a [u8]) -> Inputs<'a> {
        Inputs { item_count: crate::item::defaults_table::VANILLA_ITEM_COUNT, proj_hook: hook, is_a_material: material, conditions: 0, infected_seed: false, dye_types: [0, -1], dye: [(0, -1), (0, -1)] }
    }

    #[test]
    fn set_defaults_uses_the_call_inputs_and_conditions() {
        let (hook, mat) = (vec![0u8; 1136], vec![0u8; 6196]);
        let mut r = ItemRecord::default();
        let got = set_defaults(&at(112, &hook, &mat), &mut r, 112, None).unwrap();
        assert_eq!(got.variant, 0);
        let mut r = ItemRecord::default();
        let mut i = inputs(&hook, &mat);
        i.conditions = 1 << (CONDITION_REMIX_WORLD - 1);
        let got = set_defaults(&Inputs { dye_types: [112, -1], ..i }, &mut r, 112, None).unwrap();
        assert_eq!(got.variant, VARIANT_STRONGER);
        assert_eq!({ r.type_ }, 112);
    }

    #[test]
    fn sound_outputs_are_reported_by_kind() {
        let (hook, mat) = (vec![0u8; 1136], vec![0u8; 6196]);
        let mut r = ItemRecord::default();
        let got = set_defaults(&at(1, &hook, &mat), &mut r, 1, None).unwrap();
        assert_eq!((got.sound_kind, got.sound_name), (SOUND_NAME, "SoundID.Item1"));
    }

    #[test]
    fn a_lookup_outside_its_array_is_an_error_not_a_default() {
        let hook = vec![0u8; 10];
        let mat = vec![0u8; 6196];
        let env = CallEnv { inputs: inputs(&hook, &mat), call_type: 1050, out_of_range: Cell::new(false), dye_request: Cell::new(None) };
        assert!(!env.proj_hook(3));
        assert!(!env.out_of_range.get());
        assert!(!env.proj_hook(10));
        assert!(env.out_of_range.get(), "a lookup past the array is recorded, not silently false");
        let env = CallEnv { inputs: Inputs { dye_types: [1050, -1], dye: [(7, -1), (0, -1)], ..inputs(&hook, &mat) }, call_type: 1050, out_of_range: Cell::new(false), dye_request: Cell::new(None) };
        assert_eq!(env.dye_armor(1050), 7);
        assert_eq!(env.dye_request.get(), None);
        assert_eq!(env.dye_armor(3), 0);
        assert_eq!(env.dye_request.get(), Some(3), "a dye lookup for another type asks the caller for it");
    }

    #[test]
    fn a_type_that_changes_its_own_type_asks_for_the_new_dye() {
        // 226 sets `this.type = 227` (Item.cs 4195): the managed dye lookup then reads 227.
        let (hook, mat) = (vec![0u8; 1136], vec![0u8; 6196]);
        let mut r = ItemRecord::default();
        let (res, req) = run_defaults(&at(226, &hook, &mat), &mut r, 226, None);
        assert_eq!(res, Err(ERR_DYE_REQUEST));
        assert_eq!(req, Some(227));
        let mut r = ItemRecord::default();
        let i = Inputs { dye_types: [227, -1], dye: [(0, -1), (0, -1)], ..inputs(&hook, &mat) };
        assert!(set_defaults(&i, &mut r, 226, None).is_ok());
        assert_eq!({ r.type_ }, 227);
    }

    #[test]
    fn type_3873_does_not_read_a_projectile_hook_past_the_array() {
        // Regression (the break fix in gen-item-defaults.py): `shoot = 541 + type - 3278` ran for 3873 and set shoot to
        // 1136, one past ProjectileID.Count; the projHook lookup of the default run then failed.
        let (hook, mat) = (vec![0u8; 1136], vec![0u8; 6196]);
        let mut r = ItemRecord::default();
        assert!(set_defaults(&at(3873, &hook, &mat), &mut r, 3873, None).is_ok());
        assert_eq!({ r.shoot }, 0);
    }

    #[test]
    fn exports_check_their_arguments() {
        let mut r = ItemRecord::default();
        let mut out = DefaultsOut { variant: 0, sound_kind: 0, sound_ptr: std::ptr::null(), sound_len: 0, color_kind: 0, color_r: 0, color_g: 0, color_b: 0, color_a: 0, rebuild_tooltip: 0, dye_request: 0 };
        let (hook, mat) = (vec![0u8; 1136], vec![0u8; 6196]);
        assert_eq!(super::super::registry::set_item_count(6196), Ok(()));
        let call = |t: i32, v: i32, rec: *mut ItemRecord, o: *mut DefaultsOut, m: &[u8]| unsafe {
            trs_item_set_defaults(t, v, 0, 0, t, 0, -1, -1, 0, -1, 6196, hook.as_ptr(), 1136, m.as_ptr(), m.len() as i32, rec, o)
        };
        assert_eq!(call(1, -1, std::ptr::null_mut(), &mut out, &mat), ERR_NULL);
        assert_eq!(call(1, -7, &mut r, &mut out, &mat), ERR_KIND);
        assert_eq!(call(1, -1, &mut r, &mut out, &mat[..10]), ERR_ENV_RANGE);
        assert_eq!(call(1, -1, &mut r, &mut out, &mat), OK);
        assert_eq!(out.sound_kind, SOUND_NAME);
    }
}
