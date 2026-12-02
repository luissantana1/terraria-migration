//! Mirror types of the world item physics for the C side (plans/59 ABI 38, part 1).
//!
//! `WorldItemC` is the `repr(C)` mirror of [`WorldItem`]; `PlayerPickupC` of [`PlayerPickupView`]; `EffectC` of
//! [`Effect`]. The resumable pump in `pump.rs` carries these in its state and host result. The synchronous vtable
//! export (`WorldEnvVtable`, `trs_world_item_update`) was retired with the pump (plans/59 D6): there is one production
//! route, the pump.
//!
//! Effects: each `Effect` is encoded as an [`EffectC`] (kind, four ints, three floats). `effect_from_c` is the exact
//! inverse; the tests check the round trip for every variant.

use super::stacking::is_air;
use super::world::{Effect, ItemTable, NetMessage, Presentation, RowPeek, Vec2, WorldError, WorldItem};
use super::world_owner::{PlayerPickupView, Rect};
use crate::item_record::ItemRecord;

/// `WorldError` codes (returned by `trs_world_item_update`): `-200 - k`, `k` the variant's position in the enum.
pub const ERR_WORLD_BASE: i32 = -200;

/// `repr(C)` mirror of [`WorldItem`]. Booleans are `i32` (0 or 1).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorldItemC {
    pub inner: ItemRecord,
    pub pos_x: f32,
    pub pos_y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub width: i32,
    pub height: i32,
    pub who_am_i: i32,
    pub wet: i32,
    pub wet_count: i32,
    pub lava_wet: i32,
    pub honey_wet: i32,
    pub shimmer_wet: i32,
    pub being_grabbed: i32,
    pub on_conveyor: i32,
    pub shimmered: i32,
    pub shimmer_time: f32,
    pub instanced: i32,
    pub time_since_item_spawned: i32,
    pub player_reserved_for: i32,
    pub time_since_reserved: i32,
    pub time_to_keep_reservation: i32,
    pub grab_delay_player: i32,
    pub grab_delay_time: i32,
    pub enemy_grab_delay_time: i32,
}

#[inline]
fn b(v: i32) -> bool {
    v != 0
}

#[inline]
fn bi(v: bool) -> i32 {
    v as i32
}

impl WorldItemC {
    pub fn from_item(w: &WorldItem) -> Self {
        WorldItemC {
            inner: w.inner,
            pos_x: w.position.x,
            pos_y: w.position.y,
            vel_x: w.velocity.x,
            vel_y: w.velocity.y,
            width: w.width,
            height: w.height,
            who_am_i: w.who_am_i,
            wet: bi(w.wet),
            wet_count: w.wet_count,
            lava_wet: bi(w.lava_wet),
            honey_wet: bi(w.honey_wet),
            shimmer_wet: bi(w.shimmer_wet),
            being_grabbed: bi(w.being_grabbed),
            on_conveyor: bi(w.on_conveyor),
            shimmered: bi(w.shimmered),
            shimmer_time: w.shimmer_time,
            instanced: bi(w.instanced),
            time_since_item_spawned: w.time_since_item_spawned,
            player_reserved_for: w.player_reserved_for,
            time_since_reserved: w.time_since_reserved,
            time_to_keep_reservation: w.time_to_keep_reservation,
            grab_delay_player: w.grab_delay_player,
            grab_delay_time: w.grab_delay_time,
            enemy_grab_delay_time: w.enemy_grab_delay_time,
        }
    }

    pub fn to_item(self) -> WorldItem {
        WorldItem {
            inner: self.inner,
            position: Vec2 { x: self.pos_x, y: self.pos_y },
            velocity: Vec2 { x: self.vel_x, y: self.vel_y },
            width: self.width,
            height: self.height,
            who_am_i: self.who_am_i,
            wet: b(self.wet),
            wet_count: self.wet_count,
            lava_wet: b(self.lava_wet),
            honey_wet: b(self.honey_wet),
            shimmer_wet: b(self.shimmer_wet),
            being_grabbed: b(self.being_grabbed),
            on_conveyor: b(self.on_conveyor),
            shimmered: b(self.shimmered),
            shimmer_time: self.shimmer_time,
            instanced: b(self.instanced),
            time_since_item_spawned: self.time_since_item_spawned,
            player_reserved_for: self.player_reserved_for,
            time_since_reserved: self.time_since_reserved,
            time_to_keep_reservation: self.time_to_keep_reservation,
            grab_delay_player: self.grab_delay_player,
            grab_delay_time: self.grab_delay_time,
            enemy_grab_delay_time: self.enemy_grab_delay_time,
        }
    }

    /// Writes `w` into this mirror in place (the managed bodies may change the item).
    pub fn store(&mut self, w: &WorldItem) {
        *self = WorldItemC::from_item(w);
    }
}

/// `repr(C)` mirror of [`PlayerPickupView`].
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlayerPickupC {
    pub active: i32,
    pub dead: i32,
    pub can_pull: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub width: i32,
    pub height: i32,
    pub mana_magnet: i32,
    pub life_magnet: i32,
    pub grab_range: i32,
    pub hitbox_x: i32,
    pub hitbox_y: i32,
    pub hitbox_w: i32,
    pub hitbox_h: i32,
}

impl PlayerPickupC {
    pub fn from_view(v: &PlayerPickupView) -> Self {
        PlayerPickupC {
            active: bi(v.active),
            dead: bi(v.dead),
            can_pull: bi(v.can_pull),
            pos_x: v.position.x,
            pos_y: v.position.y,
            width: v.width,
            height: v.height,
            mana_magnet: bi(v.mana_magnet),
            life_magnet: bi(v.life_magnet),
            grab_range: v.grab_range,
            hitbox_x: v.hitbox.x,
            hitbox_y: v.hitbox.y,
            hitbox_w: v.hitbox.w,
            hitbox_h: v.hitbox.h,
        }
    }

    pub fn to_view(self) -> PlayerPickupView {
        PlayerPickupView {
            active: b(self.active),
            dead: b(self.dead),
            can_pull: b(self.can_pull),
            position: Vec2 { x: self.pos_x, y: self.pos_y },
            width: self.width,
            height: self.height,
            mana_magnet: b(self.mana_magnet),
            life_magnet: b(self.life_magnet),
            grab_range: self.grab_range,
            hitbox: Rect { x: self.hitbox_x, y: self.hitbox_y, w: self.hitbox_w, h: self.hitbox_h },
        }
    }
}

/// `repr(C)` mirror of [`Effect`]: `kind` and the payload (`i` ints, `f` floats; each kind's use is in the table below).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectC {
    pub kind: i32,
    pub i: [i32; 4],
    pub f: [f32; 3],
}

pub const EFFECT_SYNC_ITEM: i32 = 1; // i0 who
pub const EFFECT_SLOT_FREED: i32 = 2; // i0 who
pub const EFFECT_TILE_SECTION_REQUEST: i32 = 3; // i0 x, i1 y
pub const EFFECT_OWNER_TO_SERVER: i32 = 4; // i0 who, i1 force_assign
pub const EFFECT_OWNER_TO_PLAYER: i32 = 5; // i0 who, i1 player
pub const EFFECT_RESERVE: i32 = 6; // i0 who, i1 time_to_keep
pub const EFFECT_SHIMMER_SPARKLE: i32 = 10;
pub const EFFECT_SHIMMER_LIGHT: i32 = 11; // f0 x, f1 y, f2 r
pub const EFFECT_WET_ENTER: i32 = 12; // i0 lava, i1 honey, i2 shimmer
pub const EFFECT_WET_EXIT: i32 = 13; // i0 lava, i1 honey, i2 shimmer
pub const EFFECT_DESPAWN_DAY_ITEM: i32 = 14;
pub const EFFECT_DESPAWN_FAIRY_ITEM: i32 = 15;
pub const EFFECT_DESPAWN_DD2: i32 = 16; // i0 count
pub const EFFECT_HEROIC_SET_SOUND: i32 = 17; // f0 x, f1 y
pub const EFFECT_SHIMMER_EFFECT: i32 = 18; // f0 x, f1 y
pub const EFFECT_SPAWN_SHIMMERED: i32 = 20; // f0 x, f1 y, i0 item_number, i1 item_type, i2 stack

pub fn effect_to_c(e: Effect) -> EffectC {
    let mut o = EffectC { kind: 0, i: [0; 4], f: [0.0; 3] };
    match e {
        Effect::Net(NetMessage::SyncItem { who }) => { o.kind = EFFECT_SYNC_ITEM; o.i[0] = who; }
        Effect::Net(NetMessage::SlotFreed { who }) => { o.kind = EFFECT_SLOT_FREED; o.i[0] = who; }
        Effect::Net(NetMessage::TileSectionRequest { x, y }) => { o.kind = EFFECT_TILE_SECTION_REQUEST; o.i[0] = x; o.i[1] = y; }
        Effect::Net(NetMessage::OwnerToServer { who, force_assign }) => { o.kind = EFFECT_OWNER_TO_SERVER; o.i[0] = who; o.i[1] = bi(force_assign); }
        Effect::Net(NetMessage::OwnerToPlayer { who, player }) => { o.kind = EFFECT_OWNER_TO_PLAYER; o.i[0] = who; o.i[1] = player; }
        Effect::Net(NetMessage::Reserve { who, time_to_keep }) => { o.kind = EFFECT_RESERVE; o.i[0] = who; o.i[1] = time_to_keep; }
        Effect::Presentation(Presentation::ShimmerSparkle) => o.kind = EFFECT_SHIMMER_SPARKLE,
        Effect::Presentation(Presentation::ShimmerLight { x, y, r }) => { o.kind = EFFECT_SHIMMER_LIGHT; o.f = [x, y, r]; }
        Effect::Presentation(Presentation::WetEnter { lava, honey, shimmer }) => { o.kind = EFFECT_WET_ENTER; o.i[..3].copy_from_slice(&[bi(lava), bi(honey), bi(shimmer)]); }
        Effect::Presentation(Presentation::WetExit { lava, honey, shimmer }) => { o.kind = EFFECT_WET_EXIT; o.i[..3].copy_from_slice(&[bi(lava), bi(honey), bi(shimmer)]); }
        Effect::Presentation(Presentation::DespawnDayItem) => o.kind = EFFECT_DESPAWN_DAY_ITEM,
        Effect::Presentation(Presentation::DespawnFairyItem) => o.kind = EFFECT_DESPAWN_FAIRY_ITEM,
        Effect::Presentation(Presentation::DespawnDd2 { count }) => { o.kind = EFFECT_DESPAWN_DD2; o.i[0] = count; }
        Effect::Presentation(Presentation::HeroicSetSound { x, y }) => { o.kind = EFFECT_HEROIC_SET_SOUND; o.f[0] = x; o.f[1] = y; }
        Effect::Presentation(Presentation::ShimmerEffect { x, y }) => { o.kind = EFFECT_SHIMMER_EFFECT; o.f[0] = x; o.f[1] = y; }
        Effect::SpawnShimmered { x, y, item_number, item_type, stack } => {
            o.kind = EFFECT_SPAWN_SHIMMERED;
            o.f[0] = x;
            o.f[1] = y;
            o.i[0] = item_number;
            o.i[1] = item_type;
            o.i[2] = stack;
        }
    }
    o
}

/// The inverse of [`effect_to_c`]. An unknown kind is `None` (the host sent an effect this build does not know).
pub fn effect_from_c(o: &EffectC) -> Option<Effect> {
    let i = o.i;
    let f = o.f;
    Some(match o.kind {
        EFFECT_SYNC_ITEM => Effect::Net(NetMessage::SyncItem { who: i[0] }),
        EFFECT_SLOT_FREED => Effect::Net(NetMessage::SlotFreed { who: i[0] }),
        EFFECT_TILE_SECTION_REQUEST => Effect::Net(NetMessage::TileSectionRequest { x: i[0], y: i[1] }),
        EFFECT_OWNER_TO_SERVER => Effect::Net(NetMessage::OwnerToServer { who: i[0], force_assign: b(i[1]) }),
        EFFECT_OWNER_TO_PLAYER => Effect::Net(NetMessage::OwnerToPlayer { who: i[0], player: i[1] }),
        EFFECT_RESERVE => Effect::Net(NetMessage::Reserve { who: i[0], time_to_keep: i[1] }),
        EFFECT_SHIMMER_SPARKLE => Effect::Presentation(Presentation::ShimmerSparkle),
        EFFECT_SHIMMER_LIGHT => Effect::Presentation(Presentation::ShimmerLight { x: f[0], y: f[1], r: f[2] }),
        EFFECT_WET_ENTER => Effect::Presentation(Presentation::WetEnter { lava: b(i[0]), honey: b(i[1]), shimmer: b(i[2]) }),
        EFFECT_WET_EXIT => Effect::Presentation(Presentation::WetExit { lava: b(i[0]), honey: b(i[1]), shimmer: b(i[2]) }),
        EFFECT_DESPAWN_DAY_ITEM => Effect::Presentation(Presentation::DespawnDayItem),
        EFFECT_DESPAWN_FAIRY_ITEM => Effect::Presentation(Presentation::DespawnFairyItem),
        EFFECT_DESPAWN_DD2 => Effect::Presentation(Presentation::DespawnDd2 { count: i[0] }),
        EFFECT_HEROIC_SET_SOUND => Effect::Presentation(Presentation::HeroicSetSound { x: f[0], y: f[1] }),
        EFFECT_SHIMMER_EFFECT => Effect::Presentation(Presentation::ShimmerEffect { x: f[0], y: f[1] }),
        EFFECT_SPAWN_SHIMMERED => Effect::SpawnShimmered { x: f[0], y: f[1], item_number: i[0], item_type: i[1], stack: i[2] },
        _ => return None,
    })
}

/// Per-tick session inputs of the world item physics (plans/59 ABI 38, 1b), packed once per tick and shared by every item
/// entry of that tick. These are the scalar reads of [`super::world::WorldEnv`]; they change only between ticks.
///
/// Tile reads are not in this struct: they are per cell and per position, so they are answered from the native tile grid
/// (the grid the player and NPC reads use), never copied per tick. `max_tiles_x`/`max_tiles_y` bound those reads.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemWorldInput {
    /// `Main.netMode`.
    pub net_mode: i32,
    /// `Main.myPlayer`.
    pub my_player: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    /// `Main.GameUpdateCount`.
    pub game_update_count: i32,
    /// `Main.dayRate`.
    pub day_rate: i32,
    /// `Main.LocalPlayer.SpawnX`, `SpawnY` (`WorldEnv::local_spawn`).
    pub local_spawn_x: i32,
    pub local_spawn_y: i32,
    /// `Main.spawnTileX`, `spawnTileY` (`WorldEnv::world_spawn`).
    pub world_spawn_x: i32,
    pub world_spawn_y: i32,
    /// `Main.maxRaining`.
    pub max_raining: f32,
    /// `ITEM_WORLD_*` bits.
    pub flags: u64,
    pub reserved: [i32; 4],
    /// `Main.worldSurface` (a double in pristine): the surface row the atmospherics test reads (non-remix worlds).
    pub world_surface_y: f64,
    /// `Main.rockLayer` (a double): the remix atmospherics test's row (plans/59 ABI 38, step 3.4b).
    pub rock_layer: f64,
}

pub const ITEM_WORLD_DAY_TIME: u64 = 1 << 0; // Main.dayTime
pub const ITEM_WORLD_EXPERT: u64 = 1 << 1; // Main.expertMode
pub const ITEM_WORLD_REMIX: u64 = 1 << 2; // Main.remixWorld
pub const ITEM_WORLD_WORLD_SURFACE: u64 = 1 << 3; // Main.isThereAWorldSurface
pub const ITEM_WORLD_RAINING: u64 = 1 << 4; // Main.raining
pub const ITEM_WORLD_DD2_ONGOING: u64 = 1 << 5; // DD2Event.Ongoing

impl ItemWorldInput {
    pub fn has(&self, bit: u64) -> bool {
        self.flags & bit != 0
    }
}

/// The host's packed item table (`Main.item` as `WorldItemC` rows) seen as the physics' [`ItemTable`]: a row is converted
/// only when the physics reads it, and written in place when it writes. The host restores the rows from its pre-tick
/// copy when a step fails, and writes back the dirty rows the state reports.
pub struct ItemRowView<'a> {
    rows: &'a mut [WorldItemC],
}

impl<'a> ItemRowView<'a> {
    pub fn new(rows: &'a mut [WorldItemC]) -> Self {
        ItemRowView { rows }
    }
}

impl ItemTable for ItemRowView<'_> {
    fn rows(&self) -> usize {
        self.rows.len()
    }
    fn peek(&self, i: usize) -> RowPeek {
        let r = &self.rows[i];
        RowPeek { active: r.inner.type_ != 0, air: is_air(r.inner.type_, r.inner.stack), shimmered: b(r.shimmered) }
    }
    fn get(&self, i: usize) -> WorldItem {
        self.rows[i].to_item()
    }
    fn set(&mut self, i: usize, item: WorldItem) {
        self.rows[i].store(&item);
    }
}

/// The `WorldError` code: `ERR_WORLD_BASE - k`, `k` the variant's position in the enum (`world.rs`).
pub fn world_error_code(e: WorldError) -> i32 {
    ERR_WORLD_BASE
        - match e {
            WorldError::SlotLockOffServer => 0,
            WorldError::InstancedOnServer => 1,
            WorldError::FindOwnerSinglePlayer => 2,
            WorldError::ReserveOffServer => 3,
            WorldError::ReserveRejected => 4,
            WorldError::SpawnReserveWithoutLocalPlayer => 5,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_encoding_round_trips_every_variant() {
        let all = [
            Effect::Net(NetMessage::SyncItem { who: 3 }),
            Effect::Net(NetMessage::SlotFreed { who: 4 }),
            Effect::Net(NetMessage::TileSectionRequest { x: 5, y: 6 }),
            Effect::Net(NetMessage::OwnerToServer { who: 7, force_assign: true }),
            Effect::Net(NetMessage::OwnerToPlayer { who: 8, player: 2 }),
            Effect::Net(NetMessage::Reserve { who: 9, time_to_keep: 600 }),
            Effect::Presentation(Presentation::ShimmerSparkle),
            Effect::Presentation(Presentation::ShimmerLight { x: 1.5, y: -2.25, r: 0.5 }),
            Effect::Presentation(Presentation::WetEnter { lava: true, honey: false, shimmer: true }),
            Effect::Presentation(Presentation::WetExit { lava: false, honey: true, shimmer: false }),
            Effect::Presentation(Presentation::DespawnDayItem),
            Effect::Presentation(Presentation::DespawnFairyItem),
            Effect::Presentation(Presentation::DespawnDd2 { count: 20 }),
            Effect::Presentation(Presentation::HeroicSetSound { x: 10.0, y: 11.0 }),
            Effect::Presentation(Presentation::ShimmerEffect { x: 12.0, y: 13.0 }),
            Effect::SpawnShimmered { x: 1.0, y: 2.0, item_number: 3, item_type: 4, stack: 5 },
        ];
        for e in all {
            assert_eq!(effect_from_c(&effect_to_c(e)), Some(e), "{e:?}");
        }
        assert_eq!(effect_from_c(&EffectC { kind: 999, i: [0; 4], f: [0.0; 3] }), None);
    }

    #[test]
    fn world_item_mirror_round_trips() {
        let mut w = WorldItem::default();
        w.position = Vec2 { x: 1.25, y: -3.5 };
        w.velocity = Vec2 { x: 0.5, y: 7.0 };
        w.wet = true;
        w.shimmer_time = 0.75;
        w.grab_delay_player = 9;
        assert_eq!(WorldItemC::from_item(&w).to_item(), w);
    }

    #[test]
    fn view_mirror_round_trips() {
        let v = PlayerPickupView {
            active: true,
            dead: false,
            can_pull: true,
            position: Vec2 { x: 4.0, y: 5.0 },
            width: 20,
            height: 42,
            mana_magnet: false,
            life_magnet: true,
            grab_range: 250,
            hitbox: Rect { x: 1, y: 2, w: 3, h: 4 },
        };
        assert_eq!(PlayerPickupC::from_view(&v).to_view(), v);
    }

    #[test]
    fn world_error_codes_are_distinct_and_negative() {
        let errs = [
            WorldError::SlotLockOffServer,
            WorldError::InstancedOnServer,
            WorldError::FindOwnerSinglePlayer,
            WorldError::ReserveOffServer,
            WorldError::ReserveRejected,
            WorldError::SpawnReserveWithoutLocalPlayer,
        ];
        let codes: Vec<i32> = errs.iter().map(|e| world_error_code(*e)).collect();
        for (k, c) in codes.iter().enumerate() {
            assert!(*c < ERR_WORLD_BASE + 1);
            assert!(!codes[..k].contains(c));
        }
    }
}
