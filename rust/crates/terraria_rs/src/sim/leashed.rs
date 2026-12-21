//! Plan 72, 10b-6: leashed entities (kites and critters tied to an anchor tile entity) natively.
//!
//! Ports `LeashedEntity` (pristine GameContent/LeashedEntity.cs: the sections, the entity list, `AddNewEntity`, `Remove`,
//! `UpdateEntities`, `RecheckActiveSections`, the net module's sends) and `TELeashedEntityAnchor`'s use of it. The behaviours of
//! the classes are in [`super::leashed_critter`] (part 2: the base, the Walker, Flyer and Jumper movers, the small critters) and
//! [`super::leashed_kite`] (part 3).
//!
//! The store keeps vanilla's order exactly: the entities of a section in add order with holes and the .NET compaction rule, the
//! active sections in the order they were activated, the entities of `ByWhoAmI` by slot (a new entity takes the first hole).
//! Everything that belongs to another system is one host operation ([`op`]) through [`LeashedHost`]: `Main.rand` draws (so the
//! single random stream and its order stay vanilla's), the tile queries (`WorldGen.SolidTile...`), the dummy NPC and dummy
//! projectile calls, `ActiveSections.IsSectionActive` and the net sends. The host copies nothing back into the world; the
//! results of a query come back in the scratch fields of the record.
//!
//! Scope: dedicated-server mode (`Main.netMode == 2`, the linked host). The client-only branches (`VisualEffects`, `Draw`,
//! `NearbySectionsMissing`, the dust of `Recall`) never run there, and the net module's `Deserialize` returns false on a
//! server, so there is no native receive: the C# side does not go live in any other net mode.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::leashed_critter as critter;
use super::leashed_kite as kite;

pub type V2 = (f32, f32);

/// Registry type numbers (`LeashedEntity.Registry.RegisterAll`'s order; 0 is the null prototype). They are sent over the net.
pub mod kind {
    pub const KITE: i32 = 1;
    pub const WALKER: i32 = 2;
    pub const AQUATIC_WALKER: i32 = 3;
    pub const CRAWLER: i32 = 4;
    pub const SNAIL: i32 = 5;
    pub const TURTLE: i32 = 6;
    pub const RUNNER: i32 = 7;
    pub const FLYER: i32 = 8;
    pub const NORMAL_BUTTERFLY: i32 = 9;
    pub const EMPRESS_BUTTERFLY: i32 = 10;
    pub const HELL_BUTTERFLY: i32 = 11;
    pub const FIREFLY: i32 = 12;
    pub const SHIMMER_FLY: i32 = 13;
    pub const DRAGONFLY: i32 = 14;
    pub const CRAWLING_FLY: i32 = 15;
    pub const BIRD: i32 = 16;
    pub const WATERFOWL: i32 = 17;
    pub const FISH: i32 = 18;
    pub const FAIRY: i32 = 19;
    pub const JUMPER: i32 = 20;
    pub const WATER_STRIDER: i32 = 21;
    pub const LAST: i32 = 21;
}

/// The host operations. A query answers through the return value and the scratch fields of the record; a call returns 0.
pub mod op {
    pub const RAND_NEXT: i32 = 1; // Main.rand.Next(a)
    pub const RAND_RANGE: i32 = 2; // Main.rand.Next(a, b)
    pub const RAND_ANY: i32 = 3; // Main.rand.Next()
    pub const RAND_FLOAT: i32 = 4; // Main.rand.NextFloat() into f[0]
    pub const IS_SECTION_ACTIVE: i32 = 5; // ActiveSections.IsSectionActive(new Point(a, b))
    pub const NET_BROADCAST_SECTION: i32 = 6; // NetManager.Broadcast(packet of bytes, clients with section (a, b) active)
    pub const NET_SEND_TO: i32 = 7; // NetManager.SendToClient(packet of bytes, a)
    pub const NET_BROADCAST_ALL: i32 = 8; // NetManager.Broadcast(packet of bytes)
    pub const CRITTER_PROTOTYPE: i32 = 10; // item a: i[0] prototype type, i[1] makeNPC, i[2] placeStyle
    pub const NPC_DEFAULTS: i32 = 11; // the dummy NPC's SetDefaults(a): i[0] width, i[1] height, i[2] oldPos length
    pub const FIND_FRAME: i32 = 12; // CopyToDummy fields in, dummy.FindFrame(), the frame fields out
    pub const KITE_SHOOT: i32 = 13; // item a: i[0] shoot
    pub const KITE_DEFAULTS: i32 = 14; // the dummy projectile's SetDefaults(a): i[0] width, i[1] height, i[2] trail length
    pub const SOLID_PLATFORM_TOP_FRAME: i32 = 20; // WorldGen.SolidTileAllowPlatformTopFrame(a, b)
    pub const SOLID_NO_PLATFORMS: i32 = 21; // WorldGen.SolidTileNoPlatforms(a, b)
    pub const SOLID_TOP_SLOPE: i32 = 22; // WorldGen.SolidTileAllowTopSlope(a, b)
    pub const SOLID_BOTTOM_SLOPE: i32 = 23; // WorldGen.SolidTileAllowBottomSlope(a, b)
    pub const ANY_LIQUID: i32 = 24; // WorldGen.AnyLiquidAt(a, b, i[0] liquidType)
    pub const TILE_LIQUID: i32 = 25; // Framing.GetTileSafely(a, b): i[0] liquid, i[1] liquidType, i[2] nactive, i[3] solid, i[4] solidTop
    pub const IN_PLACE_WITH_WIND: i32 = 26; // WorldGen.InAPlaceWithWind(position f[0], f[1], width i[0], height i[1])
    pub const KITE_STEP: i32 = 30; // part 3: the managed kite flight
    pub const KITE_FAST_FORWARD: i32 = 31; // part 3
    pub const KITE_SPAWN_PARAMS: i32 = 32; // part 3
}

/// Host-side world values read at the start of every native call, and the scratch fields of the operations.
/// Layout-checked by the host (`trs_leashed_layout`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct LeashedRecord {
    pub d: [f64; 4],
    pub world_surface: f64,
    pub wind_for_visuals: f32,
    pub cloud_alpha: f32,
    pub game_update_count: u32,
    pub net_mode: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub remix_world: i32,
    pub blen: i32,
    pub i: [i32; 16],
    pub f: [f32; 32],
    pub bytes: [u8; 192],
}

impl Default for LeashedRecord {
    fn default() -> Self {
        // SAFETY: numbers and arrays of numbers only; zero bits are valid.
        unsafe { std::mem::zeroed() }
    }
}

pub trait LeashedHost {
    fn op(&mut self, op: i32, a: i32, b: i32, r: &mut LeashedRecord) -> i32;
}

/// The host and the record for one native call.
pub struct Ctx<'a> {
    pub host: &'a mut dyn LeashedHost,
    pub rec: &'a mut LeashedRecord,
}

impl Ctx<'_> {
    pub fn op(&mut self, op: i32, a: i32, b: i32) -> i32 {
        self.host.op(op, a, b, self.rec)
    }
    /// `Main.rand.Next(n)`.
    pub fn rand_next(&mut self, n: i32) -> i32 {
        self.op(op::RAND_NEXT, n, 0)
    }
    /// `Main.rand.Next(a, b)`.
    pub fn rand_range(&mut self, a: i32, b: i32) -> i32 {
        self.op(op::RAND_RANGE, a, b)
    }
    /// `Main.rand.Next()`.
    pub fn rand_any(&mut self) -> i32 {
        self.op(op::RAND_ANY, 0, 0)
    }
    /// `Main.rand.NextFloat()`.
    pub fn rand_float(&mut self) -> f32 {
        self.op(op::RAND_FLOAT, 0, 0);
        self.rec.f[0]
    }
    pub fn solid_platform_top_frame(&mut self, x: i32, y: i32) -> bool {
        self.op(op::SOLID_PLATFORM_TOP_FRAME, x, y) != 0
    }
    pub fn solid_no_platforms(&mut self, x: i32, y: i32) -> bool {
        self.op(op::SOLID_NO_PLATFORMS, x, y) != 0
    }
    pub fn solid_top_slope(&mut self, x: i32, y: i32) -> bool {
        self.op(op::SOLID_TOP_SLOPE, x, y) != 0
    }
    pub fn solid_bottom_slope(&mut self, x: i32, y: i32) -> bool {
        self.op(op::SOLID_BOTTOM_SLOPE, x, y) != 0
    }
    /// `WorldGen.AnyLiquidAt(x, y, liquidType)` (`-1` for any).
    pub fn any_liquid(&mut self, x: i32, y: i32, liquid_type: i32) -> bool {
        self.rec.i[0] = liquid_type;
        self.op(op::ANY_LIQUID, x, y) != 0
    }
}

/// `WorldGen.InWorld(x, y)` (fluff 0).
pub fn in_world(x: i32, y: i32, r: &LeashedRecord) -> bool {
    !(x < 0 || x >= r.max_tiles_x || y < 0 || y >= r.max_tiles_y)
}

// ---- Vector helpers, as XNA computes them (single precision) ----

pub fn v_len(v: V2) -> f32 {
    ((v.0 * v.0 + v.1 * v.1) as f64).sqrt() as f32
}

pub fn v_add(a: V2, b: V2) -> V2 {
    (a.0 + b.0, a.1 + b.1)
}

pub fn v_sub(a: V2, b: V2) -> V2 {
    (a.0 - b.0, a.1 - b.1)
}

pub fn v_scale(a: V2, s: f32) -> V2 {
    (a.0 * s, a.1 * s)
}

/// `Utils.SafeNormalize(v, default)`.
pub fn safe_normalize(v: V2, def: V2) -> V2 {
    if (v.0 == 0.0 && v.1 == 0.0) || v.0.is_nan() || v.1.is_nan() {
        def
    } else {
        crate::npc::xna_normalize(v.0, v.1)
    }
}

/// `Utils.MoveTowards(Vector2, Vector2, float)`.
pub fn move_towards(cur: V2, target: V2, max_move: f32) -> V2 {
    let v = v_sub(target, cur);
    if v_len(v) < max_move {
        return target;
    }
    v_add(cur, v_scale(safe_normalize(v, (0.0, 0.0)), max_move))
}

/// `Vector2.ToTileCoordinates()`: `(int)x >> 4`.
pub fn to_tile(v: V2) -> (i32, i32) {
    ((v.0 as i32) >> 4, (v.1 as i32) >> 4)
}

/// `Point16.ToWorldCoordinates()` (`autoAdd` 8): `p * 16 + 8`.
pub fn tile_to_world(p: (i32, i32)) -> V2 {
    (p.0 as f32 * 16.0 + 8.0, p.1 as f32 * 16.0 + 8.0)
}

/// One leashed entity: `LeashedEntity`'s fields, the critter's ([`critter::Critter`]) and the kite's ([`kite::Kite`]).
#[derive(Clone, Debug, Default)]
pub struct Entity {
    pub kind: i32,
    pub section_slot: i32,
    pub active: bool,
    pub who_am_i: i32,
    pub position: V2,
    pub velocity: V2,
    pub direction: i32,
    pub width: i32,
    pub height: i32,
    pub anchor: (i16, i16),
    pub c: critter::Critter,
    pub k: kite::Kite,
}

impl Entity {
    pub fn new(kind: i32) -> Self {
        let mut e = Entity { kind, ..Default::default() };
        if kind == kind::KITE {
            kite::init(&mut e);
        } else {
            critter::init(&mut e);
        }
        e
    }

    /// `Center`.
    pub fn center(&self) -> V2 {
        (self.position.0 + (self.width / 2) as f32, self.position.1 + (self.height / 2) as f32)
    }

    pub fn set_center(&mut self, v: V2) {
        self.position = (v.0 - (self.width / 2) as f32, v.1 - (self.height / 2) as f32);
    }

    pub fn size(&self) -> V2 {
        (self.width as f32, self.height as f32)
    }

    /// `AnchorPosition.ToWorldCoordinates()`.
    pub fn anchor_world(&self) -> V2 {
        tile_to_world((self.anchor.0 as i32, self.anchor.1 as i32))
    }

    /// `SectionCoordinates`: `Netplay.GetSectionX/Y` is `x / 200`, `y / 150`.
    pub fn section_coordinates(&self) -> (i32, i32) {
        (self.anchor.0 as i32 / 200, self.anchor.1 as i32 / 150)
    }
}

// ---- Net module payloads ----

/// `BinaryWriter.Write7BitEncodedInt`.
pub fn write_7bit(out: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    while v > 127 {
        out.push((v | 0xFFFF_FF80) as u8);
        v >>= 7;
    }
    out.push(v as u8);
}

/// XNA's `HalfTypeHelper.Convert(float)`.
pub fn half_from_f32(value: f32) -> u16 {
    let ui = value.to_bits();
    let sign = (ui & 0x8000_0000) >> 16;
    let mut num2 = ui & 0x7FFF_FFFF;
    if num2 > 0x47FF_EFFF {
        return (sign | 0x7FFF) as u16;
    }
    if num2 < 0x3880_0000 {
        let num3 = (num2 & 0x7F_FFFF) | 0x80_0000;
        let num4 = 113i32 - (num2 >> 23) as i32;
        num2 = if num4 < 32 { num3 >> num4 } else { 0 };
    } else {
        num2 = num2.wrapping_add(0xC800_0000);
    }
    (((num2.wrapping_add(0x0FFF + ((num2 >> 13) & 1))) >> 13) | sign) as u16
}

/// `BinaryWriter.WritePackedVector2`: a `HalfVector2` (x in the low half) as a `uint`.
pub fn write_packed(out: &mut Vec<u8>, v: V2) {
    let packed = half_from_f32(v.0) as u32 | ((half_from_f32(v.1) as u32) << 16);
    out.extend_from_slice(&packed.to_le_bytes());
}

pub fn write_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}

// ---- The store ----

#[derive(Clone, Debug)]
struct Section {
    coords: (i32, i32),
    active: bool,
    /// `list` (the array's used part and any holes); `count` is its length.
    list: Vec<Option<usize>>,
    empty_slots: i32,
}

impl Section {
    fn new(coords: (i32, i32)) -> Self {
        Section { coords, active: false, list: Vec::new(), empty_slots: 0 }
    }

    fn count(&self) -> i32 {
        self.list.len() as i32
    }
}

/// `LeashedEntity`'s statics: `BySection`, `ActiveSectionList`, `ByWhoAmI`, and the anchors' references to their entities.
#[derive(Debug, Default)]
pub struct LeashedStore {
    /// Every entity ever created, by serial; a removed one stays so a stale anchor reference is harmless, as in vanilla.
    ents: Vec<Entity>,
    by_who: Vec<Option<usize>>,
    sections: Vec<Section>,
    section_index: HashMap<(i32, i32), usize>,
    active_list: Vec<usize>,
    /// The anchor tile entity at a position and the entity it created last (`TELeashedEntityAnchor.leashedEntity`).
    anchors: HashMap<(i16, i16), usize>,
}

impl LeashedStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn section_id(&mut self, coords: (i32, i32)) -> usize {
        if let Some(&i) = self.section_index.get(&coords) {
            return i;
        }
        self.sections.push(Section::new(coords));
        let i = self.sections.len() - 1;
        self.section_index.insert(coords, i);
        i
    }

    /// The entity with the whoAmI `slot` (`TryGet`).
    pub fn get(&self, slot: i32) -> Option<&Entity> {
        if slot < 0 {
            return None;
        }
        self.by_who.get(slot as usize).copied().flatten().map(|i| &self.ents[i])
    }

    pub fn entity(&self, serial: usize) -> Option<&Entity> {
        self.ents.get(serial)
    }

    /// The live entities in `ByWhoAmI` order (diagnostics, the smoke test).
    pub fn live(&self) -> Vec<&Entity> {
        self.by_who.iter().flatten().map(|&i| &self.ents[i]).collect()
    }

    pub fn active_section_coords(&self) -> Vec<(i32, i32)> {
        self.active_list.iter().map(|&s| self.sections[s].coords).collect()
    }

    /// `Clear(keepActiveSections)`.
    pub fn clear(&mut self, keep_active_sections: bool, c: &mut Ctx) {
        self.sections.clear();
        self.section_index.clear();
        self.by_who.clear();
        self.active_list.clear();
        if !keep_active_sections {
            return;
        }
        let nx = c.rec.max_tiles_x / 200 + 1;
        let ny = c.rec.max_tiles_y / 150 + 1;
        for i in 0..nx {
            for j in 0..ny {
                if c.op(op::IS_SECTION_ACTIVE, i, j) != 0 {
                    let s = self.section_id((i, j));
                    self.activate(s, c);
                }
            }
        }
    }

    /// `SectionEntityList.Activate` for the section at `coords` (the `SectionActivated` event).
    pub fn activate_section(&mut self, coords: (i32, i32), c: &mut Ctx) {
        let s = self.section_id(coords);
        self.activate(s, c);
    }

    fn activate(&mut self, s: usize, c: &mut Ctx) {
        if self.sections[s].active {
            return;
        }
        self.sections[s].active = true;
        if c.rec.net_mode != 1 {
            for k in 0..self.sections[s].list.len() {
                if let Some(id) = self.sections[s].list[k] {
                    if self.ents[id].active {
                        self.spawn(id, false, c);
                    }
                }
            }
        }
        self.active_list.push(s);
    }

    fn deactivate(&mut self, s: usize, c: &mut Ctx) {
        self.sections[s].active = false;
        if c.rec.net_mode == 1 {
            return;
        }
        // `Despawn` is empty for every class here.
        for k in 0..self.sections[s].list.len() {
            if let Some(id) = self.sections[s].list[k] {
                if self.ents[id].active {
                    despawn_behaviour(&mut self.ents[id]);
                }
            }
        }
    }

    /// `SectionEntityList.Sync(toClient)`: every entity of the section as a full sync.
    pub fn sync_section(&mut self, coords: (i32, i32), to_client: i32, c: &mut Ctx) {
        let s = self.section_id(coords);
        assert!(self.sections[s].active, "Syncing an inactive section. Entities may not have spawned");
        for k in 0..self.sections[s].list.len() {
            if let Some(id) = self.sections[s].list[k] {
                self.net_sync(id, true, to_client, c);
            }
        }
    }

    fn compact_if_necessary(&mut self, s: usize) {
        let sec = &mut self.sections[s];
        if sec.empty_slots < sec.count() / 2 {
            return;
        }
        let mut num = 0usize;
        let old: Vec<Option<usize>> = std::mem::take(&mut sec.list);
        let mut new_list = Vec::with_capacity(old.len());
        for e in old.into_iter().flatten() {
            self.ents[e].section_slot = num as i32;
            new_list.push(Some(e));
            num += 1;
        }
        let sec = &mut self.sections[s];
        sec.list = new_list;
        sec.empty_slots = 0;
    }

    /// `AddNewEntity(e, anchorPos)` (the public overload): the first free `ByWhoAmI` slot.
    pub fn add_new_entity(&mut self, e: Entity, anchor: (i16, i16), c: &mut Ctx) -> usize {
        let slot = match self.by_who.iter().position(|x| x.is_none()) {
            Some(i) => i,
            None => {
                self.by_who.push(None);
                self.by_who.len() - 1
            }
        };
        self.ents.push(e);
        let id = self.ents.len() - 1;
        self.add_at(id, anchor, slot as i32, c);
        id
    }

    fn add_at(&mut self, id: usize, anchor: (i16, i16), slot: i32, c: &mut Ctx) {
        assert!(self.ents[id].kind != 0, "Type not set");
        {
            let e = &mut self.ents[id];
            e.anchor = anchor;
            e.active = true;
            e.who_am_i = slot;
        }
        self.by_who[slot as usize] = Some(id);
        let coords = self.ents[id].section_coordinates();
        let s = self.section_id(coords);
        {
            let sec = &mut self.sections[s];
            self.ents[id].section_slot = sec.list.len() as i32;
            sec.list.push(Some(id));
        }
        if c.rec.net_mode != 1 && self.sections[s].active {
            self.spawn(id, true, c);
        }
        if c.rec.net_mode == 2 {
            self.net_sync(id, true, -1, c);
        }
    }

    fn remove(&mut self, id: usize, c: &mut Ctx) {
        self.ents[id].active = false;
        let who = self.ents[id].who_am_i as usize;
        self.by_who[who] = None;
        while matches!(self.by_who.last(), Some(None)) {
            self.by_who.pop();
        }
        let coords = self.ents[id].section_coordinates();
        let s = self.section_id(coords);
        let slot = self.ents[id].section_slot as usize;
        assert!(self.sections[s].list[slot] == Some(id), "LeashedEntity.Remove, entity not in sectionSlot");
        self.sections[s].list[slot] = None;
        self.sections[s].empty_slots += 1;
        if c.rec.net_mode == 2 {
            let mut bytes = vec![0u8];
            write_7bit(&mut bytes, who as i32);
            send_bytes(c, op::NET_BROADCAST_ALL, 0, 0, &bytes);
        }
    }

    // ---- the anchor ----

    /// `TELeashedEntityAnchor.DespawnLeashedEntity`: the anchor's entity (if any) goes inactive.
    pub fn despawn_anchor(&mut self, anchor: (i16, i16)) {
        if let Some(&id) = self.anchors.get(&anchor) {
            self.ents[id].active = false;
        }
    }

    /// `TELeashedEntityAnchor.RespawnLeashedEntity`: despawn, create the entity the anchor's item gives (`None` without an item),
    /// add it.
    pub fn respawn_anchor(&mut self, anchor: (i16, i16), is_kite: bool, item_type: i32, c: &mut Ctx) {
        self.despawn_anchor(anchor);
        let created = if item_type <= 0 {
            None
        } else if is_kite {
            kite::create(item_type, c)
        } else {
            critter::create(item_type, c)
        };
        match created {
            Some(e) => {
                let id = self.add_new_entity(e, anchor, c);
                self.anchors.insert(anchor, id);
            }
            None => {
                self.anchors.remove(&anchor);
            }
        }
    }

    // ---- the update ----

    /// `UpdateEntities`.
    pub fn update_entities(&mut self, c: &mut Ctx) {
        self.recheck_active_sections(c);
        self.update_all(c);
    }

    fn recheck_active_sections(&mut self, c: &mut Ctx) {
        let mut num = 0usize;
        let n = self.active_list.len();
        for i in 0..n {
            let s = self.active_list[i];
            assert!(self.sections[s].active, "Inactive section in ActiveSectionList");
            self.compact_if_necessary(s);
            let coords = self.sections[s].coords;
            if c.op(op::IS_SECTION_ACTIVE, coords.0, coords.1) == 0 {
                self.deactivate(s, c);
            } else {
                self.active_list[num] = s;
                num += 1;
            }
        }
        self.active_list.truncate(num);
    }

    fn update_all(&mut self, c: &mut Ctx) {
        let sections: Vec<usize> = self.active_list.clone();
        for s in sections {
            let count = self.sections[s].list.len();
            for i in 0..count {
                let Some(id) = self.sections[s].list.get(i).copied().flatten() else { continue };
                if self.ents[id].active {
                    update_behaviour(&mut self.ents[id], c);
                    self.stream_net_updates(id, c);
                }
                if !self.ents[id].active {
                    self.remove(id, c);
                }
            }
        }
    }

    fn stream_net_updates(&mut self, id: usize, c: &mut Ctx) {
        let who = self.ents[id].who_am_i as i64;
        if c.rec.net_mode == 2 && ((c.rec.game_update_count as i64 + who) & 0x3FF) == 0 {
            self.net_sync(id, false, -1, c);
        }
    }

    fn spawn(&mut self, id: usize, newly_added: bool, c: &mut Ctx) {
        spawn_behaviour(&mut self.ents[id], newly_added, c);
    }

    /// `NetModule.Sync(entity, full, toClient)`.
    fn net_sync(&mut self, id: usize, full: bool, to_client: i32, c: &mut Ctx) {
        let e = &self.ents[id];
        let mut bytes = vec![if full { 1u8 } else { 2u8 }];
        write_7bit(&mut bytes, e.who_am_i);
        write_7bit(&mut bytes, e.kind);
        if full {
            bytes.extend_from_slice(&e.anchor.0.to_le_bytes());
            bytes.extend_from_slice(&e.anchor.1.to_le_bytes());
        }
        net_send_behaviour(e, full, &mut bytes);
        let (sx, sy) = e.section_coordinates();
        if to_client >= 0 {
            send_bytes(c, op::NET_SEND_TO, to_client, 0, &bytes);
        } else {
            send_bytes(c, op::NET_BROADCAST_SECTION, sx, sy, &bytes);
        }
    }
}

fn send_bytes(c: &mut Ctx, operation: i32, a: i32, b: i32, bytes: &[u8]) {
    let n = bytes.len().min(c.rec.bytes.len());
    c.rec.bytes[..n].copy_from_slice(&bytes[..n]);
    c.rec.blen = n as i32;
    c.op(operation, a, b);
    c.rec.blen = 0;
}

// ---- Dispatch to the classes ----

fn spawn_behaviour(e: &mut Entity, newly_added: bool, c: &mut Ctx) {
    if e.kind == kind::KITE {
        kite::spawn(e, newly_added, c);
    } else {
        critter::spawn(e, c);
    }
}

fn despawn_behaviour(_e: &mut Entity) {}

fn update_behaviour(e: &mut Entity, c: &mut Ctx) {
    if e.kind == kind::KITE {
        kite::update(e, false, c);
    } else {
        critter::update(e, c);
    }
}

fn net_send_behaviour(e: &Entity, full: bool, out: &mut Vec<u8>) {
    if e.kind == kind::KITE {
        kite::net_send(e, full, out);
    } else {
        critter::net_send(e, full, out);
    }
}

// ---- FFI ----

pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, r: *mut LeashedRecord) -> i32;

struct FfiHost(HostOp);

impl LeashedHost for FfiHost {
    fn op(&mut self, op: i32, a: i32, b: i32, r: &mut LeashedRecord) -> i32 {
        (self.0)(op, a, b, r as *mut LeashedRecord)
    }
}

fn store() -> &'static Mutex<LeashedStore> {
    static STORE: OnceLock<Mutex<LeashedStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(LeashedStore::new()))
}

fn with<R>(record: *mut LeashedRecord, host: Option<HostOp>, f: impl FnOnce(&mut LeashedStore, &mut Ctx) -> R) -> i32 {
    let (Some(host), false) = (host, record.is_null()) else { return 1 };
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: the host passes its own record for the duration of the call.
        let rec = unsafe { &mut *record };
        let mut h = FfiHost(host);
        let mut c = Ctx { host: &mut h, rec };
        f(&mut s, &mut c)
    }));
    if res.is_ok() { 0 } else { 2 }
}

/// The record's size, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_leashed_layout() -> i32 {
    std::mem::size_of::<LeashedRecord>() as i32
}

/// Bit `k` set when the class with registry type `k` is ported (the host stays managed unless every bit is set).
#[no_mangle]
pub extern "C" fn trs_leashed_classes() -> i64 {
    let mut mask = 0i64;
    for k in 1..=kind::LAST {
        if critter::ported(k) || kite::ported(k) {
            mask |= 1i64 << k;
        }
    }
    mask
}

#[no_mangle]
pub extern "C" fn trs_leashed_update(record: *mut LeashedRecord, host: Option<HostOp>) -> i32 {
    with(record, host, |s, c| s.update_entities(c))
}

#[no_mangle]
pub extern "C" fn trs_leashed_clear(keep_active_sections: i32, record: *mut LeashedRecord, host: Option<HostOp>) -> i32 {
    with(record, host, |s, c| s.clear(keep_active_sections != 0, c))
}

#[no_mangle]
pub extern "C" fn trs_leashed_section_activated(x: i32, y: i32, record: *mut LeashedRecord, host: Option<HostOp>) -> i32 {
    with(record, host, |s, c| s.activate_section((x, y), c))
}

#[no_mangle]
pub extern "C" fn trs_leashed_section_sync(x: i32, y: i32, to_client: i32, record: *mut LeashedRecord, host: Option<HostOp>) -> i32 {
    with(record, host, |s, c| s.sync_section((x, y), to_client, c))
}

/// `TELeashedEntityAnchor.RespawnLeashedEntity`.
#[no_mangle]
pub extern "C" fn trs_leashed_respawn(x: i32, y: i32, is_kite: i32, item_type: i32, record: *mut LeashedRecord, host: Option<HostOp>) -> i32 {
    with(record, host, |s, c| s.respawn_anchor((x as i16, y as i16), is_kite != 0, item_type, c))
}

/// `TELeashedEntityAnchor.DespawnLeashedEntity`.
#[no_mangle]
pub extern "C" fn trs_leashed_despawn(x: i32, y: i32) -> i32 {
    let r = std::panic::catch_unwind(|| {
        let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
        s.despawn_anchor((x as i16, y as i16));
    });
    if r.is_ok() { 0 } else { 2 }
}

/// Live entities: the count (diagnostics, the smoke test); -1 on a failure.
#[no_mangle]
pub extern "C" fn trs_leashed_count() -> i32 {
    std::panic::catch_unwind(|| store().lock().unwrap_or_else(|e| e.into_inner()).live().len() as i32).unwrap_or(-1)
}

/// Entity `index` in `ByWhoAmI` order: kind, who, anchor x, y, position x, y, active. 0 on success, 1 for a bad index.
#[no_mangle]
pub extern "C" fn trs_leashed_entity(index: i32, out: *mut f32) -> i32 {
    if out.is_null() || index < 0 {
        return 1;
    }
    let r = std::panic::catch_unwind(|| {
        let s = store().lock().unwrap_or_else(|e| e.into_inner());
        s.live().get(index as usize).map(|e| [e.kind as f32, e.who_am_i as f32, e.anchor.0 as f32, e.anchor.1 as f32, e.position.0, e.position.1, e.active as i32 as f32])
    });
    match r {
        Ok(Some(v)) => {
            // SAFETY: the host passes room for seven floats.
            unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, 7) };
            0
        }
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake host: scripted rand answers, the active-section answer, the sends recorded.
    #[derive(Default)]
    struct Fake {
        active: Vec<(i32, i32)>,
        sent: Vec<(i32, i32, i32, Vec<u8>)>,
        log: Vec<i32>,
        rands: Vec<i32>,
    }

    impl LeashedHost for Fake {
        fn op(&mut self, op: i32, a: i32, b: i32, r: &mut LeashedRecord) -> i32 {
            self.log.push(op);
            match op {
                op::IS_SECTION_ACTIVE => self.active.contains(&(a, b)) as i32,
                op::NET_BROADCAST_SECTION | op::NET_SEND_TO | op::NET_BROADCAST_ALL => {
                    self.sent.push((op, a, b, r.bytes[..r.blen as usize].to_vec()));
                    0
                }
                op::RAND_NEXT | op::RAND_RANGE | op::RAND_ANY => {
                    if self.rands.is_empty() { 0 } else { self.rands.remove(0) }
                }
                _ => 0,
            }
        }
    }

    fn rec() -> LeashedRecord {
        LeashedRecord { net_mode: 2, max_tiles_x: 4200, max_tiles_y: 1200, ..Default::default() }
    }

    fn walker() -> Entity {
        Entity::new(kind::WALKER)
    }

    #[test]
    fn half_conversion_matches_xna() {
        assert_eq!(half_from_f32(1.0), 0x3C00);
        assert_eq!(half_from_f32(-2.0), 0xC000);
        assert_eq!(half_from_f32(0.0), 0);
        assert_eq!(half_from_f32(65504.0), 0x7BFF);
        assert_eq!(half_from_f32(1.0e9), 0x7FFF);
        assert_eq!(half_from_f32(0.5), 0x3800);
        assert_eq!(half_from_f32(-0.0), 0x8000);
        let mut v = Vec::new();
        write_packed(&mut v, (1.0, -2.0));
        assert_eq!(v, 0xC000_3C00u32.to_le_bytes().to_vec());
    }

    #[test]
    fn seven_bit_ints_match_binarywriter() {
        let mut v = Vec::new();
        write_7bit(&mut v, 5);
        write_7bit(&mut v, 300);
        write_7bit(&mut v, 128);
        assert_eq!(v, vec![5, 0xAC, 0x02, 0x80, 0x01]);
    }

    #[test]
    fn who_am_i_takes_the_first_hole_and_the_tail_is_trimmed() {
        let mut s = LeashedStore::new();
        let mut h = Fake::default();
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        let a = s.add_new_entity(walker(), (10, 10), &mut c);
        let b = s.add_new_entity(walker(), (11, 10), &mut c);
        let d = s.add_new_entity(walker(), (12, 10), &mut c);
        assert_eq!((s.ents[a].who_am_i, s.ents[b].who_am_i, s.ents[d].who_am_i), (0, 1, 2));
        s.ents[a].active = false;
        s.remove(a, &mut c);
        let e = s.add_new_entity(walker(), (13, 10), &mut c);
        assert_eq!(s.ents[e].who_am_i, 0, "the hole at slot 0 is taken first");
        s.ents[d].active = false;
        s.remove(d, &mut c);
        assert_eq!(s.by_who.len(), 2, "the trailing null is trimmed");
        // The first add of each entity sent a full sync (kind 1) to its section; the remove sent kind 0 for slot 0.
        assert!(h.sent.iter().any(|x| x.0 == op::NET_BROADCAST_ALL && x.3 == vec![0, 0]));
        assert_eq!(h.sent[0].3[0], 1);
        assert_eq!((h.sent[0].1, h.sent[0].2), (0, 0));
    }

    #[test]
    fn a_full_sync_header_is_kind_slot_type_anchor() {
        let mut s = LeashedStore::new();
        let mut h = Fake::default();
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        s.add_new_entity(walker(), (450, -1), &mut c);
        let bytes = &h.sent[0].3;
        assert_eq!(&bytes[..3], &[1, 0, kind::WALKER as u8]);
        assert_eq!(&bytes[3..5], &450i16.to_le_bytes());
        assert_eq!(&bytes[5..7], &(-1i16).to_le_bytes());
        assert_eq!((h.sent[0].1, h.sent[0].2), (2, 0), "the section of anchor x 450 is 2");
    }

    #[test]
    fn sections_update_in_activation_order_and_inactive_entities_are_removed() {
        let mut s = LeashedStore::new();
        let mut h = Fake { active: vec![(0, 0), (1, 0)], ..Default::default() };
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        let a = s.add_new_entity(walker(), (250, 5), &mut c); // section (1, 0)
        let b = s.add_new_entity(walker(), (5, 5), &mut c); // section (0, 0)
        s.activate_section((1, 0), &mut c);
        s.activate_section((0, 0), &mut c);
        assert_eq!(s.active_section_coords(), vec![(1, 0), (0, 0)]);
        s.ents[b].active = false; // an anchor despawn
        s.update_entities(&mut c);
        assert_eq!(s.live().len(), 1, "the inactive entity was removed in the update");
        assert!(s.ents[a].active);
        // Section (0, 0) is not active any more: it is deactivated and leaves the list, the other stays.
        let mut h2 = Fake { active: vec![(1, 0)], ..Default::default() };
        let mut c2 = Ctx { host: &mut h2, rec: c.rec };
        s.update_entities(&mut c2);
        assert_eq!(s.active_section_coords(), vec![(1, 0)]);
    }

    #[test]
    fn a_section_compacts_when_half_its_slots_are_holes() {
        let mut s = LeashedStore::new();
        let mut h = Fake::default();
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        let ids: Vec<usize> = (0..4).map(|i| s.add_new_entity(walker(), (i, 0), &mut c)).collect();
        for &i in &ids[..2] {
            s.ents[i].active = false;
            s.remove(i, &mut c);
        }
        let sec = s.section_id((0, 0));
        assert_eq!(s.sections[sec].list.len(), 4);
        s.compact_if_necessary(sec);
        assert_eq!(s.sections[sec].list, vec![Some(ids[2]), Some(ids[3])]);
        assert_eq!((s.ents[ids[2]].section_slot, s.ents[ids[3]].section_slot), (0, 1));
        assert_eq!(s.sections[sec].empty_slots, 0);
    }

    #[test]
    fn the_stream_update_fires_every_1024_ticks_per_slot() {
        let mut s = LeashedStore::new();
        let mut h = Fake::default();
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        let a = s.add_new_entity(walker(), (1, 1), &mut c);
        c.rec.game_update_count = 1024;
        s.stream_net_updates(a, &mut c);
        c.rec.game_update_count = 1025;
        s.stream_net_updates(a, &mut c);
        let kinds: Vec<u8> = h.sent.iter().map(|x| x.3[0]).collect();
        assert_eq!(kinds, vec![1, 2], "the add's full sync, then one partial sync");
    }

    #[test]
    fn respawn_without_an_item_clears_the_anchor() {
        let mut s = LeashedStore::new();
        let mut h = Fake::default();
        let mut r = rec();
        let mut c = Ctx { host: &mut h, rec: &mut r };
        let a = s.add_new_entity(walker(), (3, 3), &mut c);
        s.anchors.insert((3, 3), a);
        s.respawn_anchor((3, 3), false, 0, &mut c);
        assert!(!s.ents[a].active);
        assert!(s.anchors.get(&(3, 3)).is_none());
    }
}
