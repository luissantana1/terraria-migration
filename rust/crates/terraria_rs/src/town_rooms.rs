//! `TownRoomManager` (pristine TownRoomManager.cs), plan 72 10b-12c: which town NPC type has which room. The native store is the only copy while
//! `TownRoomsBridge.Live`; vanilla has one manager (`WorldGen.TownManager`, re-created and cleared with the world). Quirks kept: the pairs stay in
//! insertion order, `KickOut(int)` removes the room but leaves `_hasRoom` set, and an NPC type outside the table throws (status [`RANGE`]).
use std::sync::Mutex;

/// `IndexOutOfRangeException` on `_hasRoom`.
pub const RANGE: i32 = -2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TownRooms {
    pairs: Vec<(i32, i32, i32)>,
    has_room: Vec<bool>,
}

impl TownRooms {
    pub fn new(npc_types: usize) -> Self {
        Self { pairs: Vec::new(), has_room: vec![false; npc_types] }
    }
    fn mark(&mut self, npc: i32, v: bool) -> i32 {
        match usize::try_from(npc).ok().and_then(|k| self.has_room.get_mut(k)) {
            Some(h) => {
                *h = v;
                0
            }
            None => RANGE,
        }
    }
    /// `HasRoomQuick`: 0, 1 or [`RANGE`].
    pub fn has_quick(&self, npc: i32) -> i32 {
        usize::try_from(npc).ok().and_then(|k| self.has_room.get(k)).map_or(RANGE, |&h| h as i32)
    }
    /// `HasRoom`: the first pair of the type, when the flag is set too.
    pub fn room(&self, npc: i32) -> Result<Option<(i32, i32)>, i32> {
        match self.has_quick(npc) {
            RANGE => Err(RANGE),
            0 => Ok(None),
            _ => Ok(self.pairs.iter().find(|p| p.0 == npc).map(|p| (p.1, p.2))),
        }
    }
    /// `SetRoom(int, Point)`; `mark` for `SetRoom(int, int, int)`, which sets the flag first.
    pub fn set(&mut self, npc: i32, x: i32, y: i32, mark: bool) -> i32 {
        if mark && self.mark(npc, true) != 0 {
            return RANGE;
        }
        self.remove(npc);
        self.pairs.push((npc, x, y));
        0
    }
    fn remove(&mut self, npc: i32) {
        self.pairs.retain(|p| p.0 != npc);
    }
    /// `KickOut(int)`; `mark` for `KickOut(NPC)`, which clears the flag after.
    pub fn kick(&mut self, npc: i32, mark: bool) -> i32 {
        self.remove(npc);
        if mark { self.mark(npc, false) } else { 0 }
    }
    /// One row of `Load`: no earlier pair is removed.
    pub fn load(&mut self, npc: i32, x: i32, y: i32) -> i32 {
        self.pairs.push((npc, x, y));
        self.mark(npc, true)
    }
    pub fn clear(&mut self) {
        self.pairs.clear();
        self.has_room.fill(false);
    }
    /// `AddOccupantsToList`.
    pub fn occupants(&self, x: i32, y: i32) -> impl Iterator<Item = i32> + '_ {
        self.pairs.iter().filter(move |p| (p.1, p.2) == (x, y)).map(|p| p.0)
    }
    /// `GetHouseholdStatus`: 1 homeless, 2 has a room, 0 neither.
    pub fn household(&self, npc: i32, homeless: bool) -> i32 {
        if homeless { 1 } else { self.has_quick(npc) * if self.has_quick(npc) == RANGE { 1 } else { 2 } }
    }
}

static ROOMS: Mutex<TownRooms> = Mutex::new(TownRooms { pairs: Vec::new(), has_room: Vec::new() });

pub mod op {
    /// a: `NPCID.Count`; the store starts empty.
    pub const INIT: i32 = 0;
    pub const CLEAR: i32 = 1;
    /// npc, x, y; b2: set the flag too
    pub const SET: i32 = 2;
    /// npc; x: clear the flag too
    pub const KICK: i32 = 3;
    pub const HAS_QUICK: i32 = 4;
    /// npc -> 1 with out x, y; 0 none
    pub const ROOM: i32 = 5;
    pub const COUNT: i32 = 6;
    /// index -> out npc, x, y
    pub const GET: i32 = 7;
    /// x, y (in a, b) -> the count, the types in out
    pub const OCCUPANTS: i32 = 8;
    pub const LOAD: i32 = 9;
    /// npc, homeless
    pub const HOUSEHOLD: i32 = 10;
}

/// One operation on the store. Returns its value, [`RANGE`], or -1 for a bad argument.
///
/// # Safety
/// `out` points at `cap` writable ints, or is null with `cap` 0.
#[no_mangle]
pub unsafe extern "C" fn trs_town_rooms(code: i32, a: i32, b: i32, c: i32, d: i32, out: *mut i32, cap: i32) -> i32 {
    crate::guard(|| {
        let out: &mut [i32] = if out.is_null() || cap <= 0 {
            &mut []
        } else {
            // SAFETY: the caller's contract.
            unsafe { std::slice::from_raw_parts_mut(out, cap as usize) }
        };
        let mut put = |v: &[i32]| -> bool {
            let ok = out.len() >= v.len();
            if ok {
                out[..v.len()].copy_from_slice(v);
            }
            ok
        };
        let mut r = ROOMS.lock().unwrap_or_else(|e| e.into_inner());
        match code {
            op::INIT => {
                *r = TownRooms::new(a.max(0) as usize);
                0
            }
            op::CLEAR => {
                r.clear();
                0
            }
            op::SET => r.set(a, b, c, d != 0),
            op::KICK => r.kick(a, b != 0),
            op::HAS_QUICK => r.has_quick(a),
            op::ROOM => match r.room(a) {
                Err(e) => e,
                Ok(None) => 0,
                Ok(Some((x, y))) => if put(&[x, y]) { 1 } else { -1 },
            },
            op::COUNT => r.pairs.len() as i32,
            op::GET => match r.pairs.get(a as usize) {
                Some(&(n, x, y)) if put(&[n, x, y]) => 1,
                _ => -1,
            },
            op::OCCUPANTS => {
                let v: Vec<i32> = r.occupants(a, b).collect();
                if put(&v) { v.len() as i32 } else { -1 - v.len() as i32 - 2 }
            }
            op::LOAD => r.load(a, b, c),
            op::HOUSEHOLD => r.household(a, b != 0),
            _ => -1,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_moves_to_the_end_and_the_two_kicks_differ() {
        let mut r = TownRooms::new(700);
        r.set(17, 5, 6, true);
        r.set(18, 5, 6, true);
        r.set(17, 5, 6, true);
        assert_eq!(r.occupants(5, 6).collect::<Vec<_>>(), [18, 17]);
        r.kick(17, false);
        assert_eq!((r.has_quick(17), r.room(17)), (1, Ok(None)), "KickOut(int) keeps the flag");
        r.kick(18, true);
        assert_eq!((r.has_quick(18), r.household(18, false), r.household(17, false), r.household(17, true)), (0, 0, 2, 1));
    }

    #[test]
    fn a_type_outside_the_table_is_reported_after_vanillas_writes() {
        let mut r = TownRooms::new(700);
        assert_eq!(r.set(700, 1, 1, true), RANGE);
        assert!(r.pairs.is_empty(), "the flag throws before the pair is added");
        assert_eq!(r.load(700, 1, 1), RANGE);
        assert_eq!(r.pairs.len(), 1, "Load adds the pair first");
        assert_eq!((r.household(700, false), r.has_quick(-1)), (RANGE, RANGE));
    }
}
