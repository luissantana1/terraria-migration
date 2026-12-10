//! Projectile drawing in the native client (plan 69, 7d1; owner and trail since 7d2). Behind `TRS_PROJ=1`.
//!
//! The source is the projectile rows of the snapshot dump named by `TRS_SNAPSHOT_DUMP` (one held tick, as the NPC layer).
//! A row is drawn by `trs_present::proj_draw::draw` when its type is in [`PORTED_DRAW`] (generated from the projectile sweep,
//! `tools/gen-proj-ported-draw.py`: the types whose draw equals vanilla's in the sweep); every other row keeps the entity
//! stand-in box ([`Projs::stand_in_views`]).
//!
//! What the snapshot (version 10) gives a projectile row: type, previous and current position, velocity, size, direction,
//! spriteDirection, rotation, frame, `ai[0..3]`, alpha, scale, `timeLeft` (as `life`), `frameCounter`, `localAI[0..3]`,
//! `gfxOffY`, `hide`, and (version 10) the instance's `aiStyle`, `glowMask`, `bobber`, `ownerHitCheck`, `usesOwnerLight`,
//! the preview flags, `owner`, `IndexForVisuals`, `damage`, `extraUpdates`; the trail side table gives the trail of the
//! types whose draw reads it, and the player side table the owner's state ([`owner_of`]). The owner of a row whose
//! `owner` slot has no player row (255, the world's projectiles) is a fresh `Player` ([`ProjOwner::default`]), as
//! vanilla's `Main.player[255]` is. `Main.GlobalTimeWrappedHourly` (the `PhoenixQuivered` sparkle): the dump's world clock,
//! held. The light is `Lighting.GetColor` at the centre (and, for `usesOwnerLight`, at the owner's `MountedCenter`) from the
//! presented light map (white when unlit), as the NPC layer reads it. The owner's state is the tick's, not interpolated
//! (the projectile is drawn interpolated, the 2026-12-06 decision).
//!
//! `GetAlpha` (ported in full, 7d2b) reads three client clocks: `Main.mouseTextColor` (226, 227) from the layer's own
//! [`MouseTextPulse`] (vanilla's `DoUpdate_AnimateCursorColors`, one step per tick from the client's start, as the NPC
//! layer's: the 2026-12-08 decision), `Main.DiscoR/G/B` (1089) from the world view's `anim.disco` (what the dust layer
//! reads), and the draw-time `Main.rand` (1099) from the layer's own draw stream ([`DRAW_SEED`]; `VALIDATION_RULES.md`).
//! The `DespawnItemIcon` types draw on (their despawn interaction, the cursor icon and right-click, is the client's input,
//! not this layer).
//!
//! The final branch's cases of 7d3a (`trs_present::proj_draw_cases_a`) read more ([`ProjEnv`]): their extra sheets
//! (`textures_of`, requested with the row's own), `Lighting.GetColor` at other tiles (754, 586) from the same light map,
//! the screen size (the drawable's pixels), `Main.timeForVisualEffects` (the dump's clock, held, as the NPC layer's), the
//! world's `Main.tenthAnniversaryWorld` (from the world file's header) and the row's `frameCounter` (687). A row whose
//! extra sheet is not loaded yet waits (counted as waiting).
//!
//! The cases of 7d3b (`trs_present::proj_draw_cases_b`) add their sheets (`textures_of_b`), the layer's own
//! `Main.TileFrameSeed` (1094/1113, stepped once per drawn frame as `Main.DoDraw` steps it), the draw-time `Main.rand`
//! (896, 623; the same draw stream as 1099), `Main.gamePaused` false and `Main.CurrentDrawnEntityShader` 0 (no dye
//! shaders before 7g).
//!
//! The cases of 7d3c (`trs_present::proj_draw_cases_c`, the rest of the final branch) add their sheets (`textures_of_c`),
//! the owner's `active` (true for a player-table row; 595), the same `TileFrameSeed` (312, 326-328) and the money
//! trough's interaction result 0 (525/960: the client has no cursor UI yet).
//!
//! The afterimage and glow group of 7d4 (`trs_present::proj_draw_afterimage`, 30699-31747 and 672) adds its sheets
//! (`textures_of_d`) and the dump's `Main.dayTime` / `Main.time` (held) for the Empress projectiles' enraged colour
//! (`NPC.ShouldEmpressBeEnraged()` taken as `Main.dayTime`: the snapshot has no remix flag). The golf balls' aiming
//! block and outline (the local player holding a club) wait for the client's input UI.
//!
//! The early branches of 7d5a (`trs_present::proj_draw_early`, 28421-29746: the hook chains, ropes and the 29591 list) add
//! their sheets (`textures_of_e`) and the `Lighting.AddLight` calls 332's and 488's chains make inside the draw: collected
//! per frame and handed to the light engine ([`Projs::take_lights`]) before its next frame. 383's draw writes
//! `localAI[1..2]` (a running average of the velocity the next frame's draw reads): the layer keeps a copy per slot,
//! seeded from the snapshot row when the projectile appears (the user's decision of 2026-12-08, `VALIDATION_RULES.md`).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use terraria_rs::sim::snapshot::{
    player_of, trail_of_kind, EntitySnap, PlayerSnap, TrailPoint, TrailRow, PLAYER_SNAP_DISPLAY_DOLL, PLAYER_SNAP_HELD_FISHING_POLE,
    PLAYER_SNAP_HELD_KITE, PLAYER_SNAP_HELD_RANGED, PLAYER_SNAP_HELD_YOYO, PLAYER_SNAP_PETTING, PLAYER_SNAP_SET_VORTEX,
    PLAYER_SNAP_SHROOMITE_STEALTH, PLAYER_SNAP_SITTING, PLAYER_SNAP_SLEEPING, PLAYER_SNAP_SLOW_MAGIC_USE, PLAYER_SNAP_WET, SNAP_PLAYER,
    SNAP_PROJECTILE, SNAP_STATUS_DEAD, SNAP_STATUS_PROJ_BOBBER, SNAP_STATUS_PROJ_OWNER_HIT_CHECK, SNAP_STATUS_PROJ_PREVIEW_DISPLAY_DOLL,
    SNAP_STATUS_PROJ_PREVIEW_DUMMY, SNAP_STATUS_PROJ_USES_OWNER_LIGHT,
};
use trs_present::dust::DustWorld;
use trs_present::entity::EntityView;
use trs_present::interp;
use trs_present::npc_draw_boss::MouseTextPulse;
use trs_present::proj_draw::{draw_env, ProjDraw, ProjEnv, ProjOwner, ProjTrailPoint, Route, Sheets};
use trs_present::npc_draw_boss::TileFrameSeed;
use trs_present::proj_draw_cases_a::textures_of;
use trs_present::proj_draw_cases_b::textures_of as textures_of_b;
use trs_present::proj_draw_cases_c::textures_of as textures_of_c;
use trs_present::proj_draw_afterimage::textures_of as textures_of_d;
use trs_present::proj_draw_early::{textures_of as textures_of_e, writes_draw_local_ai};
use trs_present::proj_trail_readers::is_trail_reader;
use trs_render::{Renderer, Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::content::Content;
use crate::effects::{zoomed, Effects};
use crate::entities::view_of;
use crate::native_world::NativeWorld;
use crate::proj_ported_draw::{is_ported, PORTED_DRAW};
use crate::world_view::WorldView;

/// The seed of the layer's draw-time `Main.rand` stream (`GetAlpha` of 1099).
pub const DRAW_SEED: i32 = 5;

const TICKS_PER_SECOND: f64 = 60.0;
const MAX_TICKS_PER_FRAME: u32 = 8;

/// Whether the layer draws a row of this type: its draw is ported (the owner and the trail come from the snapshot).
pub fn drawable(t: i32) -> bool {
    is_ported(t)
}

/// The owner state of slot `slot` from the snapshot's player row and player side-table row; a fresh `Player`
/// ([`ProjOwner::default`]) when the slot has no player row (255, or an inactive player).
pub fn owner_of(players: &[EntitySnap], table: &[PlayerSnap], slot: i32) -> ProjOwner {
    let (Some(r), Some(t)) = (players.iter().find(|r| r.kind == SNAP_PLAYER && r.index == slot), player_of(table, slot)) else {
        return ProjOwner { index: slot, ..ProjOwner::default() };
    };
    let flags = t.flags;
    let on = |bit: u32| flags & bit != 0;
    let owned = t.owned_counts;
    ProjOwner {
        index: slot,
        active: true,
        position: [r.x, r.y],
        width: r.width,
        height: r.height,
        velocity: [r.velocity_x, r.velocity_y],
        direction: i32::from(r.direction),
        grav_dir: t.grav_dir,
        dead: r.status & SNAP_STATUS_DEAD != 0,
        mounted_center: t.mounted_center,
        gfx_off_y: t.gfx_off_y,
        full_rotation: t.full_rotation,
        mount_type: t.mount_type,
        mount_player_offset: t.mount_player_offset,
        arm_position: t.arm_position,
        sleeping: on(PLAYER_SNAP_SLEEPING),
        sleep_offset: t.sleep_offset,
        sitting: on(PLAYER_SNAP_SITTING),
        sit_offset: t.sit_offset,
        sit_seat: t.sit_seat,
        body_frame: [r.frame, i32::from(t.body_frame_width), i32::from(t.body_frame_height)],
        item_animation: t.item_animation,
        item_animation_max: t.item_animation_max,
        held_type: r.held_type,
        held_hold_style: t.held_hold_style,
        held_use_style: t.held_use_style,
        held_use_animation: t.held_use_animation,
        held_ranged: on(PLAYER_SNAP_HELD_RANGED),
        held_fishing_pole: on(PLAYER_SNAP_HELD_FISHING_POLE),
        held_yoyo: on(PLAYER_SNAP_HELD_YOYO),
        held_kite: on(PLAYER_SNAP_HELD_KITE),
        shirt_color: t.shirt_color,
        under_shirt_color: t.under_shirt_color,
        head: t.head,
        body: t.body,
        string_color: t.string_color,
        stealth: t.stealth,
        shroomite_stealth: on(PLAYER_SNAP_SHROOMITE_STEALTH),
        set_vortex: on(PLAYER_SNAP_SET_VORTEX),
        ghost_fade: t.ghost_fade,
        melee_speed: t.melee_speed,
        whip_range_multiplier: t.whip_range_multiplier,
        max_minions: t.max_minions,
        petting: on(PLAYER_SNAP_PETTING).then_some(t.petting_proj),
        owned_722: i32::from(owned[0]),
        owned_970: i32::from(owned[1]),
        c_pet: t.c_pet,
        c_minion: t.c_minion,
        c_grapple: t.c_grapple,
        c_light: t.c_light,
        wet: on(PLAYER_SNAP_WET),
        slow_magic_use: on(PLAYER_SNAP_SLOW_MAGIC_USE),
        display_doll: on(PLAYER_SNAP_DISPLAY_DOLL),
        name_id: t.name_id,
        misc_counter: t.misc_counter,
    }
}

/// The trail of projectile slot `slot` from the trail side table, as the draw reads it (empty when the slot has no row).
pub fn trail_for(rows: &[TrailRow], points: &[TrailPoint], slot: i32) -> Vec<ProjTrailPoint> {
    trail_of_kind(rows, points, SNAP_PROJECTILE, slot)
        .unwrap_or(&[])
        .iter()
        .map(|p| ProjTrailPoint { pos: [p.x, p.y], rot: p.rot, sprite_direction: i32::from(p.dir) })
        .collect()
}

/// The counts of a frame or of the run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub drawn: u32,
    pub waiting: u32,
    pub hidden: u32,
    pub stand_in: u32,
}

pub struct Projs {
    rows: Vec<EntitySnap>,
    /// The snapshot's player rows and player side table (the owners), and its trail side table.
    players: Vec<EntitySnap>,
    player_table: Vec<PlayerSnap>,
    trail_rows: Vec<TrailRow>,
    trail_points: Vec<TrailPoint>,
    tex: BTreeMap<String, (TextureId, (i32, i32))>,
    global_time: f32,
    /// `Main.timeForVisualEffects` (the dump's clock, held).
    time_for_visual_effects: f64,
    /// `Main.mouseTextColor` (the client's own pulse) and the tick accumulator that steps it.
    mouse_text: MouseTextPulse,
    accumulator: f64,
    /// The draw-time `Main.rand`.
    draw_rand: RefCell<UnifiedRandom>,
    /// The layer's own `Main.TileFrameSeed` (1094/1113), stepped as `Main.DoDraw` steps it, from the same start as the
    /// NPC layer's (`VALIDATION_RULES.md`, the 2026-12-08 row on `TileFrameSeed`).
    tile_frame_seed: TileFrameSeed,
    /// `Main.dayTime` and `Main.time` (the dump's world part, held; 7d4: the Empress projectiles' enraged colour).
    day_time: bool,
    world_time: f64,
    /// `Lighting.AddLight` calls made by the draws (7d5a), for the light engine's next frame ([`Projs::take_lights`]).
    light_calls: RefCell<Vec<(i32, i32, [f32; 3])>>,
    /// The client's copy of `localAI[1..2]` that 383's draw writes (7d5a follow-up, the user's decision of 2026-12-08),
    /// per slot with the type it belongs to: seeded from the snapshot row when the slot's projectile appears (a new slot
    /// or another type; a spawn that keeps the type cannot be seen in one held tick, as the NPC layer's frame state).
    draw_local_ai: BTreeMap<i32, (i32, Cell<[f32; 2]>)>,
    pub frame: Counts,
    pub total: Counts,
}

impl Projs {
    /// The layer when `TRS_PROJ=1`, else `None`.
    pub fn from_env() -> Option<Self> {
        if std::env::var("TRS_PROJ").ok().as_deref() != Some("1") {
            return None;
        }
        let snap = crate::entities::source_snapshot();
        let rows: Vec<EntitySnap> = snap.entities.iter().filter(|r| r.kind == SNAP_PROJECTILE).copied().collect();
        let n = rows.iter().filter(|r| drawable(r.type_)).count();
        eprintln!("[client] projectiles on (TRS_PROJ=1): {} rows, {} drawable ({} ported types)", rows.len(), n, PORTED_DRAW.len());
        let players: Vec<EntitySnap> = snap.entities.iter().filter(|r| r.kind == SNAP_PLAYER).copied().collect();
        let global_time = if snap.has_clocks { snap.world.global_time_wrapped_hourly } else { 0.0 };
        let mut layer = Self::new(rows, global_time).with_owners(players, snap.players).with_trails(snap.trail_rows, snap.trail_points);
        if snap.has_clocks {
            layer.time_for_visual_effects = snap.world.time_for_visual_effects;
        }
        layer.day_time = snap.world.day_time != 0;
        layer.world_time = snap.world.time;
        Some(layer)
    }

    pub fn new(rows: Vec<EntitySnap>, global_time: f32) -> Self {
        Self {
            rows,
            players: Vec::new(),
            player_table: Vec::new(),
            trail_rows: Vec::new(),
            trail_points: Vec::new(),
            tex: BTreeMap::new(),
            global_time,
            time_for_visual_effects: 0.0,
            mouse_text: MouseTextPulse::default(),
            accumulator: 0.0,
            draw_rand: RefCell::new(UnifiedRandom::new(DRAW_SEED)),
            tile_frame_seed: TileFrameSeed::default(),
            day_time: true,
            world_time: 13500.0,
            light_calls: RefCell::new(Vec::new()),
            draw_local_ai: BTreeMap::new(),
            frame: Counts::default(),
            total: Counts::default(),
        }
    }

    /// Steps the client clocks the draw reads (`Main.mouseTextColor`) for the ticks due for `elapsed`.
    pub fn advance(&mut self, elapsed: Duration) {
        self.accumulator += elapsed.as_secs_f64();
        let due = ((self.accumulator * TICKS_PER_SECOND).floor() as u32).min(MAX_TICKS_PER_FRAME);
        self.accumulator -= f64::from(due) / TICKS_PER_SECOND;
        if self.accumulator > 1.0 {
            self.accumulator = 0.0;
        }
        for _ in 0..due {
            self.mouse_text.update();
        }
    }

    /// The owners: the snapshot's player rows and player side table.
    pub fn with_owners(mut self, players: Vec<EntitySnap>, table: Vec<PlayerSnap>) -> Self {
        self.players = players;
        self.player_table = table;
        self
    }

    /// The trail side table (only its projectile rows are read).
    pub fn with_trails(mut self, rows: Vec<TrailRow>, points: Vec<TrailPoint>) -> Self {
        self.trail_rows = rows;
        self.trail_points = points;
        self
    }

    pub fn has_rows(&self) -> bool {
        !self.rows.is_empty()
    }

    /// The sheets a row draws with: its `Images/Projectile_<type>`, the instance's glow mask, `Extra_91` for `aiStyle` 1.
    fn names_of(r: &EntitySnap) -> Vec<String> {
        let (t, glow) = (r.type_, r.glow_mask);
        let mut v = vec![format!("Images/Projectile_{t}")];
        if glow >= 0 {
            v.push(format!("Images/Glow_{glow}"));
        }
        if r.ai_style == 1 {
            v.push("Images/Extra_91".to_string());
        }
        v.extend(textures_of(t).iter().map(|n| n.to_string()));
        v.extend(textures_of_b(t).iter().map(|n| n.to_string()));
        v.extend(textures_of_c(t).iter().map(|n| n.to_string()));
        v.extend(textures_of_d(t).iter().map(|n| n.to_string()));
        v.extend(textures_of_e(t));
        v.extend(trs_present::proj_draw_whips::textures_of(t));
        v.extend(trs_present::proj_draw_methods::textures_of(t).iter().map(|n| n.to_string()));
        // 7d5a: the yoyo string and the fishing line; a bobber's catch (`Item_<ai[1]>` at `ai[0]` 1, the bobber block).
        if r.ai_style == 99 || r.status & SNAP_STATUS_PROJ_BOBBER != 0 {
            v.push("Images/FishingLine".to_string());
        }
        if r.status & SNAP_STATUS_PROJ_BOBBER != 0 && r.ai[0] == 1.0 && r.ai[1] > 0.0 && r.ai[1] < 6196.0 {
            v.push(format!("Images/Item_{}", r.ai[1] as i32));
        }
        v
    }

    /// Requests the sheets of the drawable rows (`Images/Projectile_<type>`, its glow mask, `Extra_91` for `aiStyle` 1).
    pub fn prepare(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        self.frame = Counts::default();
        let names: BTreeSet<String> = self.rows.iter().filter(|r| drawable(r.type_)).flat_map(Self::names_of).collect();
        {
            for name in names {
                if self.tex.contains_key(&name) {
                    continue;
                }
                if let Some(id) = content.texture(&name, renderer) {
                    if let Some((w, h)) = size_of(id) {
                        self.tex.insert(name, (id, (w as i32, h as i32)));
                    }
                }
            }
        }
    }

    pub fn draw(&mut self, v: &WorldView, px: (u32, u32), alpha: f32, out: &mut Vec<Sprite>) {
        let (cam, _, _) = Effects::screen(v, px);
        let nw = v.env.light.clone().map(|light| NativeWorld::new(&v.world, light));
        // The start of vanilla's `DoDraw`: `TileFrameSeed` steps on every fifth frame.
        self.tile_frame_seed.on_draw();
        let mut frame = Counts::default();
        for r in self.rows.iter().filter(|r| drawable(r.type_)) {
            if r.hide != 0 {
                frame.hidden += 1;
                continue;
            }
            let ty = r.type_;
            let (ai, lai) = (r.ai, r.local_ai);
            let glow_mask = i32::from(r.glow_mask);
            let Some(&(tex, size)) = self.tex.get(&format!("Images/Projectile_{ty}")) else {
                frame.waiting += 1;
                continue;
            };
            let glow = if glow_mask >= 0 { self.tex.get(&format!("Images/Glow_{glow_mask}")).copied() } else { None };
            if glow_mask >= 0 && glow.is_none() {
                frame.waiting += 1;
                continue;
            }
            let position = interp::position([r.prev_x, r.prev_y], [r.x, r.y], alpha);
            let centre = [position[0] + r.width as f32 * 0.5, position[1] + r.height as f32 * 0.5];
            let light_at = |x: f32, y: f32| match &nw {
                Some(nw) => {
                    let c = DustWorld::light_color(nw, (x / 16.0).floor() as i32, (y / 16.0).floor() as i32);
                    [c.r, c.g, c.b, c.a]
                }
                None => [255, 255, 255, 255],
            };
            let light = light_at(centre[0], centre[1]);
            // `Lighting.GetColor(x, y)` at a tile (the 7d3a cases).
            let light_tile = |x: i32, y: i32| match &nw {
                Some(nw) => {
                    let c = DustWorld::light_color(nw, x, y);
                    [c.r, c.g, c.b, c.a]
                }
                None => [255, 255, 255, 255],
            };
            let owner = owner_of(&self.players, &self.player_table, i32::from(r.owner));
            let lights = &self.light_calls;
            let add_light = |i: i32, j: i32, rgb: [f32; 3]| lights.borrow_mut().push((i, j, rgb));
            let uses_owner_light = r.status & SNAP_STATUS_PROJ_USES_OWNER_LIGHT != 0;
            // 30160: `Lighting.GetColor((int)mountedCenter.X / 16, (int)(mountedCenter.Y / 16f))`.
            let owner_light = if uses_owner_light { light_at(owner.mounted_center[0], owner.mounted_center[1]) } else { light };
            let trail = if is_trail_reader(ty, r.ai_style) { trail_for(&self.trail_rows, &self.trail_points, r.index) } else { Vec::new() };
            let p = ProjDraw {
                proj_type: ty,
                ai_style: r.ai_style,
                position,
                width: r.width,
                height: r.height,
                velocity: [r.velocity_x, r.velocity_y],
                scale: r.scale,
                rotation: r.rotation,
                sprite_direction: i32::from(r.sprite_direction),
                direction: i32::from(r.direction),
                gfx_offset_y: r.gfx_offset_y,
                alpha: r.alpha,
                frame: r.frame,
                frame_counter: r.frame_counter as i32,
                ai: [ai[0], ai[1], ai[2]],
                local_ai: [lai[0], lai[1], lai[2]],
                glow_mask,
                bobber: r.status & SNAP_STATUS_PROJ_BOBBER != 0,
                owner_hit_check: r.status & SNAP_STATUS_PROJ_OWNER_HIT_CHECK != 0,
                uses_owner_light,
                preview_dummy: r.status & SNAP_STATUS_PROJ_PREVIEW_DUMMY != 0,
                preview_display_doll: r.status & SNAP_STATUS_PROJ_PREVIEW_DISPLAY_DOLL != 0,
                owner_index: i32::from(r.owner),
                who_am_i: r.index,
                visual_index: i32::from(r.visual_index),
                damage: r.damage,
                extra_updates: i32::from(r.extra_updates),
                light,
                owner_light,
                owner,
                trail: &trail,
                screen: [cam.x, cam.y],
                global_time: self.global_time,
                time_left: r.life,
                mouse_text_color: self.mouse_text.color,
                disco: v.env.anim.disco,
                rand: Some(&self.draw_rand),
            };
            let local_copy = if writes_draw_local_ai(ty) {
                let seed = || (ty, Cell::new([lai[1], lai[2]]));
                let e = self.draw_local_ai.entry(r.index).or_insert_with(seed);
                if e.0 != ty {
                    *e = seed();
                }
                Some(&e.1)
            } else {
                None
            };
            let sheets = Sheets { glow, extra91: self.tex.get("Images/Extra_91").copied() };
            let tex_map = &self.tex;
            let lookup = |name: &str| tex_map.get(name).copied();
            let env = ProjEnv {
                sheet: &lookup,
                light_at: Some(&light_tile),
                screen_size: [px.0 as i32, px.1 as i32],
                time_for_visual_effects: self.time_for_visual_effects,
                tenth_anniversary_world: v.world.tenth_anniversary_world,
                tile_frame_seed: self.tile_frame_seed.seed,
                // The native client does not pause.
                game_paused: false,
                // plan 69, 7g3 g item 3: `Main.GetProjectileDesiredShader` from the owner's dye ids (the type's flags, the row's
                // damage; the owner-less projectile has none). The dye is not drawn yet (7g4): the value feeds the type rules (623, 211).
                entity_shader: trs_present::proj_shader::desired_shader(
                    ty,
                    trs_present::proj_shader::type_flags(ty).3,
                    r.damage,
                    (r.owner != 255).then(|| trs_present::proj_shader::OwnerDyes { c_minion: owner.c_minion, c_grapple: owner.c_grapple, c_pet: owner.c_pet, c_light: owner.c_light }),
                ),
                // No cursor UI yet: the money trough's hover (`TryInteractingWithMoneyTrough`) is never on.
                money_trough: 0,
                // `NPC.ShouldEmpressBeEnraged()` is `Main.dayTime` outside a remix world (the snapshot carries no remix
                // flag nor the remix rage state: plan 69, 7d4 status); `Main.time` from the dump, held.
                empress_enraged: self.day_time,
                world_time: self.world_time,
                // 7d5a: `Lighting.AddLight` from inside the draw (332, 488), forwarded to the light engine by `take_lights`.
                add_light: Some(&add_light),
                // `Lighting.GetColor(x, y, oldColor)`: the light map's tile times the colour (`light_at`).
                light_old: None,
                // `Main.WindForVisuals` (the kites): the world view's wind, as the dust and gore layers read it.
                wind_for_visuals: v.env.wind_for_visuals,
                // No cursor UI yet: the void lens's hover (`TryInteractingWithVoidLens`) is never on.
                void_lens: 0,
                more_lightning_seed: v.world.more_lightning_seed,
                no_lightning_seed: v.world.no_lightning_seed,
                // 383: the slot's own copy of the draw-written `localAI[1..2]`.
                draw_local_ai: local_copy,
            };
            let mut local = Vec::new();
            match draw_env(&p, tex, size, &sheets, &env, &mut local) {
                Route::Generic => {}
                Route::Waiting => {
                    frame.waiting += 1;
                    continue;
                }
                _ => continue,
            }
            out.extend(zoomed(local, v.zoom));
            frame.drawn += 1;
        }
        self.frame.drawn = frame.drawn;
        self.frame.waiting = frame.waiting;
        self.frame.hidden = frame.hidden;
        self.total.drawn += frame.drawn;
        self.total.waiting += frame.waiting;
        self.total.hidden += frame.hidden;
    }

    /// The `Lighting.AddLight` calls the last [`Projs::draw`] made (7d5a: 332, 488), for the light engine.
    pub fn take_lights(&mut self) -> Vec<(i32, i32, [f32; 3])> {
        std::mem::take(self.light_calls.get_mut())
    }

    /// The stand-in boxes of the rows the layer does not draw.
    pub fn stand_in_views(&mut self) -> Vec<EntityView> {
        let views: Vec<EntityView> = self.rows.iter().filter(|r| !drawable(r.type_)).filter_map(view_of).collect();
        self.frame.stand_in = views.len() as u32;
        self.total.stand_in += views.len() as u32;
        views
    }

    pub fn report(&self) -> String {
        let t = self.total;
        format!(
            "projectiles: drawn {}, waiting for a texture {} (frames), hidden {}, stand-in boxes {}, rows {} ({} drawable)",
            t.drawn,
            t.waiting,
            t.hidden,
            t.stand_in,
            self.rows.len(),
            self.rows.iter().filter(|r| drawable(r.type_)).count()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_types_are_drawn_and_read_their_owner() {
        // 57 (aiStyle 20, usesOwnerLight and ownerHitCheck) was held back until 7d2; it draws now.
        assert!(is_ported(1) && drawable(1));
        assert!(is_ported(57) && drawable(57));
        let row = EntitySnap { kind: SNAP_PLAYER, index: 3, x: 100.0, y: 200.0, width: 20, height: 42, direction: -1, held_type: 7, ..EntitySnap::default() };
        let table = [PlayerSnap { index: 3, grav_dir: -1.0, mounted_center: [110.0, 221.0], flags: PLAYER_SNAP_PETTING, petting_proj: 9, owned_counts: [0, 2], ..PlayerSnap::default() }];
        let o = owner_of(&[row], &table, 3);
        assert_eq!((o.direction, o.grav_dir, o.mounted_center, o.held_type, o.petting, o.owned_970), (-1, -1.0, [110.0, 221.0], 7, Some(9), 2));
        // The world's slot (255) and a slot without a row: a fresh Player.
        let fresh = owner_of(&[row], &table, 255);
        assert_eq!((fresh.direction, fresh.grav_dir, fresh.index), (1, 1.0, 255));
    }

    #[test]
    fn a_projectile_trail_is_read_by_kind_and_slot() {
        let rows = [TrailRow { kind: terraria_rs::sim::snapshot::SNAP_NPC, index: 2, type_: 4, len: 1 }, TrailRow { kind: SNAP_PROJECTILE, index: 2, type_: 34, len: 2 }];
        let points = [TrailPoint::default(), TrailPoint { x: 1.0, y: 2.0, rot: 0.5, dir: -1 }, TrailPoint { x: 3.0, y: 4.0, rot: 0.25, dir: 1 }];
        let t = trail_for(&rows, &points, 2);
        assert_eq!(t, vec![ProjTrailPoint { pos: [1.0, 2.0], rot: 0.5, sprite_direction: -1 }, ProjTrailPoint { pos: [3.0, 4.0], rot: 0.25, sprite_direction: 1 }]);
        assert!(trail_for(&rows, &points, 3).is_empty());
    }
}
