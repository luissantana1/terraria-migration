//! The production [`WorldEnv`] of the world item pump (plans/59 ABI 38, step 1b).
//!
//! Tile reads come from the native tile grid (`tile_grid.rs`, the grid the player and NPC reads use), bounded by the
//! packed [`ItemWorldInput`]. The scalars (net mode, my player, expert, day/rain/dd2 flags, spawns, `maxRaining`) are the
//! same input. `Main.rand` is the native stream, which the pump imports and exports around every command.
//!
//! Nothing here calls back into managed code. A read that needs managed state (a player, an NPC, the item defaults, a
//! shimmer transform, a net message) has no answer here: it records [`ITEM_ERR_UNSUPPORTED`] and returns a neutral value,
//! and the step commits nothing (see `pump.rs`, `ItemStream::fault`). The managed bodies (`GetPickedUpByMonsters_*`,
//! `GetShimmered`, `UpdateItem_VisualEffects`) are the [`ManagedBodies`] of the env: the production env has none
//! ([`NoManagedBodies`]), because the pump yields them as services instead of calling them.

use std::cell::Cell;

use super::pump::{ItemStream, ITEM_ERR_BAD_ARGUMENT, ITEM_ERR_UNSUPPORTED};
use super::defaults::{apply_defaults, ColorValue, DefaultsEnv};
use super::registry;
use super::variant_table::CONDITION_REMIX_WORLD;
use super::world::{Effect, NetMessage, Presentation, Vec2, WorldEnv, WorldItem, NO_PLAYER};
use super::world_ffi::{ItemWorldInput, ITEM_WORLD_DAY_TIME, ITEM_WORLD_DD2_ONGOING, ITEM_WORLD_EXPERT, ITEM_WORLD_RAINING, ITEM_WORLD_REMIX, ITEM_WORLD_WORLD_SURFACE};
use super::id_sets::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY;
use super::world_owner::{item_grab_range, item_hitbox, PlayerGrabFlags, PlayerPickupView, Rect};
use super::world_voodoo::NpcStrikeEnv;
use std::sync::Mutex;
use super::native_lookups;
use super::lookup_table;
use super::stacking::ItemLookups;
use super::inventory::{InventoryEnv, LogTarget};
use crate::item_record::ItemRecord;
use crate::npc::NpcRng;
use crate::tile_grid;
use crate::collision_remaining::{self, TrsEntityState};
use crate::unified_random::UnifiedRandom;

/// The native tile grid is missing, or does not match the packed input's bounds.
pub const ITEM_ERR_GRID: i32 = -9;
/// `Main.rand` could not be drawn (a bad bound). -11 is `ERR_RECIPE_BOOK`, so this is -12.
pub const ITEM_ERR_RAND: i32 = -12;

/// The managed bodies of the item physics: the calls the pump would otherwise make into managed code. Each one draws
/// `Main.rand` from the stream it is given (the managed body does the same draws in pristine's order).
pub trait ManagedBodies {
    fn monster_pickups_special(&mut self, rng: &mut UnifiedRandom, item: &mut WorldItem) -> Result<(), i32>;
    fn monster_pickups_money(&mut self, rng: &mut UnifiedRandom, item: &mut WorldItem) -> Result<(), i32>;
    fn get_shimmered(&mut self, rng: &mut UnifiedRandom, item: &mut WorldItem) -> Result<(), i32>;
    fn visual_effects(&mut self, rng: &mut UnifiedRandom, item: &WorldItem) -> Result<(), i32>;
    /// A presentation site (`WetEnter`, `WetExit`, ...): the managed dust or sound, which draws `Main.rand` inside it.
    fn presentation(&mut self, _rng: &mut UnifiedRandom, _p: &Presentation) -> Result<(), i32> {
        Err(ITEM_ERR_UNSUPPORTED)
    }
    /// A net message the physics sends (`SyncItem`, `SlotFreed`, ...): the managed `NetMessage.SendData`.
    fn net_send(&mut self, _m: &NetMessage) -> Result<(), i32> {
        Err(ITEM_ERR_UNSUPPORTED)
    }
}

/// The defaults table's inputs, native where this build has them: `ItemID.Count` (the registry), the remix world flag
/// (the packed input), `Main.projHook`, `IsAMaterial` and the dyes (`native_lookups`). `infectedSeed` and the other world
/// conditions have no native copy yet: they are recorded in `fault` and answered with a neutral value, so the run is refused.
pub(crate) struct NativeDefaults<'a> {
    remix: bool,
    fault: &'a Cell<i32>,
    rec: Option<PickupRecorder<'a>>,
}

/// ABI 39 part 4: a pickup's presentation side effects, recorded in the order the native GetItem makes them (the owner's
/// KillMe inventory[58] pickup yields them as ordered CALLs). `my_player` is `Main.myPlayer == whoAmI`, `use_void_bag` is
/// `useVoidBag()`; both are read by the caller.
pub(crate) struct PickupRecorder<'a> {
    pub log: &'a std::cell::RefCell<Vec<PickupEffect>>,
    pub my_player: bool,
    pub use_void_bag: bool,
    /// `IsVoidVaultEnabled` when the caller knows it (the chest buttons); `None` keeps the fault (no native copy).
    pub void_vault: Option<bool>,
}

/// One presentation side effect of a pickup (`SoundEngine.PlaySound`, `GetItemLogger.Add`, `PopupText.NewText`,
/// `AchievementsHelper.NotifyItemPickup`, `LucyAxeMessage.Create`). The item is the record the pickup passes to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PickupEffect {
    Sound(i32),
    Log { target: LogTarget, slot: usize, context: i32, count: i32 },
    Popup { item: ItemRecord, count: i32, long_text: bool, void: bool },
    Notify { item: ItemRecord, count: Option<i32> },
    LucyAxe,
}

impl<'a> NativeDefaults<'a> {
    /// The native defaults env: `remix` is `Main.remixWorld`; the first lookup with no native copy sets `fault`.
    pub(crate) fn new(remix: bool, fault: &'a Cell<i32>) -> Self {
        NativeDefaults { remix, fault, rec: None }
    }

    /// The same env with the pickup side effects recorded (no fault for them).
    pub(crate) fn recording(remix: bool, fault: &'a Cell<i32>, rec: PickupRecorder<'a>) -> Self {
        NativeDefaults { remix, fault, rec: Some(rec) }
    }

    fn record(&self, e: PickupEffect) -> bool {
        match &self.rec {
            Some(r) => {
                r.log.borrow_mut().push(e);
                true
            }
            None => false,
        }
    }

    fn lack<T>(&self, neutral: T) -> T {
        if self.fault.get() == 0 {
            self.fault.set(ITEM_ERR_UNSUPPORTED);
        }
        neutral
    }
}

// `Main.projHook`, `vanityPet`, `lightPet`: native (`native_lookups`), the same answers as the item pump's env.
impl ItemLookups for NativeDefaults<'_> {
    fn proj_hook(&self, id: i32) -> bool {
        native_lookups::proj_hook(id)
    }
    fn vanity_pet(&self, buff: i32) -> bool {
        native_lookups::vanity_pet(buff)
    }
    fn light_pet(&self, buff: i32) -> bool {
        native_lookups::light_pet(buff)
    }
}

// The inventory side effects (sounds, popups, logs, achievements) are not part of the native inventory core that the
// player pump runs (the coin merge, `TurnToAir`, `ConsumeItem`, `DropItems`); a call to one of them records a fault, so a
// step that would need it is refused and its caller keeps the managed path.
impl InventoryEnv for NativeDefaults<'_> {
    fn play_sound(&mut self, id: i32) {
        if !self.record(PickupEffect::Sound(id)) {
            self.lack(())
        }
    }
    fn popup_pickup(&mut self, item: &ItemRecord, count: i32, long_text: bool) {
        if !self.record(PickupEffect::Popup { item: *item, count, long_text, void: false }) {
            self.lack(())
        }
    }
    fn popup_void(&mut self, item: &ItemRecord, count: i32, long_text: bool) {
        if !self.record(PickupEffect::Popup { item: *item, count, long_text, void: true }) {
            self.lack(())
        }
    }
    fn log_add(&mut self, target: LogTarget, slot: usize, context: i32, count: i32) {
        if !self.record(PickupEffect::Log { target, slot, context, count }) {
            self.lack(())
        }
    }
    fn notify_pickup(&mut self, item: &ItemRecord, count: Option<i32>) {
        if !self.record(PickupEffect::Notify { item: *item, count }) {
            self.lack(())
        }
    }
    fn lucy_axe_message(&mut self) {
        if !self.record(PickupEffect::LucyAxe) {
            self.lack(())
        }
    }
    fn is_my_player(&self) -> bool {
        match &self.rec {
            Some(r) => r.my_player,
            None => self.lack(false),
        }
    }
    fn use_void_bag(&self) -> bool {
        match &self.rec {
            Some(r) => r.use_void_bag,
            None => self.lack(false),
        }
    }
    fn void_vault_enabled(&self) -> bool {
        match self.rec.as_ref().and_then(|r| r.void_vault) {
            Some(v) => v,
            None => self.lack(false),
        }
    }
}

impl DefaultsEnv for NativeDefaults<'_> {
    fn item_count(&self) -> i32 {
        match registry::item_count() {
            Ok(n) => n,
            Err(_) => self.lack(0),
        }
    }
    fn proj_hook(&self, id: i32) -> bool {
        native_lookups::proj_hook(id)
    }
    fn variant_condition(&self, condition: u8) -> bool {
        // Remix comes with the run (sweeps vary it per case); the other world conditions from the pushed world state.
        if condition == CONDITION_REMIX_WORLD {
            self.remix
        } else {
            match super::registry::world_condition(condition) {
                Some(b) => b,
                None => self.lack(false),
            }
        }
    }
    fn infected_seed(&self) -> bool {
        match super::registry::world_infected_seed() {
            Some(b) => b,
            None => self.lack(false),
        }
    }
    fn is_a_material(&self, id: i32) -> bool {
        match native_lookups::is_a_material(id) {
            Ok(b) => b,
            Err(_) => self.lack(false),
        }
    }
    fn dye_armor(&self, id: i32) -> i32 {
        native_lookups::dye_armor(id)
    }
    fn dye_hair(&self, id: i32) -> i32 {
        native_lookups::dye_hair(id)
    }
}

/// The production bodies: none. Every body is refused, so a physics path that reaches one never runs natively.
pub struct NoManagedBodies;

impl ManagedBodies for NoManagedBodies {
    fn monster_pickups_special(&mut self, _rng: &mut UnifiedRandom, _item: &mut WorldItem) -> Result<(), i32> {
        Err(ITEM_ERR_UNSUPPORTED)
    }
    fn monster_pickups_money(&mut self, _rng: &mut UnifiedRandom, _item: &mut WorldItem) -> Result<(), i32> {
        Err(ITEM_ERR_UNSUPPORTED)
    }
    fn get_shimmered(&mut self, _rng: &mut UnifiedRandom, _item: &mut WorldItem) -> Result<(), i32> {
        Err(ITEM_ERR_UNSUPPORTED)
    }
    fn visual_effects(&mut self, _rng: &mut UnifiedRandom, _item: &WorldItem) -> Result<(), i32> {
        Err(ITEM_ERR_UNSUPPORTED)
    }
}

/// The env of one export call (or one direct run in a test): the packed scalars, the native stream, the managed bodies,
/// and the first failure recorded during the step.
pub struct NativeItemEnv<M: ManagedBodies> {
    input: ItemWorldInput,
    rng: UnifiedRandom,
    bodies: M,
    fault: Cell<i32>,
}

impl<M: ManagedBodies> NativeItemEnv<M> {
    /// The stream is a placeholder until the first step imports the caller's.
    pub fn new(input: ItemWorldInput, bodies: M) -> Self {
        NativeItemEnv { input, rng: UnifiedRandom::new(0), bodies, fault: Cell::new(0) }
    }

    /// The stream as the env holds it now (the direct run's reference state in tests).
    pub fn rng(&self) -> &UnifiedRandom {
        &self.rng
    }

    fn trap(&self, code: i32) {
        if self.fault.get() == 0 {
            self.fault.set(code);
        }
    }

    /// A tile answer, or the grid's failure recorded and `default` returned.
    fn read<T>(&self, r: Result<T, i32>, default: T) -> T {
        match r {
            Ok(v) => v,
            Err(_) => {
                self.trap(ITEM_ERR_GRID);
                default
            }
        }
    }

    /// A read with no native answer: recorded as unsupported.
    fn unanswered<T>(&self, default: T) -> T {
        self.trap(ITEM_ERR_UNSUPPORTED);
        default
    }

    fn draw(&mut self, max: i32) -> i32 {
        match self.rng.next_max(max) {
            Ok(v) => v,
            Err(()) => {
                self.trap(ITEM_ERR_RAND);
                0
            }
        }
    }

    /// `WorldGen.InWorld(x, y, fluff)` against the packed `Main.maxTilesX/Y`.
    fn inside(&self, x: i32, y: i32, fluff: i32) -> bool {
        !(x < fluff || x >= self.input.max_tiles_x - fluff || y < fluff || y >= self.input.max_tiles_y - fluff)
    }

    fn run_body(&mut self, r: Result<(), i32>) {
        if let Err(code) = r {
            self.trap(code);
        }
    }
}

impl<M: ManagedBodies> ItemStream for NativeItemEnv<M> {
    fn export_rng(&self) -> NpcRng {
        NpcRng::from_rng(&self.rng)
    }
    fn import_rng(&mut self, rng: &NpcRng) -> Result<(), i32> {
        self.rng = rng.to_rng()?;
        Ok(())
    }
    fn fault(&self) -> Option<i32> {
        match self.fault.get() {
            0 => None,
            code => Some(code),
        }
    }
}

impl<M: ManagedBodies> ItemLookups for NativeItemEnv<M> {
    // `Main.projHook`, `vanityPet`, `lightPet`: native (`native_lookups`).
    fn proj_hook(&self, id: i32) -> bool {
        native_lookups::proj_hook(id)
    }
    fn vanity_pet(&self, buff: i32) -> bool {
        native_lookups::vanity_pet(buff)
    }
    fn light_pet(&self, buff: i32) -> bool {
        native_lookups::light_pet(buff)
    }
}

/// One NPC slot as the voodoo loop reads it (`Main.npc[i]`'s fields and the kill-credit check).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcRow {
    pub active: bool,
    pub npc_type: i32,
    pub direction: i32,
    pub town_like: bool,
    pub kill_credit: bool,
}

/// An NPC effect the voodoo loop asks for, in the order the direct run makes them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NpcEffect {
    Kill(i32),
    Strike { index: i32, damage: i32, knockback: f32, hit_direction: i32 },
    WallOfFlesh { x: f32, y: f32 },
}

/// One player slot as the item reads need it (`Main.player[i]`: active, dead, team, the box, `ZoneDesert`, and the grab
/// flags of `GetItemGrabRange`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerRow {
    pub active: bool,
    pub dead: bool,
    pub team: i32,
    pub position: Vec2,
    pub width: i32,
    pub height: i32,
    pub zone_desert: bool,
    pub grab: PlayerGrabFlags,
}

/// `PlayerPickupView` of a slot for `item`: the grab range is `GetItemGrabRange(item)`, the hitbox is `Player.Hitbox`.
pub fn pickup_view(row: &PlayerRow, item: &WorldItem) -> PlayerPickupView {
    PlayerPickupView {
        active: row.active,
        dead: row.dead,
        position: row.position,
        width: row.width,
        height: row.height,
        mana_magnet: row.grab.mana_magnet,
        life_magnet: row.grab.life_magnet,
        grab_range: item_grab_range(row.grab, item),
        hitbox: Rect { x: row.position.x as i32, y: row.position.y as i32, w: row.width, h: row.height },
    }
}

/// The vanilla player slot count (`Main.player`). A host installs at most this many rows.
pub const PLAYER_VIEW_CAP: usize = 255;
/// The vanilla NPC slot count (`Main.npc`). A host installs at most this many rows.
pub const NPC_VIEW_CAP: usize = 200;

/// The NPC view the native NPC reads answer from, one row per slot. Installed by the host with the tile grid; `None`
/// leaves the reads unanswered (the step is refused).
static NPC_VIEW: Mutex<Option<Vec<NpcRow>>> = Mutex::new(None);
/// `Wiring.HopperGrabHitboxSize / 2` (192 / 2): the inflate of the item's hitbox for the hopper scan.
const HOPPER_GRAB_HALF: i32 = 96;
/// The rows the pending-transfer set covers (`Main.item`), one bit each.
pub const PENDING_TRANSFER_WORDS: usize = (crate::item::world::ITEM_TABLE_ROWS + 31) / 32;
static PENDING_TRANSFERS: Mutex<Option<[u32; PENDING_TRANSFER_WORDS]>> = Mutex::new(None);

fn bit_set(words: &[u32; PENDING_TRANSFER_WORDS], row: i32) -> bool {
    let Ok(r) = usize::try_from(row) else { return false };
    r < crate::item::world::ITEM_TABLE_ROWS && words[r / 32] & (1 << (r % 32)) != 0
}

/// Installs the pending-transfer set (`None` leaves the read unanswered): bit `r` set when row `r` is the source or the
/// destination of a pending transfer (`EmergencyStacking.PendingTransfers`), packed by the host once per tick.
pub fn install_pending_transfers(words: Option<[u32; PENDING_TRANSFER_WORDS]>) {
    *lock_or_recover(&PENDING_TRANSFERS) = words;
}

/// The player view the native player reads answer from (`FindClosest`, `player_active`, `ZoneDesert`). Packed once per
/// tick by the host; `None` leaves the reads unanswered.
static PLAYER_VIEW: Mutex<Option<Vec<PlayerRow>>> = Mutex::new(None);

/// Installs the NPC view (`None` leaves the reads unanswered). Refused above [`NPC_VIEW_CAP`] rows.
pub fn install_npc_view(view: Option<Vec<NpcRow>>) -> Result<(), i32> {
    if view.as_ref().is_some_and(|v| v.len() > NPC_VIEW_CAP) {
        return Err(ITEM_ERR_BAD_ARGUMENT);
    }
    *lock_or_recover(&NPC_VIEW) = view;
    Ok(())
}

/// Installs the player view (`None` leaves the reads unanswered). Refused above [`PLAYER_VIEW_CAP`] rows.
pub fn install_player_view(view: Option<Vec<PlayerRow>>) -> Result<(), i32> {
    if view.as_ref().is_some_and(|v| v.len() > PLAYER_VIEW_CAP) {
        return Err(ITEM_ERR_BAD_ARGUMENT);
    }
    *lock_or_recover(&PLAYER_VIEW) = view;
    Ok(())
}

/// The slot `index` of the installed view. `None` when no view is installed (the read is unanswered). A slot past the
/// installed rows is an empty slot (`Main.player`'s default: inactive), so the host packs the slots it has.
fn player_view_row(index: i32) -> Option<PlayerRow> {
    let view = lock_or_recover(&PLAYER_VIEW);
    let rows = view.as_ref()?;
    Some(usize::try_from(index).ok().and_then(|i| rows.get(i)).copied().unwrap_or_default())
}

/// `Player.FindClosest(position, width, height)` (pristine Player.cs 4934, the port in `projectile/targeting.rs`) over the
/// view: the first active player is the default, then the nearest living active player by the Manhattan distance between
/// the centres. Returns 0 when no player is active, as pristine does.
pub fn closest_in_view(view: &[PlayerRow], position: Vec2, width: i32, height: i32) -> i32 {
    let mut result = 0i32;
    if let Some(i) = view.iter().position(|p| p.active) {
        result = i as i32;
    }
    let mut best = -1.0f32;
    let (cx, cy) = (position.x + (width / 2) as f32, position.y + (height / 2) as f32);
    for (j, p) in view.iter().enumerate() {
        if !p.active || p.dead {
            continue;
        }
        let d = (p.position.x + (p.width / 2) as f32 - cx).abs() + (p.position.y + (p.height / 2) as f32 - cy).abs();
        if best == -1.0 || d < best {
            best = d;
            result = j as i32;
        }
    }
    result
}
/// The NPC effects of a view-backed run, in order (the host applies them; the native run records them).
static NPC_EFFECTS: Mutex<Vec<NpcEffect>> = Mutex::new(Vec::new());

fn lock_or_recover<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn npc_view_len() -> Option<usize> {
    lock_or_recover(&NPC_VIEW).as_ref().map(|v| v.len())
}

fn npc_view_row(index: i32) -> Option<NpcRow> {
    let view = lock_or_recover(&NPC_VIEW);
    view.as_ref()?.get(usize::try_from(index).ok()?).copied()
}

/// Records an NPC effect (a view-backed run only).
pub fn push_npc_effect(e: NpcEffect) {
    lock_or_recover(&NPC_EFFECTS).push(e);
}

/// Takes the recorded NPC effects.
pub fn take_npc_effects() -> Vec<NpcEffect> {
    std::mem::take(&mut *lock_or_recover(&NPC_EFFECTS))
}

impl<M: ManagedBodies> NativeItemEnv<M> {
    /// The NPC row `index` (unanswered when no view is installed or the index is out of range).
    fn npc(&self, index: i32) -> NpcRow {
        match npc_view_row(index) {
            Some(row) => row,
            None => self.unanswered(NpcRow::default()),
        }
    }

    /// An NPC effect: recorded when a view is installed, otherwise unsupported (the managed side makes it).
    fn npc_effect(&mut self, e: NpcEffect) {
        if npc_view_len().is_some() {
            push_npc_effect(e);
        } else {
            self.trap(ITEM_ERR_UNSUPPORTED);
        }
    }
}

impl<M: ManagedBodies> NpcStrikeEnv for NativeItemEnv<M> {
    fn max_npcs(&self) -> i32 {
        match npc_view_len() {
            Some(n) => n as i32,
            None => self.unanswered(0),
        }
    }
    fn npc_active(&self, index: i32) -> bool {
        self.npc(index).active
    }
    fn npc_type(&self, index: i32) -> i32 {
        self.npc(index).npc_type
    }
    fn npc_direction(&self, index: i32) -> i32 {
        self.npc(index).direction
    }
    fn npc_is_town_like(&self, index: i32) -> bool {
        self.npc(index).town_like
    }
    fn npc_valid_for_kill_credit(&self, index: i32) -> bool {
        self.npc(index).kill_credit
    }
    fn register_kill(&mut self, index: i32) {
        self.npc_effect(NpcEffect::Kill(index));
    }
    fn strike_npc_no_interaction(&mut self, index: i32, damage: i32, knockback: f32, hit_direction: i32) {
        self.npc_effect(NpcEffect::Strike { index, damage, knockback, hit_direction });
    }
    fn spawn_wof(&mut self, x: f32, y: f32) {
        self.npc_effect(NpcEffect::WallOfFlesh { x, y });
    }
}

impl<M: ManagedBodies> WorldEnv for NativeItemEnv<M> {
    fn net_mode(&self) -> i32 {
        self.input.net_mode
    }
    fn my_player(&self) -> i32 {
        self.input.my_player
    }
    fn expert_mode(&self) -> bool {
        self.input.has(ITEM_WORLD_EXPERT)
    }
    fn game_update_count(&self) -> i32 {
        self.input.game_update_count
    }
    fn day_time(&self) -> bool {
        self.input.has(ITEM_WORLD_DAY_TIME)
    }
    fn remix_world(&self) -> bool {
        self.input.has(ITEM_WORLD_REMIX)
    }
    fn world_surface(&self) -> bool {
        self.input.has(ITEM_WORLD_WORLD_SURFACE)
    }
    fn raining(&self) -> bool {
        self.input.has(ITEM_WORLD_RAINING)
    }
    fn max_raining(&self) -> f32 {
        self.input.max_raining
    }
    fn day_rate(&self) -> i32 {
        self.input.day_rate
    }
    fn dd2_ongoing(&self) -> bool {
        self.input.has(ITEM_WORLD_DD2_ONGOING)
    }
    fn local_spawn(&self) -> (i32, i32) {
        (self.input.local_spawn_x, self.input.local_spawn_y)
    }
    fn world_spawn(&self) -> (i32, i32) {
        (self.input.world_spawn_x, self.input.world_spawn_y)
    }
    fn rand(&mut self, max: i32) -> i32 {
        self.draw(max)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        min + self.draw(max - min)
    }
    fn rand_float(&mut self) -> f32 {
        self.rng.next_double() as f32
    }
    fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool {
        self.inside(x, y, fluff)
    }
    fn tile_loaded(&self, x: i32, y: i32) -> bool {
        let cell = self.read(tile_grid::item_tile_cell(x, y, self.input.max_tiles_x, self.input.max_tiles_y), None);
        cell.is_some()
    }
    fn tile_liquid(&self, x: i32, y: i32) -> i32 {
        let cell = self.read(tile_grid::item_tile_cell(x, y, self.input.max_tiles_x, self.input.max_tiles_y), None);
        cell.map_or(0, |c| c.liquid as i32)
    }
    fn tile_shimmer(&self, x: i32, y: i32) -> bool {
        // `Tile.shimmer()`: a liquid tile whose liquid kind is shimmer (3), the kind the native wet collision reads.
        let cell = self.read(tile_grid::item_tile_cell(x, y, self.input.max_tiles_x, self.input.max_tiles_y), None);
        cell.is_some_and(|c| c.liquid > 0 && c.liquid_type == 3)
    }
    fn wall_allows_wind(&self, x: i32, y: i32) -> bool {
        // `WallID.Sets.AllowsWind[Main.tile[x, y].wall]`: the generated set over the grid's wall. An absent cell reads
        // as air (no wall), as the other item reads do; the caller has checked `in_world` first.
        let cell = self.read(tile_grid::item_tile_cell(x, y, self.input.max_tiles_x, self.input.max_tiles_y), None);
        cell.is_some_and(|c| lookup_table::WALL_ALLOWS_WIND.get(c.wall as i32) == 1)
    }
    fn surface_for_atmospherics(&self, _x: i32, y: i32) -> bool {
        // `WorldGen.IsSurfaceForAtmospherics(tileCoords)`: the remix rule (below the rock layer, above the bottom 350
        // rows), else the rows at or above `Main.worldSurface`. Only the scalars are read; no tile.
        let (sy, max_y) = (y as f64, self.input.max_tiles_y);
        if self.input.has(ITEM_WORLD_REMIX) {
            return sy > self.input.rock_layer && y < max_y - 350;
        }
        sy <= self.input.world_surface_y
    }
    fn lava_collision(&self, position: Vec2, width: i32, height: i32) -> bool {
        let r = tile_grid::item_lava_collision(position.x, position.y, width, height, self.input.max_tiles_x, self.input.max_tiles_y);
        self.read(r, false)
    }
    fn wet_collision(&self, position: Vec2, width: i32, height: i32) -> (bool, bool, bool) {
        let r = tile_grid::item_wet_collision(position.x, position.y, width, height, self.input.max_tiles_x, self.input.max_tiles_y);
        self.read(r, (false, false, false))
    }
    fn conveyor_belt(&self, position: &mut Vec2, width: i32, height: i32, velocity: &mut Vec2) -> bool {
        // `ApplyConveyorBeltMovementToVelocity` over the native grid: the belts under and beside the item (the contacts the
        // grid's conveyor table names) move its position and velocity, and say whether it is on one.
        let e = TrsEntityState { x: position.x, y: position.y, velocity_x: velocity.x, velocity_y: velocity.y, width, height, ..Default::default() };
        match collision_remaining::item_apply_conveyor(e, self.input.max_tiles_x, self.input.max_tiles_y) {
            Ok((out, on_belt)) => {
                *position = Vec2 { x: out.x, y: out.y };
                *velocity = Vec2 { x: out.velocity_x, y: out.velocity_y };
                on_belt
            }
            Err(_) => {
                self.trap(ITEM_ERR_GRID);
                false
            }
        }
    }
    fn tile_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32) -> Vec2 {
        let r = tile_grid::item_tile_collision(position.x, position.y, velocity.x, velocity.y, width, height, self.input.max_tiles_x, self.input.max_tiles_y);
        let (x, y) = self.read(r, (velocity.x, velocity.y));
        Vec2 { x, y }
    }
    fn slope_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, gravity: f32) -> [f32; 4] {
        let r = tile_grid::item_slope_collision(position.x, position.y, velocity.x, velocity.y, width, height, gravity, self.input.max_tiles_x, self.input.max_tiles_y);
        self.read(r, [position.x + velocity.x, position.y + velocity.y, velocity.x, velocity.y])
    }
    fn can_shimmer(&self, _record: &ItemRecord) -> bool {
        // `Item.CanShimmer()` reads the transform tables (managed until the shimmer phase, step 2).
        self.unanswered(false)
    }
    fn set_defaults(&mut self, record: &mut ItemRecord, item_type: i32) {
        // `Item.SetDefaults(type)` from the native defaults table. A `UseSound` assignment is a field write (no sound plays
        // here) and a tooltip rebuild is presentation (see below); a colour, or a lookup with no native copy (`NativeDefaults`),
        // is refused, so the step commits nothing.
        let fault = Cell::new(0);
        let env = NativeDefaults { remix: self.input.flags & ITEM_WORLD_REMIX != 0, fault: &fault, rec: None };
        let out = apply_defaults(record, item_type, &env);
        match out {
            // `RebuildTooltip()` is accepted: the tooltip text is managed presentation state, not a field of the record that
            // the physics reads (the host rebuilds it when the item is drawn).
            Ok(o) if fault.get() == 0 && matches!(o.color, ColorValue::Default) => {}
            _ => self.trap(ITEM_ERR_UNSUPPORTED),
        }
    }
    fn closest_player(&self, position: Vec2, width: i32, height: i32) -> i32 {
        let answer = lock_or_recover(&PLAYER_VIEW).as_ref().map(|v| closest_in_view(v, position, width, height));
        match answer {
            Some(p) => p,
            None => self.unanswered(NO_PLAYER),
        }
    }
    fn player_zone_desert(&self, player: i32) -> bool {
        match player_view_row(player) {
            Some(r) => r.zone_desert,
            None => self.unanswered(false),
        }
    }
    fn effect(&mut self, effect: Effect) {
        match effect {
            // The presentation body (the managed dust or sound) runs here in a direct run. The pump yields it instead, so
            // the production bodies (none) refuse it.
            Effect::Presentation(p) => {
                let r = self.bodies.presentation(&mut self.rng, &p);
                self.run_body(r);
            }
            // The net send is the managed body (the pump yields SlotFreed and SyncItem as NET_SEND commands instead).
            Effect::Net(m) => {
                let r = self.bodies.net_send(&m);
                self.run_body(r);
            }
            // Shimmered spawns are not yield points yet.
            _ => self.trap(ITEM_ERR_UNSUPPORTED),
        }
    }
    fn monster_pickups_special(&mut self, item: &mut WorldItem) {
        let r = self.bodies.monster_pickups_special(&mut self.rng, item);
        self.run_body(r);
    }
    fn monster_pickups_money(&mut self, item: &mut WorldItem) {
        let r = self.bodies.monster_pickups_money(&mut self.rng, item);
        self.run_body(r);
    }
    fn get_shimmered(&mut self, item: &mut WorldItem) {
        let r = self.bodies.get_shimmered(&mut self.rng, item);
        self.run_body(r);
    }
    fn visual_effects(&mut self, item: &WorldItem) {
        let r = self.bodies.visual_effects(&mut self.rng, item);
        self.run_body(r);
    }
    fn player_pickup(&self, player: i32, item: &WorldItem) -> PlayerPickupView {
        match player_view_row(player) {
            Some(r) => pickup_view(&r, item),
            None => self.unanswered(PlayerPickupView::default()),
        }
    }
    fn can_pull_item(&mut self, _player: i32, _item: &WorldItem) -> bool {
        // The pump never calls this: it yields the CanPullItem SERVICE (`owner_scan`). A direct call here has no answer.
        self.unanswered(false)
    }
    fn player_active(&self, player: i32) -> bool {
        match player_view_row(player) {
            Some(r) => r.active,
            None => self.unanswered(false),
        }
    }
    fn hopper_in_range(&self, item: &WorldItem) -> bool {
        // `Wiring.IsHopperInRangeOf`: the hitbox inflated by HopperGrabHitboxSize / 2 (96), its tile box clamped by
        // `Point.ClampedInWorld`, which clamps Y to `maxTilesX - 1` (pristine's own expression; kept as written).
        if ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.get(item.inner.type_) == 1 {
            return false;
        }
        let hb = item_hitbox(item).inflate(HOPPER_GRAB_HALF, HOPPER_GRAB_HALF);
        let clamp = |v: i32, hi: i32| v.clamp(0, hi);
        let max_x = self.input.max_tiles_x;
        let (x0, y0) = (clamp(hb.x >> 4, max_x - 1), clamp(hb.y >> 4, max_x - 1));
        let (x1, y1) = (clamp((hb.x + hb.w) >> 4, max_x - 1), clamp((hb.y + hb.h) >> 4, max_x - 1));
        self.read(tile_grid::item_hopper_in_range(x0, y0, x1, y1), false)
    }
    fn pending_transfer_involving(&self, item: &WorldItem) -> bool {
        // `EmergencyStacking.HasPendingTransferInvolving`: the host's per-row set (`set_pending_transfers`).
        match lock_or_recover(&PENDING_TRANSFERS).as_ref() {
            Some(bits) => bit_set(bits, item.who_am_i),
            None => self.unanswered(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::defaults::apply_defaults;
    use crate::item::pump::{
        ITEM_CMD_STRIKE_NPC, ITEM_SERVICE_REGISTER_KILL, ITEM_SERVICE_SPAWN_WOF,
        presentation_command_effect, trs_item_update_resume, trs_item_update_route, trs_item_update_start, ItemCommand, ItemHostResult, ItemState,
        ITEM_CMD_DONE, ITEM_CMD_NET_SEND, ITEM_CMD_PRESENTATION,
        ITEM_CMD_SERVICE, ITEM_ENTRY_UPDATE_ITEM, ITEM_ERR_BAD_ARGUMENT, ITEM_ERR_BAD_STATE, ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL,
        ITEM_SERVICE_VISUAL_EFFECTS,
    };
    use crate::item::world::tests::FakeEnv;
    use crate::item::world::{update_item, WorldError, NET_CLIENT, NET_SINGLE, ITEM_TABLE_ROWS};
    use crate::item::world_ffi::{WorldItemC, ITEM_WORLD_DAY_TIME, ITEM_WORLD_WORLD_SURFACE};
    use crate::item_record::ItemRecord;
    use crate::npc::NpcRng;
    use crate::tile_grid::{grid, tests::{empty_grid, TEST_GRID_LOCK}, TileRecord};
    use crate::unified_random::UnifiedRandom;
    use std::sync::MutexGuard;

    /// The test grid: 64 columns, 100 rows (the liquid search stops 40 rows above the bottom, as pristine does).
    const W: usize = 64;
    const H: usize = 100;

    /// The test's managed bodies: the visual service draws `Main.rand` as the FakeEnv does; the pickups change nothing.
    struct DrawingBodies;

    impl ManagedBodies for DrawingBodies {
        fn monster_pickups_special(&mut self, _rng: &mut UnifiedRandom, _item: &mut WorldItem) -> Result<(), i32> {
            Ok(())
        }
        fn monster_pickups_money(&mut self, _rng: &mut UnifiedRandom, _item: &mut WorldItem) -> Result<(), i32> {
            Ok(())
        }
        fn get_shimmered(&mut self, _rng: &mut UnifiedRandom, _item: &mut WorldItem) -> Result<(), i32> {
            Err(ITEM_ERR_UNSUPPORTED)
        }
        fn visual_effects(&mut self, rng: &mut UnifiedRandom, _item: &WorldItem) -> Result<(), i32> {
            rng.next_max(10).map(|_| ()).map_err(|_| ITEM_ERR_RAND)
        }
        fn net_send(&mut self, _m: &NetMessage) -> Result<(), i32> {
            Ok(())
        }
        fn presentation(&mut self, rng: &mut UnifiedRandom, p: &Presentation) -> Result<(), i32> {
            match p {
                Presentation::WetEnter { .. }
                | Presentation::WetExit { .. }
                | Presentation::DespawnDayItem
                | Presentation::DespawnFairyItem
                | Presentation::DespawnDd2 { .. }
                | Presentation::ShimmerSparkle => rng.next_max(10).map(|_| ()).map_err(|_| ITEM_ERR_RAND),
                Presentation::ShimmerLight { .. } => Ok(()),
                _ => Err(ITEM_ERR_UNSUPPORTED),
            }
        }
    }

    /// Takes the test grid lock and installs `grid` (or none).
    fn install(g: Option<crate::tile_grid::Grid>) -> MutexGuard<'static, ()> {
        let guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // The registry count the native lookups read (the recipe book needs it; tests take the vanilla count).
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        *grid().lock().unwrap_or_else(|e| e.into_inner()) = g;
        install_npcs(None);
        install_player_view(None).unwrap();
        install_pending_transfers(None);
        guard
    }

    fn player_at(x: f32, y: f32, zone_desert: bool) -> PlayerRow {
        PlayerRow { active: true, dead: false, team: 0, position: Vec2::new(x, y), width: 20, height: 42, zone_desert, grab: PlayerGrabFlags::default() }
    }

    #[test]
    fn variant_conditions_come_from_the_pushed_world() {
        // D8: the native env answers all four ItemVariants conditions; remix from the run, the rest from the world push.
        use crate::item::defaults::apply_defaults_with_variant;
        use crate::item::variant_table::{VARIANT_DISABLED_BOSS_SUMMON, VARIANT_REBALANCED, VARIANT_STRONGER};
        let _g = install(None);
        // Get Good (bit 1) and Mechdusa (bit 2) met, Skyblock not; Main.infectedSeed off.
        crate::item::registry::set_world_conditions((1 << 1) | (1 << 2));
        let cases = [(false, 197, VARIANT_REBALANCED), (false, 556, VARIANT_DISABLED_BOSS_SUMMON), (true, 157, VARIANT_STRONGER), (false, 157, 0), (false, 5687, 0)];
        for (remix, t, want) in cases {
            let fault = Cell::new(0);
            let env = NativeDefaults::new(remix, &fault);
            let mut rec = ItemRecord::new_item();
            let (_, v) = apply_defaults_with_variant(&mut rec, t, &env, None).expect("defaults run");
            assert_eq!((v, fault.get()), (want, 0), "type {t} remix {remix}");
        }
    }

    #[test]
    fn closest_player_and_the_player_reads_answer_from_the_view() {
        let _g = install(None);
        let view = vec![
            PlayerRow { active: false, ..player_at(400.0, 480.0, false) },
            PlayerRow { dead: true, ..player_at(400.0, 480.0, false) },
            player_at(100.0, 100.0, false),
            player_at(410.0, 470.0, true),
        ];
        install_player_view(Some(view)).unwrap();
        let env = NativeItemEnv::new(world_input(), DrawingBodies);
        let at = Vec2::new(400.0, 480.0);
        assert_eq!(env.closest_player(at, 16, 16), 3);
        assert!(env.player_zone_desert(3) && !env.player_zone_desert(2));
        assert!(env.player_active(2) && !env.player_active(0) && env.player_active(1));
        assert!(env.fault().is_none());
        // No active player: pristine's answer is 0.
        install_player_view(Some(vec![PlayerRow::default(); 3])).unwrap();
        assert_eq!(env.closest_player(at, 16, 16), 0);
        // No view: unanswered, and the step would be refused.
        install_player_view(None).unwrap();
        assert_eq!(env.closest_player(at, 16, 16), NO_PLAYER);
        assert_eq!(env.fault(), Some(ITEM_ERR_UNSUPPORTED));
        // The cap is the vanilla slot count.
        assert_eq!(install_player_view(Some(vec![PlayerRow::default(); PLAYER_VIEW_CAP + 1])), Err(ITEM_ERR_BAD_ARGUMENT));
        assert_eq!(install_npc_view(Some(vec![NpcRow::default(); NPC_VIEW_CAP + 1])), Err(ITEM_ERR_BAD_ARGUMENT));
    }

    #[test]
    fn a_grabbed_wet_stack_reads_the_player_view_through_the_export_and_equals_the_direct_run() {
        // The heroic-set item (74) wet, a single stack reserved for the local player, grab delay running: the set check asks for the closest
        // player (no desert here, so nothing spawns). The export equals the direct run with the view installed.
        let _g = install(Some(liquid_grid(255, 0)));
        install_player_view(Some(vec![player_at(398.0, 470.0, false)])).unwrap();
        let input = world_input();
        let at = Vec2::new(400.0, 480.0);
        let rng0 = NpcRng::from_rng(&UnifiedRandom::new(9));
        let mut direct = NativeItemEnv::new(input, DrawingBodies);
        direct.import_rng(&rng0).unwrap();
        let mut item = drop_item(74, at, 1);
        item.player_reserved_for = 0;
        item.grab_delay_time = 30;
        item.grab_delay_player = 0;
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        table[0] = item;
        let mut rows = packed(&[(0, item)]);
        let mut rng = rng0;
        let mut lock = 0;
        for tick in 0..3 {
            direct_tick(&mut direct, &mut table, &mut lock).unwrap();
            let (status, _, _) = export_yields(&mut rows, &input, &mut rng, 0, 0);
            assert_eq!(status, 0, "tick {tick}");
            assert_eq!(as_items(&rows), table, "tick {tick}");
            assert_eq!(NpcRng::from_rng(direct.rng()), rng, "tick {tick}");
            assert!(direct.fault().is_none(), "tick {tick}");
        }
        let stack = table[0].inner.stack;
        assert_eq!(stack, 1);
    }

    #[test]
    fn a_grabbed_wet_stack_in_the_desert_still_needs_the_shimmered_spawn_and_is_refused() {
        // The closest player is in the desert: the wish set's shimmered spawns are not yield points yet, so the run is refused.
        let _g = install(Some(liquid_grid(255, 0)));
        install_player_view(Some(vec![player_at(398.0, 470.0, true)])).unwrap();
        let mut direct = NativeItemEnv::new(world_input(), DrawingBodies);
        let mut item = drop_item(74, Vec2::new(400.0, 480.0), 1);
        item.player_reserved_for = 0;
        item.grab_delay_time = 30;
        item.grab_delay_player = 0;
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        table[0] = item;
        let mut lock = 0;
        direct_tick(&mut direct, &mut table, &mut lock).unwrap();
        assert_eq!(direct.fault(), Some(ITEM_ERR_UNSUPPORTED));
    }

    /// Installs the NPC view (or none) and clears the recorded NPC effects.
    fn install_npcs(view: Option<Vec<NpcRow>>) {
        *lock_or_recover(&NPC_VIEW) = view;
        take_npc_effects();
    }

    fn world_input() -> ItemWorldInput {
        ItemWorldInput {
            net_mode: NET_SINGLE,
            my_player: 0,
            max_tiles_x: W as i32,
            max_tiles_y: H as i32,
            day_rate: 1,
            flags: ITEM_WORLD_DAY_TIME | ITEM_WORLD_WORLD_SURFACE,
            world_surface_y: 0.0,
            rock_layer: 0.0,
            ..ItemWorldInput::default()
        }
    }

    fn drop_item(t: i32, at: Vec2, stack: i32) -> WorldItem {
        let mut fake = FakeEnv::new(NET_SINGLE);
        let mut rec = ItemRecord::new_item();
        apply_defaults(&mut rec, t, &mut fake).unwrap();
        rec.stack = stack;
        let mut w = WorldItem::new(rec, 0, NET_SINGLE);
        w.position = at;
        w
    }

    /// `Main.item` as 400 packed rows, with `items` placed at their slots.
    fn packed(items: &[(usize, WorldItem)]) -> Vec<WorldItemC> {
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        for (slot, w) in items {
            table[*slot] = *w;
        }
        table.iter().map(WorldItemC::from_item).collect()
    }

    fn as_items(rows: &[WorldItemC]) -> Vec<WorldItem> {
        rows.iter().map(|r| r.to_item()).collect()
    }

    /// One tick of the export on `rows` for `slot`, with the host's managed side: a visual service draws `rng` (as the
    /// direct body does), and the pickups change nothing. Returns the status, the final state and the services yielded.
    fn export_yields(rows: &mut [WorldItemC], input: &ItemWorldInput, rng: &mut NpcRng, slot: i32, lock: i32) -> (i32, ItemState, Vec<(u16, i32)>) {
        let mut args = ItemCommand::new(ITEM_ENTRY_UPDATE_ITEM as u16);
        args.ints[0] = slot;
        args.ints[1] = lock;
        let mut st = ItemState::default();
        let mut cmd = ItemCommand::new(ITEM_CMD_DONE);
        let mut yields = Vec::new();
        let status = trs_item_update_start(&args, input, rng, rows.as_mut_ptr(), rows.len() as i32, &mut st, &mut cmd);
        if status != 0 {
            return (status, st, yields);
        }
        while cmd.kind != ITEM_CMD_DONE {
            // The native stream after the last step is the host's stream at this command (the native draws made before
            // it, such as a DD2 count, are in it).
            *rng = st.rng;
            let mut h = ItemHostResult { rng: *rng, ..ItemHostResult::default() };
            if cmd.kind == ITEM_CMD_STRIKE_NPC {
                // The host strikes the NPC (no draw in this harness); the effect is recorded in order.
                yields.push((cmd.kind, cmd.ints[0]));
                push_npc_effect(NpcEffect::Strike { index: cmd.ints[0], damage: cmd.ints[1], knockback: cmd.floats[0], hit_direction: cmd.ints[2] });
            }
            if cmd.kind == ITEM_CMD_SERVICE && cmd.ints[0] == ITEM_SERVICE_REGISTER_KILL {
                push_npc_effect(NpcEffect::Kill(cmd.ints[1]));
            }
            if cmd.kind == ITEM_CMD_SERVICE && cmd.ints[0] == ITEM_SERVICE_SPAWN_WOF {
                push_npc_effect(NpcEffect::WallOfFlesh { x: cmd.floats[0], y: cmd.floats[1] });
            }
            if cmd.kind == ITEM_CMD_SERVICE {
                yields.push((cmd.kind, cmd.ints[0]));
                if cmd.ints[0] == ITEM_SERVICE_VISUAL_EFFECTS {
                    let mut r = rng.to_rng().unwrap();
                    r.next_max(10).unwrap();
                    *rng = NpcRng::from_rng(&r);
                    h.rng = *rng;
                }
                h.record_changed = 0;
            }
            if cmd.kind == ITEM_CMD_PRESENTATION {
                // The host runs the presentation with the same body the direct run uses (its dust draws `Main.rand`).
                yields.push((cmd.kind, cmd.ints[0]));
                let p = presentation_command_effect(&cmd).expect("a presentation command");
                let mut r = rng.to_rng().unwrap();
                DrawingBodies.presentation(&mut r, &p).unwrap();
                *rng = NpcRng::from_rng(&r);
                h.rng = *rng;
            }
            if cmd.kind == ITEM_CMD_NET_SEND {
                // The host sends the message (nothing to draw); the yield is recorded in order.
                yields.push((cmd.kind, cmd.ints[0]));
            }
            let mut next = ItemState::default();
            let status = trs_item_update_resume(&st, &h, input, rows.as_mut_ptr(), rows.len() as i32, &mut next, &mut cmd);
            if status != 0 {
                return (status, st, yields);
            }
            st = next;
        }
        *rng = st.rng;
        (0, st, yields)
    }

    /// The service yields of one tick (see [`export_yields`]).
    fn export_tick(rows: &mut [WorldItemC], input: &ItemWorldInput, rng: &mut NpcRng, slot: i32, lock: i32) -> (i32, ItemState, Vec<i32>) {
        let (status, st, yields) = export_yields(rows, input, rng, slot, lock);
        (status, st, yields.into_iter().filter(|(k, _)| *k == ITEM_CMD_SERVICE).map(|(_, v)| v).collect())
    }

    /// The effect kind a NET_SEND command of `m` carries (`ints[0]`).
    fn net_effect_kind(m: NetMessage) -> i32 {
        crate::item::pump::net_send(Effect::Net(m)).ints[0]
    }

    /// The direct run of one tick on the same env (the synchronous physics, the item taken out and put back).
    fn direct_tick(env: &mut NativeItemEnv<DrawingBodies>, table: &mut Vec<WorldItem>, lock: &mut i32) -> Result<(), WorldError> {
        let mut me = std::mem::take(&mut table[0]);
        let r = update_item(env, &mut me, table, 0, lock);
        table[0] = me;
        r
    }

    #[test]
    fn export_round_trip_matches_the_direct_run_for_a_falling_drop() {
        let _g = install(Some(empty_grid(W, H)));
        let input = world_input();
        let rng0 = NpcRng::from_rng(&UnifiedRandom::new(7));
        let at = Vec2::new(400.0, 480.0);
        let mut direct = NativeItemEnv::new(input, DrawingBodies);
        direct.import_rng(&rng0).unwrap();
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        table[0] = drop_item(2, at, 1);
        let mut rows = packed(&[(0, drop_item(2, at, 1))]);
        let mut rng = rng0;
        let mut lock = 0;
        for tick in 0..6 {
            direct_tick(&mut direct, &mut table, &mut lock).unwrap();
            let (status, st, services) = export_tick(&mut rows, &input, &mut rng, 0, 0);
            assert_eq!(status, 0, "tick {tick}");
            assert_eq!(services, vec![ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL, ITEM_SERVICE_VISUAL_EFFECTS], "tick {tick}");
            assert_eq!(as_items(&rows), table, "tick {tick}");
            assert_eq!(NpcRng::from_rng(direct.rng()), rng, "tick {tick}");
            assert_eq!(st.dirty.rows().collect::<Vec<_>>(), vec![0], "tick {tick}");
            assert!(direct.fault().is_none(), "tick {tick}");
        }
        assert!((table[0].velocity.y - 0.6).abs() < 1e-4, "{}", table[0].velocity.y);
    }

    #[test]
    fn changed_rows_are_a_subset_of_the_dirty_rows_on_a_merge() {
        let _g = install(Some(empty_grid(W, H)));
        let input = world_input();
        // Dirt's max stack is 9999: the merge moves 9998 of the second stack, which keeps 1 (an emptied row would need
        // SetDefaults, a yield not yet native).
        let mut rows = packed(&[(0, drop_item(2, Vec2::new(400.0, 480.0), 1)), (1, drop_item(2, Vec2::new(405.0, 480.0), 9999))]);
        let before = rows.clone();
        let mut rng = NpcRng::from_rng(&UnifiedRandom::new(9));
        let (status, st, _) = export_tick(&mut rows, &input, &mut rng, 0, 0);
        assert_eq!(status, 0);
        let changed: Vec<usize> = (0..ITEM_TABLE_ROWS).filter(|&r| rows[r].to_item() != before[r].to_item()).collect();
        assert!(changed.contains(&1), "the merge changes row 1");
        assert!(changed.iter().all(|&r| st.dirty.contains(r)), "changed {changed:?} dirty {:?}", st.dirty.rows().collect::<Vec<_>>());
        assert!(st.dirty.contains(0) && st.dirty.contains(1));
        assert!(!st.dirty.contains(2));
    }

    /// A grid with `liquid` (kind `kind`: 0 water, 1 lava) in the tiles a drop at (400, 480) sits in.
    fn liquid_grid(liquid: u8, kind: u8) -> crate::tile_grid::Grid {
        let mut g = empty_grid(W, H);
        for (x, y) in [(25, 30), (25, 31), (24, 30)] {
            g.records[x * H + y] = TileRecord { present: 1, liquid, b_header: kind << 5, ..TileRecord::default() };
        }
        g
    }

    /// Six ticks of a drop at `at` on `grid`, the export against the direct run: the rows, the stream, the yields.
    fn export_equals_direct(grid: crate::tile_grid::Grid, at: Vec2, rare: i32, seed: i32) -> Vec<Vec<(u16, i32)>> {
        let _g = install(Some(grid));
        let input = world_input();
        let rng0 = NpcRng::from_rng(&UnifiedRandom::new(seed));
        let mut direct = NativeItemEnv::new(input, DrawingBodies);
        direct.import_rng(&rng0).unwrap();
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        let mut drop = drop_item(2, at, 1);
        drop.inner.rare = rare;
        table[0] = drop;
        let mut rows = packed(&[(0, drop)]);
        let mut rng = rng0;
        let mut lock = 0;
        let mut all = Vec::new();
        for tick in 0..6 {
            direct_tick(&mut direct, &mut table, &mut lock).unwrap();
            let (status, st, yields) = export_yields(&mut rows, &input, &mut rng, 0, 0);
            assert_eq!(status, 0, "tick {tick}");
            assert_eq!(as_items(&rows), table, "tick {tick}");
            assert_eq!(NpcRng::from_rng(direct.rng()), rng, "tick {tick}");
            assert!(direct.fault().is_none(), "tick {tick}");
            assert!(st.dirty.contains(0), "tick {tick}");
            all.push(yields);
        }
        all
    }

    #[test]
    fn a_wet_drop_through_the_export_equals_the_direct_run_with_its_presentation_in_order() {
        let yields = export_equals_direct(liquid_grid(255, 0), Vec2::new(400.0, 480.0), 0, 3);
        // The first tick: the special pickup service, then the wet entry's presentation, then the visual service.
        assert_eq!(
            yields[0],
            vec![(ITEM_CMD_SERVICE, ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL), (ITEM_CMD_PRESENTATION, yields[0][1].1), (ITEM_CMD_SERVICE, ITEM_SERVICE_VISUAL_EFFECTS)],
        );
    }

    #[test]
    fn a_lava_drop_through_the_export_equals_the_direct_run() {
        // Lava is wet too (`WetEnter` with `lava`); rare 1 keeps the item out of the lava death.
        let yields = export_equals_direct(liquid_grid(255, 1), Vec2::new(400.0, 480.0), 1, 5);
        assert_eq!(yields[0].len(), 3);
        assert_eq!(yields[0][1].0, ITEM_CMD_PRESENTATION);
    }

    #[test]
    fn a_plain_item_dying_in_lava_through_the_export_equals_the_direct_run_and_syncs() {
        // A common item (rare 0) in lava: the native TurnToAir, then the SyncItem as a NET_SEND yield, in the direct order.
        let yields = export_equals_direct(liquid_grid(255, 1), Vec2::new(400.0, 480.0), 0, 5);
        let sync = net_effect_kind(NetMessage::SyncItem { who: 0 });
        assert!(yields[0].contains(&(ITEM_CMD_NET_SEND, sync)), "{:?}", yields[0]);
        let at = yields[0].iter().position(|y| *y == (ITEM_CMD_NET_SEND, sync)).unwrap();
        assert_eq!(yields[0][at + 1].0, ITEM_CMD_SERVICE);
    }

    /// The NPC view of the voodoo test: slot 3 a bunny (22), slots 10..=13 town NPCs (the third has no kill credit), slot 14
    /// an active non-town NPC, slot 15 an inactive town NPC. The rest are inactive.
    fn voodoo_view() -> Vec<NpcRow> {
        let mut v = vec![NpcRow::default(); ITEM_TABLE_ROWS / 2];
        v[3] = NpcRow { active: true, npc_type: 22, direction: -1, town_like: false, kill_credit: true };
        for (k, i) in (10..=13).enumerate() {
            v[i] = NpcRow { active: true, npc_type: 17 + k as i32, direction: 1, town_like: true, kill_credit: k != 2 };
        }
        v[14] = NpcRow { active: true, npc_type: 5, direction: 1, town_like: false, kill_credit: true };
        v[15] = NpcRow { active: false, npc_type: 18, direction: 1, town_like: true, kill_credit: true };
        v
    }

    #[test]
    fn a_voodoo_doll_in_lava_with_town_npcs_through_the_export_equals_the_direct_run() {
        // Stack 3 in lava: the SyncItem, the bunny's kill credit, strike and wall of flesh, then the two town strikes picked
        // by `Main.rand` from the candidates in slot order. The rows, the stream, the NPC effects and the yields agree.
        let _g = install(Some(liquid_grid(255, 1)));
        let input = world_input();
        let at = Vec2::new(400.0, 480.0);
        let rng0 = NpcRng::from_rng(&UnifiedRandom::new(21));
        let mut doll = drop_item(267, at, 3);
        doll.player_reserved_for = 0;
        let mut direct = NativeItemEnv::new(input, DrawingBodies);
        direct.import_rng(&rng0).unwrap();
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        table[0] = doll;
        let mut rows = packed(&[(0, doll)]);
        let mut rng = rng0;
        let mut lock = 0;

        install_npcs(Some(voodoo_view()));
        direct_tick(&mut direct, &mut table, &mut lock).unwrap();
        let direct_effects = take_npc_effects();
        assert!(direct.fault().is_none());

        install_npcs(Some(voodoo_view()));
        let (status, _, yields) = export_yields(&mut rows, &input, &mut rng, 0, 0);
        assert_eq!(status, 0);
        assert_eq!(as_items(&rows), table);
        assert_eq!(NpcRng::from_rng(direct.rng()), rng);
        assert_eq!(take_npc_effects(), direct_effects);

        // The bunny first (kill credit, strike, wall of flesh), then the two town strikes; the third candidate is not struck.
        // Each strike with kill credit is a kill then a strike: the bunny's three, then two town pairs.
        assert_eq!(direct_effects.len(), 3 + 2 * 2, "{direct_effects:?}");
        assert_eq!(direct_effects[0], NpcEffect::Kill(3));
        assert!(matches!(direct_effects[1], NpcEffect::Strike { index: 3, damage: 9999, hit_direction: -1, .. }));
        assert_eq!(direct_effects[2], NpcEffect::WallOfFlesh { x: 400.0, y: 480.0 });
        let town: Vec<i32> = direct_effects[3..].iter().filter_map(|e| if let NpcEffect::Strike { index, .. } = e { Some(*index) } else { None }).collect();
        assert_eq!(town.len(), 2);
        assert!(town.iter().all(|i| (10..=13).contains(i) && *i != 14 && *i != 15), "{town:?}");

        // The yields in order: the pickup, the wet entry, the SyncItem, then the voodoo commands, then the visual service.
        let sync = net_effect_kind(NetMessage::SyncItem { who: 0 });
        let kinds: Vec<(u16, i32)> = yields.clone();
        assert_eq!(kinds[0], (ITEM_CMD_SERVICE, ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL));
        assert_eq!(kinds[1].0, ITEM_CMD_PRESENTATION);
        assert_eq!(kinds[2], (ITEM_CMD_NET_SEND, sync));
        assert_eq!(kinds[3], (ITEM_CMD_SERVICE, ITEM_SERVICE_REGISTER_KILL));
        assert_eq!(kinds[4], (ITEM_CMD_STRIKE_NPC, 3));
        assert_eq!(kinds[5], (ITEM_CMD_SERVICE, ITEM_SERVICE_SPAWN_WOF));
        assert_eq!(kinds.last(), Some(&(ITEM_CMD_SERVICE, ITEM_SERVICE_VISUAL_EFFECTS)));
        assert_eq!(kinds.iter().filter(|k| k.0 == ITEM_CMD_STRIKE_NPC).count(), 3);
    }

    #[test]
    fn a_client_voodoo_in_lava_sends_its_owner_through_the_export_and_equals_the_direct_run() {
        // On a client the voodoo doll does not die: it sends its owner (`FindOwner(true)`), then the tail runs. The export
        // yields that NET_SEND (no direct call) and agrees with the direct run for the rows, the stream and the yields.
        let _g = install(Some(liquid_grid(255, 1)));
        let mut input = world_input();
        input.net_mode = NET_CLIENT;
        let at = Vec2::new(400.0, 480.0);
        let rng0 = NpcRng::from_rng(&UnifiedRandom::new(4));
        let mut direct = NativeItemEnv::new(input, DrawingBodies);
        direct.import_rng(&rng0).unwrap();
        let mut doll = drop_item(267, at, 3);
        doll.player_reserved_for = 0;
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        table[0] = doll;
        let mut rows = packed(&[(0, doll)]);
        let mut rng = rng0;
        let mut lock = 0;
        direct_tick(&mut direct, &mut table, &mut lock).unwrap();
        assert!(direct.fault().is_none());
        assert_eq!(table[0].player_reserved_for, NO_PLAYER);
        let (status, _, yields) = export_yields(&mut rows, &input, &mut rng, 0, 0);
        assert_eq!(status, 0);
        assert_eq!(as_items(&rows), table);
        assert_eq!(NpcRng::from_rng(direct.rng()), rng);
        let owner = net_effect_kind(NetMessage::OwnerToServer { who: 0, force_assign: true });
        assert!(yields.contains(&(ITEM_CMD_NET_SEND, owner)), "{yields:?}");
        assert!(take_npc_effects().is_empty());
    }

    /// A grid with one conveyor (tile type 421, solid, moving right) at (25, 31): under the item at (400, 480).
    fn belt_grid() -> crate::tile_grid::Grid {
        let mut g = empty_grid(W, H);
        // Every per-type table covers the belt's type (421).
        g.solid = vec![0; 422];
        g.solid_top = vec![0; 422];
        g.platforms = vec![0; 422];
        g.no_attach = vec![0; 422];
        g.closed_doors = vec![0; 422];
        g.wall_house = vec![0; 422];
        g.ignored_by_npc_step_up = vec![0; 422];
        g.conveyor_direction = vec![0; 422];
        g.conveyor_direction[421] = 1;
        g.solid[421] = 1;
        g.records[25 * H + 31] = TileRecord { present: 1, tile_type: 421, s_header: 0x20, ..TileRecord::default() };
        g
    }

    #[test]
    fn an_item_on_a_belt_through_the_export_equals_the_direct_run_without_a_trap() {
        // The belt is native now: the item on it is moved by the grid's rules, the export agrees with the direct run, and
        // the step is not refused (it used to be, for any conveyor within a tile).
        let _g = install(Some(belt_grid()));
        let input = world_input();
        let rng0 = NpcRng::from_rng(&UnifiedRandom::new(13));
        let mut direct = NativeItemEnv::new(input, DrawingBodies);
        direct.import_rng(&rng0).unwrap();
        // Dropped above the belt: it falls onto it within the ticks below.
        let item = drop_item(2, Vec2::new(400.0, 440.0), 1);
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        table[0] = item;
        let mut rows = packed(&[(0, item)]);
        let mut rng = rng0;
        let mut lock = 0;
        let mut on_belt = false;
        for tick in 0..40 {
            direct_tick(&mut direct, &mut table, &mut lock).unwrap();
            let (status, _, _) = export_yields(&mut rows, &input, &mut rng, 0, 0);
            assert_eq!(status, 0, "tick {tick}");
            assert_eq!(as_items(&rows), table, "tick {tick}");
            assert_eq!(NpcRng::from_rng(direct.rng()), rng, "tick {tick}");
            assert!(direct.fault().is_none(), "tick {tick}");
            on_belt |= table[0].on_conveyor;
        }
        assert!(on_belt, "the item never lay on the belt");
    }

    #[test]
    fn a_merge_that_empties_a_stack_through_the_export_equals_the_direct_run() {
        // The merge adds slot 1's stack to slot 0 and turns slot 1 to air: `SetDefaults(0)` with the lookups answered
        // natively (`IsAMaterial`, `projHook`, the dyes). The export and the direct run agree row by row, tick by tick.
        let _g = install(Some(empty_grid(W, H)));
        let input = world_input();
        let at = Vec2::new(400.0, 480.0);
        let rng0 = NpcRng::from_rng(&UnifiedRandom::new(9));
        let mut direct = NativeItemEnv::new(input, DrawingBodies);
        direct.import_rng(&rng0).unwrap();
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        table[0] = drop_item(2, at, 1);
        table[1] = drop_item(2, at, 1);
        let mut rows = packed(&[(0, table[0]), (1, table[1])]);
        let mut rng = rng0;
        let mut lock = 0;
        for tick in 0..3 {
            direct_tick(&mut direct, &mut table, &mut lock).unwrap();
            let (status, _, _) = export_yields(&mut rows, &input, &mut rng, 0, 0);
            assert_eq!(status, 0, "tick {tick}");
            assert_eq!(as_items(&rows), table, "tick {tick}");
            assert_eq!(NpcRng::from_rng(direct.rng()), rng, "tick {tick}");
            assert!(direct.fault().is_none(), "tick {tick}");
        }
        // The merge happened: slot 0 holds both stacks and slot 1 is air.
        assert_eq!({ table[0].inner.stack }, 2);
        assert_eq!({ table[1].inner.type_ }, 0);
    }

    #[test]
    fn a_despawning_item_through_the_export_equals_the_direct_run_and_yields_in_order() {
        // The day item (75, the day flag is on in `world_input`), the fairy (4143, aged past 300 ticks) and the DD2 item
        // (3822, its count drawn natively before the dust): the presentation, then the SyncItem, then the visual service.
        for (t, age) in [(75, 0), (4143, 301), (3822, 0)] {
            let _g = install(Some(empty_grid(W, H)));
            let input = world_input();
            let rng0 = NpcRng::from_rng(&UnifiedRandom::new(11));
            let at = Vec2::new(400.0, 480.0);
            let mut item = drop_item(t, at, 1);
            item.player_reserved_for = 0;
            item.time_since_item_spawned = age;
            let mut direct = NativeItemEnv::new(input, DrawingBodies);
            direct.import_rng(&rng0).unwrap();
            let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
            table[0] = item;
            let mut rows = packed(&[(0, item)]);
            let mut rng = rng0;
            let mut lock = 0;
            direct_tick(&mut direct, &mut table, &mut lock).unwrap();
            let (status, _, yields) = export_yields(&mut rows, &input, &mut rng, 0, 0);
            assert_eq!(status, 0, "type {t}");
            assert!(direct.fault().is_none(), "type {t}");
            assert!({ table[0].inner.type_ } == 0 && as_items(&rows)[0].is_air(), "type {t}");
            assert_eq!(as_items(&rows), table, "type {t}");
            assert_eq!(NpcRng::from_rng(direct.rng()), rng, "type {t}");
            let kinds: Vec<u16> = yields.iter().map(|(k, _)| *k).collect();
            assert_eq!(kinds, vec![ITEM_CMD_SERVICE, ITEM_CMD_PRESENTATION, ITEM_CMD_NET_SEND, ITEM_CMD_SERVICE], "type {t}");
            assert_eq!(yields[0].1, ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL, "type {t}");
            assert_eq!(yields[2].1, net_effect_kind(NetMessage::SyncItem { who: 0 }), "type {t}");
            assert_eq!(yields[3].1, ITEM_SERVICE_VISUAL_EFFECTS, "type {t}");
        }
    }

    #[test]
    fn a_shimmered_drop_through_the_export_equals_the_direct_run_with_its_presentations_in_order() {
        // A shimmered item: each tick the sparkle draw, the sparkle (when due) and the light, then the visual service.
        let _g = install(Some(empty_grid(W, H)));
        let input = world_input();
        let rng0 = NpcRng::from_rng(&UnifiedRandom::new(13));
        let at = Vec2::new(400.0, 480.0);
        let mut item = drop_item(2, at, 1);
        item.shimmered = true;
        item.shimmer_time = 0.5;
        let mut direct = NativeItemEnv::new(input, DrawingBodies);
        direct.import_rng(&rng0).unwrap();
        let mut table = vec![WorldItem::default(); ITEM_TABLE_ROWS];
        table[0] = item;
        let mut rows = packed(&[(0, item)]);
        let mut rng = rng0;
        let mut lock = 0;
        let mut presentations = 0;
        for tick in 0..8 {
            direct_tick(&mut direct, &mut table, &mut lock).unwrap();
            let (status, _, yields) = export_yields(&mut rows, &input, &mut rng, 0, 0);
            assert_eq!(status, 0, "tick {tick}");
            assert!(direct.fault().is_none(), "tick {tick}");
            assert_eq!(as_items(&rows), table, "tick {tick}");
            assert_eq!(NpcRng::from_rng(direct.rng()), rng, "tick {tick}");
            let kinds: Vec<u16> = yields.iter().map(|(k, _)| *k).collect();
            // HEAD: the sparkle and the light (UpdateShimmer) come before the special pickup; the visual service ends the tick.
            let light_at = kinds.iter().rposition(|k| *k == ITEM_CMD_PRESENTATION).expect("the light");
            let special_at = yields.iter().position(|(k, id)| *k == ITEM_CMD_SERVICE && *id == ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL).expect("the special");
            assert!(light_at < special_at, "tick {tick}: {yields:?}");
            assert_eq!(kinds.last(), Some(&ITEM_CMD_SERVICE), "tick {tick}");
            assert_eq!(yields.last().map(|(_, id)| *id), Some(ITEM_SERVICE_VISUAL_EFFECTS), "tick {tick}");
            presentations += kinds.iter().filter(|k| **k == ITEM_CMD_PRESENTATION).count();
        }
        // The light is yielded every tick; the sparkle (a 1-in-30 draw) only when the stream says so.
        assert!((8..=16).contains(&presentations), "{presentations}");
    }

    #[test]
    fn turn_to_air_runs_natively_and_leaves_the_air_type() {
        let _g = install(Some(empty_grid(W, H)));
        let mut direct = NativeItemEnv::new(world_input(), DrawingBodies);
        let mut rec = drop_item(2, Vec2::new(400.0, 480.0), 1).inner;
        direct.set_defaults(&mut rec, 0);
        assert!(direct.fault().is_none());
        assert_eq!({ rec.type_ }, 0);
    }

    #[test]
    fn a_missing_native_grid_is_refused_with_its_own_code() {
        let _g = install(None);
        let input = world_input();
        let mut rows = packed(&[(0, drop_item(2, Vec2::new(400.0, 480.0), 1))]);
        let mut rng = NpcRng::from_rng(&UnifiedRandom::new(3));
        let (status, _, services) = export_tick(&mut rows, &input, &mut rng, 0, 0);
        assert_eq!(status, ITEM_ERR_GRID);
        assert_eq!(services, vec![ITEM_SERVICE_MONSTER_PICKUPS_SPECIAL]);
    }

    #[test]
    fn route_admits_only_the_physics_entry() {
        assert_eq!(trs_item_update_route(784), 1);
        assert_eq!(trs_item_update_route(688), 0);
        assert_eq!(trs_item_update_route(785), 0);
        assert_eq!(trs_item_update_route(849), 0);
        assert_eq!(trs_item_update_route(-1), 0);
    }

    #[test]
    fn bad_arguments_are_refused_and_nothing_is_written() {
        let _g = install(Some(empty_grid(W, H)));
        let input = world_input();
        let rng = NpcRng::from_rng(&UnifiedRandom::new(1));
        let mut rows = packed(&[(0, drop_item(2, Vec2::new(400.0, 480.0), 1))]);
        let mut args = ItemCommand::new(ITEM_ENTRY_UPDATE_ITEM as u16);
        let mut st = ItemState::default();
        let sentinel = st;
        let mut cmd = ItemCommand::new(ITEM_CMD_DONE);
        let (p, n) = (rows.as_mut_ptr(), rows.len() as i32);
        let start = |a: *const ItemCommand, i: *const ItemWorldInput, r: *const NpcRng, p: *mut WorldItemC, n: i32, s: *mut ItemState, c: *mut ItemCommand| {
            trs_item_update_start(a, i, r, p, n, s, c)
        };
        assert_eq!(start(std::ptr::null(), &input, &rng, p, n, &mut st, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(start(&args, std::ptr::null(), &rng, p, n, &mut st, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(start(&args, &input, std::ptr::null(), p, n, &mut st, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(start(&args, &input, &rng, std::ptr::null_mut(), n, &mut st, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(start(&args, &input, &rng, p, n - 1, &mut st, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(start(&args, &input, &rng, p, n, std::ptr::null_mut(), &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(start(&args, &input, &rng, p, n, &mut st, std::ptr::null_mut()), ITEM_ERR_BAD_ARGUMENT);
        args.kind = 785;
        assert_eq!(start(&args, &input, &rng, p, n, &mut st, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        args.kind = ITEM_ENTRY_UPDATE_ITEM as u16;
        args.ints[0] = ITEM_TABLE_ROWS as i32;
        assert_eq!(start(&args, &input, &rng, p, n, &mut st, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        args.ints[0] = -1;
        assert_eq!(start(&args, &input, &rng, p, n, &mut st, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert!(st.version == sentinel.version && st.waiting == sentinel.waiting, "a refused start writes no state");

        // Resume: null pointers, a DONE state, and a state of another version.
        let mut host = ItemHostResult::default();
        let mut next = ItemState::default();
        let resume = |s: *const ItemState, h: *const ItemHostResult, i: *const ItemWorldInput, p: *mut WorldItemC, n: i32, o: *mut ItemState, c: *mut ItemCommand| {
            trs_item_update_resume(s, h, i, p, n, o, c)
        };
        assert_eq!(resume(std::ptr::null(), &host, &input, p, n, &mut next, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(resume(&st, &host, &input, std::ptr::null_mut(), n, &mut next, &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        assert_eq!(resume(&st, &host, &input, p, n, std::ptr::null_mut(), &mut cmd), ITEM_ERR_BAD_ARGUMENT);
        // A default state is at DONE: a resume is refused.
        assert_eq!(resume(&st, &host, &input, p, n, &mut next, &mut cmd), ITEM_ERR_BAD_STATE);
        // A started state with a version the physics does not know is refused.
        let mut started = ItemState::default();
        let mut yielded = ItemCommand::new(ITEM_CMD_DONE);
        let rng_copy = rng;
        assert_eq!(start(&args_for_slot0(), &input, &rng_copy, p, n, &mut started, &mut yielded), 0);
        assert_ne!(started.waiting, ITEM_CMD_DONE);
        host.rng = rng_copy;
        started.version = 0;
        assert_eq!(resume(&started, &host, &input, p, n, &mut next, &mut cmd), ITEM_ERR_BAD_STATE);
    }

    fn args_for_slot0() -> ItemCommand {
        let mut a = ItemCommand::new(ITEM_ENTRY_UPDATE_ITEM as u16);
        a.ints[0] = 0;
        a
    }

    #[test]
    fn the_native_env_answers_its_tile_reads_from_the_grid() {
        let mut g = empty_grid(W, H);
        // `records[x * height + y]`: the tile at (12, 10).
        g.records[12 * H + 10] = TileRecord { present: 1, liquid: 40, b_header: 3 << 5, ..TileRecord::default() };
        let _g = install(Some(g));
        let env = NativeItemEnv::new(world_input(), DrawingBodies);
        assert!(env.tile_loaded(3, 3));
        assert!(!env.tile_loaded(-1, 3));
        assert!(!env.tile_loaded(W as i32, 3));
        assert_eq!(env.tile_liquid(12, 10), 40);
        assert!(env.tile_shimmer(12, 10));
        assert!(!env.tile_shimmer(3, 3));
        assert!(env.in_world(20, 20, 20));
        assert!(!env.in_world(19, 20, 20));
        assert!(env.fault().is_none());
    }

    #[test]
    fn surface_for_atmospherics_follows_pristine_worldgen() {
        // Non-remix: `y <= Main.worldSurface`. Remix: `y > rockLayer && y < maxTilesY - 350`, else false.
        let mut input = world_input();
        input.world_surface_y = 120.5;
        let env = NativeItemEnv::new(input, DrawingBodies);
        assert!(env.surface_for_atmospherics(0, 120));
        assert!(!env.surface_for_atmospherics(0, 121));
        let mut remix = input;
        remix.flags |= ITEM_WORLD_REMIX;
        remix.rock_layer = 200.0;
        remix.max_tiles_y = 1000;
        let env = NativeItemEnv::new(remix, DrawingBodies);
        assert!(!env.surface_for_atmospherics(0, 200));
        assert!(env.surface_for_atmospherics(0, 201));
        assert!(env.surface_for_atmospherics(0, 649));
        assert!(!env.surface_for_atmospherics(0, 650));
        assert!(env.fault().is_none());
    }

    #[test]
    fn wall_allows_wind_reads_the_generated_set_over_the_grid_wall() {
        // Spot checks against pristine ID/WallID.cs `Sets.AllowsWind`: 0 (none), 150, 317 are listed; 1 (stone) is not.
        assert_eq!(lookup_table::WALL_ALLOWS_WIND.get(0), 1);
        assert_eq!(lookup_table::WALL_ALLOWS_WIND.get(150), 1);
        assert_eq!(lookup_table::WALL_ALLOWS_WIND.get(317), 1);
        assert_eq!(lookup_table::WALL_ALLOWS_WIND.get(1), 0);
        assert_eq!(lookup_table::WALL_ALLOWS_WIND.get(63), 0);
        let mut g = empty_grid(W, H);
        g.records[12 * H + 10] = TileRecord { present: 1, wall: 150, ..TileRecord::default() };
        g.records[13 * H + 10] = TileRecord { present: 1, wall: 1, ..TileRecord::default() };
        let _g = install(Some(g));
        let env = NativeItemEnv::new(world_input(), DrawingBodies);
        assert!(env.wall_allows_wind(12, 10));
        assert!(!env.wall_allows_wind(13, 10));
        // An empty tile has wall 0 (none), which is in the set.
        assert!(env.wall_allows_wind(3, 3));
        assert!(env.fault().is_none());
    }

    /// A hopper (21, active, wired) at tile `(x, y)` in a grid with the given header bits.
    fn hopper_grid(x: usize, y: usize, tile_type: u16, s_header: u16, b_header: u8) -> crate::tile_grid::Grid {
        let mut g = empty_grid(W, H);
        g.records[x * H + y] = TileRecord { present: 1, tile_type, s_header, b_header, ..TileRecord::default() };
        g
    }

    #[test]
    fn hopper_in_range_scans_the_inflated_box_with_pristine_clamps() {
        // A drop at pixel (160, 1008) is tile (10, 63): the box (inflated 96) reaches tile 63 (the last column of the
        // grid, W = 64) and the scan finds an active, wired hopper there.
        let at = Vec2::new(160.0, 1008.0);
        let item = drop_item(1, at, 1);
        let wired = |t: u16, s: u16, b: u8| hopper_grid(10, 63, t, s, b);
        let check = |g: crate::tile_grid::Grid, w: &WorldItem| {
            let _g = install(Some(g));
            NativeItemEnv::new(world_input(), DrawingBodies).hopper_in_range(w)
        };
        assert!(check(wired(21, 0x20, 0x80), &item));
        assert!(check(wired(467, 0x20 | 0x100, 0), &item), "a wire in the upper header bits counts");
        assert!(!check(wired(21, 0x20, 0), &item), "no wire");
        assert!(!check(wired(21, 0, 0x80), &item), "inactive");
        assert!(!check(wired(5, 0x20, 0x80), &item), "not a hopper");
        // Pristine's ClampedInWorld clamps Y with maxTilesX: a drop at tile y 80 scans row 63 only, so a hopper at
        // (10, 80) is not seen (the row pristine reads), and one at (10, 63) is.
        let deep = drop_item(1, Vec2::new(160.0, 1280.0), 1);
        assert!(check(hopper_grid(10, 63, 21, 0x20, 0x80), &deep));
        assert!(!check(hopper_grid(10, 80, 21, 0x20, 0x80), &deep));
        // An item that should not be in an inventory (58, a heart pickup) is never in range.
        let pickup = drop_item(58, at, 1);
        assert!(!check(wired(21, 0x20, 0x80), &pickup));
    }

    #[test]
    fn pending_transfer_involving_reads_the_host_set_by_row() {
        let mut words = [0u32; PENDING_TRANSFER_WORDS];
        words[0] |= 1 << 5;
        words[12] |= 1 << 3; // row 387
        let _g = install(None);
        install_pending_transfers(Some(words));
        let env = NativeItemEnv::new(world_input(), DrawingBodies);
        let mut item = drop_item(1, Vec2::new(0.0, 0.0), 1);
        item.who_am_i = 5;
        assert!(env.pending_transfer_involving(&item));
        item.who_am_i = 387;
        assert!(env.pending_transfer_involving(&item));
        item.who_am_i = 6;
        assert!(!env.pending_transfer_involving(&item));
        item.who_am_i = 400;
        assert!(!env.pending_transfer_involving(&item));
        assert!(env.fault().is_none());
        // No set installed: the read is unanswered.
        install_pending_transfers(None);
        let env = NativeItemEnv::new(world_input(), DrawingBodies);
        assert!(!env.pending_transfer_involving(&item));
        assert_eq!(env.fault(), Some(ITEM_ERR_UNSUPPORTED));
    }

    use crate::item::pump::{net_command_effect, trs_item_find_owner_start, ITEM_ENTRY_FIND_OWNER, ITEM_SERVICE_CAN_PULL_ITEM};
    use crate::item::world::{Effect, NetMessage, NET_CLIENT as CLIENT, NET_SERVER as SERVER};
    use crate::item::world_owner::{find_owner, PlayerGrabFlags};

    /// A drop of `t` at `at`, reserved for `reserved` (`WorldItem::new` reserves a single-player drop for player 0).
    fn owned(item: WorldItem, reserved: i32) -> WorldItem {
        WorldItem { player_reserved_for: reserved, ..item }
    }

    /// A player box at `(x, y)` (20 x 42) with the grab flags.
    fn player_with(x: f32, y: f32, grab: PlayerGrabFlags) -> PlayerRow {
        PlayerRow { grab, ..player_at(x, y, false) }
    }

    /// The export's FindOwner on slot `slot` of `rows`: the status, the players whose CanPullItem was asked (in order),
    /// and the NET_SEND effects (in order). The host answers CanPullItem from `pulls` (false past its end).
    fn export_owner(rows: &mut [WorldItemC], input: &ItemWorldInput, slot: i32, force: bool, pulls: &[bool]) -> (i32, Vec<i32>, Vec<Effect>) {
        let mut args = ItemCommand::new(ITEM_ENTRY_FIND_OWNER as u16);
        args.ints[0] = slot;
        args.ints[1] = force as i32;
        let mut rng = NpcRng::from_rng(&UnifiedRandom::new(3));
        let mut st = ItemState::default();
        let mut cmd = ItemCommand::new(ITEM_CMD_DONE);
        let mut asked = Vec::new();
        let mut effects = Vec::new();
        let status = trs_item_find_owner_start(&args, input, &rng, rows.as_mut_ptr(), rows.len() as i32, &mut st, &mut cmd);
        if status != 0 {
            return (status, asked, effects);
        }
        while cmd.kind != ITEM_CMD_DONE {
            let mut h = ItemHostResult { rng, ..ItemHostResult::default() };
            if cmd.kind == ITEM_CMD_SERVICE && cmd.ints[0] == ITEM_SERVICE_CAN_PULL_ITEM {
                asked.push(cmd.ints[1]);
                h.bool_value = pulls.get(cmd.ints[1] as usize).copied().unwrap_or(false) as u8;
            } else if cmd.kind == ITEM_CMD_NET_SEND {
                effects.push(net_command_effect(&cmd).expect("a net effect"));
            } else {
                panic!("FindOwner yielded command {} service {}", cmd.kind, cmd.ints[0]);
            }
            let mut next = ItemState::default();
            let status = trs_item_update_resume(&st, &h, input, rows.as_mut_ptr(), rows.len() as i32, &mut next, &mut cmd);
            if status != 0 {
                return (status, asked, effects);
            }
            st = next;
            rng = st.rng;
        }
        (0, asked, effects)
    }

    /// Runs FindOwner through the export and through the direct run (FakeEnv with the same players, pulls and hopper),
    /// and asserts they agree: the CanPullItem calls (count and order), the net effects, and the item. Returns the
    /// direct run's item and the effects.
    fn assert_owner_agrees(net: i32, players: Vec<PlayerRow>, pulls: Vec<bool>, hopper: bool, tiles: crate::tile_grid::Grid, item: WorldItem, force: bool) -> (WorldItem, Vec<Effect>) {
        let _g = install(Some(tiles));
        install_player_view(Some(players.clone())).unwrap();
        install_pending_transfers(Some([0u32; PENDING_TRANSFER_WORDS]));
        let input = ItemWorldInput { net_mode: net, ..world_input() };
        let mut rows = packed(&[(0, item.clone())]);
        let (status, asked, effects) = export_owner(&mut rows, &input, 0, force, &pulls);
        assert_eq!(status, 0);

        let mut fake = FakeEnv::new(net);
        fake.players = players;
        fake.pulls = pulls;
        fake.hopper = hopper;
        let mut me = item;
        me.who_am_i = 0;
        find_owner(&mut fake, &mut me, force).expect("the direct FindOwner");
        assert_eq!(asked, fake.pull_calls, "the CanPullItem calls, in order");
        assert_eq!(effects, fake.effects, "the net effects, in order");
        assert_eq!(as_items(&rows)[0], me, "the item");
        (me, effects)
    }

    #[test]
    fn find_owner_through_the_export_with_no_player_in_range() {
        // The only player is 2600 px away (past the 1920 search width): it is still asked (active and alive), and nobody
        // takes the item. The forced run asks nobody.
        let item = owned(drop_item(2, Vec2::new(400.0, 480.0), 1), NO_PLAYER);
        let far = vec![player_with(3000.0, 480.0, PlayerGrabFlags::default())];
        let (me, effects) = assert_owner_agrees(SERVER, far.clone(), vec![true], false, empty_grid(W, H), item.clone(), false);
        assert_eq!(me.player_reserved_for, NO_PLAYER);
        assert!(effects.is_empty());
        let (_, effects) = assert_owner_agrees(SERVER, far, vec![true], false, empty_grid(W, H), item, true);
        assert!(effects.is_empty());
    }

    #[test]
    fn find_owner_first_refuses_second_accepts_through_the_export() {
        // Both players are in range and nearer than the search width; player 0 is nearer. Player 0 refusing hands the item
        // to player 1 (ReserveFor on the server: one Reserve message). Both accepting gives it to the nearer player 0.
        let players = vec![player_with(380.0, 470.0, PlayerGrabFlags::default()), player_with(420.0, 470.0, PlayerGrabFlags::default())];
        let item = owned(drop_item(2, Vec2::new(400.0, 480.0), 1), NO_PLAYER);
        let (me, effects) = assert_owner_agrees(SERVER, players.clone(), vec![false, true], false, empty_grid(W, H), item.clone(), false);
        assert_eq!(me.player_reserved_for, 1);
        assert_eq!(effects, vec![Effect::Net(NetMessage::Reserve { who: 0, time_to_keep: 15 })]);
        let (me, _) = assert_owner_agrees(SERVER, players, vec![true, true], false, empty_grid(W, H), item, false);
        assert_eq!(me.player_reserved_for, 0);
    }

    #[test]
    fn find_owner_on_a_client_sends_the_owner_through_the_export() {
        // A client that finds a pulling player sends the owner (OwnerToServer) and leaves the item unreserved.
        let item = owned(drop_item(2, Vec2::new(400.0, 480.0), 1), NO_PLAYER);
        let players = vec![player_with(380.0, 470.0, PlayerGrabFlags::default())];
        let (me, effects) = assert_owner_agrees(CLIENT, players, vec![true], false, empty_grid(W, H), item, false);
        assert_eq!(me.player_reserved_for, NO_PLAYER);
        assert_eq!(effects, vec![Effect::Net(NetMessage::OwnerToServer { who: 0, force_assign: false })]);
    }

    #[test]
    fn find_owner_gold_ring_range_keeps_a_coin_the_hopper_would_take() {
        // A copper coin at (400, 480), a hopper beside it, and a player at (100, 400) 373 px away. Without the ring the
        // player's grab hitbox (42 px) misses the coin and the hopper takes it; with the gold ring (+350 for a coin) the
        // hitbox reaches it and the player keeps it.
        let coin = owned(drop_item(71, Vec2::new(400.0, 480.0), 1), NO_PLAYER);
        let hopper = || hopper_grid(25, 30, 21, 0x20, 0x80);
        let ring = PlayerGrabFlags { gold_ring: true, ..Default::default() };
        let (me, effects) = assert_owner_agrees(SERVER, vec![player_with(100.0, 400.0, ring)], vec![true], true, hopper(), coin.clone(), false);
        assert_eq!(me.player_reserved_for, 0);
        assert_eq!(effects, vec![Effect::Net(NetMessage::Reserve { who: 0, time_to_keep: 15 })]);
        let (me, effects) = assert_owner_agrees(SERVER, vec![player_with(100.0, 400.0, PlayerGrabFlags::default())], vec![true], true, hopper(), coin, false);
        assert_eq!(me.player_reserved_for, NO_PLAYER);
        assert!(effects.is_empty());
    }

    #[test]
    fn find_owner_treasure_magnet_range_keeps_an_item_the_hopper_would_take() {
        // An item at (300, 480): the treasure magnet's +150 (range 192) reaches it from the player at (100, 400); the
        // plain 42 px does not.
        let item = owned(drop_item(1, Vec2::new(300.0, 480.0), 1), NO_PLAYER);
        let hopper = || hopper_grid(23, 30, 21, 0x20, 0x80);
        let magnet = PlayerGrabFlags { treasure_magnet: true, ..Default::default() };
        let (me, _) = assert_owner_agrees(SERVER, vec![player_with(100.0, 400.0, magnet)], vec![true], true, hopper(), item.clone(), false);
        assert_eq!(me.player_reserved_for, 0);
        let (me, _) = assert_owner_agrees(SERVER, vec![player_with(100.0, 400.0, PlayerGrabFlags::default())], vec![true], true, hopper(), item, false);
        assert_eq!(me.player_reserved_for, NO_PLAYER);
    }

    #[test]
    fn view_slots_past_the_installed_rows_are_empty_and_the_grab_flags_read_through_the_view() {
        let _g = install(None);
        let ring = PlayerGrabFlags { gold_ring: true, ..Default::default() };
        install_player_view(Some(vec![player_with(100.0, 400.0, ring)])).unwrap();
        let env = NativeItemEnv::new(world_input(), DrawingBodies);
        let coin = drop_item(71, Vec2::new(400.0, 480.0), 1);
        assert_eq!(env.player_pickup(0, &coin).grab_range, 392);
        assert_eq!(env.player_pickup(0, &drop_item(1, Vec2::new(400.0, 480.0), 1)).grab_range, 42);
        assert!(!env.player_pickup(200, &coin).active, "a slot past the rows is empty");
        assert!(!env.player_active(NO_PLAYER));
        assert!(env.fault().is_none());
        install_player_view(None).unwrap();
    }
}
