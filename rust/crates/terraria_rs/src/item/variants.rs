//! Item variants as data (plans/59 D8, step 1). The `AddVariant` table is generated (`variant_table.rs`,
//! tools/gen-item-defaults.py from pristine `GameContent/Items/ItemVariants.cs`); this module is the lookup and the
//! selection rule of `ItemVariants.SelectVariant` / `HasVariant`. A variant is an id (0 is no variant): the record does
//! not hold it, and `SetDefaults` returns the id it chose (the bridge maps it to the managed `ItemVariant`).

pub use super::variant_table::{
    CONDITION_GET_GOOD_WORLD, CONDITION_MECHDUSA_WORLD, CONDITION_REMIX_WORLD, CONDITION_SKYBLOCK_WORLD,
    VARIANT_DISABLED_BOSS_SUMMON, VARIANT_ENABLED, VARIANT_REBALANCED, VARIANT_STRONGER, VARIANT_WEAKER,
};
use super::variant_table::VARIANTS;

/// The variants registered for `t`, in registration order: (variant id, condition ids). Empty for a type with none.
pub fn variants_of(t: i32) -> &'static [(u8, &'static [u8])] {
    VARIANTS.iter().find(|(ty, _)| *ty == t).map(|(_, vs)| *vs).unwrap_or(&[])
}

/// `ItemVariants.HasVariant(t, variant)`.
pub fn has_variant(t: i32, variant: u8) -> bool {
    variants_of(t).iter().any(|(v, _)| *v == variant)
}

/// `ItemVariants.SelectVariant(t)`: the first variant with any condition met (`AnyConditionMet`), or 0. A variant with
/// no condition is never selected (`Any` over an empty list is false).
pub fn select_variant(t: i32, condition_met: impl Fn(u8) -> bool) -> u8 {
    for (variant, conditions) in variants_of(t) {
        if conditions.iter().any(|c| condition_met(*c)) {
            return *variant;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stronger_for_remix_only_and_none_without_condition() {
        assert_eq!(select_variant(112, |c| c == CONDITION_REMIX_WORLD), VARIANT_STRONGER);
        assert_eq!(select_variant(112, |_| false), 0);
        // 197 is Rebalanced under Get Good; under Remix it has no variant.
        assert_eq!(select_variant(197, |c| c == CONDITION_REMIX_WORLD), 0);
        assert_eq!(select_variant(197, |c| c == CONDITION_GET_GOOD_WORLD), VARIANT_REBALANCED);
    }

    #[test]
    fn has_variant_follows_the_table() {
        assert!(has_variant(5334, VARIANT_ENABLED));
        assert!(!has_variant(5334, VARIANT_WEAKER));
        assert!(!has_variant(1, VARIANT_STRONGER));
        assert_eq!(variants_of(1), &[] as &[(u8, &[u8])]);
    }

    #[test]
    fn mechdusa_and_skyblock_rows() {
        assert_eq!(select_variant(556, |c| c == CONDITION_MECHDUSA_WORLD), VARIANT_DISABLED_BOSS_SUMMON);
        assert_eq!(select_variant(5688, |c| c == CONDITION_SKYBLOCK_WORLD), VARIANT_WEAKER);
    }
}
