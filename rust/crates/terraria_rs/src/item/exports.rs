//! Direct exports for the pure item arithmetic of ABI 36 (plans/59, step 2): prices, store value, the prefix rarity
//! step, the stacking predicates and `TryAddStack`, and the prefix stat multipliers. Each export takes the few fields
//! it reads, as scalars (no record pack per call). Return codes: 0 or 1 for a boolean, `ERR_NULL` for a null pointer.

use super::defaults_env::ERR_NULL;
use super::prefix::{prefix_item, try_get_prefix_stat_multipliers};
use super::stacking::{can_stack, try_add_stack, StackSlot};
use super::value::{buy_price, prefix_rarity, sell_price, store_value};
use crate::item_record::ItemRecord;
use crate::unified_random::UnifiedRandom;

/// The RNG state passed in is not a valid `UnifiedRandom` state, or the draw failed.
pub const ERR_PREFIX_RNG: i32 = -10;

/// `Item.buyPrice` (`sell == 0`) and `Item.sellPrice` (`sell == 1`) of `(platinum, gold, silver, copper)`.
#[no_mangle]
pub extern "C" fn trs_item_price(platinum: i32, gold: i32, silver: i32, copper: i32, sell: i32) -> i32 {
    crate::guard(|| if sell != 0 { sell_price(platinum, gold, silver, copper) } else { buy_price(platinum, gold, silver, copper) })
}

/// `Item.GetStoreValue()`: `custom` when `has_custom` is nonzero, else `value`.
#[no_mangle]
pub extern "C" fn trs_item_store_value(has_custom: i32, custom: i32, value: i32) -> i32 {
    crate::guard(|| store_value(if has_custom != 0 { Some(custom) } else { None }, value))
}

/// The `rare` update of `Item.Prefix` from its value factor `num2` (the clamp included).
#[no_mangle]
pub extern "C" fn trs_item_prefix_rarity(rare: i32, num2: f32) -> i32 {
    crate::guard(|| prefix_rarity(rare, num2))
}

/// `Item.CanStack(item1, item2)`. The prefixes are bytes (`Item.prefix`); a value outside 0..=255 is `ERR_NULL`.
#[no_mangle]
pub extern "C" fn trs_item_can_stack(type1: i32, prefix1: i32, type2: i32, prefix2: i32) -> i32 {
    crate::guard(|| match (u8::try_from(prefix1), u8::try_from(prefix2)) {
        (Ok(p1), Ok(p2)) => can_stack(type1, p1, type2, p2) as i32,
        _ => ERR_NULL,
    })
}

/// `Item.TryAddStack(itemType, ref amountLeftToAdd)` over a slot (`item_type`, `stack`, `max_stack`), with `air_max` the
/// `maxStack` that `SetDefaults(itemType)` gives an air slot. Writes the new slot and the amount left to `out` (four i32:
/// type, stack, max stack, amount left). Returns 1 when something was added, 0 when not.
#[repr(C)]
pub struct StackOut {
    pub item_type: i32,
    pub stack: i32,
    pub max_stack: i32,
    pub left: i32,
}

#[no_mangle]
pub extern "C" fn trs_item_try_add_stack(slot_type: i32, slot_stack: i32, slot_max: i32, item_type: i32, amount_left: i32, air_max: i32, out: *mut StackOut) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return ERR_NULL;
        }
        let slot = StackSlot { item_type: slot_type, stack: slot_stack, max_stack: slot_max };
        let (new, left, added) = try_add_stack(slot, item_type, amount_left, air_max);
        unsafe {
            *out = StackOut { item_type: new.item_type, stack: new.stack, max_stack: new.max_stack, left };
        }
        added as i32
    })
}

/// `Item.TryGetPrefixStatMultipliersForItem(prefix, ...)` over the item fields it reads. Writes the multipliers and the
/// value to `out`; returns 1 where pristine returns true, 0 where it returns false (`out` is then not written).
#[repr(C)]
pub struct PrefixOut {
    pub dmg: f32,
    pub kb: f32,
    pub spd: f32,
    pub size: f32,
    pub shtspd: f32,
    pub mcst: f32,
    pub crt: i32,
    pub tagdmg: i32,
    pub arpen: i32,
    pub value: f32,
}

#[no_mangle]
pub extern "C" fn trs_item_prefix_multipliers(prefix: i32, damage: i32, use_animation: i32, mana: i32, knock_back: f32, out: *mut PrefixOut) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return ERR_NULL;
        }
        match try_get_prefix_stat_multipliers(prefix, damage, use_animation, mana, knock_back) {
            Some(st) => {
                let m = st.mult;
                unsafe {
                    *out = PrefixOut { dmg: m.dmg, kb: m.kb, spd: m.spd, size: m.size, shtspd: m.shtspd, mcst: m.mcst, crt: m.crt, tagdmg: m.tagdmg, arpen: m.arpen, value: st.value };
                }
                1
            }
            None => 0,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_exports_match_the_arithmetic() {
        assert_eq!(trs_item_price(0, 1, 50, 0, 0), buy_price(0, 1, 50, 0));
        assert_eq!(trs_item_price(0, 1, 50, 0, 1), sell_price(0, 1, 50, 0));
        assert_eq!(trs_item_store_value(1, 7, 9), 7);
        assert_eq!(trs_item_store_value(0, 7, 9), 9);
        assert_eq!(trs_item_can_stack(3, 0, 3, 0), 1);
        assert_eq!(trs_item_can_stack(3, 0, 3, 1), 0);
        assert_eq!(trs_item_can_stack(3, 256, 3, 0), ERR_NULL);
    }

    #[test]
    fn try_add_stack_writes_the_slot() {
        let mut out = StackOut { item_type: 0, stack: 0, max_stack: 0, left: 0 };
        // An empty slot takes 30 of 50 from an air max of 99.
        assert_eq!(trs_item_try_add_stack(0, 0, 0, 5, 30, 99, &mut out), 1);
        assert_eq!((out.item_type, out.stack, out.max_stack, out.left), (5, 30, 99, 0));
        // A full slot takes nothing.
        assert_eq!(trs_item_try_add_stack(5, 99, 99, 5, 10, 99, &mut out), 0);
        assert_eq!(out.left, 10);
        assert_eq!(trs_item_try_add_stack(5, 1, 99, 5, 10, 99, std::ptr::null_mut()), ERR_NULL);
    }

    #[test]
    fn prefix_export_refuses_like_the_rust_function() {
        let mut out = PrefixOut { dmg: 0.0, kb: 0.0, spd: 0.0, size: 0.0, shtspd: 0.0, mcst: 0.0, crt: 0, tagdmg: 0, arpen: 0, value: 0.0 };
        for prefix in 1..=90 {
            let direct = try_get_prefix_stat_multipliers(prefix, 20, 20, 10, 2.0);
            let code = trs_item_prefix_multipliers(prefix, 20, 20, 10, 2.0, &mut out);
            assert_eq!(code == 1, direct.is_some(), "prefix {prefix}");
            if let Some(st) = direct {
                assert_eq!(out.value, st.value, "prefix {prefix}");
            }
        }
    }
}

/// `Item.Prefix(want, out rolledPrefixIsTopTier)` on one record (plans/59 ABI 36, step 2c). The RNG is the caller's
/// `Main.rand` state (`inext`, `seed`), passed in and returned in `out_inext`/`out_seed`. Returns 1 when the managed call
/// returns true (the record is written), 0 when it returns false (the record is untouched); `top` gets the top-tier flag.
#[no_mangle]
pub extern "C" fn trs_item_prefix(want: i32, accessory: i32, vanity: i32, inext: u32, seed: *const i32, record: *mut ItemRecord, top: *mut i32, out_inext: *mut u32, out_seed: *mut i32) -> i32 {
    crate::guard(|| {
        if seed.is_null() || record.is_null() || top.is_null() || out_inext.is_null() || out_seed.is_null() {
            return ERR_NULL;
        }
        let mut array = [0i32; 56];
        unsafe { std::ptr::copy_nonoverlapping(seed, array.as_mut_ptr(), 56) };
        let mut rng = match UnifiedRandom::from_state(inext, array) {
            Ok(r) => r,
            Err(()) => return ERR_PREFIX_RNG,
        };
        let rec = unsafe { &mut *record };
        let outcome = prefix_item(rec, want, &mut rng, accessory != 0, vanity != 0);
        let (oi, os) = rng.export_state();
        unsafe {
            *out_inext = oi;
            std::ptr::copy_nonoverlapping(os.as_ptr(), out_seed, 56);
        }
        match outcome {
            Ok(Some(is_top)) => {
                unsafe { *top = is_top as i32 };
                1
            }
            Ok(None) => {
                unsafe { *top = 0 };
                0
            }
            Err(()) => ERR_PREFIX_RNG,
        }
    })
}
