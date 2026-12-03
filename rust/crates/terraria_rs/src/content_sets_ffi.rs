//! Exports for the content-set sweep (`CONTENT_SETS_SWEEP=1`, csharp/common/PortDiag/ContentSetsSweep.cs): every
//! generated set of `content_sets` by index, compared with the managed array of the same name (platform step 0b).

use crate::content_sets::{by_name, NAMES};

/// The number of generated sets.
#[no_mangle]
pub extern "C" fn trs_content_set_count() -> i32 {
    NAMES.len() as i32
}

/// Set `k`'s pristine name as UTF-8 (`out_ptr` / `out_len`, static storage). Returns 0, or -1 for a bad index or pointer.
#[no_mangle]
pub extern "C" fn trs_content_set_name(k: i32, out_ptr: *mut *const u8, out_len: *mut i32) -> i32 {
    let Some(name) = usize::try_from(k).ok().and_then(|k| NAMES.get(k)) else { return -1 };
    if out_ptr.is_null() || out_len.is_null() {
        return -1;
    }
    // SAFETY: checked non-null; the name is a `&'static str`.
    unsafe {
        *out_ptr = name.as_ptr();
        *out_len = name.len() as i32;
    }
    0
}

/// Set `k`'s value for `id` (`out`). Returns 0, or -1 for a bad index or pointer.
#[no_mangle]
pub extern "C" fn trs_content_set_value(k: i32, id: i32, out: *mut i32) -> i32 {
    let Some(set) = usize::try_from(k).ok().and_then(|k| NAMES.get(k)).and_then(|n| by_name(n)) else { return -1 };
    if out.is_null() {
        return -1;
    }
    // SAFETY: checked non-null; the caller owns one i32.
    unsafe { *out = set.get(id) };
    0
}

/// `AmmoID.Sets.SpecificLauncherAmmoProjectileMatches[launcher][ammo]` (`out`), or -1 when either key is missing.
#[no_mangle]
pub extern "C" fn trs_content_launcher_projectile(launcher: i32, ammo: i32) -> i32 {
    crate::content_sets::ammo::specific_launcher_projectile(launcher, ammo).unwrap_or(-1)
}

/// The number of launchers and the total (launcher, ammo) pairs of the dictionary (`out[0..2]`).
#[no_mangle]
pub extern "C" fn trs_content_launcher_counts(out: *mut i32) -> i32 {
    if out.is_null() {
        return -1;
    }
    let t = crate::content_sets::ammo::SPECIFIC_LAUNCHER_AMMO_PROJECTILE_MATCHES;
    // SAFETY: checked non-null; the caller owns two i32.
    unsafe {
        *out = t.len() as i32;
        *out.add(1) = t.iter().map(|(_, p)| p.len() as i32).sum();
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_resolves_and_spot_values_hold() {
        for n in NAMES {
            assert!(by_name(n).is_some(), "{n}");
        }
        assert_eq!(by_name("MountID.Sets.Cart").unwrap().get(13), 1);
        assert_eq!(by_name("MountID.Sets.Cart").unwrap().get(14), 0);
        assert_eq!(by_name("Main.tileRope").unwrap().get(213), 1);
        assert_eq!(by_name("ArmorIDs.Wing.Sets.AlwaysAnimated").unwrap().get(22), 1);
    }
}
