//! The client's player draw layer (plan 69, 7e1, 7e2). Behind `TRS_PLAYERS=1`.
//!
//! It holds vanilla's player layer registry (`trs_present::player_layers`: the full player list and the head list, in
//! vanilla's order, open to mods through [`PlayerLayer::registry_mut`]) and runs `render_all_layers` over the draw sets the
//! caller gives it each tick. Since 7e2 the draw sets come from the held snapshot dump (`TRS_SNAPSHOT_DUMP`): each
//! player's entity row and side-table row (`PlayerSnap`, version 13) become a [`PlayerDrawInput`] (`input_from_snapshot`),
//! which `boring_setup_front` turns into the [`PlayerDrawSet`] the layers read (`draw_sets_from_snapshot`). The layers
//! draw nothing yet (7e3-7e7). With the flag off nothing here runs (`from_env` returns `None`).
//!
//! The mapping from the rows is `trs_present::player_feed` (checked by `player_drawset_check` on the 303 drawn states). The
//! stand-ins are listed there and in plan 69, "7e2 status": the draw position and the shadow are the caller's arguments
//! (`main.rs` passes the zero position until the camera transform is wired); no colour is computed (the light step).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use terraria_rs::sim::snapshot::{self, EntitySnap, PlayerSnap, Snapshot, WorldSnap};
use terraria_rs::unified_random::UnifiedRandom;
use trs_present::player_body::BodyEnv;
use trs_present::player_shampoo::BodyDust;
use trs_present::player_body_feed::body_quads;
use trs_present::player_drawset::PlayerDrawSet;
use trs_present::player_feed::{draw_sets_from_snapshot, DrawArgs};
use trs_present::player_layers::{render_all_layers, LayerList, PlayerLayerRegistry, RenderReport};
use trs_present::player_quad::{DrawData, FLIP_H, FLIP_V};
use trs_render::{Blend, DyeImageId, Renderer, Sprite, TextureId};

use crate::content::Content;

/// The body's random stream seed: the client's own `UnifiedRandom`, fixed (stand-in: the draw-time jitter of the armour
/// glows is presentation, not the simulation's stream; the seed is not a clock).
const BODY_RNG_SEED: i32 = 20261209;

/// One quad of a window's figure preview: the sprite's fields with the texture size known (the window's UI batch draws it).
/// `dst` is in the figure's own coordinates (the dummy's origin at 0, 0); the window adds its box position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewQuad {
    pub texture: TextureId,
    pub tex_size: [u32; 2],
    pub src: [f32; 4],
    pub dst: [f32; 4],
    pub color: [f32; 4],
    pub rot: f32,
    pub origin: [f32; 2],
    pub flip_x: bool,
    pub flip_y: bool,
}

/// Draws the projectile of this slot, which a player holds, for this place in the picture's list.
pub type HeldDraw<'a> = &'a mut dyn FnMut(i32, usize) -> Vec<Sprite>;

pub struct PlayerLayer {
    /// `Main.liquidAlpha` (the fishron mount's colour).
    pub liquid_alpha: [f32; 15],
    registry: PlayerLayerRegistry,
    /// The report of the last tick (one per player, the main list).
    pub last: Vec<RenderReport>,
    /// Players of the last snapshot whose front section reports `Unported` (no draw set for them).
    pub unported: usize,
    /// The body's draw-time random stream (the client's own).
    body_rng: UnifiedRandom,
    /// `Player.itemFlameCount` and `itemFlamePos` of the drawn player: vanilla's `PrepareDrawForFrame` rolls them at draw time
    /// (the host never draws), every fifth drawn frame while a flame item is held.
    flame_count: i32,
    flame_pos: [[f32; 2]; 7],
    /// The body's sheets by name: the texture and its size, once loaded.
    body_sheets: BTreeMap<String, (TextureId, (i32, i32))>,
    /// Sheet names the draw asked for that are not loaded yet (loaded by `prepare_body`, the next frame).
    body_asked: RefCell<BTreeSet<String>>,
    /// Players whose body draw is partial (an unported path: their quads are missing) in the last draw.
    pub body_partial: usize,
    /// Players whose body draw is not made (the front section or the colours are unported) in the last draw.
    pub body_none: usize,
    /// Plan 69, 7g3 f: the dyes of the player quads (`TRS_DYES=1`); off, every quad is drawn plain as before.
    dyes: bool,
    /// Quads drawn with an armour dye pass in the last draw (`TRS_DYES=1`).
    pub dye_drawn: usize,
    /// What the last dyed quad left in the shared dye effect (`uImageSize0`, `uDirection`): the input of `DrawDust`'s
    /// `Apply(null)` (plan 69, 7g3 g item 5, `trs_present::dust_dye`). `None` before any dyed quad.
    pub dye_residue: Option<trs_present::dust_dye::Residue>,
    /// Quads whose dye the port does not wire yet in the last draw (drawn plain; `player_dye::Dye::Unwired`).
    pub dye_unwired: usize,
    /// The dye images the player dyes bind (plan 69, 7g3 e), by asset key; loaded by `prepare_dyes`.
    dye_images: BTreeMap<String, DyeImageId>,
    /// What the game says of each player beyond his row (V-8).
    pub looks: BTreeMap<i32, crate::looks::PlayerLooks>,
    /// The players of this layer play in the credits, and are seen so much.
    pub on_stage: Option<f32>,
    /// `ai[1]` of the scythes (1040) by slot.
    scythes: BTreeMap<i32, f32>,
    ticks: u64,
    /// Ticks since the bodies were last drawn (0 to 3): they make particles once a tick.
    new_ticks: u64,
    /// The pictures of [`PASSED`], and the quads of the last draws that go through a pass of their own.
    passed: [[Option<(trs_render::MiscImageId, (i32, i32))>; 3]; 2],
    misc: Vec<crate::projectiles::MiscOwned>,
}

/// Sheets the client draws through a shader pass: the sheet, the pass and its other pictures (`DyeInitializer`).
const PASSED: [(&str, &str, [Option<&str>; 2]); 2] = [("Images/Extra_171", "HallowBoss", [Some("Images/Extra_156"), None]), ("Images/Extra_204", "QueenSlime", [Some("Images/Extra_180"), Some("Images/Extra_179")])];

impl PlayerLayer {
    /// The layer when `TRS_PLAYERS=1`, else `None`. `TRS_DYES=0` turns the player dyes off.
    pub fn from_env() -> Option<Self> {
        if !crate::switches::layer_on("TRS_PLAYERS", &["1"]) {
            return None;
        }
        let registry = PlayerLayerRegistry::vanilla();
        let dyes = crate::switches::layer_on("TRS_DYES", &["1"]);
        eprintln!(
            "[client] players on (TRS_PLAYERS=1): {} main layers, {} head layers; draw sets from TRS_SNAPSHOT_DUMP (7e2); the body draws (7e3 part 3); other layers draw nothing yet (7e4-7e7); dyes {} (TRS_DYES=1, 7g3 f)",
            registry.list(LayerList::Main).len(),
            registry.list(LayerList::Head).len(),
            if dyes { "on" } else { "off" }
        );
        let mut layer = PlayerLayer::with_registry(registry);
        layer.dyes = dyes;
        Some(layer)
    }

    /// The layer of the credits' player: always on.
    pub fn for_stage() -> Self {
        PlayerLayer { dyes: true, ..Self::with_registry(PlayerLayerRegistry::vanilla()) }
    }

    fn with_registry(registry: PlayerLayerRegistry) -> Self {
        PlayerLayer {
            liquid_alpha: std::array::from_fn(|i| (i == 0) as i32 as f32),
            dyes: false,
            dye_drawn: 0,
            dye_residue: None,
            dye_unwired: 0,
            dye_images: BTreeMap::new(),
            looks: BTreeMap::new(),
            on_stage: None,
            scythes: BTreeMap::new(),
            ticks: 0,
            new_ticks: 0,
            passed: Default::default(),
            misc: Vec::new(),
            registry,
            last: Vec::new(),
            unported: 0,
            body_rng: UnifiedRandom::new(BODY_RNG_SEED),
            flame_count: 0,
            flame_pos: [[0.0; 2]; 7],
            body_sheets: BTreeMap::new(),
            body_asked: RefCell::new(BTreeSet::new()),
            body_partial: 0,
            body_none: 0,
        }
    }

    /// Loads the body sheets the last draw asked for (the names it did not have). A name is kept asked until it loads.
    pub fn prepare_body(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        let sheets = &mut self.body_sheets;
        self.body_asked.borrow_mut().retain(|name| match content.texture(name, renderer) {
            Some(id) => match size_of(id) {
                Some((w, h)) => {
                    sheets.insert(name.clone(), (id, (w as i32, h as i32)));
                    false
                }
                None => true,
            },
            None => true,
        });
    }

    /// Every sheet that was asked for is there, or cannot be had.
    pub fn has_all(&self, content: &Content) -> bool {
        self.body_asked.borrow().iter().all(|name| content.failed_key(name))
    }

    /// The pictures of the passes, once a sheet that needs them was asked for.
    pub fn prepare_misc(&mut self, content: &mut Content, renderer: &mut dyn Renderer) {
        for (k, (sheet, _, others)) in PASSED.iter().enumerate() {
            if self.passed[k][0].is_none() && self.body_sheets.contains_key(*sheet) {
                self.passed[k] = [Some(*sheet), others[0], others[1]].map(|n| n.and_then(|n| content.misc_image(n, renderer)));
            }
        }
    }

    pub fn take_misc(&mut self) -> Vec<crate::projectiles::MiscOwned> {
        std::mem::take(&mut self.misc)
    }

    /// Whether `TRS_DYES=1` is on, and the loaded dye images by asset key (for the dust dyes).
    pub fn dye_state(&self) -> (bool, &BTreeMap<String, DyeImageId>) {
        (self.dyes, &self.dye_images)
    }

    /// Loads the dye images the armour dyes name (plan 69, 7g3 e), when `TRS_DYES=1`: once per image, from the content.
    pub fn prepare_dyes(&mut self, content: &mut Content, renderer: &mut dyn Renderer) {
        if !self.dyes {
            return;
        }
        for key in trs_present::player_dye::image_keys() {
            if self.dye_images.contains_key(key) {
                continue;
            }
            if let Some(id) = content.dye_image(key, renderer) {
                self.dye_images.insert(key.to_string(), id);
            }
        }
    }

    /// The body sprites of the held snapshot's players (7e3 part 3): `cam` is the camera's top left (the screen position
    /// the layers subtract), the draw position is each player's world position. Quads whose sheet is not loaded yet are
    /// skipped (they are asked for, and drawn once loaded).
    /// `dust` is the shampoo layer's dust sink (the effects' pool, `None` when the effects are off).
    /// Those of `seated` (they sit or sleep: behind the NPCs, drawn first), or the others.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_body_of(&mut self, seated: &dyn Fn(i32) -> bool, behind: bool, snap: &Snapshot, view: [f32; 2], cam: [f32; 2], out: &mut Vec<Sprite>, dust: Option<&mut dyn BodyDust>, light: Option<&trs_world::light::LightView>, hair: &HairWorld, zoom: f32, held: HeldDraw) {
        self.scythes = snap.entities.iter().filter(|e| e.kind == snapshot::SNAP_PROJECTILE && e.type_ == 1040).map(|e| (e.index, e.ai[1])).collect();
        if behind {
            self.new_ticks = (snap.world.tick as u64).saturating_sub(self.ticks).min(3);
            self.ticks = snap.world.tick as u64;
            (self.body_partial, self.body_none, self.dye_drawn, self.dye_unwired) = (0, 0, 0, 0);
        }
        let mut rows = Vec::new();
        for e in snap.entities.iter().copied().filter(|e| e.kind == snapshot::SNAP_PLAYER && seated(e.index) == behind) {
            match snapshot::player_of(&snap.players, e.index).copied() {
                Some(p) => rows.push((e, p)),
                None => self.body_none += 1,
            }
        }
        self.draw_rows(&snap.world, &rows, view, cam, out, dust, light, hair, true, zoom, held);
    }

    /// The mannequins and hat racks (plan 80, V-5).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_dolls(&mut self, snap: &Snapshot, view: [f32; 2], cam: [f32; 2], out: &mut Vec<Sprite>, light: Option<&trs_world::light::LightView>, hair: &HairWorld, zoom: f32, held: HeldDraw) {
        let row = |e: &EntitySnap| Some((*e, *snapshot::player_of(&snap.players, e.index)?));
        let rows: Vec<_> = snap.entities.iter().filter(|e| e.kind == snapshot::SNAP_PLAYER).filter_map(row).collect();
        self.draw_rows(&snap.world, &rows, view, cam, out, None, light, hair, true, zoom, held);
    }

    /// The body of each row (a player's entity row and side-table row), in order. `draw_body` gives the snapshot's players;
    /// `draw_preview` gives one dummy row (the hair and dresser windows' figures).
    #[allow(clippy::too_many_arguments)]
    fn draw_rows(&mut self, world: &WorldSnap, rows: &[(EntitySnap, PlayerSnap)], view: [f32; 2], cam: [f32; 2], out: &mut Vec<Sprite>, mut dust: Option<&mut dyn BodyDust>, light: Option<&trs_world::light::LightView>, hair: &HairWorld, lit: bool, zoom: f32, held: HeldDraw) {
        let new_ticks = self.new_ticks;
        let dyes = self.dyes;
        let images = &self.dye_images;
        let sheets = &self.body_sheets;
        let asked = &self.body_asked;
        let size = |name: &str| -> (i32, i32) {
            match sheets.get(name) {
                Some(&(_, s)) => s,
                None => {
                    asked.borrow_mut().insert(name.to_string());
                    (0, 0)
                }
            }
        };
        // The light sample of 38_EyebrellaCloud and the mount-54 eyelid / babyBird: the presented light map (plan 68), by tile.
        let light_fn = light.map(|l| move |x: i32, y: i32| l.light(x, y));
        let light_ref: Option<&dyn Fn(i32, i32) -> [f32; 3]> = light_fn.as_ref().map(|f| f as &dyn Fn(i32, i32) -> [f32; 3]);
        for &(e, p) in rows {
            // The world clock is the server's (WorldSnap), not kept on the client.
            let liquid_alpha = self.liquid_alpha;
            // Mannequins (rows without looks) stand still.
            let own = self.looks.get(&{ p.index }).filter(|_| p.display_doll == 0);
            let extra = trs_present::player_body::BodyExtra {
                item_ticks: self.ticks,
                balloon_frame: (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis()) % 800 / 200) as i32,
                scythe: self.scythes.get(&{ p.held_proj }).copied().unwrap_or(0.0),
                shadow_pos: own.map_or([[p.position[0], p.position[1]]; 3], |l| l.shadow_pos),
                shadow_frames: own.map_or([0; 31], |l| l.shadow_frames),
                beard: own.map_or(0, |l| l.beard),
                tint: own.and_then(|l| l.buffs.tint()),
                on_stage: self.on_stage,
            };
            if let (Some(l), Some(sink)) = (own, dust.as_deref_mut()) {
                let who = trs_present::player_buffs::Emitter {
                    index: p.index as usize,
                    position: p.position,
                    velocity: [e.velocity_x, e.velocity_y],
                    width: e.width,
                    height: e.height,
                    gfx_off_y: p.gfx_off_y,
                    misc_counter: p.misc_counter,
                    dead: p.dead != 0,
                };
                (0..new_ticks).for_each(|_| trs_present::player_buffs::particles(&l.buffs, &who, sink, &mut self.body_rng));
            }
            let mut p = p;
            if p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_FLAME != 0 {
                self.flame_count -= 1;
                if self.flame_count <= 0 {
                    self.flame_count = 5;
                    for f in &mut self.flame_pos {
                        f[0] = self.body_rng.next_range(-10, 11).unwrap_or(0) as f32 * 0.15;
                        f[1] = self.body_rng.next_range(-10, 1).unwrap_or(0) as f32 * 0.35;
                    }
                }
                p.item_flame_pos = self.flame_pos;
            }
            let mut env = BodyEnv { screen: cam, size: &size, rand: &mut self.body_rng, global_time: world.global_time_wrapped_hourly, wind: world.wind_speed, liquid_alpha, time_for_visual_effects: world.time_for_visual_effects, mouse_text_color: i32::from(world.mouse_text_color), dust: dust.as_mut().map(|d| &mut **d as &mut (dyn BodyDust + '_)), light: light_ref, lit_colours: lit, extra };
            // Plan 69, 7g3 h (`TRS_DYES=1`): the legacy hair dyes the client wires replace the snapshot's `hair_color` (the
            // input of `body_quads`' hair colour). Other hair dyes and the flag off keep the snapshot's value.
            let p = match (dyes, hair_dye_colour(&e, &p, world, hair, light_ref)) {
                (true, Some(c)) => PlayerSnap { hair_color: [c.r, c.g, c.b, c.a], ..p },
                _ => p,
            };
            match body_quads(&e, &p, &mut env) {
                Ok((quads, held_at, unported)) => {
                    if !unported.is_empty() {
                        self.body_partial += 1;
                    }
                    // Plan 69, 7g3 f: the dye context of this player (vanilla's head rule reads player.head and cHead).
                    let dye_ctx = DyeCtx { head: p.head, c_head: p.c_head, direction: f32::from(e.direction), time: world.global_time_wrapped_hourly, camera: cam, images };
                    let (first, first_misc) = (out.len(), self.misc.len());
                    let mut in_hands = None;
                    for (k, d) in quads.iter().enumerate() {
                        if k as i32 == held_at {
                            in_hands = Some(out.len());
                        }
                        let Some(mut s) = sprite_of(d, sheets) else { continue };
                        if let Some(k) = PASSED.iter().position(|p| d.texture.as_ref().is_some_and(|t| t.name == p.0)) {
                            let quad = crate::projectiles::sheet_quad(&s, PASSED[k].1, self.passed[k], world.global_time_wrapped_hourly, [zoom, view[0], view[1]], out.len());
                            self.misc.extend(quad);
                            continue;
                        }
                        if dyes {
                            match apply_dye(&mut s, d, &dye_ctx) {
                                DyeOutcome::Drawn => {
                                    self.dye_drawn += 1;
                                    let size = d.texture.as_ref().map_or([0.0, 0.0], |t| [t.w as f32, t.h as f32]);
                                    self.dye_residue = Some(trs_present::dust_dye::Residue { size, direction: dye_ctx.direction });
                                }
                                DyeOutcome::Unwired => self.dye_unwired += 1,
                                DyeOutcome::Plain => {}
                            }
                        }
                        out.push(s);
                    }
                    if zoom != 1.0 {
                        out[first..].iter_mut().for_each(|s| s.dst = s.dst.map(|v| v * zoom));
                    }
                    if held_at >= 0 {
                        let at = in_hands.unwrap_or(out.len());
                        let shot = held(p.held_proj, at);
                        self.misc[first_misc..].iter_mut().for_each(|m| m.make_room(at, shot.len()));
                        out.splice(at..at, shot);
                    }
                }
                Err(_) => self.body_none += 1,
            }
        }
    }

    /// The body of one dummy row, drawn with the dummy's origin at the screen origin (the caller adds the box position). The
    /// quads are the body's own (no dyes, no shader passes); the window's UI batch replays them (`PreviewQuad`). Empty while the
    /// body's sheets are not loaded (the first frame of a window).
    pub fn draw_preview(&mut self, world: &WorldSnap, row: (EntitySnap, PlayerSnap), light: Option<&trs_world::light::LightView>, hair: &HairWorld, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) -> Vec<PreviewQuad> {
        let mut out = Vec::new();
        // The dummy's own position is the camera: its quads land at the origin.
        let cam = [row.0.x, row.0.y];
        self.draw_rows(world, &[row], [1.0; 2], cam, &mut out, None, light, hair, false, 1.0, &mut |_, _| Vec::new());
        out.iter()
            .filter_map(|s| {
                let tex_size = size_of(s.texture)?;
                Some(PreviewQuad {
                    texture: s.texture,
                    tex_size: [tex_size.0, tex_size.1],
                    src: s.src,
                    dst: [s.dst[0] - cam[0], s.dst[1] - cam[1], s.dst[2], s.dst[3]],
                    color: s.color,
                    rot: s.rot,
                    origin: s.origin,
                    flip_x: s.flip_x,
                    flip_y: s.flip_y,
                })
            })
            .collect()
    }

    /// `PlayerSegment.Draw`: one player in the credits, seen so much; the anchor of the stage is in his row already.
    pub fn draw_on_stage(&mut self, world: &WorldSnap, row: (EntitySnap, PlayerSnap), seen: f32, beard: i32, view: [f32; 2], hair: &HairWorld, out: &mut Vec<Sprite>) {
        self.on_stage = Some(seen);
        self.looks.insert(row.1.index, crate::looks::PlayerLooks { beard, shadow_pos: [row.1.position; 3], ..Default::default() });
        self.draw_rows(world, &[row], view, [0.0; 2], out, None, None, hair, false, 1.0, &mut |_, _| Vec::new());
    }

    /// `DrawPlayerHead`: the head alone, around (0, 0), in full light.
    pub fn draw_head(&mut self, row: (EntitySnap, PlayerSnap), beard: i32) -> Vec<Sprite> {
        let (sheets, asked) = (&self.body_sheets, &self.body_asked);
        let size = |name: &str| match sheets.get(name) {
            Some(&(_, s)) => s,
            None => {
                asked.borrow_mut().insert(name.to_string());
                (0, 0)
            }
        };
        let mut env = BodyEnv {
            screen: [0.0; 2],
            size: &size,
            rand: &mut self.body_rng,
            global_time: 0.0,
            wind: 0.0,
            liquid_alpha: self.liquid_alpha,
            time_for_visual_effects: 0.0,
            mouse_text_color: 255,
            dust: None,
            light: None,
            lit_colours: false,
            extra: trs_present::player_body::BodyExtra { beard, on_stage: Some(1.0), ..Default::default() },
        };
        let head = trs_present::player_body_feed::head_quads(&row.0, &row.1, &mut env, 0.0, 0.0, None);
        head.map(|h| h.quads.iter().filter_map(|q| sprite_of(&q.draw, sheets)).collect()).unwrap_or_default()
    }

    /// Asks for the body sheets of `names` (loaded by `prepare_body` on the next frame), for a window's own head draws.
    pub fn request_sheets<'a>(&self, names: impl IntoIterator<Item = &'a str>) {
        let mut asked = self.body_asked.borrow_mut();
        for n in names {
            if !self.body_sheets.contains_key(n) {
                asked.insert(n.to_string());
            }
        }
    }

    /// The loaded body sheet `name`: its texture and size (`None` until `prepare_body` has loaded it).
    pub fn sheet(&self, name: &str) -> Option<(TextureId, (i32, i32))> {
        self.body_sheets.get(name).copied()
    }

    /// The registry, for a mod to insert its layers (`insert_before` / `insert_after`).
    pub fn registry_mut(&mut self) -> &mut PlayerLayerRegistry {
        &mut self.registry
    }

    pub fn registry(&self) -> &PlayerLayerRegistry {
        &self.registry
    }

    /// One client tick: runs the main list for each player's draw set, in the given order.
    pub fn tick(&mut self, players: &mut [PlayerDrawSet]) {
        self.last.clear();
        for d in players.iter_mut() {
            self.last.push(render_all_layers(&self.registry, LayerList::Main, d));
        }
    }

    /// One client tick from a snapshot: the draw sets of its players (`draw_sets_from_snapshot`), then `tick`.
    pub fn tick_snapshot(&mut self, snap: &Snapshot, args: DrawArgs) {
        let (mut sets, unported) = draw_sets_from_snapshot(snap, args);
        self.unported = unported;
        self.tick(&mut sets);
    }
}

/// The world values the legacy hair dyes read beside the snapshot (plan 69, 7g3 h): `Main.worldSurface`, `Main.rockLayer`,
/// `Main.maxTilesY` (the world header) and `Main.DiscoR/G/B` (the client's own disco value, the stand-in of 1985).
#[derive(Clone, Copy, Debug)]
pub struct HairWorld {
    pub world_surface: f64,
    pub rock_layer: f64,
    pub max_tiles_y: i32,
    pub disco: [i32; 3],
}

/// The ported hair colour of a player whose hair dye is a wired legacy dye (`trs_present::hair_dye::wired_colour`), `None`
/// for no dye or any other dye. The coins are a stand-in (none).
pub fn hair_dye_colour(e: &EntitySnap, p: &PlayerSnap, world: &WorldSnap, hair: &HairWorld, light: Option<&dyn Fn(i32, i32) -> [f32; 3]>) -> Option<trs_present::player_colour::Rgba> {
    use trs_present::hair_dye::{lit_colour, HairInputs};
    let item = trs_present::dye_table::hair_dye(u16::try_from(p.hair_dye).ok()?)?.item;
    let inp = HairInputs {
        stat_life: p.stat_life,
        stat_life_max2: p.stat_life_max,
        center: p.center,
        position: [e.x, e.y],
        width: e.width,
        height: e.height,
        world_surface: hair.world_surface,
        rock_layer: hair.rock_layer,
        max_tiles_y: hair.max_tiles_y,
        time: world.time,
        day_time: world.day_time != 0,
        // Alone everybody is on team 0, whose colour vanilla takes there too.
        net_mode: 1,
        team: p.team,
        mouse_text_color: i32::from(world.mouse_text_color),
        disco: hair.disco,
        coins: 0,
        velocity: [e.velocity_x, e.velocity_y],
        hair_color: trs_present::player_colour::Rgba { r: p.hair_color_raw[0], g: p.hair_color_raw[1], b: p.hair_color_raw[2], a: p.hair_color_raw[3] },
        ..HairInputs::default()
    };
    // 2863 samples the tile light through the same closure as the mounted eyelid (`BodyEnv::light`), plan 69, 7g3 g item 2.
    lit_colour(item, &inp, light)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_without_the_flag() {
        // The test binary does not set TRS_PLAYERS: the layer is absent and nothing is read.
        if std::env::var("TRS_PLAYERS").is_err() {
            assert!(PlayerLayer::from_env().is_none());
        }
    }

    #[test]
    fn tick_with_no_players_draws_nothing() {
        let mut layer = PlayerLayer::with_registry(PlayerLayerRegistry::vanilla());
        layer.tick(&mut []);
        assert!(layer.last.is_empty());
    }
}

/// The per-player inputs of a dye (7g3 f): `head` and `c_head` for vanilla's `SetShaderForData` rule, the entity's direction
/// (`uDirection`), the snapshot's hourly clock (`uTime`) and the camera (`Main.screenPosition`, the Twilight target).
struct DyeCtx<'a> {
    head: i32,
    c_head: i32,
    direction: f32,
    time: f32,
    camera: [f32; 2],
    /// The dye images by asset key (7g3 e): a pass that reads sampler 1 is drawn plain when its image is missing.
    images: &'a BTreeMap<String, DyeImageId>,
}

enum DyeOutcome {
    /// No dye, or the dye is applied.
    Plain,
    Drawn,
    /// A dye the port does not wire yet: drawn plain.
    Unwired,
}

/// Gives a sprite its dye pass and block (`trs_present::player_dye`): the packed id of the quad, resolved by vanilla's rule.
fn apply_dye(s: &mut Sprite, d: &DrawData, c: &DyeCtx<'_>) -> DyeOutcome {
    use trs_present::player_dye::{block_for, dye_of, image_of, reads_sampler_1, Dye, QuadInputs};
    let dye = dye_of(d.shader, c.head, c.c_head);
    // The image the dye binds (7g3 e). A pass that reads sampler 1 without its image is not drawn with the dye.
    let image = image_of(&dye).and_then(|k| c.images.get(k).copied());
    if reads_sampler_1(&dye) && image.is_none() {
        return DyeOutcome::Unwired;
    }
    let rotation = if d.effect & FLIP_H != 0 { -d.rotation } else { d.rotation };
    // uImageSize0 is the texture's own size (the sheet), not the source rectangle's.
    let (tw, th) = d.texture.as_ref().map_or((0, 0), |t| (t.w, t.h));
    let q = QuadInputs {
        src: s.src,
        size: [tw as f32, th as f32],
        position: d.position,
        rotation,
        direction: c.direction,
        time: c.time,
        camera: c.camera,
    };
    match block_for(&dye, &q) {
        Some((id, block)) => {
            s.shader = id;
            s.dye = Some(block);
            s.dye_image = image;
            DyeOutcome::Drawn
        }
        None => match dye {
            Dye::Unwired { .. } => DyeOutcome::Unwired,
            _ => DyeOutcome::Plain,
        },
    }
}

/// A body quad as a sprite: the source rectangle (the whole sheet when `None`), the position as the destination's corner,
/// the rotation and origin, the colour straight (0..1), and the flips from the effect bits. Quads whose sheet is not
/// loaded are skipped.
fn sprite_of(d: &DrawData, sheets: &BTreeMap<String, (TextureId, (i32, i32))>) -> Option<Sprite> {
    let tex = d.texture.as_ref()?;
    let &(id, (w, h)) = sheets.get(&tex.name)?;
    let src = match d.source {
        Some(r) => [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32],
        None => [0f32, 0f32, w as f32, h as f32],
    };
    let c = d.color;
    Some(Sprite {
        texture: id,
        src,
        dst: [d.position[0], d.position[1], src[2] * d.scale[0], src[3] * d.scale[1]],
        color: [f32::from(c.r) / 255f32, f32::from(c.g) / 255f32, f32::from(c.b) / 255f32, f32::from(c.a) / 255f32],
        corners: None,
        rot: d.rotation,
        origin: d.origin,
        flip_x: d.effect & FLIP_H != 0,
        flip_y: d.effect & FLIP_V != 0,
        blend: Blend::Alpha,
        shader: trs_render::ShaderId::NONE,
        params: [0.0; 8],
        dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point,
    })
}

/// The snapshot's local player row (slot 0, as the windows read `snap.players`), `None` when there is none.
pub fn local_row(snap: &Snapshot) -> Option<(EntitySnap, PlayerSnap)> {
    let e = snap.entities.iter().copied().find(|e| e.kind == snapshot::SNAP_PLAYER && e.index == 0)?;
    let p = snapshot::player_of(&snap.players, 0).copied()?;
    Some((e, p))
}

/// Replays a figure's quads in a window's UI batch at `pos` (the box position): each quad's source rectangle, a scale from its
/// drawn size over its source size, the flips as the UI batch's bits, and the tint (straight RGBA, 0..255). Quads with an empty
/// source are skipped (the sprite's own rule).
pub fn draw_quads(batch: &mut trs_render::ui::UiBatch, quads: &[PreviewQuad], pos: [f32; 2]) -> Result<(), trs_render::ui::UiError> {
    use trs_render::ui::{FLIP_HORIZONTALLY, FLIP_VERTICALLY};
    for q in quads {
        let (sw, sh) = (q.src[2], q.src[3]);
        if sw <= 0.0 || sh <= 0.0 {
            continue;
        }
        let src = [q.src[0] as i32, q.src[1] as i32, sw as i32, sh as i32];
        let fx = if q.flip_x { FLIP_HORIZONTALLY } else { 0 } | if q.flip_y { FLIP_VERTICALLY } else { 0 };
        let tint = q.color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        batch.draw_at(trs_ui::draw::from_renderer(q.texture), q.tex_size, Some(src), [q.dst[0] + pos[0], q.dst[1] + pos[1]], tint, q.rot, q.origin, [q.dst[2] / sw, q.dst[3] / sh], fx, 0.0)?;
    }
    Ok(())
}

#[cfg(test)]
mod local_row_tests {
    use super::*;

    /// The local row is slot 0's entity with its side-table row (the windows' own rule, `snap.players` by `index == 0`).
    #[test]
    fn the_local_row_is_slot_zero_with_its_side_row() {
        let mut snap = Snapshot::default();
        snap.entities.push(EntitySnap { kind: snapshot::SNAP_PLAYER, index: 0, ..EntitySnap::default() });
        snap.players.push(PlayerSnap { index: 0, hair: 7, ..PlayerSnap::default() });
        let (e, p) = local_row(&snap).expect("slot 0 has a row");
        assert_eq!((e.index, p.hair), (0, 7));
    }

    /// No row without a player entity, and no row without its side-table row (the body is then not drawn: `body_none`).
    #[test]
    fn no_row_without_the_entity_or_the_side_row() {
        let mut snap = Snapshot::default();
        assert!(local_row(&snap).is_none(), "no entity");
        snap.entities.push(EntitySnap { kind: snapshot::SNAP_PLAYER, index: 0, ..EntitySnap::default() });
        assert!(local_row(&snap).is_none(), "entity without a side row");
    }
}
