//! The simulation interface (platform step 1, PLATFORM_ARCHITECTURE §3; plan 63).
//!
//! Four channels between the simulation and whatever drives it:
//! * inputs in ([`input`]): each player's commands for the tick, as the host applied them;
//! * effects out ([`effect`]): everything presentation needs to hear about, in order, played after the update;
//! * the snapshot out ([`snapshot`]): read-only per-tick state for drawing and netcode, through a triple buffer;
//! * tile changes out: the tile grid's ordered change journal (`tile_grid::TileChange`,
//!   `trs_tile_grid_drain_changes`).
//!
//! Step 1 builds the channels while the C# host still runs the game; the synchronous callbacks that remain (the pumps'
//! queries, side effects and calls into managed gameplay) are the host surface plan 63 lists, removed by later steps.

pub mod effect;
pub mod input;
pub mod leashed;
pub mod leashed_critter;
pub mod leashed_kite;
pub mod light;
pub mod nearby;
pub mod snapshot;
pub mod plates;
pub mod revenge;
pub mod tick;
pub mod world_time;

pub use crate::tile_grid::TileChange;
use effect::{Effect, EffectQueue};
use input::{PlayerInput, PlayerSync, TickInput};
use snapshot::{EntitySnap, PlayerSnap, Snapshot, TrailPoint, TrailRow, TripleBuffer, WorldSnap};
use std::sync::{Mutex, OnceLock};

pub const SIM_OK: i32 = 0;
pub const SIM_BAD_ARGUMENT: i32 = 1;
pub const SIM_WRONG_SIZE: i32 = 2;

/// The interface's state between the host and the simulation.
#[derive(Debug, Default)]
pub struct Sim {
    pub tick: u32,
    /// Between `begin_tick` and `end_tick`.
    pub in_tick: bool,
    /// The inputs of the open tick (or of the last one, once it ended).
    pub input: TickInput,
    /// Inputs recorded between two ticks (network packets, the oracle's script): they belong to the next tick.
    pending: TickInput,
    pub effects: EffectQueue,
    /// Version 51 (decision 56): this tick's client-effect rows (the kinds of [`effect::CLIENT_EFFECT_KINDS`]), at most
    /// `snapshot::CLIENT_FX_MAX`, cleared at the start of each tick.
    pub client_fx: Vec<Effect>,
    /// Version 51: the client-effect rows of this tick that did not fit in `client_fx`.
    pub client_fx_dropped: u32,
    pub snapshots: TripleBuffer<Snapshot>,
    pub order: tick::TickOrder,
}

impl Sim {
    pub fn new() -> Self {
        Sim { snapshots: TripleBuffer::new(), ..Sim::default() }
    }

    /// Start tick `tick`: a fresh input list and an empty snapshot to build. Effects not drained yet are kept (the
    /// host drains them when it plays them).
    pub fn begin_tick(&mut self, tick: u32) {
        self.tick = tick;
        self.in_tick = true;
        self.order = tick::TickOrder::default();
        let pending = std::mem::take(&mut self.pending);
        self.input = TickInput { tick, players: pending.players, syncs: pending.syncs };
        for i in self.input.players.iter_mut() {
            i.tick = tick;
        }
        for s in self.input.syncs.iter_mut() {
            s.tick = tick;
        }
        let back = self.snapshots.back_mut();
        back.world = WorldSnap { tick, ..WorldSnap::default() };
        back.entities.clear();
        back.trail_rows.clear();
        back.trail_points.clear();
        back.players.clear();
        back.lights.clear();
        back.client_fx = snapshot::ClientFxSection::default();
        self.client_fx.clear();
        self.client_fx_dropped = 0;
    }

    pub fn end_tick(&mut self) {
        self.in_tick = false;
    }

    /// Record an input: for the open tick, or, between ticks, for the next one.
    pub fn record_input(&mut self, mut i: PlayerInput) {
        i.tick = self.tick;
        if self.in_tick { &mut self.input } else { &mut self.pending }.players.push(i);
    }

    pub fn record_sync(&mut self, mut s: PlayerSync) {
        s.tick = self.tick;
        if self.in_tick { &mut self.input } else { &mut self.pending }.syncs.push(s);
    }

    pub fn push_effect(&mut self, mut e: Effect) {
        e.tick = self.tick;
        // Version 51 (decision 56): the client copy of the kinds the client reads; the host queue below keeps every effect.
        self.copy_client_fx(e);
        self.effects.push(e);
    }

    /// Version 51 (decision 57): the client copy only, for a row of a kind in `CLIENT_EFFECT_KINDS` (other kinds are ignored).
    /// At most `snapshot::CLIENT_FX_MAX` rows; the rest count as dropped.
    fn copy_client_fx(&mut self, mut e: Effect) {
        e.tick = self.tick;
        if effect::CLIENT_EFFECT_KINDS.contains(&{ e.kind }) {
            if self.client_fx.len() < snapshot::CLIENT_FX_MAX {
                self.client_fx.push(e);
            } else {
                self.client_fx_dropped = self.client_fx_dropped.saturating_add(1);
            }
        }
    }

    /// Version 51 (decision 57): a client-effect row from a pump call site. Always copied to the client section; queued
    /// for the host (the effect queue, which the host drains) only while `deferring` (SIM_EFFECTS=1). Returns whether the
    /// host queue got it. The caller yields its host command as before either way.
    pub fn defer_client_fx(&mut self, deferring: bool, source: u8, entity: i32, kind: u16, ints: [i32; 8]) -> bool {
        self.defer_client_row(deferring, source, entity, kind, ints, [0.0; 16])
    }

    /// Plan 70 8d5e (decision 69): [`Sim::defer_client_fx`] with floats too (the glow's value is `floats[0]`).
    pub fn defer_client_row(&mut self, deferring: bool, source: u8, entity: i32, kind: u16, ints: [i32; 8], floats: [f32; 16]) -> bool {
        let e = Effect { tick: self.tick, source, entity, kind, ints, floats };
        if deferring {
            self.push_effect(e);
            true
        } else {
            self.copy_client_fx(e);
            false
        }
    }
}

fn sim() -> &'static Mutex<Sim> {
    static SIM: OnceLock<Mutex<Sim>> = OnceLock::new();
    SIM.get_or_init(|| Mutex::new(Sim::new()))
}

/// Run `f` on the interface state.
pub fn with_sim<R>(f: impl FnOnce(&mut Sim) -> R) -> R {
    let mut lock = sim().lock().unwrap_or_else(|e| e.into_inner());
    f(&mut lock)
}

/// Queue an effect from native code (a pump's presentation command).
pub fn push_effect(e: Effect) {
    with_sim(|s| s.push_effect(e));
}

static DEFER_EFFECTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the pumps queue their presentation commands as effects (step 1d) instead of yielding them to the host.
pub fn deferring() -> bool {
    DEFER_EFFECTS.load(std::sync::atomic::Ordering::Relaxed)
}

/// When deferring, queue `c` as an effect of `source` / `entity` if it is presentation only (the shared command
/// protocol's PRESENTATION and SOUND kinds) and return true: the pump then resumes at once, as after a host answer with
/// no value. Otherwise false: the command goes to the host as before.
pub fn defer_presentation(source: u8, entity: i32, c: &crate::npc::NpcCommand) -> bool {
    use crate::npc::{NPC_CMD_PRESENTATION, NPC_CMD_SOUND};
    defer_if(matches!(c.kind, NPC_CMD_PRESENTATION | NPC_CMD_SOUND), source, entity, c.kind, c.ints, &{ c.floats })
}

/// [`defer_presentation`] for an NPC: the effect also carries the NPC's `position` and `ai[0..4]` at the moment vanilla ran the
/// presentation (effect floats 8-13, 14 = present), because the effects play after the tick, when both have moved on (plan 69,
/// 7g6: the lights of an NPC's AI use them).
pub fn defer_npc_presentation(entity: i32, c: &crate::npc::NpcCommand, r: &crate::npc::NpcRecord) -> bool {
    use crate::npc::{NPC_CMD_PRESENTATION, NPC_CMD_SOUND};
    if !matches!(c.kind, NPC_CMD_PRESENTATION | NPC_CMD_SOUND) {
        return false;
    }
    let mut f = [0f32; 16];
    let base = c.floats;
    f[..base.len().min(8)].copy_from_slice(&base[..base.len().min(8)]);
    let ai = r.ai;
    f[8] = r.position_x;
    f[9] = r.position_y;
    f[10..14].copy_from_slice(&ai);
    f[14] = 1.0;
    defer_if(true, effect::FX_NPC, entity, c.kind, c.ints, &f)
}

/// Version 51 (decision 57): a client-effect row (`effect::CLIENT_EFFECT_KINDS`) from a pump call site, see
/// [`Sim::defer_client_fx`]: the client section always gets it; the host queue gets it only while the sim defers effects.
pub fn defer_client_fx(source: u8, entity: i32, kind: u16, ints: [i32; 8]) -> bool {
    defer_client_row(source, entity, kind, ints, [0.0; 16])
}

/// Plan 70 8d5e (decision 69): [`defer_client_fx`] with the floats of the row (the glow's value, `PLAYER_FX_SET_GLOW`).
pub fn defer_client_row(source: u8, entity: i32, kind: u16, ints: [i32; 8], floats: [f32; 16]) -> bool {
    let d = deferring();
    with_sim(|s| s.defer_client_row(d, source, entity, kind, ints, floats))
}

/// Serialises the tests that read or write the global sim (its client-effect buffer is shared by the whole test binary).
#[cfg(test)]
pub static SIM_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// [`defer_presentation`] for a command the caller has checked is presentation only (a module's presentation CALL or
/// service), given as its kind, ints and floats.
pub fn defer_if(presentation_only: bool, source: u8, entity: i32, kind: u16, ints: [i32; 8], floats: &[f32]) -> bool {
    if !presentation_only || !deferring() {
        return false;
    }
    let mut f = [0f32; 16];
    let n = floats.len().min(16);
    f[..n].copy_from_slice(&floats[..n]);
    push_effect(Effect { tick: 0, source, entity, kind, ints, floats: f });
    true
}

#[no_mangle]
pub extern "C" fn trs_sim_set_defer_effects(on: i32) -> i32 {
    DEFER_EFFECTS.store(on != 0, std::sync::atomic::Ordering::Relaxed);
    SIM_OK
}

// ---------------------------------------------------------------------------------------------------------------------
// FFI (`SimHost.cs`).

fn guard(f: impl FnOnce() -> i32 + std::panic::UnwindSafe) -> i32 {
    std::panic::catch_unwind(f).unwrap_or(i32::MIN)
}

/// The struct sizes, for the host's layout self-check.
#[no_mangle]
pub extern "C" fn trs_sim_layout(input: *mut i32, sync: *mut i32, effect: *mut i32, entity: *mut i32, world: *mut i32) -> i32 {
    let outs = [input, sync, effect, entity, world];
    if outs.iter().any(|p| p.is_null()) {
        return SIM_BAD_ARGUMENT;
    }
    let sizes = [
        std::mem::size_of::<PlayerInput>(),
        std::mem::size_of::<PlayerSync>(),
        std::mem::size_of::<Effect>(),
        std::mem::size_of::<EntitySnap>(),
        std::mem::size_of::<WorldSnap>(),
    ];
    for (p, s) in outs.iter().zip(sizes) {
        unsafe { **p = s as i32 };
    }
    SIM_OK
}

#[no_mangle]
pub extern "C" fn trs_sim_begin_tick(tick: u32) -> i32 {
    guard(|| {
        with_sim(|s| s.begin_tick(tick));
        SIM_OK
    })
}

#[no_mangle]
pub extern "C" fn trs_sim_end_tick() -> i32 {
    guard(|| {
        with_sim(|s| s.end_tick());
        SIM_OK
    })
}

/// The next phase of the open tick for the host to run (`Main.__SimPhase(k)`), or -1 when the phases are done.
#[no_mangle]
pub extern "C" fn trs_sim_tick_next() -> i32 {
    guard(|| with_sim(|s| s.order.next_host_phase().map_or(-1, |k| k as i32)))
}

/// The number of host phases.
#[no_mangle]
pub extern "C" fn trs_sim_phase_count() -> i32 {
    tick::HOST_PHASES.len() as i32
}

/// Phase `k`'s name as UTF-8 (pointer and length; static, never freed).
#[no_mangle]
pub extern "C" fn trs_sim_phase_name(k: i32, ptr: *mut *const u8, len: *mut i32) -> i32 {
    let Some(name) = usize::try_from(k).ok().and_then(|k| tick::HOST_PHASES.get(k)) else { return SIM_BAD_ARGUMENT };
    if ptr.is_null() || len.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe {
        *ptr = name.as_ptr();
        *len = name.len() as i32;
    }
    SIM_OK
}

#[no_mangle]
pub extern "C" fn trs_sim_record_input(input: *const PlayerInput) -> i32 {
    if input.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    let i = unsafe { *input };
    guard(move || {
        with_sim(|s| s.record_input(i));
        SIM_OK
    })
}

#[no_mangle]
pub extern "C" fn trs_sim_record_sync(sync: *const PlayerSync) -> i32 {
    if sync.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    let v = unsafe { *sync };
    guard(move || {
        with_sim(|s| s.record_sync(v));
        SIM_OK
    })
}

/// The number of inputs and syncs recorded this tick.
#[no_mangle]
pub extern "C" fn trs_sim_input_counts(inputs: *mut i32, syncs: *mut i32) -> i32 {
    if inputs.is_null() || syncs.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    with_sim(|s| unsafe {
        *inputs = s.input.players.len() as i32;
        *syncs = s.input.syncs.len() as i32;
    });
    SIM_OK
}

/// Queue an effect from the host side (a managed emitter).
#[no_mangle]
pub extern "C" fn trs_sim_push_effect(effect: *const Effect) -> i32 {
    if effect.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    let e = unsafe { *effect };
    guard(move || {
        push_effect(e);
        SIM_OK
    })
}

/// Move up to `capacity` effects, oldest first, into `output`; `out_count` = how many. The host calls it until it gets
/// 0.
#[no_mangle]
pub extern "C" fn trs_sim_drain_effects(output: *mut Effect, capacity: i32, out_count: *mut i32) -> i32 {
    if crate::ffi_slice::is_bad(output, capacity) || out_count.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let out = unsafe { crate::ffi_slice::slice_mut(output, capacity as usize) };
        let n = with_sim(|s| s.effects.drain_into(out));
        unsafe { *out_count = n as i32 };
        SIM_OK
    })
}

/// Set the world part of the snapshot being built.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_world(world: *const WorldSnap) -> i32 {
    if world.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    let w = unsafe { *world };
    guard(move || {
        with_sim(|s| {
            let tick = s.tick;
            let back = s.snapshots.back_mut();
            back.world = w;
            back.world.tick = tick;
        });
        SIM_OK
    })
}

/// Append `count` entity rows to the snapshot being built.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push(rows: *const EntitySnap, count: i32) -> i32 {
    if crate::ffi_slice::is_bad(rows, count) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let rows = unsafe { crate::ffi_slice::slice(rows, count as usize) };
        with_sim(|s| s.snapshots.back_mut().entities.extend_from_slice(rows));
        SIM_OK
    })
}

/// Append `count` trail rows and `npoints` trail points (version 4) to the snapshot being built.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push_trails(rows: *const TrailRow, count: i32, points: *const TrailPoint, npoints: i32) -> i32 {
    if crate::ffi_slice::is_bad(rows, count) || crate::ffi_slice::is_bad(points, npoints) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let rows = unsafe { crate::ffi_slice::slice(rows, count as usize) };
        let points = unsafe { crate::ffi_slice::slice(points, npoints as usize) };
        with_sim(|s| {
            let back = s.snapshots.back_mut();
            back.trail_rows.extend_from_slice(rows);
            back.trail_points.extend_from_slice(points);
        });
        SIM_OK
    })
}

/// Append `count` player side-table rows (version 10) to the snapshot being built.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push_players(rows: *const PlayerSnap, count: i32) -> i32 {
    if crate::ffi_slice::is_bad(rows, count) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let rows = unsafe { crate::ffi_slice::slice(rows, count as usize) };
        with_sim(|s| s.snapshots.back_mut().players.extend_from_slice(rows));
        SIM_OK
    })
}

/// Read the player side table of the latest published snapshot: the count is always written; the rows are copied only
/// when `capacity` fits, else the result is [`SIM_WRONG_SIZE`].
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_players(rows: *mut PlayerSnap, capacity: i32, out_count: *mut i32) -> i32 {
    if out_count.is_null() || crate::ffi_slice::is_bad(rows, capacity) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let snap = s.snapshots.read();
            unsafe { *out_count = snap.players.len() as i32 };
            if snap.players.len() > capacity as usize {
                return SIM_WRONG_SIZE;
            }
            let out = unsafe { crate::ffi_slice::slice_mut(rows, capacity as usize) };
            out[..snap.players.len()].copy_from_slice(&snap.players);
            SIM_OK
        })
    })
}

/// The size of [`PlayerSnap`] (version 10), for the host's layout self-check.
#[no_mangle]
pub extern "C" fn trs_sim_player_layout(row: *mut i32) -> i32 {
    if row.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe { *row = std::mem::size_of::<PlayerSnap>() as i32 };
    SIM_OK
}

/// Append the owner's item table (version 44) to the snapshot being built: `count` rows and the owner's slot
/// ([`snapshot::ITEM_OWNER_NONE`] when no player is active).
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push_items(rows: *const snapshot::ItemRow, count: i32, owner: u8) -> i32 {
    if crate::ffi_slice::is_bad(rows, count) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let rows = unsafe { crate::ffi_slice::slice(rows, count as usize) };
        with_sim(|s| {
            let back = s.snapshots.back_mut();
            back.items.clear();
            back.items.extend_from_slice(rows);
            back.item_owner = owner;
        });
        SIM_OK
    })
}

/// Read the item table of the latest published snapshot (version 44): the count and the owner are always written; the
/// rows are copied only when `capacity` fits, else the result is [`SIM_WRONG_SIZE`].
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_items(rows: *mut snapshot::ItemRow, capacity: i32, out_count: *mut i32, out_owner: *mut u8) -> i32 {
    if out_count.is_null() || out_owner.is_null() || crate::ffi_slice::is_bad(rows, capacity) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let snap = s.snapshots.read();
            unsafe {
                *out_count = snap.items.len() as i32;
                *out_owner = snap.item_owner;
            }
            if snap.items.len() > capacity as usize {
                return SIM_WRONG_SIZE;
            }
            let out = unsafe { crate::ffi_slice::slice_mut(rows, capacity as usize) };
            out[..snap.items.len()].copy_from_slice(&snap.items);
            SIM_OK
        })
    })
}

/// The size of [`snapshot::ItemRow`] and the item table's row count (version 44), for the host's layout self-check.
#[no_mangle]
pub extern "C" fn trs_sim_item_layout(row: *mut i32, table_rows: *mut i32) -> i32 {
    if row.is_null() || table_rows.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe {
        *row = std::mem::size_of::<snapshot::ItemRow>() as i32;
        *table_rows = snapshot::ITEM_TABLE_ROWS as i32;
    }
    SIM_OK
}

/// Set the open container's section of the snapshot being built (version 49, plan 70 8d2e part C; version 52, plan 70 8d5b;
/// version 53, plan 70 8d5d): `chest` is the item owner's `Player.chest` (-1 closed), `owner` the item owner's slot, `npc_shop`
/// `Main.npcShop` (always carried), `scalars` the host's scalars (its name is replaced by the store's), `colors` the `Item.color` of
/// each store row as RGBA (`ncolors` rows, 4 bytes each), `shop` the managed `shop[npcShop].item` rows (`nshop` of them, host-packed;
/// used only when no chest is open and `npc_shop` > 0), and `custom_mask` with `custom` (`ncustom` = 40 i32) the rows'
/// `shopCustomPrice` (bit k of the mask: row k has one). Replaces the section every tick.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push_container(
    chest: i32,
    owner: u8,
    npc_shop: i32,
    scalars: *const snapshot::ContainerScalars,
    colors: *const u8,
    ncolors: i32,
    shop: *const snapshot::ItemRow,
    nshop: i32,
    custom_mask: u64,
    custom: *const i32,
    ncustom: i32,
) -> i32 {
    if scalars.is_null()
        || ncolors < 0
        || (ncolors > 0 && colors.is_null())
        || crate::ffi_slice::is_bad(shop, nshop)
        || custom.is_null()
        || ncustom != snapshot::CONTAINER_ROWS as i32
    {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let scalars = unsafe { std::ptr::read_unaligned(scalars) };
        let bytes: &[u8] = if ncolors > 0 { unsafe { crate::ffi_slice::slice(colors, ncolors as usize * 4) } } else { &[] };
        let colors: Vec<[u8; 4]> = bytes.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
        let shop_rows: &[snapshot::ItemRow] = if nshop > 0 { unsafe { crate::ffi_slice::slice(shop, nshop as usize) } } else { &[] };
        let mut prices = [0i32; snapshot::CONTAINER_ROWS];
        prices.copy_from_slice(unsafe { crate::ffi_slice::slice(custom, snapshot::CONTAINER_ROWS) });
        let custom_prices = snapshot::ShopCustomPrices { mask: custom_mask, prices };
        let section = crate::chest_store::with_store(|st| {
            snapshot::pack_open(st, owner, chest, npc_shop, scalars, &colors, shop_rows, custom_prices)
        });
        // Plan 70 8d5c-2 and 8d5d: the buy validation reads the same shop rows and custom prices (the open shop only: no chest, npcShop > 0).
        let shop_open = chest == -1 && npc_shop > 0;
        let open_shop: Vec<crate::item_record::ItemRecord> = if shop_open {
            shop_rows.iter().take(snapshot::CONTAINER_ROWS).map(|r| r.rec).collect()
        } else {
            Vec::new()
        };
        crate::chest_store::set_shop_rows(&open_shop);
        crate::chest_store::set_shop_custom(if shop_open { custom_prices } else { snapshot::ShopCustomPrices::none() });
        with_sim(|s| s.snapshots.back_mut().container = section);
        SIM_OK
    })
}

/// Read the open container of the latest published snapshot (version 49; the header is version 53): the 43-byte header (row count,
/// owner, kind, bank, npc_shop, the bank coin totals) is always written, the scalars and the shop's custom prices (version 53) when
/// present (`out_has_scalars`, `out_has_custom`; `out_custom` is zero when absent); the rows are copied only when `capacity` fits,
/// else [`SIM_WRONG_SIZE`].
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_container(
    rows: *mut snapshot::ItemRow,
    capacity: i32,
    out_header: *mut snapshot::ContainerHeader,
    out_scalars: *mut snapshot::ContainerScalars,
    out_has_scalars: *mut u8,
    out_custom: *mut snapshot::ShopCustomPrices,
    out_has_custom: *mut u8,
) -> i32 {
    if out_header.is_null()
        || out_scalars.is_null()
        || out_has_scalars.is_null()
        || out_custom.is_null()
        || out_has_custom.is_null()
        || crate::ffi_slice::is_bad(rows, capacity)
    {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let snap = s.snapshots.read();
            let n = snap.container.rows.len();
            unsafe {
                std::ptr::write_unaligned(
                    out_header,
                    snapshot::ContainerHeader {
                        rows: n as u32,
                        owner: snap.container.owner,
                        kind: snap.container.kind,
                        bank: snap.container.bank,
                        npc_shop: snap.container.npc_shop,
                        bank_coins: snap.container.bank_coins,
                    },
                );
                *out_has_scalars = snap.container.scalars.is_some() as u8;
                if let Some(sc) = snap.container.scalars {
                    std::ptr::write_unaligned(out_scalars, sc);
                }
                *out_has_custom = snap.container.custom_prices.is_some() as u8;
                std::ptr::write_unaligned(out_custom, snap.container.custom_prices.unwrap_or(snapshot::ShopCustomPrices::none()));
            }
            if n > capacity as usize {
                return SIM_WRONG_SIZE;
            }
            let out = unsafe { crate::ffi_slice::slice_mut(rows, capacity as usize) };
            out[..n].copy_from_slice(&snap.container.rows);
            SIM_OK
        })
    })
}

/// Set the blocked-slot pulse section of the snapshot being built (version 50, plan 70 8d2f, decision 52): `times` holds the
/// [`snapshot::PULSE_SLOTS`] pulse bytes (`ntimes` of them; 0 bytes, or any count below that, is no pulse). Replaces the section
/// every tick.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push_pulse(times: *const u8, ntimes: i32) -> i32 {
    if ntimes < 0 || (ntimes > 0 && times.is_null()) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let bytes: &[u8] = if ntimes > 0 { unsafe { crate::ffi_slice::slice(times, ntimes as usize) } } else { &[] };
        let section = snapshot::pack_pulse(bytes);
        with_sim(|s| s.snapshots.back_mut().pulse = section);
        SIM_OK
    })
}

/// Read the blocked-slot pulse of the latest published snapshot (version 50): `out_times` receives the pulse bytes (zeros when
/// no pulse is active) and `out_present` is 1 while a pulse is active, else 0.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_pulse(out_times: *mut u8, out_present: *mut u8) -> i32 {
    if out_times.is_null() || out_present.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let snap = s.snapshots.read();
            let out = unsafe { crate::ffi_slice::slice_mut(out_times, snapshot::PULSE_SLOTS) };
            match snap.pulse.times {
                Some(t) => {
                    out.copy_from_slice(&t);
                    unsafe { *out_present = 1 };
                }
                None => {
                    out.fill(0);
                    unsafe { *out_present = 0 };
                }
            }
            SIM_OK
        })
    })
}

/// The sizes of the pulse section (version 50): the pulse slots and the header's byte count.
#[no_mangle]
pub extern "C" fn trs_sim_pulse_layout(slots: *mut i32, header: *mut i32) -> i32 {
    if slots.is_null() || header.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe {
        *slots = snapshot::PULSE_SLOTS as i32;
        *header = snapshot::PULSE_HEADER_SIZE as i32;
    }
    SIM_OK
}

/// Set the crafting stations section of the snapshot being built (version 54, plan 70 8d6e, decision 74): `owner` the item owner's
/// slot (`ITEM_OWNER_NONE` for none), `flags` the `STATION_FLAG_*` bits, and `adj` the owner's `Player.adjTile` (`nadj` bytes,
/// nonzero = set; the tiles past `nadj` are unset). Replaces the section every tick.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push_stations(owner: u8, flags: u8, adj: *const u8, nadj: i32) -> i32 {
    if nadj < 0 || (nadj > 0 && adj.is_null()) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let bytes: &[u8] = if nadj > 0 { unsafe { crate::ffi_slice::slice(adj, nadj as usize) } } else { &[] };
        let section = snapshot::pack_stations(owner, flags, bytes);
        crate::player::craft_cmd::set_stations(section);
        with_sim(|s| s.snapshots.back_mut().stations = section);
        SIM_OK
    })
}

/// Read the crafting stations of the latest published snapshot (version 54): the owner, the flags and the tile bits.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_stations(out_owner: *mut u8, out_flags: *mut u8, out_tiles: *mut u64) -> i32 {
    if out_owner.is_null() || out_flags.is_null() || out_tiles.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let st = s.snapshots.read().stations;
            unsafe {
                *out_owner = st.owner;
                *out_flags = st.flags;
                *out_tiles = st.tiles;
            }
            SIM_OK
        })
    })
}

/// The sizes of the crafting stations section (version 54): its byte count and the number of station tiles.
#[no_mangle]
pub extern "C" fn trs_sim_stations_layout(size: *mut i32, tiles: *mut i32) -> i32 {
    if size.is_null() || tiles.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe {
        *size = snapshot::STATIONS_SIZE as i32;
        *tiles = snapshot::STATION_TILES.len() as i32;
    }
    SIM_OK
}

/// The station tile ids in bit order (version 54): writes them to `out` (`cap` entries) and returns their count; a `cap`
/// below the count is [`SIM_WRONG_SIZE`].
#[no_mangle]
pub extern "C" fn trs_sim_station_tiles(out: *mut i32, cap: i32) -> i32 {
    let n = snapshot::STATION_TILES.len();
    if out.is_null() && cap > 0 {
        return SIM_BAD_ARGUMENT;
    }
    if cap < n as i32 {
        return SIM_WRONG_SIZE;
    }
    unsafe { std::ptr::copy_nonoverlapping(snapshot::STATION_TILES.as_ptr(), out, n) };
    n as i32
}

/// Set the UI section of the snapshot being built (version 57: plan 70 "8e3 v57", decision 116; v56 plan 70 "8e3 v56", decision 107; the
/// v55 part is plan 70 "8e1 follow-up B", decision 94): `bytes` is the packed section (the layout of `UiSection`): its
/// [`snapshot::UI_FIXED_SIZE`] fixed bytes and then the variable record, `len` bytes in all. The bytes are validated (a reserved
/// bit, a bad expert byte, a local field with no local player, a malformed or truncated record is [`SIM_BAD_ARGUMENT`]) and
/// replace the section every tick.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push_ui(bytes: *const u8, len: i32) -> i32 {
    if bytes.is_null() || len < snapshot::UI_FIXED_SIZE as i32 {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        let slice = unsafe { crate::ffi_slice::slice(bytes, len as usize) };
        match snapshot::UiSection::decode(slice) {
            Ok(section) => {
                with_sim(|s| s.snapshots.back_mut().ui = section);
                SIM_OK
            }
            Err(_) => SIM_BAD_ARGUMENT,
        }
    })
}

/// Read the UI section of the latest published snapshot (version 57) as its packed bytes: writes the whole section (its fixed part
/// and its record) to `out` and returns the byte count. `cap` must be at least that count, else [`SIM_WRONG_SIZE`] is returned and
/// nothing is written: the caller grows its buffer and asks again.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_ui(out: *mut u8, cap: i32) -> i32 {
    if out.is_null() && cap > 0 {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let bytes = s.snapshots.read().ui.encode();
            if cap < 0 || (cap as usize) < bytes.len() {
                return SIM_WRONG_SIZE;
            }
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
            bytes.len() as i32
        })
    })
}

/// The sizes of the UI section (version 57): the byte count of its fixed part (the record adds the rest), and the player, NPC and
/// item slot counts.
#[no_mangle]
pub extern "C" fn trs_sim_ui_layout(size: *mut i32, players: *mut i32, npcs: *mut i32, items: *mut i32) -> i32 {
    if size.is_null() || players.is_null() || npcs.is_null() || items.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe {
        *size = snapshot::UI_FIXED_SIZE as i32;
        *players = snapshot::UI_PLAYER_SLOTS as i32;
        *npcs = snapshot::UI_NPC_SLOTS as i32;
        *items = snapshot::UI_ITEM_SLOTS as i32;
    }
    SIM_OK
}

/// Version 51 (plan 70 8d3d, decision 56): sets the client-effect section of the snapshot being built from this tick's
/// client rows (the sim's copy, see `Sim::push_effect`). Replaces the section every tick.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_push_client_fx() -> i32 {
    guard(|| {
        with_sim(|s| {
            let section = snapshot::pack_client_fx(&s.client_fx, s.client_fx_dropped);
            s.snapshots.back_mut().client_fx = section;
        });
        SIM_OK
    })
}

/// Read the client-effect section of the latest published snapshot (version 51): up to `capacity` rows into `output`
/// (`out_count` rows, the rest zeroed) and the dropped count. `capacity` below the row count is `SIM_WRONG_SIZE`.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_client_fx(output: *mut Effect, capacity: i32, out_count: *mut i32, out_dropped: *mut u16) -> i32 {
    if crate::ffi_slice::is_bad(output, capacity) || out_count.is_null() || out_dropped.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let snap = s.snapshots.read();
            let n = snap.client_fx.rows.len();
            if n > capacity as usize {
                return SIM_WRONG_SIZE;
            }
            let out = unsafe { crate::ffi_slice::slice_mut(output, capacity as usize) };
            out.fill(Effect::default());
            out[..n].copy_from_slice(&snap.client_fx.rows);
            unsafe {
                *out_count = n as i32;
                *out_dropped = snap.client_fx.dropped;
            }
            SIM_OK
        })
    })
}

/// The sizes of the client-effect section (version 51): the row size, the row capacity and the header's byte count.
#[no_mangle]
pub extern "C" fn trs_sim_client_fx_layout(row: *mut i32, max: *mut i32, header: *mut i32) -> i32 {
    if row.is_null() || max.is_null() || header.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe {
        *row = std::mem::size_of::<Effect>() as i32;
        *max = snapshot::CLIENT_FX_MAX as i32;
        *header = snapshot::CLIENT_FX_HEADER_SIZE as i32;
    }
    SIM_OK
}

/// The sizes of the container section (version 49; header version 53): [`snapshot::ItemRow`], [`snapshot::ContainerScalars`], the row
/// capacity, the header ([`snapshot::ContainerHeader`], 43 bytes) and the shop's custom prices ([`snapshot::ShopCustomPrices`], 168 bytes).
#[no_mangle]
pub extern "C" fn trs_sim_container_layout(row: *mut i32, scalars: *mut i32, rows: *mut i32, header: *mut i32, custom: *mut i32) -> i32 {
    if row.is_null() || scalars.is_null() || rows.is_null() || header.is_null() || custom.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe {
        *row = std::mem::size_of::<snapshot::ItemRow>() as i32;
        *scalars = std::mem::size_of::<snapshot::ContainerScalars>() as i32;
        *rows = snapshot::CONTAINER_ROWS as i32;
        *header = std::mem::size_of::<snapshot::ContainerHeader>() as i32;
        *custom = std::mem::size_of::<snapshot::ShopCustomPrices>() as i32;
    }
    SIM_OK
}

#[no_mangle]
pub extern "C" fn trs_sim_snapshot_publish() -> i32 {
    guard(|| {
        with_sim(|s| s.snapshots.publish());
        SIM_OK
    })
}

/// The snapshot layout version (`snapshot::SNAP_VERSION`): the C# host checks it with the layout sizes at startup.
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_version() -> u32 {
    snapshot::SNAP_VERSION
}

/// Read the latest published snapshot: its world part and its entity rows. With too small a `capacity` nothing is
/// copied but `out_count` (the rows needed), and the result is [`SIM_WRONG_SIZE`].
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read(world: *mut WorldSnap, rows: *mut EntitySnap, capacity: i32, out_count: *mut i32) -> i32 {
    if world.is_null() || out_count.is_null() || crate::ffi_slice::is_bad(rows, capacity) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let snap = s.snapshots.read();
            unsafe {
                *out_count = snap.entities.len() as i32;
                *world = snap.world;
            }
            if snap.entities.len() > capacity as usize {
                return SIM_WRONG_SIZE;
            }
            let out = unsafe { crate::ffi_slice::slice_mut(rows, capacity as usize) };
            out[..snap.entities.len()].copy_from_slice(&snap.entities);
            SIM_OK
        })
    })
}

/// Read the trail side table of the latest published snapshot: the row count and the point count are always written;
/// the rows and points are copied only when both capacities fit, else the result is [`SIM_WRONG_SIZE`].
#[no_mangle]
pub extern "C" fn trs_sim_snapshot_read_trails(rows: *mut TrailRow, row_capacity: i32, points: *mut TrailPoint, point_capacity: i32, out_rows: *mut i32, out_points: *mut i32) -> i32 {
    if out_rows.is_null() || out_points.is_null() || crate::ffi_slice::is_bad(rows, row_capacity) || crate::ffi_slice::is_bad(points, point_capacity) {
        return SIM_BAD_ARGUMENT;
    }
    guard(|| {
        with_sim(|s| {
            let snap = s.snapshots.read();
            unsafe {
                *out_rows = snap.trail_rows.len() as i32;
                *out_points = snap.trail_points.len() as i32;
            }
            if snap.trail_rows.len() > row_capacity as usize || snap.trail_points.len() > point_capacity as usize {
                return SIM_WRONG_SIZE;
            }
            let out_r = unsafe { crate::ffi_slice::slice_mut(rows, row_capacity as usize) };
            out_r[..snap.trail_rows.len()].copy_from_slice(&snap.trail_rows);
            let out_p = unsafe { crate::ffi_slice::slice_mut(points, point_capacity as usize) };
            out_p[..snap.trail_points.len()].copy_from_slice(&snap.trail_points);
            SIM_OK
        })
    })
}

/// The sizes of the trail structs (version 4), for the host's layout self-check.
#[no_mangle]
pub extern "C" fn trs_sim_trail_layout(row: *mut i32, point: *mut i32) -> i32 {
    if row.is_null() || point.is_null() {
        return SIM_BAD_ARGUMENT;
    }
    unsafe {
        *row = std::mem::size_of::<TrailRow>() as i32;
        *point = std::mem::size_of::<TrailPoint>() as i32;
    }
    SIM_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_between_ticks_belong_to_the_next_one() {
        let mut s = Sim::new();
        s.begin_tick(1);
        s.end_tick();
        s.record_input(PlayerInput { player: 4, ..PlayerInput::default() });
        assert!(s.input.players.is_empty());
        s.begin_tick(2);
        s.record_input(PlayerInput { player: 5, ..PlayerInput::default() });
        assert_eq!(s.input.players.iter().map(|i| (i.player, i.tick)).collect::<Vec<_>>(), vec![(4, 2), (5, 2)]);
    }

    fn coin_row_args(k: i32) -> [i32; 8] {
        [k, 1, 72, 2, 0, 0, 0, 0]
    }

    #[test]
    fn a_client_kind_with_deferring_off_fills_the_section_and_not_the_host_queue() {
        let mut s = Sim::new();
        s.begin_tick(4);
        let queued = s.defer_client_fx(false, effect::FX_PLAYER, 3, crate::player::PLAYER_FX_COIN_STATE, coin_row_args(1));
        assert!(!queued, "deferring off: the host queue is not fed");
        assert_eq!(s.client_fx.len(), 1);
        assert_eq!(
            (s.client_fx[0].kind, s.client_fx[0].source, s.client_fx[0].entity, { s.client_fx[0].tick }),
            (crate::player::PLAYER_FX_COIN_STATE, effect::FX_PLAYER, 3, 4)
        );
        assert!(s.effects.is_empty(), "the host queue stays empty with SIM_EFFECTS off");
    }

    #[test]
    fn a_client_kind_with_deferring_on_is_queued_once_for_each_side() {
        let mut s = Sim::new();
        s.begin_tick(5);
        assert!(s.defer_client_fx(true, effect::FX_PLAYER, 3, crate::player::PLAYER_FX_COIN_STATE, coin_row_args(2)));
        assert_eq!(s.client_fx.len(), 1, "the section gets the row once");
        assert_eq!(s.effects.len(), 1, "the host queue gets the row once");
        let mut out = [Effect::default(); 1];
        assert_eq!(s.effects.drain_into(&mut out), 1);
        assert_eq!(s.client_fx[0], out[0], "the same row on both sides");
    }

    /// Plan 70 8d5e (decision 69): the glow row (kind 25) carries its floats into the section with SIM_EFFECTS off, and the
    /// host queue stays empty.
    #[test]
    fn a_glow_row_with_its_float_fills_the_section_with_deferring_off() {
        let mut s = Sim::new();
        s.begin_tick(9);
        let mut f = [0.0f32; 16];
        f[0] = 0.25;
        let queued = s.defer_client_row(false, effect::FX_PLAYER, 4, crate::player::PLAYER_FX_SET_GLOW, [7, 1, 0, 0, 0, 0, 0, 0], f);
        assert!(!queued);
        assert!(s.effects.is_empty(), "SIM_EFFECTS off: no host row");
        assert_eq!(s.client_fx.len(), 1);
        let row = s.client_fx[0];
        assert_eq!((row.kind, row.source, row.entity, { row.tick }), (crate::player::PLAYER_FX_SET_GLOW, effect::FX_PLAYER, 4, 9));
        let (ints, floats) = ({ row.ints }, { row.floats });
        assert_eq!(ints[..2], [7, 1]);
        assert_eq!(floats[0], 0.25);
    }

    #[test]
    fn a_non_client_kind_never_reaches_the_section() {
        let mut s = Sim::new();
        s.begin_tick(6);
        s.defer_client_fx(false, effect::FX_PLAYER, 3, 20, coin_row_args(3));
        assert!(s.client_fx.is_empty() && s.effects.is_empty());
        s.defer_client_fx(true, effect::FX_PLAYER, 3, 20, coin_row_args(3));
        assert!(s.client_fx.is_empty(), "kind 20 is not a client kind");
        assert_eq!(s.effects.len(), 1, "deferring still queues the host row");
    }

    #[test]
    fn client_rows_beyond_the_cap_are_dropped_and_counted_with_deferring_off() {
        let mut s = Sim::new();
        s.begin_tick(7);
        for k in 0..(snapshot::CLIENT_FX_MAX as i32 + 5) {
            s.defer_client_fx(false, effect::FX_PLAYER, 3, crate::player::PLAYER_FX_COIN_STATE, coin_row_args(k));
        }
        assert_eq!(s.client_fx.len(), snapshot::CLIENT_FX_MAX);
        assert_eq!(s.client_fx_dropped, 5);
        assert!(s.effects.is_empty());
        s.begin_tick(8);
        assert!(s.client_fx.is_empty() && s.client_fx_dropped == 0, "the section clears each tick");
    }

    #[test]
    fn a_tick_through_the_ffi() {
        // The FFI state is process-wide; this is the only test that drives it.
        assert_eq!(trs_sim_begin_tick(7), SIM_OK);
        let i = PlayerInput { player: 0, controls: input::IN_JUMP, ..PlayerInput::default() };
        assert_eq!(trs_sim_record_input(&i), SIM_OK);
        let (mut ni, mut ns) = (0, 0);
        trs_sim_input_counts(&mut ni, &mut ns);
        assert_eq!((ni, ns), (1, 0));
        let e = Effect { source: effect::FX_NPC, entity: 3, kind: 11, ..Effect::default() };
        assert_eq!(trs_sim_push_effect(&e), SIM_OK);
        let world = WorldSnap { time: 100.0, day_time: 1, time_for_visual_effects: 1234.0, global_time_wrapped_hourly: 7.5, ..WorldSnap::default() };
        assert_eq!(trs_sim_snapshot_world(&world), SIM_OK);
        let rows = [EntitySnap { kind: snapshot::SNAP_NPC, index: 3, ..EntitySnap::default() }; 2];
        assert_eq!(trs_sim_snapshot_push(rows.as_ptr(), 2), SIM_OK);
        let trail_rows = [TrailRow { kind: snapshot::SNAP_PROJECTILE, index: 3, type_: 34, len: 2 }];
        let points = [TrailPoint { x: 1.0, y: 2.0, rot: 0.5, dir: 1 }, TrailPoint { x: 3.0, y: 4.0, rot: 0.25, dir: -1 }];
        assert_eq!(trs_sim_snapshot_push_trails(trail_rows.as_ptr(), 1, points.as_ptr(), 2), SIM_OK);
        let players = [PlayerSnap { index: 0, arm_position: [5.0, 6.0], ..PlayerSnap::default() }, PlayerSnap { index: 7, flags: 3, ..PlayerSnap::default() }];
        assert_eq!(trs_sim_snapshot_push_players(players.as_ptr(), 2), SIM_OK);
        assert_eq!(trs_sim_snapshot_publish(), SIM_OK);

        let mut out = [Effect::default(); 4];
        let mut n = 0;
        assert_eq!(trs_sim_drain_effects(out.as_mut_ptr(), 4, &mut n), SIM_OK);
        assert_eq!((n, { out[0].tick }, { out[0].entity }), (1, 7, 3));

        let (mut w, mut got) = (WorldSnap::default(), 0);
        let mut buf = [EntitySnap::default(); 1];
        assert_eq!(trs_sim_snapshot_read(&mut w, buf.as_mut_ptr(), 1, &mut got), SIM_WRONG_SIZE);
        assert_eq!(got, 2);
        let mut buf = [EntitySnap::default(); 4];
        assert_eq!(trs_sim_snapshot_read(&mut w, buf.as_mut_ptr(), 4, &mut got), SIM_OK);
        assert_eq!(({ w.tick }, { w.time }, got, { buf[1].index }), (7, 100.0, 2, 3));
        assert_eq!(({ w.time_for_visual_effects }, { w.global_time_wrapped_hourly }), (1234.0, 7.5));

        let (mut nr, mut np) = (0, 0);
        let mut tbuf = [TrailRow::default(); 1];
        let mut pbuf = [TrailPoint::default(); 1];
        assert_eq!(trs_sim_snapshot_read_trails(tbuf.as_mut_ptr(), 1, pbuf.as_mut_ptr(), 1, &mut nr, &mut np), SIM_WRONG_SIZE);
        assert_eq!((nr, np), (1, 2));
        let mut tbuf = [TrailRow::default(); 1];
        let mut pbuf = [TrailPoint::default(); 2];
        assert_eq!(trs_sim_snapshot_read_trails(tbuf.as_mut_ptr(), 1, pbuf.as_mut_ptr(), 2, &mut nr, &mut np), SIM_OK);
        assert_eq!((tbuf[0].kind, { tbuf[0].index }, { tbuf[0].len }, { pbuf[1].rot }, pbuf[1].dir), (snapshot::SNAP_PROJECTILE, 3, 2, 0.25, -1));
        let (mut sz_row, mut sz_point) = (0, 0);
        assert_eq!(trs_sim_trail_layout(&mut sz_row, &mut sz_point), SIM_OK);
        assert_eq!((sz_row, sz_point), (13, 13));
        let mut pl = [PlayerSnap::default(); 1];
        let mut np2 = 0;
        assert_eq!(trs_sim_snapshot_read_players(pl.as_mut_ptr(), 1, &mut np2), SIM_WRONG_SIZE);
        assert_eq!(np2, 2);
        let mut pl = [PlayerSnap::default(); 2];
        assert_eq!(trs_sim_snapshot_read_players(pl.as_mut_ptr(), 2, &mut np2), SIM_OK);
        assert_eq!(pl.to_vec(), players.to_vec());
        let mut sz_player = 0;
        assert_eq!(trs_sim_player_layout(&mut sz_player), SIM_OK);
        assert_eq!(sz_player as usize, std::mem::size_of::<PlayerSnap>());
        assert_eq!(trs_sim_snapshot_version(), snapshot::SNAP_VERSION);
    }
}
