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
    /// The animation frame the drawing reads: `npc.frame.Y`, `projectile.frame`, the player's `bodyFrame.Y`, 0 for an
    /// item.
    pub frame: i32,
    /// `ai[0..4]` (NPC; a projectile's `ai[0..3]` with 0 last), where drawing reads them.
    pub ai: [f32; 4],
    pub alpha: i32,
    pub scale: f32,
    /// `life` (NPC, player), `stack` (item), `timeLeft` (projectile).
    pub life: i32,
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
}

/// One tick's snapshot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub world: WorldSnap,
    /// Active entities, players first, then NPCs, projectiles, items, each in slot order.
    pub entities: Vec<EntitySnap>,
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
