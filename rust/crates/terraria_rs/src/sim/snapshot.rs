//! The per-tick snapshot (step 1c): read-only state for presentation and netcode, built once per tick and published
//! through a [`TripleBuffer`], so a reader always gets a whole tick (PLATFORM_ARCHITECTURE §3).

/// What an [`EntitySnap`] row is.
pub const SNAP_PLAYER: u8 = 0;
pub const SNAP_NPC: u8 = 1;
pub const SNAP_PROJECTILE: u8 = 2;
pub const SNAP_ITEM: u8 = 3;

/// One active entity's draw and sync inputs after the tick, with its position before the tick (for interpolation).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EntitySnap {
    /// `SNAP_*`.
    pub kind: u8,
    /// The slot (`whoAmI`).
    pub index: i32,
    /// `type` (`netID` for an NPC, the item type for an item, 0 for a player).
    pub type_: i32,
    pub prev_x: f32,
    pub prev_y: f32,
    pub x: f32,
    pub y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub width: i32,
    pub height: i32,
    pub direction: i8,
    pub sprite_direction: i8,
    pub rotation: f32,
    /// The animation frame index the drawing reads (snapshot version 2): an NPC's `frame.Y / num` (the index, not
    /// pixels: `num` is 1 on a server), a projectile's `frame`; for a player the `bodyFrame.Y` pixels still, and 0 for
    /// an item.
    pub frame: i32,
    /// `ai[0..4]` (NPC; a projectile's `ai[0..3]` with 0 last), where drawing reads them.
    pub ai: [f32; 4],
    pub alpha: i32,
    pub scale: f32,
    /// `life` (NPC, player), `stack` (item), `timeLeft` (projectile).
    pub life: i32,
    /// Version 2. An NPC's `frame` rectangle: `X` (the column), `Width` and `Height`; 0 for other kinds.
    pub frame_x: i32,
    pub frame_width: i32,
    pub frame_height: i32,
    /// `frameCounter` (NPC: a double; projectile: an int), the state the frame selection advances.
    pub frame_counter: f64,
    /// `localAI[0..4]` (NPC; a projectile's `localAI[0..3]` with 0 last).
    pub local_ai: [f32; 4],
    /// `gfxOffY` (NPC, projectile): the drawn offset above the hitbox.
    pub gfx_offset_y: f32,
    /// `hide` (NPC, projectile): not drawn when nonzero.
    pub hide: u8,
    /// `color` (NPC, item): the tint as RGBA; 0 for other kinds.
    pub color: [u8; 4],
    /// Version 3. `aiAction` (NPC: the AI's state, e.g. 1 for the slime jump; the walk frames read it); 0 for other kinds.
    pub ai_action: i32,
    /// Version 6. `aiStyle` (NPC: the instance's value; type 369 writes it at runtime, NPC.cs 54024, and `CanTalk` reads
    /// it); 0 for other kinds.
    pub ai_style: i32,
    /// Version 7. Status bits (`SNAP_STATUS_*`): a player's zones and fire and poison flags; an NPC's fire, poison and
    /// boss flags. 0 for items and projectiles.
    pub status: u32,
    /// Version 7. A player's held item type (`inventory[selectedItem].type`); 0 for other kinds.
    pub held_type: i32,
    /// Version 7. A player's `statLifeMax2`; since version 9 also an NPC's `lifeMax`; 0 for other kinds.
    pub life_max: i32,
    /// Version 8. An NPC's emote counters just before its `FindFrame` call of this tick: `localAI[2]`, `localAI[3]` of
    /// the NPC, then of its neighbour `Main.npc[ai[2]]` (the values the `ai[0]` 16 branch reads on entry, before its own
    /// increments). Set for the NPCs whose `FindFrame` ran this tick; 0 otherwise and for other kinds.
    pub emote_pre: [f32; 4],
    /// Version 9. An NPC's `localAI[0..3]` on entry to its `FindFrame` call of this tick (the values vanilla's `FindFrame`
    /// reads before its own writes: 121/660's start frame, 144's idle counter, 221's flag from the AI, 516's random start).
    /// Set when [`SNAP_STATUS_FRAME_PRE`] is; 0 otherwise and for other kinds.
    pub local_ai_pre: [f32; 4],
    /// Version 9. An NPC's `townNpcVariationIndex` (1: the shimmered town NPC) and `altTexture`; 0 for other kinds.
    pub town_variant: i32,
    pub alt_texture: i32,
}

/// `EntitySnap::status` bits (version 7). A player: the zone flags of `Player.Zone*`, `onFire`, `onFire2`, `poisoned`.
/// An NPC: `onFire`, `onFire2`, `poisoned`, `boss` and (bit 11) `wet`. Bit 10 is a player's `dead`.
pub const SNAP_STATUS_ZONE_SNOW: u32 = 1 << 0;
pub const SNAP_STATUS_ZONE_HALLOW: u32 = 1 << 1;
pub const SNAP_STATUS_ZONE_CORRUPT: u32 = 1 << 2;
pub const SNAP_STATUS_ZONE_CRIMSON: u32 = 1 << 3;
pub const SNAP_STATUS_ZONE_JUNGLE: u32 = 1 << 4;
pub const SNAP_STATUS_ZONE_DESERT: u32 = 1 << 5;
pub const SNAP_STATUS_ON_FIRE: u32 = 1 << 6;
pub const SNAP_STATUS_ON_FIRE2: u32 = 1 << 7;
pub const SNAP_STATUS_POISONED: u32 = 1 << 8;
pub const SNAP_STATUS_BOSS: u32 = 1 << 9;
/// A player's `dead` (`FindClosest` skips the dead).
pub const SNAP_STATUS_DEAD: u32 = 1 << 10;
/// An NPC's `wet` (the swimmers' `FindFrame` and draw offsets read it; plan 69, 7c part 5, the wet group).
pub const SNAP_STATUS_WET: u32 = 1 << 11;
/// Version 9. An NPC whose `FindFrame` ran this tick: its [`EntitySnap::local_ai_pre`] holds the values on entry.
pub const SNAP_STATUS_FRAME_PRE: u32 = 1 << 12;

/// `WorldSnap::event_flags` bits (version 7): the world flags of the emote probes (`PickNPCEmote`), in vanilla's names.
pub const SNAP_EVENT_EXPERT: u64 = 1 << 0;
pub const SNAP_EVENT_BLOOD_MOON: u64 = 1 << 1;
pub const SNAP_EVENT_ECLIPSE: u64 = 1 << 2;
pub const SNAP_EVENT_HARD_MODE: u64 = 1 << 3;
pub const SNAP_EVENT_PUMPKIN_MOON: u64 = 1 << 4;
pub const SNAP_EVENT_SNOW_MOON: u64 = 1 << 5;
pub const SNAP_EVENT_CRIMSON: u64 = 1 << 6;
pub const SNAP_EVENT_SPAWN_METEOR: u64 = 1 << 7;
pub const SNAP_EVENT_PARTY_IS_UP: u64 = 1 << 8;
pub const SNAP_EVENT_DD2_ONGOING: u64 = 1 << 9;
pub const SNAP_EVENT_DD2_DOWNED_ANY: u64 = 1 << 10;
/// `NPC.downedX` for the 24 bosses and events from bit 11 up, in this order: `downedBoss1`, `downedBoss2`, `downedBoss3`,
/// `downedQueenBee`, `downedMechBossAny`, `downedMechBoss1`, `2`, `3`, `downedPlantBoss`, `downedGolemBoss`,
/// `downedAncientCultist`, `downedMoonlord`, `downedGoblins`, `downedFrost`, `downedPirates`, `downedMartians`,
/// `downedHalloweenKing`, `downedHalloweenTree`, `downedChristmasIceQueen`, `downedChristmasSantank`,
/// `downedChristmasTree`, `downedEmpressOfLight`, `downedQueenSlime`, `downedDeerclops` (bit 34).
/// Version 9: `Main.getGoodWorld` (bit 35) and `NPC.IsMechQueenUp` (bit 36).
pub const SNAP_EVENT_GET_GOOD_WORLD: u64 = 1 << 35;
pub const SNAP_EVENT_MECH_QUEEN_UP: u64 = 1 << 36;

/// The layout version of [`EntitySnap`], [`TrailRow`], [`TrailPoint`] and the snapshot (1: the step 1c fields; 2: the
/// drawing fields of plan 69 7a; 3: `ai_action`, plan 69 7c part 3; 4: the trail side table, plan 69 7c part 3; 5: the
/// visual clocks in [`WorldSnap`], plan 69 7c part 4; 6: `ai_style` per NPC row, plan 69 7c part 4; 7: the status, held item and life max per row and the event flags and cloud values in [`WorldSnap`], plan 69 7c part 4 emote batch; 8: `emote_pre` per row, the pre-FindFrame emote counters, plan 69 7c part 4 side fix; 9: `local_ai_pre`, `town_variant` and `alt_texture` per row, [`SNAP_STATUS_FRAME_PRE`] and the event bits 35-36, plan 69 7c part 5 snapshot data). The C# host packs with the same number, and the layout check
/// compares both. Version 4 dumps still read (see [`decode_dump`]).
pub const SNAP_VERSION: u32 = 9;

/// The version before the visual clocks: its world part is the first [`WORLD_SNAP_V4_SIZE`] bytes of [`WorldSnap`].
pub const SNAP_VERSION_NO_CLOCKS: u32 = 4;

/// The size of the version-4 world part (the fields of [`WorldSnap`] before the two clocks).
pub const WORLD_SNAP_V4_SIZE: usize = 22;

/// One NPC's trail (version 4): the slot (`index`), its `type`, and `len` points, the points of all rows in one pool
/// ([`Snapshot::trail_points`]) in row order. Only the types whose draw reads `oldPos`/`oldRot` have a row; `len` is
/// `NPCID.Sets.TrailCacheLength[type]` (10 for the types the set does not list).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrailRow {
    pub index: i32,
    pub type_: i32,
    pub len: i32,
}

/// One entry of a trail: `oldPos[k]` and `oldRot[k]` (`k` newest first, as vanilla's arrays).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrailPoint {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
}

/// The trail of the row for `slot` (`TrailRow::index`), or `None` when that slot has no trail row. The pool is walked
/// in row order, so the offset of a row is the sum of the lengths before it.
pub fn trail_of<'a>(rows: &[TrailRow], points: &'a [TrailPoint], slot: i32) -> Option<&'a [TrailPoint]> {
    let mut at = 0usize;
    for row in rows {
        let len = row.len as usize;
        let row_slot = row.index;
        if row_slot == slot {
            return points.get(at..at + len);
        }
        at += len;
    }
    None
}

/// The world state of the tick.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldSnap {
    pub tick: u32,
    /// `Main.time`.
    pub time: f64,
    pub day_time: u8,
    pub moon_phase: i32,
    pub wind_speed: f32,
    pub raining: u8,
    /// Version 5. `Main.timeForVisualEffects` as vanilla holds it after the tick's update: one step per tick, wrapped
    /// at 216000 (the glow phases of the Faeling and the Deerclops' and bats' draws read it).
    pub time_for_visual_effects: f64,
    /// Version 5. `Main.GlobalTimeWrappedHourly` as vanilla holds it after the tick's update: the game time in seconds,
    /// wrapped at 3600 (a float, as vanilla keeps it).
    pub global_time_wrapped_hourly: f32,
    /// Version 7. The world flags of [`SNAP_EVENT_EXPERT`] and the others (bits 0-34).
    pub event_flags: u64,
    /// Version 7. `Main.cloudBGActive` (a float, as vanilla keeps it).
    pub cloud_bg_active: f32,
    /// Version 7. `Main.cloudAlpha`.
    pub cloud_alpha: f32,
}

/// One tick's snapshot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub world: WorldSnap,
    /// Active entities, players first, then NPCs, projectiles, items, each in slot order.
    pub entities: Vec<EntitySnap>,
    /// The trail side table (version 4): one row per NPC of the types whose draw reads `oldPos`/`oldRot`, in slot order.
    pub trail_rows: Vec<TrailRow>,
    /// The points of [`Snapshot::trail_rows`], in row order.
    pub trail_points: Vec<TrailPoint>,
    /// Whether the world part carries the visual clocks (version 5). `false` for a version 4 dump: its clocks are zero
    /// here and are not vanilla's.
    pub has_clocks: bool,
}

/// The magic of a snapshot dump (`SIM_SNAPSHOT_DUMP`, written by the C# host each tick): 8 bytes, then the version
/// (u32), the row count (u32), the world part as its packed bytes and the rows as packed bytes, little-endian.
pub const DUMP_MAGIC: &[u8; 8] = b"TRSSNAP1";

/// Decode a snapshot dump. Fails on a wrong magic, an unknown version or a short file. Version 5 carries the visual clocks
/// in its world part; version 4 (no clocks) still reads, with `has_clocks` false. The trail side table follows the rows
/// (plan 69, 7c part 4): a u32 row count, a u32 point count, the packed [`TrailRow`]s and [`TrailPoint`]s. A dump that
/// ends at its rows (written before the table) reads with empty trails.
pub fn decode_dump(bytes: &[u8]) -> Result<Snapshot, String> {
    let world_size = std::mem::size_of::<WorldSnap>();
    let row_size = std::mem::size_of::<EntitySnap>();
    if bytes.len() < 16 || &bytes[..8] != DUMP_MAGIC {
        return Err("not a snapshot dump (magic)".into());
    }
    let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let has_clocks = version == SNAP_VERSION;
    if !has_clocks && version != SNAP_VERSION_NO_CLOCKS {
        return Err(format!("dump version {version}, this build reads {SNAP_VERSION} and {SNAP_VERSION_NO_CLOCKS}"));
    }
    let world_bytes = if has_clocks { world_size } else { WORLD_SNAP_V4_SIZE };
    let count = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let rows_end = 16 + world_bytes + count * row_size;
    if bytes.len() < rows_end {
        return Err(format!("dump length {} does not match {count} rows", bytes.len()));
    }
    // SAFETY: the lengths were checked above, and both types are `repr(C, packed)` plain data (every bit pattern is a
    // valid value), read unaligned. A version 4 world part is copied into a zeroed world part (the clocks stay 0).
    let mut world_buf = [0u8; std::mem::size_of::<WorldSnap>()];
    world_buf[..world_bytes].copy_from_slice(&bytes[16..16 + world_bytes]);
    let world = unsafe { std::ptr::read_unaligned(world_buf.as_ptr() as *const WorldSnap) };
    let mut entities = Vec::with_capacity(count);
    for k in 0..count {
        let at = 16 + world_bytes + k * row_size;
        entities.push(unsafe { std::ptr::read_unaligned(bytes[at..].as_ptr() as *const EntitySnap) });
    }
    let (trail_rows, trail_points) = if bytes.len() == rows_end { (Vec::new(), Vec::new()) } else { decode_trails(&bytes[rows_end..])? };
    Ok(Snapshot { world, entities, trail_rows, trail_points, has_clocks })
}

/// The trail side table at the end of a dump (see [`decode_dump`]): the counts, then the packed rows and points.
fn decode_trails(bytes: &[u8]) -> Result<(Vec<TrailRow>, Vec<TrailPoint>), String> {
    let (row_size, point_size) = (std::mem::size_of::<TrailRow>(), std::mem::size_of::<TrailPoint>());
    if bytes.len() < 8 {
        return Err(format!("dump has {} bytes after the rows, not a trail table", bytes.len()));
    }
    let nrows = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let npoints = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    if bytes.len() != 8 + nrows * row_size + npoints * point_size {
        return Err(format!("trail table length {} does not match {nrows} rows and {npoints} points", bytes.len() - 8));
    }
    let mut rows = Vec::with_capacity(nrows);
    for k in 0..nrows {
        let at = 8 + k * row_size;
        // SAFETY: the length was checked above; the type is packed plain data, read unaligned.
        rows.push(unsafe { std::ptr::read_unaligned(bytes[at..].as_ptr() as *const TrailRow) });
    }
    let base = 8 + nrows * row_size;
    let mut points = Vec::with_capacity(npoints);
    for k in 0..npoints {
        let at = base + k * point_size;
        // SAFETY: as above.
        points.push(unsafe { std::ptr::read_unaligned(bytes[at..].as_ptr() as *const TrailPoint) });
    }
    Ok((rows, points))
}

#[cfg(test)]
mod trail_tests {
    use super::*;

    #[test]
    fn a_trail_is_found_by_its_slot_and_its_length_comes_from_the_row() {
        let rows = [TrailRow { index: 4, type_: 677, len: 2 }, TrailRow { index: 9, type_: 402, len: 3 }];
        let points: Vec<TrailPoint> = (0..5).map(|k| TrailPoint { x: k as f32, ..TrailPoint::default() }).collect();
        assert_eq!(trail_of(&rows, &points, 4).unwrap().iter().map(|p| p.x).collect::<Vec<_>>(), vec![0.0, 1.0]);
        assert_eq!(trail_of(&rows, &points, 9).unwrap().iter().map(|p| p.x).collect::<Vec<_>>(), vec![2.0, 3.0, 4.0]);
        assert!(trail_of(&rows, &points, 5).is_none());
    }
}

#[cfg(test)]
mod dump_tests {
    use super::*;

    #[test]
    fn a_dump_decodes_to_its_rows_and_rejects_a_wrong_version() {
        let world = WorldSnap { tick: 7, time: 1.5, ..WorldSnap::default() };
        let row = EntitySnap { kind: SNAP_NPC, index: 4, frame: 3, frame_counter: 2.5, local_ai: [1.0, 0.0, 0.0, 0.0], hide: 1, color: [1, 2, 3, 4], ..EntitySnap::default() };
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<WorldSnap, [u8; std::mem::size_of::<WorldSnap>()]>(world) });
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<EntitySnap, [u8; std::mem::size_of::<EntitySnap>()]>(row) });
        let snap = decode_dump(&bytes).unwrap();
        assert_eq!(snap.world, world);
        assert_eq!(snap.entities, vec![row]);
        let mut old = bytes.clone();
        old[8] = 1;
        assert!(decode_dump(&old).is_err());
    }

    #[test]
    fn the_visual_clocks_are_carried_and_a_version_4_dump_still_reads_without_them() {
        // The v4 part, the two clocks, then the version 7 fields (event flags u64, two f32).
        assert_eq!(std::mem::size_of::<WorldSnap>(), WORLD_SNAP_V4_SIZE + 8 + 4 + 8 + 4 + 4);
        let world = WorldSnap { tick: 9, time: 2.0, time_for_visual_effects: 215_999.0, global_time_wrapped_hourly: 1234.5, ..WorldSnap::default() };
        let world_bytes = unsafe { std::mem::transmute::<WorldSnap, [u8; std::mem::size_of::<WorldSnap>()]>(world) };
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&world_bytes);
        let snap = decode_dump(&bytes).unwrap();
        assert!(snap.has_clocks);
        assert_eq!(snap.world, world);
        // A version 4 dump is the same bytes without the two clocks, and reads with them absent.
        let mut v4 = Vec::new();
        v4.extend_from_slice(DUMP_MAGIC);
        v4.extend_from_slice(&SNAP_VERSION_NO_CLOCKS.to_le_bytes());
        v4.extend_from_slice(&0u32.to_le_bytes());
        v4.extend_from_slice(&world_bytes[..WORLD_SNAP_V4_SIZE]);
        let old = decode_dump(&v4).unwrap();
        assert!(!old.has_clocks);
        assert_eq!((old.world.tick, old.world.time), (9, 2.0));
        assert_eq!((old.world.time_for_visual_effects, old.world.global_time_wrapped_hourly), (0.0, 0.0));
        // Version 3 and below are still refused.
        v4[8] = 3;
        assert!(decode_dump(&v4).is_err());
    }

    #[test]
    fn a_dump_with_its_trail_table_reads_the_trail_of_each_row() {
        // The C# host writes the trail table after the rows: a u32 row count, a u32 point count, the packed rows and points.
        let row = EntitySnap { kind: SNAP_NPC, index: 4, type_: 677, ..EntitySnap::default() };
        let trail_row = TrailRow { index: 4, type_: 677, len: 2 };
        let points = [TrailPoint { x: 1.0, y: 2.0, rot: 0.5 }, TrailPoint { x: 3.0, y: 4.0, rot: -0.5 }];
        let mut bytes = Vec::new();
        bytes.extend_from_slice(DUMP_MAGIC);
        bytes.extend_from_slice(&SNAP_VERSION.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<WorldSnap, [u8; std::mem::size_of::<WorldSnap>()]>(WorldSnap::default()) });
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<EntitySnap, [u8; std::mem::size_of::<EntitySnap>()]>(row) });
        let without = bytes.clone();
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(unsafe { &std::mem::transmute::<TrailRow, [u8; std::mem::size_of::<TrailRow>()]>(trail_row) });
        for p in points {
            bytes.extend_from_slice(unsafe { &std::mem::transmute::<TrailPoint, [u8; std::mem::size_of::<TrailPoint>()]>(p) });
        }
        let snap = decode_dump(&bytes).unwrap();
        assert_eq!(snap.entities, vec![row]);
        assert_eq!(snap.trail_rows, vec![trail_row]);
        assert_eq!(snap.trail_points, points.to_vec());
        assert_eq!(trail_of(&snap.trail_rows, &snap.trail_points, 4).unwrap(), &points[..]);
        // A dump that ends at its rows reads with no trails; a table that does not match its counts is refused.
        let old = decode_dump(&without).unwrap();
        assert!(old.trail_rows.is_empty() && old.trail_points.is_empty());
        let mut short = bytes.clone();
        short.pop();
        assert!(decode_dump(&short).is_err());
    }
}

/// A single-writer, single-reader triple buffer: the writer fills its back slot and publishes it; the reader takes the
/// latest published slot. Neither ever waits for the other or sees a half-written tick. Single-threaded today (the sim
/// thread is step 11, which makes the slot exchange atomic).
#[derive(Debug, Default)]
pub struct TripleBuffer<T> {
    slots: [T; 3],
    back: usize,
    middle: usize,
    front: usize,
    fresh: bool,
}

impl<T: Default> TripleBuffer<T> {
    pub fn new() -> Self {
        TripleBuffer { slots: [T::default(), T::default(), T::default()], back: 0, middle: 1, front: 2, fresh: false }
    }

    /// The slot the writer fills.
    pub fn back_mut(&mut self) -> &mut T {
        &mut self.slots[self.back]
    }

    /// Publish the back slot: it becomes the middle; the old middle is the new back.
    pub fn publish(&mut self) {
        std::mem::swap(&mut self.back, &mut self.middle);
        self.fresh = true;
    }

    /// The latest published slot (takes it from the middle when a newer one was published).
    pub fn read(&mut self) -> &T {
        if self.fresh {
            std::mem::swap(&mut self.front, &mut self.middle);
            self.fresh = false;
        }
        &self.slots[self.front]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_gets_the_latest_whole_tick() {
        let mut b: TripleBuffer<Vec<u32>> = TripleBuffer::new();
        assert!(b.read().is_empty());
        *b.back_mut() = vec![1];
        b.publish();
        *b.back_mut() = vec![2, 2];
        // Not published yet: the reader still sees tick 1.
        assert_eq!(b.read(), &vec![1]);
        b.publish();
        *b.back_mut() = vec![3, 3, 3];
        b.publish();
        // Two publishes since the last read: the reader skips to the latest.
        assert_eq!(b.read(), &vec![3, 3, 3]);
        assert_eq!(b.read(), &vec![3, 3, 3]);
    }
}
