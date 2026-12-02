//! World item state and environment (plans/59 ABI 38, units 49-50; pristine `WorldItem.cs`, `Entity.cs`).
//!
//! `WorldItem` is the simulated item on the ground: the `ItemRecord` (`inner`) plus the `Entity` fields the physics
//! reads and writes. `WorldEnv` is everything the physics reads from outside the item: tiles and liquids through the
//! collision functions, `Main.rand` (the caller's RNG, drawn in pristine's order), `Main.netMode`, world flags, the
//! player and projectile lookups, and the CALL-shaped hooks (presentation, netcode messages, and the managed bodies that
//! stay managed). Nothing here reads a global; a test supplies its own `WorldEnv`.
//!
//! `Main.item` is the slice `others`. The caller takes the item being updated out of the slice (`std::mem::take`, so the
//! slot holds an air placeholder) and puts it back afterwards; every loop skips `who_am_i`, as pristine does for
//! `whoAmI == i`. The slice length is pristine's `Main.item.Length` (400 slots), not a content count.

use super::id_sets::{IS_LAVA_IMMUNE_REGARDLESS_OF_RARITY, ITEM_NO_GRAVITY, RECOVERABLE_IMPORTANT_ITEM};
use super::stacking::{
    can_passively_stack_in_world_record, can_stack, is_air, only_need_one_in_record, ItemLookups,
};
use super::world_owner::{find_owner, PlayerPickupView};
use crate::item_record::ItemRecord;

/// `Main.netMode`: 0 single player, 1 client, 2 server.
pub const NET_SINGLE: i32 = 0;
pub const NET_CLIENT: i32 = 1;
pub const NET_SERVER: i32 = 2;
/// `WorldItem.DefaultGrabDelay`.
pub const DEFAULT_GRAB_DELAY: i32 = 100;
/// The "no player" index (`255`) in `playerIndexTheItemIsReservedFor` and `grabDelayPlayer`.
pub const NO_PLAYER: i32 = 255;
/// The item and entity sizes `WorldItem`'s constructor sets (`width = height = 16`).
pub const WORLD_ITEM_SIZE: i32 = 16;
/// `Item.coinGrabRange`, `manaGrabRange`, `lifeGrabRange`, `treasureGrabRange` (static, pristine defaults).
pub const COIN_GRAB_RANGE: i32 = 350;
pub const MANA_GRAB_RANGE: i32 = 300;
pub const LIFE_GRAB_RANGE: i32 = 250;
pub const TREASURE_GRAB_RANGE: i32 = 150;
/// `NPC.sWidth` (a constant 1920 in pristine).
pub const NPC_SWIDTH: i32 = 1920;

/// A float pair (`Vector2`). Operations are the component-wise f32 operations of pristine's `Vector2`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub fn new(x: f32, y: f32) -> Self {
        Vec2 { x, y }
    }

    pub fn scale(self, s: f32) -> Self {
        Vec2 { x: self.x * s, y: self.y * s }
    }

    /// `Vector2.ToTileCoordinates`: `((int)x >> 4, (int)y >> 4)`.
    pub fn tile_coords(self) -> (i32, i32) {
        ((self.x as i32) >> 4, (self.y as i32) >> 4)
    }

    /// `Vector2.Distance`.
    pub fn distance(a: Vec2, b: Vec2) -> f32 {
        let dx = a.x - b.x;
        let dy = a.y - b.y;
        (dx * dx + dy * dy).sqrt()
    }
}

impl std::ops::AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        self.x += o.x;
        self.y += o.y;
    }
}

/// `(double)v` in `v > 0.1 && v < -0.1` tests: pristine compares the float as a double with a double literal.
pub fn near_zero_double(v: f32) -> bool {
    let d = v as f64;
    d < 0.1 && d > -0.1
}

/// Failures that pristine reports through `Invariant.Assert` (the port returns them; the caller decides).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldError {
    /// `timeItemSlotCannotBeReusedFor` set on a client (pristine returns after the assert).
    SlotLockOffServer,
    /// An instanced item on the server (pristine turns it to air and returns).
    InstancedOnServer,
    /// `FindOwner` in single player.
    FindOwnerSinglePlayer,
    /// `ReserveFor` on a non-server.
    ReserveOffServer,
    /// `ReserveFor` to an inactive player, or for an item already reserved for an active player.
    ReserveRejected,
    /// `ApplySpawnOwnership(ReserveForLocalPlayer)` on the server without a local player index.
    SpawnReserveWithoutLocalPlayer,
}

/// `NetMessage.SendData` calls the physics makes (the managed side sends them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetMessage {
    /// `SendData(21, -1, -1, null, whoAmI)`: `WorldItem.SyncItem`.
    SyncItem { who: i32 },
    /// `SendData(151, -1, -1, null, i)`: the slot's reuse lock ran out.
    SlotFreed { who: i32 },
    /// `SendData(159, ...)`: an instanced item asks for a tile section.
    TileSectionRequest { x: i32, y: i32 },
    /// `SendData(39, -1, -1, null, whoAmI, forceAssign)`: a client gives the item to the server.
    OwnerToServer { who: i32, force_assign: bool },
    /// `SendData(39, player, -1, null, whoAmI)`: the server tells a player the item is reserved for it.
    OwnerToPlayer { who: i32, player: i32 },
    /// `SendData(22, -1, -1, null, whoAmI, timeToKeepReservation)`: `ReserveFor`.
    Reserve { who: i32, time_to_keep: i32 },
}

/// The presentation sites of the physics: each stands for pristine's dust, gore, sound, light or particle code, which
/// stays managed. A site draws `Main.rand` itself, as pristine does inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Presentation {
    /// `UpdateShimmer`: `Main.rand.Next(30) == 0` sparkle (its dust colour draw is inside the managed body).
    ShimmerSparkle,
    /// `UpdateShimmer`: `Lighting.AddLight(Center, r, r, r)`.
    ShimmerLight { x: f32, y: f32, r: f32 },
    /// `MoveInWorld`: entering the liquid (`wet` set, `wetCount == 0`).
    WetEnter { lava: bool, honey: bool, shimmer: bool },
    /// `MoveInWorld`: leaving the liquid (`wet` cleared, `wetCount == 0`).
    WetExit { lava: bool, honey: bool, shimmer: bool },
    /// `DespawnIfMeetingConditions`: the type 75 day despawn (10 dust, 3 gores).
    DespawnDayItem,
    /// `DespawnIfMeetingConditions`: the type 4143 despawn (20 dust).
    DespawnFairyItem,
    /// `DespawnIfMeetingConditions`: the type 3822 despawn (`count` dust, the count drawn by the physics).
    DespawnDd2 { count: i32 },
    /// `TryGrantingMakeAWishSet`: the heroic set's particle sound at the item's centre.
    HeroicSetSound { x: f32, y: f32 },
    /// `WorldItem.ShimmerEffect(Center)`: the shimmer burst at a position.
    ShimmerEffect { x: f32, y: f32 },
}

/// Everything the physics does besides the item's own fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Net(NetMessage),
    Presentation(Presentation),
    /// `Item.RequestNewItem(... shimmer callback)`: a shimmered item of `item_type` and `stack` at `(x, y)`, its
    /// callback sets `shimmerTime = 1`, `shimmered`, `shimmerWet` and `wet`.
    SpawnShimmered { x: f32, y: f32, item_number: i32, item_type: i32, stack: i32 },
}

/// The `Entity` and `WorldItem` state of one item on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldItem {
    /// `inner`: the item record (`type`, `stack`, ...).
    pub inner: ItemRecord,
    pub position: Vec2,
    pub velocity: Vec2,
    pub width: i32,
    pub height: i32,
    pub who_am_i: i32,
    pub wet: bool,
    pub wet_count: i32,
    pub lava_wet: bool,
    pub honey_wet: bool,
    pub shimmer_wet: bool,
    pub being_grabbed: bool,
    pub on_conveyor: bool,
    pub shimmered: bool,
    pub shimmer_time: f32,
    pub instanced: bool,
    pub time_since_item_spawned: i32,
    pub player_reserved_for: i32,
    pub time_since_reserved: i32,
    pub time_to_keep_reservation: i32,
    pub grab_delay_player: i32,
    pub grab_delay_time: i32,
    pub enemy_grab_delay_time: i32,
}

impl Default for WorldItem {
    /// An air item in the slot (the placeholder a caller leaves while it updates the item).
    fn default() -> Self {
        WorldItem::new(ItemRecord::new_item(), NO_PLAYER, NET_SERVER)
    }
}

impl WorldItem {
    /// `new WorldItem(item)`: sizes 16 x 16, `newAndShiny`, reserved for the local player in single player and for
    /// nobody (255) otherwise.
    pub fn new(mut inner: ItemRecord, my_player: i32, net_mode: i32) -> Self {
        inner.new_and_shiny = 1;
        WorldItem {
            inner,
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            width: WORLD_ITEM_SIZE,
            height: WORLD_ITEM_SIZE,
            who_am_i: 0,
            wet: false,
            wet_count: 0,
            lava_wet: false,
            honey_wet: false,
            shimmer_wet: false,
            being_grabbed: false,
            on_conveyor: false,
            shimmered: false,
            shimmer_time: 0.0,
            instanced: false,
            time_since_item_spawned: 0,
            player_reserved_for: if net_mode == NET_SINGLE { my_player } else { NO_PLAYER },
            time_since_reserved: 0,
            time_to_keep_reservation: 0,
            grab_delay_player: 0,
            grab_delay_time: 0,
            enemy_grab_delay_time: 0,
        }
    }

    /// `WorldItem.active`: `type != 0`.
    pub fn active(&self) -> bool {
        self.inner.type_ != 0
    }

    /// `Item.IsAir`.
    pub fn is_air(&self) -> bool {
        is_air(self.inner.type_, self.inner.stack)
    }

    /// `Item.IsACoin`: types 71 to 74.
    pub fn is_a_coin(&self) -> bool {
        let t = self.inner.type_;
        (71..=74).contains(&t)
    }

    /// `Entity.Center`.
    pub fn center(&self) -> Vec2 {
        Vec2::new(self.position.x + self.width as f32 / 2.0, self.position.y + self.height as f32 / 2.0)
    }

    /// `Entity.Bottom`.
    pub fn bottom(&self) -> Vec2 {
        Vec2::new(self.position.x + self.width as f32 / 2.0, self.position.y + self.height as f32)
    }

    /// `Entity.Center` setter.
    pub fn set_center(&mut self, c: Vec2) {
        self.position = Vec2::new(c.x - self.width as f32 / 2.0, c.y - self.height as f32 / 2.0);
    }

    /// `WorldItem.ApplyMovement`.
    pub fn apply_movement(&mut self, wet_velocity: Vec2) {
        if self.wet {
            self.position += wet_velocity;
        } else {
            self.position += self.velocity;
        }
    }

    /// `Item.TurnToAir`: `SetDefaults(0)` unless the item is already air with a zero stack.
    pub fn turn_to_air<E: WorldEnv>(&mut self, env: &mut E) {
        if self.inner.type_ != 0 || self.inner.stack != 0 {
            env.set_defaults(&mut self.inner, 0);
        }
    }

    /// `WorldItem.TurnToAirAndSync`.
    pub fn turn_to_air_and_sync<E: WorldEnv>(&mut self, env: &mut E) {
        self.turn_to_air(env);
        self.sync_item(env);
    }

    /// `WorldItem.SyncItem`.
    pub fn sync_item<E: WorldEnv>(&self, env: &mut E) {
        env.effect(Effect::Net(NetMessage::SyncItem { who: self.who_am_i }));
    }

    /// `Item.OnlyNeedOneInInventory` for the item's own type.
    pub fn only_need_one_in_inventory<E: WorldEnv>(&self, env: &E) -> bool {
        only_need_one_in_record(&self.inner, env)
    }

    /// `Item.CanPassivelyStackInWorld`.
    pub fn can_passively_stack_in_world<E: WorldEnv>(&self, env: &E) -> bool {
        can_passively_stack_in_world_record(&self.inner, env)
    }
}

/// The environment the world item physics reads and writes. Each method names one pristine read or one CALL-shaped
/// hook; the production implementation bridges to the tile grid, the managed services and the RNG.
pub trait WorldEnv: ItemLookups + super::world_voodoo::NpcStrikeEnv {
    // Session state.
    /// `Main.netMode`.
    fn net_mode(&self) -> i32;
    /// `Main.myPlayer`.
    fn my_player(&self) -> i32;
    /// `Main.expertMode`.
    fn expert_mode(&self) -> bool;
    /// `Main.GameUpdateCount`.
    fn game_update_count(&self) -> i32;
    /// `Main.dayTime`.
    fn day_time(&self) -> bool;
    /// `Main.remixWorld`.
    fn remix_world(&self) -> bool;
    /// `Main.isThereAWorldSurface`.
    fn world_surface(&self) -> bool;
    /// `Main.raining`.
    fn raining(&self) -> bool;
    /// `Main.maxRaining`.
    fn max_raining(&self) -> f32;
    /// `Main.dayRate`.
    fn day_rate(&self) -> i32;
    /// `DD2Event.Ongoing`.
    fn dd2_ongoing(&self) -> bool;
    /// `Main.LocalPlayer.SpawnX`, `SpawnY`.
    fn local_spawn(&self) -> (i32, i32);
    /// `Main.spawnTileX`, `spawnTileY`.
    fn world_spawn(&self) -> (i32, i32);

    // Random numbers (`Main.rand`, the caller's stream).
    /// `Main.rand.Next(max)`.
    fn rand(&mut self, max: i32) -> i32;
    /// `Main.rand.Next(min, max)`.
    fn rand_range(&mut self, min: i32, max: i32) -> i32;
    /// `Main.rand.NextFloat()`.
    fn rand_float(&mut self) -> f32;

    // Tiles and liquids.
    /// `WorldGen.InWorld(x, y, fluff)`.
    fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool;
    /// `WorldGen.IsTileLoaded(x, y)`.
    fn tile_loaded(&self, x: i32, y: i32) -> bool;
    /// `Main.tile[x, y].liquid`.
    fn tile_liquid(&self, x: i32, y: i32) -> i32;
    /// `Main.tile[x, y].shimmer()`.
    fn tile_shimmer(&self, x: i32, y: i32) -> bool;
    /// `WallID.Sets.AllowsWind[Main.tile[x, y].wall]`.
    fn wall_allows_wind(&self, x: i32, y: i32) -> bool;
    /// `WorldGen.IsSurfaceForAtmospherics(tile)`.
    fn surface_for_atmospherics(&self, x: i32, y: i32) -> bool;
    /// `Collision.LavaCollision(position, width, height)`.
    fn lava_collision(&self, position: Vec2, width: i32, height: i32) -> bool;
    /// `Collision.WetCollision(position, width, height)` with the static `Collision.honey` and `Collision.shimmer`
    /// flags: `(wet, honey, shimmer)`.
    fn wet_collision(&self, position: Vec2, width: i32, height: i32) -> (bool, bool, bool);
    /// `Collision.ApplyConveyorBeltMovementToVelocity(item, ref velocity)`: `true` when the item is on a conveyor. The belt
    /// may move the item (its position is written back).
    fn conveyor_belt(&self, position: &mut Vec2, width: i32, height: i32, velocity: &mut Vec2) -> bool;
    /// `Collision.TileCollision(position, velocity, width, height, fallThrough: false, fall2: false, gravDir: 1,
    /// ignoreDoors: false, ignoreAetheriumPlatforms: true)`.
    fn tile_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32) -> Vec2;
    /// `Collision.SlopeCollision(position, velocity, width, height, gravity, fall: false, ignoreAetheriumPlatforms: true)`
    /// as `(x, y, vx, vy)`.
    fn slope_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, gravity: f32) -> [f32; 4];

    // Item and player lookups.
    /// `Item.CanShimmer()` (`GetShimmerEquivalentType`, the transform lock and the transform table, not ported yet).
    fn can_shimmer(&self, record: &ItemRecord) -> bool;
    /// `Item.SetDefaults(type)` on the record (the defaults table, the `SetDefaults` CALL until it is native).
    fn set_defaults(&mut self, record: &mut ItemRecord, item_type: i32);
    /// `Player.FindClosest(position, width, height)`: the closest active player index, or 255.
    fn closest_player(&self, position: Vec2, width: i32, height: i32) -> i32;
    /// `Main.player[i].ZoneDesert`.
    fn player_zone_desert(&self, player: i32) -> bool;

    // Effects and managed bodies.
    /// A presentation site, a netcode message or a shimmered spawn, in pristine's order.
    fn effect(&mut self, effect: Effect);
    /// `WorldItem.GetPickedUpByMonsters_Special` (managed body; the item may change).
    fn monster_pickups_special(&mut self, item: &mut WorldItem);
    /// `WorldItem.GetPickedUpByMonsters_Money` (managed body; the item may change).
    fn monster_pickups_money(&mut self, item: &mut WorldItem);
    /// `WorldItem.GetShimmered` (managed body; the item may change).
    fn get_shimmered(&mut self, item: &mut WorldItem);
    /// `WorldItem.UpdateItem_VisualEffects` (managed body: dust, sound, light; it may draw `Main.rand`).
    fn visual_effects(&mut self, item: &WorldItem);
    /// `Main.player[i]` as `FindOwner` reads it for `item` (see `PlayerPickupView`).
    fn player_pickup(&self, player: i32, item: &WorldItem) -> PlayerPickupView;
    /// `Player.CanPullItem(item, Player.ItemSpace(item))`: the inventory check (a managed call until ABI 39's native
    /// inventory). The pump yields it as a SERVICE; the direct run asks the env.
    fn can_pull_item(&mut self, player: i32, item: &WorldItem) -> bool;
    /// `Main.player[i].active`.
    fn player_active(&self, player: i32) -> bool;
    /// `Wiring.IsHopperInRangeOf(item)` (ownership, read by `FindOwner`).
    fn hopper_in_range(&self, item: &WorldItem) -> bool;
    /// `EmergencyStacking.HasPendingTransferInvolving(item)` (ownership, read by `FindOwner`).
    fn pending_transfer_involving(&self, item: &WorldItem) -> bool;
}

/// `WorldItem.UpdateItem(i)`, physics only (plans/59 unit 49). `others` is `Main.item`, with the item at `i` taken out
/// (see the module doc). `slot_lock` is `Main.timeItemSlotCannotBeReusedFor[i]`.
pub fn update_item<E: WorldEnv, T: ItemTable + ?Sized>(
    env: &mut E,
    me: &mut WorldItem,
    others: &mut T,
    i: i32,
    slot_lock: &mut i32,
) -> Result<(), WorldError> {
    me.who_am_i = i;
    if *slot_lock > 0 {
        if env.net_mode() != NET_SERVER {
            return Err(WorldError::SlotLockOffServer);
        }
        *slot_lock -= 1;
        if *slot_lock == 0 {
            env.effect(Effect::Net(NetMessage::SlotFreed { who: i }));
        }
    }
    if !me.active() {
        return Ok(());
    }
    if me.instanced && env.net_mode() == NET_SERVER {
        me.turn_to_air(env);
        return Err(WorldError::InstancedOnServer);
    }

    let mut gravity: f32 = 0.1;
    let mut max_fall_speed: f32 = 7.0;
    if env.net_mode() == NET_CLIENT {
        let (tx, ty) = me.bottom().tile_coords();
        if !env.tile_loaded(tx, ty) {
            gravity = 0.0;
            me.velocity = Vec2::ZERO;
            if me.instanced && env.game_update_count() % 10 == 0 {
                env.effect(Effect::Net(NetMessage::TileSectionRequest { x: tx / 200, y: ty / 150 }));
            }
        }
    }
    let mut wet_velocity = me.velocity.scale(0.5);
    if me.shimmer_wet {
        gravity = 0.065;
        max_fall_speed = 4.0;
        wet_velocity = me.velocity.scale(0.375);
    } else if me.honey_wet {
        gravity = 0.05;
        max_fall_speed = 3.0;
        wet_velocity = me.velocity.scale(0.25);
    } else if me.wet {
        gravity = 0.08;
        max_fall_speed = 5.0;
    }

    if !me.being_grabbed {
        if me.inner.type_ == 205 {
            try_fill_bucket(env, me);
        }
        update_shimmer(env, me, &mut gravity)?;
        try_combining_into_nearby_items(env, me, others);
        if me.enemy_grab_delay_time == 0 && me.player_reserved_for == env.my_player() {
            env.monster_pickups_special(me);
            if env.expert_mode() && me.is_a_coin() {
                env.monster_pickups_money(me);
            }
        }
        move_in_world(env, me, others, gravity, max_fall_speed, &mut wet_velocity);
        if me.inner.type_ == 74 {
            try_granting_make_a_wish_set(env, me);
        }
        if me.lava_wet {
            check_lava_death(env, me)?;
        }
        check_in_world(env, me);
        despawn_if_meeting_conditions(env, me);
    } else {
        me.wet = false;
        me.wet_count = 0;
        me.lava_wet = false;
        me.honey_wet = false;
        me.shimmer_wet = false;
        me.being_grabbed = false;
        me.on_conveyor = false;
        me.apply_movement(wet_velocity);
    }

    env.visual_effects(me);
    if me.time_since_item_spawned < 2147483547 {
        me.time_since_item_spawned += 1;
    }
    if me.grab_delay_time > 0 {
        me.grab_delay_time -= 1;
    }
    if me.time_to_keep_reservation > 0 {
        me.time_to_keep_reservation -= 1;
    }
    if me.enemy_grab_delay_time > 0 {
        me.enemy_grab_delay_time -= 1;
    }
    Ok(())
}

/// `WorldItem.UpdateShimmer(ref gravity)`, in the pieces the pump yields between: the sparkle draw and its presentation,
/// the light, the motion, and the shimmer time (which says whether `GetShimmered` is due).
pub(super) fn update_shimmer<E: WorldEnv>(env: &mut E, me: &mut WorldItem, gravity: &mut f32) -> Result<(), WorldError> {
    if me.shimmered {
        if shimmer_sparkle_due(env) {
            env.effect(Effect::Presentation(Presentation::ShimmerSparkle));
        }
        env.effect(Effect::Presentation(shimmer_light(me)));
    }
    shimmer_motion(env, me, gravity);
    if shimmer_time_step(env, me)? {
        env.get_shimmered(me);
    }
    Ok(())
}

/// `Main.rand.Next(30) == 0` for a shimmered item (the only draw of the sparkle; no draw otherwise).
pub(super) fn shimmer_sparkle_due<E: WorldEnv>(env: &mut E) -> bool {
    env.rand(30) == 0
}

/// `Lighting.AddLight(Center, r, r, r)` for `r = (1 - shimmerTime) * 0.8`.
pub(super) fn shimmer_light(me: &WorldItem) -> Presentation {
    let c = me.center();
    Presentation::ShimmerLight { x: c.x, y: c.y, r: (1.0 - me.shimmer_time) * 0.8 }
}

/// The motion of a shimmered item: no gravity, and the rise through the shimmer liquid (or the damping outside it).
pub(super) fn shimmer_motion<E: WorldEnv>(env: &mut E, me: &mut WorldItem, gravity: &mut f32) {
    if !me.shimmered {
        return;
    }
    *gravity = 0.0;
    if me.shimmer_wet {
        if me.velocity.y > -4.0 {
            me.velocity.y -= 0.05;
        }
    } else {
        let num2 = 2;
        let num3 = (me.center().x / 16.0) as i32;
        let num4 = (me.center().y / 16.0) as i32;
        let mut flag = false;
        for i in num4..num4 + num2 {
            if env.in_world(num3, i, 0) && env.tile_shimmer(num3, i) && env.tile_liquid(num3, i) > 0 {
                flag = true;
                break;
            }
        }
        if flag {
            if me.velocity.y > -4.0 {
                me.velocity.y -= 0.05;
            }
        } else {
            me.velocity.y *= 0.9;
        }
    }
}

/// The shimmer time of `UpdateShimmer`. Returns true when `GetShimmered` is due (the server's own item, past 0.9); the
/// caller runs it. A client without the item's reservation asks the owner instead (`FindOwner`, native).
pub(super) fn shimmer_time_step<E: WorldEnv>(env: &mut E, me: &mut WorldItem) -> Result<bool, WorldError> {
    if me.shimmer_wet && !me.shimmered && can_shimmer_at_position(env, me) {
        me.shimmer_time += 0.01;
        if me.shimmer_time > 1.0 {
            me.shimmer_time = 1.0;
        }
        if me.player_reserved_for == env.my_player() {
            if env.net_mode() == NET_CLIENT {
                find_owner(env, me, true)?;
            } else if me.shimmer_time > 0.9 {
                me.shimmer_time = 0.9;
                return Ok(true);
            }
        }
    } else if me.shimmer_time > 0.0 {
        me.shimmer_time -= 0.01;
        if me.shimmer_time < 0.0 {
            me.shimmer_time = 0.0;
        }
    }
    Ok(false)
}

/// `WorldItem.CanShimmerAtPosition`.
fn can_shimmer_at_position<E: WorldEnv>(env: &E, me: &WorldItem) -> bool {
    if !env.can_shimmer(&me.inner) {
        return false;
    }
    let c = me.center();
    let num = (c.x / 16.0) as i32;
    let num2 = (me.position.y / 16.0 - 1.0) as i32;
    if env.in_world(num, num2, 0) && env.tile_liquid(num, num2) != 0 {
        return env.tile_shimmer(num, num2);
    }
    false
}

/// `WorldItem.TryFillBucket`: rain fills the item's bucket type (206) with the same stack.
pub(super) fn try_fill_bucket<E: WorldEnv>(env: &mut E, me: &mut WorldItem) {
    if me.player_reserved_for != env.my_player()
        || !env.raining()
        || (!env.world_surface() && !env.remix_world())
        || !env.surface_for_atmospherics(me.position.tile_coords().0, me.position.tile_coords().1)
    {
        return;
    }
    let c = me.center();
    let num = (c.x as i32) / 16;
    let num2 = (c.y as i32) / 16;
    if env.in_world(num, num2, 0) && env.wall_allows_wind(num, num2) {
        let mut num3 = 600;
        let day_rate = env.day_rate();
        if day_rate > 0 && day_rate < num3 {
            num3 /= day_rate;
        }
        if env.rand(num3) == 0 && env.rand_float() < env.max_raining() {
            let num4 = me.inner.stack;
            env.set_defaults(&mut me.inner, 206);
            me.inner.stack = num4;
            me.sync_item(env);
        }
    }
}

/// `WorldItem.CheckInWorld`: an item outside the world (fluff 20) goes to the spawn if it is a recoverable important
/// item, otherwise it is removed.
pub(super) fn check_in_world<E: WorldEnv>(env: &mut E, me: &mut WorldItem) {
    let (tx, ty) = me.position.tile_coords();
    if env.in_world(tx, ty, 20) {
        return;
    }
    if RECOVERABLE_IMPORTANT_ITEM.get(me.inner.type_) != 0 {
        let local = env.local_spawn();
        let (px, py) = if (!me.instanced && env.net_mode() != NET_SINGLE) || local.0 < 0 {
            env.world_spawn()
        } else {
            local
        };
        me.set_center(Vec2::new(px as f32 * 16.0 + 8.0, py as f32 * 16.0 + 8.0));
        me.velocity = Vec2::ZERO;
    } else {
        me.turn_to_air(env);
    }
    me.sync_item(env);
}

/// `WorldItem.TryGrantingMakeAWishSet`: the heroic set, when a wet single stack is grabbed in the desert.
pub(super) fn try_granting_make_a_wish_set<E: WorldEnv>(env: &mut E, me: &mut WorldItem) {
    if me.player_reserved_for == env.my_player()
        && me.wet
        && me.inner.stack == 1
        && !me.shimmer_wet
        && me.grab_delay_time > 0
        && me.grab_delay_player != NO_PLAYER
    {
        let b = env.closest_player(me.position, me.width, me.height);
        if b != NO_PLAYER && env.player_zone_desert(b) {
            me.turn_to_air_and_sync(env);
            let c = me.center();
            for (n, t) in [5655, 5656, 5657, 5658, 5661].into_iter().enumerate() {
                env.effect(Effect::SpawnShimmered { x: c.x, y: c.y, item_number: n as i32, item_type: t, stack: 1 });
            }
            env.effect(Effect::Presentation(Presentation::HeroicSetSound { x: c.x, y: c.y }));
        }
    }
}

/// `WorldItem.CheckLavaDeath`: lava removes a common-rarity item (voodoo dolls have their own body).
pub(super) fn check_lava_death<E: WorldEnv>(env: &mut E, me: &mut WorldItem) -> Result<(), WorldError> {
    if me.player_reserved_for != env.my_player() || me.is_air() {
        return Ok(());
    }
    if me.inner.type_ == 267 {
        return super::world_voodoo::voodoo_doll_lava_death(env, me);
    }
    if lava_plain_dies(me) {
        me.turn_to_air_and_sync(env);
    }
    Ok(())
}

/// The common-rarity lava rule of `CheckLavaDeath` (the voodoo doll is handled before it): the item dies in lava unless
/// its rarity or its type is lava-immune. The pump reads the same rule.
pub(super) fn lava_plain_dies(me: &WorldItem) -> bool {
    let rare = me.inner.rare;
    (rare == 0 || rare == -1) && IS_LAVA_IMMUNE_REGARDLESS_OF_RARITY.get(me.inner.type_) == 0
}

/// `WorldItem.DespawnIfMeetingConditions`: the presentation of the despawn that applies to `me`, or `None`. The three
/// types are distinct, so at most one applies. The DD2 count is drawn here (pristine draws it before the dust). The
/// caller runs the presentation, then `TurnToAirAndSync` (the pump yields each of those in pristine's order).
pub(super) fn despawn_plan<E: WorldEnv>(env: &mut E, me: &WorldItem) -> Option<Presentation> {
    if me.player_reserved_for != env.my_player() {
        return None;
    }
    if me.inner.type_ == 75 && env.day_time() && !env.remix_world() && !me.shimmered && !me.being_grabbed {
        return Some(Presentation::DespawnDayItem);
    }
    if me.inner.type_ == 4143 && me.time_since_item_spawned > 300 {
        return Some(Presentation::DespawnFairyItem);
    }
    if me.inner.type_ == 3822 && !env.dd2_ongoing() {
        return Some(Presentation::DespawnDd2 { count: env.rand_range(18, 24) });
    }
    None
}

/// `WorldItem.DespawnIfMeetingConditions`.
pub(super) fn despawn_if_meeting_conditions<E: WorldEnv>(env: &mut E, me: &mut WorldItem) {
    if let Some(p) = despawn_plan(env, me) {
        env.effect(Effect::Presentation(p));
        me.turn_to_air_and_sync(env);
    }
}

/// The table rows a native item update wrote (plans/59 ABI 38, 1b): one bit per `Main.item` slot. The host writes back
/// only these rows; no row outside the set is converted or copied.
pub const ITEM_TABLE_ROWS: usize = 400;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemRowSet {
    pub bits: [u64; 7],
}

impl ItemRowSet {
    /// Marks `row`. A row past [`ITEM_TABLE_ROWS`] is refused (`false`).
    pub fn mark(&mut self, row: usize) -> bool {
        if row >= ITEM_TABLE_ROWS {
            return false;
        }
        self.bits[row / 64] |= 1u64 << (row % 64);
        true
    }

    pub fn contains(&self, row: usize) -> bool {
        row < ITEM_TABLE_ROWS && self.bits[row / 64] & (1u64 << (row % 64)) != 0
    }

    pub fn union(&mut self, other: &ItemRowSet) {
        for (a, b) in self.bits.iter_mut().zip(other.bits) {
            *a |= b;
        }
    }

    /// The marked rows, ascending.
    pub fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        (0..ITEM_TABLE_ROWS).filter(move |&r| self.contains(r))
    }
}

/// What the physics reads of one row without converting it (see [`ItemTable::peek`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowPeek {
    /// `Item.active` (`type != 0`).
    pub active: bool,
    /// `Item.IsAir` (`type == 0` or an empty stack).
    pub air: bool,
    pub shimmered: bool,
}

fn peek_item(w: &WorldItem) -> RowPeek {
    RowPeek { active: w.active(), air: w.is_air(), shimmered: w.shimmered }
}

/// `Main.item` as the physics sees it. A row is converted only when it is read with [`ItemTable::get`] (a scan asks
/// [`ItemTable::peek`] first), and written back with [`ItemTable::set`]. A slice is one table; the native row view
/// (`world_ffi::ItemRowView`, over the packed `WorldItemC` rows) is the other.
pub trait ItemTable {
    fn rows(&self) -> usize;
    fn peek(&self, i: usize) -> RowPeek;
    fn get(&self, i: usize) -> WorldItem;
    fn set(&mut self, i: usize, item: WorldItem);
}

impl ItemTable for [WorldItem] {
    fn rows(&self) -> usize {
        self.len()
    }
    fn peek(&self, i: usize) -> RowPeek {
        peek_item(&self[i])
    }
    fn get(&self, i: usize) -> WorldItem {
        self[i]
    }
    fn set(&mut self, i: usize, item: WorldItem) {
        self[i] = item;
    }
}

impl ItemTable for Vec<WorldItem> {
    fn rows(&self) -> usize {
        self.len()
    }
    fn peek(&self, i: usize) -> RowPeek {
        self.as_slice().peek(i)
    }
    fn get(&self, i: usize) -> WorldItem {
        self[i]
    }
    fn set(&mut self, i: usize, item: WorldItem) {
        self[i] = item;
    }
}

/// `WorldItem.TryCombiningIntoNearbyItems`: merges same-kind stacks within 30 (Manhattan) units, reserved for the
/// local player. Returns the rows it changed (`others[i]`), so a host writes back only those. The SyncItem sends are the
/// caller's: here `env.effect`, in pristine's order (`me`, then the merged row, after each merge).
pub fn try_combining_into_nearby_items<E: WorldEnv, T: ItemTable + ?Sized>(env: &mut E, me: &mut WorldItem, others: &mut T) -> ItemRowSet {
    let mut touched = ItemRowSet::default();
    if !combine_applies(env, me) {
        return touched;
    }
    let mut cursor = (me.who_am_i + 1).max(0);
    while let Some(other_who) = combine_next_merge(env, me, others, &mut cursor, &mut touched) {
        if env.net_mode() != NET_SINGLE {
            me.sync_item(env);
            env.effect(Effect::Net(NetMessage::SyncItem { who: other_who }));
        }
    }
    touched
}

/// The start guards of `TryCombiningIntoNearbyItems`, read once per combine (as pristine does).
pub(super) fn combine_applies<E: WorldEnv>(env: &E, me: &WorldItem) -> bool {
    !(me.player_reserved_for != env.my_player()
        || me.shimmer_time > 0.0
        || !me.can_passively_stack_in_world(env)
        || me.inner.stack >= me.inner.max_stack)
}

/// The combine's scan from `*cursor` (the next row to read; never negative). The first row it merges into `me` is written
/// back at once (`others[i]`, marked in `touched`), and its `who` (`other.whoAmI`) is returned for the SyncItem sends. `None`
/// when the scan is over. The pump yields those sends between merges; the direct run sends them at once.
pub(super) fn combine_next_merge<E: WorldEnv, T: ItemTable + ?Sized>(
    env: &mut E,
    me: &mut WorldItem,
    others: &mut T,
    cursor: &mut i32,
    touched: &mut ItemRowSet,
) -> Option<i32> {
    let num = 30;
    while *cursor < others.rows() as i32 {
        let i = *cursor as usize;
        *cursor += 1;
        if others.peek(i).air {
            continue;
        }
        let mut other = others.get(i);
        if !can_stack(me.inner.type_, me.inner.prefix, other.inner.type_, other.inner.prefix)
            || other.shimmered != me.shimmered
            || other.player_reserved_for != me.player_reserved_for
            || (me.position.x - other.position.x).abs() + (me.position.y - other.position.y).abs() > num as f32
        {
            continue;
        }
        let num2 = other.inner.stack.min(me.inner.max_stack - me.inner.stack);
        other.inner.stack -= num2;
        me.inner.stack += num2;
        let amount = num2 as f32 / me.inner.stack as f32;
        me.position = lerp(other.position, me.position, amount);
        me.velocity = lerp(other.velocity, me.velocity, amount);
        if other.inner.stack <= 0 {
            other.turn_to_air(env);
        }
        touched.mark(i);
        let who = other.who_am_i;
        others.set(i, other);
        return Some(who);
    }
    None
}

/// `Vector2.Lerp(a, b, t)` as FNA computes it: `a + (b - a) * t`.
pub fn lerp(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    Vec2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// `WorldItem.MoveInWorld(gravity, maxFallSpeed, ref wetVelocity)`: the wet transition's presentation is `env.effect`
/// here; the pump yields it instead, between [`move_in_world_to_wet`] and [`move_in_world_after_wet`].
pub(super) fn move_in_world<E: WorldEnv, T: ItemTable + ?Sized>(
    env: &mut E,
    me: &mut WorldItem,
    others: &mut T,
    gravity: f32,
    max_fall_speed: f32,
    wet_velocity: &mut Vec2,
) {
    let pending = move_in_world_to_wet(env, me, others, gravity, max_fall_speed);
    if let Some(p) = pending {
        env.effect(Effect::Presentation(p));
    }
    move_in_world_after_wet(env, me, gravity, wet_velocity, matches!(pending, Some(Presentation::WetEnter { .. })));
}

/// `MoveInWorld` up to its wet transition: the velocity, the conveyor and lava and wet reads. Returns the transition's
/// presentation when the transition has one (`wetCount == 0`). The caller runs it, then calls
/// [`move_in_world_after_wet`] with `entered` set for a `WetEnter`.
pub(super) fn move_in_world_to_wet<E: WorldEnv, T: ItemTable + ?Sized>(
    env: &mut E,
    me: &mut WorldItem,
    others: &mut T,
    gravity: f32,
    max_fall_speed: f32,
) -> Option<Presentation> {
    if !me.shimmered && ITEM_NO_GRAVITY.get(me.inner.type_) != 0 {
        me.velocity.x *= 0.95;
        if near_zero_double(me.velocity.x) {
            me.velocity.x = 0.0;
        }
        me.velocity.y *= 0.95;
        if near_zero_double(me.velocity.y) {
            me.velocity.y = 0.0;
        }
    } else {
        let mut flag = false;
        if me.shimmered && me.active() {
            let mut num = 50;
            for i in 0..others.rows() {
                let peek = others.peek(i);
                if me.who_am_i == i as i32 || !peek.active || !peek.shimmered {
                    continue;
                }
                let old = num;
                num -= 1;
                if old <= 0 {
                    break;
                }
                let mut other = others.get(i);
                let mut num2 = ((me.width + other.width) / 2) as f32;
                let c = me.center();
                let oc = other.center();
                if !((c.x - oc.x).abs() <= num2) || !((c.y - oc.y).abs() <= num2) {
                    continue;
                }
                flag = true;
                let num3 = Vec2::distance(c, oc);
                num2 /= num3;
                if num2 > 10.0 {
                    num2 = 10.0;
                }
                if c.x < oc.x {
                    if me.velocity.x > -3.0 * num2 {
                        me.velocity.x -= 0.1 * num2;
                    }
                    if other.velocity.x < 3.0 {
                        other.velocity.x += 0.1 * num2;
                    }
                } else if c.x > oc.x {
                    if me.velocity.x < 3.0 * num2 {
                        me.velocity.x += 0.1 * num2;
                    }
                    if other.velocity.x > -3.0 {
                        other.velocity.x -= 0.1 * num2;
                    }
                } else if me.who_am_i < i as i32 {
                    if me.velocity.x > -3.0 * num2 {
                        me.velocity.x -= 0.1 * num2;
                    }
                    if other.velocity.x < 3.0 * num2 {
                        other.velocity.x += 0.1 * num2;
                    }
                }
                others.set(i, other);
            }
        }
        me.velocity.y += gravity;
        if me.velocity.y > max_fall_speed {
            me.velocity.y = max_fall_speed;
        }
        me.velocity.x *= 0.95;
        if near_zero_double(me.velocity.x) {
            me.velocity.x = 0.0;
        }
        if flag {
            me.velocity.x *= 0.8;
        }
    }

    me.on_conveyor = env.conveyor_belt(&mut me.position, me.width, me.height, &mut me.velocity);
    let flag2 = env.lava_collision(me.position, me.width, me.height);
    if flag2 {
        me.lava_wet = true;
    }
    let (flag3, honey, shimmer) = env.wet_collision(me.position, me.width, me.height);
    if honey {
        me.honey_wet = true;
    }
    if shimmer {
        me.shimmer_wet = true;
    }
    let mut pending = None;
    if flag3 {
        if !me.wet {
            if me.wet_count == 0 {
                me.wet_count = 20;
                pending = Some(Presentation::WetEnter { lava: flag2, honey: me.honey_wet, shimmer: me.shimmer_wet });
            } else {
                me.wet = true;
            }
        }
    } else if me.wet {
        me.wet = false;
        if me.wet_count == 0 {
            me.wet_count = 20;
            pending = Some(Presentation::WetExit { lava: me.lava_wet, honey: me.honey_wet, shimmer: me.shimmer_wet });
        }
    }
    pending
}

/// `MoveInWorld` after its wet transition: a `WetEnter` (`entered`) sets `wet` once its presentation has run, then the
/// flags, the wet count, the tile collision and the slope collision.
pub(super) fn move_in_world_after_wet<E: WorldEnv>(env: &mut E, me: &mut WorldItem, gravity: f32, wet_velocity: &mut Vec2, entered: bool) {
    if entered {
        me.wet = true;
    }
    if !me.wet {
        me.lava_wet = false;
        me.honey_wet = false;
        me.shimmer_wet = false;
    }
    if me.wet_count > 0 {
        me.wet_count -= 1;
    }
    if me.wet {
        let v = me.velocity;
        me.velocity = env.tile_collision(me.position, me.velocity, me.width, me.height);
        if me.velocity.x != v.x {
            wet_velocity.x = me.velocity.x;
        }
        if me.velocity.y != v.y {
            wet_velocity.y = me.velocity.y;
        }
    } else {
        me.velocity = env.tile_collision(me.position, me.velocity, me.width, me.height);
    }
    me.apply_movement(*wet_velocity);
    let s = env.slope_collision(me.position, me.velocity, me.width, me.height, gravity);
    me.position.x = s[0];
    me.position.y = s[1];
    me.velocity.x = s[2];
    me.velocity.y = s[3];
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::item::defaults::{apply_defaults, DefaultsEnv};
    use crate::item::recipe::RecipeBook;
    use crate::item::world_owner::NewItemOwnership;
    use crate::item::world_native::{pickup_view, PlayerRow};
    use crate::item::id_sets::{ITEM_NO_GRAVITY, RECOVERABLE_IMPORTANT_ITEM};
    use crate::unified_random::UnifiedRandom;

    /// A world with no walls, a floor at `floor` (tile units times 16 is not used: plain world units), and
    /// configurable liquids. Records every effect.
    pub(crate) struct FakeEnv {
        pub(crate) recipe: RecipeBook,
        pub(crate) transform_to_item: i32,
        pub(crate) slime_rain: bool,
        pub(crate) rainbow_unlocked: bool,
        pub(crate) coin_luck: Vec<i32>,
        pub(crate) npcs: Vec<FakeNpc>,
        pub(crate) wof: Vec<(f32, f32)>,
        pub(crate) net: i32,
        pub(crate) my: i32,
        pub(crate) expert: bool,
        pub(crate) updates: i32,
        pub(crate) floor: f32,
        pub(crate) tile_loaded: bool,
        pub(crate) wet: (bool, bool, bool),
        pub(crate) lava: bool,
        pub(crate) liquid: i32,
        pub(crate) shimmer_tile: bool,
        pub(crate) can_shimmer: bool,
        pub(crate) local_spawn: (i32, i32),
        pub(crate) world_spawn: (i32, i32),
        pub(crate) rng: UnifiedRandom,
        pub(crate) effects: Vec<Effect>,
        pub(crate) visual_draws: bool,
        pub(crate) visual_calls: i32,
        /// The player slots (`Main.player`), empty past the end (the native view's rule).
        pub(crate) players: Vec<PlayerRow>,
        /// `CanPullItem` answers by player, and the players it was asked for, in order.
        pub(crate) pulls: Vec<bool>,
        pub(crate) pull_calls: Vec<i32>,
        /// `Wiring.IsHopperInRangeOf` answer.
        pub(crate) hopper: bool,
        pub(crate) get_shimmered_calls: i32,
    }

    impl FakeEnv {
        pub(crate) fn new(net: i32) -> Self {
            FakeEnv {
                recipe: RecipeBook::build().unwrap(),
                transform_to_item: 0,
                slime_rain: false,
                rainbow_unlocked: false,
                coin_luck: Vec::new(),
                npcs: Vec::new(),
                wof: Vec::new(),
                net,
                my: 0,
                expert: false,
                updates: 0,
                floor: 10_000.0,
                tile_loaded: true,
                wet: (false, false, false),
                lava: false,
                liquid: 0,
                shimmer_tile: false,
                can_shimmer: false,
                local_spawn: (50, 60),
                world_spawn: (40, 40),
                rng: UnifiedRandom::new(12345),
                visual_draws: false,
                visual_calls: 0,
                effects: Vec::new(),
                players: Vec::new(),
                pulls: Vec::new(),
                pull_calls: Vec::new(),
                hopper: false,
                get_shimmered_calls: 0,
            }
        }
        pub(crate) fn has(&self, want: Effect) -> bool {
            self.effects.contains(&want)
        }
    }

    /// One NPC of the voodoo tests.
    #[derive(Clone, Copy, Debug, Default)]
    pub(crate) struct FakeNpc {
        pub(crate) active: bool,
        pub(crate) npc_type: i32,
        pub(crate) direction: i32,
        pub(crate) town: bool,
        pub(crate) struck: bool,
        pub(crate) hit_direction: i32,
    }

    impl super::super::world_voodoo::NpcStrikeEnv for FakeEnv {
        fn max_npcs(&self) -> i32 {
            self.npcs.len() as i32
        }
        fn npc_active(&self, index: i32) -> bool {
            self.npcs[index as usize].active
        }
        fn npc_type(&self, index: i32) -> i32 {
            self.npcs[index as usize].npc_type
        }
        fn npc_direction(&self, index: i32) -> i32 {
            self.npcs[index as usize].direction
        }
        fn npc_is_town_like(&self, index: i32) -> bool {
            self.npcs[index as usize].town
        }
        fn npc_valid_for_kill_credit(&self, _index: i32) -> bool {
            false
        }
        fn register_kill(&mut self, _index: i32) {}
        fn strike_npc_no_interaction(&mut self, index: i32, _damage: i32, _knockback: f32, hit_direction: i32) {
            let n = &mut self.npcs[index as usize];
            n.struck = true;
            n.hit_direction = hit_direction;
        }
        fn spawn_wof(&mut self, x: f32, y: f32) {
            self.wof.push((x, y));
        }
    }

    impl DefaultsEnv for FakeEnv {
        fn item_count(&self) -> i32 {
            6196
        }
        fn variant_condition(&self, _condition: u8) -> bool {
            false
        }
        fn infected_seed(&self) -> bool {
            false
        }
        fn is_a_material(&self, _id: i32) -> bool {
            false
        }
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn dye_armor(&self, _id: i32) -> i32 {
            0
        }
        fn dye_hair(&self, _id: i32) -> i32 {
            0
        }
    }

    impl ItemLookups for FakeEnv {
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn vanity_pet(&self, _buff: i32) -> bool {
            false
        }
        fn light_pet(&self, _buff: i32) -> bool {
            false
        }
    }

    impl WorldEnv for FakeEnv {
        fn net_mode(&self) -> i32 {
            self.net
        }
        fn my_player(&self) -> i32 {
            self.my
        }
        fn expert_mode(&self) -> bool {
            self.expert
        }
        fn game_update_count(&self) -> i32 {
            self.updates
        }
        fn day_time(&self) -> bool {
            true
        }
        fn remix_world(&self) -> bool {
            false
        }
        fn world_surface(&self) -> bool {
            true
        }
        fn raining(&self) -> bool {
            false
        }
        fn max_raining(&self) -> f32 {
            0.0
        }
        fn day_rate(&self) -> i32 {
            1
        }
        fn dd2_ongoing(&self) -> bool {
            false
        }
        fn local_spawn(&self) -> (i32, i32) {
            self.local_spawn
        }
        fn world_spawn(&self) -> (i32, i32) {
            self.world_spawn
        }
        fn rand(&mut self, max: i32) -> i32 {
            self.rng.next_max(max).unwrap()
        }
        fn rand_range(&mut self, min: i32, max: i32) -> i32 {
            min + self.rng.next_max(max - min).unwrap()
        }
        fn rand_float(&mut self) -> f32 {
            self.rng.next_double() as f32
        }
        fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool {
            x >= fluff && y >= fluff && x < 1000 - fluff && y < 1000 - fluff
        }
        fn tile_loaded(&self, _x: i32, _y: i32) -> bool {
            self.tile_loaded
        }
        fn tile_liquid(&self, _x: i32, _y: i32) -> i32 {
            self.liquid
        }
        fn tile_shimmer(&self, _x: i32, _y: i32) -> bool {
            self.shimmer_tile
        }
        fn wall_allows_wind(&self, _x: i32, _y: i32) -> bool {
            false
        }
        fn surface_for_atmospherics(&self, _x: i32, _y: i32) -> bool {
            true
        }
        fn lava_collision(&self, _p: Vec2, _w: i32, _h: i32) -> bool {
            self.lava
        }
        fn wet_collision(&self, _p: Vec2, _w: i32, _h: i32) -> (bool, bool, bool) {
            self.wet
        }
        fn conveyor_belt(&self, _p: &mut Vec2, _w: i32, _h: i32, _v: &mut Vec2) -> bool {
            false
        }
        fn tile_collision(&self, _p: Vec2, v: Vec2, _w: i32, _h: i32) -> Vec2 {
            v
        }
        fn slope_collision(&self, p: Vec2, v: Vec2, _w: i32, h: i32, _g: f32) -> [f32; 4] {
            let x = p.x + v.x;
            let mut y = p.y + v.y;
            let mut vy = v.y;
            if y + h as f32 > self.floor {
                y = self.floor - h as f32;
                vy = 0.0;
            }
            [x, y, v.x, vy]
        }
        fn can_shimmer(&self, _record: &ItemRecord) -> bool {
            self.can_shimmer
        }
        fn set_defaults(&mut self, record: &mut ItemRecord, item_type: i32) {
            apply_defaults(record, item_type, self).unwrap();
        }
        fn closest_player(&self, _p: Vec2, _w: i32, _h: i32) -> i32 {
            NO_PLAYER
        }
        fn player_zone_desert(&self, _player: i32) -> bool {
            false
        }
        fn effect(&mut self, effect: Effect) {
            self.effects.push(effect);
        }
        fn monster_pickups_special(&mut self, _item: &mut WorldItem) {}
        fn monster_pickups_money(&mut self, _item: &mut WorldItem) {}
        fn get_shimmered(&mut self, _item: &mut WorldItem) {
            self.get_shimmered_calls += 1;
        }
        fn visual_effects(&mut self, _item: &WorldItem) {
            if self.visual_draws {
                self.visual_calls += 1;
                self.rng.next_max(10).unwrap();
            }
        }
        fn player_pickup(&self, player: i32, item: &WorldItem) -> PlayerPickupView {
            pickup_view(&self.players.get(player as usize).copied().unwrap_or_default(), item)
        }
        fn can_pull_item(&mut self, player: i32, _item: &WorldItem) -> bool {
            self.pull_calls.push(player);
            self.pulls.get(player as usize).copied().unwrap_or(false)
        }
        fn player_active(&self, player: i32) -> bool {
            self.players.get(player as usize).is_some_and(|p| p.active)
        }
        fn hopper_in_range(&self, _item: &WorldItem) -> bool {
            self.hopper
        }
        fn pending_transfer_involving(&self, _item: &WorldItem) -> bool {
            false
        }
    }

    /// A dropped item of `t` (defaults applied), reserved for player 0 in single player.
    fn item(env: &mut FakeEnv, t: i32, at: Vec2) -> WorldItem {
        let mut rec = ItemRecord::new_item();
        apply_defaults(&mut rec, t, env).unwrap();
        let mut w = WorldItem::new(rec, env.my, env.net);
        w.position = at;
        w
    }

    /// `others` as pristine's `Main.item` (400 slots), with `me`'s slot empty.
    fn slots(n: usize) -> Vec<WorldItem> {
        vec![WorldItem::default(); n]
    }

    #[test]
    fn falling_item_gains_gravity_and_caps_at_seven() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let mut me = item(&mut env, 2, Vec2::new(1000.0, 1000.0));
        let mut others = slots(2);
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert_eq!(me.velocity.y, 0.1f32);
        for _ in 0..200 {
            update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        }
        assert_eq!(me.velocity.y, 7.0);
        assert_eq!(me.time_since_item_spawned, 201);
    }

    #[test]
    fn no_gravity_item_decays_and_snaps_small_speeds() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let t = ITEM_NO_GRAVITY.entries[0].0;
        let mut me = item(&mut env, t, Vec2::new(1000.0, 1000.0));
        me.velocity = Vec2::new(1.0, 0.0);
        let mut others = slots(2);
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert_eq!(me.velocity.x, 0.95f32);
        assert_eq!(me.velocity.y, 0.0);
        for _ in 0..100 {
            update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        }
        assert_eq!(me.velocity.x, 0.0);
    }

    #[test]
    fn near_zero_compares_the_float_as_a_double() {
        assert!(near_zero_double(0.099));
        assert!(!near_zero_double(0.1));
        assert!(near_zero_double(-0.099));
        assert!(!near_zero_double(-0.1));
    }

    #[test]
    fn tile_coordinates_shift_arithmetically() {
        assert_eq!(Vec2::new(-17.0, 0.0).tile_coords(), (-2, 0));
        assert_eq!(Vec2::new(31.9, 16.0).tile_coords(), (1, 1));
    }

    #[test]
    fn wet_item_takes_the_wet_gravity_and_its_timer() {
        let mut env = FakeEnv::new(NET_SINGLE);
        env.wet = (true, false, false);
        let mut me = item(&mut env, 2, Vec2::new(1000.0, 1000.0));
        let mut others = slots(2);
        let mut lock = 0;
        // The gravity is read before the move, so the first tick still falls at 0.1.
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert!(me.wet);
        assert_eq!(me.wet_count, 19);
        assert_eq!(me.velocity.y, 0.1f32);
        assert!(env.has(Effect::Presentation(Presentation::WetEnter { lava: false, honey: false, shimmer: false })));
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert_eq!(me.wet_count, 18);
        assert_eq!(me.velocity.y, 0.1f32 + 0.08f32);
        assert_eq!(env.effects.iter().filter(|e| matches!(e, Effect::Presentation(Presentation::WetEnter { .. }))).count(), 1);
    }

    #[test]
    fn combining_moves_the_stack_and_empties_the_other_slot() {
        let mut env = FakeEnv::new(NET_SINGLE);
        // A feather (8) passively stacks in the world (not a tile, not ammo, not consumable).
        let mut me = item(&mut env, 8, Vec2::new(1000.0, 1000.0));
        me.inner.stack = 10;
        let mut other = item(&mut env, 8, Vec2::new(1010.0, 1000.0));
        other.inner.stack = 5;
        let mut others = slots(2);
        others[1] = other;
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert!(others[1].is_air());
        let stack = me.inner.stack;
        assert_eq!(stack, 15);
        // Lerp from the other (1010) toward me (1000) by 5/15: 1010 + (1000 - 1010) / 3.
        assert!((me.position.x - 1006.6666).abs() < 0.01, "x = {}", me.position.x);
    }

    #[test]
    fn fairy_item_despawns_after_three_hundred_ticks() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let mut me = item(&mut env, 4143, Vec2::new(1000.0, 1000.0));
        me.time_since_item_spawned = 301;
        let mut others = slots(2);
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert!(!me.active());
        assert!(env.has(Effect::Presentation(Presentation::DespawnFairyItem)));
        assert!(env.has(Effect::Net(NetMessage::SyncItem { who: 0 })));
    }

    #[test]
    fn lava_removes_a_common_item() {
        let mut env = FakeEnv::new(NET_SINGLE);
        // Lava is also wet in the game: the wet flags are what keep `lavaWet` set.
        env.lava = true;
        env.wet = (true, false, false);
        let mut me = item(&mut env, 2, Vec2::new(1000.0, 1000.0));
        let mut others = slots(2);
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert!(!me.active());
    }

    #[test]
    fn client_without_loaded_tiles_freezes_the_item() {
        let mut env = FakeEnv::new(NET_CLIENT);
        env.tile_loaded = false;
        let mut me = item(&mut env, 2, Vec2::new(1000.0, 1000.0));
        me.velocity = Vec2::new(2.0, 3.0);
        let mut others = slots(2);
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert_eq!(me.velocity, Vec2::ZERO);
        assert_eq!(me.position, Vec2::new(1000.0, 1000.0));
    }

    #[test]
    fn slot_lock_counts_down_on_the_server_and_is_refused_elsewhere() {
        let mut env = FakeEnv::new(NET_SERVER);
        let mut me = item(&mut env, 2, Vec2::new(1000.0, 1000.0));
        let mut others = slots(2);
        let mut lock = 1;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert_eq!(lock, 0);
        assert!(env.has(Effect::Net(NetMessage::SlotFreed { who: 0 })));

        let mut client = FakeEnv::new(NET_CLIENT);
        let mut me = item(&mut client, 2, Vec2::new(1000.0, 1000.0));
        let mut lock = 1;
        assert_eq!(
            update_item(&mut client, &mut me, &mut others, 0, &mut lock),
            Err(WorldError::SlotLockOffServer)
        );
    }

    #[test]
    fn timers_count_down_and_the_spawn_timer_counts_up() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let mut me = item(&mut env, 2, Vec2::new(1000.0, 1000.0));
        me.grab_delay_time = 3;
        me.time_to_keep_reservation = 2;
        me.enemy_grab_delay_time = 1;
        let mut others = slots(2);
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert_eq!((me.grab_delay_time, me.time_to_keep_reservation, me.enemy_grab_delay_time), (2, 1, 0));
        assert_eq!(me.time_since_item_spawned, 1);
    }

    #[test]
    fn an_unrecoverable_item_outside_the_world_is_removed() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let mut me = item(&mut env, 2, Vec2::new(-5000.0, 100.0));
        let mut others = slots(2);
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert!(!me.active());
    }

    #[test]
    fn a_recoverable_item_outside_the_world_returns_to_the_local_spawn() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let t = RECOVERABLE_IMPORTANT_ITEM.entries[0].0;
        let mut me = item(&mut env, t, Vec2::new(-5000.0, 100.0));
        let mut others = slots(2);
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        // Local spawn (50, 60): centre (50 * 16 + 8, 60 * 16 + 8), position = centre - 8.
        assert_eq!(me.position, Vec2::new(800.0, 960.0));
        assert_eq!(me.velocity, Vec2::ZERO);
        assert!(me.active());
    }

    #[test]
    fn shimmered_neighbours_push_each_other_apart() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let mut me = item(&mut env, 2, Vec2::new(1000.0, 1000.0));
        me.shimmered = true;
        let mut other = item(&mut env, 2, Vec2::new(1010.0, 1000.0));
        other.shimmered = true;
        // Another player's reservation keeps the two from combining into one stack.
        other.player_reserved_for = 1;
        let mut others = slots(2);
        others[1] = other;
        let mut lock = 0;
        update_item(&mut env, &mut me, &mut others, 0, &mut lock).unwrap();
        assert!(me.velocity.x < 0.0);
        assert!(others[1].velocity.x > 0.0);
    }

    #[test]
    fn the_spawn_ownership_grab_delays_are_set_in_single_player() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let mut me = item(&mut env, 2, Vec2::new(1000.0, 1000.0));
        apply_spawn_ownership_for_test(&mut env, &mut me, NewItemOwnership::GrabDelayForAllPlayers, 0);
        assert_eq!((me.grab_delay_time, me.grab_delay_player), (DEFAULT_GRAB_DELAY, NO_PLAYER));
    }

    fn apply_spawn_ownership_for_test(env: &mut FakeEnv, me: &mut WorldItem, owner: NewItemOwnership, local: i32) {
        super::super::world_owner::apply_spawn_ownership(env, me, owner, local).unwrap();
    }
}
