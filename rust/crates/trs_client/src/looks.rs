//! Kind 0x98 (plan 80, V-1 to V-3; written by `trs_game/src/looks.rs`): what only the drawing needs and the snapshot does not carry.

use std::collections::{BTreeMap, BTreeSet};

pub const LOOKS_KIND: u8 = 0x98;

/// A dropped item.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemLooks {
    pub shimmered: bool,
    pub on_conveyor: bool,
    pub shimmer_time: f32,
    pub since_spawned: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerLooks {
    pub tongued: bool,
    pub inferno: bool,
    /// The local player's Paladin's Shield covers this player; this player's covers the local one.
    pub covered: bool,
    pub covers: bool,
    /// Sitting or asleep: drawn behind the NPCs.
    pub locked_to_tile: bool,
    /// The Potion of Return's gate: at home, and where the potion was drunk.
    pub gate: Option<[[f32; 2]; 2]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looks {
    /// `Main.wofNPCIndex` (-1: none), `wofDrawAreaTop`, `wofDrawAreaBottom`.
    pub wof: i32,
    pub wof_area: [i32; 2],
    pub invasion_type: i32,
    pub slime_rain: bool,
    pub lanterns: bool,
    pub sandstorm: bool,
    /// `Sandstorm.Severity`.
    pub severity: f32,
    pub items: BTreeMap<i32, ItemLooks>,
    /// `drawLayer` and the key's bits.
    pub projectiles: BTreeMap<i32, (u8, u32)>,
    pub behind_tiles: BTreeSet<i32>,
    pub players: BTreeMap<i32, PlayerLooks>,
    /// What the local player's potions show in the tiles.
    pub sight: trs_world::draw::Sight,
    /// The sundial and the moondial can be used.
    pub dials_ready: [bool; 2],
}

impl Looks {
    pub fn layer(&self, projectile: i32) -> u8 {
        self.projectiles.get(&projectile).map_or(0, |p| p.0)
    }
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (a, rest) = self.0.split_first_chunk::<N>().ok_or("a frame of kind 0x98 that ends early")?;
        self.0 = rest;
        Ok(*a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        self.take().map(u16::from_le_bytes)
    }
    fn i32(&mut self) -> Result<i32, String> {
        self.take().map(i32::from_le_bytes)
    }
    fn f32(&mut self) -> Result<f32, String> {
        self.take().map(f32::from_le_bytes)
    }
}

pub fn decode(b: &[u8]) -> Result<Looks, String> {
    let mut r = Reader(b);
    if r.u8()? != LOOKS_KIND {
        return Err("not a frame of kind 0x98".into());
    }
    let mut l = Looks { wof: r.u16()? as i16 as i32, wof_area: [r.i32()?, r.i32()?], invasion_type: r.u8()? as i8 as i32, ..Looks::default() };
    let f = r.u8()?;
    (l.slime_rain, l.lanterns, l.sandstorm) = (f & 1 != 0, f & 2 != 0, f & 4 != 0);
    l.severity = r.f32()?;
    for _ in 0..r.u16()? {
        let (slot, f) = (r.u16()? as i32, r.u8()?);
        l.items.insert(slot, ItemLooks { shimmered: f & 1 != 0, on_conveyor: f & 2 != 0, shimmer_time: r.f32()?, since_spawned: r.i32()? });
    }
    for _ in 0..r.u16()? {
        l.projectiles.insert(r.u16()? as i32, (r.u8()?, r.i32()? as u32));
    }
    for _ in 0..r.u16()? {
        l.behind_tiles.insert(r.u16()? as i32);
    }
    for _ in 0..r.u16()? {
        let (slot, f) = (r.u8()? as i32, r.u8()?);
        let on = |i: u8| f & (1 << i) != 0;
        let gate = if on(5) { Some([[r.f32()?, r.f32()?], [r.f32()?, r.f32()?]]) } else { None };
        l.players.insert(slot, PlayerLooks { tongued: on(0), inferno: on(1), covered: on(2), covers: on(3), locked_to_tile: on(4), gate });
    }
    let (f, dials) = (r.u8()?, r.u8()?);
    let on = |i: u8| f & (1 << i) != 0;
    l.sight = trs_world::draw::Sight { danger: on(0), treasure: on(1), biome: on(2), ice_skate: on(3), fire_walk: on(4), good_world: on(5), dont_starve: on(6) };
    l.dials_ready = [dials & 1 != 0, dials & 2 != 0];
    if !r.0.is_empty() {
        return Err("a frame of kind 0x98 with more than it says".into());
    }
    Ok(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_read_whole() {
        let mut b = vec![LOOKS_KIND, 7, 0];
        b.extend(100i32.to_le_bytes());
        b.extend(900i32.to_le_bytes());
        b.extend([4, 0b101]);
        b.extend(0.75f32.to_le_bytes());
        b.extend([1, 0, 9, 0, 1]);
        b.extend(0.5f32.to_le_bytes());
        b.extend(33i32.to_le_bytes());
        b.extend([1, 0, 5, 1, 3, 1, 2, 3, 4]);
        b.extend([1, 0, 12, 0]);
        b.extend([1, 0, 0, 0b100010]);
        [1f32, 2.0, 3.0, 4.0].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend([0b10010, 0b10]);
        let l = decode(&b).unwrap();
        assert_eq!((l.wof, l.wof_area, l.invasion_type, l.slime_rain, l.lanterns, l.sandstorm), (7, [100, 900], 4, true, false, true));
        assert_eq!(l.severity, 0.75);
        assert_eq!(l.items[&9], ItemLooks { shimmered: true, on_conveyor: false, shimmer_time: 0.5, since_spawned: 33 });
        assert_eq!((l.projectiles[&261], l.layer(261), l.layer(3)), ((3, 0x04030201), 3, 0));
        assert!(l.behind_tiles.contains(&12));
        assert!(l.players[&0].inferno && l.players[&0].gate == Some([[1.0, 2.0], [3.0, 4.0]]));
        assert!(l.sight.treasure && l.sight.fire_walk && !l.sight.danger && l.dials_ready == [false, true]);
        assert!(decode(&b[..b.len() - 1]).is_err());
    }
}
