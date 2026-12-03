//! Mounts (plans/61-mount-abi42.md, ABI 42). Unit 43: the generated data table (`mount_data_table`) and record
//! (`mount_record`), and the exports the C# side checks them with at start-up (`MountRecordBridge.SelfCheck`) and, under
//! `MOUNT_DATA_SWEEP=1`, compares every mount type's managed `MountData` against (`MountRecordBridge.SweepData`).

use super::mount_data_table::{
    delegate_by_name, mount_data, scalar_by_name, DRILL_TEXTURE_SIZE, MOUNT_DATA, SANTANK_TEXTURE_SIZE, SCUTLIX_EYE_POSITIONS,
    SCUTLIX_TEXTURE_SIZE,
};

/// No row for that mount type.
pub const MOUNT_ERR_NO_ROW: i32 = 1;
/// A field, slot or static name the table does not have.
pub const MOUNT_ERR_NAME: i32 = 2;
/// A null pointer or a buffer too small.
pub const MOUNT_ERR_ARG: i32 = 3;

fn name_of<'a>(ptr: *const u8, len: i32) -> Option<&'a str> {
    if ptr.is_null() || len < 0 {
        return None;
    }
    // SAFETY: the caller passes `len` readable bytes (a managed UTF-8 buffer pinned for the call).
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len as usize) }).ok()
}

/// The table's row count (the mount registry's count; vanilla's `MountID.Count` until mods add rows).
#[no_mangle]
pub extern "C" fn trs_mount_data_count() -> i32 {
    MOUNT_DATA.len() as i32
}

/// A scalar `MountData` field of mount type `t` by its pristine name, as f64 (bools 0/1).
#[no_mangle]
pub extern "C" fn trs_mount_data_scalar(t: i32, name: *const u8, len: i32, out: *mut f64) -> i32 {
    let Some(row) = mount_data(t) else { return MOUNT_ERR_NO_ROW };
    let (Some(name), false) = (name_of(name, len), out.is_null()) else { return MOUNT_ERR_ARG };
    match scalar_by_name(row, name) {
        Some(v) => {
            // SAFETY: checked non-null above; the caller owns one f64.
            unsafe { *out = v };
            0
        }
        None => MOUNT_ERR_NAME,
    }
}

/// The delegate name in `MountDelegatesData` slot `slot` of mount type `t` (UTF-8, static; length 0 for null).
#[no_mangle]
pub extern "C" fn trs_mount_data_delegate(t: i32, slot: *const u8, len: i32, out_ptr: *mut *const u8, out_len: *mut i32) -> i32 {
    let Some(row) = mount_data(t) else { return MOUNT_ERR_NO_ROW };
    let (Some(slot), false, false) = (name_of(slot, len), out_ptr.is_null(), out_len.is_null()) else { return MOUNT_ERR_ARG };
    match delegate_by_name(row, slot) {
        Some(s) => {
            // SAFETY: checked non-null; `s` is static data.
            unsafe {
                *out_ptr = s.as_ptr();
                *out_len = s.len() as i32;
            }
            0
        }
        None => MOUNT_ERR_NAME,
    }
}

/// `playerYOffsets` of mount type `t` into `out` (capacity `cap`); `count` is the array's length (0 when unset).
#[no_mangle]
pub extern "C" fn trs_mount_data_y_offsets(t: i32, out: *mut i32, cap: i32, count: *mut i32) -> i32 {
    let Some(row) = mount_data(t) else { return MOUNT_ERR_NO_ROW };
    if count.is_null() || (cap > 0 && out.is_null()) || (row.player_y_offsets.len() as i32) > cap.max(0) {
        return MOUNT_ERR_ARG;
    }
    // SAFETY: `out` holds `cap` i32s and the array fits (checked); `count` is non-null.
    unsafe {
        std::ptr::copy_nonoverlapping(row.player_y_offsets.as_ptr(), out, row.player_y_offsets.len());
        *count = row.player_y_offsets.len() as i32;
    }
    0
}

/// `lightColor` of mount type `t` (three floats).
#[no_mangle]
pub extern "C" fn trs_mount_data_light(t: i32, out: *mut f32) -> i32 {
    let Some(row) = mount_data(t) else { return MOUNT_ERR_NO_ROW };
    if out.is_null() {
        return MOUNT_ERR_ARG;
    }
    // SAFETY: the caller owns three floats.
    unsafe { std::ptr::copy_nonoverlapping(row.light_color.as_ptr(), out, 3) };
    0
}

/// A static mount vector by name (`scutlixEyePositions` index `k`, or `scutlixTextureSize`, `drillTextureSize`,
/// `santankTextureSize` with `k` 0) into `out` (two floats).
#[no_mangle]
pub extern "C" fn trs_mount_static_vector(name: *const u8, len: i32, k: i32, out: *mut f32) -> i32 {
    let (Some(name), false) = (name_of(name, len), out.is_null()) else { return MOUNT_ERR_ARG };
    let v = match (name, k) {
        ("scutlixEyePositions", k) if k >= 0 && (k as usize) < SCUTLIX_EYE_POSITIONS.len() => SCUTLIX_EYE_POSITIONS[k as usize],
        ("scutlixTextureSize", 0) => SCUTLIX_TEXTURE_SIZE,
        ("drillTextureSize", 0) => DRILL_TEXTURE_SIZE,
        ("santankTextureSize", 0) => SANTANK_TEXTURE_SIZE,
        _ => return MOUNT_ERR_NAME,
    };
    // SAFETY: the caller owns two floats.
    unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, 2) };
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(t: i32, name: &str) -> Result<f64, i32> {
        let mut v = 0.0;
        match trs_mount_data_scalar(t, name.as_ptr(), name.len() as i32, &mut v) {
            0 => Ok(v),
            e => Err(e),
        }
    }

    #[test]
    fn rows_match_pristine_spot_values() {
        // Mount 0 (Rudolph): Mount.cs Initialize, the first block.
        assert_eq!(scalar(0, "buff"), Ok(90.0));
        assert_eq!(scalar(0, "runSpeed"), Ok(5.5f32 as f64));
        assert_eq!(scalar(0, "jumpSpeed"), Ok(5.31f32 as f64));
        assert_eq!(scalar(0, "idleFrameLoop"), Ok(1.0));
        // `swimFrameCount = inAirFrameCount` copies the value set earlier in the block.
        assert_eq!(scalar(0, "swimFrameCount"), scalar(0, "inAirFrameCount"));
        let row = mount_data(0).unwrap();
        assert_eq!(row.player_y_offsets.len(), 12);
        assert_eq!((row.player_y_offsets[0], row.player_y_offsets[1], row.player_y_offsets[11]), (30, 32, 32));
        assert_eq!(scalar(0, "textureWidth"), Err(MOUNT_ERR_NAME), "presentation fields are not in the table");
        assert_eq!(scalar(-1, "buff"), Err(MOUNT_ERR_NO_ROW));
        assert_eq!(scalar(MOUNT_DATA.len() as i32, "buff"), Err(MOUNT_ERR_NO_ROW));
    }

    #[test]
    fn every_vanilla_type_has_a_row_and_a_buff() {
        assert_eq!(trs_mount_data_count() as usize, super::super::mount_data_table::VANILLA_MOUNT_COUNT);
        for t in 0..trs_mount_data_count() {
            assert!(scalar(t, "buff").unwrap() > 0.0, "mount {t} has no buff");
        }
    }
}
