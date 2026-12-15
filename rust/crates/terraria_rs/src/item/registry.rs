//! The item registry's count (`ItemID.Count` of the running content), a runtime value (mod-readiness rule 1: no
//! compile-time content counts, mods add items). The C# side sets it once, when the bridge comes up, through
//! `trs_item_registry_set_count`; every reader takes it from here. Unset, a reader gets `ERR_ENV_NOT_SET`, not a default.

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};

use super::defaults_env::{ERR_ENV_NOT_SET, ERR_ENV_RANGE};

static ITEM_COUNT: AtomicI32 = AtomicI32::new(0);

/// The world's variant conditions (bit k-1 is `CONDITION` k of `item::variant_table`) and `Main.infectedSeed`
/// (`WORLD_INFECTED_SEED`), with `WORLD_SET` once the bridge pushed them. World state, not content: the C# side pushes
/// them before each native run that may set item defaults (`trs_item_set_world_conditions`).
static WORLD_CONDITIONS: AtomicU32 = AtomicU32::new(0);
pub const WORLD_INFECTED_SEED: u32 = 1 << 16;
const WORLD_SET: u32 = 1 << 31;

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

/// The registry's count, or `ERR_ENV_NOT_SET` before the bridge set it.
pub fn item_count() -> Result<i32, i32> {
    match ITEM_COUNT.load(Ordering::SeqCst) {
        0 => Err(ERR_ENV_NOT_SET),
        n => Ok(n),
    }
}

/// Records the world's variant conditions and `Main.infectedSeed` (`WORLD_INFECTED_SEED`).
pub fn set_world_conditions(bits: u32) {
    WORLD_CONDITIONS.store(bits | WORLD_SET, Ordering::SeqCst);
}

/// `ItemVariantCondition.IsMet()` for condition id `condition` (1-based), or `None` before the bridge pushed the world.
pub fn world_condition(condition: u8) -> Option<bool> {
    if !(1..=16).contains(&condition) {
        return Some(false);
    }
    world_bit(1 << (condition - 1))
}

/// The pushed world word (the condition bits and `WORLD_INFECTED_SEED`), or `None` before the bridge pushed the world.
pub fn world_word() -> Option<u32> {
    let w = WORLD_CONDITIONS.load(Ordering::SeqCst);
    if w & WORLD_SET == 0 {
        None
    } else {
        Some(w & !WORLD_SET)
    }
}

/// `Main.infectedSeed`, or `None` before the bridge pushed the world.
pub fn world_infected_seed() -> Option<bool> {
    world_bit(WORLD_INFECTED_SEED)
}

fn world_bit(bit: u32) -> Option<bool> {
    let w = WORLD_CONDITIONS.load(Ordering::SeqCst);
    if w & WORLD_SET == 0 {
        None
    } else {
        Some(w & bit != 0)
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
