//! Native record layout for `WorldItem` (plans/14, Step 5).
//!
//! Source of truth for the byte layout, checked against the C# record at startup
//! (`csharp/server/PortDiag/WorldItemLayout.cs`). Field order is the C# declaration order:
//! `Entity` (Entity.cs, 14 declared fields; `Vector2` fields are two `f32` entries), then
//! `WorldItem` (WorldItem.cs, 12 declared fields), then the `inner` handle (an index into
//! the Item store, not an `Item` object).
//!
//! Packed (no padding), little-endian, as `Pack = 1` on the C# side. Size 97 bytes.

/// Byte width of each field kind used in the table below.
#[derive(Clone, Copy)]
pub enum Kind {
    I32,
    F32,
    U8,
}

impl Kind {
    pub const fn width(self) -> i32 {
        match self {
            Kind::I32 | Kind::F32 => 4,
            Kind::U8 => 1,
        }
    }
}

/// Field name and kind, in C# declaration order. `Vector2` is split into `_x` and `_y`.
pub const FIELDS: [(&str, Kind); 31] = [
    // Entity
    ("whoAmI", Kind::I32),
    ("position_x", Kind::F32),
    ("position_y", Kind::F32),
    ("velocity_x", Kind::F32),
    ("velocity_y", Kind::F32),
    ("oldPosition_x", Kind::F32),
    ("oldPosition_y", Kind::F32),
    ("oldVelocity_x", Kind::F32),
    ("oldVelocity_y", Kind::F32),
    ("oldDirection", Kind::I32),
    ("direction", Kind::I32),
    ("width", Kind::I32),
    ("height", Kind::I32),
    ("wet", Kind::U8),
    ("shimmerWet", Kind::U8),
    ("honeyWet", Kind::U8),
    ("wetCount", Kind::U8),
    ("lavaWet", Kind::U8),
    // WorldItem
    ("playerIndexTheItemIsReservedFor", Kind::I32),
    ("timeSinceTheItemHasBeenReservedForSomeone", Kind::I32),
    ("timeToKeepReservation", Kind::I32),
    ("grabDelayPlayer", Kind::I32),
    ("grabDelayTime", Kind::I32),
    ("enemyGrabDelayTime", Kind::I32),
    ("shimmered", Kind::U8),
    ("shimmerTime", Kind::F32),
    ("instanced", Kind::U8),
    ("timeSinceItemSpawned", Kind::I32),
    ("beingGrabbed", Kind::U8),
    ("onConveyor", Kind::U8),
    // inner: handle into the Item store
    ("inner", Kind::I32),
];

/// Byte offset of each field, computed from the table (packed, no padding).
pub const fn offsets() -> [i32; 31] {
    let mut out = [0i32; 31];
    let mut at = 0i32;
    let mut i = 0;
    while i < 31 {
        out[i] = at;
        at += FIELDS[i].1.width();
        i += 1;
    }
    out
}

/// Total record size in bytes.
pub const fn size() -> i32 {
    let mut at = 0i32;
    let mut i = 0;
    while i < 31 {
        at += FIELDS[i].1.width();
        i += 1;
    }
    at
}

/// Layout query for the C# startup assertion. Writes the 31 offsets to `out` and returns the size,
/// or -1 if `cap` is too small. Reads nothing from the game; it reports the table above.
#[no_mangle]
pub extern "C" fn trs_worlditem_layout(out: *mut i32, cap: i32) -> i32 {
    if out.is_null() || cap < 31 {
        return -1;
    }
    let offs = offsets();
    for (i, o) in offs.iter().enumerate() {
        unsafe { *out.add(i) = *o };
    }
    size()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_is_97_bytes() {
        assert_eq!(size(), 97);
    }

    #[test]
    fn offsets_are_strictly_increasing_and_packed() {
        let offs = offsets();
        for i in 1..31 {
            assert_eq!(offs[i], offs[i - 1] + FIELDS[i - 1].1.width());
        }
        assert_eq!(offs[30] + FIELDS[30].1.width(), size());
    }

    #[test]
    fn entity_part_is_57_bytes() {
        assert_eq!(offsets()[18], 57);
    }
}
