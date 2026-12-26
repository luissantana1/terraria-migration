//! Item variants as data (plans/59 D8, step 1). The `AddVariant` table is generated (`variant_table.rs`,
//! tools/gen-item-defaults.py from pristine `GameContent/Items/ItemVariants.cs`); this module is the lookup and the
//! selection rule of `ItemVariants.SelectVariant` / `HasVariant`. A variant is an id (0 is no variant): the record does
//! not hold it, and `SetDefaults` returns the id it chose (the bridge maps it to the managed `ItemVariant`).

use super::variant_table::VARIANTS;

/// The variants registered for `t`, in registration order: (variant id, condition ids). Empty for a type with none.
pub(crate) fn variants_of(t: i32) -> &'static [(u8, &'static [u8])] {
    VARIANTS.iter().find(|(ty, _)| *ty == t).map(|(_, vs)| *vs).unwrap_or(&[])
}

/// `ItemVariants.HasVariant(t, variant)`.
pub(crate) fn has_variant(t: i32, variant: u8) -> bool {
    variants_of(t).iter().any(|(v, _)| *v == variant)
}

/// `ItemVariants.SelectVariant(t)`: the first variant with any condition met (`AnyConditionMet`), or 0. A variant with
/// no condition is never selected (`Any` over an empty list is false).
pub(crate) fn select_variant(t: i32, condition_met: impl Fn(u8) -> bool) -> u8 {
    for (variant, conditions) in variants_of(t) {
        if conditions.iter().any(|c| condition_met(*c)) {
            return *variant;
        }
    }
    0
}
