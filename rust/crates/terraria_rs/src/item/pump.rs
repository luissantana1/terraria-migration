//! The resumable world item pump (plans/59 ABI 38, part 1, step 1).
//!
//! `WorldItem.UpdateItem(i)` is split at its managed-facing calls: the two pickup services (`GetPickedUpByMonsters_Special`
//! and `_Money`) and the presentation at the end (`UpdateItem_VisualEffects`). Each split is a command the host runs in
//! managed code, in pristine's order, so a `Main.rand` draw made by a managed body lands between the native draws that
//! come before and after it (the native stream is exported before each command and imported after it).
//!
//! The wet and lava transitions (`WetEnter` / `WetExit`) and the despawn presentations are PRESENTATION yields (step 2a,
//! step 2c): the host runs the dust or sound, which draws `Main.rand`, and the movement resumes after it. The despawn's
//! and the lava death's `TurnToAir` are native and their `SyncItem` is a NET_SEND yield. The voodoo doll's loop (step
//! 2c.3) yields its kill credit and its strike (`STRIKE_NPC`) and its spawn as services and commands, in pristine's order,
//! and draws the town candidate with `Main.rand` natively. A managed-facing call that the phases do not split yet
//! (a shimmer effect, a net message other than `SlotFreed` and `SyncItem`, `get_shimmered`, a client's voodoo owner
//! search) is trapped by [`Guard`]: the step fails with [`ITEM_ERR_UNSUPPORTED`] and commits nothing (the state is a copy, and the
//! caller restores the table and `Main.rand` from its pre-tick copy). Those paths stay on the synchronous `update_item`
//! until their phases exist. `SlotFreed` and `SyncItem` are NET_SEND yields: [`net_command_effect`] decodes them for the
//! host; [`presentation_command_effect`] decodes a PRESENTATION.
//!
//! The rows a multi-command update writes (its own, and the stacks it merges into) are kept in [`ItemState::dirty`]; the
//! host writes back only those rows.
//!
//! The item being updated is taken out of `items` (its slot is air) for the whole multi-command update, and put back when
//! the entry is DONE. The table is the caller's (`Main.item`); the pump never repacks it.

use super::stacking::ItemLookups;
use super::world::{
    ITEM_TABLE_ROWS, check_in_world, lava_plain_dies, move_in_world_after_wet, move_in_world_to_wet,
    combine_applies, combine_next_merge, despawn_plan, shimmer_light, shimmer_motion, shimmer_sparkle_due, shimmer_time_step,
    try_fill_bucket, try_granting_make_a_wish_set, Effect, ItemRowSet, ItemTable,
    NetMessage, Presentation, Vec2, WorldEnv,
    WorldError, WorldItem, NET_CLIENT, NET_SERVER, NET_SINGLE, NO_PLAYER, NPC_SWIDTH,
};
use super::world_ffi::{effect_from_c, effect_to_c, world_error_code, EffectC, ItemRowView, ItemWorldInput, WorldItemC};
use super::world_native::{install_npc_view, install_pending_transfers, install_player_view, NativeItemEnv, NoManagedBodies, NpcRow, PlayerRow, NPC_VIEW_CAP, PENDING_TRANSFER_WORDS, PLAYER_VIEW_CAP};
use super::world_owner::{item_hitbox, pull_distance, PlayerGrabFlags, PlayerPickupView};
use super::world_voodoo::{npc_bit_count, set_npc_bit, take_npc_nth, NpcStrikeEnv, VOODOO_NPC_SLOTS, VOODOO_NPC_WORDS};
use crate::item_record::ItemRecord;
use crate::npc::{NpcRng, NPC_CMD_CALL, NPC_CMD_DONE, NPC_CMD_NET_SEND, NPC_CMD_PRESENTATION, NPC_CMD_SERVICE, NPC_CMD_SOUND, NPC_CMD_STRIKE_NPC};

/// The state layout version. Bump with any change to [`ItemState`] or [`ItemHostResult`].
pub const ITEM_STATE_VERSION: u32 = 3;
/// The most steps one item update may take (a guard against a host that resumes forever).
pub const ITEM_MAX_STEPS: i32 = 64;
/// The steps of one `GrabItems` call (see `grab_advance`).
pub const GRAB_MAX_STEPS: i32 = 4096;

/// Error codes (negative). The physics' own errors are [`world_error_code`] (`-200 - k`).
pub const ITEM_ERR_BAD_ARGUMENT: i32 = -1;
pub const ITEM_ERR_BAD_STATE: i32 = -3;
pub const ITEM_ERR_BAD_HOST: i32 = -4;
pub const ITEM_ERR_RNG: i32 = -5;
pub const ITEM_ERR_TABLE: i32 = -6;
/// A managed-facing call with no yield point yet (see the module doc). Nothing was committed.
pub const ITEM_ERR_UNSUPPORTED: i32 = -8;
/// A panic inside the step (the host restores the table from its pre-tick copy).
pub const ITEM_ERR_PANIC: i32 = -7;
/// The host has more NPC slots than the voodoo candidate set holds ([`VOODOO_NPC_SLOTS`]).
pub const ITEM_ERR_NPC_CAP: i32 = -10;

/// Command kinds: the NPC kinds the player pump reuses (`npc.rs`), so one host dispatcher serves both.
pub const ITEM_CMD_DONE: u16 = NPC_CMD_DONE;
pub const ITEM_CMD_PRESENTATION: u16 = NPC_CMD_PRESENTATION;
pub const ITEM_CMD_SOUND: u16 = NPC_CMD_SOUND;
pub const ITEM_CMD_NET_SEND: u16 = NPC_CMD_NET_SEND;
pub const ITEM_CMD_SERVICE: u16 = NPC_CMD_SERVICE;
pub const ITEM_CMD_CALL: u16 = NPC_CMD_CALL;
/// `NPC.StrikeNPCNoInteraction`: the voodoo doll's strike (`ints[0]` npc, `ints[1]` damage, `ints[2]` hit direction,
/// `ints[3]` 1, `ints[4]` crit 0, `floats[0]` knockback).
pub const ITEM_CMD_STRIKE_NPC: u16 = NPC_CMD_STRIKE_NPC;

/// Service ids (`ints[0]` of an `ITEM_CMD_SERVICE`).
pub const ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL: i32 = 1;
pub const ITEM_SERVICE_MONSTER_PICKUPS_MONEY: i32 = 2;
pub const ITEM_SERVICE_GET_SHIMMERED: i32 = 3;
pub const ITEM_SERVICE_VISUAL_EFFECTS: i32 = 4;
/// `Main.BestiaryTracker.Kills.RegisterKill(Main.npc[ints[1]])`.
pub const ITEM_SERVICE_REGISTER_KILL: i32 = 5;
/// `NPC.SpawnWOF(floats[0], floats[1])`.
pub const ITEM_SERVICE_SPAWN_WOF: i32 = 6;
/// `Player.CanPullItem(item, Player.ItemSpace(item))` for player `ints[1]` (a temporary read service: the inventory is
/// managed until ABI 39's native `ItemSpace`). The host answers with `bool_value` (1 = pull). Asked only for the players
/// that are active and not dead, in slot order, as pristine's `FindOwner` asks them.
pub const ITEM_SERVICE_CAN_PULL_ITEM: i32 = 7;

/// Item units are numbered on from the player's 42 (D6): unit 43 starts at entry 43 * 16 = 688. The physics is unit 49
/// (`world_item_physics`) and the owner is unit 50 (`world_item_owner`).
pub const ITEM_UNIT_BASE: i32 = 43;
pub const ITEM_UNIT_WORLD_PHYSICS: i32 = 49;
pub const ITEM_UNIT_WORLD_OWNER: i32 = 50;
pub const ITEM_ENTRY_SPAN: i32 = 16;

/// The entry id of unit `unit`, entry `n` (16 per unit).
pub const fn item_entry(unit: i32, n: i32) -> i32 {
    unit * ITEM_ENTRY_SPAN + n
}

/// `WorldItem.UpdateItem(i)`: unit 49, entry 0.
pub const ITEM_ENTRY_UPDATE_ITEM: i32 = item_entry(ITEM_UNIT_WORLD_PHYSICS, 0);

/// `WorldItem.FindOwner(forceAssignToServer)`: unit 50, entry 0. `ints[0]` is the slot, `ints[1]` the force flag.
pub const ITEM_ENTRY_FIND_OWNER: i32 = item_entry(ITEM_UNIT_WORLD_OWNER, 0);

/// `Player.GrabItems(i)` (plan 72 10b-8): unit 50, entry 1; see `world_grab.rs`. The player's data are the entry's arguments.
pub const ITEM_ENTRY_GRAB_ITEMS: i32 = item_entry(ITEM_UNIT_WORLD_OWNER, 1);

/// Item CALL ids own their space from 2000 (plan 59 D6). The player's CALL ids are 1..=999 (its entry base is 1000)
/// and grow from 851; `player_and_item_call_ids_do_not_overlap` pins the two spaces apart.
pub const ITEM_CALL_BASE: i32 = 2000;

/// The unit of an item entry, or `None` for an id that no item unit owns.
pub fn route_unit(entry: i32) -> Option<i32> {
    if entry < item_entry(ITEM_UNIT_BASE, 0) {
        return None;
    }
    let unit = entry / ITEM_ENTRY_SPAN;
    let known = matches!(unit, ITEM_UNIT_WORLD_PHYSICS | ITEM_UNIT_WORLD_OWNER);
    known.then_some(unit)
}

// Phases of the physics entry. Each one is a point the pump yields or resumes at.
const PH_HEAD: u16 = 0;
const PH_SPECIAL_DONE: u16 = 1;
const PH_MONEY_DONE: u16 = 2;
const PH_VISUAL_DONE: u16 = 3;
/// `SlotFreed` sent: the rest of HEAD (active, gravity, shimmer, combining) follows.
const PH_SLOT_FREED_DONE: u16 = 4;
/// The `WetEnter` / `WetExit` presentation ran: the rest of the movement follows (`body_after_wet`).
const PH_WET_ENTER_DONE: u16 = 5;
const PH_WET_EXIT_DONE: u16 = 6;
/// The despawn presentation ran: `TurnToAir` (native), then the SyncItem NET_SEND.
const PH_DESPAWN_PRESENTED: u16 = 7;
/// The SyncItem was sent: the visual service ends the physics.
const PH_DESPAWN_SYNCED: u16 = 8;
/// The shimmer sparkle ran: the shimmer light, then the shimmer's motion and time.
const PH_SHIMMER_SPARKLE_DONE: u16 = 9;
/// The shimmer light ran: the shimmer's motion and time (`GetShimmered` is a service when due).
const PH_SHIMMER_LIGHT_DONE: u16 = 10;
/// `GetShimmered` ran (the item may have changed): the tail of HEAD (combining, then the special pickup and the body).
const PH_SHIMMER_GET_DONE: u16 = 11;
/// The lava death's SyncItem was sent (a plain item): the world check and the despawn follow.
const PH_LAVA_SYNCED: u16 = 12;
/// The voodoo doll's SyncItem was sent: the bunny scan follows.
const PH_VOODOO_SYNCED: u16 = 13;
/// The kill credit of a voodoo strike ran: the strike follows.
const PH_VOODOO_KILL_DONE: u16 = 14;
/// The voodoo strike ran: the bunny's spawn (or the next town strike) follows.
const PH_VOODOO_STRUCK: u16 = 15;
/// The bunny's `SpawnWOF` ran: the bunny scan continues.
const PH_VOODOO_WOF_DONE: u16 = 16;
/// The client voodoo's owner is sent (`FindOwner(true)` on a client): the rest of the physics follows.
const PH_OWNER_SENT: u16 = 17;
/// `FindOwner` (the owner entry): the start, the scan's CanPullItem answer, and the three NET_SEND yields that end it.
const PH_OWNER_BEGIN: u16 = 18;
const PH_OWNER_PULL: u16 = 19;
const PH_OWNER_TO_SERVER_SENT: u16 = 20;
const PH_OWNER_TO_PLAYER_SENT: u16 = 21;
const PH_OWNER_RESERVE_SENT: u16 = 22;
/// The combine's SyncItem of `me` was sent: the merged row's SyncItem follows (`scratch[1]`).
const PH_COMBINE_ME_SENT: u16 = 23;
/// The merged row's SyncItem was sent: the combine scan goes on.
const PH_COMBINE_OTHER_SENT: u16 = 24;

/// One command for the host. Same layout as `NpcCommand` (the kinds are shared), without the packing.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemCommand {
    pub kind: u16,
    pub reserved: u16,
    pub ints: [i32; 8],
    pub floats: [f32; 8],
}

impl ItemCommand {
    pub fn new(kind: u16) -> Self {
        ItemCommand { kind, reserved: 0, ints: [0; 8], floats: [0.0; 8] }
    }
}

/// A NET_SEND command carrying one net effect: `ints[0]` the effect kind (`world_ffi::EFFECT_*`), `ints[1..5]` its ints,
/// `floats[0..3]` its floats (the [`EffectC`] layout).
pub fn net_send(e: Effect) -> ItemCommand {
    effect_command(ITEM_CMD_NET_SEND, e)
}

/// The effect of a NET_SEND command, or `None` for another kind or an effect kind this build does not know.
pub fn net_command_effect(c: &ItemCommand) -> Option<Effect> {
    command_effect(c, ITEM_CMD_NET_SEND)
}

/// A PRESENTATION command: the managed side runs the presentation (dust, sound, light) and draws `Main.rand` inside it.
/// Same layout as [`net_send`].
pub fn presentation_command(p: Presentation) -> ItemCommand {
    effect_command(ITEM_CMD_PRESENTATION, Effect::Presentation(p))
}

/// The presentation of a PRESENTATION command, or `None`.
pub fn presentation_command_effect(c: &ItemCommand) -> Option<Presentation> {
    match command_effect(c, ITEM_CMD_PRESENTATION)? {
        Effect::Presentation(p) => Some(p),
        _ => None,
    }
}

fn effect_command(kind: u16, e: Effect) -> ItemCommand {
    let o = effect_to_c(e);
    let mut c = ItemCommand::new(kind);
    c.ints[0] = o.kind;
    c.ints[1..5].copy_from_slice(&o.i);
    c.floats[..3].copy_from_slice(&o.f);
    c
}

fn command_effect(c: &ItemCommand, kind: u16) -> Option<Effect> {
    if c.kind != kind {
        return None;
    }
    let mut o = EffectC { kind: c.ints[0], i: [0; 4], f: [0.0; 3] };
    o.i.copy_from_slice(&c.ints[1..5]);
    o.f.copy_from_slice(&c.floats[..3]);
    effect_from_c(&o)
}

/// The resumable state of one item update. `rng` is the native stream after the last step (the host imports it before
/// each command and exports it back). `item` is the item being updated, in its mirror. `scratch_f` carries the locals
/// that cross a yield: gravity, the fall cap and the wet velocity.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ItemState {
    pub version: u32,
    pub phase: u16,
    pub waiting: u16,
    pub entry: i32,
    pub steps: i32,
    /// `Main.timeItemSlotCannotBeReusedFor[i]`.
    pub slot_lock: i32,
    pub scratch: [i32; 8],
    pub scratch_f: [f32; 8],
    pub rng: NpcRng,
    pub item: WorldItemC,
    /// The rows written so far by this update (the item's own row, and the stacks it merged into). Cleared by the host
    /// after it writes them back at DONE.
    pub dirty: ItemRowSet,
    /// The voodoo doll's loop (`WorldItem.VoodooDollLavaDeath`), the locals that cross its yields.
    pub voodoo: VoodooLoop,
    /// `FindOwner`'s scan, the locals that cross its CanPullItem yields.
    pub owner: OwnerLoop,
    /// Fix 2 (`GrabItems`): the player-inventory view rows changed since the host last wrote them back (`grab_pickup.rs`).
    /// Last field, so the older offsets do not move.
    pub grab_inv: super::grab_pickup::InvDirty,
}

/// `FindOwner`'s locals: the force flag, the reservation at the start (`num`), the scan's cursor, the best player so far
/// (`num2`, 255 for none), the best distance (`num3`), and the answer of the CanPullItem service in flight.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OwnerLoop {
    pub force: i32,
    pub reserved: i32,
    pub cursor: i32,
    pub best: i32,
    pub dist: f32,
    pub answer: i32,
}

/// The voodoo loop's locals: the town candidate set, the bunny scan's cursor, the stack left to spend, whether a bunny was
/// struck, and the strike in flight.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoodooLoop {
    /// One bit per NPC slot: the town candidates still to be struck (the direct run's `list`), in slot order.
    pub candidates: [u32; VOODOO_NPC_WORDS],
    /// The next NPC slot the bunny scan reads.
    pub cursor: i32,
    /// `num`: the stack left to spend.
    pub num: i32,
    /// `flag`: a bunny was struck (the town strikes follow only then).
    pub bunny_struck: i32,
    /// The NPC struck in flight.
    pub target: i32,
    /// The strike's hit direction, read before its kill credit.
    pub direction: i32,
    /// 1 for a town strike (no spawn follows it).
    pub town: i32,
}

impl Default for ItemState {
    fn default() -> Self {
        ItemState {
            version: 0,
            phase: 0,
            waiting: ITEM_CMD_DONE,
            entry: 0,
            steps: 0,
            slot_lock: 0,
            scratch: [0; 8],
            scratch_f: [0.0; 8],
            rng: NpcRng::default(),
            item: WorldItemC::from_item(&WorldItem::default()),
            dirty: ItemRowSet::default(),
            voodoo: VoodooLoop::default(),
            owner: OwnerLoop::default(),
            grab_inv: super::grab_pickup::InvDirty::default(),
        }
    }
}

/// The host's answer to a command: the native stream after the host's work (always), and the item after it (when the
/// command changed it, `record_changed` = 1).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ItemHostResult {
    pub status: i32,
    pub int_value: i32,
    pub float_value: f32,
    pub bool_value: u8,
    pub record_changed: u8,
    pub reserved: [u8; 2],
    pub ints: [i32; 8],
    pub floats: [f32; 8],
    pub item: WorldItemC,
    pub rng: NpcRng,
}

impl Default for ItemHostResult {
    fn default() -> Self {
        ItemHostResult {
            status: 0,
            int_value: 0,
            float_value: 0.0,
            bool_value: 0,
            record_changed: 0,
            reserved: [0; 2],
            ints: [0; 8],
            floats: [0.0; 8],
            item: WorldItemC::from_item(&WorldItem::default()),
            rng: NpcRng::default(),
        }
    }
}

/// The stream the physics draws `Main.rand` from. The host's env owns it; the pump moves it in and out of the state.
pub trait ItemStream {
    fn export_rng(&self) -> NpcRng;
    fn import_rng(&mut self, rng: &NpcRng) -> Result<(), i32>;
    /// A failure the env recorded during the step (a read it cannot answer): the step commits nothing. `None` for an env
    /// that never fails.
    fn fault(&self) -> Option<i32> {
        None
    }
}

/// The env the physics sees during a step. Managed-facing calls are trapped (the step then fails); everything else
/// delegates. A trapped call never reaches the host env.
pub struct Guard<'a, E> {
    env: &'a mut E,
    fault: Option<i32>,
}

impl<'a, E> Guard<'a, E> {
    fn trap(&mut self) {
        self.fault.get_or_insert(ITEM_ERR_UNSUPPORTED);
    }
}

impl<'a, E: ItemLookups> ItemLookups for Guard<'a, E> {
    fn proj_hook(&self, id: i32) -> bool {
        self.env.proj_hook(id)
    }
    fn vanity_pet(&self, buff: i32) -> bool {
        self.env.vanity_pet(buff)
    }
    fn light_pet(&self, buff: i32) -> bool {
        self.env.light_pet(buff)
    }
}

impl<'a, E: NpcStrikeEnv> NpcStrikeEnv for Guard<'a, E> {
    fn max_npcs(&self) -> i32 {
        self.env.max_npcs()
    }
    fn npc_active(&self, index: i32) -> bool {
        self.env.npc_active(index)
    }
    fn npc_type(&self, index: i32) -> i32 {
        self.env.npc_type(index)
    }
    fn npc_direction(&self, index: i32) -> i32 {
        self.env.npc_direction(index)
    }
    fn npc_is_town_like(&self, index: i32) -> bool {
        self.env.npc_is_town_like(index)
    }
    fn npc_valid_for_kill_credit(&self, index: i32) -> bool {
        self.env.npc_valid_for_kill_credit(index)
    }
    // The voodoo doll's strikes, kill credit and spawn are yields (`voodoo_*`): a direct call through the guard is trapped.
    fn register_kill(&mut self, _index: i32) {
        self.trap()
    }
    fn strike_npc_no_interaction(&mut self, _index: i32, _damage: i32, _knockback: f32, _hit_direction: i32) {
        self.trap()
    }
    fn spawn_wof(&mut self, _x: f32, _y: f32) {
        self.trap()
    }
}

impl<'a, E: WorldEnv> WorldEnv for Guard<'a, E> {
    fn net_mode(&self) -> i32 {
        self.env.net_mode()
    }
    fn my_player(&self) -> i32 {
        self.env.my_player()
    }
    fn expert_mode(&self) -> bool {
        self.env.expert_mode()
    }
    fn game_update_count(&self) -> i32 {
        self.env.game_update_count()
    }
    fn day_time(&self) -> bool {
        self.env.day_time()
    }
    fn remix_world(&self) -> bool {
        self.env.remix_world()
    }
    fn world_surface(&self) -> bool {
        self.env.world_surface()
    }
    fn raining(&self) -> bool {
        self.env.raining()
    }
    fn max_raining(&self) -> f32 {
        self.env.max_raining()
    }
    fn day_rate(&self) -> i32 {
        self.env.day_rate()
    }
    fn dd2_ongoing(&self) -> bool {
        self.env.dd2_ongoing()
    }
    fn local_spawn(&self) -> (i32, i32) {
        self.env.local_spawn()
    }
    fn world_spawn(&self) -> (i32, i32) {
        self.env.world_spawn()
    }
    fn rand(&mut self, max: i32) -> i32 {
        self.env.rand(max)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        self.env.rand_range(min, max)
    }
    fn rand_float(&mut self) -> f32 {
        self.env.rand_float()
    }
    fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool {
        self.env.in_world(x, y, fluff)
    }
    fn tile_loaded(&self, x: i32, y: i32) -> bool {
        self.env.tile_loaded(x, y)
    }
    fn tile_liquid(&self, x: i32, y: i32) -> i32 {
        self.env.tile_liquid(x, y)
    }
    fn tile_shimmer(&self, x: i32, y: i32) -> bool {
        self.env.tile_shimmer(x, y)
    }
    fn wall_allows_wind(&self, x: i32, y: i32) -> bool {
        self.env.wall_allows_wind(x, y)
    }
    fn surface_for_atmospherics(&self, x: i32, y: i32) -> bool {
        self.env.surface_for_atmospherics(x, y)
    }
    fn lava_collision(&self, position: Vec2, width: i32, height: i32) -> bool {
        self.env.lava_collision(position, width, height)
    }
    fn wet_collision(&self, position: Vec2, width: i32, height: i32) -> (bool, bool, bool) {
        self.env.wet_collision(position, width, height)
    }
    fn conveyor_belt(&self, position: &mut Vec2, width: i32, height: i32, velocity: &mut Vec2) -> bool {
        self.env.conveyor_belt(position, width, height, velocity)
    }
    fn tile_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32) -> Vec2 {
        self.env.tile_collision(position, velocity, width, height)
    }
    fn slope_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, gravity: f32) -> [f32; 4] {
        self.env.slope_collision(position, velocity, width, height, gravity)
    }
    fn can_shimmer(&self, record: &ItemRecord) -> bool {
        self.env.can_shimmer(record)
    }
    fn set_defaults(&mut self, record: &mut ItemRecord, item_type: i32) {
        self.env.set_defaults(record, item_type)
    }
    fn closest_player(&self, position: Vec2, width: i32, height: i32) -> i32 {
        self.env.closest_player(position, width, height)
    }
    fn player_zone_desert(&self, player: i32) -> bool {
        self.env.player_zone_desert(player)
    }
    fn effect(&mut self, _effect: Effect) {
        self.trap()
    }
    fn monster_pickups_special(&mut self, _item: &mut WorldItem) {
        self.trap()
    }
    fn monster_pickups_money(&mut self, _item: &mut WorldItem) {
        self.trap()
    }
    fn get_shimmered(&mut self, _item: &mut WorldItem) {
        self.trap()
    }
    fn visual_effects(&mut self, _item: &WorldItem) {
        self.trap()
    }
    fn player_pickup(&self, player: i32, item: &WorldItem) -> PlayerPickupView {
        self.env.player_pickup(player, item)
    }
    // The physics never asks for the pull check (the owner entry yields it as a SERVICE): a direct call is trapped.
    fn can_pull_item(&mut self, _player: i32, _item: &WorldItem) -> bool {
        self.trap();
        false
    }
    fn player_active(&self, player: i32) -> bool {
        self.env.player_active(player)
    }
    fn hopper_in_range(&self, item: &WorldItem) -> bool {
        self.env.hopper_in_range(item)
    }
    fn pending_transfer_involving(&self, item: &WorldItem) -> bool {
        self.env.pending_transfer_involving(item)
    }
}

fn yield_at(s: &mut ItemState, phase: u16, c: ItemCommand) -> Result<ItemCommand, i32> {
    s.phase = phase;
    s.waiting = c.kind;
    Ok(c)
}

/// The locals that cross a yield (`scratch_f`): gravity, the fall cap and the wet velocity.
fn stash(s: &mut ItemState, gravity: f32, max_fall_speed: f32, wet_velocity: Vec2) {
    s.scratch_f[0] = gravity;
    s.scratch_f[1] = max_fall_speed;
    s.scratch_f[2] = wet_velocity.x;
    s.scratch_f[3] = wet_velocity.y;
}

fn finish(s: &mut ItemState) -> Result<ItemCommand, i32> {
    s.waiting = ITEM_CMD_DONE;
    Ok(ItemCommand::new(ITEM_CMD_DONE))
}

fn service(id: i32) -> ItemCommand {
    let mut c = ItemCommand::new(ITEM_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn world_err(e: WorldError) -> i32 {
    world_error_code(e)
}


/// Phase HEAD: `UpdateItem` up to the pickups, then the being-grabbed branch.
fn head<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    if s.slot_lock > 0 {
        if g.net_mode() != NET_SERVER {
            return Err(world_err(WorldError::SlotLockOffServer));
        }
        s.slot_lock -= 1;
        if s.slot_lock == 0 {
            // `NetMessage.SendData(SlotFreed)`: the rest of HEAD runs after the host sends it.
            return yield_at(s, PH_SLOT_FREED_DONE, net_send(Effect::Net(NetMessage::SlotFreed { who: me.who_am_i })));
        }
    }
    head_rest(g, s, me, items)
}

/// HEAD after the slot lock: the activity check, the fall state, the shimmer, and the combining.
fn head_rest<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    if !me.active() {
        return finish(s);
    }
    if me.instanced && g.net_mode() == NET_SERVER {
        me.turn_to_air(g);
        return Err(world_err(WorldError::InstancedOnServer));
    }

    let mut gravity: f32 = 0.1;
    let mut max_fall_speed: f32 = 7.0;
    if g.net_mode() == NET_CLIENT {
        let (tx, ty) = me.bottom().tile_coords();
        if !g.tile_loaded(tx, ty) {
            gravity = 0.0;
            me.velocity = Vec2::ZERO;
            if me.instanced && g.game_update_count() % 10 == 0 {
                g.effect(Effect::Net(NetMessage::TileSectionRequest { x: tx / 200, y: ty / 150 }));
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

    if me.being_grabbed {
        stash(s, gravity, max_fall_speed, wet_velocity);
        return body(g, s, me, items);
    }
    if me.inner.type_ == 205 {
        try_fill_bucket(g, me);
    }
    stash(s, gravity, max_fall_speed, wet_velocity);
    shimmer_begin(g, s, me, items)
}

/// `UpdateShimmer`: a shimmered item draws the sparkle (`Main.rand.Next(30)`), then the sparkle and the light are
/// PRESENTATION yields. The motion and the shimmer time follow (`shimmer_rest`).
fn shimmer_begin<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    if me.shimmered {
        if shimmer_sparkle_due(g) {
            return yield_at(s, PH_SHIMMER_SPARKLE_DONE, presentation_command(Presentation::ShimmerSparkle));
        }
        return shimmer_light_yield(s, me);
    }
    shimmer_rest(g, s, me, items)
}

fn shimmer_light_yield(s: &mut ItemState, me: &WorldItem) -> Result<ItemCommand, i32> {
    yield_at(s, PH_SHIMMER_LIGHT_DONE, presentation_command(shimmer_light(me)))
}

/// The motion and the time of `UpdateShimmer`. `GetShimmered` is a SERVICE yield when the time says it is due.
fn shimmer_rest<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    let mut gravity = s.scratch_f[0];
    shimmer_motion(g, me, &mut gravity);
    s.scratch_f[0] = gravity;
    if shimmer_time_step(g, me).map_err(world_err)? {
        return yield_at(s, PH_SHIMMER_GET_DONE, service(ITEM_SERVICE_GET_SHIMMERED));
    }
    head_tail(g, s, me, items)
}

/// The tail of HEAD after the shimmer: the combining (its SyncItem sends are yields), then the special pickup.
fn head_tail<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    if combine_applies(g, me) {
        s.scratch[0] = (me.who_am_i + 1).max(0);
        return combine_scan(g, s, me, items);
    }
    after_combine(g, s, me, items)
}

/// The combine's scan. Each merge is written to the table, and its SyncItem sends are NET_SEND yields in pristine's order:
/// `me`, then the merged row. A single-player merge sends nothing, so the scan goes on.
fn combine_scan<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    loop {
        let mut cursor = s.scratch[0];
        let merged = combine_next_merge(g, me, items, &mut cursor, &mut s.dirty);
        s.scratch[0] = cursor;
        let Some(other_who) = merged else {
            return after_combine(g, s, me, items);
        };
        if g.net_mode() != NET_SINGLE {
            s.scratch[1] = other_who;
            return yield_at(s, PH_COMBINE_ME_SENT, net_send(Effect::Net(NetMessage::SyncItem { who: me.who_am_i })));
        }
    }
}

/// The combine's merged row: its SyncItem is the second send of the merge.
fn combine_other_sent(s: &mut ItemState) -> Result<ItemCommand, i32> {
    let who = s.scratch[1];
    yield_at(s, PH_COMBINE_OTHER_SENT, net_send(Effect::Net(NetMessage::SyncItem { who })))
}

/// After the combining: the special pickup (or straight to the body).
fn after_combine<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    if me.enemy_grab_delay_time == 0 && me.player_reserved_for == g.my_player() {
        return yield_at(s, PH_SPECIAL_DONE, service(ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL));
    }
    after_special(g, s, me, items)
}

/// After `GetPickedUpByMonsters_Special`: the coin's money pickup in expert mode, then the body.
fn after_special<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    if g.expert_mode() && me.is_a_coin() {
        return yield_at(s, PH_MONEY_DONE, service(ITEM_SERVICE_MONSTER_PICKUPS_MONEY));
    }
    body(g, s, me, items)
}

/// Movement, then the presentation service (`UpdateItem_VisualEffects`) that ends the physics. A wet transition with a
/// presentation yields it first; the rest of the movement runs in `body_after_wet` after the host ran it.
fn body<E: WorldEnv, T: ItemTable + ?Sized>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, items: &mut T) -> Result<ItemCommand, i32> {
    let [gravity, max_fall_speed, wx, wy] = [s.scratch_f[0], s.scratch_f[1], s.scratch_f[2], s.scratch_f[3]];
    if me.being_grabbed {
        let wet_velocity = Vec2 { x: wx, y: wy };
        me.wet = false;
        me.wet_count = 0;
        me.lava_wet = false;
        me.honey_wet = false;
        me.shimmer_wet = false;
        me.being_grabbed = false;
        me.on_conveyor = false;
        me.apply_movement(wet_velocity);
        return yield_at(s, PH_VISUAL_DONE, service(ITEM_SERVICE_VISUAL_EFFECTS));
    }
    if let Some(p) = move_in_world_to_wet(g, me, items, gravity, max_fall_speed) {
        let phase = if matches!(p, Presentation::WetEnter { .. }) { PH_WET_ENTER_DONE } else { PH_WET_EXIT_DONE };
        return yield_at(s, phase, presentation_command(p));
    }
    body_after_wet(g, s, me, false)
}

/// After the wet transition: the rest of `MoveInWorld`, the make-a-wish set, the lava death, then the world check and
/// the despawn (`world_tail`). `entered` is set after a `WetEnter` presentation ran.
fn body_after_wet<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem, entered: bool) -> Result<ItemCommand, i32> {
    let gravity = s.scratch_f[0];
    let mut wet_velocity = Vec2 { x: s.scratch_f[2], y: s.scratch_f[3] };
    move_in_world_after_wet(g, me, gravity, &mut wet_velocity, entered);
    if me.inner.type_ == 74 {
        try_granting_make_a_wish_set(g, me);
    }
    if me.lava_wet {
        return lava_begin(g, s, me);
    }
    world_tail(g, s, me)
}

/// The world check and the despawn, then the presentation service (the end of the body).
fn world_tail<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    check_in_world(g, me);
    match despawn_plan(g, me) {
        Some(p) => yield_at(s, PH_DESPAWN_PRESENTED, presentation_command(p)),
        None => yield_at(s, PH_VISUAL_DONE, service(ITEM_SERVICE_VISUAL_EFFECTS)),
    }
}

/// `WorldItem.CheckLavaDeath` through the pump. A plain item dies natively and its SyncItem is a NET_SEND yield. A voodoo
/// doll dies the same way, then its loop runs (`voodoo_scan`). A client's voodoo does not die here: it sends its owner
/// (`FindOwner(true)` on a client, the NET_SEND yield `PH_OWNER_SENT`), then the tail.
fn lava_begin<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    if me.player_reserved_for != g.my_player() || me.is_air() {
        return world_tail(g, s, me);
    }
    if me.inner.type_ == 267 {
        if g.net_mode() == NET_CLIENT {
            // `FindOwner(true)` on a client: the grab reservation is dropped and the owner is sent. An instanced item, or
            // one with no owner, is left as it is (pristine's early outs).
            me.time_to_keep_reservation = 0;
            if me.instanced || me.player_reserved_for == NO_PLAYER {
                return world_tail(g, s, me);
            }
            me.player_reserved_for = NO_PLAYER;
            let owner = NetMessage::OwnerToServer { who: me.who_am_i, force_assign: true };
            return yield_at(s, PH_OWNER_SENT, net_send(Effect::Net(owner)));
        }
        s.voodoo.num = me.inner.stack;
        me.turn_to_air(g);
        return yield_at(s, PH_VOODOO_SYNCED, net_send(Effect::Net(NetMessage::SyncItem { who: me.who_am_i })));
    }
    if lava_plain_dies(me) {
        me.turn_to_air(g);
        return yield_at(s, PH_LAVA_SYNCED, net_send(Effect::Net(NetMessage::SyncItem { who: me.who_am_i })));
    }
    world_tail(g, s, me)
}

/// One strike command: `NPC.StrikeNPCNoInteraction(damage, 10, hitDirection)`, the crit flag is off.
fn strike_command(npc: i32, damage: i32, hit_direction: i32) -> ItemCommand {
    let mut c = ItemCommand::new(ITEM_CMD_STRIKE_NPC);
    c.ints[0] = npc;
    c.ints[1] = damage;
    c.ints[2] = hit_direction;
    c.ints[3] = 1;
    c.floats[0] = 10.0;
    c
}

/// The voodoo loop's scan for the next bunny (`Main.npc[i].type == 22`, active, from the cursor on). A bunny strike
/// starts; when none is left, the town strikes start (`voodoo_town_begin`).
fn voodoo_scan<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    if g.max_npcs() as usize > VOODOO_NPC_SLOTS {
        return Err(ITEM_ERR_NPC_CAP);
    }
    while s.voodoo.cursor < g.max_npcs() {
        let i = s.voodoo.cursor;
        s.voodoo.cursor += 1;
        if g.npc_active(i) && g.npc_type(i) == 22 {
            return voodoo_strike_begin(g, s, i, false);
        }
    }
    voodoo_town_begin(g, s, me)
}

/// A voodoo strike on NPC `i`: the hit direction is read first, then the kill credit (a service) when it is valid, then
/// the strike.
fn voodoo_strike_begin<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, i: i32, town: bool) -> Result<ItemCommand, i32> {
    s.voodoo.target = i;
    s.voodoo.town = town as i32;
    s.voodoo.direction = g.npc_direction(i);
    if g.npc_valid_for_kill_credit(i) {
        let mut c = service(ITEM_SERVICE_REGISTER_KILL);
        c.ints[1] = i;
        return yield_at(s, PH_VOODOO_KILL_DONE, c);
    }
    voodoo_strike_yield(s)
}

fn voodoo_strike_yield(s: &mut ItemState) -> Result<ItemCommand, i32> {
    let c = strike_command(s.voodoo.target, 9999, s.voodoo.direction);
    yield_at(s, PH_VOODOO_STRUCK, c)
}

/// After the strike: one stack is spent. A bunny's strike spawns the wall of flesh at the doll; a town strike does not.
fn voodoo_struck<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    s.voodoo.num -= 1;
    if s.voodoo.town != 0 {
        return voodoo_next_town(g, s, me);
    }
    s.voodoo.bunny_struck = 1;
    let mut c = service(ITEM_SERVICE_SPAWN_WOF);
    c.floats[0] = me.position.x;
    c.floats[1] = me.position.y;
    yield_at(s, PH_VOODOO_WOF_DONE, c)
}

/// The town candidates: every active town-like NPC, in slot order, while stack is left. Only after a bunny was struck.
fn voodoo_town_begin<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    if s.voodoo.bunny_struck == 0 {
        return world_tail(g, s, me);
    }
    s.voodoo.candidates = [0; VOODOO_NPC_WORDS];
    if s.voodoo.num > 0 {
        for j in 0..g.max_npcs() {
            if g.npc_active(j) && g.npc_is_town_like(j) {
                set_npc_bit(&mut s.voodoo.candidates, j as usize);
            }
        }
    }
    voodoo_next_town(g, s, me)
}

/// The next town strike: `Main.rand.Next(count)` picks from the remaining candidates (a native draw), and the picked slot
/// leaves the set. The loop ends when the stack or the candidates run out.
fn voodoo_next_town<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    let count = npc_bit_count(&s.voodoo.candidates);
    if s.voodoo.num > 0 && count > 0 {
        let k = g.rand(count);
        let npc = take_npc_nth(&mut s.voodoo.candidates, k).ok_or(ITEM_ERR_BAD_STATE)?;
        return voodoo_strike_begin(g, s, npc as i32, true);
    }
    world_tail(g, s, me)
}

/// The player slots `FindOwner` scans (`for (int i = 0; i < 255; i++)`): slot 255 is the no-player slot.
const OWNER_SCAN_END: i32 = 255;

/// `WorldItem.FindOwner(forceAssignToServer)` through the pump (the owner entry, unit 50). The decision and the scan are
/// native; each active, living player's `CanPullItem` is a SERVICE yield (`PH_OWNER_PULL`), asked in slot order. The
/// NET_SEND messages (`OwnerToServer`, `OwnerToPlayer`, `Reserve`) are yields too.
fn owner_begin<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    if g.net_mode() == NET_SINGLE {
        return Err(world_err(WorldError::FindOwnerSinglePlayer));
    }
    let force = s.owner.force != 0;
    if force {
        me.time_to_keep_reservation = 0;
    }
    if me.instanced || me.time_to_keep_reservation > 0 {
        return finish(s);
    }
    s.owner.reserved = me.player_reserved_for;
    s.owner.best = NO_PLAYER;
    s.owner.cursor = 0;
    s.owner.dist = NPC_SWIDTH as f32;
    if force || me.shimmer_time > 0.0 || (me.grab_delay_time > 0 && me.grab_delay_player == NO_PLAYER) || g.pending_transfer_involving(me) {
        return owner_decide(g, s, me);
    }
    owner_scan(g, s, me)
}

/// The scan from the cursor: the next player that is active and not dead (and not the grab-delay player) is asked
/// `CanPullItem`. When none is left, the hopper check and the decision follow.
fn owner_scan<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    while s.owner.cursor < OWNER_SCAN_END {
        let i = s.owner.cursor;
        s.owner.cursor += 1;
        if me.grab_delay_time > 0 && me.grab_delay_player == i {
            continue;
        }
        let p = g.player_pickup(i, me);
        if !p.active || p.dead {
            continue;
        }
        let mut c = service(ITEM_SERVICE_CAN_PULL_ITEM);
        c.ints[1] = i;
        return yield_at(s, PH_OWNER_PULL, c);
    }
    owner_after_scan(g, s, me)
}

/// The CanPullItem answer of player `cursor - 1`: a pulling player is ranked by its distance, nearest first.
fn owner_pulled<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    let i = s.owner.cursor - 1;
    if s.owner.answer != 0 {
        let p = g.player_pickup(i, me);
        let num4 = pull_distance(&p, me);
        if s.owner.dist > num4 {
            s.owner.dist = num4;
            s.owner.best = i;
        }
    }
    owner_scan(g, s, me)
}

/// After the scan: the best player is dropped when its grab hitbox misses the item and a hopper is in range.
fn owner_after_scan<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    if s.owner.best != NO_PLAYER {
        let p = g.player_pickup(s.owner.best, me);
        let hitbox = p.hitbox.inflate(p.grab_range, p.grab_range);
        if !hitbox.intersects(item_hitbox(me)) && g.hopper_in_range(me) {
            s.owner.best = NO_PLAYER;
        }
    }
    owner_decide(g, s, me)
}

/// The reservation: `OwnerToServer` on a client, `OwnerToPlayer` for a reserved active player, else `ReserveFor` (server).
fn owner_decide<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    let num = s.owner.reserved;
    let num2 = s.owner.best;
    if num2 == num {
        return finish(s);
    }
    if g.net_mode() == NET_CLIENT {
        me.player_reserved_for = NO_PLAYER;
        let owner = NetMessage::OwnerToServer { who: me.who_am_i, force_assign: s.owner.force != 0 };
        return yield_at(s, PH_OWNER_TO_SERVER_SENT, net_send(Effect::Net(owner)));
    }
    if num != g.my_player() && g.player_active(num) {
        me.player_reserved_for = num;
        if me.time_since_reserved >= 0 {
            me.time_since_reserved = -1;
            let m = NetMessage::OwnerToPlayer { who: me.who_am_i, player: num };
            return yield_at(s, PH_OWNER_TO_PLAYER_SENT, net_send(Effect::Net(m)));
        }
        return finish(s);
    }
    // `ReserveFor(num2, 15)`: server only, and an item reserved for an active player is not taken.
    if g.net_mode() != NET_SERVER {
        return Err(world_err(WorldError::ReserveOffServer));
    }
    // Pristine (WorldItem.cs 282-286) asserts "Already reserved for someone else" and returns: nothing changes. Not an error
    // (it aborted the entry into the managed fallback, which then asserted the same; 10b-0a, linked scope: slot 0 is local).
    if me.player_reserved_for != NO_PLAYER && g.player_active(me.player_reserved_for) {
        return finish(s);
    }
    me.player_reserved_for = num2;
    me.time_since_reserved = 0;
    let m = NetMessage::Reserve { who: me.who_am_i, time_to_keep: 15 };
    yield_at(s, PH_OWNER_RESERVE_SENT, net_send(Effect::Net(m)))
}

/// After the despawn presentation: `TurnToAirAndSync` (the air is native, the SyncItem is a NET_SEND yield).
fn despawn_sync<E: WorldEnv>(g: &mut Guard<E>, s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
    me.turn_to_air(g);
    yield_at(s, PH_DESPAWN_SYNCED, net_send(Effect::Net(NetMessage::SyncItem { who: me.who_am_i })))
}

/// The tail counters, then DONE.
fn counters(s: &mut ItemState, me: &mut WorldItem) -> Result<ItemCommand, i32> {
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
    finish(s)
}

/// One step: imports the host's answer (or the start's stream), runs the phase, and commits the state, the item and
/// the stream only on success. On success a DONE step puts the item back in its slot.
fn step<E: WorldEnv + ItemStream, T: ItemTable + ?Sized>(env: &mut E, st: &mut ItemState, host: Option<&ItemHostResult>, items: &mut T) -> Result<ItemCommand, i32> {
    if st.version != ITEM_STATE_VERSION {
        return Err(ITEM_ERR_BAD_STATE);
    }
    if st.steps >= ITEM_MAX_STEPS {
        return Err(ITEM_ERR_BAD_STATE);
    }
    let mut s = *st;
    if s.entry == ITEM_ENTRY_GRAB_ITEMS {
        // `GrabItems` needs the player's view and its pickup queue: it runs only through `trs_item_grab_start` / `_resume`.
        return Err(ITEM_ERR_BAD_STATE);
    }
    if let Some(h) = host {
        s.rng = h.rng;
        s.owner.answer = (h.bool_value != 0) as i32;
        if h.record_changed != 0 {
            s.item = h.item;
        }
    }
    env.import_rng(&s.rng).map_err(|_| ITEM_ERR_RNG)?;
    let mut me = s.item.to_item();
    let mut g = Guard { env, fault: None };
    let phase = match s.phase {
        PH_HEAD => head(&mut g, &mut s, &mut me, items),
        PH_SPECIAL_DONE => after_special(&mut g, &mut s, &mut me, items),
        PH_MONEY_DONE => body(&mut g, &mut s, &mut me, items),
        PH_VISUAL_DONE => counters(&mut s, &mut me),
        PH_SLOT_FREED_DONE => head_rest(&mut g, &mut s, &mut me, items),
        PH_WET_ENTER_DONE => body_after_wet(&mut g, &mut s, &mut me, true),
        PH_WET_EXIT_DONE => body_after_wet(&mut g, &mut s, &mut me, false),
        PH_DESPAWN_PRESENTED => despawn_sync(&mut g, &mut s, &mut me),
        PH_DESPAWN_SYNCED => yield_at(&mut s, PH_VISUAL_DONE, service(ITEM_SERVICE_VISUAL_EFFECTS)),
        PH_SHIMMER_SPARKLE_DONE => shimmer_light_yield(&mut s, &me),
        PH_SHIMMER_LIGHT_DONE => shimmer_rest(&mut g, &mut s, &mut me, items),
        PH_SHIMMER_GET_DONE => head_tail(&mut g, &mut s, &mut me, items),
        PH_COMBINE_ME_SENT => combine_other_sent(&mut s),
        PH_COMBINE_OTHER_SENT => combine_scan(&mut g, &mut s, &mut me, items),
        PH_LAVA_SYNCED => world_tail(&mut g, &mut s, &mut me),
        PH_OWNER_SENT => world_tail(&mut g, &mut s, &mut me),
        PH_OWNER_BEGIN => owner_begin(&mut g, &mut s, &mut me),
        PH_OWNER_PULL => owner_pulled(&mut g, &mut s, &mut me),
        PH_OWNER_TO_SERVER_SENT | PH_OWNER_TO_PLAYER_SENT | PH_OWNER_RESERVE_SENT => finish(&mut s),
        PH_VOODOO_SYNCED => voodoo_scan(&mut g, &mut s, &mut me),
        PH_VOODOO_KILL_DONE => voodoo_strike_yield(&mut s),
        PH_VOODOO_STRUCK => voodoo_struck(&mut g, &mut s, &mut me),
        PH_VOODOO_WOF_DONE => voodoo_scan(&mut g, &mut s, &mut me),
        _ => Err(ITEM_ERR_BAD_STATE),
    };
    if let Some(code) = g.fault {
        return Err(code);
    }
    if let Some(code) = env.fault() {
        return Err(code);
    }
    let cmd = phase?;
    s.rng = env.export_rng();
    s.item = WorldItemC::from_item(&me);
    s.steps += 1;
    if s.waiting == ITEM_CMD_DONE {
        let slot = me.who_am_i as usize;
        if slot >= items.rows() {
            return Err(ITEM_ERR_TABLE);
        }
        items.set(slot, me);
        s.dirty.mark(slot);
    }
    *st = s;
    Ok(cmd)
}

/// Start the physics entry for slot `i`. The item is taken out of `items` (its slot is air until DONE). `slot_lock` is
/// `Main.timeItemSlotCannotBeReusedFor[i]`, `rng` the stream the host exports before the call. Returns the first command,
/// or DONE for an item that is not active.
pub fn start<E: WorldEnv + ItemStream, T: ItemTable + ?Sized>(
    env: &mut E,
    entry: i32,
    items: &mut T,
    i: usize,
    slot_lock: i32,
    rng: NpcRng,
    st_out: &mut ItemState,
) -> Result<ItemCommand, i32> {
    if entry != ITEM_ENTRY_UPDATE_ITEM {
        return Err(ITEM_ERR_BAD_ARGUMENT);
    }
    begin(env, entry, items, i, rng, st_out, PH_HEAD, |s| s.slot_lock = slot_lock)
}

/// Start `FindOwner` (`WorldItem.FindOwner(force)`) for slot `i`. The item is taken out and put back at DONE, as the
/// physics entry does. Returns the first command (a CanPullItem service, a NET_SEND, or DONE).
pub fn start_owner<E: WorldEnv + ItemStream, T: ItemTable + ?Sized>(
    env: &mut E,
    items: &mut T,
    i: usize,
    force: bool,
    rng: NpcRng,
    st_out: &mut ItemState,
) -> Result<ItemCommand, i32> {
    begin(env, ITEM_ENTRY_FIND_OWNER, items, i, rng, st_out, PH_OWNER_BEGIN, |s| s.owner.force = force as i32)
}

/// The shared start: takes the item out, builds the state at `phase` (`init` sets the entry's locals), and runs the first
/// step. On an error the item is put back and nothing is written to `st_out`.
fn begin<E: WorldEnv + ItemStream, T: ItemTable + ?Sized>(
    env: &mut E,
    entry: i32,
    items: &mut T,
    i: usize,
    rng: NpcRng,
    st_out: &mut ItemState,
    phase: u16,
    init: impl FnOnce(&mut ItemState),
) -> Result<ItemCommand, i32> {
    if i >= items.rows() {
        return Err(ITEM_ERR_BAD_ARGUMENT);
    }
    let mut me = items.get(i);
    items.set(i, WorldItem::default());
    me.who_am_i = i as i32;
    let mut st = ItemState { version: ITEM_STATE_VERSION, entry, phase, rng, item: WorldItemC::from_item(&me), ..ItemState::default() };
    init(&mut st);
    // The stream is imported in `step`; the item is restored from `st` only on success.
    match step_deferring(env, &mut st, None, items) {
        Ok(cmd) => {
            *st_out = st;
            Ok(cmd)
        }
        Err(e) => {
            items.set(i, me);
            Err(e)
        }
    }
}

/// Start `GrabItems` (`args.ints` / `args.floats` as `world_grab.rs` lists them). `inv` is the player's view
/// ([`super::grab_pickup::GRAB_VIEW_ROWS`] rows) and `pick` the pickup queue; the host keeps both for the whole grab.
pub fn start_grab<T: ItemTable + ?Sized>(items: &mut T, inv: &mut [ItemRecord], pick: &mut super::grab_pickup::PickQueue, args: &ItemCommand, st_out: &mut ItemState) -> Result<ItemCommand, i32> {
    let mut st = ItemState { version: ITEM_STATE_VERSION, entry: ITEM_ENTRY_GRAB_ITEMS, ..ItemState::default() };
    super::world_grab::init(&mut st, args);
    let cmd = grab_advance(&mut st, None, items, inv, pick)?;
    *st_out = st;
    Ok(cmd)
}

/// One grab step: the counters and the state are committed only on success (as `step` does for the other entries).
fn grab_advance<T: ItemTable + ?Sized>(st: &mut ItemState, host: Option<&ItemHostResult>, items: &mut T, inv: &mut [ItemRecord], pick: &mut super::grab_pickup::PickQueue) -> Result<ItemCommand, i32> {
    if st.version != ITEM_STATE_VERSION {
        return Err(ITEM_ERR_BAD_STATE);
    }
    // A pickup takes up to about eight steps (its effects, Heal, ...), and several pickups can share one grab: the cap is
    // for the whole grab (the host's own cap is 2000 steps). A cap hit after services ran would repeat them in the fallback.
    if st.steps >= GRAB_MAX_STEPS {
        return Err(ITEM_ERR_BAD_STATE);
    }
    let mut s = *st;
    let cmd = super::world_grab::advance(&mut s, host, items, inv, pick)?;
    s.steps += 1;
    *st = s;
    Ok(cmd)
}

/// Resume `GrabItems` after the host ran the pending service. A resume at DONE is refused.
pub fn resume_grab<T: ItemTable + ?Sized>(st: &mut ItemState, host: &ItemHostResult, items: &mut T, inv: &mut [ItemRecord], pick: &mut super::grab_pickup::PickQueue) -> Result<ItemCommand, i32> {
    if st.waiting == ITEM_CMD_DONE {
        return Err(ITEM_ERR_BAD_STATE);
    }
    grab_advance(st, Some(host), items, inv, pick)
}

/// Resume after the host ran the pending command. A resume at DONE is refused.
pub fn resume<E: WorldEnv + ItemStream, T: ItemTable + ?Sized>(env: &mut E, st: &mut ItemState, host: &ItemHostResult, items: &mut T) -> Result<ItemCommand, i32> {
    if st.waiting == ITEM_CMD_DONE {
        return Err(ITEM_ERR_BAD_STATE);
    }
    step_deferring(env, st, Some(host), items)
}

/// Whether `c` only shows something locally (platform step 1d): the sound, the visual-effects service, and the
/// presentations that neither write the item nor send anything. `HeroicSetSound` and `ShimmerEffect` broadcast on a
/// server, so they stay commands.
fn presentation_only(c: &ItemCommand) -> bool {
    match c.kind {
        ITEM_CMD_SOUND => true,
        ITEM_CMD_SERVICE => {
            let ints = c.ints;
            ints[0] == ITEM_SERVICE_VISUAL_EFFECTS
        }
        ITEM_CMD_PRESENTATION => matches!(
            presentation_command_effect(c),
            Some(
                Presentation::ShimmerSparkle
                    | Presentation::ShimmerLight { .. }
                    | Presentation::WetEnter { .. }
                    | Presentation::WetExit { .. }
                    | Presentation::DespawnDayItem
                    | Presentation::DespawnFairyItem
                    | Presentation::DespawnDd2 { .. }
            )
        ),
        _ => false,
    }
}

/// [`step`], queueing presentation-only commands as effects while the interface defers them (`sim::defer_if`): the
/// pump goes on at once with the answer the host gives them (no value, the item and the stream unchanged).
fn step_deferring<E: WorldEnv + ItemStream, T: ItemTable + ?Sized>(env: &mut E, st: &mut ItemState, host: Option<&ItemHostResult>, items: &mut T) -> Result<ItemCommand, i32> {
    let mut c = step(env, st, host, items)?;
    while crate::sim::defer_if(presentation_only(&c), crate::sim::effect::FX_ITEM, st.item.to_item().who_am_i, c.kind, c.ints, &{ c.floats }) {
        let blank = ItemHostResult { rng: st.rng, item: st.item, ..ItemHostResult::default() };
        c = step(env, st, Some(&blank), items)?;
    }
    Ok(c)
}

/// The version of the packed NPC view and the pending-transfer set (`trs_item_set_npc_view`,
/// `trs_item_set_pending_transfers`).
pub const ITEM_VIEW_VERSION: u32 = 1;
/// The version of the packed player view (`trs_item_set_player_view`): 2 adds the grab flags (28-byte rows).
pub const ITEM_PLAYER_VIEW_VERSION: u32 = 2;

/// One NPC slot as the host packs it for `trs_item_set_npc_view` (12 bytes). The flags are 0 or 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcRowC {
    pub active: u8,
    pub town_like: u8,
    pub kill_credit: u8,
    pub reserved: u8,
    pub npc_type: i32,
    pub direction: i32,
}

/// One player slot as the host packs it for `trs_item_set_player_view` (28 bytes). The flags are 0 or 1. `gold_ring`,
/// `mana_magnet`, `life_magnet` and `treasure_magnet` are the player's fields of the same names; `far_pickup` is
/// `difficulty == 3 && CreativePowers.FarPlacementRangePower.IsEnabledForPlayer(whoAmI)` (the host folds the difficulty).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerRowC {
    pub active: u8,
    pub dead: u8,
    pub zone_desert: u8,
    pub gold_ring: u8,
    pub mana_magnet: u8,
    pub life_magnet: u8,
    pub treasure_magnet: u8,
    pub far_pickup: u8,
    pub team: i32,
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
}

/// The `repr(C)` sizes the host checks at load (ABI 38 layout): the commands, the state, the host result, the item row,
/// the world input, the row set, then the NPC and player view rows.
pub fn layout_sizes() -> [u32; 8] {
    [
        std::mem::size_of::<ItemCommand>() as u32,
        std::mem::size_of::<ItemState>() as u32,
        std::mem::size_of::<ItemHostResult>() as u32,
        std::mem::size_of::<WorldItemC>() as u32,
        std::mem::size_of::<ItemWorldInput>() as u32,
        std::mem::size_of::<ItemRowSet>() as u32,
        std::mem::size_of::<NpcRowC>() as u32,
        std::mem::size_of::<PlayerRowC>() as u32,
    ]
}

/// `trs_item_layout(out, cap)`: writes [`layout_sizes`] to `out` (`cap` entries, at least 8) and returns the count
/// written, or [`ITEM_ERR_BAD_ARGUMENT`] for a null `out` or a short `cap`. The host checks these at load.
#[no_mangle]
pub extern "C" fn trs_item_layout(out: *mut i32, cap: i32) -> i32 {
    let sizes = layout_sizes();
    if out.is_null() || cap < sizes.len() as i32 {
        return ITEM_ERR_BAD_ARGUMENT;
    }
    for (k, size) in sizes.iter().enumerate() {
        unsafe { *out.add(k) = *size as i32 };
    }
    sizes.len() as i32
}

/// The checks every view setter makes: the version and the row size (`ITEM_ERR_BAD_HOST` when the host and this build
/// disagree), then the count against the slot cap and a null `rows` with rows to read (`ITEM_ERR_BAD_ARGUMENT`).
fn view_args(rows: *const u8, count: i32, row_size: i32, version: u32, want_version: u32, want_size: usize, cap: usize) -> Result<usize, i32> {
    if version != want_version || row_size != want_size as i32 {
        return Err(ITEM_ERR_BAD_HOST);
    }
    if count < 0 || count as usize > cap || (count > 0 && rows.is_null()) {
        return Err(ITEM_ERR_BAD_ARGUMENT);
    }
    Ok(count as usize)
}

/// `trs_item_set_npc_view(rows, count, row_size, version)`: installs the NPC view the item reads answer from (the host
/// packs it once per tick). `count` is at most the vanilla NPC slot count; `rows` may be null only when `count` is 0,
/// which installs an empty view. Returns 0, or `ITEM_ERR_BAD_HOST` (version or row size), or `ITEM_ERR_BAD_ARGUMENT`.
#[no_mangle]
pub extern "C" fn trs_item_set_npc_view(rows: *const NpcRowC, count: i32, row_size: i32, version: u32) -> i32 {
    guarded(|| {
        let n = match view_args(rows.cast(), count, row_size, version, ITEM_VIEW_VERSION, std::mem::size_of::<NpcRowC>(), NPC_VIEW_CAP) {
            Ok(n) => n,
            Err(e) => return e,
        };
        let mut view = Vec::with_capacity(n);
        for k in 0..n {
            let r = unsafe { std::ptr::read_unaligned(rows.add(k)) };
            if r.active > 1 || r.town_like > 1 || r.kill_credit > 1 {
                return ITEM_ERR_BAD_ARGUMENT;
            }
            view.push(NpcRow { active: r.active != 0, npc_type: r.npc_type, direction: r.direction, town_like: r.town_like != 0, kill_credit: r.kill_credit != 0 });
        }
        match install_npc_view(Some(view)) {
            Ok(()) => 0,
            Err(e) => e,
        }
    })
}

/// `trs_item_set_pending_transfers(words, count, version)`: the pending-transfer set (`EmergencyStacking.PendingTransfers`):
/// `count` must be [`PENDING_TRANSFER_WORDS`] u32s, bit `r` for row `r` (a source or destination of a pending transfer).
/// A version or count mismatch is `ITEM_ERR_BAD_HOST`. A null `words` clears the set (the reads are then unanswered).
#[no_mangle]
pub extern "C" fn trs_item_set_pending_transfers(words: *const u32, count: i32, version: u32) -> i32 {
    guarded(|| {
        if version != ITEM_VIEW_VERSION || count != PENDING_TRANSFER_WORDS as i32 {
            return ITEM_ERR_BAD_HOST;
        }
        if words.is_null() {
            install_pending_transfers(None);
            return 0;
        }
        let mut set = [0u32; PENDING_TRANSFER_WORDS];
        for (k, w) in set.iter_mut().enumerate() {
            *w = unsafe { std::ptr::read_unaligned(words.add(k)) };
        }
        install_pending_transfers(Some(set));
        0
    })
}

/// `trs_item_set_player_view(rows, count, row_size, version)`: installs the player view (the same rules as the NPC view,
/// with the vanilla player slot count, 255).
#[no_mangle]
pub extern "C" fn trs_item_set_player_view(rows: *const PlayerRowC, count: i32, row_size: i32, version: u32) -> i32 {
    guarded(|| {
        let n = match view_args(rows.cast(), count, row_size, version, ITEM_PLAYER_VIEW_VERSION, std::mem::size_of::<PlayerRowC>(), PLAYER_VIEW_CAP) {
            Ok(n) => n,
            Err(e) => return e,
        };
        let mut view = Vec::with_capacity(n);
        for k in 0..n {
            let r = unsafe { std::ptr::read_unaligned(rows.add(k)) };
            let flags = [r.active, r.dead, r.zone_desert, r.gold_ring, r.mana_magnet, r.life_magnet, r.treasure_magnet, r.far_pickup];
            if flags.iter().any(|f| *f > 1) {
                return ITEM_ERR_BAD_ARGUMENT;
            }
            view.push(PlayerRow {
                active: r.active != 0,
                dead: r.dead != 0,
                team: r.team,
                position: Vec2 { x: r.x, y: r.y },
                width: r.width,
                height: r.height,
                zone_desert: r.zone_desert != 0,
                grab: PlayerGrabFlags {
                    gold_ring: r.gold_ring != 0,
                    mana_magnet: r.mana_magnet != 0,
                    life_magnet: r.life_magnet != 0,
                    treasure_magnet: r.treasure_magnet != 0,
                    far_pickup: r.far_pickup != 0,
                },
            });
        }
        match install_player_view(Some(view)) {
            Ok(()) => 0,
            Err(e) => e,
        }
    })
}

/// Runs an export body, turning a panic into [`ITEM_ERR_PANIC`].
fn guarded(f: impl FnOnce() -> i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(ITEM_ERR_PANIC)
}

/// The host's packed table: exactly [`ITEM_TABLE_ROWS`] rows, or `None`.
///
/// # Safety
/// `items` must be valid for `item_count` reads and writes for the duration of the returned view.
unsafe fn packed_rows<'a>(items: *mut WorldItemC, item_count: i32) -> Option<ItemRowView<'a>> {
    if items.is_null() || item_count != ITEM_TABLE_ROWS as i32 {
        return None;
    }
    Some(ItemRowView::new(std::slice::from_raw_parts_mut(items, ITEM_TABLE_ROWS)))
}

/// Start the physics entry. `args.kind` is the entry id, `args.ints[0]` the slot, `args.ints[1]` its
/// `timeItemSlotCannotBeReusedFor`. `rng` is `Main.rand`'s state, `input` the tick's packed scalars, `items` the packed
/// `Main.item` (rows are read and written in place). On 0 the state and the first command are written; on an error
/// nothing is written and the host restores the rows and `Main.rand` from its pre-tick copy.
#[no_mangle]
pub extern "C" fn trs_item_update_start(
    args: *const ItemCommand,
    input: *const ItemWorldInput,
    rng: *const NpcRng,
    items: *mut WorldItemC,
    item_count: i32,
    state_out: *mut ItemState,
    command_out: *mut ItemCommand,
) -> i32 {
    start_export(args, input, rng, items, item_count, state_out, command_out, false)
}

/// `trs_item_find_owner_start(args, input, rng, items, count, state_out, command_out)`: starts `FindOwner` (the owner
/// entry, [`ITEM_ENTRY_FIND_OWNER`]). `args.ints[0]` is the slot, `args.ints[1]` the force flag. The rest is as
/// `trs_item_update_start`; the first command is a CanPullItem service, a NET_SEND, or DONE.
#[no_mangle]
pub extern "C" fn trs_item_find_owner_start(
    args: *const ItemCommand,
    input: *const ItemWorldInput,
    rng: *const NpcRng,
    items: *mut WorldItemC,
    item_count: i32,
    state_out: *mut ItemState,
    command_out: *mut ItemCommand,
) -> i32 {
    start_export(args, input, rng, items, item_count, state_out, command_out, true)
}

#[allow(clippy::too_many_arguments)]
fn start_export(
    args: *const ItemCommand,
    input: *const ItemWorldInput,
    rng: *const NpcRng,
    items: *mut WorldItemC,
    item_count: i32,
    state_out: *mut ItemState,
    command_out: *mut ItemCommand,
    owner: bool,
) -> i32 {
    if args.is_null() || input.is_null() || rng.is_null() || state_out.is_null() || command_out.is_null() {
        return ITEM_ERR_BAD_ARGUMENT;
    }
    let Some(mut view) = (unsafe { packed_rows(items, item_count) }) else {
        return ITEM_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let args = unsafe { std::ptr::read_unaligned(args) };
        let input = unsafe { std::ptr::read_unaligned(input) };
        let rng = unsafe { std::ptr::read_unaligned(rng) };
        let slot = args.ints[0];
        if slot < 0 {
            return ITEM_ERR_BAD_ARGUMENT;
        }
        let mut env = NativeItemEnv::new(input, NoManagedBodies);
        let mut state = ItemState::default();
        let started = if owner {
            if args.kind as i32 != ITEM_ENTRY_FIND_OWNER {
                return ITEM_ERR_BAD_ARGUMENT;
            }
            start_owner(&mut env, &mut view, slot as usize, args.ints[1] != 0, rng, &mut state)
        } else {
            start(&mut env, args.kind as i32, &mut view, slot as usize, args.ints[1], rng, &mut state)
        };
        match started {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, state);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// Resume after the host ran the pending command. The host result carries `Main.rand` (always) and the item (when
/// `record_changed`); the packed rows are the table the physics continues on. A resume at DONE is `ITEM_ERR_BAD_STATE`.
#[no_mangle]
pub extern "C" fn trs_item_update_resume(
    state: *const ItemState,
    host: *const ItemHostResult,
    input: *const ItemWorldInput,
    items: *mut WorldItemC,
    item_count: i32,
    state_out: *mut ItemState,
    command_out: *mut ItemCommand,
) -> i32 {
    if state.is_null() || host.is_null() || input.is_null() || state_out.is_null() || command_out.is_null() {
        return ITEM_ERR_BAD_ARGUMENT;
    }
    let Some(mut view) = (unsafe { packed_rows(items, item_count) }) else {
        return ITEM_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let mut st = unsafe { std::ptr::read_unaligned(state) };
        let host = unsafe { std::ptr::read_unaligned(host) };
        let input = unsafe { std::ptr::read_unaligned(input) };
        let mut env = NativeItemEnv::new(input, NoManagedBodies);
        match resume(&mut env, &mut st, &host, &mut view) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, st);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// The player's inventory view (`GRAB_VIEW_ROWS` records) and the pickup queue, as the host passes them to the grab entry.
/// `inv_count` must be [`super::grab_pickup::GRAB_VIEW_ROWS`]; the view is written in place (the dirty rows are in the state).
unsafe fn grab_view<'a>(inv: *mut ItemRecord, inv_count: i32, pick: *mut super::grab_pickup::PickQueue) -> Option<(&'a mut [ItemRecord], &'a mut super::grab_pickup::PickQueue)> {
    if inv.is_null() || pick.is_null() || inv_count != super::grab_pickup::GRAB_VIEW_ROWS as i32 {
        return None;
    }
    Some((std::slice::from_raw_parts_mut(inv, inv_count as usize), &mut *pick))
}

/// `trs_item_grab_start(args, items, count, inv, inv_count, pick, state_out, command_out)`: starts `GrabItems` (entry
/// [`ITEM_ENTRY_GRAB_ITEMS`]). Resume with `trs_item_grab_resume`.
#[no_mangle]
pub extern "C" fn trs_item_grab_start(
    args: *const ItemCommand,
    items: *mut WorldItemC,
    item_count: i32,
    inv: *mut ItemRecord,
    inv_count: i32,
    pick: *mut super::grab_pickup::PickQueue,
    state_out: *mut ItemState,
    command_out: *mut ItemCommand,
) -> i32 {
    if args.is_null() || state_out.is_null() || command_out.is_null() {
        return ITEM_ERR_BAD_ARGUMENT;
    }
    let Some(mut view) = (unsafe { packed_rows(items, item_count) }) else {
        return ITEM_ERR_BAD_ARGUMENT;
    };
    let Some((inventory, queue)) = (unsafe { grab_view(inv, inv_count, pick) }) else {
        return ITEM_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let args = unsafe { std::ptr::read_unaligned(args) };
        if args.kind as i32 != ITEM_ENTRY_GRAB_ITEMS {
            return ITEM_ERR_BAD_ARGUMENT;
        }
        let mut st = ItemState { version: ITEM_STATE_VERSION, entry: ITEM_ENTRY_GRAB_ITEMS, ..ItemState::default() };
        super::world_grab::init(&mut st, &args);
        match grab_advance(&mut st, None, &mut view, inventory, queue) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, st);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// `trs_item_grab_resume(state, host, items, count, inv, inv_count, pick, state_out, command_out)`: answers the grab's
/// service in flight and runs on to the next command (or DONE).
#[no_mangle]
pub extern "C" fn trs_item_grab_resume(
    state: *const ItemState,
    host: *const ItemHostResult,
    items: *mut WorldItemC,
    item_count: i32,
    inv: *mut ItemRecord,
    inv_count: i32,
    pick: *mut super::grab_pickup::PickQueue,
    state_out: *mut ItemState,
    command_out: *mut ItemCommand,
) -> i32 {
    if state.is_null() || host.is_null() || state_out.is_null() || command_out.is_null() {
        return ITEM_ERR_BAD_ARGUMENT;
    }
    let Some(mut view) = (unsafe { packed_rows(items, item_count) }) else {
        return ITEM_ERR_BAD_ARGUMENT;
    };
    let Some((inventory, queue)) = (unsafe { grab_view(inv, inv_count, pick) }) else {
        return ITEM_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let mut st = unsafe { std::ptr::read_unaligned(state) };
        let host = unsafe { std::ptr::read_unaligned(host) };
        match resume_grab(&mut st, &host, &mut view, inventory, queue) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, st);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// `trs_item_grab_layout(out, cap)`: the offsets and sizes the host needs to read the grab's buffers: `[0]` the size of
/// `PickQueue`, `[1]` the offset of its `ops`, `[2]` the size of `PickOp`, `[3]` the offset of its `record`, `[4]` the offset
/// of `ItemState.grab_inv`, `[5]` `PICK_OPS`, `[6]` `GRAB_VIEW_ROWS`, `[7]` the size of `ItemRecord`, `[8]` `sizeof(ItemState)`.
#[no_mangle]
pub extern "C" fn trs_item_grab_layout(out: *mut i32, cap: i32) -> i32 {
    use super::grab_pickup::{PickOp, PickQueue, GRAB_VIEW_ROWS, PICK_OPS};
    let values = [
        std::mem::size_of::<PickQueue>(),
        std::mem::offset_of!(PickQueue, ops),
        std::mem::size_of::<PickOp>(),
        std::mem::offset_of!(PickOp, record),
        std::mem::offset_of!(ItemState, grab_inv),
        PICK_OPS,
        GRAB_VIEW_ROWS,
        std::mem::size_of::<ItemRecord>(),
        std::mem::size_of::<ItemState>(),
    ];
    if out.is_null() || cap < values.len() as i32 {
        return ITEM_ERR_BAD_ARGUMENT;
    }
    for (k, v) in values.iter().enumerate() {
        unsafe { *out.add(k) = *v as i32 };
    }
    values.len() as i32
}

/// `trs_item_grab_route(entry)`: 1 when this build runs `GrabItems` natively.
#[no_mangle]
pub extern "C" fn trs_item_grab_route(entry: i32) -> i32 {
    (entry == ITEM_ENTRY_GRAB_ITEMS) as i32
}

/// The entry route: 1 when this build runs the entry natively, else 0.
#[no_mangle]
pub extern "C" fn trs_item_update_route(entry: i32) -> i32 {
    (entry == ITEM_ENTRY_UPDATE_ITEM) as i32
}

/// `trs_item_find_owner_route(entry)`: 1 when this build runs `FindOwner` (the owner entry) natively, else 0.
#[no_mangle]
pub extern "C" fn trs_item_find_owner_route(entry: i32) -> i32 {
    (entry == ITEM_ENTRY_FIND_OWNER) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::defaults::apply_defaults;
    use crate::item::world::tests::FakeEnv;
    use crate::item::world::{update_item, ITEM_TABLE_ROWS, NET_SERVER, NET_SINGLE};
    use crate::item::world_ffi::{ITEM_WORLD_DAY_TIME, ITEM_WORLD_EXPERT, ITEM_WORLD_RAINING};
    use crate::item::world_native::{install_npc_view, install_player_view, ITEM_ERR_GRID, ITEM_ERR_RAND, PENDING_TRANSFER_WORDS};

    #[test]
    fn item_error_codes_are_distinct() {
        use crate::item::recipe_export::ERR_RECIPE_BOOK;
        let codes = [
            ITEM_ERR_BAD_ARGUMENT,
            ITEM_ERR_BAD_STATE,
            ITEM_ERR_BAD_HOST,
            ITEM_ERR_RNG,
            ITEM_ERR_TABLE,
            ITEM_ERR_PANIC,
            ITEM_ERR_UNSUPPORTED,
            ITEM_ERR_GRID,
            ITEM_ERR_RAND,
            ITEM_ERR_NPC_CAP,
            ERR_RECIPE_BOOK,
        ];
        for (i, a) in codes.iter().enumerate() {
            assert!(*a < 0, "error code {a} is not negative");
            for b in &codes[i + 1..] {
                assert_ne!(a, b, "item error codes collide at {a}");
            }
        }
        assert_eq!(ITEM_ERR_RAND, -12);
        assert_eq!(ITEM_ERR_NPC_CAP, -10);
    }

    impl ItemStream for FakeEnv {
        fn export_rng(&self) -> NpcRng {
            NpcRng::from_rng(&self.rng)
        }
        fn import_rng(&mut self, rng: &NpcRng) -> Result<(), i32> {
            self.rng = rng.to_rng()?;
            Ok(())
        }
    }

    fn env() -> FakeEnv {
        let mut e = FakeEnv::new(NET_SINGLE);
        e.visual_draws = true;
        e
    }

    fn server_env() -> FakeEnv {
        let mut e = FakeEnv::new(NET_SERVER);
        e.visual_draws = true;
        e
    }

    fn drop_item(env: &mut FakeEnv, t: i32, at: Vec2) -> WorldItem {
        let mut rec = ItemRecord::new_item();
        apply_defaults(&mut rec, t, env).unwrap();
        let mut w = WorldItem::new(rec, 0, NET_SINGLE);
        w.position = at;
        w
    }

    /// The host of the test: runs each command on the env (the same stream the physics draws) and resumes. A NET_SEND
    /// is decoded and sent to the env's effect log, as the host sends it. Returns every command yielded, in order.
    fn run_pump(env: &mut FakeEnv, items: &mut [WorldItem], i: usize, lock: i32) -> Result<(ItemState, Vec<ItemCommand>), i32> {
        let mut st = ItemState::default();
        let mut yielded = Vec::new();
        let mut cmd = start(env, ITEM_ENTRY_UPDATE_ITEM, items, i, lock, NpcRng::from_rng(&env.rng), &mut st)?;
        while cmd.kind != ITEM_CMD_DONE {
            yielded.push(cmd);
            let mut h = ItemHostResult::default();
            match cmd.kind {
                ITEM_CMD_NET_SEND => {
                    let effect = net_command_effect(&cmd).ok_or(ITEM_ERR_BAD_HOST)?;
                    env.effect(effect);
                }
                ITEM_CMD_PRESENTATION => {
                    let p = presentation_command_effect(&cmd).ok_or(ITEM_ERR_BAD_HOST)?;
                    env.effect(Effect::Presentation(p));
                }
                ITEM_CMD_SERVICE => {
                    let mut w = st.item.to_item();
                    match cmd.ints[0] {
                        ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL => env.monster_pickups_special(&mut w),
                        ITEM_SERVICE_MONSTER_PICKUPS_MONEY => env.monster_pickups_money(&mut w),
                        ITEM_SERVICE_VISUAL_EFFECTS => env.visual_effects(&w),
                        ITEM_SERVICE_GET_SHIMMERED => env.get_shimmered(&mut w),
                        _ => return Err(ITEM_ERR_BAD_HOST),
                    }
                    h.item = WorldItemC::from_item(&w);
                    h.record_changed = 1;
                }
                _ => return Err(ITEM_ERR_BAD_HOST),
            }
            h.rng = NpcRng::from_rng(&env.rng);
            cmd = resume(env, &mut st, &h, items)?;
        }
        Ok((st, yielded))
    }

    fn services_of(yielded: &[ItemCommand]) -> Vec<i32> {
        yielded.iter().filter(|c| c.kind == ITEM_CMD_SERVICE).map(|c| c.ints[0]).collect()
    }

    /// The same tick through the synchronous physics, the item taken out and put back.
    fn run_direct(env: &mut FakeEnv, items: &mut [WorldItem], i: usize, lock: &mut i32) -> Result<(), WorldError> {
        let mut me = std::mem::take(&mut items[i]);
        let r = update_item(env, &mut me, items, i as i32, lock);
        items[i] = me;
        r
    }

    fn table(me: WorldItem) -> Vec<WorldItem> {
        let mut t = vec![WorldItem::default(); 2];
        t[0] = me;
        t
    }

    #[test]
    fn falling_drop_through_the_pump_matches_the_direct_run_tick_by_tick() {
        let mut ea = env();
        let mut eb = env();
        let mut ta = table(drop_item(&mut ea, 2, Vec2::new(1000.0, 1000.0)));
        let mut tb = table(drop_item(&mut eb, 2, Vec2::new(1000.0, 1000.0)));
        let mut la = 0;
        for tick in 0..6 {
            run_direct(&mut ea, &mut ta, 0, &mut la).unwrap();
            let (st, yielded) = run_pump(&mut eb, &mut tb, 0, 0).unwrap();
            // The falling drop: one service on the way (the visual effects, the reserved drop's special pickup first).
            assert_eq!(services_of(&yielded).last(), Some(&ITEM_SERVICE_VISUAL_EFFECTS), "tick {tick}");
            assert_eq!(ta, tb, "tick {tick}");
            assert_eq!(ea.export_rng(), eb.export_rng(), "tick {tick}");
            assert_eq!(ea.visual_calls, eb.visual_calls, "tick {tick}");
            assert_eq!(st.dirty.rows().collect::<Vec<_>>(), vec![0], "tick {tick}");
        }
        assert!((ta[0].velocity.y - 0.6).abs() < 1e-4, "{}", ta[0].velocity.y);
        assert_eq!(eb.visual_calls, 6);
    }

    #[test]
    fn falling_drop_yields_the_special_then_the_visual_service_in_order() {
        let mut e = env();
        let mut t = table(drop_item(&mut e, 2, Vec2::new(1000.0, 1000.0)));
        let (_, yielded) = run_pump(&mut e, &mut t, 0, 0).unwrap();
        assert_eq!(services_of(&yielded), vec![ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL, ITEM_SERVICE_VISUAL_EFFECTS]);
    }

    #[test]
    fn slot_freed_yields_a_net_send_first_and_then_the_rest_of_head() {
        let mut e = server_env();
        let mut t = table(drop_item(&mut e, 2, Vec2::new(1000.0, 1000.0)));
        let (st, yielded) = run_pump(&mut e, &mut t, 0, 1).unwrap();
        assert_eq!(yielded[0].kind, ITEM_CMD_NET_SEND);
        assert_eq!(net_command_effect(&yielded[0]), Some(Effect::Net(NetMessage::SlotFreed { who: 0 })));
        assert_eq!(st.slot_lock, 0);
        // The lock freed, the drop still runs its whole tick: the special, then the visual service.
        assert_eq!(services_of(&yielded), vec![ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL, ITEM_SERVICE_VISUAL_EFFECTS]);
        assert_eq!(e.effects.iter().filter(|x| matches!(x, Effect::Net(NetMessage::SlotFreed { .. }))).count(), 1);
    }

    #[test]
    fn slot_freed_matches_the_direct_run_and_its_effect_log() {
        let mut ea = server_env();
        let mut eb = server_env();
        let mut ta = table(drop_item(&mut ea, 2, Vec2::new(1000.0, 1000.0)));
        let mut tb = table(drop_item(&mut eb, 2, Vec2::new(1000.0, 1000.0)));
        let mut lock = 1;
        run_direct(&mut ea, &mut ta, 0, &mut lock).unwrap();
        run_pump(&mut eb, &mut tb, 0, 1).unwrap();
        assert_eq!(ta, tb);
        assert_eq!(ea.effects, eb.effects);
        assert_eq!(ea.export_rng(), eb.export_rng());
    }

    #[test]
    fn slot_lock_off_server_is_refused_and_commits_nothing() {
        let mut e = env();
        let mut t = table(drop_item(&mut e, 2, Vec2::new(1000.0, 1000.0)));
        let before = t.clone();
        assert_eq!(run_pump(&mut e, &mut t, 0, 1).map(|_| ()), Err(world_error_code(WorldError::SlotLockOffServer)));
        assert_eq!(t[1], before[1]);
    }

    #[test]
    fn net_command_decodes_only_net_sends_and_round_trips_the_effect() {
        let e = Effect::Net(NetMessage::Reserve { who: 4, time_to_keep: 600 });
        let c = net_send(e);
        assert_eq!(c.kind, ITEM_CMD_NET_SEND);
        assert_eq!(net_command_effect(&c), Some(e));
        assert_eq!(net_command_effect(&service(ITEM_SERVICE_VISUAL_EFFECTS)), None);
    }

    #[test]
    fn dirty_rows_are_the_rows_the_update_changed_including_a_merged_stack() {
        let mut e = env();
        let mut a = drop_item(&mut e, 2, Vec2::new(1000.0, 1000.0));
        let b = drop_item(&mut e, 2, Vec2::new(1005.0, 1000.0));
        a.player_reserved_for = e.my_player();
        let mut t = vec![a, b, WorldItem::default()];
        t[1].player_reserved_for = e.my_player();
        let before = t.clone();
        let (st, _) = run_pump(&mut e, &mut t, 0, 0).unwrap();
        let changed: Vec<usize> = (0..t.len()).filter(|&r| t[r] != before[r]).collect();
        // Every changed row is marked, and the own row (0) is always marked at DONE; row 2 is untouched.
        assert!(changed.iter().all(|&r| st.dirty.contains(r)), "changed {changed:?} dirty {:?}", st.dirty.rows().collect::<Vec<_>>());
        assert!(st.dirty.rows().all(|r| r == 0 || changed.contains(&r)));
        assert!(st.dirty.contains(1), "the merge into row 1 must be tracked");
        assert!(!st.dirty.contains(2));
    }

    /// A feather stack (8) in the server's world with three stacks to merge into, each in reach and reserved for the player.
    fn combine_table(e: &mut FakeEnv) -> Vec<WorldItem> {
        let mut me = drop_item(e, 8, Vec2::new(1000.0, 1000.0));
        me.inner.stack = 10;
        me.player_reserved_for = e.my_player();
        me.who_am_i = 0;
        let mut t = vec![me];
        for k in 0..3 {
            let mut b = drop_item(e, 8, Vec2::new(1005.0 + 4.0 * k as f32, 1000.0));
            b.inner.stack = 5;
            b.player_reserved_for = e.my_player();
            b.who_am_i = k as i32 + 1;
            t.push(b);
        }
        t.push(WorldItem::default());
        t
    }

    #[test]
    fn combine_in_multiplayer_through_the_pump_equals_the_direct_run_and_yields_its_sends_in_order() {
        let mut ea = server_env();
        let mut eb = server_env();
        let mut ta = combine_table(&mut ea);
        let mut tb = combine_table(&mut eb);
        let mut lock = 0;
        run_direct(&mut ea, &mut ta, 0, &mut lock).unwrap();
        let (_, yielded) = run_pump(&mut eb, &mut tb, 0, 0).unwrap();
        assert_eq!(ta, tb);
        assert_eq!(ea.effects, eb.effects);
        assert_eq!(ea.export_rng(), eb.export_rng());
        let merged_stack = ta[0].inner.stack;
        assert_eq!(merged_stack, 25);
        assert!(ta[1..4].iter().all(|w| w.is_air()));
        // Each merge sends `me`, then the merged row; the special pickup and the visual service come after them.
        let sends: Vec<Effect> = yielded.iter().filter(|c| c.kind == ITEM_CMD_NET_SEND).filter_map(net_command_effect).collect();
        let expect: Vec<Effect> = [0, 1, 0, 2, 0, 3].iter().map(|&w| Effect::Net(NetMessage::SyncItem { who: w })).collect();
        assert_eq!(sends, expect);
        let kinds: Vec<u16> = yielded.iter().map(|c| c.kind).collect();
        assert_eq!(kinds[..6], [ITEM_CMD_NET_SEND; 6]);
        assert_eq!(services_of(&yielded), vec![ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL, ITEM_SERVICE_VISUAL_EFFECTS]);
    }

    #[test]
    fn combine_in_single_player_yields_no_sends_and_matches_the_direct_run() {
        let mut ea = env();
        let mut eb = env();
        let mut ta = combine_table(&mut ea);
        let mut tb = combine_table(&mut eb);
        let mut lock = 0;
        run_direct(&mut ea, &mut ta, 0, &mut lock).unwrap();
        let (_, yielded) = run_pump(&mut eb, &mut tb, 0, 0).unwrap();
        assert_eq!(ta, tb);
        assert_eq!(ea.effects, eb.effects);
        assert!(yielded.iter().all(|c| c.kind != ITEM_CMD_NET_SEND));
    }

    #[test]
    fn row_set_marks_unions_and_refuses_rows_past_the_table() {
        let mut a = ItemRowSet::default();
        assert!(a.mark(0) && a.mark(63) && a.mark(64) && a.mark(ITEM_TABLE_ROWS - 1));
        assert!(!a.mark(ITEM_TABLE_ROWS));
        assert_eq!(a.rows().collect::<Vec<_>>(), vec![0, 63, 64, ITEM_TABLE_ROWS - 1]);
        let mut b = ItemRowSet::default();
        b.mark(5);
        a.union(&b);
        assert!(a.contains(5) && !a.contains(ITEM_TABLE_ROWS));
    }

    #[test]
    fn wet_drop_through_the_pump_equals_the_direct_run_and_yields_its_presentation_in_order() {
        let mut ea = env();
        let mut eb = env();
        ea.wet = (true, false, false);
        eb.wet = (true, false, false);
        let mut ta = table(drop_item(&mut ea, 2, Vec2::new(1000.0, 1000.0)));
        let mut tb = table(drop_item(&mut eb, 2, Vec2::new(1000.0, 1000.0)));
        let mut la = 0;
        run_direct(&mut ea, &mut ta, 0, &mut la).unwrap();
        let (_, yielded) = run_pump(&mut eb, &mut tb, 0, 0).unwrap();
        assert_eq!(ta, tb);
        assert_eq!(ea.export_rng(), eb.export_rng());
        assert_eq!(ea.effects, eb.effects);
        let kinds: Vec<u16> = yielded.iter().map(|c| c.kind).collect();
        assert_eq!(kinds, vec![ITEM_CMD_SERVICE, ITEM_CMD_PRESENTATION, ITEM_CMD_SERVICE]);
        assert_eq!(presentation_command_effect(&yielded[1]), Some(Presentation::WetEnter { lava: false, honey: false, shimmer: false }));
    }

    #[test]
    fn lava_drop_with_its_wet_entry_yields_the_lava_presentation() {
        let mut ea = env();
        let mut eb = env();
        for e in [&mut ea, &mut eb] {
            e.lava = true;
            e.wet = (true, false, false);
        }
        // Rare 1 is out of the lava death (a common item is removed, with its sync).
        let mut da = drop_item(&mut ea, 2, Vec2::new(1000.0, 1000.0));
        da.inner.rare = 1;
        let mut db = drop_item(&mut eb, 2, Vec2::new(1000.0, 1000.0));
        db.inner.rare = 1;
        let mut ta = table(da);
        let mut tb = table(db);
        let mut la = 0;
        run_direct(&mut ea, &mut ta, 0, &mut la).unwrap();
        let (_, yielded) = run_pump(&mut eb, &mut tb, 0, 0).unwrap();
        assert_eq!(ta, tb);
        assert_eq!(ea.effects, eb.effects);
        assert_eq!(presentation_command_effect(&yielded[1]), Some(Presentation::WetEnter { lava: true, honey: false, shimmer: false }));
    }

    #[test]
    fn lava_drop_matches_the_direct_run_when_no_managed_effect_is_needed() {
        // A common item in lava is removed in single player with no managed effect (`lava_removes_a_common_item`), so the
        // pump completes; it must end where the direct run does.
        let mut ea = env();
        let mut eb = env();
        ea.lava = true;
        eb.lava = true;
        let mut ta = table(drop_item(&mut ea, 2, Vec2::new(1000.0, 1000.0)));
        let mut tb = table(drop_item(&mut eb, 2, Vec2::new(1000.0, 1000.0)));
        let mut la = 0;
        run_direct(&mut ea, &mut ta, 0, &mut la).unwrap();
        run_pump(&mut eb, &mut tb, 0, 0).unwrap();
        assert_eq!(ta, tb);
        assert_eq!(ea.export_rng(), eb.export_rng());
    }

    #[test]
    fn despawning_items_through_the_pump_equal_the_direct_run_and_yield_in_order() {
        // The day item (75), the fairy (4143, aged past 300 ticks) and the DD2 item (3822, its count drawn before the dust).
        for (t, age) in [(75, 0), (4143, 301), (3822, 0)] {
            let mut ea = env();
            let mut eb = env();
            let mk = |e: &mut FakeEnv| {
                let mut w = drop_item(e, t, Vec2::new(1000.0, 1000.0));
                w.player_reserved_for = e.my_player();
                w.time_since_item_spawned = age;
                w
            };
            let mut ta = table(mk(&mut ea));
            let mut tb = table(mk(&mut eb));
            let mut la = 0;
            run_direct(&mut ea, &mut ta, 0, &mut la).unwrap();
            let (_, yielded) = run_pump(&mut eb, &mut tb, 0, 0).unwrap();
            assert!(ta[0].is_air() && tb[0].is_air(), "type {t}");
            assert_eq!(ta, tb, "type {t}");
            assert_eq!(ea.export_rng(), eb.export_rng(), "type {t}");
            assert_eq!(ea.effects, eb.effects, "type {t}");
            assert!(ea.effects.iter().any(|e| matches!(e, Effect::Net(NetMessage::SyncItem { who: 0 }))), "type {t}");
            let kinds: Vec<u16> = yielded.iter().map(|c| c.kind).collect();
            assert_eq!(kinds, vec![ITEM_CMD_SERVICE, ITEM_CMD_PRESENTATION, ITEM_CMD_NET_SEND, ITEM_CMD_SERVICE], "type {t}");
            assert_eq!(services_of(&yielded), vec![ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL, ITEM_SERVICE_VISUAL_EFFECTS], "type {t}");
            let p = presentation_command_effect(&yielded[1]).unwrap();
            assert!(matches!(p, Presentation::DespawnDayItem | Presentation::DespawnFairyItem | Presentation::DespawnDd2 { .. }));
            assert_eq!(net_command_effect(&yielded[2]), Some(Effect::Net(NetMessage::SyncItem { who: 0 })), "type {t}");
        }
    }

    #[test]
    fn shimmered_drop_through_the_pump_equals_the_direct_run_and_yields_its_presentations_in_order() {
        let mut ea = env();
        let mut eb = env();
        let mk = |e: &mut FakeEnv| {
            let mut w = drop_item(e, 2, Vec2::new(1000.0, 1000.0));
            w.shimmered = true;
            w.shimmer_time = 0.5;
            w
        };
        let mut ta = table(mk(&mut ea));
        let mut tb = table(mk(&mut eb));
        let mut la = 0;
        for tick in 0..8 {
            let before = ea.effects.len();
            run_direct(&mut ea, &mut ta, 0, &mut la).unwrap();
            let (_, yielded) = run_pump(&mut eb, &mut tb, 0, 0).unwrap();
            assert_eq!(ta, tb, "tick {tick}");
            assert_eq!(ea.export_rng(), eb.export_rng(), "tick {tick}");
            assert_eq!(ea.effects, eb.effects, "tick {tick}");
            // The presentations yielded this tick are the ones the direct run made, in its order.
            let direct: Vec<Presentation> = ea.effects[before..].iter().filter_map(|e| if let Effect::Presentation(p) = e { Some(*p) } else { None }).collect();
            let yielded_p: Vec<Presentation> = yielded.iter().filter_map(presentation_command_effect).collect();
            assert_eq!(yielded_p, direct, "tick {tick}");
            assert!(matches!(yielded_p.last(), Some(Presentation::ShimmerLight { .. })), "tick {tick}");
            assert_eq!(yielded.last().map(|c| c.kind), Some(ITEM_CMD_SERVICE), "tick {tick}");
        }
    }

    #[test]
    fn a_shimmer_due_through_the_pump_gets_shimmered_as_a_service_and_equals_the_direct_run() {
        let mut ea = env();
        let mut eb = env();
        for e in [&mut ea, &mut eb] {
            e.wet = (true, false, true);
            e.liquid = 255;
            e.shimmer_tile = true;
            e.can_shimmer = true;
        }
        let mk = |e: &mut FakeEnv| {
            let mut w = drop_item(e, 2, Vec2::new(1000.0, 1000.0));
            w.player_reserved_for = e.my_player();
            w.shimmer_wet = true;
            w.shimmer_time = 0.95;
            w
        };
        let mut ta = table(mk(&mut ea));
        let mut tb = table(mk(&mut eb));
        let mut la = 0;
        run_direct(&mut ea, &mut ta, 0, &mut la).unwrap();
        let (_, yielded) = run_pump(&mut eb, &mut tb, 0, 0).unwrap();
        assert_eq!(ea.get_shimmered_calls, 1);
        assert_eq!(eb.get_shimmered_calls, 1);
        assert!(services_of(&yielded).contains(&ITEM_SERVICE_GET_SHIMMERED));
        assert_eq!(ta, tb);
        assert_eq!(ea.export_rng(), eb.export_rng());
        assert_eq!(ea.effects, eb.effects);
    }

    #[test]
    fn resume_at_done_is_a_bad_state() {
        let mut e = env();
        let mut t = table(drop_item(&mut e, 2, Vec2::new(1000.0, 1000.0)));
        let (mut st, _) = run_pump(&mut e, &mut t, 0, 0).unwrap();
        assert_eq!(st.waiting, ITEM_CMD_DONE);
        let h = ItemHostResult::default();
        assert_eq!(resume(&mut e, &mut st, &h, &mut t).map(|_| ()), Err(ITEM_ERR_BAD_STATE));
    }

    #[test]
    fn inactive_slot_is_done_at_start_and_restored() {
        let mut e = env();
        let mut t = table(WorldItem::default());
        let mut st = ItemState::default();
        let rng = NpcRng::from_rng(&e.rng);
        let cmd = start(&mut e, ITEM_ENTRY_UPDATE_ITEM, &mut t, 0, 0, rng, &mut st).unwrap();
        assert_eq!(cmd.kind, ITEM_CMD_DONE);
        assert_eq!(e.visual_calls, 0);
    }

    #[test]
    fn player_and_item_call_ids_do_not_overlap() {
        // Every `PLAYER_CALL_*` literal in player.rs (the entry base excepted) sits below the item CALL space.
        let mut count = 0;
        let mut max_player = 0;
        for line in include_str!("../player.rs").lines() {
            let t = line.trim_start();
            let Some(rest) = t.strip_prefix("pub const PLAYER_CALL_") else { continue };
            if rest.starts_with("ENTRY_BASE") {
                continue;
            }
            let value: i32 = rest
                .split('=')
                .nth(1)
                .and_then(|v| v.trim().trim_end_matches(';').split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| panic!("no literal value in: {line}"));
            count += 1;
            max_player = max_player.max(value);
            assert!(value < ITEM_CALL_BASE, "player CALL {line} overlaps the item CALL space at {ITEM_CALL_BASE}");
        }
        assert!(count > 400, "expected the player CALL table, found {count} constants");
        assert!(max_player < 1000, "player CALL ids end below PLAYER_CALL_ENTRY_BASE (1000), max {max_player}");
        assert!(ITEM_CALL_BASE >= 1000, "the item CALL space must not start inside the player's range");
    }

    #[test]
    fn entry_ids_units_and_routes() {
        assert_eq!(ITEM_UNIT_BASE * ITEM_ENTRY_SPAN, 688);
        assert_eq!(ITEM_ENTRY_UPDATE_ITEM, 784);
        assert_eq!(route_unit(784), Some(49));
        assert_eq!(route_unit(688), None);
        assert_eq!(route_unit(800), Some(ITEM_UNIT_WORLD_OWNER));
        assert_eq!(route_unit(816), None, "unit 51 is not owned yet");
        assert_eq!(route_unit(849), None);
        assert_eq!(ITEM_CALL_BASE, 2000);
        let mut e = env();
        let mut t = table(WorldItem::default());
        let mut st = ItemState::default();
        assert_eq!(start(&mut e, 785, &mut t, 0, 0, NpcRng::default(), &mut st).map(|_| ()), Err(ITEM_ERR_BAD_ARGUMENT));
    }

    #[test]
    fn layout_is_pinned() {
        // ItemCommand: u16 + u16 + 8 ints + 8 floats. ItemRowSet: 7 words (400 rows). ItemWorldInput: 6 i32, 4 i32,
        // one f32, the u64 flags at 48, 4 reserved i32, two f64 (the surface and rock rows) at 72 and 80. WorldItemC is
        // the record mirror. The host checks these at load.
        let [cmd, state, host, mirror, input, rows, npc_row, player_row] = layout_sizes();
        assert_eq!(cmd, 68);
        assert_eq!(rows, 56);
        assert_eq!(input, 88);
        assert_eq!((npc_row, player_row), (12, 28));
        assert_eq!(state as usize, std::mem::size_of::<ItemState>());
        assert_eq!(host as usize, std::mem::size_of::<ItemHostResult>());
        assert_eq!(state % 4, 0);
        assert_eq!(host % 4, 0);
        assert_eq!(mirror % 4, 0);
        assert_eq!(std::mem::offset_of!(ItemState, version), 0);
        assert_eq!(std::mem::offset_of!(ItemState, phase), 4);
        assert_eq!(std::mem::offset_of!(ItemState, waiting), 6);
        assert_eq!(std::mem::offset_of!(ItemState, entry), 8);
        assert_eq!(std::mem::offset_of!(ItemWorldInput, flags), 48);
        assert_eq!(std::mem::offset_of!(ItemWorldInput, world_surface_y), 72);
        assert_eq!(std::mem::offset_of!(ItemWorldInput, rock_layer), 80);
        assert_eq!(ITEM_TABLE_ROWS, 400);
    }

    #[test]
    fn layout_export_writes_the_sizes_and_refuses_bad_arguments() {
        let mut out = [0i32; 10];
        assert_eq!(trs_item_layout(out.as_mut_ptr(), 10), 8);
        let want = layout_sizes();
        for k in 0..want.len() {
            assert_eq!(out[k], want[k] as i32, "entry {k}");
        }
        assert_eq!(trs_item_layout(out.as_mut_ptr(), 7), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(trs_item_layout(std::ptr::null_mut(), 10), ITEM_ERR_BAD_ARGUMENT);
    }

    #[test]
    fn view_rows_are_pinned_and_packed() {
        assert_eq!(std::mem::size_of::<NpcRowC>(), 12);
        assert_eq!(std::mem::offset_of!(NpcRowC, npc_type), 4);
        assert_eq!(std::mem::offset_of!(NpcRowC, direction), 8);
        // Eight flag bytes (active, dead, zone desert, the grab flags), then the team, the box.
        assert_eq!(std::mem::size_of::<PlayerRowC>(), 28);
        assert_eq!(std::mem::offset_of!(PlayerRowC, far_pickup), 7);
        assert_eq!(std::mem::offset_of!(PlayerRowC, team), 8);
        assert_eq!(std::mem::offset_of!(PlayerRowC, x), 12);
        assert_eq!(std::mem::offset_of!(PlayerRowC, y), 16);
        assert_eq!(std::mem::offset_of!(PlayerRowC, width), 20);
        assert_eq!(std::mem::offset_of!(PlayerRowC, height), 24);
    }

    #[test]
    fn view_setters_check_version_size_count_and_flags() {
        let npc = [NpcRowC { active: 1, npc_type: 22, direction: -1, ..Default::default() }];
        let words = [0u32; PENDING_TRANSFER_WORDS];
        assert_eq!(trs_item_set_pending_transfers(words.as_ptr(), PENDING_TRANSFER_WORDS as i32, ITEM_VIEW_VERSION), 0);
        assert_eq!(trs_item_set_pending_transfers(words.as_ptr(), PENDING_TRANSFER_WORDS as i32 - 1, ITEM_VIEW_VERSION), ITEM_ERR_BAD_HOST);
        assert_eq!(trs_item_set_pending_transfers(words.as_ptr(), PENDING_TRANSFER_WORDS as i32, ITEM_VIEW_VERSION + 1), ITEM_ERR_BAD_HOST);
        assert_eq!(trs_item_set_pending_transfers(std::ptr::null(), PENDING_TRANSFER_WORDS as i32, ITEM_VIEW_VERSION), 0);
        let ok = |rows: *const NpcRowC, count: i32, size: i32, version: u32| trs_item_set_npc_view(rows, count, size, version);
        assert_eq!(ok(npc.as_ptr(), 1, 12, ITEM_VIEW_VERSION), 0);
        assert_eq!(ok(npc.as_ptr(), 1, 12, ITEM_VIEW_VERSION + 1), ITEM_ERR_BAD_HOST);
        assert_eq!(ok(npc.as_ptr(), 1, 16, ITEM_VIEW_VERSION), ITEM_ERR_BAD_HOST);
        assert_eq!(ok(std::ptr::null(), 1, 12, ITEM_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(ok(npc.as_ptr(), -1, 12, ITEM_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(ok(npc.as_ptr(), NPC_VIEW_CAP as i32 + 1, 12, ITEM_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        let bad_flag = [NpcRowC { active: 2, ..Default::default() }];
        assert_eq!(ok(bad_flag.as_ptr(), 1, 12, ITEM_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        // An empty view needs no rows.
        assert_eq!(ok(std::ptr::null(), 0, 12, ITEM_VIEW_VERSION), 0);

        let player = [PlayerRowC { active: 1, team: 2, x: 10.0, y: 20.0, width: 20, height: 42, ..Default::default() }];
        let okp = |rows: *const PlayerRowC, count: i32, size: i32, version: u32| trs_item_set_player_view(rows, count, size, version);
        assert_eq!(okp(player.as_ptr(), 1, 28, ITEM_PLAYER_VIEW_VERSION), 0);
        assert_eq!(okp(player.as_ptr(), 1, 28, ITEM_VIEW_VERSION), ITEM_ERR_BAD_HOST, "the NPC view's version is not the player's");
        assert_eq!(okp(player.as_ptr(), 1, 24, ITEM_PLAYER_VIEW_VERSION), ITEM_ERR_BAD_HOST, "a 24-byte row from an old host");
        assert_eq!(okp(player.as_ptr(), 1, 12, ITEM_PLAYER_VIEW_VERSION), ITEM_ERR_BAD_HOST);
        assert_eq!(okp(std::ptr::null(), 1, 28, ITEM_PLAYER_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(okp(player.as_ptr(), 256, 28, ITEM_PLAYER_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        let bad_dead = [PlayerRowC { dead: 3, ..Default::default() }];
        assert_eq!(okp(bad_dead.as_ptr(), 1, 28, ITEM_PLAYER_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        let bad_far = [PlayerRowC { far_pickup: 2, ..Default::default() }];
        assert_eq!(okp(bad_far.as_ptr(), 1, 28, ITEM_PLAYER_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(okp(std::ptr::null(), 0, 28, ITEM_PLAYER_VIEW_VERSION), 0);
        assert_eq!(install_player_view(None), Ok(()));
        assert_eq!(install_npc_view(None), Ok(()));
    }

    #[test]
    fn player_row_grab_flags_pack_into_the_view() {
        let _g = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let rows = [PlayerRowC { active: 1, gold_ring: 1, treasure_magnet: 1, x: 10.0, y: 20.0, width: 20, height: 42, ..Default::default() }];
        assert_eq!(trs_item_set_player_view(rows.as_ptr(), 1, 28, ITEM_PLAYER_VIEW_VERSION), 0);
        let mut coin = WorldItem::default();
        coin.inner.type_ = 71;
        let env = NativeItemEnv::new(ItemWorldInput::default(), NoManagedBodies);
        // 42 + 350 (the gold ring for a coin) + 150 (the treasure magnet).
        assert_eq!(env.player_pickup(0, &coin).grab_range, 542);
        let bad = [PlayerRowC { active: 1, life_magnet: 2, ..Default::default() }];
        assert_eq!(trs_item_set_player_view(bad.as_ptr(), 1, 28, ITEM_PLAYER_VIEW_VERSION), ITEM_ERR_BAD_ARGUMENT);
        install_player_view(None).unwrap();
    }

    #[test]
    fn view_setters_install_the_rows_the_native_reads_answer_from() {
        // The views are process-wide: the grid lock serialises the tests that install them.
        let _g = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // The player view row 0 is active; the npc row 0 is a town-like active kill-credit NPC of type 22.
        let players = [PlayerRowC { active: 1, x: 10.0, y: 20.0, width: 20, height: 42, ..Default::default() }];
        assert_eq!(trs_item_set_player_view(players.as_ptr(), 1, 28, ITEM_PLAYER_VIEW_VERSION), 0);
        let npcs = [NpcRowC { active: 1, town_like: 1, kill_credit: 1, npc_type: 22, direction: -1, ..Default::default() }];
        assert_eq!(trs_item_set_npc_view(npcs.as_ptr(), 1, 12, ITEM_VIEW_VERSION), 0);
        let input = ItemWorldInput::default();
        let env = NativeItemEnv::new(input, NoManagedBodies);
        assert!(env.player_active(0));
        assert_eq!(env.npc_type(0), 22);
        assert!(env.fault().is_none());
        install_player_view(None).unwrap();
        install_npc_view(None).unwrap();
    }

    #[test]
    fn item_world_input_flags_are_distinct_bits() {
        let input = ItemWorldInput { flags: ITEM_WORLD_EXPERT | ITEM_WORLD_RAINING, ..Default::default() };
        assert!(input.has(ITEM_WORLD_EXPERT) && input.has(ITEM_WORLD_RAINING));
        assert!(!input.has(ITEM_WORLD_DAY_TIME));
    }
}
