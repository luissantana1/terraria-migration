//! Stacking, merging and the item predicates they read (plans/59 I36-005; pristine Item.cs 49554-49605, 49877-49884,
//! 47852-47935, 1177-1193, 1160-1175, 386-400, 353-361; Utils.Clamp). Pure functions: the caller supplies the record
//! fields and the lookups (`ItemID.Sets` overrides, `Main.vanityPet`, `Main.projHook`, `SetDefaults`'s max stack for an
//! air slot) that are not in the table yet, as explicit inputs.

/// `Item.CanStack(item1, item2)`: the same type and the same prefix.
pub fn can_stack(type1: i32, prefix1: u8, type2: i32, prefix2: u8) -> bool {
    if type1 == type2 {
        prefix1 == prefix2
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_stack_needs_type_and_prefix() {
        assert!(can_stack(5, 0, 5, 0));
        assert!(!can_stack(5, 0, 5, 3));
        assert!(!can_stack(5, 0, 6, 0));
    }

}
