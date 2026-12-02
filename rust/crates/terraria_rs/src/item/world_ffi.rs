//! C-ABI bridge for the world item physics (plans/59 ABI 38, part 1: the production `WorldEnv` route).
//!
//! The physics (`world.rs`, `world_owner.rs`, `world_shimmer.rs`, `world_voodoo.rs`) is synchronous over the env traits.
//! The production env is a table of C function pointers (`WorldEnvVtable`) that the C# host fills from the managed
//! state (`Main.tile`, `Main.rand`, `Main.npc`, the presentation sites). Each method of `WorldEnv`, `ItemLookups` and
//! `NpcStrikeEnv` has one slot; a value that is a Rust struct crosses as a `repr(C)` mirror (`WorldItemC`,
//! `PlayerPickupC`, `EffectC`). Out-parameters are written by the host; a missing host answer is the host's error (the
//! bridge throws), never a default.
//!
//! `trs_world_item_update` runs `update_item` for slot `i` of `Main.item` (the array is passed whole, the item at `i` is
//! taken out for the call, as `world.rs` documents) and writes the array and the slot lock back.
//!
//! Effects: each `Effect` is encoded as an [`EffectC`] (kind, four ints, three floats). `effect_from_c` is the exact
//! inverse; the tests check the round trip for every variant.

use std::ffi::c_void;

use super::stacking::ItemLookups;
use super::world::{Effect, NetMessage, Presentation, Vec2, WorldEnv, WorldError, WorldItem};
use super::world_owner::{PlayerPickupView, Rect};
use super::world_voodoo::NpcStrikeEnv;
use crate::item_record::ItemRecord;

/// `WorldError` codes (returned by `trs_world_item_update`): `-200 - k`, `k` the variant's position in the enum.
pub const ERR_WORLD_BASE: i32 = -200;
pub const ERR_ENV_NULL: i32 = -201;
pub const ERR_ENV_INDEX: i32 = -202;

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

/// The host's function table. Every function takes `user` first (the host's handle). Bools are `i32` 0 or 1. Out
/// parameters are caller-allocated arrays (`*mut f32` of the stated length). The host must not unwind across these.
#[repr(C)]
pub struct WorldEnvVtable {
    pub user: *mut c_void,
    // Session.
    pub net_mode: unsafe extern "C" fn(*mut c_void) -> i32,
    pub my_player: unsafe extern "C" fn(*mut c_void) -> i32,
    pub expert_mode: unsafe extern "C" fn(*mut c_void) -> i32,
    pub game_update_count: unsafe extern "C" fn(*mut c_void) -> i32,
    pub day_time: unsafe extern "C" fn(*mut c_void) -> i32,
    pub remix_world: unsafe extern "C" fn(*mut c_void) -> i32,
    pub world_surface: unsafe extern "C" fn(*mut c_void) -> i32,
    pub raining: unsafe extern "C" fn(*mut c_void) -> i32,
    pub max_raining: unsafe extern "C" fn(*mut c_void) -> f32,
    pub day_rate: unsafe extern "C" fn(*mut c_void) -> i32,
    pub dd2_ongoing: unsafe extern "C" fn(*mut c_void) -> i32,
    /// `out[0]` x, `out[1]` y (two ints).
    pub local_spawn: unsafe extern "C" fn(*mut c_void, *mut i32),
    pub world_spawn: unsafe extern "C" fn(*mut c_void, *mut i32),
    // Random numbers.
    pub rand: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub rand_range: unsafe extern "C" fn(*mut c_void, i32, i32) -> i32,
    pub rand_float: unsafe extern "C" fn(*mut c_void) -> f32,
    // Tiles.
    pub in_world: unsafe extern "C" fn(*mut c_void, i32, i32, i32) -> i32,
    pub tile_loaded: unsafe extern "C" fn(*mut c_void, i32, i32) -> i32,
    pub tile_liquid: unsafe extern "C" fn(*mut c_void, i32, i32) -> i32,
    pub tile_shimmer: unsafe extern "C" fn(*mut c_void, i32, i32) -> i32,
    pub wall_allows_wind: unsafe extern "C" fn(*mut c_void, i32, i32) -> i32,
    pub surface_for_atmospherics: unsafe extern "C" fn(*mut c_void, i32, i32) -> i32,
    /// `Collision.LavaCollision(position, width, height)`.
    pub lava_collision: unsafe extern "C" fn(*mut c_void, f32, f32, i32, i32) -> i32,
    /// Bit 0 wet, bit 1 honey, bit 2 shimmer.
    pub wet_collision: unsafe extern "C" fn(*mut c_void, f32, f32, i32, i32) -> i32,
    /// `out[0..2]` the velocity after the belt (in and out). Returns 1 when on a belt.
    pub conveyor_belt: unsafe extern "C" fn(*mut c_void, f32, f32, i32, i32, *mut f32) -> i32,
    /// `(px, py, vx, vy, w, h, out)`: `out[0..2]` the resulting velocity.
    pub tile_collision: unsafe extern "C" fn(*mut c_void, f32, f32, f32, f32, i32, i32, *mut f32),
    /// `(px, py, vx, vy, w, h, gravity, out)`: `out[0..4]` = x, y, vx, vy.
    pub slope_collision: unsafe extern "C" fn(*mut c_void, f32, f32, f32, f32, i32, i32, f32, *mut f32),
    // Item and player lookups.
    pub can_shimmer: unsafe extern "C" fn(*mut c_void, *const ItemRecord) -> i32,
    pub set_defaults: unsafe extern "C" fn(*mut c_void, *mut ItemRecord, i32),
    pub closest_player: unsafe extern "C" fn(*mut c_void, f32, f32, i32, i32) -> i32,
    pub player_zone_desert: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    // Effects and managed bodies.
    pub effect: unsafe extern "C" fn(*mut c_void, *const EffectC),
    pub monster_pickups_special: unsafe extern "C" fn(*mut c_void, *mut WorldItemC),
    pub monster_pickups_money: unsafe extern "C" fn(*mut c_void, *mut WorldItemC),
    pub get_shimmered: unsafe extern "C" fn(*mut c_void, *mut WorldItemC),
    pub visual_effects: unsafe extern "C" fn(*mut c_void, *const WorldItemC),
    pub player_pickup: unsafe extern "C" fn(*mut c_void, i32, *const WorldItemC, *mut PlayerPickupC),
    pub player_active: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub hopper_in_range: unsafe extern "C" fn(*mut c_void, *const WorldItemC) -> i32,
    pub pending_transfer_involving: unsafe extern "C" fn(*mut c_void, *const WorldItemC) -> i32,
    // ItemLookups.
    pub proj_hook: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub vanity_pet: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub light_pet: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    // NpcStrikeEnv.
    pub max_npcs: unsafe extern "C" fn(*mut c_void) -> i32,
    pub npc_active: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub npc_type: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub npc_direction: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub npc_is_town_like: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub npc_valid_for_kill_credit: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub register_kill: unsafe extern "C" fn(*mut c_void, i32),
    pub strike_npc_no_interaction: unsafe extern "C" fn(*mut c_void, i32, i32, f32, i32),
    pub spawn_wof: unsafe extern "C" fn(*mut c_void, f32, f32),
}

/// `WorldEnv` over a host table. The table's pointers are the host's; this type holds them for one call only.
pub struct VtableWorldEnv<'a> {
    pub vt: &'a WorldEnvVtable,
}

impl<'a> VtableWorldEnv<'a> {
    #[inline]
    fn u(&self) -> *mut c_void {
        self.vt.user
    }
}

impl ItemLookups for VtableWorldEnv<'_> {
    fn proj_hook(&self, id: i32) -> bool {
        unsafe { (self.vt.proj_hook)(self.u(), id) != 0 }
    }
    fn vanity_pet(&self, buff: i32) -> bool {
        unsafe { (self.vt.vanity_pet)(self.u(), buff) != 0 }
    }
    fn light_pet(&self, buff: i32) -> bool {
        unsafe { (self.vt.light_pet)(self.u(), buff) != 0 }
    }
}

impl NpcStrikeEnv for VtableWorldEnv<'_> {
    fn max_npcs(&self) -> i32 {
        unsafe { (self.vt.max_npcs)(self.u()) }
    }
    fn npc_active(&self, index: i32) -> bool {
        unsafe { (self.vt.npc_active)(self.u(), index) != 0 }
    }
    fn npc_type(&self, index: i32) -> i32 {
        unsafe { (self.vt.npc_type)(self.u(), index) }
    }
    fn npc_direction(&self, index: i32) -> i32 {
        unsafe { (self.vt.npc_direction)(self.u(), index) }
    }
    fn npc_is_town_like(&self, index: i32) -> bool {
        unsafe { (self.vt.npc_is_town_like)(self.u(), index) != 0 }
    }
    fn npc_valid_for_kill_credit(&self, index: i32) -> bool {
        unsafe { (self.vt.npc_valid_for_kill_credit)(self.u(), index) != 0 }
    }
    fn register_kill(&mut self, index: i32) {
        unsafe { (self.vt.register_kill)(self.u(), index) }
    }
    fn strike_npc_no_interaction(&mut self, index: i32, damage: i32, knockback: f32, hit_direction: i32) {
        unsafe { (self.vt.strike_npc_no_interaction)(self.u(), index, damage, knockback, hit_direction) }
    }
    fn spawn_wof(&mut self, x: f32, y: f32) {
        unsafe { (self.vt.spawn_wof)(self.u(), x, y) }
    }
}

impl WorldEnv for VtableWorldEnv<'_> {
    fn net_mode(&self) -> i32 {
        unsafe { (self.vt.net_mode)(self.u()) }
    }
    fn my_player(&self) -> i32 {
        unsafe { (self.vt.my_player)(self.u()) }
    }
    fn expert_mode(&self) -> bool {
        unsafe { (self.vt.expert_mode)(self.u()) != 0 }
    }
    fn game_update_count(&self) -> i32 {
        unsafe { (self.vt.game_update_count)(self.u()) }
    }
    fn day_time(&self) -> bool {
        unsafe { (self.vt.day_time)(self.u()) != 0 }
    }
    fn remix_world(&self) -> bool {
        unsafe { (self.vt.remix_world)(self.u()) != 0 }
    }
    fn world_surface(&self) -> bool {
        unsafe { (self.vt.world_surface)(self.u()) != 0 }
    }
    fn raining(&self) -> bool {
        unsafe { (self.vt.raining)(self.u()) != 0 }
    }
    fn max_raining(&self) -> f32 {
        unsafe { (self.vt.max_raining)(self.u()) }
    }
    fn day_rate(&self) -> i32 {
        unsafe { (self.vt.day_rate)(self.u()) }
    }
    fn dd2_ongoing(&self) -> bool {
        unsafe { (self.vt.dd2_ongoing)(self.u()) != 0 }
    }
    fn local_spawn(&self) -> (i32, i32) {
        let mut o = [0i32; 2];
        unsafe { (self.vt.local_spawn)(self.u(), o.as_mut_ptr()) };
        (o[0], o[1])
    }
    fn world_spawn(&self) -> (i32, i32) {
        let mut o = [0i32; 2];
        unsafe { (self.vt.world_spawn)(self.u(), o.as_mut_ptr()) };
        (o[0], o[1])
    }
    fn rand(&mut self, max: i32) -> i32 {
        unsafe { (self.vt.rand)(self.u(), max) }
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        unsafe { (self.vt.rand_range)(self.u(), min, max) }
    }
    fn rand_float(&mut self) -> f32 {
        unsafe { (self.vt.rand_float)(self.u()) }
    }
    fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool {
        unsafe { (self.vt.in_world)(self.u(), x, y, fluff) != 0 }
    }
    fn tile_loaded(&self, x: i32, y: i32) -> bool {
        unsafe { (self.vt.tile_loaded)(self.u(), x, y) != 0 }
    }
    fn tile_liquid(&self, x: i32, y: i32) -> i32 {
        unsafe { (self.vt.tile_liquid)(self.u(), x, y) }
    }
    fn tile_shimmer(&self, x: i32, y: i32) -> bool {
        unsafe { (self.vt.tile_shimmer)(self.u(), x, y) != 0 }
    }
    fn wall_allows_wind(&self, x: i32, y: i32) -> bool {
        unsafe { (self.vt.wall_allows_wind)(self.u(), x, y) != 0 }
    }
    fn surface_for_atmospherics(&self, x: i32, y: i32) -> bool {
        unsafe { (self.vt.surface_for_atmospherics)(self.u(), x, y) != 0 }
    }
    fn lava_collision(&self, position: Vec2, width: i32, height: i32) -> bool {
        unsafe { (self.vt.lava_collision)(self.u(), position.x, position.y, width, height) != 0 }
    }
    fn wet_collision(&self, position: Vec2, width: i32, height: i32) -> (bool, bool, bool) {
        let m = unsafe { (self.vt.wet_collision)(self.u(), position.x, position.y, width, height) };
        (m & 1 != 0, m & 2 != 0, m & 4 != 0)
    }
    fn conveyor_belt(&self, position: Vec2, width: i32, height: i32, velocity: &mut Vec2) -> bool {
        let mut v = [velocity.x, velocity.y];
        let on = unsafe { (self.vt.conveyor_belt)(self.u(), position.x, position.y, width, height, v.as_mut_ptr()) };
        *velocity = Vec2 { x: v[0], y: v[1] };
        on != 0
    }
    fn tile_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32) -> Vec2 {
        let mut o = [0f32; 2];
        unsafe { (self.vt.tile_collision)(self.u(), position.x, position.y, velocity.x, velocity.y, width, height, o.as_mut_ptr()) };
        Vec2 { x: o[0], y: o[1] }
    }
    fn slope_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, gravity: f32) -> [f32; 4] {
        let mut o = [0f32; 4];
        unsafe { (self.vt.slope_collision)(self.u(), position.x, position.y, velocity.x, velocity.y, width, height, gravity, o.as_mut_ptr()) };
        o
    }
    fn can_shimmer(&self, record: &ItemRecord) -> bool {
        unsafe { (self.vt.can_shimmer)(self.u(), record as *const ItemRecord) != 0 }
    }
    fn set_defaults(&mut self, record: &mut ItemRecord, item_type: i32) {
        unsafe { (self.vt.set_defaults)(self.u(), record as *mut ItemRecord, item_type) }
    }
    fn closest_player(&self, position: Vec2, width: i32, height: i32) -> i32 {
        unsafe { (self.vt.closest_player)(self.u(), position.x, position.y, width, height) }
    }
    fn player_zone_desert(&self, player: i32) -> bool {
        unsafe { (self.vt.player_zone_desert)(self.u(), player) != 0 }
    }
    fn effect(&mut self, effect: Effect) {
        let c = effect_to_c(effect);
        unsafe { (self.vt.effect)(self.u(), &c as *const EffectC) }
    }
    fn monster_pickups_special(&mut self, item: &mut WorldItem) {
        let mut c = WorldItemC::from_item(item);
        unsafe { (self.vt.monster_pickups_special)(self.u(), &mut c as *mut WorldItemC) };
        *item = c.to_item();
    }
    fn monster_pickups_money(&mut self, item: &mut WorldItem) {
        let mut c = WorldItemC::from_item(item);
        unsafe { (self.vt.monster_pickups_money)(self.u(), &mut c as *mut WorldItemC) };
        *item = c.to_item();
    }
    fn get_shimmered(&mut self, item: &mut WorldItem) {
        let mut c = WorldItemC::from_item(item);
        unsafe { (self.vt.get_shimmered)(self.u(), &mut c as *mut WorldItemC) };
        *item = c.to_item();
    }
    fn visual_effects(&mut self, item: &WorldItem) {
        let c = WorldItemC::from_item(item);
        unsafe { (self.vt.visual_effects)(self.u(), &c as *const WorldItemC) }
    }
    fn player_pickup(&self, player: i32, item: &WorldItem) -> PlayerPickupView {
        let c = WorldItemC::from_item(item);
        let mut out = PlayerPickupC::from_view(&PlayerPickupView::default());
        unsafe { (self.vt.player_pickup)(self.u(), player, &c as *const WorldItemC, &mut out as *mut PlayerPickupC) };
        out.to_view()
    }
    fn player_active(&self, player: i32) -> bool {
        unsafe { (self.vt.player_active)(self.u(), player) != 0 }
    }
    fn hopper_in_range(&self, item: &WorldItem) -> bool {
        let c = WorldItemC::from_item(item);
        unsafe { (self.vt.hopper_in_range)(self.u(), &c as *const WorldItemC) != 0 }
    }
    fn pending_transfer_involving(&self, item: &WorldItem) -> bool {
        let c = WorldItemC::from_item(item);
        unsafe { (self.vt.pending_transfer_involving)(self.u(), &c as *const WorldItemC) != 0 }
    }
}

/// `trs_world_item_update(vt, items, count, i, slot_lock)`: `WorldItem.UpdateItem(i)` over `Main.item` (`items`, `count`
/// slots, the mirror array). The item at `i` is taken out for the call; the array and `*slot_lock`
/// (`Main.timeItemSlotCannotBeReusedFor[i]`) are written back. Returns 0, or `world_error_code` of the physics' error.
#[no_mangle]
pub extern "C" fn trs_world_item_update(vt: *const WorldEnvVtable, items: *mut WorldItemC, count: i32, i: i32, slot_lock: *mut i32) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if vt.is_null() || items.is_null() || slot_lock.is_null() {
            return ERR_ENV_NULL;
        }
        if count <= 0 || i < 0 || i >= count {
            return ERR_ENV_INDEX;
        }
        let n = count as usize;
        let mirror = unsafe { std::slice::from_raw_parts_mut(items, n) };
        let mut all: Vec<WorldItem> = mirror.iter().map(|c| c.to_item()).collect();
        let mut me = std::mem::take(&mut all[i as usize]);
        let mut lock = unsafe { *slot_lock };
        let env_vt = unsafe { &*vt };
        let mut env = VtableWorldEnv { vt: env_vt };
        let r = super::world::update_item(&mut env, &mut me, &mut all, i, &mut lock);
        all[i as usize] = me;
        for (c, w) in mirror.iter_mut().zip(all.iter()) {
            c.store(w);
        }
        unsafe { *slot_lock = lock };
        match r {
            Ok(()) => 0,
            Err(e) => world_error_code(e),
        }
    }))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::item::world::tests::FakeEnv;
    use crate::item::world::NET_SERVER;

    // Forwarders: each vtable slot of a `WorldEnv` type `E`, through the trait. A test builds the table over a `FakeEnv`
    // and runs the same physics both ways (direct, and through the C-ABI table).
    unsafe fn e<'a, T>(u: *mut c_void) -> &'a mut T {
        &mut *(u as *mut T)
    }

    macro_rules! fwd {
        ($name:ident, $t:ty, ($($arg:ident : $ty:ty),*) -> $ret:ty, |$s:ident| $body:expr) => {
            unsafe extern "C" fn $name(u: *mut c_void $(, $arg: $ty)*) -> $ret {
                let $s: &mut $t = e(u);
                $body
            }
        };
    }

    fwd!(f_net_mode, FakeEnv, () -> i32, |s| WorldEnv::net_mode(s));
    fwd!(f_my_player, FakeEnv, () -> i32, |s| WorldEnv::my_player(s));
    fwd!(f_expert, FakeEnv, () -> i32, |s| WorldEnv::expert_mode(s) as i32);
    fwd!(f_updates, FakeEnv, () -> i32, |s| WorldEnv::game_update_count(s));
    fwd!(f_day, FakeEnv, () -> i32, |s| WorldEnv::day_time(s) as i32);
    fwd!(f_remix, FakeEnv, () -> i32, |s| WorldEnv::remix_world(s) as i32);
    fwd!(f_surface, FakeEnv, () -> i32, |s| WorldEnv::world_surface(s) as i32);
    fwd!(f_raining, FakeEnv, () -> i32, |s| WorldEnv::raining(s) as i32);
    fwd!(f_max_raining, FakeEnv, () -> f32, |s| WorldEnv::max_raining(s));
    fwd!(f_day_rate, FakeEnv, () -> i32, |s| WorldEnv::day_rate(s));
    fwd!(f_dd2, FakeEnv, () -> i32, |s| WorldEnv::dd2_ongoing(s) as i32);
    unsafe extern "C" fn f_local_spawn(u: *mut c_void, o: *mut i32) {
        let (x, y) = WorldEnv::local_spawn(e::<FakeEnv>(u));
        *o = x;
        *o.add(1) = y;
    }
    unsafe extern "C" fn f_world_spawn(u: *mut c_void, o: *mut i32) {
        let (x, y) = WorldEnv::world_spawn(e::<FakeEnv>(u));
        *o = x;
        *o.add(1) = y;
    }
    fwd!(f_rand, FakeEnv, (m: i32) -> i32, |s| WorldEnv::rand(s, m));
    fwd!(f_rand_range, FakeEnv, (a: i32, b2: i32) -> i32, |s| WorldEnv::rand_range(s, a, b2));
    fwd!(f_rand_float, FakeEnv, () -> f32, |s| WorldEnv::rand_float(s));
    fwd!(f_in_world, FakeEnv, (x: i32, y: i32, f: i32) -> i32, |s| WorldEnv::in_world(s, x, y, f) as i32);
    fwd!(f_tile_loaded, FakeEnv, (x: i32, y: i32) -> i32, |s| WorldEnv::tile_loaded(s, x, y) as i32);
    fwd!(f_tile_liquid, FakeEnv, (x: i32, y: i32) -> i32, |s| WorldEnv::tile_liquid(s, x, y));
    fwd!(f_tile_shimmer, FakeEnv, (x: i32, y: i32) -> i32, |s| WorldEnv::tile_shimmer(s, x, y) as i32);
    fwd!(f_wind, FakeEnv, (x: i32, y: i32) -> i32, |s| WorldEnv::wall_allows_wind(s, x, y) as i32);
    fwd!(f_atmo, FakeEnv, (x: i32, y: i32) -> i32, |s| WorldEnv::surface_for_atmospherics(s, x, y) as i32);
    fwd!(f_lava, FakeEnv, (x: f32, y: f32, w: i32, h: i32) -> i32, |s| WorldEnv::lava_collision(s, Vec2 { x, y }, w, h) as i32);
    fwd!(f_wet, FakeEnv, (x: f32, y: f32, w: i32, h: i32) -> i32, |s| {
        let (a, b2, c) = WorldEnv::wet_collision(s, Vec2 { x, y }, w, h);
        (a as i32) | ((b2 as i32) << 1) | ((c as i32) << 2)
    });
    unsafe extern "C" fn f_conveyor(u: *mut c_void, x: f32, y: f32, w: i32, h: i32, v: *mut f32) -> i32 {
        let s = e::<FakeEnv>(u);
        let mut vel = Vec2 { x: *v, y: *v.add(1) };
        let on = WorldEnv::conveyor_belt(s, Vec2 { x, y }, w, h, &mut vel);
        *v = vel.x;
        *v.add(1) = vel.y;
        on as i32
    }
    unsafe extern "C" fn f_tile_coll(u: *mut c_void, x: f32, y: f32, vx: f32, vy: f32, w: i32, h: i32, o: *mut f32) {
        let r = WorldEnv::tile_collision(e::<FakeEnv>(u), Vec2 { x, y }, Vec2 { x: vx, y: vy }, w, h);
        *o = r.x;
        *o.add(1) = r.y;
    }
    unsafe extern "C" fn f_slope(u: *mut c_void, x: f32, y: f32, vx: f32, vy: f32, w: i32, h: i32, g: f32, o: *mut f32) {
        let r = WorldEnv::slope_collision(e::<FakeEnv>(u), Vec2 { x, y }, Vec2 { x: vx, y: vy }, w, h, g);
        for (k, v) in r.iter().enumerate() {
            *o.add(k) = *v;
        }
    }
    unsafe extern "C" fn f_can_shimmer(u: *mut c_void, r: *const ItemRecord) -> i32 {
        WorldEnv::can_shimmer(e::<FakeEnv>(u), &*r) as i32
    }
    unsafe extern "C" fn f_set_defaults(u: *mut c_void, r: *mut ItemRecord, t: i32) {
        WorldEnv::set_defaults(e::<FakeEnv>(u), &mut *r, t)
    }
    fwd!(f_closest, FakeEnv, (x: f32, y: f32, w: i32, h: i32) -> i32, |s| WorldEnv::closest_player(s, Vec2 { x, y }, w, h));
    fwd!(f_desert, FakeEnv, (p: i32) -> i32, |s| WorldEnv::player_zone_desert(s, p) as i32);
    unsafe extern "C" fn f_effect(u: *mut c_void, c: *const EffectC) {
        let eff = effect_from_c(&*c).expect("known effect kind");
        WorldEnv::effect(e::<FakeEnv>(u), eff)
    }
    unsafe extern "C" fn f_special(u: *mut c_void, c: *mut WorldItemC) {
        let mut w = (*c).to_item();
        WorldEnv::monster_pickups_special(e::<FakeEnv>(u), &mut w);
        (*c).store(&w);
    }
    unsafe extern "C" fn f_money(u: *mut c_void, c: *mut WorldItemC) {
        let mut w = (*c).to_item();
        WorldEnv::monster_pickups_money(e::<FakeEnv>(u), &mut w);
        (*c).store(&w);
    }
    unsafe extern "C" fn f_shimmered(u: *mut c_void, c: *mut WorldItemC) {
        let mut w = (*c).to_item();
        WorldEnv::get_shimmered(e::<FakeEnv>(u), &mut w);
        (*c).store(&w);
    }
    unsafe extern "C" fn f_visual(u: *mut c_void, c: *const WorldItemC) {
        WorldEnv::visual_effects(e::<FakeEnv>(u), &(*c).to_item())
    }
    unsafe extern "C" fn f_pickup(u: *mut c_void, p: i32, c: *const WorldItemC, o: *mut PlayerPickupC) {
        *o = PlayerPickupC::from_view(&WorldEnv::player_pickup(e::<FakeEnv>(u), p, &(*c).to_item()));
    }
    fwd!(f_player_active, FakeEnv, (p: i32) -> i32, |s| WorldEnv::player_active(s, p) as i32);
    unsafe extern "C" fn f_hopper(u: *mut c_void, c: *const WorldItemC) -> i32 {
        WorldEnv::hopper_in_range(e::<FakeEnv>(u), &(*c).to_item()) as i32
    }
    unsafe extern "C" fn f_pending(u: *mut c_void, c: *const WorldItemC) -> i32 {
        WorldEnv::pending_transfer_involving(e::<FakeEnv>(u), &(*c).to_item()) as i32
    }
    fwd!(f_proj_hook, FakeEnv, (id: i32) -> i32, |s| ItemLookups::proj_hook(s, id) as i32);
    fwd!(f_vanity, FakeEnv, (id: i32) -> i32, |s| ItemLookups::vanity_pet(s, id) as i32);
    fwd!(f_light, FakeEnv, (id: i32) -> i32, |s| ItemLookups::light_pet(s, id) as i32);
    fwd!(f_max_npcs, FakeEnv, () -> i32, |s| NpcStrikeEnv::max_npcs(s));
    fwd!(f_npc_active, FakeEnv, (i: i32) -> i32, |s| NpcStrikeEnv::npc_active(s, i) as i32);
    fwd!(f_npc_type, FakeEnv, (i: i32) -> i32, |s| NpcStrikeEnv::npc_type(s, i));
    fwd!(f_npc_dir, FakeEnv, (i: i32) -> i32, |s| NpcStrikeEnv::npc_direction(s, i));
    fwd!(f_npc_town, FakeEnv, (i: i32) -> i32, |s| NpcStrikeEnv::npc_is_town_like(s, i) as i32);
    fwd!(f_npc_credit, FakeEnv, (i: i32) -> i32, |s| NpcStrikeEnv::npc_valid_for_kill_credit(s, i) as i32);
    fwd!(f_register_kill, FakeEnv, (i: i32) -> (), |s| NpcStrikeEnv::register_kill(s, i));
    fwd!(f_strike, FakeEnv, (i: i32, d: i32, k: f32, h: i32) -> (), |s| NpcStrikeEnv::strike_npc_no_interaction(s, i, d, k, h));
    fwd!(f_spawn_wof, FakeEnv, (x: f32, y: f32) -> (), |s| NpcStrikeEnv::spawn_wof(s, x, y));

    /// The table over `env`. The table is only valid while `env` lives.
    pub(crate) fn vtable_over(env: &mut FakeEnv) -> WorldEnvVtable {
        WorldEnvVtable {
            user: env as *mut FakeEnv as *mut c_void,
            net_mode: f_net_mode,
            my_player: f_my_player,
            expert_mode: f_expert,
            game_update_count: f_updates,
            day_time: f_day,
            remix_world: f_remix,
            world_surface: f_surface,
            raining: f_raining,
            max_raining: f_max_raining,
            day_rate: f_day_rate,
            dd2_ongoing: f_dd2,
            local_spawn: f_local_spawn,
            world_spawn: f_world_spawn,
            rand: f_rand,
            rand_range: f_rand_range,
            rand_float: f_rand_float,
            in_world: f_in_world,
            tile_loaded: f_tile_loaded,
            tile_liquid: f_tile_liquid,
            tile_shimmer: f_tile_shimmer,
            wall_allows_wind: f_wind,
            surface_for_atmospherics: f_atmo,
            lava_collision: f_lava,
            wet_collision: f_wet,
            conveyor_belt: f_conveyor,
            tile_collision: f_tile_coll,
            slope_collision: f_slope,
            can_shimmer: f_can_shimmer,
            set_defaults: f_set_defaults,
            closest_player: f_closest,
            player_zone_desert: f_desert,
            effect: f_effect,
            monster_pickups_special: f_special,
            monster_pickups_money: f_money,
            get_shimmered: f_shimmered,
            visual_effects: f_visual,
            player_pickup: f_pickup,
            player_active: f_player_active,
            hopper_in_range: f_hopper,
            pending_transfer_involving: f_pending,
            proj_hook: f_proj_hook,
            vanity_pet: f_vanity,
            light_pet: f_light,
            max_npcs: f_max_npcs,
            npc_active: f_npc_active,
            npc_type: f_npc_type,
            npc_direction: f_npc_dir,
            npc_is_town_like: f_npc_town,
            npc_valid_for_kill_credit: f_npc_credit,
            register_kill: f_register_kill,
            strike_npc_no_interaction: f_strike,
            spawn_wof: f_spawn_wof,
        }
    }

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

    /// The export over the table gives the same item, array and lock as the direct physics, for a falling drop and a
    /// drop in water (the wet bits and the presentation effects go through the table).
    #[test]
    fn export_matches_direct_physics() {
        for start in [
            WorldItem { position: Vec2 { x: 100.0, y: 100.0 }, ..WorldItem::default() },
            WorldItem { position: Vec2 { x: 100.0, y: 100.0 }, wet: true, wet_count: 0, ..WorldItem::default() },
        ] {
            let mut base = start;
            base.inner.type_ = 71;
            base.inner.stack = 3;
            // Direct.
            let mut direct = FakeEnv::new(NET_SERVER);
            let mut others: Vec<WorldItem> = vec![WorldItem::default(); 4];
            let mut me_direct = base;
            let mut lock_d = 0;
            crate::item::world::update_item(&mut direct, &mut me_direct, &mut others, 2, &mut lock_d).unwrap();
            // Through the table.
            let mut via = FakeEnv::new(NET_SERVER);
            let vt = vtable_over(&mut via);
            let mut mirror: Vec<WorldItemC> = vec![WorldItemC::from_item(&WorldItem::default()); 4];
            mirror[2] = WorldItemC::from_item(&base);
            let mut lock_v = 0;
            let rc = trs_world_item_update(&vt, mirror.as_mut_ptr(), 4, 2, &mut lock_v);
            assert_eq!(rc, 0);
            assert!(me_direct.position != base.position || me_direct.velocity != base.velocity, "the physics must move the item");
            assert_eq!(mirror[2].to_item(), me_direct);
            assert_eq!(lock_v, lock_d);
            assert_eq!(via.effects, direct.effects);
        }
    }

    #[test]
    fn export_rejects_bad_arguments() {
        let mut env = FakeEnv::new(NET_SERVER);
        let vt = vtable_over(&mut env);
        let mut lock = 0;
        let mut one = [WorldItemC::from_item(&WorldItem::default())];
        assert_eq!(trs_world_item_update(std::ptr::null(), one.as_mut_ptr(), 1, 0, &mut lock), ERR_ENV_NULL);
        assert_eq!(trs_world_item_update(&vt, one.as_mut_ptr(), 1, 1, &mut lock), ERR_ENV_INDEX);
        assert_eq!(trs_world_item_update(&vt, one.as_mut_ptr(), 0, 0, &mut lock), ERR_ENV_INDEX);
    }
}
