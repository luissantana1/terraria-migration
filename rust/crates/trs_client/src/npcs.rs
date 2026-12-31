//! NPC frames and drawing in the native client (plan 69, 7c part 3, part 1). Behind `TRS_NPCS=1`.
//!
//! The source is the NPC rows of the snapshot dump named by `TRS_SNAPSHOT_DUMP`: the native client has no live snapshot
//! yet, and a dump holds the latest tick only, so one tick is held (no sequence of ticks is available). The visual clocks
//! (`Main.timeForVisualEffects`, `Main.GlobalTimeWrappedHourly`) are held the same way: the dump's values, advanced by one
//! step per fixed tick that the layer counts (vanilla's per-update steps), see [`Npcs::visual_clocks`]. Each fixed tick
//! (60 a second, the effects' accumulator rule) advances the draw-time frame of every row whose type is in
//! [`PORTED_DRAW`] (generated, see `npc_ported_draw`) with `npc_frame::advance_fx`. The presentation state (`FrameState`) is kept per slot and reset when
//! the slot's type changes; a spawn that keeps the type cannot be seen in one held tick.
//!
//! Drawing: `npc_draw::generic_draw` at the interpolated position (`mix(prev, cur, alpha)`), the light at the NPC's centre
//! from the presented light map (white when unlit), the texture `Images/NPC_<type>` with its size from the loaded
//! texture. An NPC of another type, or one of a ported type that the draw does not cover (type 1 with the `ai[1]` cases
//! of `GetAlpha`), keeps the entity stand-in box ([`Npcs::stand_in_views`]).
//!
//! The effects of the frame (`FrameEffects`: dust, gore, the dust burst and the emotes) reach the presentation pools through
//! [`Effects::spawn_npc_effects`]. The `PickNPCEmote` bubbles of `ai[0]` 7/19 get their context from the snapshot
//! ([`Npcs::attach_emote_contexts`]). The emotes of `ai[0]` 3/4 and 16/17 are not made: those states are not handled by the
//! frame, so the layer keeps the frame and spawns nothing there (plan 69, 7c part 4).

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use terraria_rs::sim::snapshot::{trail_of, EntitySnap, TrailPoint, TrailRow, WorldSnap, SNAP_NPC, SNAP_STATUS_WET};
use trs_present::dust::DustWorld;
use trs_present::entity::EntityView;
use trs_present::interp;
use trs_present::npc_draw::{type_offsets, OffsetInput, deerclops_draw, faeling_draw, generic_draw, ghoul_glow_draw, glow_mask_of, mask_glow_draw, npc_add_height, DeerclopsState, FaelingState, NpcDraw};
use trs_present::emote::{EntityKind, EntityPose};
use trs_present::emote_pick::EmoteContext;
use trs_world::World;
use trs_present::cantalk;
use trs_present::npc_frame::{advance_fx, frame_rotation, turns_rotation, FrameEffects, FrameExtra, FrameInput, FrameState, Host, Neighbour, PickBubble, Talk};
use trs_present::npc_frame_count::frame_count;
use trs_present::town_extras;
use trs_present::npc_draw_boss::{MouseTextPulse, SlaveSlime, TileFrameSeed};
use trs_render::{Renderer, Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::content::Content;
use crate::npc_ported_draw::{is_ported, PORTED_DRAW};
use crate::effects::{zoomed, Effects};
use crate::entities::view_of;
use crate::emote_ctx::{self, center_of, nearest_player, WorldGeo};
use crate::native_world::NativeWorld;
use crate::world_view::WorldView;

/// Vanilla's tick rate (as the effects).
const TICKS_PER_SECOND: f64 = 60.0;
/// The most ticks one frame runs (as the effects).
const MAX_TICKS_PER_FRAME: u32 = 8;
/// The presentation stream's seed for the frame effects (fixed, so headless runs repeat; the effects use 1).
const SEED: i32 = 2;
/// The seed of the layer's draw-time `Main.rand` (the face copies' jitter of 325 and 327; fixed, so headless runs repeat).
const DRAW_SEED: i32 = 3;

/// The types with a ported draw path are `npc_ported_draw::PORTED_DRAW` (generated from the all-types sweep, plan 69 7c part
/// 5: `tools/gen-npc-ported-draw.py`); [`ported`] is the one dispatch point. Each enabled type has its draw and its frame
/// checked against vanilla by the sweep (`tools/npc-sweep-compare.py`). The frame of a type with no frame group is the
/// static frame (checked the same way). 668 (the Deerclops) and 677 (the Faeling) have their own draws
/// (`deerclops_draw`, `faeling_draw`); 668's frame is the simulation's (the snapshot's `frame`, from `frame_sim`), and 677
/// reads its trail from the dump's trail table (without that table the layer keeps its stand-in box).
///
/// Not drawn by the layer, and why (plan 69, 7c part 4 status): 120, 124, 140, 160 (trail, headgear, afterimage and glow-mask
/// draws not ported); 683 and 687 (the time-dependent GetAlpha).

/// The slimes whose body vanilla draws through the `RainbowTownSlime` pass (Main.cs 25777-25798): the shimmer slime and the town slime.
const RAINBOW_SLIMES: [i32; 2] = [676, 681];

/// Type 1's `GetAlpha` cases (NPC.cs 94730-94750) that return the colour as it is: not in the generic draw, so such a row
/// keeps the stand-in. 8 is listed without the `Main.getGoodWorld` test (the layer cannot read it): stand-in for 8 always.
const TYPE1_ALPHA_CASES: [i32; 7] = [364, 365, 366, 1104, 1105, 1106, 8];

/// One NPC row of the snapshot, as the layer reads it (copies of the packed fields).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    look: Option<Look>,
    pub snap: EntitySnap,
    pub index: usize,
    pub type_: i32,
    pub prev: [f32; 2],
    pub cur: [f32; 2],
    pub velocity: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub direction: i32,
    pub sprite_direction: i32,
    pub rotation: f32,
    pub scale: f32,
    pub alpha: i32,
    pub color: [u8; 4],
    pub gfx_offset_y: f32,
    pub hide: bool,
    pub ai: [f32; 4],
    pub ai_action: i32,
    pub local_ai3: f32,
}

/// `NPCID.FromNetId` for the negative net ids -1 to -65 (`NPCID.NetIdMap`, from the vanilla dump `netids.tsv`; index `-id - 1`). The snapshot's
/// NPC `type_` is the net id (a Green Slime is -3, type 1); the draw, frame and texture follow `npc.type`.
pub const NET_ID_TYPE: [i32; 65] = [
    81, 81, 1, 1, 1, 1, 1, 1, 1, 1, 6, 6, 31,
    31, 77, 42, 42, 176, 176, 176, 176, 173, 173, 183, 183, 3,
    3, 132, 132, 186, 186, 187, 187, 188, 188, 189, 189, 190, 191,
    192, 193, 194, 2, 200, 200, 21, 21, 201, 201, 202, 202, 203,
    203, 223, 223, 231, 231, 232, 232, 233, 233, 234, 234, 235, 235,
];

/// `NPCID.FromNetId(id)`: the type of a net id (the id itself when it is not negative or past the table).
pub fn type_of_net_id(id: i32) -> i32 {
    if id < 0 {
        NET_ID_TYPE.get((-id - 1) as usize).copied().unwrap_or(id)
    } else {
        id
    }
}

/// A mod's NPC that has its own picture: the number of the picture, its frames (0: as the one it is like has them) and whether it glows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    id: i32,
    frames: i32,
    frame_time: i32,
    glow: bool,
}
fn look_of(r: &EntitySnap) -> Option<Look> {
    use terraria_rs::item::modded;
    let id = modded::npc_of(r);
    // Vanilla's do not ask the list of the mods.
    let m = if id >= modded::VANILLA_NPCS { modded::npc(id) } else { None }?;
    Some(Look { id: if m.image.is_empty() { type_of_net_id(r.type_) } else { id }, frames: m.frames, frame_time: m.frame_time, glow: m.glow })
}

impl Row {
    /// The number its sheet is kept under.
    fn sheet(&self) -> i32 {
        self.look.map_or(self.type_, |l| l.id)
    }
    fn own_picture(&self) -> bool {
        self.sheet() != self.type_
    }
    /// The item a slime holds (`ai[1]`, `DrawNPC_SlimeItem`). A mod's creature that is like a slime holds none: its `ai[1]` is its own (often a clock).
    fn slime_item(&self) -> Option<i32> {
        (self.look.is_none() && matches!(self.type_, 1 | 59 | 147 | 184 | 537) && self.ai[1] > 0.0).then(|| self.ai[1] as i32)
    }

    pub fn of(r: &EntitySnap) -> Self {
        Self {
            look: look_of(r),
            snap: *r,
            index: r.index.max(0) as usize,
            type_: type_of_net_id(r.type_),
            prev: [r.prev_x, r.prev_y],
            cur: [r.x, r.y],
            velocity: [r.velocity_x, r.velocity_y],
            width: r.width,
            height: r.height,
            direction: i32::from(r.direction),
            sprite_direction: i32::from(r.sprite_direction),
            rotation: r.rotation,
            scale: r.scale,
            alpha: r.alpha,
            color: r.color,
            gfx_offset_y: r.gfx_offset_y,
            hide: r.hide != 0,
            ai: r.ai,
            ai_action: r.ai_action,
            local_ai3: r.local_ai[3],
        }
    }
}

impl Row {
    /// The NPC's `wet` (`SNAP_STATUS_WET`).
    fn wet(&self) -> bool {
        self.snap.status & SNAP_STATUS_WET != 0
    }

    /// `localAI[]` on entry to the tick's `FindFrame` (snapshot version 9): `local_ai_pre` when the call ran this tick
    /// (`SNAP_STATUS_FRAME_PRE`), else the row's `local_ai` (no call ran since those values were written).
    fn local_ai_pre(&self) -> [f32; 4] {
        if self.snap.status & terraria_rs::sim::snapshot::SNAP_STATUS_FRAME_PRE != 0 { self.snap.local_ai_pre } else { self.snap.local_ai }
    }
}

/// The emote counters of a row on entry to its `FindFrame` (the snapshot's `emote_pre[0]`, `[1]`: vanilla's ints, carried as
/// floats), and the neighbour's counters on that call (`emote_pre[2]`, `[3]`).
fn counters_of(r: &Row) -> [i32; 2] {
    [r.snap.emote_pre[0] as i32, r.snap.emote_pre[1] as i32]
}

/// The neighbour's emote counters on the row's `FindFrame` call (`emote_pre[2]`, `[3]`).
fn neighbour_counters_of(r: &Row) -> [i32; 2] {
    [r.snap.emote_pre[2] as i32, r.snap.emote_pre[3] as i32]
}

/// The places in the picture where vanilla draws NPCs (`CacheNPCDraws`, `DrawNPCs(behindTiles)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// `DrawCacheNPCsMoonMoon`: the Moon Lord with both hands and the head, before the walls.
    BeforeWalls,
    /// `DrawCacheNPCsBehindNonSolidTiles`: the Eternia crystal.
    BehindSoftTiles,
    BehindTiles,
    Usual,
    /// `DrawCacheNPCsOverPlayers`: the brain suckler on a head.
    OverPlayers,
}

/// Whether the layer's dispatch covers this row's type and state (see [`Npcs::drawn_by_layer`] for the rest).
pub fn ported(r: &Row) -> bool {
    // The Moon Lord came later (plan 80, V-2) than the sweep the list is made from.
    trs_present::npc_draw_moon::covers(r.type_) || is_ported(r.type_) && !(r.look.is_none() && r.type_ == 1 && r.ai[1].fract() == 0.0 && TYPE1_ALPHA_CASES.contains(&(r.ai[1] as i32)))
}

/// Effects of one tick of one NPC, placed where the frame group puts them: `center` is the NPC's centre at the tick, and
/// `index` the NPC's slot (an emote is anchored to it).
#[derive(Clone, Debug, PartialEq)]
pub struct PendingEffect {
    pub index: usize,
    pub center: [f32; 2],
    pub direction: i32,
    pub fx: FrameEffects,
    /// The `PickNPCEmote` context of this tick's `pick_bubble` (`ai[0]` 7/19), filled by
    /// [`Npcs::attach_emote_contexts`]; `None` when the tick has no such bubble.
    pub pick: Option<EmoteContext>,
    /// `Main.npc[ai[2]]`'s slot for the emote exchange (`ai[0]` 3/4/16/17), `None` for the other states.
    pub neighbour: Option<usize>,
    /// `oldPos[3] - position` (574/575's flame dust pairs), from the trail table; `None` without that trail point.
    pub old_delta: Option<[f32; 2]>,
    /// One `Dust.NewDust` of an NPC: a Skeletron Prime arm's or Skeletron hand's (`PrimeArm::dust`, once per tick; vanilla spawns
    /// it in the draw) or 23's (`FindFrame`).
    pub arm_dust: Option<NpcDust>,
}

/// `Dust.NewDust(at, size.0, size.1, kind, speed.X, speed.Y, alpha, default, scale)` with `noGravity`, then the dust's velocity
/// times `slow`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcDust {
    pub at: [f32; 2],
    pub size: (i32, i32),
    pub kind: i32,
    pub speed: [f32; 2],
    pub alpha: i32,
    pub scale: f32,
    pub slow: f32,
}

/// Counts of the layer: NPCs drawn, waiting for their texture, hidden, drawn as stand-ins, and effect spawns not made.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub drawn: u32,
    pub waiting: u32,
    pub hidden: u32,
    pub stand_in: u32,
    pub unwired: u32,
}

/// One slot's presentation state, with the type it belongs to (0 for an empty slot).
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    npc_type: i32,
    state: FrameState,
}

/// The NPC layer of the client.
/// The Eternia crystal's (548) screen-filter inputs, from its draw (plan 69, L4): vanilla's draw sets the win flash while
/// `ai[1] == 2` (`Main.cs` 24310-24320), and its AI turns the crystal's filters off at `ai[0] >= 600` (`NPC.cs` 41407-41409).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CrystalEvent {
    /// The win flash: `ai[0]` and the crystal's centre (world pixels, `NPC.Center`).
    Win { ai0: f32, center: [f32; 2] },
    /// The crystal has ended: `CrystalWin`, `CrystalDestructionVortex` and `CrystalDestructionColor` go off.
    Stop,
}

pub struct Npcs {
    rows: Vec<Row>,
    /// The rows are critters on anchors: what they show is in the row, nothing is animated here.
    as_given: bool,
    /// Drawn in full light, for a page of the interface.
    lit: bool,
    /// The Moon Lord's core opened its eye since the last [`Npcs::take_core_opened`]: where it is.
    core_opened: Option<[f32; 2]>,
    /// The crystal events of the last draw, taken by [`Npcs::take_crystal_events`] (the filter layer's input).
    crystal_events: std::cell::RefCell<Vec<CrystalEvent>>,
    /// The lunar pillars' filter inputs of the last draw: (filter key, shield strength, `ai[3]`), taken by
    /// [`Npcs::take_pillar_events`] (plan 69, L4 part 4: vanilla's draw sets `Filters.Scene[key]`).
    pillar_events: std::cell::RefCell<Vec<(&'static str, i32, f32)>>,
    /// The misc quads of the last draw (the pillars' force fields), taken by [`Npcs::take_misc`].
    misc: std::cell::RefCell<Vec<crate::projectiles::MiscOwned>>,
    /// `Images/Misc/Perlin` as a misc image, loaded by [`Npcs::prepare_misc`] (plan 69, L4 part 4).
    perlin: Option<(trs_render::MiscImageId, (i32, i32))>,
    /// The sheets of [`RAINBOW_SLIMES`] as misc images, loaded by [`Npcs::prepare_misc`].
    rainbow_sheets: [Option<(trs_render::MiscImageId, (i32, i32))>; 2],
    /// The trail side table of the dump (the NPCs whose draw reads `oldPos`), see [`trail_of`].
    trail_rows: Vec<TrailRow>,
    trail_points: Vec<TrailPoint>,
    slots: Vec<Slot>,
    rng: UnifiedRandom,
    accumulator: f64,
    ticks: u64,
    /// Every animation tick the layer ran, never reset (`ticks` restarts at each snapshot feed, and read alone it made the exit
    /// summary say `1 ticks` over thousands of frames).
    ticks_total: u64,
    /// Textures of the ported types that have loaded: the id and the size.
    tex: BTreeMap<i32, (TextureId, (i32, i32))>,
    /// The Deerclops' glow sheet (`Extra_245`), once loaded.
    glow: Option<(TextureId, (i32, i32))>,
    /// The ghouls' glow sheets (`GlowMask` 169-171 for types 525-527), once loaded.
    ghoul_glow: [Option<TextureId>; 3],
    /// The single glow masks of [`glow_mask_of`] (by type), once loaded.
    mask_glow: BTreeMap<i32, TextureId>,
    /// The other textures of the echo draws (`npc_draw_echo::textures_of`), by asset name, once loaded.
    named: BTreeMap<String, (TextureId, (i32, i32))>,
    /// The visual clocks of the held snapshot tick (`timeForVisualEffects`, `GlobalTimeWrappedHourly`), or `None` for a
    /// version 4 dump, which has none (the layer then counts its own ticks, as before).
    clock: Option<(f64, f32)>,
    /// The snapshot's world part and every row (all kinds) of the held tick: the inputs of the emote context
    /// ([`crate::emote_ctx`]). `None` and empty when the layer has no dump.
    snap_world: Option<WorldSnap>,
    snap_rows: Vec<EntitySnap>,
    /// The client's own `Main.mouseTextColor` pulse (Golem's head lights, 246 and 249), stepped once per tick from the layer's
    /// start as vanilla's update steps it; its phase is the client's (`VALIDATION_RULES.md`, the user's decision of 2026-12-08).
    mouse_text: MouseTextPulse,
    /// The layer's draw-time `Main.rand`: a presentation stream of its own, drawn by the draws that jitter (325, 327), as vanilla
    /// draws `Main.rand` there (`VALIDATION_RULES.md`, the 2026-12-08 row on `Main.rand` in `FindFrame` and the draw).
    draw_rand: std::cell::RefCell<UnifiedRandom>,
    /// The client's own `Main.TileFrameSeed`, stepped as `Main.DoDraw` steps it (696's copies; `VALIDATION_RULES.md`, the
    /// 2026-12-08 row on `TileFrameSeed`).
    tile_frame_seed: TileFrameSeed,
    /// Slots a mod draws itself.
    pub without: Vec<i32>,
    /// The counts of the current frame (reset by [`Npcs::prepare`]).
    pub frame: Counts,
    /// The counts of the run.
    pub total: Counts,
    log: bool,
}

impl Npcs {
    /// The layer when `TRS_NPCS=1`, else `None`. Its rows are the NPC rows of `TRS_SNAPSHOT_DUMP`.
    pub fn from_env() -> Option<Self> {
        if !crate::switches::layer_on("TRS_NPCS", &["1"]) {
            return None;
        }
        let snap = crate::entities::source_snapshot();
        let clock = snap.has_clocks.then(|| {
            let w = snap.world;
            (w.time_for_visual_effects, w.global_time_wrapped_hourly)
        });
        let rows: Vec<Row> = snap.entities.iter().filter(|r| r.kind == SNAP_NPC).map(Row::of).collect();
        let snap_world = snap.world;
        let snap_rows = snap.entities.clone();
        let ported_rows = rows.iter().filter(|r| ported(r)).count();
        eprintln!(
            "[client] NPCs on (TRS_NPCS=1): {} NPC rows, {} with a ported draw {:?}, {} trail rows",
            rows.len(),
            ported_rows,
            PORTED_DRAW,
            snap.trail_rows.len()
        );
        let mut n = Self::new(rows).with_trails(snap.trail_rows, snap.trail_points).with_clock(clock);
        n.snap_world = Some(snap_world);
        n.snap_rows = snap_rows;
        n.log = std::env::var("TRS_NPCS_LOG").ok().as_deref() == Some("1");
        Some(n)
    }

    /// One cell of a type's sheet, once loaded.
    pub fn frame_size(&self, net_id: i32) -> Option<[f32; 2]> {
        let t = type_of_net_id(net_id);
        self.tex.get(&t).map(|&(_, (w, h))| [w as f32, (h / frame_count(t).max(1)) as f32])
    }

    /// The visual clocks of the dump's tick (see [`Npcs::visual_clocks`]); `None` keeps the layer's own tick count.
    pub fn with_clock(mut self, clock: Option<(f64, f32)>) -> Self {
        self.clock = clock;
        self
    }

    /// The visual clocks at the layer's current tick, as vanilla holds them between ticks: `timeForVisualEffects` (one
    /// step per update, wrapped at 216000) and `GlobalTimeWrappedHourly` (the game time, 1/60 s per update, wrapped at
    /// 3600). The dump's values are the ones after the tick that made it; the layer's `ticks` steps past it, so the value
    /// is the dump's plus the steps counted since the layer started (the dump is held from that start). Between two
    /// ticks the value stays put, as vanilla's does, so a draw reads the value of the last tick boundary. With no dump
    /// clock, the layer's own tick count stands in (the pre-clock behaviour).
    pub fn visual_clocks(&self) -> (f64, f32) {
        let steps = self.ticks as f64;
        match self.clock {
            Some((tfve, gt)) => ((tfve + steps) % 216_000.0, ((f64::from(gt) + steps / TICKS_PER_SECOND) % 3600.0) as f32),
            None => (steps, ((steps / TICKS_PER_SECOND) % 3600.0) as f32),
        }
    }

    /// Fills [`PendingEffect::pick`] for the ticks with a `pick_bubble` (`ai[0]` 7/19): the context of `PickNPCEmote` from
    /// the held snapshot (the anchored NPC's row, `FindClosest`'s player among the non-dead player rows, the world flags
    /// and the NPC rows) and the loaded world's geometry (`world`). A pending bubble whose NPC row is not in the snapshot
    /// keeps `None`, and its emote is not made.
    pub fn attach_emote_contexts(&self, pending: &mut [PendingEffect], world: &World) {
        let geo = WorldGeo::of(world);
        let snap_world = self.snap_world.unwrap_or_default();
        let row_of = |i: usize| self.snap_rows.iter().find(|r| r.kind == SNAP_NPC && r.index == i as i32);
        for p in pending.iter_mut().filter(|p| p.fx.pick_bubble.is_some()) {
            let Some(pb) = p.fx.pick_bubble else { continue };
            // The bubble's NPC is this one, or the neighbour (`NewBubbleNPC(nPC, ..., this)`); the other anchor is the other NPC.
            let (own, other) = if pb.on_neighbour { (p.neighbour, Some(p.index)) } else { (Some(p.index), p.neighbour) };
            let Some(npc) = own.and_then(row_of) else { continue };
            let other_row = if pb.with_other { other.and_then(row_of) } else { None };
            let player = nearest_player(&self.snap_rows, center_of(npc)).unwrap_or_default();
            p.pick = Some(emote_ctx::context(&snap_world, &geo, npc, &player, other_row.map(|r| r.type_), &self.snap_rows));
        }
    }

    /// The trail table of the dump (rows and points, see `terraria_rs::sim::snapshot::trail_of`).
    pub fn with_trails(mut self, rows: Vec<TrailRow>, points: Vec<TrailPoint>) -> Self {
        self.trail_rows = rows;
        self.trail_points = points;
        self
    }

    /// Plan 72, 10a.1: the linked client's per-tick feed. Replaces the snapshot's inputs (the NPC rows, the trails, the
    /// clocks, the emote inputs) with `snap`'s and keeps the layer's textures and state. The clock is now the sim's, so the
    /// layer's own step count restarts at the feed.
    pub fn feed_snapshot(&mut self, snap: &terraria_rs::sim::snapshot::Snapshot) {
        self.rows = snap.entities.iter().filter(|r| r.kind == SNAP_NPC).map(Row::of).collect();
        self.trail_rows = snap.trail_rows.clone();
        self.trail_points = snap.trail_points.clone();
        self.clock = snap.has_clocks.then(|| (snap.world.time_for_visual_effects, snap.world.global_time_wrapped_hourly));
        self.snap_world = Some(snap.world);
        self.snap_rows = snap.entities.clone();
        self.ticks = 0;
    }

    /// For the critters on anchors (plan 80, V-5).
    pub fn for_pictures() -> Self {
        Self { lit: true, ..Self::for_critters() }
    }

    /// These rows are drawn next.
    pub fn show(&mut self, rows: Vec<Row>) {
        self.rows = rows;
    }

    pub fn for_critters() -> Self {
        Self { as_given: true, ..Self::new(Vec::new()) }
    }

    pub fn new(rows: Vec<Row>) -> Self {
        Self {
            rows,
            as_given: false,
            lit: false,
            crystal_events: std::cell::RefCell::new(Vec::new()),
            pillar_events: std::cell::RefCell::new(Vec::new()),
            misc: std::cell::RefCell::new(Vec::new()),
            perlin: None,
            rainbow_sheets: [None; 2],
            trail_rows: Vec::new(),
            trail_points: Vec::new(),
            slots: Vec::new(),
            rng: UnifiedRandom::new(SEED),
            accumulator: 0.0,
            ticks: 0,
            ticks_total: 0,
            tex: BTreeMap::new(),
            glow: None,
            ghoul_glow: [None; 3],
            mask_glow: BTreeMap::new(),
            named: BTreeMap::new(),
            clock: None,
            snap_world: None,
            snap_rows: Vec::new(),
            mouse_text: MouseTextPulse::default(),
            core_opened: None,
            draw_rand: std::cell::RefCell::new(UnifiedRandom::new(DRAW_SEED)),
            tile_frame_seed: TileFrameSeed::default(),
            without: vec![],
            frame: Counts::default(),
            total: Counts::default(),
            log: false,
        }
    }

    /// The ported NPC types of the rows whose texture has not loaded yet. A harness that draws a view waits for this to be 0
    /// as well: a type that is not drawn in the view is never counted in [`Counts::waiting`].
    pub fn textures_loading(&self) -> usize {
        let types: BTreeSet<i32> = self.rows.iter().filter(|r| ported(r)).flat_map(|r| [r.type_, r.sheet()]).collect();
        types.iter().filter(|t| !self.tex.contains_key(t)).count()
    }

    /// The number of NPC rows the layer holds (plan 72, 10a.2: the real-host check counts them against the snapshot).
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Whether the layer has NPC rows (its NPCs replace the entity stand-ins of the same rows).
    pub fn has_rows(&self) -> bool {
        !self.rows.is_empty()
    }

    /// Starts a frame: resolves the textures of the ported types (requested on first use; `Images/NPC_<type>`), and
    /// resets the frame's counts.
    pub fn prepare(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        self.frame = Counts::default();
        let mut types: BTreeSet<i32> = self.rows.iter().filter(|r| ported(r)).flat_map(|r| [r.type_, r.sheet()]).collect();
        // 594's draw reads its slave slime's sheet (`NPC_1`: the slime's frame for its held item).
        if types.contains(&594) {
            types.insert(1);
        }
        for t in types {
            if self.tex.contains_key(&t) {
                continue;
            }
            if let Some(id) = content.texture(&format!("Images/NPC_{t}"), renderer) {
                if let Some((w, h)) = size_of(id) {
                    self.tex.insert(t, (id, (w as i32, h as i32)));
                }
            }
        }
        for r in &self.rows {
            if let (true, Some((g, _))) = (ported(r), glow_mask_of(r.type_)) {
                if !self.mask_glow.contains_key(&r.type_) {
                    if let Some(id) = content.texture(&format!("Images/Glow_{g}"), renderer) {
                        self.mask_glow.insert(r.type_, id);
                    }
                }
            }
        }
        for r in &self.rows {
            if !ported(r) {
                continue;
            }
            let post: &[&str] = match r.type_ {
                134 => &["Images/Dest1"],
                135 => &["Images/Dest2"],
                136 => &["Images/Dest3"],
                125 => &["Images/Eye_Laser"],
                139 => &["Images/Probe"],
                82 => &["Images/Wraith_Eyes"],
                253 => &["Images/Reaper_Eyes"],
                355 => &["Images/Firefly"],
                358 => &["Images/LightningBug"],
                425 => &["Images/Extra_98"],
                402 => &["Images/NPC_403", "Images/NPC_404", "Images/Glow_133", "Images/Glow_134", "Images/Glow_135", "Images/Extra_98"],
                128..=130 => &["Images/Arm_Bone", "Images/Arm_Bone_2"],
                131 => &["Images/Arm_Bone", "Images/Arm_Bone_2", "Images/Bone_Laser"],
                127 => &["Images/Bone_Eyes"],
                120 => &["Images/Chaos"],
                416 => &["Images/Glow_156"],
                418 => &["Images/Extra_55"],
                419 => &["Images/Glow_154"],
                _ => &[],
            };
            let boss = trs_present::npc_draw_boss::textures_of(r.type_);
            let town = trs_present::npc_draw_boss::town_variant_textures(r.type_);
            for name in trs_present::npc_draw_echo::textures_of(r.type_).iter().chain(post).chain(trs_present::npc_draw::martian_textures(r.type_)).chain(boss).chain(town).chain(trs_present::npc_draw_moon::textures_of(r.type_)) {
                if !self.named.contains_key(*name) {
                    if let Some(id) = content.texture(name, renderer) {
                        if let Some((w, h)) = size_of(id) {
                            self.named.insert((*name).to_string(), (id, (w as i32, h as i32)));
                        }
                    }
                }
            }
        }
        // The item a slime holds (`ai[1]`, `DrawNPC_SlimeItem`): its sheet by name.
        for r in &self.rows {
            // A 594's slave slime (type 1 at `ai[0] == -999`) holds its item for the balloon's draw.
            let slave = r.type_ == 1 && r.ai[0] == -999.0;
            let Some(item) = r.slime_item().filter(|_| ported(r) || slave) else { continue };
            let name = format!("Images/Item_{item}");
            if !self.named.contains_key(&name) {
                if let Some(id) = content.texture(&name, renderer) {
                    if let Some((w, h)) = size_of(id) {
                        self.named.insert(name, (id, (w as i32, h as i32)));
                    }
                }
            }
        }
        // What townspeople wear, hold and show (V-11).
        let hard = self.flag(terraria_rs::sim::snapshot::SNAP_EVENT_HARD_MODE);
        let party = self.flag(terraria_rs::sim::snapshot::SNAP_EVENT_PARTY_IS_UP);
        let mut wanted: BTreeSet<String> = BTreeSet::new();
        for r in self.rows.iter().filter(|r| town_extras::town_sheet(r.type_, 0, 0).is_some()) {
            wanted.extend(town_extras::town_sheet(r.type_, r.snap.alt_texture, r.snap.town_variant));
            if party {
                wanted.insert(town_extras::HATS.to_string());
            }
            wanted.extend(town_extras::held_sheets(r.type_, r.ai, r.snap.town_variant, hard));
            if r.ai[0] == 23.0 && r.ai[2] > 0.0 {
                wanted.insert(format!("Images/Item_{}", r.ai[2] as i32));
            }
        }
        for name in wanted {
            if !self.named.contains_key(&name) {
                if let Some((id, (w, h))) = content.texture(&name, renderer).and_then(|id| Some((id, size_of(id)?))) {
                    self.named.insert(name, (id, (w as i32, h as i32)));
                }
            }
        }
        for (i, slot) in self.ghoul_glow.iter_mut().enumerate() {
            if slot.is_none() && self.rows.iter().any(|r| r.type_ == 525 + i as i32) {
                *slot = content.texture(&format!("Images/Glow_{}", 169 + i), renderer);
            }
        }
        if self.glow.is_none() && self.rows.iter().any(|r| r.type_ == 668) {
            if let Some(id) = content.texture("Images/Extra_245", renderer) {
                if let Some((w, h)) = size_of(id) {
                    self.glow = Some((id, (w as i32, h as i32)));
                }
            }
        }
    }

    fn flag(&self, bit: u64) -> bool {
        self.snap_world.is_some_and(|w| w.event_flags & bit != 0)
    }

    /// Whether the layer draws this row: its type is ported, and a 677 has its trail in the dump.
    fn drawn_by_layer(&self, r: &Row) -> bool {
        ported(r) && (r.type_ != 677 || trail_of(&self.trail_rows, &self.trail_points, r.index as i32).is_some())
    }

    /// Advances the draw-time frames for the ticks due for `elapsed`. Returns the effects those ticks made, for the caller
    /// to spawn (see [`Effects::spawn_npc_effects`]). A type whose texture has not loaded does not advance (vanilla's
    /// `FindFrame` returns first while the sheet is not loaded).
    pub fn advance(&mut self, elapsed: Duration) -> Vec<PendingEffect> {
        self.accumulator += elapsed.as_secs_f64();
        let due = ((self.accumulator * TICKS_PER_SECOND).floor() as u32).min(MAX_TICKS_PER_FRAME);
        self.accumulator -= f64::from(due) / TICKS_PER_SECOND;
        if self.accumulator > 1.0 {
            self.accumulator = 0.0;
        }
        let mut out = Vec::new();
        for _ in 0..due {
            self.ticks += 1;
            self.ticks_total += 1;
            self.mouse_text.update();
            for r in self.rows.iter().filter(|r| ported(r)) {
                if self.slots.len() <= r.index {
                    self.slots.resize(r.index + 1, Slot::default());
                }
                if self.slots.len() <= r.index {
                    self.slots.resize(r.index + 1, Slot::default());
                }
                // The emote counters are the snapshot's pre-call values (`emote_pre`: the ones vanilla's `FindFrame` read on
                // entry, before its own increments): read here, never written by the presentation.
                let talk_state = matches!(r.ai[0], 3.0 | 4.0 | 16.0 | 17.0);
                let nb_index = if talk_state { Some(r.ai[2] as usize) } else { None };
                let nb_row = nb_index.and_then(|i| self.rows.iter().find(|x| x.index == i));
                let talk = Talk {
                    can_talk: cantalk::can_talk(r.type_, r.snap.ai_style, r.velocity[1]),
                    local_ai: counters_of(r),
                    neighbour: nb_row.map(|x| Neighbour {
                        npc_type: x.type_,
                        can_talk: cantalk::can_talk(x.type_, x.snap.ai_style, x.velocity[1]),
                        local_ai: neighbour_counters_of(r),
                    }),
                };
                // 416 (the vortexian's crystal) reads the frame of `Main.npc[ai[0]]` (415) from its slot, as vanilla's `FindFrame` does.
                let host = if r.type_ == 416 { self.host_of(r.ai[0]) } else { None };
                let slot = &mut self.slots[r.index];
                if slot.npc_type != r.type_ {
                    *slot = Slot { npc_type: r.type_, state: FrameState { sprite_direction: r.sprite_direction, rotation: r.rotation, ..FrameState::default() } };
                }
                if trs_present::npc_draw_moon::covers(r.type_) {
                    if Self::moon_frame(r, &mut slot.state, &mut self.rng) {
                        self.core_opened = Some(r.cur);
                    }
                    continue;
                }
                let input = FrameInput {
                    npc_type: r.type_,
                    ai_action: r.ai_action,
                    velocity: r.velocity,
                    direction: r.direction,
                    ai2: r.ai[2],
                    ai0: r.ai[0],
                    ai1: r.ai[1],
                    texture_loaded: self.tex.contains_key(&r.type_),
                    talk,
                    host,
                    ai3: r.ai[3],
                    local_ai0: r.snap.local_ai[0],
                    local_ai2: r.snap.local_ai[2],
                    local_ai3: r.local_ai3,
                    wet: r.wet(),
                    extra: FrameExtra {
                        local_ai_pre: r.local_ai_pre(),
                        life: r.snap.life,
                        life_max: r.snap.life_max,
                        wind: self.snap_world.map_or(0.0, |w| w.wind_speed),
                        no_gravity: r.snap.status & terraria_rs::sim::snapshot::SNAP_STATUS_NO_GRAVITY != 0,
                        mech_queen_up: self.snap_world.is_some_and(|w| w.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_MECH_QUEEN_UP != 0),
                    },
                };
                let mut fx = FrameEffects::default();
                advance_fx(&input, &mut slot.state, &mut self.rng, &mut fx);
                // The snapshot-data singles' dust (60, 150, 151, 589, 634): placed here at the row's position and size, so the
                // effects layer gets an absolute position (`offset`) and size.
                if let Some(d) = fx.npc_dust.as_mut() {
                    d.offset = [r.cur[0] + d.offset[0], r.cur[1] + d.offset[1]];
                    d.size = Some(d.size.unwrap_or((r.width, r.height)));
                }
                if fx != FrameEffects::default() {
                    let center = [r.cur[0] + r.width as f32 / 2.0, r.cur[1] + r.height as f32 / 2.0];
                    let old_delta = fx.flame.and_then(|_| trail_of(&self.trail_rows, &self.trail_points, r.index as i32)).and_then(|t| t.get(3)).map(|p| [p.x - r.cur[0], p.y - r.cur[1]]);
                    // 23's dust (NPC.cs 74955-74961) at `position - velocity` with the tick's velocity.
                    let arm_dust = fx.meteor_dust.then(|| NpcDust {
                        at: [r.cur[0] - r.velocity[0], r.cur[1] - r.velocity[1]],
                        size: (r.width, r.height),
                        kind: 6,
                        speed: [r.velocity[0] * 0.2, r.velocity[1] * 0.2],
                        alpha: 100,
                        scale: 2.0,
                        slow: 0.3,
                    });
                    out.push(PendingEffect { index: r.index, center, direction: r.direction, fx, pick: None, neighbour: nb_row.map(|x| x.index), old_delta, arm_dust });
                }
                // A Prime arm's or Skeletron hand's dust: vanilla spawns it in the draw (once a frame at 60 fps); here once a tick, from
                // the tick's positions (Prime: kind 6, scale 2.5; the hand, 36: kind 5, scale 2).
                if (128..=131).contains(&r.type_) || r.type_ == 36 {
                    let head = (r.ai[1] >= 0.0).then(|| r.ai[1] as usize).and_then(|i| self.rows.iter().find(|x| x.index == i));
                    if let Some(h) = head {
                        let arm = trs_present::npc_draw::prime_arm(r.cur, r.width, r.ai[0], h.cur, (h.width, h.height));
                        let center = [r.cur[0] + r.width as f32 / 2.0, r.cur[1] + r.height as f32 / 2.0];
                        let (kind, scale) = if r.type_ == 36 { (5, 2.0) } else { (6, 2.5) };
                        let dust = NpcDust { at: arm.dust.0, size: (30, 10), kind, speed: arm.dust.1, alpha: 0, scale, slow: 1.0 };
                        out.push(PendingEffect { index: r.index, center, direction: r.direction, fx: FrameEffects::default(), pick: None, neighbour: None, old_delta: None, arm_dust: Some(dust) });
                    }
                }
            }
        }
        out
    }

    /// `Main.npc[ai[0]]` for the vortexian's crystal (416): the row at that index and its slot's draw-time frame. `None` when no
    /// row has that index (vanilla's `Main.npc[..].active`).
    fn host_of(&self, ai0: f32) -> Option<Host> {
        if ai0 < 0.0 || ai0.fract() != 0.0 {
            return None;
        }
        let idx = ai0 as usize;
        let row = self.rows.iter().find(|x| x.index == idx)?;
        let frame = self.slots.get(idx).map_or(0, |s| if s.npc_type == row.type_ { s.state.frame } else { 0 });
        Some(Host { npc_type: row.type_, texture_loaded: self.tex.contains_key(&row.type_), frame })
    }

    /// Records the effect spawns of this frame that were not made (counted by [`unwired_without_effects`] when the
    /// effects layer is off).
    pub fn note_unwired(&mut self, n: u32) {
        self.frame.unwired += n;
        self.total.unwired += n;
    }

    /// The pose of the NPC in slot `index` at the frame's interpolation `alpha`: the anchor of its emote bubbles.
    pub fn pose(&self, kind: EntityKind, index: usize, alpha: f32) -> Option<EntityPose> {
        if kind != EntityKind::Npc {
            return None;
        }
        let r = self.rows.iter().find(|r| r.index == index)?;
        let p = interp::position(r.prev, r.cur, alpha);
        // Entity.Top: the position's x plus half the width; VisualPosition is the position.
        Some(EntityPose { top_x: p[0] + r.width as f32 / 2.0, visual_y: p[1], direction: r.direction, width: r.width })
    }

    /// Appends the NPCs of the ported types (in row order) to `out`, at the frame's interpolation `alpha` (0 = the previous
    /// tick, 1 = the current one), in the view's zoom. Call after the world's draw.
    /// The closest active NPC of each type in `types` to `center` (vanilla's `SceneMetrics.ClosestNPCPosition`: the NPC's centre;
    /// the first one on a tie; `[0, 0]` when none). The held snapshot's rows (plan 69, L4 part 3: the filters' tower and Moon Lord
    /// inputs, `SceneState.cs` 105-109).
    pub fn closest_npc_centres(&self, types: &[i32], center: [f32; 2]) -> Vec<[f32; 2]> {
        types
            .iter()
            .map(|&t| {
                let mut best: Option<([f32; 2], f32)> = None;
                for r in self.snap_rows.iter().filter(|r| r.kind == terraria_rs::sim::snapshot::SNAP_NPC && r.type_ == t) {
                    let c = [r.x + r.width as f32 / 2f32, r.y + r.height as f32 / 2f32];
                    let d = (c[0] - center[0]).powi(2) + (c[1] - center[1]).powi(2);
                    if best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((c, d));
                    }
                }
                best.map_or([0f32, 0f32], |(c, _)| c)
            })
            .collect()
    }

    /// The crystal events of the last [`Npcs::draw`], taken (see [`CrystalEvent`]).
    pub fn take_crystal_events(&mut self) -> Vec<CrystalEvent> {
        std::mem::take(&mut *self.crystal_events.borrow_mut())
    }

    /// The lunar pillars' filter inputs of the last [`Npcs::draw`], taken (see the field).
    pub fn take_pillar_events(&mut self) -> Vec<(&'static str, i32, f32)> {
        std::mem::take(&mut *self.pillar_events.borrow_mut())
    }

    /// The pillars' misc quads of the last [`Npcs::draw`] (the force fields), taken: each is drawn among the sprites by its
    /// `after_sprites`.
    pub fn take_misc(&mut self) -> Vec<crate::projectiles::MiscOwned> {
        std::mem::take(&mut *self.misc.borrow_mut())
    }

    /// Loads `Images/Misc/Perlin` as a misc image (the lunar pillars' force field) once a pillar is on the frame's rows.
    pub fn prepare_misc(&mut self, content: &mut Content, renderer: &mut dyn Renderer) {
        if self.perlin.is_none() && self.rows.iter().any(|r| matches!(r.type_, 422 | 493 | 507 | 517)) {
            self.perlin = content.misc_image(trs_present::npc_draw_boss::PERLIN, renderer);
        }
        // The rainbow slimes' sheets as misc images, for their body's shader pass.
        for (k, t) in RAINBOW_SLIMES.into_iter().enumerate() {
            if self.rainbow_sheets[k].is_none() && self.rows.iter().any(|r| r.type_ == t) {
                self.rainbow_sheets[k] = content.misc_image(&format!("Images/NPC_{t}"), renderer);
            }
        }
    }

    /// The shield state of the lunar pillars from the held snapshot's world row (version 38): the four strengths and
    /// `ShieldStrengthTowerMax` (Moon Lord's bit, `SNAP_EVENT_DOWNED_MOONLORD`). The default (no world) draws no force field.
    fn pillar_shields(&self) -> trs_present::npc_draw_boss::PillarShields {
        self.snap_world.map_or_else(trs_present::npc_draw_boss::PillarShields::default, |w| trs_present::npc_draw_boss::PillarShields {
            solar: w.shield_strength_tower_solar as i32,
            vortex: w.shield_strength_tower_vortex as i32,
            nebula: w.shield_strength_tower_nebula as i32,
            stardust: w.shield_strength_tower_stardust as i32,
            max: trs_present::npc_draw_boss::PillarShields::max_for(w.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_DOWNED_MOONLORD != 0),
        })
    }

    pub fn draw(&mut self, v: &WorldView, px: (u32, u32), alpha: f32, looks: Option<&crate::looks::Looks>, part: Part, out: &mut Vec<Sprite>) {
        let (cam, _, _) = Effects::screen(v, px);
        if part == Part::BeforeWalls {
            // The start of vanilla's `DoDraw`: `TileFrameSeed` steps on every fifth frame.
            self.tile_frame_seed.on_draw();
        }
        let mut order = self.order(looks, part);
        order.retain(|i| !self.without.contains(&(self.rows[*i].index as i32)));
        let filter = self.moon_filter(v.camera);
        let nw = v.env.light.clone().filter(|_| !self.lit).map(|light| NativeWorld::new(&v.world, light));
        let mut frame = Counts::default();
        // The visual clocks of this tick (see `visual_clocks`): the Faeling's hue and the Deerclops' glow.
        let (time_for_visual_effects, global_time) = self.visual_clocks();
        // `NPC.golemBoss`: Golem's body sets it to its slot in every update (`AI_045_Golem`), so it is the last active 245 updated,
        // the highest slot; -1 with none (Main.cs 18364).
        let golem_boss = self.rows.iter().filter(|x| x.type_ == 245).map(|x| x.index as i32).max().unwrap_or(-1);
        for r in order.into_iter().map(|i| &self.rows[i]) {
            let Some(&(tex, (tw, th))) = self.tex.get(&r.sheet()) else {
                frame.waiting += 1;
                continue;
            };
            if r.type_ == 668 && self.glow.is_none() {
                frame.waiting += 1;
                continue;
            }
            if glow_mask_of(r.type_).is_some() && !self.mask_glow.contains_key(&r.type_) {
                frame.waiting += 1;
                continue;
            }
            if (525..=527).contains(&r.type_) && self.ghoul_glow[(r.type_ - 525) as usize].is_none() {
                frame.waiting += 1;
                continue;
            }
            let cycles = r.look.filter(|l| l.frames > 0);
            let frames = cycles.map_or(frame_count(r.type_), |l| l.frames).max(1);
            let frame_h = th / frames;
            let given = self.as_given.then(|| FrameState { frame: r.snap.frame, sprite_direction: r.sprite_direction, rotation: r.rotation, ..FrameState::default() });
            let state = given.unwrap_or_else(|| self.slots.get(r.index).map_or(FrameState::default(), |s| s.state));
            // `frame.Y` as vanilla's draw reads it: the index times the cell height, or the raw cell index of the DD2 sheet
            // types (564/565 from the frame layer, 576/577 from the simulation's `frame_sim`, as the Deerclops).
            let frame_y = match r.type_ {
                564 | 565 | 594 | 696 => state.frame,
                576 | 577 => r.snap.frame,
                396 => state.frame,
                _ => state.frame * frame_h,
            };
            // Without a time of its own the simulation says which: the mod's code, or vanilla's for the one it is like.
            let frame_y = cycles.map_or(frame_y, |l| if l.frame_time > 0 { (self.ticks_total / l.frame_time as u64 % frames as u64) as i32 * frame_h } else { r.snap.frame.rem_euclid(frames) * frame_h });
            // A mod's sheet with columns: its code says which one, and the width of one below zero.
            let column = r.look.filter(|l| l.frames > 0 && l.frame_time == 0 && r.snap.frame_width < 0 && (0..tw).contains(&{ r.snap.frame_x }));
            let (frame_x, frame_w) = column.map_or((0, tw), |_| (r.snap.frame_x, (-r.snap.frame_width).min(tw - r.snap.frame_x)));
            let position = interp::position(r.prev, r.cur, alpha);
            let centre = [position[0] + r.width as f32 / 2.0, position[1] + r.height as f32 / 2.0];
            let light = match &nw {
                Some(nw) => {
                    let c = DustWorld::light_color(nw, (centre[0] / 16.0).floor() as i32, (centre[1] / 16.0).floor() as i32);
                    [c.r, c.g, c.b, c.a]
                }
                None => [255, 255, 255, 255],
            };
            let light = if r.look.is_some_and(|l| l.glow) { [255; 4] } else { light };
            // vanilla's per-type offset switch (Main.cs 23237-23370), on the row's state and the frame the layer draws.
            let offsets = type_offsets(
                &OffsetInput { npc_type: r.type_, ai2: r.ai[2], ai3: r.ai[3], local_ai0: r.snap.local_ai[0], frame_y, direction: r.direction, wet: r.wet() },
                npc_add_height(r.type_, r.scale, false, false),
                r.scale,
            );
            let n = NpcDraw {
                dummy: self.lit,
                npc_type: r.type_,
                position,
                width: r.width,
                height: r.height,
                scale: r.scale,
                // 574/575 turn their rotation in the frame layer (`AngleTowards`); the rest is `frame_rotation`'s.
                rotation: if turns_rotation(r.type_) || self.as_given { state.rotation } else { frame_rotation(r.type_, r.ai, r.velocity, r.rotation, r.wet()) },
                // The flyers' facing is the frame layer's (their velocity rule, plan 69 7c part 5); the rest is the snapshot's.
                // 594's `FindFrame` faces it right (`spriteDirection = 1`) at draw time.
                sprite_direction: if trs_present::npc_frame::flyer_turns(r.type_) || r.type_ == 594 { state.sprite_direction } else { r.sprite_direction },
                gfx_offset_y: r.gfx_offset_y,
                alpha: r.alpha,
                color: r.color,
                frame: [frame_x, frame_y, frame_w, frame_h],
                light,
                shimmer: 0.0,
                num45: offsets[0],
                num46: offsets[1],
                num47: offsets[2],
                screen: [cam.x, cam.y],
                ai0: r.ai[0],
                // The color of a slime by the item it holds is not for a mod's (`slime_item`).
                ai1: if r.look.is_some() && matches!(r.type_, 1 | 147 | 184) { 0.0 } else { r.ai[1] },
                ai3: r.ai[3],
                visual_time: time_for_visual_effects,
                wet: r.wet(),
                ai2: r.ai[2],
                local_ai: r.snap.local_ai,
                velocity: r.velocity,
                global_time,
            };
            let mut local = Vec::new();
            match r.type_ {
                // A mod's with frames of its own: nothing of the other's drawing fits it.
                // It is placed as vanilla
                // places what has no rule of its own (kind 0): in its middle, on its feet.
                _ if cycles.is_some() => generic_draw(&NpcDraw { npc_type: 0, num45: 0.0, num46: 0.0, num47: 0.0, ..n }, tex, (frame_w, frame_h * frame_count(0).max(1)), &mut local),
                // The Deerclops: its frame is the snapshot's (`frame_sim` keeps it), and its glow sheet is `Extra_245`.
                668 => {
                    let st = DeerclopsState { frame_index: r.snap.frame, ai0: r.ai[0], ai1: r.ai[1], local_ai3: r.local_ai3, global_time };
                    let glow = self.glow.map_or(tex, |g| g.0);
                    deerclops_draw(&n, &st, tex, (tw, th), glow, &mut local);
                }
                // The Faeling: its cell row is the layer's frame, and its trail is the dump's trail table.
                677 => {
                    let trail = trail_of(&self.trail_rows, &self.trail_points, r.index as i32).unwrap_or(&[]).iter().map(|p| [p.x, p.y]).collect();
                    let st = FaelingState { who_am_i: r.index as i32, frame_index: state.frame, time: time_for_visual_effects, trail };
                    faeling_draw(&n, &st, tex, (tw, th), &mut local);
                }
                // The corruption, crimson and hallow ghouls: the body and their glow mask (`GlowMask[169 + type - 525]`).
                525..=527 => {
                    generic_draw(&n, tex, (tw, th), &mut local);
                    if let Some(glow) = self.ghoul_glow[(r.type_ - 525) as usize] {
                        ghoul_glow_draw(&n, glow, (tw, th), &mut local);
                    }
                }
                // The echo block (Main.cs 23415-23808): the DD2 ground troops (plan 69, 7c part 5).
                t if trs_present::npc_draw_echo::covers(t) => {
                    let named = &self.named;
                    let trail: Vec<[f32; 2]> = trail_of(&self.trail_rows, &self.trail_points, r.index as i32).unwrap_or(&[]).iter().map(|p| [p.x, p.y]).collect();
                    trs_present::npc_draw_echo::echo_draw(&n, tex, (tw, th), n.light, &trail, &|name: &str| named.get(name).copied(), &mut local);
                }
                t if trs_present::npc_draw_moon::covers(t) => {
                    let named = &self.named;
                    let middle = |h: &Row| {
                        let p = interp::position(h.prev, h.cur, alpha);
                        [p[0] + h.width as f32 / 2.0, p[1] + h.height as f32 / 2.0]
                    };
                    let hand = |k: f32| self.rows.iter().find(|x| x.type_ == 397 && x.ai[2] == k && x.ai[3] == r.index as f32).map(middle);
                    let core = self.rows.iter().find(|x| x.index as f32 == r.ai[3]).map_or([0.0; 2], middle);
                    let parts = trs_present::npc_draw_moon::Parts { hands: [hand(0.0), hand(1.0)], core, filter };
                    trs_present::npc_draw_moon::moon_draw(&n, (tex, (tw, th)), &parts, &|name: &str| named.get(name).copied(), &mut local);
                }
                // The bosses and singles with own draws (`npc_draw_boss`): `Main.npc[i]` is the row at that slot (a blank NPC for
                // none), the light the native light at each tile, the trail the snapshot's trail table.
                t if trs_present::npc_draw_boss::covers(t) => {
                    let points = trail_of(&self.trail_rows, &self.trail_points, r.index as i32).unwrap_or(&[]);
                    let trail: Vec<[f32; 2]> = points.iter().map(|p| [p.x, p.y]).collect();
                    let rots: Vec<f32> = points.iter().map(|p| p.rot).collect();
                    let named = &self.named;
                    let rows = &self.rows;
                    let slots = &self.slots;
                    let sheets = &self.tex;
                    let light_at = |x: i32, y: i32| match &nw {
                        Some(nw) => {
                            let c = DustWorld::light_color(nw, x, y);
                            [c.r, c.g, c.b, c.a]
                        }
                        None => [255, 255, 255, 255],
                    };
                    let npc = |i: i32| {
                        usize::try_from(i)
                            .ok()
                            .and_then(|i| rows.iter().find(|x| x.index == i))
                            .map_or(trs_present::npc_draw_boss::OtherNpc::default(), |h| trs_present::npc_draw_boss::OtherNpc {
                                position: interp::position(h.prev, h.cur, alpha),
                                width: h.width,
                                height: h.height,
                                type_: h.type_,
                                active: true,
                                // Its draw-time frame (the layer's slot), in pixels of its sheet (0 while the sheet is not loaded).
                                frame_y: match (slots.get(h.index), sheets.get(&h.type_)) {
                                    (Some(sl), Some(&(_, (_, oh)))) if sl.npc_type == h.type_ => sl.state.frame * (oh / frame_count(h.type_).max(1)),
                                    _ => 0,
                                },
                            })
                    };
                    // 594's slave slime (`AI_113_WindyBalloon_GetSlaveNPC`): the row at slot `(int)ai[3]` (0-199) when it is a type
                    // 1 at `ai[0] == -999`, drawn with its frame-layer frame, its own alpha and colour, and its held item.
                    let slave = (r.type_ == 594)
                        .then(|| r.ai[3] as i32)
                        .filter(|i| (0..200).contains(i))
                        .and_then(|i| rows.iter().find(|x| x.index == i as usize && x.type_ == 1 && x.ai[0] == -999.0))
                        .map(|h| {
                            let tex1 = sheets.get(&1).map_or((0, 0), |&(_, size)| size);
                            let fh = tex1.1 / frame_count(1).max(1);
                            let fy = slots.get(h.index).filter(|sl| sl.npc_type == 1).map_or(0, |sl| sl.state.frame * fh);
                            let item = h
                                .slime_item()
                                .and_then(|item| named.get(&format!("Images/Item_{item}")).map(|&(id, size)| (id, trs_present::npc_draw::item_draw_frame(item, size, self.ticks))));
                            SlaveSlime {
                                draw: NpcDraw {
                                    dummy: false,
                                    npc_type: 1,
                                    position: interp::position(h.prev, h.cur, alpha),
                                    width: h.width,
                                    height: h.height,
                                    scale: h.scale,
                                    rotation: h.rotation,
                                    sprite_direction: h.sprite_direction,
                                    gfx_offset_y: h.gfx_offset_y,
                                    alpha: h.alpha,
                                    color: h.color,
                                    frame: [0, fy, tex1.0, fh],
                                    light: n.light,
                                    shimmer: 0.0,
                                    num45: 0.0,
                                    num46: 0.0,
                                    num47: 0.0,
                                    screen: [cam.x, cam.y],
                                    ai0: h.ai[0],
                                    ai1: h.ai[1],
                                    ai3: h.ai[3],
                                    visual_time: time_for_visual_effects,
                                    wet: h.wet(),
                                    ai2: h.ai[2],
                                    local_ai: h.snap.local_ai,
                                    velocity: h.velocity,
                                    global_time,
                                },
                                tex_size: tex1,
                                item,
                                direction: h.direction,
                            }
                        });
                    let ctx = trs_present::npc_draw_boss::BossCtx {
                        trail: &trail,
                        rots: &rots,
                        named: &|name: &str| named.get(name).copied(),
                        light_at: &light_at,
                        npc: &npc,
                        direction: r.direction,
                        life: (r.snap.life, r.snap.life_max),
                        expert: self.snap_world.is_some_and(|w| w.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_EXPERT != 0),
                        golem_boss,
                        mouse_text_color: self.mouse_text.color,
                        good_world: self.snap_world.is_some_and(|w| w.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_GET_GOOD_WORLD != 0),
                        frame_counter: state.frame_counter,
                        rand: &self.draw_rand,
                        tile_frame_seed: self.tile_frame_seed.seed,
                        slave: slave.as_ref(),
                        // 548's flare squash: the snapshot row's `dontTakeDamageFromHostiles` (snapshot v38, plan 69 L4 part 2).
                        dont_take_damage_from_hostiles: r.snap.dont_take_damage_from_hostiles != 0,
                        // `NPC.ShouldEmpressBeEnraged()`: `Main.dayTime` outside the remix rule (the remix NPC scan is not fed).
                        empress_enraged: self.snap_world.is_some_and(|w| w.day_time != 0),
                        pillar_shields: self.pillar_shields(),
                    };
                    trs_present::npc_draw_boss::boss_draw(&n, tex, (tw, th), &ctx, &mut local);
                    // Plan 69, L4 part 4: the pillar's filter intensity and progress (vanilla's `Filters.Scene[key]` in the draw).
                    if matches!(r.type_, 422 | 493 | 507 | 517) {
                        let key = match r.type_ {
                            422 => "Vortex",
                            507 => "Nebula",
                            517 => "Solar",
                            _ => "Stardust",
                        };
                        self.pillar_events.borrow_mut().push((key, ctx.pillar_shields.strength(r.type_), n.ai3));
                    }
                    // Plan 69, L4: the crystal's filter inputs (the win flash and its end), as vanilla's draw and AI set them.
                    if r.type_ == 548 {
                        if n.ai1 == 2f32 {
                            self.crystal_events.borrow_mut().push(CrystalEvent::Win { ai0: n.ai0, center: [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32] });
                        }
                        if n.ai0 >= 600f32 {
                            self.crystal_events.borrow_mut().push(CrystalEvent::Stop);
                        }
                    }
                }
                // 384 draws nothing of its own (Main.cs 25415): the 383 it is linked to draws its sheet.
                384 => {}
                // 416 on its host (`Main.npc[ai[0]]`, an active 415): the host's place at this frame's interpolation.
                416 => {
                    let host = (r.ai[0] >= 0.0).then(|| r.ai[0] as usize).and_then(|i| self.rows.iter().find(|x| x.index == i && x.type_ == 415)).map(|h| {
                        let p = interp::position(h.prev, h.cur, alpha);
                        trs_present::npc_draw::CrystalHost { bottom: [p[0] + h.width as f32 / 2.0, p[1] + h.height as f32], gfx_offset_y: h.gfx_offset_y, velocity: h.velocity }
                    });
                    let glow = self.named.get("Images/Glow_156").map(|g| g.0);
                    trs_present::npc_draw::crystal_416(&n, tex, (tw, th), glow, host, &mut local);
                }
                686 => trs_present::npc_draw::top_draw_686(&n, tex, (tw, th), &mut local),
                // 402: the body from its trail (the trail table carries `oldPos` and `oldRot`).
                402 => {
                    let points = trail_of(&self.trail_rows, &self.trail_points, r.index as i32).unwrap_or(&[]);
                    let trail: Vec<[f32; 2]> = points.iter().map(|p| [p.x, p.y]).collect();
                    let rots: Vec<f32> = points.iter().map(|p| p.rot).collect();
                    let named = &self.named;
                    trs_present::npc_draw::worm_402(&n, tex, (tw, th), &trail, &rots, &|name: &str| named.get(name).copied(), &mut local);
                }
                _ => {
                    let trail: Vec<[f32; 2]> = trail_of(&self.trail_rows, &self.trail_points, r.index as i32).unwrap_or(&[]).iter().map(|p| [p.x, p.y]).collect();
                    // The Prime arms' bones to their head `Main.npc[ai[1]]` (a row at that index), first (Main.cs 23026-23066).
                    if (128..=131).contains(&r.type_) {
                        let head = (r.ai[1] >= 0.0).then(|| r.ai[1] as usize).and_then(|i| self.rows.iter().find(|x| x.index == i));
                        if let (Some(h), Some(&(sheet, _)), Some(&(_, bone))) = (head, self.named.get("Images/Arm_Bone_2"), self.named.get("Images/Arm_Bone")) {
                            let hp = interp::position(h.prev, h.cur, alpha);
                            let arm = trs_present::npc_draw::prime_arm(n.position, n.width, n.ai0, hp, (h.width, h.height));
                            let light = |x: i32, y: i32| match &nw {
                                Some(nw) => {
                                    let c = DustWorld::light_color(nw, x, y);
                                    [c.r, c.g, c.b, c.a]
                                }
                                None => [255, 255, 255, 255],
                            };
                            trs_present::npc_draw::prime_arm_draw(&n, &arm, sheet, bone, &light, &mut local);
                        }
                    }
                    // The slime's held item, before the body (Main.cs 23233-23236); the item animation runs on the client's ticks.
                    if let Some(item) = r.slime_item() {
                        if let Some(&(item_tex, size)) = self.named.get(&format!("Images/Item_{item}")) {
                            let frame = trs_present::npc_draw::item_draw_frame(item, size, self.ticks);
                            trs_present::npc_draw::slime_item_draw(&n, (tw, th), item_tex, frame, r.direction, n.light, 0.0, &mut local);
                        }
                    }
                    // The Mechanic's wrench (124), before the body; its sheet by the snapshot's `town_variant` (version 9).
                    {
                        let named = &self.named;
                        trs_present::npc_draw_boss::mechanic_wrench_draw(&n, r.snap.town_variant, &|name: &str| named.get(name).copied(), &mut local);
                    }
                    trs_present::npc_draw::afterimage_draw(&n, tex, (tw, th), n.light, &trail, &mut local);
                    {
                        let rots: Vec<f32> = trail_of(&self.trail_rows, &self.trail_points, r.index as i32).unwrap_or(&[]).iter().map(|p| p.rot).collect();
                        let named = &self.named;
                        trs_present::npc_draw::pre_trail_draw(&n, (tw, th), &trail, &rots, &|name: &str| named.get(name).copied(), &mut local);
                    }
                    trs_present::npc_draw::solar_flare_trail(&n, tex, (tw, th), &trail, &mut local);
                    // The sheet of a townsperson with his looks; the hat, the weapon and the shown item (`DrawNPCExtras`).
                    let own = town_extras::town_sheet(r.type_, r.snap.alt_texture, r.snap.town_variant);
                    let sheet = |name: &str| self.named.get(name).copied();
                    let hard = self.flag(terraria_rs::sim::snapshot::SNAP_EVENT_HARD_MODE);
                    let mut hands = |before: bool, out: &mut Vec<Sprite>| {
                        if own.is_some() {
                            town_extras::held(&n, (tw, th), r.direction, r.snap.town_variant, hard, state.frame_counter, before, &sheet, out);
                        }
                    };
                    hands(true, &mut local);
                    generic_draw(&n, own.as_deref().filter(|_| !r.own_picture()).and_then(&sheet).map_or(tex, |s| s.0), (tw, th), &mut local);
                    // 516's own sheet after the body, then four copies along the velocity (Main.cs 26615-26624).
                    if r.type_ == 516 {
                        mask_glow_draw(&n, tex, (tw, th), trs_present::npc_draw::GlowColor::Full, &mut local);
                    }
                    // 160's and 209's glow masks, by the snapshot's `town_variant` and `alt_texture` (version 9).
                    {
                        let named = &self.named;
                        trs_present::npc_draw_boss::town_glow_draw(&n, (tw, th), r.snap.town_variant, r.snap.alt_texture, &|name: &str| named.get(name).copied(), &mut local);
                    }
                    if own.is_some() {
                        if let Some(hats) = sheet(town_extras::HATS).filter(|_| self.flag(terraria_rs::sim::snapshot::SNAP_EVENT_PARTY_IS_UP) && town_extras::wears_hat(r.type_, r.snap.town_variant)) {
                            let given = r.snap.given_name;
                            let name = String::from_utf16_lossy(&given[..(r.snap.given_name_len as usize).min(32)]);
                            let (moon, day) = self.snap_world.map_or((0, true), |w| (w.moon_phase, w.day_time != 0));
                            let color = town_extras::party_hat_color(&name, r.index as i32, moon, day);
                            town_extras::party_hat(&n, color, r.snap.town_variant == 1, hats, &mut local);
                        }
                        hands(false, &mut local);
                        let item = r.ai[2] as i32;
                        if let Some(s) = (r.ai[0] == 23.0 && item > 0).then(|| sheet(&format!("Images/Item_{item}"))).flatten() {
                            town_extras::shown_item(&n, state.frame_counter, s, trs_present::npc_draw::item_draw_frame(item, s.1, self.ticks), &mut local);
                        }
                    }
                    // 120's trail is the `Chaos` sheet; 137 and 138 draw their own.
                    let trail_sheet = if r.type_ == 120 { self.named.get("Images/Chaos").map(|g| g.0) } else { Some(tex) };
                    if let Some(sheet) = trail_sheet {
                        trs_present::npc_draw::post_trail_draw(&n, sheet, (tw, th), &trail, &mut local);
                    }
                    // 383's shield: `Main.npc[ai[2] - 1]` is an active 384 (a row of that type at that index).
                    let shield = r.type_ == 383 && r.ai[2] != 0.0 && {
                        let i = r.ai[2] as i32 - 1;
                        self.rows.iter().any(|x| x.index as i32 == i && x.type_ == 384)
                    };
                    let named = &self.named;
                    trs_present::npc_draw::martian_draw(&n, (tw, th), &|name: &str| named.get(name).copied(), shield, &mut local);
                    // 127's `Bone_Eyes` only while the Mechdusa is not up (Main.cs 25975-26024; the Mechdusa's chain to the Twins,
                    // drawn on `Main.spriteBatch` while it is up, is not ported).
                    let mech_queen_up = self.snap_world.is_some_and(|w| w.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_MECH_QUEEN_UP != 0);
                    let post_glow = if r.type_ == 127 && mech_queen_up { None } else { trs_present::npc_draw::post_glow_name(r.type_, n.light) };
                    if let Some((glow, _)) = post_glow.and_then(|name| self.named.get(name)) {
                        trs_present::npc_draw::post_glow_draw(&n, *glow, (tw, th), &mut local);
                    }
                    if let (Some((_, rule)), Some(&glow)) = (glow_mask_of(r.type_).filter(|_| !r.own_picture()), self.mask_glow.get(&r.type_)) {
                        mask_glow_draw(&n, glow, (tw, th), rule, &mut local);
                    }
                    if r.type_ == 425 {
                        if let Some(&(sheet, size)) = self.named.get("Images/Extra_98") {
                            trs_present::npc_draw::sparkle_425(&n, (tw, th), sheet, size, &mut local);
                        }
                    }
                }
            }
            // Plan 69, L4 part 4: a misc-pass sprite (the pillar's force field) is a misc quad, drawn among the sprites by its
            // position (as the projectile layer does); the others are zoomed as before.
            let mut kept = Vec::with_capacity(local.len());
            // 676 and 681 (Main.cs 25778-25798): the body, their first sprite, draws through `RainbowTownSlime`.
            let mut rainbow = RAINBOW_SLIMES.iter().position(|&t| t == r.type_ && !r.own_picture()).and_then(|k| self.rainbow_sheets[k]);
            for s in local {
                if let Some(q) = rainbow.take().and_then(|img| crate::projectiles::rainbow_slime_quad(&s, img, global_time, [v.zoom, px.0 as f32, px.1 as f32], out.len() + kept.len())) {
                    self.misc.borrow_mut().push(q);
                    continue;
                }
                if s.shader.is_misc() {
                    let quad = self.perlin.and_then(|img| crate::projectiles::misc_quad(&s, "ForceField", &[img], [v.zoom, px.0 as f32, px.1 as f32], out.len() + kept.len(), false));
                    match quad {
                        Some(m) => self.misc.borrow_mut().push(m),
                        None => frame.waiting += 1,
                    }
                } else {
                    kept.push(s);
                }
            }
            let sprites = zoomed(kept, v.zoom);
            if self.log {
                if let Some(s) = sprites.first() {
                    eprintln!("[npc] slot {} type {} frame {} dst {:?}", r.index, r.type_, state.frame, s.dst);
                }
            }
            out.extend(sprites);
            frame.drawn += 1;
        }
        self.frame.drawn += frame.drawn;
        self.frame.waiting += frame.waiting;
        self.frame.hidden += frame.hidden;
        self.total.drawn += frame.drawn;
        self.total.waiting += frame.waiting;
        self.total.hidden += frame.hidden;
    }

    /// The rows a part draws, in vanilla's order: the lists as they were filled, the others from the last slot to the first.
    fn order(&self, looks: Option<&crate::looks::Looks>, part: Part) -> Vec<usize> {
        let rows = || self.rows.iter().enumerate().filter(|(_, r)| self.drawn_by_layer(r));
        let behind = |r: &Row| looks.is_some_and(|l| l.behind_tiles.contains(&(r.index as i32)));
        match part {
            Part::BeforeWalls => {
                let mut out = Vec::new();
                for (i, core) in rows().filter(|(_, r)| r.type_ == 398 && r.ai[0] >= 0.0) {
                    let find = |t: i32, k: Option<f32>| self.rows.iter().position(|r| r.type_ == t && r.ai[3] == core.index as f32 && k.is_none_or(|k| r.ai[2] == k));
                    if let (Some(left), Some(right), Some(head)) = (find(397, Some(0.0)), find(397, Some(1.0)), find(396, None)) {
                        out.extend([i, left, right, head]);
                    }
                }
                out
            }
            Part::BehindSoftTiles => rows().filter(|(_, r)| r.type_ == 548).map(|(i, _)| i).collect(),
            Part::OverPlayers => rows().filter(|(_, r)| r.type_ == 421 && r.ai[0] == 5.0).map(|(i, _)| i).collect(),
            Part::BehindTiles | Part::Usual => {
                let mut out: Vec<usize> = rows().filter(|(_, r)| !r.hide && behind(r) == (part == Part::BehindTiles)).map(|(i, _)| i).rev().collect();
                if part == Part::Usual {
                    // `DrawCacheNPCProjectiles`, after the others.
                    out.extend(rows().filter(|(_, r)| matches!(r.type_, 516 | 519)).map(|(i, _)| i));
                }
                out
            }
        }
    }

    /// `MoonLordScreenShaderData.LatestFilterStrength`.
    fn moon_filter(&self, centre: [f32; 2]) -> f32 {
        let (core, eyes) = self.moon_looks();
        trs_present::npc_draw_moon::filter_strength(core, &eyes, centre)
    }

    /// What the Moon Lord's filter is centred on.
    pub fn moon_target(&self) -> Option<[f32; 2]> {
        let (core, eyes) = self.moon_looks();
        trs_present::npc_draw_moon::filter_target(core, &eyes)
    }

    #[allow(clippy::type_complexity)]
    fn moon_looks(&self) -> (Option<([f32; 2], f32, f32)>, Vec<([f32; 2], f32)>) {
        let middle = |r: &Row| [r.cur[0] + r.width as f32 / 2.0, r.cur[1] + r.height as f32 / 2.0];
        let core = self.rows.iter().rfind(|r| r.type_ == 398).map(|r| (middle(r), r.ai[0], r.ai[1]));
        let eyes: Vec<_> = self.rows.iter().filter(|r| r.type_ == 400 && r.ai[0] == 4.0).map(|r| (middle(r), r.ai[1])).collect();
        (core, eyes)
    }

    /// `FindFrame` of the Moon Lord's parts (NPC.cs 72863-72928) for one tick. `true`: the core's eye opens now.
    fn moon_frame(r: &Row, s: &mut FrameState, rng: &mut UnifiedRandom) -> bool {
        match r.type_ {
            398 if r.ai[0] <= 0.0 => s.frame = 0,
            398 => {
                let opens = s.frame == 0;
                s.frame_counter += 1.0;
                if s.frame_counter >= 30.0 {
                    s.frame_counter = 6.0;
                }
                s.frame = s.frame_counter as i32 % 30 / 6;
                return opens;
            }
            396 => {
                s.frame_counter += if rng.next_max(10) == 0 { 2.0 } else { 1.0 };
                if s.frame_counter >= 32.0 {
                    s.frame_counter = 0.0;
                }
                s.frame = (s.frame_counter / 4.0) as i32;
            }
            // The hand's counter is its AI's.
            397 => s.frame = r.snap.frame_counter as i32 / 7,
            _ => {
                s.frame_counter += if r.ai[0] == 0.0 || r.ai[0] == 3.0 { 2.0 } else { 1.0 };
                if s.frame_counter >= 16.0 {
                    s.frame_counter = 0.0;
                }
                s.frame = s.frame_counter as i32 % 16 / 4;
            }
        }
        false
    }

    pub fn take_core_opened(&mut self) -> Option<[f32; 2]> {
        self.core_opened.take()
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// `frameCounter` of the NPC in a slot, as its frames count it.
    pub fn frame_counter(&self, index: usize) -> f64 {
        self.slots.get(index).map_or(0.0, |s| s.state.frame_counter)
    }

    /// The stand-in boxes of the NPC rows the layer does not draw (ported rows are drawn by [`Npcs::draw`]).
    pub fn stand_in_views(&mut self) -> Vec<EntityView> {
        let views: Vec<EntityView> = self.rows.iter().filter(|r| !self.drawn_by_layer(r)).filter_map(|r| view_of(&r.snap)).collect();
        self.frame.stand_in = views.len() as u32;
        self.total.stand_in += views.len() as u32;
        views
    }

    /// The run's counts, for the exit report.
    pub fn report(&self) -> String {
        let t = self.total;
        format!(
            "npcs: {} ticks ({} since the last feed), drawn {}, waiting for a texture {} (frames), hidden {}, stand-in boxes {}, effect spawns not made {}, rows {} ({} ported)",
            self.ticks_total,
            self.ticks,
            t.drawn,
            t.waiting,
            t.hidden,
            t.stand_in,
            t.unwired,
            self.rows.len(),
            self.rows.iter().filter(|r| ported(r)).count()
        )
    }
}

/// The effect spawns a frame would make without the effects layer (`TRS_DUST` and `TRS_NPCS` both unset): all of them.
pub fn unwired_without_effects(pending: &[PendingEffect]) -> u32 {
    pending
        .iter()
        .map(|p| p.fx.dust + u32::from(p.fx.gore_type.is_some()) + u32::from(p.fx.emote.is_some()) + u32::from(p.fx.pick_bubble.is_some()) + u32::from(p.fx.pair.is_some()) + u32::from(p.fx.burst.is_some()) + u32::from(p.fx.flame.is_some()))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_bubble_gets_its_context_from_the_snapshot_or_none() {
        use terraria_rs::sim::snapshot::{SNAP_PLAYER, SNAP_STATUS_DEAD};
        let town = row(3, 22);
        let player = EntitySnap { kind: SNAP_PLAYER, x: 90.0, y: 100.0, width: 20, height: 42, life: 80, life_max: 100, ..EntitySnap::default() };
        // A dead player nearer to the NPC than the living one is skipped.
        let dead = EntitySnap { status: SNAP_STATUS_DEAD, x: 105.0, y: 100.0, ..player };
        let mut n = Npcs::new(vec![Row::of(&town)]);
        n.snap_rows = vec![player, dead, town];
        n.snap_world = Some(WorldSnap { day_time: 1, ..WorldSnap::default() });
        let world = World::new(8, 8);
        let fx = FrameEffects { pick_bubble: Some(PickBubble { time: 112, on_neighbour: false, with_other: false }), ..FrameEffects::default() };
        let mut pending = vec![
            PendingEffect { index: 3, center: [0.0, 0.0], direction: 1, fx, pick: None, neighbour: None, old_delta: None, arm_dust: None },
            PendingEffect { index: 9, center: [0.0, 0.0], direction: 1, fx, pick: None, neighbour: None, old_delta: None, arm_dust: None },
        ];
        n.attach_emote_contexts(&mut pending, &world);
        let ctx = pending[0].pick.as_ref().expect("the NPC row is in the snapshot");
        assert_eq!(ctx.npc.npc_type, 22);
        assert_eq!(ctx.player.stat_life, 80);
        assert_eq!(ctx.player.position, [90.0, 100.0], "the living player is the nearest");
        assert!(ctx.world.day_time);
        assert_eq!(ctx.other_type, None);
        assert!(pending[1].pick.is_none(), "no NPC row in slot 9: no context");
    }

    fn pair_rows(ai0: f32) -> Vec<Row> {
        vec![Row::of(&EntitySnap { ai: [ai0, 0.0, 1.0, 0.0], ai_style: 7, ..row(0, 22) }), Row::of(&EntitySnap { ai_style: 7, ..row(1, 22) })]
    }

    fn row(index: i32, type_: i32) -> EntitySnap {
        EntitySnap { kind: SNAP_NPC, index, type_, width: 16, height: 16, scale: 1.0, ..EntitySnap::default() }
    }

    /// Plan 72, 10a.11 follow-up 7b: the snapshot's NPC `type_` is the net id; the user's windowed run drew 1,519 stand-in boxes for one
    /// slime whose net id is -3 (type 1). A negative net id takes its base type's draw.
    #[test]
    fn a_net_id_row_takes_its_base_types_draw() {
        assert_eq!(type_of_net_id(-3), 1);
        assert_eq!(type_of_net_id(-1), 81);
        assert_eq!(type_of_net_id(-65), 235);
        assert_eq!(type_of_net_id(22), 22);
        let r = Row::of(&row(0, -3));
        assert_eq!(r.type_, 1);
        assert!(ported(&r), "a green slime is drawn by the layer");
        assert_eq!(Row::of(&row(0, -4)).type_, 1);
        // every table entry is a type the layer draws or one of the documented unported ones
        for id in 1..=65 {
            assert!(type_of_net_id(-id) > 0);
        }
    }

    #[test]
    fn ported_types_are_the_checked_ones_and_type_1_skips_its_alpha_cases() {
        assert!(ported(&Row::of(&row(0, 1))));
        assert!(ported(&Row::of(&row(0, 169))));
        assert!(ported(&Row::of(&row(0, 637))));
        assert!(ported(&Row::of(&row(0, 398))));
        assert!(ported(&Row::of(&row(0, 668))));
        let mut r = row(0, 1);
        r.ai[1] = 364.0;
        assert!(!ported(&Row::of(&r)));
        r.ai[1] = 12.0;
        assert!(ported(&Row::of(&r)));
    }

    #[test]
    fn a_mods_creature_like_a_slime_holds_no_item_and_is_always_drawn() {
        let mut r = row(0, 1);
        r.ai[1] = 364.0;
        let vanilla = Row::of(&r);
        assert_eq!(vanilla.slime_item(), Some(364));
        let of_mod = Row { look: Some(Look { id: 1, frames: 4, frame_time: 0, glow: false }), ..vanilla };
        assert!(ported(&of_mod));
        assert_eq!(of_mod.slime_item(), None);
    }

    #[test]
    fn every_enabled_type_has_a_frame_group_and_is_idle_without_effects() {
        // Plan 69, 7c part 4: a type is enabled only when its frame group runs (the call returns true for a loaded
        // sheet), and at idle (ai[0] 0) it spawns nothing. The town-block types' effects (ai[0] 6, 11, 24) are spawned by
        // the effects layer (`spawn_npc_effects`), and their PickNPCEmote states are not handled (not tested here).
        let mut rng = UnifiedRandom::new(SEED);
        for &t in PORTED_DRAW.iter() {
            // The Deerclops (668) has no frame group here: its frame is the simulation's (the snapshot's `frame`).
            if t == 668 {
                continue;
            }
            let skeleton = [21, 31, 73].contains(&t);
            let input = FrameInput {
                npc_type: t,
                ai_action: 0,
                velocity: [0.0, 0.0],
                direction: 1,
                ai2: 0.0,
                ai0: 0.0,
                ai1: 0.0,
                texture_loaded: true,
                talk: Default::default(),
                host: None,
                ai3: 0.0,
                local_ai0: 0.0,
                local_ai2: 0.0,
                local_ai3: 0.0,
                wet: false,
                extra: Default::default(),
            };
            let mut state = FrameState::default();
            let mut fx = FrameEffects::default();
            // A type with no frame group keeps its static frame: the all-types sweep (tools/npc-sweep-compare.py) checks that
            // vanilla's frame for it is that static one, so it has nothing to test here.
            if !advance_fx(&input, &mut state, &mut rng, &mut fx) {
                continue;
            }
            // 23 (the meteor head) spawns its dust on every call (NPC.cs 74955-74961), idle or not.
            let idle = if t == 23 { FrameEffects { meteor_dust: true, ..FrameEffects::default() } } else { FrameEffects::default() };
            // 60 and 151 (NPC.cs 75735-75739, 75788-75792) spawn their kind 6 dust on every call too; 150 and 634 one call in
            // ten (from the stream), so they may or may not here.
            let idle = if matches!(t, 60 | 151) { FrameEffects { npc_dust: fx.npc_dust.filter(|d| d.kind == 6 && d.count == 1), ..idle } } else { idle };
            let fx = if matches!(t, 150 | 634) { FrameEffects { npc_dust: None, ..fx } } else { fx };
            assert_eq!(fx, idle, "type {t} spawns effects at idle");
            if skeleton {
                let hold = FrameInput { ai0: 1001.0, ..input };
                let mut fx = FrameEffects::default();
                advance_fx(&hold, &mut state, &mut rng, &mut fx);
                assert_eq!(fx, FrameEffects::default(), "skeleton {t} spawns effects at its hold");
            }
        }
    }

    #[test]
    fn a_slot_takes_the_sprite_direction_when_its_type_changes_and_empty_slots_read_as_default() {
        let mut n = Npcs::new(vec![Row::of(&EntitySnap { sprite_direction: -1, ..row(3, 2) })]);
        // Not loaded: the state is left alone, but the slot is set up for its type.
        n.advance(Duration::from_secs_f64(1.0 / 60.0));
        assert_eq!(n.slots[3].npc_type, 2);
        assert_eq!(n.slots[3].state.sprite_direction, -1);
        assert_eq!(n.slots[3].state.frame, 0);
        assert_eq!(n.slots[0].npc_type, 0);
    }

    #[test]
    fn a_faeling_without_its_trail_row_stays_a_stand_in() {
        // 677 reads its trail from the dump's trail table: a row with no trail (an older dump) keeps the stand-in box.
        let mut n = Npcs::new(vec![Row::of(&row(4, 677)), Row::of(&row(5, 677))]);
        assert_eq!(n.stand_in_views().len(), 2);
        n = n.with_trails(vec![TrailRow { kind: SNAP_NPC, index: 4, type_: 677, len: 2 }], vec![TrailPoint::default(), TrailPoint::default()]);
        let views = n.stand_in_views();
        assert_eq!(views.iter().map(|v| v.type_).collect::<Vec<_>>(), vec![677]);
    }

    #[test]
    fn stand_ins_are_the_rows_the_layer_does_not_draw() {
        let mut n = Npcs::new(vec![Row::of(&row(0, 1)), Row::of(&row(1, 698)), Row::of(&EntitySnap { kind: SNAP_NPC, ..row(2, 0) })]);
        let views = n.stand_in_views();
        assert_eq!(views.iter().map(|v| v.type_).collect::<Vec<_>>(), vec![698, 0]);
        assert!(views.iter().all(|v| v.kind == trs_present::entity::Kind::Npc));
        assert_eq!(n.frame.stand_in, 2);
    }

    #[test]
    fn a_loaded_flyer_advances_and_an_unloaded_one_does_not() {
        let mut n = Npcs::new(vec![Row::of(&EntitySnap { velocity_y: -2.0, ..row(0, 2) })]);
        let tick = Duration::from_secs_f64(1.0 / 60.0);
        for _ in 0..10 {
            n.advance(tick);
        }
        assert_eq!(n.slots[0].state.frame, 0, "not loaded: no frame change");
        n.tex.insert(2, (TextureId::WHITE, (32, 80)));
        for _ in 0..10 {
            n.advance(tick);
        }
        let frames = frame_count(2);
        assert!((0..frames).contains(&n.slots[0].state.frame), "frame {} of {frames}", n.slots[0].state.frame);
        assert_eq!(n.ticks, 20);
        assert_eq!(n.ticks_total, 20);
    }

    /// The exit summary counts every animation tick, not the ticks since the last snapshot feed (the user's run read `npcs: 1 ticks`
    /// over 8,000 frames because a linked client feeds every frame and the feed restarts `ticks`).
    #[test]
    fn the_report_counts_all_animation_ticks_across_feeds() {
        let mut n = Npcs::new(Vec::new());
        let tick = Duration::from_secs_f64(1.0 / 60.0);
        let snap = terraria_rs::sim::snapshot::Snapshot::default();
        for _ in 0..50 {
            n.feed_snapshot(&snap);
            n.advance(tick);
        }
        assert_eq!(n.ticks, 1);
        assert_eq!(n.ticks_total, 50);
        assert!(n.report().starts_with("npcs: 50 ticks (1 since the last feed)"), "{}", n.report());
    }

    #[test]
    fn a_talking_pair_makes_the_exchange_on_both_sides_and_counts_the_neighbour() {
        // Slot 0 is the speaker (ai[0] given), slot 1 its neighbour (ai[2] of slot 0); both are town-like and grounded.
        let town = |index: i32, ai0: f32, ai2: f32| EntitySnap { ai: [ai0, 0.0, ai2, 0.0], ai_style: 7, ..row(index, 22) };
        let mut n = Npcs::new(vec![Row::of(&town(0, 3.0, 1.0)), Row::of(&town(1, 0.0, 0.0))]);
        n.tex.insert(22, (TextureId::WHITE, (34, 54)));
        let tick = Duration::from_secs_f64(1.0 / 60.0);
        let (mut at_70, mut at_216) = (None, None);
        for t in 1..=320 {
            for p in n.advance(tick) {
                if let Some(pb) = p.fx.pick_bubble {
                    if t == 70 {
                        at_70 = Some((p.index, p.neighbour, pb));
                    }
                    if t == 216 {
                        at_216 = Some((p.index, p.neighbour, pb));
                    }
                }
            }
        }
        // The neighbour answers at 70 (its bubble, with this NPC as the other anchor); this NPC says at 216 and 320.
        let want = |on_neighbour: bool, time: i32| PickBubble { time, on_neighbour, with_other: true };
        assert_eq!(at_216, Some((0, Some(1), want(false, 70))));
        assert_eq!(at_70, Some((0, Some(1), want(true, 90))), "70: the neighbour's bubble at 90");
    }

    #[test]
    fn the_pair_reads_the_snapshot_counters_and_never_writes_them() {
        // The counters are the rows' (the simulation's); the layer makes the pairs from them and leaves them as they are.
        let mut pair = pair_rows(16.0);
        pair[1].snap.emote_pre[0] = 2.0;
        pair[1].snap.emote_pre[1] = 1.0;
        pair[0].snap.emote_pre[3] = 3.0;
        assert_eq!(counters_of(&pair[1]), [2, 1]);
        assert_eq!(neighbour_counters_of(&pair[0]), [0, 3]);
        let before: Vec<[f32; 4]> = pair.iter().map(|r| r.snap.emote_pre).collect();
        let mut n = Npcs::new(pair);
        n.tex.insert(22, (TextureId::WHITE, (34, 54)));
        let tick = Duration::from_secs_f64(1.0 / 60.0);
        let mut pairs = 0;
        for _ in 0..330 {
            for p in n.advance(tick) {
                pairs += usize::from(p.fx.pair.is_some());
            }
        }
        assert_eq!(pairs, 3, "the emote pairs at 40, 100 and 160");
        let after: Vec<[f32; 4]> = n.rows.iter().map(|r| r.snap.emote_pre).collect();
        assert_eq!(before, after, "the presentation does not write the counters");
    }

    #[test]
    fn an_emote_anchor_is_the_npc_top_at_the_frame_position() {
        // Entity.Top is (position.x + width / 2, position.y); VisualPosition is the position (emote anchors read both).
        let n = Npcs::new(vec![Row::of(&EntitySnap { x: 100.0, y: 50.0, prev_x: 90.0, prev_y: 50.0, direction: -1, ..row(4, 637) })]);
        let p = n.pose(EntityKind::Npc, 4, 0.5).expect("the NPC row");
        assert_eq!((p.top_x, p.visual_y, p.direction, p.width), (95.0 + 8.0, 50.0, -1, 16));
        assert!(n.pose(EntityKind::Npc, 5, 0.5).is_none());
        assert!(n.pose(EntityKind::Player, 4, 0.5).is_none());
    }

    #[test]
    fn the_visual_clocks_are_the_dumps_advanced_by_the_ticks_and_wrap_as_vanilla() {
        let mut n = Npcs::new(Vec::new());
        // No dump clock (a version 4 dump): the tick count stands in.
        assert_eq!(n.visual_clocks(), (0.0, 0.0));
        n = n.with_clock(Some((215_998.0, 3599.5)));
        assert_eq!(n.visual_clocks(), (215_998.0, 3599.5));
        n.ticks = 60;
        // One second on: `timeForVisualEffects` wraps at 216000, the hour's clock at 3600.
        assert_eq!(n.visual_clocks(), (58.0, 0.5));
        n.ticks = 3;
        assert_eq!(n.visual_clocks().0, 1.0);
    }

    #[test]
    fn unwired_counts_what_the_layer_does_not_spawn() {
        let p = PendingEffect {
            index: 0,
            center: [0.0, 0.0],
            direction: 1,
            fx: FrameEffects { dust: 3, gore_type: Some(580), emote: None, burst: None, pick_bubble: None, pair: None, flame: None, meteor_dust: false, npc_dust: None },
            pick: None,
            neighbour: None,
            old_delta: None,
            arm_dust: None,
        };
        assert_eq!(unwired_without_effects(&[p.clone()]), 4);
        let bubble = PendingEffect { fx: FrameEffects { pick_bubble: Some(PickBubble { time: 112, on_neighbour: false, with_other: false }), ..FrameEffects::default() }, ..p };
        assert_eq!(unwired_without_effects(&[bubble]), 1, "a picked bubble is one spawn");
    }
}
