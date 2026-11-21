//! Per-tick snapshot of `WorldItem` state in native memory (plans/14, Step 5, batch 1).
//!
//! This is a READ-ONLY mirror: C# remains the owner. The C# side reads each slot through the existing
//! properties once per tick and packs it here. Nothing in the game reads this store. The claim is limited
//! to: the layout is right, and the state is representable. It does NOT prove every write can be
//! intercepted; that is deferred until ownership moves.
//!
//! Two records per slot: the `WorldItem` storage (layout.rs, 97 bytes), and the `Item`-side fields
//! that `WorldItem` exposes through properties (`PROJ_FIELDS`, 27 bytes). A presence flag marks empty slots.

use std::sync::Mutex;

use crate::layout::{self, Kind};

/// Slots in `Main.item` (`new WorldItem[401]`, Main.cs:1697).
pub const SLOTS: usize = 401;
/// Size of the `WorldItem` storage record (layout.rs).
pub const WI_SIZE: usize = 97;
/// Size of the `Item`-projection record.
pub const PROJ_SIZE: usize = 27;

/// The `Item`-side fields read through `WorldItem` properties, in C# order. Offsets are packed.
pub const PROJ_FIELDS: [(&str, Kind); 12] = [
    ("type", Kind::I32),
    ("stack", Kind::I32),
    ("prefix", Kind::U8),
    ("value", Kind::I32),
    ("maxStack", Kind::I32),
    ("scale", Kind::F32),
    ("IsACoin", Kind::U8),
    ("IsAir", Kind::U8),
    ("color_R", Kind::U8),
    ("color_G", Kind::U8),
    ("color_B", Kind::U8),
    ("color_A", Kind::U8),
];

pub const fn proj_offsets() -> [i32; 12] {
    let mut out = [0i32; 12];
    let mut at = 0i32;
    let mut i = 0;
    while i < 12 {
        out[i] = at;
        at += PROJ_FIELDS[i].1.width();
        i += 1;
    }
    out
}

pub const fn proj_size() -> i32 {
    let mut at = 0i32;
    let mut i = 0;
    while i < 12 {
        at += PROJ_FIELDS[i].1.width();
        i += 1;
    }
    at
}

#[derive(Clone, Copy)]
struct Slot {
    present: bool,
    wi: [u8; WI_SIZE],
    proj: [u8; PROJ_SIZE],
}

static STORE: Mutex<Vec<Slot>> = Mutex::new(Vec::new());

fn with_store<R>(f: impl FnOnce(&mut Vec<Slot>) -> R) -> R {
    let mut g = STORE.lock().unwrap();
    if g.is_empty() {
        g.resize(
            SLOTS,
            Slot {
                present: false,
                wi: [0; WI_SIZE],
                proj: [0; PROJ_SIZE],
            },
        );
    }
    f(&mut g)
}

/// Layout of the `Item`-projection record, for the C# startup assertion. Writes 12 offsets; returns the size.
#[no_mangle]
pub extern "C" fn trs_itemproj_layout(out: *mut i32, cap: i32) -> i32 {
    if out.is_null() || cap < 12 {
        return -1;
    }
    for (i, o) in proj_offsets().iter().enumerate() {
        unsafe { *out.add(i) = *o };
    }
    proj_size()
}

/// Number of slots the store holds.
#[no_mangle]
pub extern "C" fn trs_snapshot_slots() -> i32 {
    SLOTS as i32
}

/// Store one slot. `wi` and `proj` must point to `WI_SIZE` and `PROJ_SIZE` readable bytes. Returns 0, or -1 on a bad index.
#[no_mangle]
pub extern "C" fn trs_snapshot_put(
    index: i32,
    present: i32,
    wi: *const u8,
    proj: *const u8,
) -> i32 {
    if index < 0 || index as usize >= SLOTS || wi.is_null() || proj.is_null() {
        return -1;
    }
    let i = index as usize;
    with_store(|s| {
        s[i].present = present != 0;
        unsafe {
            std::ptr::copy_nonoverlapping(wi, s[i].wi.as_mut_ptr(), WI_SIZE);
            std::ptr::copy_nonoverlapping(proj, s[i].proj.as_mut_ptr(), PROJ_SIZE);
        }
    });
    0
}

/// Read one slot back. Returns 1 if present, 0 if absent, -1 on a bad index or null pointer.
#[no_mangle]
pub extern "C" fn trs_snapshot_get(index: i32, wi: *mut u8, proj: *mut u8) -> i32 {
    if index < 0 || index as usize >= SLOTS || wi.is_null() || proj.is_null() {
        return -1;
    }
    let i = index as usize;
    with_store(|s| {
        unsafe {
            std::ptr::copy_nonoverlapping(s[i].wi.as_ptr(), wi, WI_SIZE);
            std::ptr::copy_nonoverlapping(s[i].proj.as_ptr(), proj, PROJ_SIZE);
        }
        if s[i].present {
            1
        } else {
            0
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_sizes_match_their_tables() {
        assert_eq!(WI_SIZE as i32, layout::size());
        assert_eq!(PROJ_SIZE as i32, proj_size());
    }

    #[test]
    fn put_then_get_round_trips_bytes() {
        let wi: Vec<u8> = (0..WI_SIZE).map(|b| b as u8).collect();
        let pr: Vec<u8> = (0..PROJ_SIZE).map(|b| (b * 3) as u8).collect();
        assert_eq!(trs_snapshot_put(7, 1, wi.as_ptr(), pr.as_ptr()), 0);
        let mut wo = vec![0u8; WI_SIZE];
        let mut po = vec![0u8; PROJ_SIZE];
        assert_eq!(trs_snapshot_get(7, wo.as_mut_ptr(), po.as_mut_ptr()), 1);
        assert_eq!(wo, wi);
        assert_eq!(po, pr);
    }
}
