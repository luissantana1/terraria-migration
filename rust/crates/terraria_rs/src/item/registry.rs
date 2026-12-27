//! The item registry's count (`ItemID.Count` of the running content), a runtime value (mod-readiness rule 1: no
//! compile-time content counts, mods add items). The C# side sets it once, when the bridge comes up, through
//! `trs_item_registry_set_count`; every reader takes it from here. Unset, a reader gets `ERR_ENV_NOT_SET`, not a default.

use std::sync::atomic::{AtomicI32, Ordering};

use super::defaults_env::{ERR_ENV_NOT_SET, ERR_ENV_RANGE};

static ITEM_COUNT: AtomicI32 = AtomicI32::new(0);

/// Sets the registry's count. Only a positive count is accepted, and a second set must agree with the first.
pub fn set_item_count(count: i32) -> Result<(), i32> {
    if count <= 0 {
        return Err(ERR_ENV_RANGE);
    }
    match ITEM_COUNT.compare_exchange(0, count, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) => Ok(()),
        Err(prev) if prev == count => Ok(()),
        Err(_) => Err(ERR_ENV_RANGE),
    }
}

/// The registry's count with the items of mods, or `ERR_ENV_NOT_SET` before the bridge set it.
pub fn item_count() -> Result<i32, i32> {
    match ITEM_COUNT.load(Ordering::SeqCst) {
        0 => Err(ERR_ENV_NOT_SET),
        n => Ok(n + super::modded::count() - super::defaults_table::VANILLA_ITEM_COUNT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_is_set_once_and_read_back() {
        // Tests share the process (whichever test runs first sets the count): assert only the set semantics.
        assert_eq!(set_item_count(0), Err(ERR_ENV_RANGE));
        assert_eq!(set_item_count(6196), Ok(()));
        assert_eq!(set_item_count(6196), Ok(()));
        assert_eq!(set_item_count(6197), Err(ERR_ENV_RANGE));
        assert_eq!(item_count(), Ok(6196));
    }
}
