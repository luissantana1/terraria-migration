//! Dust and gore in the native client (plan 69, 7b part 3). Behind `TRS_DUST=1`.
//!
//! Each tick (60 per second, a fixed-step accumulator on the client's clock) runs `update_dust` and `update_gores` over a
//! [`NativeWorld`] of the loaded world. The `AddLight` calls those updates make are forwarded to the lighting engine
//! before the frame's light update, as vanilla's per-frame lights are. Drawing happens after the world's light is
//! presented: gore behind the walls and before the tiles (`DrawBackGore`, one frame later as vanilla's flag works), the
//! front gore and the dust after the world (`DrawGore`, `DrawDust`).
//!
//! Spawns come from a test emitter only: the native client has no snapshot effect source yet (the snapshot rows carry no
//! presentation effects). `TRS_DUST_EMITTER=x,y,type` spawns one dust of `type` every few ticks at a tile, and
//! `TRS_GORE_EMITTER=x,y,type` one gore of `type` every second, once its sheet is loaded.
//!
//! Textures: `Images/Dust`, and `Images/Gore_<type>` requested when a gore of that type is first seen (vanilla's
//! `LoadGore` loads them on demand); the sizes are the loaded textures' sizes.

use std::collections::BTreeMap;
use std::time::Duration;

use trs_present::dust::{DustPool, DustWorld, Spawn, Vec2};
use trs_present::dust_draw::{draw_dust, DrawEnv, DustSprite};
use trs_present::draw_list::DrawList;
use trs_present::emote::{new_bubble_npc, Anchor, EmoteEnv, EmotePool, EmoteSheet, EntityKind, EntityPose};
use trs_present::gore::{new_gore, new_gore_perfect, update_gores, GorePool, GORE_ID_COUNT};
use trs_present::gore_draw::{draw_gore, draw_gore_behind, GoreDrawEnv};
use trs_present::dust::{new_dust, update_dust, DustEnv};
use trs_present::npc_frame::DustBurst;
use trs_present::player_shampoo::BodyDust;
use trs_render::{Renderer, Sprite, TextureId};
use trs_world::light::{torch_light, Engine};
use trs_world::rng::UnifiedRandom;
use trs_world::draw::Area;
use trs_world::World;

use crate::content::Content;
use crate::native_world::{load_collision_grid, start_collision_grid, update_collision_grid, LightCall, NativeWorld, Presentation};
use crate::npcs::PendingEffect;
use crate::tile_particles::{self, Facts};
use crate::world_view::WorldView;

/// Vanilla's tick rate: `Main.Update` runs 60 times a second.
const TICKS_PER_SECOND: f64 = 60.0;
/// The most ticks one frame runs, so a long stall does not spiral.
const MAX_TICKS_PER_FRAME: u32 = 8;
/// `maxDustToDraw` at `gfxQuality` 1 (`Main.cs` 17254): `(int)(6000 * (1 * 0.7 + 0.3))`.
/// The presentation stream's seed (fixed, so headless runs repeat).
const SEED: i32 = 1;
const DUST_TEXTURE: &str = "Images/Dust";
/// The dust kind of the NPC frame effects (NPC.cs `ai[0]` 11: `Dust.NewDust(..., 216, ...)`).
const NPC_DUST_KIND: i32 = 216;
/// The emote sheet (`TextureAssets.Extra[48]`, `EmoteBubble`'s sheet) and `EmoteID.Count`.
const EMOTE_SHEET: &str = "Images/Extra_48";
const EMOTE_COUNT: i32 = 151;

/// A test emitter at a tile: where, what, and how often.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Emitter {
    tile: (i32, i32),
    kind: i32,
}

/// `TRS_DUST_EMITTER` / `TRS_GORE_EMITTER` value `x,y,type`.
pub fn parse_emitter(s: &str) -> Option<(i32, i32, i32)> {
    let mut it = s.split(',').map(|p| p.trim().parse::<i32>().ok());
    let v = (it.next()??, it.next()??, it.next()??);
    it.next().is_none().then_some(v)
}

/// The dust and gore state of the client.
pub struct Effects {
    dust: DustPool,
    gore: GorePool,
    /// The presentation stream (`Main.rand` for the effects): spawns, updates and the night-time draws of type 327.
    rng: UnifiedRandom,
    /// `AmbientWindSystem` and the local player's centre while in a graveyard (`None` outside).
    ambient: crate::ambient_wind::AmbientWind,
    ambient_center: Option<Vec2>,
    /// The view's corrupt, crimson and hallow zones (the sand drip's colour).
    pub drip_zones: [bool; 3],
    /// Where drops fell into water since the caller last took them.
    pub ripples: Vec<[f32; 2]>,
    /// The effects of `ParticleOrchestrator` (plan 80, V-6).
    pub particles: crate::particles::WorldParticles,
    /// The players, NPCs and projectiles dust follows (`native_world::snapshot_views`).
    pub views: (Vec<trs_present::dust::PlayerView>, Vec<trs_present::dust::NpcView>, Vec<trs_present::dust::ProjectileView>),
    accumulator: f64,
    ticks: u64,
    dust_emitter: Option<Emitter>,
    gore_emitter: Option<Emitter>,
    /// `Gore` textures by type: `None` while requested, then the texture and its size.
    gore_req: BTreeMap<i32, Option<(TextureId, (i32, i32))>>,
    /// The sizes by type, as [`NativeWorld::gore_sizes`] reads them.
    gore_sizes: Vec<Option<(i32, i32)>>,
    /// `drawBackGore`: set by the last front gore pass, taken by the next behind pass.
    draw_back_gore: bool,
    /// The emote bubbles of the NPC effects (`EmoteBubble.byID`), updated once per tick.
    emotes: EmotePool,
    /// Plan 72, 10a.9 decision 2: the player bubbles of the progress feed, as (host id, local id) pairs.
    host_bubbles: Vec<(i32, i32)>,
    /// NPC effects of the frames that ran before the view had a presented light; spawned when it has one.
    queued: Vec<PendingEffect>,
    /// Plan 72, visual follow-up item 13: the host's hit gore waiting for its sheet (the host's arguments, frames waited).
    pending_gore: Vec<(crate::hit_feed::HitGore, u32)>,
    /// The NPC effects made so far: dust, gore, burst dust and emotes (for the exit report).
    made: [u32; 4],
    /// Textures still loading after the last call (dust and the gore sheets requested).
    pub waiting: usize,
}

impl Effects {
    /// The layer when `TRS_DUST=1`, else `None` (the frame is then exactly as before).
    /// The NPC layer's effects (its dust, gore, burst and emotes) need this layer too, so `TRS_NPCS=1` turns it on.
    pub fn from_env() -> Option<Self> {
        let on = |name: &str| crate::switches::layer_on(name, &["1"]);
        if !on("TRS_DUST") && !on("TRS_NPCS") {
            return None;
        }
        let emitter = |name: &str| {
            let v = std::env::var(name).ok()?;
            let parsed = parse_emitter(&v);
            if parsed.is_none() {
                eprintln!("[client] {name}={v}: expected x,y,type; no emitter");
            }
            parsed.map(|(x, y, kind)| Emitter { tile: (x, y), kind })
        };
        let mut fx = Self::new(emitter("TRS_DUST_EMITTER"), emitter("TRS_GORE_EMITTER"));
        if let Some(g) = fx.gore_emitter {
            fx.request_gore(g.kind);
        }
        eprintln!("[client] dust, gore and emotes on (TRS_DUST=1 or TRS_NPCS=1); emitters: dust {:?}, gore {:?}", fx.dust_emitter, fx.gore_emitter);
        Some(fx)
    }

    fn new(dust_emitter: Option<Emitter>, gore_emitter: Option<Emitter>) -> Self {
        Self {
            dust: DustPool::new(6000),
            gore: GorePool::new(600),
            rng: UnifiedRandom::new(SEED),
            ambient: crate::ambient_wind::AmbientWind::new(),
            ambient_center: None,
            drip_zones: [false; 3],
            ripples: Vec::new(),
            particles: crate::particles::WorldParticles::from_env(),
            views: Default::default(),
            accumulator: 0.0,
            ticks: 0,
            dust_emitter,
            gore_emitter,
            gore_req: BTreeMap::new(),
            gore_sizes: vec![None; GORE_ID_COUNT as usize + 1],
            draw_back_gore: false,
            emotes: EmotePool::new(EMOTE_COUNT),
            host_bubbles: Vec::new(),
            queued: Vec::new(),
            pending_gore: Vec::new(),
            made: [0; 4],
            waiting: 0,
        }
    }

    /// Makes the collision grid (once per world load): of the parts `feed` has got, the later ones follow by `update_collision_grid`;
    /// without a feed of the whole world.
    pub fn load_world(&mut self, world: &World, feed: Option<&crate::tile_feed::TileFeed>) {
        self.particles.clear();
        let made = match feed {
            Some(f) => start_collision_grid(world).map(|()| update_collision_grid(world, &f.seen())),
            None => load_collision_grid(world),
        };
        if let Err(code) = made {
            eprintln!("[client] collision grid: error {code}");
        }
    }

    /// Requests a gore sheet (`Images/Gore_<kind>`) once; `resolve_gore` picks it up when it is ready.
    /// The graveyard state of the local player for `AmbientWindSystem` (`Main.LocalPlayer.ZoneGraveyard` and its centre in world pixels).
    pub fn set_graveyard(&mut self, center: Option<[f32; 2]>) {
        if center.is_some() && self.ambient_center.is_none() {
            for k in crate::ambient_wind::MIST_GORE {
                self.request_gore(k);
            }
        }
        self.ambient_center = center.map(|c| Vec2::new(c[0], c[1]));
    }

    fn request_gore(&mut self, kind: i32) {
        self.gore_req.entry(kind).or_insert(None);
    }

    /// Plan 72, visual follow-up item 13: the host's hit feed. The dust goes into the pool as the host left it after `HitEffect`; the gore
    /// is spawned by the `NewGore` port once its sheet is known (the sheet is requested now). Returns (dust placed, gore queued).
    pub fn apply_hits(&mut self, feed: &crate::hit_feed::HostHitFeed) -> (usize, usize) {
        let dust = feed.dust.iter().filter(|d| crate::hit_feed::insert_dust(&mut self.dust, d)).count();
        self.made[0] += dust as u32;
        for g in &feed.gore {
            self.request_gore(g.kind);
            self.pending_gore.push((g.clone(), 0));
        }
        (dust, feed.gore.len())
    }

    /// Spawns the queued hit gore whose sheet size is known (or that has waited 600 frames: its size is then taken as unknown).
    fn spawn_pending_gore(&mut self, v: &WorldView, light: trs_world::light::LightView) {
        if self.pending_gore.is_empty() {
            return;
        }
        let genv = crate::look_settings::now().gore_env();
        let mut nw = NativeWorld::new(&v.world, light);
        nw.gore_sizes = std::mem::take(&mut self.gore_sizes);
        let queue = std::mem::take(&mut self.pending_gore);
        for (g, waited) in queue {
            let known = nw.gore_sizes.get(g.kind as usize).is_some_and(|s| s.is_some());
            if known || waited >= 600 {
                self.made[2] += 1;
                let i = new_gore(&mut self.gore, &genv, &mut nw, &mut self.rng, Vec2::new(g.position[0], g.position[1]), Vec2::new(g.velocity[0], g.velocity[1]), g.kind, g.scale);
                if i != self.gore.dummy_index() {
                    g.edits.apply(&mut self.gore.gore[i]);
                }
            } else {
                self.pending_gore.push((g, waited + 1));
            }
        }
        self.gore_sizes = std::mem::take(&mut nw.gore_sizes);
    }

    /// Looks up the textures and sizes of the gore types requested or in the pool.
    fn resolve_gore(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        for g in &self.gore.gore {
            if g.active && g.kind > 0 {
                self.gore_req.entry(g.kind).or_insert(None);
            }
        }
        let mut waiting = 0;
        for (&kind, entry) in self.gore_req.iter_mut() {
            if entry.is_some() {
                continue;
            }
            match content.texture(&format!("Images/Gore_{kind}"), renderer) {
                Some(tex) => {
                    if let Some((w, h)) = size_of(tex) {
                        *entry = Some((tex, (w as i32, h as i32)));
                        if let Some(slot) = self.gore_sizes.get_mut(kind as usize) {
                            *slot = Some((w as i32, h as i32));
                        }
                    }
                }
                None => waiting += 1,
            }
        }
        self.waiting = waiting;
    }

    /// The view's dust and gore environment for `view` drawn in `px`: the screen rectangle in world pixels, and the
    /// floored top left the world is drawn at (`cam`, the screen position).
    /// The body's dust sink for this view (`None` until the view has a presented light, as the effects wait for one).
    pub fn body_dust<'a>(&'a mut self, v: &'a WorldView, px: (u32, u32)) -> Option<BodyDustSink<'a>> {
        let light = v.env.light.clone()?;
        let (cam, sw, sh) = Self::screen(v, px);
        Some(BodyDustSink { gore: &mut self.pending_gore, gore_req: &mut self.gore_req, pool: &mut self.dust, env: dust_env(cam, sw, sh), world: NativeWorld::new(&v.world, light) })
    }

    pub fn screen(v: &WorldView, px: (u32, u32)) -> (Vec2, i32, i32) {
        let tl = v.top_left(px);
        let cam = Vec2::new(tl[0].floor(), tl[1].floor());
        let (w, h) = ((px.0 as f32 / v.zoom) as i32, (px.1 as f32 / v.zoom) as i32);
        (cam, w, h)
    }

    /// Advances the ticks due for `elapsed` and forwards the `AddLight` calls they made to the engine. Call before the
    /// view's light update. Does nothing until the view has a presented light (the first light frame).
    pub fn advance(&mut self, v: &mut WorldView, px: (u32, u32), elapsed: Duration, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        self.resolve_gore(content, renderer, size_of);
        let Some(light) = v.env.light.clone() else { return };
        self.spawn_pending_gore(v, light.clone());
        self.accumulator += elapsed.as_secs_f64();
        let due = (self.accumulator * TICKS_PER_SECOND).floor() as u32;
        let due = due.min(MAX_TICKS_PER_FRAME);
        self.accumulator -= f64::from(due) / TICKS_PER_SECOND;
        if self.accumulator > 1.0 {
            self.accumulator = 0.0;
        }
        let (cam, sw, sh) = Self::screen(v, px);
        for _ in 0..due {
            self.ticks += 1;
            let denv = dust_env(cam, sw, sh);
            let genv = crate::look_settings::now().gore_env();
            let calls = {
                let mut nw = NativeWorld::new(&v.world, light.clone());
                nw.gore_sizes = std::mem::take(&mut self.gore_sizes);
                nw.wind_for_visuals = v.env.wind_for_visuals;
                (nw.players, nw.npcs, nw.projectiles) = std::mem::take(&mut self.views);
                if let Some(e) = self.dust_emitter.filter(|_| self.ticks % 4 == 0) {
                    let pos = Vec2::new(e.tile.0 as f32 * 16.0 + 8.0, e.tile.1 as f32 * 16.0 + 8.0);
                    new_dust(&mut self.dust, &denv, &mut nw, &mut self.rng, Spawn::at(pos, e.kind));
                }
                if let Some(e) = self.gore_emitter.filter(|e| self.ticks % 60 == 0 && nw.gore_sizes.get(e.kind as usize).is_some_and(|s| s.is_some())) {
                    let pos = Vec2::new(e.tile.0 as f32 * 16.0 + 8.0, e.tile.1 as f32 * 16.0 + 8.0);
                    new_gore_perfect(&mut self.gore, &genv, &mut nw, &mut self.rng, pos, Vec2::new(0.0, -2.0), e.kind, 1.0);
                }
                if let Some(c) = self.ambient_center {
                    self.ambient.update(&mut self.gore, &genv, &mut nw, &mut self.rng, c);
                }
                // What the placed tiles give off (vanilla: inside the tile draw, once per update).
                let mut tiles = tile_particles::Emitter {
                    dust: &mut self.dust,
                    gore: &mut self.gore,
                    denv: &denv,
                    genv: &genv,
                    nw: &mut nw,
                    rng: &mut self.rng,
                    world: &v.world,
                    env: &v.env,
                    facts: Facts {
                        water_style: v.water_style,
                        zones: self.drip_zones,
                    },
                    wanted: Vec::new(),
                    particles: Vec::new(),
                };
                tiles.run(Area::for_view(cam.x, cam.y, sw as f32, sh as f32, v.world.width as i32, v.world.height as i32), self.ticks);
                self.particles.water_style = v.water_style;
                self.particles.add(std::mem::take(&mut tiles.particles));
                for kind in tiles.wanted {
                    self.gore_req.entry(kind).or_insert(None);
                }
                self.particles.tick(&mut self.dust, &mut self.gore, &denv, &genv, &mut nw, &mut self.rng);
                for g in &self.gore.gore {
                    if g.active && g.kind > 0 {
                        self.gore_req.entry(g.kind).or_insert(None);
                    }
                }
                update_dust(&mut self.dust, &denv, &mut nw, &mut self.rng);
                update_gores(&mut self.gore, &mut self.dust, &denv, &genv, &mut nw, &mut self.rng);
                self.gore_sizes = std::mem::take(&mut nw.gore_sizes);
                self.views = (std::mem::take(&mut nw.players), std::mem::take(&mut nw.npcs), std::mem::take(&mut nw.projectiles));
                self.ripples.extend(nw.presentation.iter().filter_map(|p| match p {
                    Presentation::Ripple { position } => Some([position.x, position.y]),
                    _ => None,
                }));
                self.ripples.truncate(200);
                self.particles.sounds.extend(nw.presentation.iter().filter_map(crate::audio_adapt::presentation).map(crate::sound_effects::FxSound::Legacy));
                self.emotes.update_all();
                std::mem::take(&mut nw.light_calls)
            };
            forward_lights(v.lighting.as_mut(), &v.env, calls);
        }
    }

    /// Spawns the effects of the NPC frames (`FrameEffects`): the dust (NPC.cs `ai[0]` 11: size 3x6 at the centre plus
    /// `(-direction * 8 - 5, 3)`, speed `(-direction, 1)` halved, scale 0.8, kind 216), the gore (`ai[0]` 11: `NewGore` at
    /// the centre minus `direction * 8` in x, velocity halved with `Y = |Y|` and `X = -|X| * direction`), the dust burst
    /// (`ai[0]` 6) and the emote bubble (anchored to the NPC). Effects of frames before the view has a presented light wait
    /// in a queue. The NPC layer calls this once per frame with the ticks that frame ran.
    pub fn spawn_npc_effects(&mut self, v: &WorldView, px: (u32, u32), pending: &[PendingEffect]) {
        self.queued.extend_from_slice(pending);
        let Some(light) = v.env.light.clone() else { return };
        let queued = std::mem::take(&mut self.queued);
        let (cam, sw, sh) = Self::screen(v, px);
        let denv = dust_env(cam, sw, sh);
        let genv = crate::look_settings::now().gore_env();
        let mut nw = NativeWorld::new(&v.world, light);
        nw.gore_sizes = std::mem::take(&mut self.gore_sizes);
        for p in &queued {
            let dir = p.direction as f32;
            self.made[0] += p.fx.dust;
            for _ in 0..p.fx.dust {
                let position = Vec2::new(p.center[0] - dir * 8.0 - 5.0, p.center[1] + 3.0);
                let spawn = Spawn { width: 3, height: 6, speed_x: -dir, speed_y: 1.0, ..Spawn::at(position, NPC_DUST_KIND) };
                let i = new_dust(&mut self.dust, &denv, &mut nw, &mut self.rng, spawn);
                let d = &mut self.dust.dust[i];
                d.velocity = Vec2::new(d.velocity.x * 0.5, d.velocity.y * 0.5);
                d.scale = 0.8;
            }
            if let Some(kind) = p.fx.gore_type {
                self.made[2] += 1;
                let position = Vec2::new(p.center[0] - dir * 8.0, p.center[1]);
                let i = new_gore(&mut self.gore, &genv, &mut nw, &mut self.rng, position, Vec2::new(0.0, 0.0), kind, 1.0);
                let g = &mut self.gore.gore[i];
                let halved = Vec2::new(g.velocity.x / 2.0, g.velocity.y / 2.0);
                g.velocity = Vec2::new(-halved.x.abs() * dir, halved.y.abs());
            }
            if let Some(b) = p.fx.burst {
                self.made[1] += 8;
                burst_dust(&mut self.dust, &denv, &mut nw, &mut self.rng, p.center, &b);
            }
            // 574/575's flame dust (NPC.cs 68790-68840): the 8 at frame 9, then the two `Main.rand.Next(max) == 0` dust between
            // `vector4 + (oldPos[3] - position)` and `vector4`, drawn from the presentation stream.
            if let Some(f) = p.fx.flame {
                let at = Vec2::new(p.center[0] + f.offset[0], p.center[1] + f.offset[1]);
                if f.burst {
                    for _ in 0..8 {
                        self.made[1] += 1;
                        let i = new_dust(&mut self.dust, &denv, &mut nw, &mut self.rng, Spawn { width: 0, height: 0, alpha: 100, ..Spawn::at(at, 6) });
                        let d = &mut self.dust.dust[i];
                        d.velocity = Vec2::new(d.velocity.x * 3.0, d.velocity.y * 3.0);
                        d.scale = 0.6;
                        d.fade_in = 1.2;
                        d.no_gravity = true;
                        d.no_light = true;
                    }
                }
                if let (Some(max), Some(delta)) = (f.pair_max, p.old_delta) {
                    let back = Vec2::new(at.x + delta[0], at.y + delta[1]);
                    for n in 0..2 {
                        if self.rng.next_max(max) == 0 {
                            self.made[1] += 1;
                            let amount = n as f32 / 10.0 + 0.1;
                            let pos = Vec2::new(back.x + (at.x - back.x) * amount, back.y + (at.y - back.y) * amount);
                            let i = new_dust(&mut self.dust, &denv, &mut nw, &mut self.rng, Spawn { width: 0, height: 0, alpha: 50, ..Spawn::at(pos, 6) });
                            let d = &mut self.dust.dust[i];
                            d.scale = 0.3;
                            d.fade_in = 1.5;
                            d.no_gravity = true;
                            d.no_light = true;
                        }
                    }
                }
            }
            // An NPC's single dust: a Skeletron Prime arm's (Main.cs 23062-23064: kind 6, 30 x 10, scale 2.5), a Skeletron hand's
            // (22974-22976: kind 5, scale 2) or 23's (NPC.cs 74955-74961: kind 6, alpha 100, scale 2, velocity * 0.3); no gravity.
            if let Some(d) = p.arm_dust {
                self.made[0] += 1;
                let spawn = Spawn { width: d.size.0, height: d.size.1, speed_x: d.speed[0], speed_y: d.speed[1], alpha: d.alpha, scale: d.scale, ..Spawn::at(Vec2::new(d.at[0], d.at[1]), d.kind) };
                let i = new_dust(&mut self.dust, &denv, &mut nw, &mut self.rng, spawn);
                let dust = &mut self.dust.dust[i];
                dust.no_gravity = true;
                if d.slow != 1.0 {
                    dust.velocity = Vec2::new(dust.velocity.x * d.slow, dust.velocity.y * d.slow);
                }
            }
            // The snapshot-data singles' `Dust.NewDust` (plan 69, 7c part 5: 60, 150, 151, 589, 634): `offset` is the absolute
            // position and `size` the box (the NPC layer resolves both); then `noGravity`, `noLight` and the velocity times `slow`.
            if let Some(d) = p.fx.npc_dust {
                for _ in 0..d.count {
                    self.made[0] += 1;
                    let (w, h) = d.size.unwrap_or((0, 0));
                    let spawn = Spawn { width: w, height: h, speed_x: d.speed[0], speed_y: d.speed[1], alpha: d.alpha, scale: d.scale, ..Spawn::at(Vec2::new(d.offset[0], d.offset[1]), d.kind) };
                    let i = new_dust(&mut self.dust, &denv, &mut nw, &mut self.rng, spawn);
                    let dust = &mut self.dust.dust[i];
                    dust.no_gravity = d.no_gravity;
                    dust.no_light = d.no_light;
                    if d.slow != 1.0 {
                        dust.velocity = Vec2::new(dust.velocity.x * d.slow, dust.velocity.y * d.slow);
                    }
                }
            }
            if let Some((emote, time)) = p.fx.emote {
                self.made[3] += 1;
                self.emotes.new_bubble(emote, Anchor::Entity { kind: EntityKind::Npc, index: p.index }, time);
            }
            // `ai[0]` 7/19 (`NewBubbleNPC`): the emote is `PickNPCEmote` over the tick's context, drawn from the
            // presentation stream (the context is `None` when the NPC row is not in the snapshot: no bubble then).
            if let (Some(pb), Some(ctx)) = (p.fx.pick_bubble, p.pick.as_ref()) {
                if let Some(index) = if pb.on_neighbour { p.neighbour } else { Some(p.index) } {
                    self.made[3] += 1;
                    new_bubble_npc(&mut self.emotes, ctx, &mut self.rng, Anchor::Entity { kind: EntityKind::Npc, index }, pb.time);
                }
            }
            // `ai[0]` 16 (two `NewBubble`s, the NPC's then its neighbour's; fixed emotes).
            if let (Some(pair), Some(nb)) = (p.fx.pair, p.neighbour) {
                self.made[3] += 2;
                self.emotes.new_bubble(pair.this, Anchor::Entity { kind: EntityKind::Npc, index: p.index }, pair.time);
                self.emotes.new_bubble(pair.neighbour, Anchor::Entity { kind: EntityKind::Npc, index: nb }, pair.time);
            }
        }
        self.gore_sizes = std::mem::take(&mut nw.gore_sizes);
    }

    /// Plan 72, 10a.9 decision 2 (2026-12-19): the player emote bubbles of the progress feed. A host bubble that is not known yet
    /// becomes a bubble anchored to the player (the host's emote, life and start life), and the local clock runs it down; a bubble
    /// the host has dropped (or the local clock has ended) leaves the map. The NPC bubbles stay the NPC effects' own.
    pub fn sync_player_bubbles(&mut self, feed: &[crate::progress_feed::HostBubble]) {
        // A host bubble the feed no longer lists has been dropped by the host: it leaves the map now. One whose local clock has ended is
        // forgotten (it is not on the map any more).
        let mut kept = Vec::with_capacity(self.host_bubbles.len());
        for (host_id, local) in std::mem::take(&mut self.host_bubbles) {
            let on_map = self.emotes.bubbles.iter().any(|b| b.id == local);
            if !on_map {
                continue;
            }
            if feed.iter().any(|f| f.id == host_id) {
                kept.push((host_id, local));
            } else {
                self.emotes.bubbles.retain(|b| b.id != local);
            }
        }
        self.host_bubbles = kept;
        for hb in feed {
            if self.host_bubbles.iter().any(|(h, _)| *h == hb.id) {
                continue;
            }
            let anchor = Anchor::Entity { kind: EntityKind::Player, index: usize::from(hb.player) };
            let local = self.emotes.new_bubble(hb.emote, anchor, hb.life_start);
            if let Some(b) = self.emotes.bubbles.iter_mut().find(|b| b.id == local) {
                b.life_time = hb.life;
            }
            self.host_bubbles.push((hb.id, local));
        }
    }

    /// The emote bubbles (`EmoteBubble.DrawAll`, drawn after the world and the NPCs): `pose` gives an anchored NPC's pose
    /// (none drops the bubble). Waits for the sheet `Images/Extra_48`.
    #[allow(clippy::too_many_arguments)]
    pub fn bubbles(
        &mut self,
        v: &WorldView,
        px: (u32, u32),
        content: &mut Content,
        renderer: &dyn Renderer,
        size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>,
        pose: &dyn Fn(EntityKind, usize) -> Option<EntityPose>,
        out: &mut Vec<Sprite>,
    ) {
        if self.emotes.bubbles.is_empty() {
            return;
        }
        let Some(texture) = content.texture(EMOTE_SHEET, renderer) else { return };
        let Some((w, h)) = size_of(texture) else { return };
        let (cam, sw, sh) = Self::screen(v, px);
        let env = EmoteEnv { screen_position: cam, screen_width: sw, screen_height: sh, reverse_gravity: false };
        let sheet = EmoteSheet { texture, width: w as i32, height: h as i32 };
        let mut list = DrawList::default();
        self.emotes.draw_all(&mut list, 0, &env, &sheet, pose, &|_| None);
        let mut sprites = Vec::new();
        list.append_sorted(&mut sprites);
        out.extend(zoomed(sprites, v.zoom));
    }

    /// The live effects, for the exit report: dust, gore and emote bubbles, and the NPC effects queued (no light yet).
    pub fn summary(&self) -> String {
        let dust = self.dust.dust.iter().filter(|d| d.active).count();
        let gore = self.gore.gore.iter().filter(|g| g.active).count();
        let [d, b, g, e] = self.made;
        format!(
            "effects: live dust {dust}, gore {gore}, emote bubbles {}; made: dust {d}, burst dust {b}, gore {g}, emotes {e}; queued NPC effects {}",
            self.emotes.bubbles.len(),
            self.queued.len()
        )
    }

    /// Dust a draw makes (plan 80): spawned as asked, standing still.
    pub fn spawn_still(&mut self, v: &WorldView, px: (u32, u32), all: &[Spawn]) {
        let Some(light) = v.env.light.clone().filter(|_| !all.is_empty()) else { return };
        let (cam, sw, sh) = Self::screen(v, px);
        let mut nw = NativeWorld::new(&v.world, light);
        for s in all {
            let i = new_dust(&mut self.dust, &dust_env(cam, sw, sh), &mut nw, &mut self.rng, *s);
            self.dust.dust[i].velocity = Vec2::new(0.0, 0.0);
        }
    }

    /// Dust that flies: what to spawn, its speed, its `fadeIn`; without gravity.
    pub fn spawn_flying(&mut self, v: &WorldView, px: (u32, u32), all: &[(Spawn, [f32; 2], f32)]) {
        let Some(light) = v.env.light.clone().filter(|_| !all.is_empty()) else { return };
        let (cam, sw, sh) = Self::screen(v, px);
        let mut nw = NativeWorld::new(&v.world, light);
        for (s, velocity, fade_in) in all {
            let i = new_dust(&mut self.dust, &dust_env(cam, sw, sh), &mut nw, &mut self.rng, *s);
            let d = &mut self.dust.dust[i];
            (d.position, d.velocity, d.fade_in, d.no_gravity) = (s.position, Vec2::new(velocity[0], velocity[1]), *fade_in, true);
            d.scale = s.scale;
        }
    }

    /// The Moon Lord's core opens its eye (`FindFrame`, NPC.cs 72870): the lids fly off.
    pub fn core_opens(&mut self, v: &WorldView, px: (u32, u32), at: [f32; 2]) {
        for (kind, d) in [(619, [-10.0, -15.0]), (620, [10.0, -15.0]), (621, [-10.0, 15.0]), (622, [10.0, 15.0])] {
            self.request_gore(kind);
            let g = crate::hit_feed::HitGore { position: [at[0] + d[0], at[1] + d[1]], velocity: [0.0; 2], kind, scale: 1.0, edits: Default::default() };
            self.pending_gore.push((g, 0));
        }
        let Some(light) = v.env.light.clone() else { return };
        let (cam, sw, sh) = Self::screen(v, px);
        let mut nw = NativeWorld::new(&v.world, light);
        for _ in 0..50 {
            new_dust(&mut self.dust, &dust_env(cam, sw, sh), &mut nw, &mut self.rng, Spawn { width: 46, height: 66, ..Spawn::at(Vec2::new(at[0], at[1]), 209) });
        }
    }

    /// The gore behind the walls (`DrawBackGore`): drawn when the last front gore pass saw a drip out of frame.
    /// Sets `v.behind`, which the view's next draw takes.
    pub fn behind(&mut self, v: &mut WorldView, px: (u32, u32)) {
        let mut out = Vec::new();
        if self.draw_back_gore {
            self.draw_back_gore = false;
            let (cam, _, _) = Self::screen(v, px);
            let (light, tex) = self.frame_inputs(v);
            let nw = NativeWorld::new(&v.world, light);
            let lightf = |x: i32, y: i32| DustWorld::light_color(&nw, x, y);
            let sizes = |k: i32| tex.get(&k).map(|t| t.1);
            let texture = |k: i32| tex.get(&k).expect("gore sizes come with a texture").0;
            draw_gore_behind(&self.gore, &GoreDrawEnv { screen_position: cam }, &lightf, &texture, &sizes, &mut out);
        }
        v.behind = zoomed(out, v.zoom);
    }

    /// The particles behind the players or over them; the strips of lightning go to `strips`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_particles(&mut self, over: bool, v: &WorldView, px: (u32, u32), look: trs_present::item_world::ItemDraw, dyes: Option<&DustDyeCtx<'_>>, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, out: &mut Vec<Sprite>, strips: &mut Vec<crate::projectiles::MiscOwned>) {
        let Some(light) = v.env.light.clone().filter(|_| !self.particles.is_empty()) else { return };
        let nw = NativeWorld::new(&v.world, light);
        let mut particles = std::mem::take(&mut self.particles);
        let mut dye = |s: &mut Sprite, index: i32, direction: i32| {
            if let Some(ctx) = dyes {
                let sheet = size_of(s.texture).map_or([0.0; 2], |(w, h)| [w as f32, h as f32]);
                let worn = trs_present::dust_dye::Residue { direction: direction as f32, ..trs_present::dust_dye::Residue::stand_in(sheet) };
                self.dust_dye(s, index as u32, &DustDyeCtx { time: ctx.time, residue: Some(worn), images: ctx.images }, size_of);
            }
        };
        particles.draw(over, &nw, Self::screen(v, px).0, px, v.zoom, look, look.global_time, &mut dye, out, strips);
        self.particles = particles;
    }

    /// The light and the gore textures the draws read this frame.
    fn frame_inputs(&self, v: &WorldView) -> (trs_world::light::LightView, BTreeMap<i32, (TextureId, (i32, i32))>) {
        let light = v.env.light.clone().unwrap_or_default();
        let tex = self.gore_req.iter().filter_map(|(&k, e)| e.map(|e| (k, e))).collect();
        (light, tex)
    }

    /// The dust and the front gore, after the world: `DrawGore` (which sets the flag for the next frame's behind pass),
    /// then `DrawDust`. Appends to `out`.
    /// `dyes` (`TRS_DYES=1`): the dust dyes' inputs (plan 69, 7g3 g item 5); `None` draws every dust plain.
    pub fn front(&mut self, v: &WorldView, px: (u32, u32), content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, dyes: Option<&DustDyeCtx<'_>>, out: &mut Vec<Sprite>) {
        if v.env.light.is_none() {
            return;
        }
        let (cam, sw, sh) = Self::screen(v, px);
        let (light, tex) = self.frame_inputs(v);
        let nw = NativeWorld::new(&v.world, light);
        let lightf = |x: i32, y: i32| DustWorld::light_color(&nw, x, y);
        let sizes = |k: i32| tex.get(&k).map(|t| t.1);
        let texture = |k: i32| tex.get(&k).expect("gore sizes come with a texture").0;
        let mut gore_out = Vec::new();
        let res = draw_gore(&self.gore, &GoreDrawEnv { screen_position: cam }, &lightf, &texture, &sizes, &mut gore_out);
        self.draw_back_gore = res.draw_back_gore;
        let mut dust_out: Vec<DustSprite> = Vec::new();
        if let Some(dust_texture) = content.texture(DUST_TEXTURE, renderer) {
            let env = DrawEnv {
                screen_position: cam,
                screen_width: sw,
                screen_height: sh,
                max_dust_to_draw: crate::look_settings::now().dust(),
                mouse_text_color: v.env.anim.mouse_text_color,
                day_time: v.sky.day_time,
                disco: v.env.anim.disco,
                dust_texture,
            };
            draw_dust(&mut self.dust, &env, &lightf, &mut self.rng, &mut dust_out);
        } else {
            self.waiting += 1;
        }
        out.extend(zoomed(gore_out, v.zoom));
        let mut dust_sprites: Vec<Sprite> = Vec::with_capacity(dust_out.len());
        for d in dust_out {
            let mut s = d.sprite;
            if let (Some(ctx), Some(idx)) = (dyes, d.shader) {
                self.dust_dye(&mut s, idx, ctx, size_of);
            }
            dust_sprites.push(s);
        }
        out.extend(zoomed(dust_sprites, v.zoom));
    }
}

/// The inputs of the dust dyes (plan 69, 7g3 g item 5): `uTime`, what the last dyed player quad left in the effect, and the
/// loaded dye images.
pub struct DustDyeCtx<'a> {
    pub time: f32,
    pub residue: Option<trs_present::dust_dye::Residue>,
    pub images: &'a BTreeMap<String, trs_render::DyeImageId>,
}

impl Effects {
    /// Gives a dust sprite its dye pass and block: `DrawDust`'s `dust.shader.Apply(null)`. A team or unwired dye stays plain.
    fn dust_dye(&mut self, s: &mut Sprite, index: u32, ctx: &DustDyeCtx<'_>, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        use trs_present::dust_dye::{dust_dye, DustDye, Residue};
        let sheet = size_of(s.texture).map_or([0.0, 0.0], |(w, h)| [w as f32, h as f32]);
        let residue = ctx.residue.unwrap_or_else(|| Residue::stand_in(sheet));
        match dust_dye(index, ctx.time, &residue, &|k| ctx.images.contains_key(k)) {
            DustDye::Drawn(id, block, image) => {
                s.shader = id;
                s.dye = Some(block);
                s.dye_image = image.and_then(|k| ctx.images.get(k).copied());
            }
            DustDye::None | DustDye::Team | DustDye::Unwired(_) => {}
        }
    }
}

/// `ai[0]` 6's dust burst (NPC.cs 69880-69892): eight dust at `center + offset`, each with its kind and speed, velocity
/// `+ direction * 1.5` in x, position minus 4, velocity doubled and the scale the caller drew.
fn burst_dust(pool: &mut DustPool, denv: &DustEnv, nw: &mut NativeWorld, rng: &mut UnifiedRandom, center: [f32; 2], b: &DustBurst) {
    let at = Vec2::new(center[0] + b.offset[0], center[1] + b.offset[1]);
    for l in 0..8 {
        let spawn = Spawn { scale: 1.2, speed_x: b.speed[0], speed_y: b.speed[1], ..Spawn::at(at, b.kinds[l]) };
        let i = new_dust(pool, denv, nw, rng, spawn);
        let d = &mut pool.dust[i];
        d.velocity.x += b.direction as f32 * 1.5;
        d.position = Vec2::new(d.position.x - 4.0, d.position.y - 4.0);
        d.velocity = Vec2::new(d.velocity.x * 2.0, d.velocity.y * 2.0);
        d.scale = b.scales[l];
    }
}

/// The shampoo layer's dust slots (7e8-s3, `BodyDust`): the effects' pool with the view's native world, so the body's
/// `Dust.NewDust` calls spawn into the same `Main.dust` the effects draw. The world's `AddLight` calls are not forwarded
/// (the shampoo dust is `noLight`, and its spawn makes none).
pub struct BodyDustSink<'a> {
    pool: &'a mut DustPool,
    gore: &'a mut Vec<(crate::hit_feed::HitGore, u32)>,
    gore_req: &'a mut BTreeMap<i32, Option<(TextureId, (i32, i32))>>,
    env: DustEnv,
    world: NativeWorld<'a>,
}

impl BodyDust for BodyDustSink<'_> {
    fn new_dust(&mut self, s: Spawn, rng: &mut terraria_rs::unified_random::UnifiedRandom) -> usize {
        new_dust(self.pool, &self.env, &mut self.world, rng, s)
    }

    fn dust(&mut self, i: usize) -> &mut trs_present::dust::Dust {
        &mut self.pool.dust[i]
    }

    fn new_gore(&mut self, g: trs_present::player_shampoo::BodyGore) {
        self.gore_req.entry(g.kind).or_insert(None);
        let edits = crate::hit_feed::GoreEdits { slowed: Some([g.keep, g.up]), sticky: (!g.sticky).then_some(false), ..Default::default() };
        self.gore.push((crate::hit_feed::HitGore { position: [g.position.x, g.position.y], velocity: [g.velocity.x, g.velocity.y], kind: g.kind, scale: g.scale, edits }, 0));
    }
}

/// The dust environment of a view whose screen rectangle is `cam` (floored top left), `sw` x `sh` world pixels.
pub fn dust_env(cam: Vec2, sw: i32, sh: i32) -> DustEnv {
    DustEnv {
        game_menu: false,
        game_paused: false,
        generating_world: false,
        server: false,
        screen_position: cam,
        screen_width: sw,
        screen_height: sh,
        max_dust_to_draw: crate::look_settings::now().dust(),
        child_safety_enabled: !crate::look_settings::now().gore,
        sandstorm_visuals: false,
    }
}

/// Scales sprites drawn at 1x about the view's top left to the zoom, as the world's sprites are.
pub fn zoomed(mut sprites: Vec<Sprite>, zoom: f32) -> Vec<Sprite> {
    for s in &mut sprites {
        s.dst = [s.dst[0] * zoom, s.dst[1] * zoom, s.dst[2] * zoom, s.dst[3] * zoom];
    }
    sprites
}

/// `AddLight` calls as the engine takes them: the colour as given, or the torch's colour times its amount.
fn forward_lights(engine: Option<&mut Engine>, env: &trs_world::draw::DrawEnv, calls: Vec<LightCall>) {
    let Some(engine) = engine else { return };
    for c in calls {
        match c {
            LightCall::Rgb(i, j, rgb) => engine.add_light(i, j, rgb),
            LightCall::Torch(i, j, id, amount) => engine.add_light(i, j, torch_light(env, id, amount)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::Blend;
    use trs_world::light::Engine;

    #[test]
    fn the_host_bubbles_appear_once_and_leave_when_the_host_drops_them() {
        // Plan 72, 10a.9 part 3 item 5: a player bubble of the progress feed (0x8D) is added once, follows the host's list, and leaves
        // the map when the host stops listing it (the NPC bubbles are not touched).
        let mut fx = Effects::new(None, None);
        let b = |id: i32| crate::progress_feed::HostBubble { id, emote: 3, life: 120, life_start: 360, player: 1 };
        fx.sync_player_bubbles(&[b(7)]);
        assert_eq!(fx.emotes.bubbles.len(), 1);
        fx.sync_player_bubbles(&[b(7)]);
        assert_eq!(fx.emotes.bubbles.len(), 1, "the same host id is not added twice");
        fx.sync_player_bubbles(&[b(7), b(8)]);
        assert_eq!(fx.emotes.bubbles.len(), 2, "a new host id is added");
        fx.sync_player_bubbles(&[]);
        assert_eq!(fx.emotes.bubbles.len(), 0, "the host dropped them: they leave the map");
        assert!(fx.host_bubbles.is_empty());
    }

    #[test]
    fn emitter_values_parse_as_x_y_type() {
        assert_eq!(parse_emitter("2095,271,6"), Some((2095, 271, 6)));
        assert_eq!(parse_emitter(" 1 , 2 , 3 "), Some((1, 2, 3)));
        assert_eq!(parse_emitter("1,2"), None);
        assert_eq!(parse_emitter("1,2,3,4"), None);
        assert_eq!(parse_emitter("a,2,3"), None);
    }

    #[test]
    fn light_calls_reach_the_engine_as_rgb_or_torch_colour() {
        let env = trs_world::draw::DrawEnv::default();
        let mut engine = Engine::new(1, 2, 3);
        forward_lights(Some(&mut engine), &env, vec![LightCall::Rgb(4, 5, [0.1, 0.2, 0.3]), LightCall::Torch(6, 7, 0, 0.5)]);
        assert_eq!(engine.per_frame_lights.len(), 2);
        assert_eq!(engine.per_frame_lights[0], (4, 5, [0.1, 0.2, 0.3]));
        let torch = torch_light(&env, 0, 0.5);
        assert_eq!(engine.per_frame_lights[1], (6, 7, torch));
        assert_eq!(torch, [0.5, 0.95 * 0.5, 0.8 * 0.5]);
        // Without a view (unlit), nothing is forwarded and nothing panics.
        forward_lights(None, &env, vec![LightCall::Rgb(0, 0, [1.0; 3])]);
    }

    #[test]
    fn zoom_scales_position_and_size_only() {
        let s = Sprite { rot: 0.0, origin: [1.0, 2.0], flip_x: false, flip_y: false, blend: Blend::Alpha, corners: None, texture: TextureId::WHITE, src: [0.0, 0.0, 4.0, 4.0], dst: [10.0, 20.0, 4.0, 8.0], color: [1.0; 4], shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point };
        let z = zoomed(vec![s], 2.0);
        assert_eq!(z[0].dst, [20.0, 40.0, 8.0, 16.0]);
        assert_eq!(z[0].origin, [1.0, 2.0]);
    }
}
