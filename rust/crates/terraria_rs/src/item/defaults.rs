//! The item defaults interpreter (plans/59 D3, I36-003). `SetDefaults(type)` is `ResetStats(type)`, then
//! `SetDefaults1..5` (the ops in `defaults_table::ITEM_DEFAULT_OPS`, in order), then the post-steps (not yet ported).
//!
//! Strict mode refuses (returns `Err`) at the first Raw statement or helper call; literal mode skips them and counts
//! them, for tests and coverage only.

use super::defaults_table::{set_item_field, ITEM_DEFAULT_OPS, HELPER_NAMES, RAW_TEXT};
use crate::item_record::ItemRecord;

/// Index of a field in `ItemRecord` (its position in the generated struct).
pub type RecordField = u8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lit {
    I(i64),
    F(f32),
}

impl Lit {
    pub fn as_i64(self) -> i64 {
        match self {
            Lit::I(v) => v,
            Lit::F(f) => f as i64,
        }
    }
    pub fn as_f32(self) -> f32 {
        match self {
            Lit::I(v) => v as f32,
            Lit::F(f) => f,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cond {
    Eq(i32),
    Range(i32, i32),
}

impl Cond {
    pub fn holds(self, t: i32) -> bool {
        match self {
            Cond::Eq(v) => t == v,
            Cond::Range(lo, hi) => t >= lo && t <= hi,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DefaultOp {
    Set { field: RecordField, lit: Lit },
    Helper { kind: u8, args: &'static [Lit] },
    Raw(usize),
    Return,
    Switch { cases: &'static [(i32, &'static [DefaultOp])], default: &'static [DefaultOp] },
    If { cond: Cond, then: &'static [DefaultOp], otherwise: &'static [DefaultOp] },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DefaultsError {
    /// A statement the table does not express; `RAW_TEXT[id]` is its source text.
    Raw(usize),
    /// A helper call whose body is not native yet; `HELPER_NAMES[kind]` is its name.
    Helper(u8),
    /// A food type: pristine takes `SetFoodDefaults`, which is not native yet.
    Food,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Flow {
    Continue,
    Return,
}

/// Counts of what a literal-mode run skipped.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Skipped {
    pub raw: u32,
    pub helper: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Strict,
    Literal,
}

fn run(ops: &[DefaultOp], t: i32, rec: &mut ItemRecord, mode: Mode, skipped: &mut Skipped) -> Result<Flow, DefaultsError> {
    for op in ops {
        match *op {
            DefaultOp::Set { field, lit } => set_item_field(rec, field, lit),
            DefaultOp::Helper { kind, .. } => match mode {
                Mode::Strict => return Err(DefaultsError::Helper(kind)),
                Mode::Literal => skipped.helper += 1,
            },
            DefaultOp::Raw(id) => match mode {
                Mode::Strict => return Err(DefaultsError::Raw(id)),
                Mode::Literal => skipped.raw += 1,
            },
            DefaultOp::Return => return Ok(Flow::Return),
            DefaultOp::Switch { cases, default } => {
                let body = cases.iter().find(|(label, _)| *label == t).map(|(_, b)| *b).unwrap_or(default);
                if run(body, t, rec, mode, skipped)? == Flow::Return {
                    return Ok(Flow::Return);
                }
            }
            DefaultOp::If { cond, then, otherwise } => {
                let body = if cond.holds(t) { then } else { otherwise };
                if run(body, t, rec, mode, skipped)? == Flow::Return {
                    return Ok(Flow::Return);
                }
            }
        }
    }
    Ok(Flow::Continue)
}

/// Which `SetDefaultsN` pristine `SetDefaults(type)` calls for a non-food type (Item.cs 48673-48936):
/// `type <= 1000` -> 1, `<= 2001` -> 2, `<= 3000` -> 3, `<= 3989` -> 4, else 5. Food types take `SetFoodDefaults`
/// instead, chosen by `ItemID.Sets.IsFood`, which is not in the table (the caller passes `is_food`).
pub fn method_for_type(t: i32) -> usize {
    if t <= 1000 {
        0
    } else if t <= 2001 {
        1
    } else if t <= 3000 {
        2
    } else if t <= 3989 {
        3
    } else {
        4
    }
}

/// Runs the table for `t` over `rec` (which the caller has reset), as pristine `SetDefaults(type)` does for the
/// switch part: one `SetDefaultsN` by range. Strict: refuses food types and any Raw or helper op.
pub fn apply_table_strict(rec: &mut ItemRecord, t: i32, is_food: bool) -> Result<(), DefaultsError> {
    if is_food {
        return Err(DefaultsError::Food);
    }
    let mut skipped = Skipped::default();
    // Return ends only its own SetDefaultsN call, as the C# `return;` does.
    run(ITEM_DEFAULT_OPS[method_for_type(t)], t, rec, Mode::Strict, &mut skipped).map(|_| ())
}

/// Literal-only run for tests and coverage: applies the literal Set ops of the one `SetDefaultsN` for `t` and counts
/// the Raw and helper ops it skipped. Food is not checked here.
pub fn apply_table_literal(rec: &mut ItemRecord, t: i32) -> Skipped {
    let mut skipped = Skipped::default();
    let _ = run(ITEM_DEFAULT_OPS[method_for_type(t)], t, rec, Mode::Literal, &mut skipped);
    skipped
}

/// The source text of a Raw op, for error messages and coverage.
pub fn raw_text(id: usize) -> &'static str {
    RAW_TEXT.get(id).copied().unwrap_or("?")
}

/// The name of a helper call.
pub fn helper_name(kind: u8) -> &'static str {
    HELPER_NAMES.get(kind as usize).copied().unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zeroed() -> ItemRecord {
        // SAFETY: ItemRecord is repr(C, packed) plain integers and bytes; all-zero is a valid value.
        unsafe { std::mem::zeroed() }
    }

    #[test]
    fn type_1_literal_fields_match_pristine_set_defaults1_case_1() {
        // Item.cs SetDefaults1, case 1 (pristine lines 1399-1413): useStyle 1, useTurn, useAnimation 20, useTime 13,
        // autoReuse, width 24, height 28, damage 5, pick 40, UseSound (raw), knockBack 2f, value 2000, melee.
        let mut r = zeroed();
        let skipped = apply_table_literal(&mut r, 1);
        assert_eq!({ r.use_style }, 1);
        assert_eq!({ r.use_turn }, 1);
        assert_eq!({ r.use_animation }, 20);
        assert_eq!({ r.use_time }, 13);
        assert_eq!({ r.auto_reuse }, 1);
        assert_eq!({ r.width }, 24);
        assert_eq!({ r.height }, 28);
        assert_eq!({ r.damage }, 5);
        assert_eq!({ r.pick }, 40);
        assert_eq!({ r.knock_back }, 2.0);
        assert_eq!({ r.value }, 2000);
        assert_eq!({ r.melee }, 1);
        assert!(skipped.raw >= 1, "UseSound = SoundID.Item1 is a raw statement");
    }

    #[test]
    fn type_2_sets_consumable_and_tile_zero() {
        // Item.cs SetDefaults1, case 2: consumable true, createTile 0, width 12, height 12.
        let mut r = zeroed();
        apply_table_literal(&mut r, 2);
        assert_eq!({ r.consumable }, 1);
        assert_eq!({ r.create_tile }, 0);
        assert_eq!({ r.width }, 12);
        assert_eq!({ r.height }, 12);
    }

    #[test]
    fn type_1367_is_in_set_defaults2_and_returns_early() {
        // Item.cs SetDefaults2, case 1367: createTile 240, width 30, height 30, placeStyle 7, rare 1, return;
        // (value = sellPrice(...) is raw and comes before the return).
        let mut r = zeroed();
        apply_table_literal(&mut r, 1367);
        assert_eq!({ r.create_tile }, 240);
        assert_eq!({ r.width }, 30);
        assert_eq!({ r.height }, 30);
        assert_eq!({ r.place_style }, 7);
        assert_eq!({ r.rare }, 1);
    }

    #[test]
    fn strict_mode_refuses_raw_statements_with_their_text() {
        let mut r = zeroed();
        match apply_table_strict(&mut r, 1, false) {
            Err(DefaultsError::Raw(id)) => assert!(raw_text(id).contains("=")),
            other => panic!("expected a Raw refusal, got {other:?}"),
        }
    }

    #[test]
    fn method_ranges_follow_pristine_set_defaults() {
        assert_eq!(method_for_type(1), 0);
        assert_eq!(method_for_type(1000), 0);
        assert_eq!(method_for_type(1001), 1);
        assert_eq!(method_for_type(2001), 1);
        assert_eq!(method_for_type(2002), 2);
        assert_eq!(method_for_type(3000), 2);
        assert_eq!(method_for_type(3001), 3);
        assert_eq!(method_for_type(3989), 3);
        assert_eq!(method_for_type(3990), 4);
        assert_eq!(method_for_type(6195), 4);
    }

    #[test]
    fn table_has_every_method_and_only_known_fields() {
        assert_eq!(ITEM_DEFAULT_OPS.len(), crate::item::defaults_table::SET_DEFAULTS_METHODS);
        assert!(!RAW_TEXT.is_empty());
        assert!(!HELPER_NAMES.is_empty());
    }

    #[test]
    fn set_ops_only_name_record_fields() {
        fn walk(ops: &[DefaultOp], max: u8) {
            for op in ops {
                match op {
                    DefaultOp::Set { field, .. } => assert!((*field as usize) < crate::item_record::ITEM_RECORD_FIELDS && *field < max),
                    DefaultOp::Switch { cases, default } => {
                        for (_, b) in cases.iter() {
                            walk(b, max);
                        }
                        walk(default, max);
                    }
                    DefaultOp::If { then, otherwise, .. } => {
                        walk(then, max);
                        walk(otherwise, max);
                    }
                    _ => {}
                }
            }
        }
        for m in ITEM_DEFAULT_OPS {
            walk(m, 105);
        }
    }
}
