//! The client's world view (plans/67-world-layers.md, 5d/5e): a loaded world, framed lazily by section as it comes
//! into view (vanilla's `SectionTileFrameWithCheck`), drawn in vanilla's layer order through `trs_world::draw`.

use std::collections::HashMap;

use rayon::prelude::*;
use trs_render::{Renderer, Sprite, TextureId};
use trs_world::ambient_scan::{step_liquid_alpha, AmbientScan, WaterfallDraw, WaterfallEnv, WaterfallFrames};
use trs_world::draw::{self, Area, DrawCmd, DrawEnv, Tex, TreeDraw};
use trs_world::frame::{Framer, SECTION_H, SECTION_W};
use trs_world::scene_metrics::Vec2f;
use trs_world::light::sky::{self, SkyInputs};
use trs_world::light::{Engine, LightEnv, Rect};
use trs_world::rng::UnifiedRandom;
use trs_world::World;

use crate::content::Content;

pub struct WorldView {
    pub world: World,
    pub env: DrawEnv,
    /// Camera: the world pixel at the view's centre.
    pub camera: [f32; 2],
    /// `Main.GameZoomTarget`: 1 to 2, scaling the world about the view's centre.
    pub zoom: f32,
    framed: Vec<bool>,
    /// The live world is framed by the feed's chunks ([`WorldView::frame_regions`]), not by section.
    feed_framed: bool,
    sections_y: i32,
    rng: Option<UnifiedRandom>,
    cmds: Vec<DrawCmd>,
    textures: HashMap<Tex, Option<TextureId>>,
    /// Draw commands whose texture was not loaded yet (last frame).
    pub waiting: usize,
    /// The front liquid of the last [`Self::draw`], for the waves' picture of where water is.
    pub water_cells: Vec<DrawCmd>,
    /// The biome's water style (`Main.waterStyle`), set by the caller.
    pub water_style: i32,
    /// The colour lighting engine (step 6); `None` draws everything fully lit.
    pub lighting: Option<Engine>,
    pub light_env: LightEnv,
    /// Time of day and the rest of what `Main.SetBackColor` reads.
    pub sky: SkyInputs,
    /// Plan 69, L3 part 3: the client-kept `Main.SmoothedMushroomLightInfluence` (see `advance_mushroom`).
    pub mushroom: trs_present::mushroom::SmoothedMushroom,
    /// `Main.ColorOfTheSkies` for this frame (the clear colour behind the world until backgrounds exist).
    pub sky_color: [u8; 4],
    lit_this_frame: bool,
    /// Sprites drawn after the walls and before the tiles (vanilla's `DrawBackGore`); the caller fills it before
    /// [`Self::draw`], which takes it.
    pub behind: Vec<Sprite>,
    /// Before the walls (vanilla's `DrawCachedNPCs(DrawCacheNPCsMoonMoon)`), and between the waterfalls and the solid tiles (what goes behind
    /// tiles); filled and taken as [`Self::behind`] is.
    pub before_walls: Vec<Sprite>,
    /// What the event skies make of black and white daylight (`SkyManager.ProcessTileColor`).
    pub tile_tint: Option<[[u8; 4]; 2]>,
    pub behind_tiles: Vec<Sprite>,
    /// The clocks and colours the pictures of items read ([`crate::items::Items::look`]).
    pub item_look: trs_present::item_world::ItemDraw,
    item_sheets: std::collections::BTreeMap<String, (TextureId, (i32, i32))>,
    /// Where the three parts of the caller begin in the list of the last [`Self::draw`]: before the walls, after them, behind the tiles.
    pub parts_at: [usize; 3],
    /// The falls (`WaterfallManager`): found, drawn, and how strong they sound.
    pub falls: AmbientScan,
    fall_frames: WaterfallFrames,
    liquid_alpha: [f32; 15],
    ticks: u64,
    fall_cmds: Vec<DrawCmd>,
    /// Where vanilla would try a sparkle on a fall this frame: tile x, y, direction, light.
    pub fall_sparkles: Vec<(i32, i32, i32, [u8; 4])>,
    /// The front liquid's sprites (`DrawLiquid(bg: false)`): vanilla draws them after the players, NPCs and projectiles, so the caller appends
    /// them (`take_front_liquid`) after the entities (10a visual round 8c: a player in water was drawn over the water).
    front_liquid: Vec<Sprite>,
    /// The host's crack entries (interact feed, plan 72 round 9): hitReplace's, then hitTile's, in draw order: (wall, entry).
    cracks: Vec<(bool, draw::CrackIn)>,
    pub wobble: draw::Wobble,
    /// `DrawWires`' inputs when the wire overlay draws (a mechanical item held, or the wire display accessory).
    wires: Option<draw::WireIn>,
    /// The background layer draws vanilla's underground backgrounds (`TRS_BG=1`): the black stand-in below the surface is off.
    pub underground_bg: bool,
    /// `TRS_PAINT=1`: painted tiles and walls are drawn through their TileShader passes (plan 69, 7g2 e). Off, every draw is
    /// the plain sprite, as before 7g2.
    paint_passes: bool,
    whole_blocks: bool,
    /// The tree tops, branches and palm tops of this frame (plan 72, 10a.4), drawn after the solid tiles.
    trees: Vec<TreeDraw>,
    /// The sun behind the leaves this frame ([`crate::sun::Leaves`]), and the pieces it lights in the list of the last [`Self::draw`].
    pub leaves: Option<crate::sun::Leaves>,
    pub lit: Vec<crate::background::BgMisc>,
    /// Plan 72, 10a.11 follow-up 7c: the time spent in each part of [`Self::draw`], summed over the frames drawn (the benchmark reads it).
    pub timings: DrawTimings,
    /// The threads that make the draw lists.
    pub(crate) pool: rayon::ThreadPool,
    check: bool,
    /// Benchmarks and tests: every draw uses this texture and never asks the content.
    pub fixed_texture: Option<TextureId>,
}

/// Plan 72, 10a.11 follow-up 7c: where the world draw's time goes (microseconds summed over `frames`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawTimings {
    pub frames: u64,
    /// What is drawn where, made on several threads.
    pub lists: u64,
    /// The sprites of it.
    pub sprites: u64,
    pub light: u64,
    pub sprite_count: u64,
    /// Frames whose list was not the one a single thread makes (`TRS_DRAW_CHECK=1`).
    pub wrong: u64,
}

/// The middle of the view for a player (`Main.PlayerFocusedScreenPosition`): 21 pixels over the feet, whatever the height (a mount), and
/// moved by `gfxOffY`, which takes back a step on a slope or a half block and lets it go little by little.
pub fn camera_point(row: &terraria_rs::sim::snapshot::EntitySnap, gfx_off_y: f32) -> [f32; 2] {
    [row.x + 10.0, row.y + row.height as f32 - 21.0 + gfx_off_y]
}

/// The camera centre that follows the player (plan 72, 10a visual follow-up item 7; `Main.DoDraw_UpdateCameraPosition`): the view's top
/// left is the player's centre less half the view, truncated, and clamped to the play area (`WorldUtils.GetWorldPlayArea`: 640 px in from
/// each world edge, `ClampScreenPositionToWorld`); a world narrower than the view keeps the centre of the world.
pub fn follow_camera(centre: [f32; 2], view: (u32, u32), zoom: f32, world_px: (f32, f32)) -> [f32; 2] {
    let (vw, vh) = (view.0 as f32 / zoom, view.1 as f32 / zoom);
    let axis = |c: f32, v: f32, w: f32| {
        let (lo, hi) = (640.0, w - 640.0 - v);
        let tl = (c - v / 2.0).trunc();
        let tl = if hi < lo { (w - v) / 2.0 } else { tl.clamp(lo, hi) };
        tl + v / 2.0
    };
    [axis(centre[0], vw, world_px.0), axis(centre[1], vh, world_px.1)]
}

/// One tree record as a sprite: `pos` is where the origin lands (vanilla's `spriteBatch.Draw(position, origin)`) and is
/// the sprite's `dst` x, y, scaled by the zoom; the renderer places the quad about the origin. The source is drawn 1:1.
pub fn tree_sprite(t: &TreeDraw, texture: trs_render::TextureId, cam: [f32; 2], zoom: f32, paint_passes: bool) -> Sprite {
    let [sx, sy, sw, sh] = t.src.map(|v| v as f32);
    let (shader, params) = match (paint_passes, t.paint) {
        (true, Some(p)) => paint_sprite(p),
        _ => (trs_render::ShaderId::NONE, [0.0; 8]),
    };
    // `dst.xy` is the point the origin lands on (trs_render `Sprite`): the position itself, not the top left.
    let dst_x = (t.pos[0] - cam[0]) * zoom;
    let dst_y = (t.pos[1] - cam[1]) * zoom;
    Sprite {
        rot: t.rotation,
        origin: t.origin,
        flip_x: t.flip,
        flip_y: false,
        blend: trs_render::Blend::Alpha,
        corners: None,
        texture,
        src: [sx, sy, sw, sh],
        dst: [dst_x, dst_y, sw * t.scale * zoom, sh * t.scale * zoom],
        color: t.color.map(|v| v as f32 / 255.0),
        shader,
        params,
        dye: None,
        dye_image: None,
        clip: None,
        sampler: trs_render::SpriteSampler::Point,
    }
}

/// The sprite's pass and parameters for a painted draw (plan 69, 7g2 d and e): the pass's id, and the six settings in
/// `Sprite.params` where the passes read them (`params[0..4]` = leafMinHue, leafMaxHue, leafMinSat, leafMaxSat;
/// `params[4]` = leafHueTestOffset; `params[5]` = invertSpecialGroupResult as 1.0 or 0.0).
pub fn paint_sprite(p: trs_world::draw::PaintPass) -> (trs_render::ShaderId, [f32; 8]) {
    let s = p.settings;
    let invert = if s.invert_special_group_result { 1.0 } else { 0.0 };
    (trs_render::ShaderId::tile(p.pass as u16), [s.min_hue, s.max_hue, s.min_sat, s.max_sat, s.hue_test_offset, invert, 0.0, 0.0])
}

/// Four threads, fewer on a small computer: the game, the graphics driver and the sound want theirs too. `TRS_DRAW_THREADS=N`: so many.
fn draw_pool() -> rayon::ThreadPool {
    let n = std::env::var("TRS_DRAW_THREADS").ok().and_then(|v| v.parse().ok()).filter(|n| *n > 0);
    let n = n.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |c| (c.get() / 2).clamp(1, 4)));
    rayon::ThreadPoolBuilder::new().num_threads(n).thread_name(|i| format!("draw {i}")).build().expect("threads to draw")
}

impl WorldView {
    pub fn new(world: World, seed: i32) -> Self {
        let sections_x = (world.width as i32 + SECTION_W - 1) / SECTION_W;
        let sections_y = (world.height as i32 + SECTION_H - 1) / SECTION_H;
        Self {
            world,
            env: DrawEnv::default(),
            camera: [0.0, 0.0],
            zoom: 1.0,
            framed: vec![false; (sections_x * sections_y) as usize],
            feed_framed: false,
            sections_y,
            rng: Some(UnifiedRandom::new(seed)),
            cmds: Vec::new(),
            textures: HashMap::new(),
            waiting: 0,
            water_cells: Vec::new(),
            water_style: 0,
            lighting: Some(Engine::new(1, 2, 3)),
            light_env: LightEnv::default(),
            sky: SkyInputs::default(),
            mushroom: Default::default(),
            sky_color: [255; 4],
            lit_this_frame: false,
            behind: Vec::new(),
            before_walls: Vec::new(),
            leaves: None,
            lit: Vec::new(),
            tile_tint: None,
            behind_tiles: Vec::new(),
            item_look: Default::default(),
            item_sheets: Default::default(),
            parts_at: [0; 3],
            falls: AmbientScan::default(),
            fall_frames: WaterfallFrames::default(),
            liquid_alpha: std::array::from_fn(|i| (i == 0) as i32 as f32),
            ticks: 0,
            fall_cmds: Vec::new(),
            fall_sparkles: Vec::new(),
            front_liquid: Vec::new(),
            cracks: Vec::new(),
            wobble: Default::default(),
            wires: None,
            underground_bg: false,
            paint_passes: crate::switches::layer_on("TRS_PAINT", &["1"]),
            whole_blocks: std::env::var("TRS_BLOCKS").as_deref() != Ok("0"),
            trees: Vec::new(),
            timings: DrawTimings::default(),
            pool: draw_pool(),
            check: std::env::var("TRS_DRAW_CHECK").is_ok_and(|v| v == "1"),
            fixed_texture: None,
        }
    }

    /// Sets `Main.WindForVisuals` for the draws (the snapshot's `windSpeedCurrent`, read by the tile sway and the trees).
    pub fn set_wind(&mut self, wind: f32) {
        self.env.wind_for_visuals = wind;
    }

    /// The sky's clock and weather from a snapshot's world part: `Main.time`, `Main.dayTime`, `Main.moonPhase`, `Main.cloudAlpha`,
    /// `Main.bloodMoon` and `Main.eclipse` (visual follow-up, item 10: a linked view kept its default noon and ignored the host's
    /// clock, so `SetBackColor` always saw 27,000 ticks of day).
    pub fn set_sky_from_snapshot(&mut self, time: f64, day_time: bool, moon_phase: i32, cloud_alpha: f32, blood_moon: bool, eclipse: bool) {
        self.sky.time = time;
        self.sky.day_time = day_time;
        self.sky.moon_phase = moon_phase;
        self.sky.cloud_alpha = cloud_alpha;
        self.sky.blood_moon = blood_moon;
        self.sky.eclipse = eclipse;
        self.sky.info.blood_moon_active = blood_moon && !day_time;
    }

    /// One host tick of vanilla's `TileDrawing.Update`: the sway counters advance by the wind of this tick, and the `walkers` (top left,
    /// size, speed) push the plants they pass.
    pub fn advance_wind(&mut self, walkers: impl Iterator<Item = ([f32; 2], [i32; 2], [f32; 2])>) {
        self.env.anim.advance_wind(self.env.wind_for_visuals, walkers);
        self.env.anim.advance_liquids(self.env.wind_for_visuals);
        self.fall_frames.update();
        // `DrawWaters`, which vanilla runs on every fourth frame.
        if self.ticks % 4 == 0 {
            step_liquid_alpha(&mut self.liquid_alpha, self.water_style);
            let settled = self.liquid_alpha.iter().enumerate().all(|(i, a)| *a == (i as i32 == self.water_style) as i32 as f32);
            self.env.liquid_alpha = (!settled).then_some(self.liquid_alpha);
        }
        self.ticks += 1;
    }

    /// `FindWaterfalls` and `WaterfallManager.Draw`: the falls of this frame, their light and their sparkles.
    fn draw_falls(&mut self, tl: [f32; 2], screen: [f32; 2]) {
        let mut wenv = WaterfallEnv::new(Vec2f::new(tl[0], tl[1]), screen[0] as i32, screen[1] as i32);
        wenv.liquid_alpha = self.liquid_alpha;
        wenv.mouse_text_color = self.env.anim.mouse_text_color;
        let d = self.env.disco();
        wenv.disco = (d[0], d[1], d[2]);
        self.falls.find_waterfalls(&self.world, &wenv, false);
        let now: std::collections::HashSet<_> = self.falls.waterfalls.iter().map(|w| (w.x, w.y)).collect();
        self.env.anim.waterfalls = now;
        let mut draw = WaterfallDraw { env: &self.env, frames: self.fall_frames, world_surface: self.world.world_surface as f64, cmds: Vec::new(), sparkles: Vec::new() };
        let lights = self.falls.draw_waterfalls_with(&self.world, &wenv, Some(&mut draw));
        (self.fall_cmds, self.fall_sparkles) = (draw.cmds, draw.sparkles);
        if let Some(engine) = &mut self.lighting {
            lights.iter().for_each(|l| engine.add_light(l.x, l.y, [l.r, l.g, l.b]));
        }
    }

    /// One drawn frame of the client-kept smoothed mushroom value (plan 69, L3 part 3; vanilla's `Main.Draw`, Main.cs 63312).
    /// `centre` is the local player's `Center` in world pixels. The value feeds `SetBackColor`'s `MushroomBiomeInfluence` and
    /// `GetVisibilities` through the sky inputs, as vanilla's `SmoothedMushroomLightInfluence` does.
    pub fn advance_mushroom(&mut self, centre: [f32; 2]) {
        let (w, h) = (self.world.width as i32, self.world.height as i32);
        let world = &self.world;
        let count = trs_present::mushroom::zone_count(w, h, centre, |x, y| {
            let t = world.tile(x, y);
            (t.tile_type, t.active())
        });
        self.mushroom.advance(count);
        self.sky.smoothed_mushroom_light_influence = self.mushroom.0;
        self.sky.info.mushroom_biome_influence = self.mushroom.0;
    }

    /// Centres the camera on a tile.
    pub fn look_at_tile(&mut self, x: i32, y: i32) {
        self.camera = [(x * 16) as f32, (y * 16) as f32];
    }

    /// Sets the time of day from a clock time (vanilla's clock: day from 4:30 for 54,000 ticks, night from 19:30 for
    /// 32,400).
    pub fn set_clock(&mut self, hours: f64) {
        let t = (hours - 4.5).rem_euclid(24.0) * 3600.0;
        if t < 54000.0 {
            self.sky.day_time = true;
            self.sky.time = t;
        } else {
            self.sky.day_time = false;
            self.sky.time = t - 54000.0;
        }
    }

    /// The tile area a view covers at the current camera and zoom.
    /// The tile area the view at `view` (the drawable size) covers, clamped to the world (plan 72, 10a.4: the feed's request).
    pub fn area(&self, view: (u32, u32)) -> Area {
        let tl = self.top_left(view);
        let (vw, vh) = (view.0 as f32 / self.zoom, view.1 as f32 / self.zoom);
        Area::for_view(tl[0], tl[1], vw, vh, self.world.width as i32, self.world.height as i32)
    }

    /// Lights the view for this frame, with the blur on the GPU when `gpu` is given (the client passes the
    /// renderer's `blur_light`). Call before [`Self::draw`]; without it `draw` lights on the CPU.
    pub fn update_light(&mut self, view: (u32, u32), gpu: Option<&mut dyn FnMut(&mut [[f32; 3]], &[[f32; 3]], usize, usize, usize)>) {
        let area = self.area(view);
        if area.x1 <= area.x0 || area.y1 <= area.y0 {
            return;
        }
        self.frame_visible(area);
        self.light(area, gpu);
        self.lit_this_frame = true;
    }

    /// `SetBackColor` for the daylight colour, then one frame of the engine's four-frame cycle (a full scan and blur
    /// the first time, so the first frame is lit).
    fn light(&mut self, area: Area, gpu: Option<&mut dyn FnMut(&mut [[f32; 3]], &[[f32; 3]], usize, usize, usize)>) {
        let colors = sky::set_back_color(&self.sky);
        self.sky_color = crate::mod_show::sky_color(colors.sky);
        let look = crate::look_settings::now();
        (self.env.quality, self.env.retro) = (look.quality, look.light.retro() && self.lighting.is_some());
        self.light_env.tile_color = match self.tile_tint {
            Some([black, white]) => std::array::from_fn(|i| if i == 3 { 255 } else { (black[i] as f32 + (white[i] as f32 - black[i] as f32) * colors.tile[i] as f32 / 255.0) as u8 }),
            None => colors.tile,
        };
        self.light_env.water_style = self.water_style;
        self.light_env.draw_invisible_walls = self.env.show_invisible;
        self.light_env.added = terraria_rs::item::modded::show().light;
        let Some(engine) = &mut self.lighting else {
            self.env.light = None;
            return;
        };
        let screen = Rect { x: area.x0, y: area.y0, w: area.x1 - area.x0, h: area.y1 - area.y0 };
        if engine.set_mode(look.light) || self.env.light.is_none() {
            engine.whole(&self.world, &self.env, &self.light_env, screen, gpu);
        } else {
            engine.frame_with(&self.world, &self.env, &self.light_env, screen, gpu);
        }
        if engine.state == 0 || self.env.light.is_none() {
            // A new map was presented (the cycle just wrapped past the blur): hand it to drawing.
            self.env.light = Some(engine.view());
        }
    }

    /// Changes the zoom by `delta`, clamped to vanilla's 1-2 (`Main.GameZoomTarget`).
    pub fn zoom_by(&mut self, delta: f32) {
        self.zoom = (self.zoom + delta).clamp(1.0, 2.0);
    }

    /// The world pixel at the zoomed view's top left: the drawn area is `view / zoom` world pixels, centred.
    pub fn top_left(&self, view: (u32, u32)) -> [f32; 2] {
        [self.camera[0] - view.0 as f32 / (2.0 * self.zoom), self.camera[1] - view.1 as f32 / (2.0 * self.zoom)]
    }

    /// Plan 72, 10a visual follow-up item 5: the live world frames what the feed writes, chunk by chunk (the host's tiles arrive
    /// unframed), so the section framing of the file path stays off (`feed_framed`).
    pub fn frame_regions(&mut self, regions: &[crate::tile_feed::FrameRegion]) {
        self.feed_framed = true;
        if regions.is_empty() {
            return;
        }
        let mut f = Framer::new(&mut self.world, self.rng.take().expect("rng"));
        f.show_invisible = self.env.show_invisible;
        for r in regions {
            f.frame_rect(r.x0, r.x1, r.y0, r.y1, r.reset);
        }
        self.rng = Some(f.rng);
    }

    /// Frames every section the area touches that is not framed yet, as vanilla does before drawing.
    fn frame_visible(&mut self, area: Area) {
        if self.feed_framed {
            return;
        }
        let (sx0, sx1) = (area.x0 / SECTION_W, (area.x1 - 1) / SECTION_W);
        let (sy0, sy1) = (area.y0 / SECTION_H, (area.y1 - 1) / SECTION_H);
        let mut pending = Vec::new();
        for sx in sx0..=sx1 {
            for sy in sy0..=sy1 {
                let i = (sx * self.sections_y + sy) as usize;
                if i < self.framed.len() && !self.framed[i] {
                    self.framed[i] = true;
                    pending.push((sx, sy));
                }
            }
        }
        if pending.is_empty() {
            return;
        }
        let mut f = Framer::new(&mut self.world, self.rng.take().expect("rng"));
        f.show_invisible = self.env.show_invisible;
        for (sx, sy) in pending {
            f.frame_section(sx, sy);
        }
        self.rng = Some(f.rng);
    }

    /// The view's sprites in vanilla's order: background liquid, walls, non-solid tiles, solid tiles, liquid.
    pub fn draw(&mut self, view: (u32, u32), content: &mut Content, renderer: &dyn Renderer, out: &mut Vec<Sprite>) {
        let tl = self.top_left(view);
        let (vw, vh) = (view.0 as f32 / self.zoom, view.1 as f32 / self.zoom);
        let area = Area::for_view(tl[0], tl[1], vw, vh, self.world.width as i32, self.world.height as i32);
        if area.x1 <= area.x0 || area.y1 <= area.y0 {
            return;
        }
        self.frame_visible(area);
        // The start of vanilla's `DoDraw`: the flames' jitter changes on every fifth drawn frame.
        self.env.anim.tile_frame_seed.on_draw();
        let t_light = std::time::Instant::now();
        if !self.lit_this_frame {
            self.light(area, None);
        }
        self.timings.light += t_light.elapsed().as_micros() as u64;
        self.lit_this_frame = false;
        self.draw_falls(tl, [vw, vh]);
        self.cmds.clear();
        if self.lighting.is_some() && !self.underground_bg {
            // Stand-in for the underground backgrounds when the background layer is off: below the surface line vanilla shows
            // background art under the same lighting, which is dark away from light; without that art, black, not the sky colour.
            // With the layer on (`TRS_BG=1`) it drew over the ported dirt and rock layers (2026-12-20: a torch-lit cave showed black).
            let top = (self.world.world_surface as f32 * 16.0).max(tl[1]);
            let bottom = tl[1] + vh + 32.0;
            if top < bottom {
                self.cmds.push(DrawCmd { pieces: None,
                    paint: None,
                    tex: Tex::BlackTile,
                    src: [0, 0, 16, 16],
                    pos: [tl[0].floor() - 16.0, top],
                    color: [0, 0, 0, 255],
                    flip_x: false,
                    corners: None,
                    size: Some([vw + 48.0, bottom - top]),
                });
            }
        }
        let (mx, my) = (self.world.width as i32, self.world.height as i32);
        let liquid_area = area.grown(12, mx, my);
        let style = self.water_style;
        // Main's order: background liquid, walls, non-solid tiles, solid tiles (with liquid behind them), liquid.
        // The stand-in for the underground is in the list already.
        let before = self.cmds.len();
        let clock = std::time::Instant::now();
        let ends = self.lists(area, liquid_area, self.pool.current_num_threads() * 2);
        self.timings.lists += clock.elapsed().as_micros() as u64;
        if self.check {
            let was = (std::mem::take(&mut self.cmds), std::mem::take(&mut self.trees));
            let again = self.lists(area, liquid_area, 1);
            self.timings.wrong += (was.0[before..] != self.cmds[..] || was.1 != self.trees || again != ends.map(|e| e - before)) as u64;
            (self.cmds, self.trees) = was;
        }
        let clock = std::time::Instant::now();
        self.waiting = 0;
        self.lit.clear();
        // Vanilla draws the world at 1× at integer screen positions (`(int)screenPosition`), then scales the result by
        // the zoom about the screen centre; scaling each quad's destination gives the same pixels with nearest sampling.
        let cam = [tl[0].floor(), tl[1].floor()];
        let z = self.zoom;
        let trees = std::mem::take(&mut self.trees);
        let [before_walls, after_walls, specials_at, after_soft, after_solid] = ends;
        let mut parts = [&mut self.before_walls, &mut self.behind, &mut self.behind_tiles].map(std::mem::take);
        let mut front: Vec<Sprite> = Vec::new();
        // Most draws have the texture of the one before.
        let mut same: Option<(Tex, TextureId)> = None;
        let paint_passes = self.paint_passes;
        // `TRS_BLOCKS=0`: each piece of a block by itself, to compare.
        let whole_blocks = self.whole_blocks;
        let plain = |c: DrawCmd, tex: TextureId| {
            let [sx, sy, sw, sh] = c.src.map(|v| v as f32);
            let src = if c.flip_x { [sx + sw, sy, -sw, sh] } else { [sx, sy, sw, sh] };
            let color = c.color.map(|v| v as f32 / 255.0);
            let corners = c.corners.map(|cs| cs.map(|k| k.map(|v| v as f32 / 255.0)));
            let [dw, dh] = c.size.unwrap_or([sw, sh]);
            let (shader, params) = match (paint_passes, c.paint) {
                (true, Some(p)) => paint_sprite(p),
                _ => (trs_render::ShaderId::NONE, [0.0; 8]),
            };
            Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners, texture: tex, src, dst: [(c.pos[0] - cam[0]) * z, (c.pos[1] - cam[1]) * z, dw * z, dh * z], color, shader, params, dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point }
        };
        out.reserve(self.cmds.len());
        for i in 0..=self.cmds.len() {
            for (k, at) in [before_walls, after_walls, after_soft].into_iter().enumerate() {
                // Vanilla's `PostDrawTiles(false)`: after the non-solid tiles, before the falls and what is behind the solid tiles.
                if k == 2 && i == specials_at {
                    for t in &trees {
                        if t.tex == Tex::Contents {
                            self.item_on_furniture(t, cam, out);
                            continue;
                        }
                        if let Some(tex) = self.texture_for(t.tex, content, renderer) {
                            let sprite = tree_sprite(t, tex, cam, z, self.paint_passes);
                            // A painted piece keeps its paint pass: the two are not put together.
                            let lit = match (&self.leaves, t.lit) {
                                (Some(l), Some(seams)) if sprite.shader == trs_render::ShaderId::NONE => l.lit(t, tex, seams, cam, z, out.len(), content.texture_dims(&t.tex.key()), self.lit.len()),
                                _ => None,
                            };
                            match lit {
                                Some(m) => self.lit.push(m),
                                None => out.push(sprite),
                            }
                        }
                    }
                }
                if i == at {
                    self.parts_at[k] = out.len();
                    out.append(&mut parts[k]);
                }
            }
            let Some(c) = self.cmds.get(i).copied() else { break };
            let to_front = i >= after_solid;
            let tex = match same {
                Some((of, id)) if of == c.tex => id,
                _ => {
                    let Some(id) = self.texture_for(c.tex, content, renderer) else { continue };
                    same = Some((c.tex, id));
                    id
                }
            };
            let list = if to_front { &mut front } else { &mut *out };
            match c.pieces {
                Some(p) if whole_blocks => {
                    let place = [c.pos[0] - cam[0], c.pos[1] - cam[1]];
                    list.push(Sprite {
                        shader: trs_render::ShaderId::BLOCK,
                        corners: Some(trs_render::block_corners(&p.colors, p.four, place, z)),
                        flip_x: c.flip_x,
                        ..plain(DrawCmd { flip_x: false, ..c }, tex)
                    });
                }
                Some(_) => c.each_piece(|c| list.push(plain(c, tex))),
                None => list.push(plain(c, tex)),
            }
        }
        self.front_liquid = front;
        self.water_cells.clear();
        self.water_cells.extend(self.cmds[after_solid.min(self.cmds.len())..].iter().filter(|c| matches!(c.tex, Tex::Water(_))));
        self.trees = trees;
        self.timings.sprites += clock.elapsed().as_micros() as u64;
        self.timings.frames += 1;
        self.timings.sprite_count += out.len() as u64;
    }

    /// The box around what the walls and tiles of the last [`WorldView::draw`] leave free of the sky ([`crate::sky_box::seen`]).
    pub fn sky_seen(&self, view: (u32, u32), content: &Content, black: Option<[f32; 2]>) -> [f32; 4] {
        let cam = self.top_left(view).map(f32::floor);
        let solid = |t: Tex| self.textures.get(&t).copied().flatten().and_then(|id| content.hiding.get(&id));
        crate::sky_box::seen(&self.cmds, &solid, cam, [view.0 as f32 / self.zoom, view.1 as f32 / self.zoom], self.zoom, black)
    }

    /// Fills `cmds` and `trees` with what `area` shows, and says where the walls begin and end, where the queued specials belong, and where what lies before the solid tiles and those end. The rows are drawn in `parts` parts side by
    /// side and put together in their order: the lists do not depend on `parts` or on the number of threads.
    fn lists(&mut self, area: Area, liquid_area: Area, parts: usize) -> [usize; 5] {
        let (w, env, style, cracks, wires) = (&self.world, &self.env, self.water_style, &self.cracks, self.wires);
        let split = |rows: std::ops::Range<i32>| -> Vec<std::ops::Range<i32>> {
            let (n, all) = (parts as i32, (rows.end - rows.start).max(0));
            (0..n).map(|k| rows.start + all * k / n..rows.start + all * (k + 1) / n).collect()
        };
        let tiles = |solid: bool| -> Vec<draw::TileRows> { split(draw::tile_rows(w, area)).into_par_iter().map(|r| draw::draw_tile_rows(w, env, area, r, solid, style)).collect() };
        let liquid = |prep: &draw::LiquidPrep, back: bool| {
            let mut l = Vec::new();
            draw::draw_liquid_itself(w, env, prep, style, back, &mut l);
            l
        };
        let behind = || -> Vec<Vec<DrawCmd>> {
            let one = |r| {
                let mut l = Vec::new();
                draw::draw_behind_rows(w, env, liquid_area, r, style, &mut l);
                l
            };
            split(liquid_area.y0..liquid_area.y1 + 4).into_par_iter().map(one).collect()
        };
        // Vanilla's range for the queues, as for the liquid: a banner whose nail is above the view still hangs into it.
        let trees = || -> Vec<draw::SpecialRows> { split(draw::tile_rows(w, liquid_area)).into_par_iter().map(|r| draw::draw_special_rows(w, env, liquid_area, r)).collect() };
        let ((walls, (soft, solid)), ((back, front), (behind, trees))) = self.pool.install(|| {
            rayon::join(
                || {
                    rayon::join(
                        || -> Vec<_> { split(area.y0..area.y1).into_par_iter().map(|r| draw::draw_wall_rows(w, env, Area { y0: r.start, y1: r.end, ..area })).collect() },
                        || rayon::join(|| tiles(false), || tiles(true)),
                    )
                },
                || {
                    rayon::join(
                        || {
                            let prep = draw::prepare_liquid(w, liquid_area);
                            rayon::join(|| liquid(&prep, true), || liquid(&prep, false))
                        },
                        || rayon::join(behind, trees),
                    )
                },
            )
        });
        let wobble = &self.wobble;
        let out = &mut self.cmds;
        let crack = |on_wall: bool| -> Vec<draw::CrackIn> { cracks.iter().filter(|c| c.0 == on_wall).map(|c| c.1).collect() };
        // Main's order: background liquid, walls, non-solid tiles, the queued specials (`trees`), falls, solid tiles (with liquid behind them), liquid, wires.
        behind.into_iter().for_each(|l| out.extend(l));
        out.extend(back);
        let before_walls = out.len();
        draw::join_walls(walls, out);
        draw::draw_cracks(w, env, &crack(true), true, out);
        let after_walls = out.len();
        draw::join_tiles(soft, out);
        let specials_at = out.len();
        out.extend(self.fall_cmds.iter().copied());
        let after_soft = out.len();
        draw::join_tiles(solid, out);
        draw::draw_cracks(w, env, &crack(false), false, out);
        let after_solid = out.len();
        out.extend(front);
        if crate::look_settings::now().wobble {
            draw::draw_fresh(w, env, wobble.hits(), out);
        }
        if let Some(wi) = wires {
            draw::draw_wires(w, env, area, &wi, out);
        }
        self.trees = draw::join_specials(trees);
        [before_walls, after_walls, specials_at, after_soft, after_solid]
    }

    /// Sets the wire overlay's inputs (`None`: not drawn).
    pub fn set_wires(&mut self, wires: Option<draw::WireIn>) {
        self.wires = wires;
    }

    /// Sets the crack entries of the tick (`DrawTileCracks`): (wall crack, entry), hitReplace's first.
    pub fn set_cracks(&mut self, cracks: Vec<(bool, draw::CrackIn)>) {
        self.cracks = cracks;
    }

    /// The front liquid's sprites of the last [`WorldView::draw`], for the caller to draw after the entities.
    pub fn take_front_liquid(&mut self) -> Vec<Sprite> {
        std::mem::take(&mut self.front_liquid)
    }

    /// `Main.liquidAlpha`.
    pub fn liquid_alpha(&self) -> [f32; 15] {
        self.liquid_alpha
    }

    /// Before the world is shown: asks for the sheets of this view (drawn into `scratch`), and whether all of them are there. The original
    /// loads a sheet the moment it needs it; here the ground would stay black until its sheets have come.
    pub fn sheets_ready(&mut self, view: (u32, u32), content: &mut Content, renderer: &dyn Renderer, scratch: &mut Vec<Sprite>) -> bool {
        scratch.clear();
        self.update_light(view, None);
        self.draw(view, content, renderer, scratch);
        scratch.clear();
        self.waiting == 0
    }

    /// Loads the sheets of the items on furniture.
    pub fn prepare_items(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        for c in self.env.contents.values() {
            for name in trs_present::item_world::textures_of(c.item, c.glow_mask) {
                if self.item_sheets.contains_key(&name) {
                    continue;
                }
                if let Some((id, (w, h))) = content.texture(&name, renderer).and_then(|id| Some((id, size_of(id)?))) {
                    self.item_sheets.insert(name, (id, (w as i32, h as i32)));
                }
            }
        }
    }

    /// An item in a frame, on a rack or a plate, or in a jar (plan 80, V-5).
    fn item_on_furniture(&self, t: &draw::TreeDraw, cam: [f32; 2], out: &mut Vec<Sprite>) {
        use trs_present::item_world::{item_icon, item_on_plate, ItemDraw};
        let Some(c) = self.env.contents.get(&(t.src[0], t.src[1])).copied() else { return };
        let d = ItemDraw { item_type: c.item, scale: c.scale, alpha: c.alpha, color: c.color, glow_mask: c.glow_mask, light: t.color, ..self.item_look };
        let sheet = |name: &str| self.item_sheets.get(name).copied();
        let at = [t.pos[0] - cam[0], t.pos[1] - cam[1]];
        let mut all = Vec::new();
        if t.src[2] == 0 {
            item_on_plate(&d, at, t.flip, &sheet, &mut all);
        } else {
            item_icon(&d, at, t.src[2] as f32, t.flip, &sheet, &mut all);
        }
        out.extend(crate::effects::zoomed(all, self.zoom));
    }

    /// The texture of a draw, once loaded; a draw whose texture is not ready counts in `waiting` and is skipped.
    fn texture_for(&mut self, tex: Tex, content: &mut Content, renderer: &dyn Renderer) -> Option<TextureId> {
        if let Some(t) = self.fixed_texture {
            return Some(t);
        }
        let loaded = *self.textures.entry(tex).or_insert(None);
        match loaded {
            Some(t) => Some(t),
            None => match content.texture(&tex.key(), renderer) {
                Some(t) => {
                    self.textures.insert(tex, Some(t));
                    Some(t)
                }
                None => {
                    self.waiting += 1;
                    None
                }
            },
        }
    }
}

#[cfg(test)]
mod thread_tests {
    use super::*;

    /// A world with everything next to everything, in and out of the light: the lists are the same however many parts and threads make them.
    #[test]
    fn the_lists_do_not_depend_on_the_threads() {
        let mut rng = UnifiedRandom::new(77);
        let mut w = World::new(160, 140);
        w.world_surface = 60.0;
        for x in 0..160 {
            for y in 0..140 {
                let t = w.tile_mut(x, y);
                t.set_active(rng.next_max(3) > 0);
                t.tile_type = [0, 1, 2, 4, 5, 19, 30, 51, 52, 82, 136, 189, 323][rng.next_max(13) as usize];
                (t.frame_x, t.frame_y) = (rng.next_max(6) as i16 * 22, rng.next_max(12) as i16 * 22);
                t.wall = [0, 0, 1, 2, 44, 63][rng.next_max(6) as usize];
                t.liquid = if rng.next_max(4) == 0 { rng.next_max(256) as u8 } else { 0 };
            }
        }
        let mut v = WorldView::new(w, 1);
        let area = Area { x0: 10, x1: 130, y0: 10, y1: 110 };
        let colors = (0..120 * 100).map(|i| if i / 7 % 3 == 0 { [0.0; 3] } else { [0.5; 3] }).collect();
        v.env.light = Some(trs_world::light::LightView { area: Rect { x: 10, y: 10, w: 120, h: 100 }, colors });
        let mut made = Vec::new();
        for (threads, parts) in [(1, 1), (1, 2), (2, 4), (4, 8), (8, 16), (4, 300)] {
            v.pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
            (v.cmds, v.trees) = Default::default();
            let ends = v.lists(area, area.grown(12, 160, 140), parts);
            made.push((threads, parts, ends, std::mem::take(&mut v.cmds), std::mem::take(&mut v.trees)));
        }
        let one = &made[0];
        assert!(one.3.iter().filter(|c| c.tex == Tex::BlackTile).count() > 100 && one.4.len() > 100 && one.3.len() > 5000, "{} draws, {} trees", one.3.len(), one.4.len());
        for m in &made[1..] {
            assert!(m.2 == one.2 && m.3 == one.3 && m.4 == one.4, "{} threads, {} parts", m.0, m.1);
        }
    }
}

#[cfg(test)]
mod paint_tests {
    use super::*;
    use trs_world::draw::{draw_tiles, Area, DrawEnv};

    /// A painted stone block (paint 5, no special group) and an unpainted one: the draw carries the pass, and
    /// `paint_sprite` maps it to the sprite's shader id and the six settings the pass reads. This is the link between the
    /// world's draw and the device families of `tile_gpu.rs`; the pixels are checked there.
    #[test]
    fn a_painted_block_maps_to_its_pass_and_settings() {
        let mut w = trs_world::World::new(40, 40);
        let t = w.tile_mut(10, 12);
        t.set_active(true);
        t.tile_type = 1;
        t.frame_x = 36;
        t.frame_y = 18;
        t.set_color(5);
        let mut out = Vec::new();
        draw_tiles(&w, &DrawEnv::default(), Area { x0: 6, x1: 30, y0: 6, y1: 30 }, true, 0, &mut out);
        let p = out[0].paint.expect("painted block");
        let (shader, params) = paint_sprite(p);
        assert_eq!(shader, trs_render::ShaderId::tile(5));
        assert_eq!(params[0], p.settings.min_hue);
        assert_eq!(params[1], p.settings.max_hue);
        assert_eq!(params[2], p.settings.min_sat);
        assert_eq!(params[3], p.settings.max_sat);
        assert_eq!(params[4], p.settings.hue_test_offset);
        assert_eq!(params[5], if p.settings.invert_special_group_result { 1.0 } else { 0.0 });
    }
}


#[cfg(test)]
mod tree_tests {
    use super::*;

    /// vanilla's `_treeWindCounter` step (TileDrawing.cs 377): 1/240 at rest, 3/240 at wind 1.2 or more, the lerp between.
    #[test]
    fn the_tree_counter_advances_by_vanillas_wind_formula() {
        for (wind, steps) in [(0.0, 1.0), (0.08, 1.0), (1.2, 3.0), (5.0, 3.0), (0.64, 2.0), (-0.64, 2.0)] {
            let mut a = trs_world::draw::tile_data::DrawAnim::default();
            a.advance_wind(wind, std::iter::empty());
            assert!((a.tree_wind_counter - steps / 240.0).abs() < 1e-6, "{wind}");
        }
    }

    /// The view keeps the wind for the draws and advances the counter once per tick.
    #[test]
    fn the_view_advances_the_counter_per_tick_at_its_wind() {
        let mut v = WorldView::new(trs_world::World::new(40, 40), 1);
        v.set_wind(1.2);
        v.advance_wind(std::iter::empty());
        v.advance_wind(std::iter::empty());
        assert!((v.env.anim.tree_wind_counter - 6.0 / 240.0).abs() < 1e-12);
        assert_eq!(v.env.wind_for_visuals, 1.2);
    }

    /// A tree record maps to a sprite whose origin lands at the record's position: the destination's x, y is the
    /// position itself (the renderer lands the origin there), scaled by the zoom, and the rotation and origin are passed to the sprite.
    #[test]
    fn a_tree_record_maps_to_a_sprite_about_its_origin() {
        let t = TreeDraw {
            lit: None,
            tex: Tex::TreeTop(1),
            src: [82, 0, 80, 80],
            pos: [168.0, 336.0],
            rotation: 0.08,
            origin: [40.0, 80.0],
            color: [200, 100, 50, 255],
            paint: None,
            flip: false,
            scale: 1.0,
        };
        let s = tree_sprite(&t, trs_render::TextureId::WHITE, [100.0, 300.0], 2.0, false);
        assert_eq!(s.src, [82.0, 0.0, 80.0, 80.0]);
        assert_eq!(s.dst, [136.0, 72.0, 160.0, 160.0]);
        assert_eq!(s.origin, [40.0, 80.0]);
        assert_eq!(s.rot, 0.08);
        assert_eq!(s.color[0], 200.0 / 255.0);
        assert_eq!(s.shader, trs_render::ShaderId::NONE);
    }

    #[test]
    fn the_camera_follows_the_player_and_stops_at_the_play_area() {
        // Mid-world: the view's top left is the centre less half the view, truncated.
        let c = follow_camera([10000.5, 4000.0], (1920, 1018), 1.0, (33600.0, 9600.0));
        assert_eq!(c, [10000.0 - 960.0 + 960.0, (4000.0f32 - 509.0).trunc() + 509.0]);
        // Near the left and top edges: 640 px in.
        let c = follow_camera([100.0, 100.0], (1920, 1018), 1.0, (33600.0, 9600.0));
        assert_eq!(c, [640.0 + 960.0, 640.0 + 509.0]);
        // Near the right and bottom: 640 px short of the edge.
        let c = follow_camera([33500.0, 9500.0], (1920, 1018), 1.0, (33600.0, 9600.0));
        assert_eq!(c, [33600.0 - 640.0 - 960.0, 9600.0 - 640.0 - 509.0]);
        // Zoomed: the view is smaller in world pixels.
        let c = follow_camera([10000.0, 4000.0], (1920, 1018), 2.0, (33600.0, 9600.0));
        assert_eq!(c, [10000.0, 3999.5]);
    }
}

#[cfg(test)]
mod sky_clock_tests {
    use super::*;

    /// Visual follow-up, item 10: a linked view takes the host's clock. Hand-computed from `SetBackColor` (Main.cs): at 27,000 ticks of
    /// day the sky is white; at 53,857 (the grab's host time, near dusk) `num2 = 1 - (53857 / 54000 - 0.85) * 6.6667 = 0.017654`, so
    /// bg = (0.017654 * 200 + 35, 0.017654 * 85 + 35, 0.017654 * 135 + 35) = (38.53, 36.50, 37.38), cast to bytes (38, 36, 37).
    #[test]
    fn the_snapshots_clock_drives_the_sky_colour() {
        let mut v = WorldView::new(trs_world::World::new(40, 40), 1);
        v.set_sky_from_snapshot(27000.0, true, 0, 0.0, false, false);
        assert_eq!(sky::set_back_color(&v.sky).sky, [255, 255, 255, 255]);
        v.set_sky_from_snapshot(53857.0, true, 0, 0.0, false, false);
        assert_eq!(sky::set_back_color(&v.sky).sky[..3], [38, 36, 37]);
        // Night, full moon at 0 ticks after dusk: num2 = 1, bg = (35, 35, 35).
        v.set_sky_from_snapshot(0.0, false, 0, 0.0, false, false);
        assert_eq!(sky::set_back_color(&v.sky).sky[..3], [35, 35, 35]);
    }
}
