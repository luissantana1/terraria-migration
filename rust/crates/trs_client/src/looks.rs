//! Kind 0x98 (plan 80, V-1 to V-5; written by `trs_game/src/looks.rs`): what only the drawing needs and the snapshot does not carry.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, TrailPoint, TrailRow};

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
    /// `Player.beard`.
    pub beard: i32,
    pub buffs: trs_present::player_buffs::Buffs,
    /// `Player.shadowPos` (wings 38), and the body's frames of the way he came (wings 45): V-8.
    pub shadow_pos: [[f32; 2]; 3],
    pub shadow_frames: [u8; 31],
}

/// The marks around the local player's pointer (V-9).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Own {
    pub ruler_line: bool,
    pub ruler_grid: bool,
    pub rainbow_cursor: bool,
    /// A tile could go where the smart cursor's held direction points.
    pub way_free: bool,
    pub downed_slime_king: bool,
    pub downed_fishron: bool,
    /// `Player.headcovered` (a mount or block over the eyes), how many bosses short the dungeon's curse finds him, `sunScorchCounter` (V-10).
    pub headcovered: bool,
    pub curse: u8,
    pub sun_scorch: u16,
    /// The monoliths he carries, by bit: Vortex, Nebula, Stardust, Solar, Moon Lord, blood moon, radio thing, noir, CRT, retro, shimmer; then two facts of the
    /// world: `Main.dontStarveWorld` and `onlyDontStarveWorld`.
    pub carried: u16,
    /// `Player.shadowPos[2]`, `musicDist`.
    pub shadow_pos2: [f32; 2],
    pub music_dist: f32,
    /// The item shown at the pointer for the one in hand (a biome's torch), and what a wand would use up (0: nothing).
    pub held_shown: i32,
    pub wand_uses: i32,
    /// How many tiles the aim of the keyboard may go away with the item in hand, to the side and up or down.
    pub reach: [i32; 2],
    /// How many ticks one of what he builds with takes (0: nothing to build with), and whether the item shoots.
    pub pace: i32,
    pub shoots: bool,
}

/// What stands on furniture and hangs on anchors near the player (V-5).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Furniture {
    pub items: HashMap<(i32, i32), trs_world::draw::Contents>,
    /// Critters, kites, and what mannequins hold; the mannequins and hat racks. `index` ties the lists together.
    pub entities: Vec<EntitySnap>,
    pub players: Vec<PlayerSnap>,
    pub trails: Vec<TrailRow>,
    pub points: Vec<TrailPoint>,
    /// Where a kite is tied, and its wind.
    pub kites: BTreeMap<i32, ([f32; 2], f32)>,
    /// Critters in a bubble.
    pub bubbles: BTreeSet<i32>,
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
    /// The local player's `lavaOpacity` (V-7).
    pub lava_opacity: f32,
    /// `Player.statDefense`.
    pub defense: i32,
    pub own: Own,
    pub furniture: Furniture,
    /// The effects that began in this tick (V-6): what they are, and with what. From 210 on, calls about the fish at a bobber.
    pub particles: Vec<(i32, trs_present::particles::Settings)>,
    /// The enemies that can be locked on to, while that is asked for. Whether they can be seen is not known here.
    pub targets: Vec<crate::keyboard_aim::Target>,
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
    /// A list of the snapshot's packed rows. `T` is one of its row types: plain numbers, of which every pattern of bits is one.
    fn rows<T: Copy>(&mut self) -> Result<Vec<T>, String> {
        let (n, size) = (self.u16()? as usize, std::mem::size_of::<T>());
        let (a, rest) = self.0.split_at_checked(n * size).ok_or("a frame of kind 0x98 that ends early")?;
        self.0 = rest;
        Ok(a.chunks_exact(size).map(|c| unsafe { std::ptr::read_unaligned(c.as_ptr().cast()) }).collect())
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
        let (slot, f, beard) = (r.u8()? as i32, r.u8()?, r.u8()? as i8 as i32);
        let (on, rings) = (u32::from_le_bytes(r.take()?), r.u8()?);
        let buffs = trs_present::player_buffs::Buffs { on, nebula: [rings & 3, rings >> 2 & 3, rings >> 4 & 3] };
        let on = |i: u8| f & (1 << i) != 0;
        let gate = if on(5) { Some([[r.f32()?, r.f32()?], [r.f32()?, r.f32()?]]) } else { None };
        let mut shadow_pos = [[0.0; 2]; 3];
        if on(6) {
            for p in &mut shadow_pos {
                *p = [r.f32()?, r.f32()?];
            }
        }
        let shadow_frames = if on(7) { r.take()? } else { [0; 31] };
        l.players.insert(slot, PlayerLooks { tongued: on(0), inferno: on(1), covered: on(2), covers: on(3), locked_to_tile: on(4), gate, beard, buffs, shadow_pos, shadow_frames });
    }
    let (f, dials) = (r.u8()?, r.u8()?);
    let on = |i: u8| f & (1 << i) != 0;
    l.sight = trs_world::draw::Sight { danger: on(0), treasure: on(1), biome: on(2), ice_skate: on(3), fire_walk: on(4), good_world: on(5), dont_starve: on(6) };
    l.dials_ready = [dials & 1 != 0, dials & 2 != 0];
    l.lava_opacity = r.f32()?;
    l.defense = r.u16()? as i16 as i32;
    let f = r.u8()?;
    let on = |i: u8| f & (1 << i) != 0;
    l.own = Own {
        ruler_line: on(0),
        ruler_grid: on(1),
        rainbow_cursor: on(2),
        way_free: on(3),
        downed_slime_king: on(4),
        downed_fishron: on(5),
        shadow_pos2: [r.f32()?, r.f32()?],
        music_dist: r.f32()?,
        held_shown: r.i32()?,
        wand_uses: r.i32()?,
        headcovered: on(6),
        curse: r.u8()?,
        sun_scorch: r.u16()?,
        carried: r.u16()?,
        reach: [r.u8()? as i32, r.u8()? as i32],
        pace: r.u8()? as i32,
        shoots: r.u8()? != 0,
    };
    let f = &mut l.furniture;
    for _ in 0..r.u16()? {
        let at = (r.u16()? as i16 as i32, r.u16()? as i16 as i32);
        f.items.insert(at, trs_world::draw::Contents { item: r.u16()? as i32, scale: r.f32()?, rare: r.u8()? as i8 as i32, color: r.take()?, alpha: r.u8()? as i32, glow_mask: r.u16()? as i16 as i32 });
    }
    (f.entities, f.players, f.trails, f.points) = (r.rows()?, r.rows()?, r.rows()?, r.rows()?);
    for _ in 0..r.u16()? {
        f.kites.insert(r.i32()?, ([r.f32()?, r.f32()?], r.f32()?));
    }
    for _ in 0..r.u16()? {
        f.bubbles.insert(r.i32()?);
    }
    for _ in 0..r.u16()? {
        let (kind, player) = (r.u8()? as i32, r.u8()?);
        let mut v = || Ok::<_, String>(trs_present::dust::Vec2::new(r.f32()?, r.f32()?));
        let (position, movement) = (v()?, v()?);
        l.particles.push((kind, trs_present::particles::Settings { position, movement, info: r.i32()?, player }));
    }
    for _ in 0..r.u16()? {
        let npc = r.u16()? as i32;
        let mut two = || Ok::<_, String>([r.f32()?, r.f32()?]);
        let (corner, size, aim) = (two()?, two()?, two()?);
        l.targets.push(crate::keyboard_aim::Target { npc, corner, size, aim, free: r.u8()? != 0, lit: true });
    }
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
        b.extend([1, 0, 0, 0b1110_0010, 3, 0b10_0000, 0, 0, 2, 0b10_0001]);
        (1..=10).map(|v| v as f32).collect::<Vec<_>>().iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend(0..31u8);
        b.extend([0b10010, 0b10]);
        b.extend(0.4f32.to_le_bytes());
        b.extend(7u16.to_le_bytes());
        b.push(0b1001);
        [50f32, 60.0, 0.5].iter().for_each(|v| b.extend(v.to_le_bytes()));
        [4388i32, 9].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend([2, 44, 1, 8, 4, 6, 5, 10, 1]);
        b.extend([1, 0, 20, 0, 30, 0, 75, 0]);
        b.extend(1.5f32.to_le_bytes());
        b.push(-12i8 as u8);
        b.extend([1, 2, 3, 4, 5, 255, 255]);
        b.extend([0, 0, 0, 0, 0, 0, 1, 0]);
        [6f32, 7.0, 0.5].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.push(0xFF);
        b.extend([1, 0, 8, 0, 0, 0]);
        [10f32, 20.0, 0.25].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend([1, 0, 9, 0, 0, 0]);
        b.extend([1, 0, 61, 2]);
        [1f32, 2.0, 3.0, 4.0].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend(77i32.to_le_bytes());
        b.extend([1, 0, 12, 0]);
        [16f32, 32.0, 18.0, 40.0, 25.0, 50.0].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.push(1);
        let l = decode(&b).unwrap();
        assert_eq!((l.wof, l.wof_area, l.invasion_type, l.slime_rain, l.lanterns, l.sandstorm), (7, [100, 900], 4, true, false, true));
        assert_eq!((l.particles[0].0, l.particles[0].1.movement.y, l.particles[0].1.info, l.particles[0].1.player), (61, 4.0, 77, 2));
        assert_eq!(l.targets, [crate::keyboard_aim::Target { npc: 12, corner: [16.0, 32.0], size: [18.0, 40.0], aim: [25.0, 50.0], free: true, lit: true }]);
        assert_eq!(l.severity, 0.75);
        assert_eq!(l.items[&9], ItemLooks { shimmered: true, on_conveyor: false, shimmer_time: 0.5, since_spawned: 33 });
        assert_eq!((l.projectiles[&261], l.layer(261), l.layer(3)), ((3, 0x04030201), 3, 0));
        assert!(l.behind_tiles.contains(&12));
        assert!(l.players[&0].inferno && l.players[&0].gate == Some([[1.0, 2.0], [3.0, 4.0]]));
        assert_eq!(l.players[&0].buffs, trs_present::player_buffs::Buffs { on: trs_present::player_buffs::ON_FIRE | trs_present::player_buffs::VAMPIRE_SEED, nebula: [1, 0, 2] });
        assert_eq!((l.players[&0].beard, l.players[&0].shadow_pos[2], l.players[&0].shadow_frames[30]), (3, [9.0, 10.0], 30));
        assert!(l.sight.treasure && l.sight.fire_walk && !l.sight.danger && l.dials_ready == [false, true]);
        assert_eq!((l.lava_opacity, l.defense), (0.4, 7));
        assert_eq!(l.own, Own { ruler_line: true, way_free: true, shadow_pos2: [50.0, 60.0], music_dist: 0.5, held_shown: 4388, wand_uses: 9, curse: 2, sun_scorch: 300, carried: 1032, reach: [6, 5], pace: 10, shoots: true, ..Own::default() });
        let f = &l.furniture;
        assert_eq!(f.items[&(20, 30)], trs_world::draw::Contents { item: 75, scale: 1.5, rare: -12, color: [1, 2, 3, 4], alpha: 5, glow_mask: -1 });
        assert_eq!((f.points[0], f.kites[&8]), (TrailPoint { x: 6.0, y: 7.0, rot: 0.5, dir: -1 }, ([10.0, 20.0], 0.25)));
        assert!(f.bubbles.contains(&9) && f.entities.is_empty());
        assert!(decode(&b[..b.len() - 1]).is_err());
    }
}
