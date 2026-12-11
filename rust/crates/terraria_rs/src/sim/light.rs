//! The light recorder (plan 69, 7g6 s2/s3): every `Lighting.AddLight` call of a tick, in call order, goes into the
//! snapshot being built (`Snapshot::lights`, version 36), where the client reads it.
//!
//! [`record`] is the one central function. Native code that computes a light calls it; the managed host calls it
//! through `trs_sim_light_record`, from the single hook in `Lighting.AddLight` (rewriter mode `light-record`), so the
//! lights the pumps hand to the host as presentation commands (NPC, projectile, item, player and mount handlers) reach
//! the list without any per-site encoding. The list is cleared by `begin_tick`.

use super::snapshot::LightRow;
use super::{guard, with_sim, SIM_BAD_ARGUMENT, SIM_OK, SIM_WRONG_SIZE};

/// Record one `AddLight(x, y, r, g, b)` call of the open tick.
pub fn record(x: i32, y: i32, r: f32, g: f32, b: f32) {
    with_sim(|s| s.snapshots.back_mut().lights.push(LightRow { x, y, r, g, b }));
}

#[no_mangle]
pub extern "C" fn trs_sim_light_record(x: i32, y: i32, r: f32, g: f32, b: f32) -> i32 {
    guard(|| {
        record(x, y, r, g, b);
        SIM_OK
    })
}

/// The size of [`LightRow`], for the host's layout self-check.
#[no_mangle]
pub extern "C" fn trs_sim_light_layout(row: *mut i32) -> i32 {
    if row.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe { *row = std::mem::size_of::<LightRow>() as i32 };
    SIM_OK
}

/// Read the light list of the latest published snapshot: the count is always written; the rows are copied only when
/// `capacity` fits, else the result is [`SIM_WRONG_SIZE`].
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_lights(rows: *mut LightRow, capacity: i32, out_count: *mut i32) -> i32 {
    if out_count.is_null() || crate::ffi_slice::is_bad(rows, capacity) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let snap = s.snapshots.read();
            unsafe { *out_count = snap.lights.len() as i32 };
            if snap.lights.len() > capacity as usize {
                return SIM_WRONG_SIZE;
            }
            let out = unsafe { crate::ffi_slice::slice_mut(rows, capacity as usize) };
            out[..snap.lights.len()].copy_from_slice(&snap.lights);
            SIM_OK
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_recorded_in_a_tick_publish_in_order_and_clear_at_the_next_tick() {
        with_sim(|s| s.begin_tick(1));
        record(1, 2, 0.1, 0.2, 0.3);
        trs_sim_light_record(4, 5, 1.0, 0.5, 0.25);
        with_sim(|s| s.snapshots.publish());
        let mut out = [LightRow::default(); 4];
        let mut n = 0;
        assert_eq!(trs_sim_snapshot_read_lights(out.as_mut_ptr(), 4, &mut n), SIM_OK);
        assert_eq!(n, 2);
        assert_eq!((out[0].x, { out[0].g }, out[1].y, { out[1].b }), (1, 0.2, 5, 0.25));
        assert_eq!(trs_sim_snapshot_read_lights(out.as_mut_ptr(), 1, &mut n), SIM_WRONG_SIZE);
        with_sim(|s| s.begin_tick(2));
        record(9, 9, 1.0, 1.0, 1.0);
        with_sim(|s| s.snapshots.publish());
        assert_eq!(trs_sim_snapshot_read_lights(out.as_mut_ptr(), 4, &mut n), SIM_OK);
        assert_eq!(n, 1);
    }

    #[test]
    fn a_dump_carries_the_light_table_after_the_player_table() {
        use super::super::snapshot::{decode_dump, WorldSnap, DUMP_MAGIC, SNAP_VERSION};
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&vec![0u8; std::mem::size_of::<WorldSnap>()]);
        bytes.extend_from_slice(&[0u8; 8]); // no trail rows or points
        bytes.extend_from_slice(&0u32.to_le_bytes()); // no players
        bytes.extend_from_slice(&1u32.to_le_bytes());
        for v in [3i32, -4] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        for v in [0.5f32, 0.25, 1.0] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let snap = decode_dump(&bytes).unwrap();
        assert_eq!(snap.lights, vec![LightRow { x: 3, y: -4, r: 0.5, g: 0.25, b: 1.0 }]);
        bytes.pop();
        assert!(decode_dump(&bytes).is_err());
    }
}
