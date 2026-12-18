//! The client's world view (plans/67-world-layers.md, 5d/5e): a loaded world, framed lazily by section as it comes
//! into view (vanilla's `SectionTileFrameWithCheck`), drawn in vanilla's layer order through `trs_world::draw`.

use std::collections::HashMap;

use trs_render::{Renderer, Sprite, TextureId};
use trs_world::draw::{self, Area, DrawCmd, DrawEnv, Tex};
use trs_world::frame::{Framer, SECTION_H, SECTION_W};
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
    sections_y: i32,
    rng: Option<UnifiedRandom>,
    cmds: Vec<DrawCmd>,
    textures: HashMap<Tex, Option<TextureId>>,
    /// Draw commands whose texture was not loaded yet (last frame).
    pub waiting: usize,
    /// The biome's water style (`Main.waterStyle`); 0 (pure water) until biomes are tracked.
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
    /// `TRS_PAINT=1`: painted tiles and walls are drawn through their TileShader passes (plan 69, 7g2 e). Off, every draw is
    /// the plain sprite, as before 7g2.
    paint_passes: bool,
}

/// The sprite's pass and parameters for a painted draw (plan 69, 7g2 d and e): the pass's id, and the six settings in
/// `Sprite.params` where the passes read them (`params[0..4]` = leafMinHue, leafMaxHue, leafMinSat, leafMaxSat;
/// `params[4]` = leafHueTestOffset; `params[5]` = invertSpecialGroupResult as 1.0 or 0.0).
pub fn paint_sprite(p: trs_world::draw::PaintPass) -> (trs_render::ShaderId, [f32; 8]) {
    let s = p.settings;
    let invert = if s.invert_special_group_result { 1.0 } else { 0.0 };
    (trs_render::ShaderId::tile(p.pass as u16), [s.min_hue, s.max_hue, s.min_sat, s.max_sat, s.hue_test_offset, invert, 0.0, 0.0])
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
            sections_y,
            rng: Some(UnifiedRandom::new(seed)),
            cmds: Vec::new(),
            textures: HashMap::new(),
            waiting: 0,
            water_style: 0,
            lighting: Some(Engine::new(1, 2, 3)),
            light_env: LightEnv::default(),
            sky: SkyInputs::default(),
            mushroom: Default::default(),
            sky_color: [255; 4],
            lit_this_frame: false,
            behind: Vec::new(),
            paint_passes: std::env::var("TRS_PAINT").as_deref() == Ok("1"),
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
        self.sky_color = colors.sky;
        self.light_env.tile_color = colors.tile;
        self.light_env.water_style = self.water_style;
        self.light_env.draw_invisible_walls = self.env.show_invisible;
        let Some(engine) = &mut self.lighting else {
            self.env.light = None;
            return;
        };
        let screen = Rect { x: area.x0, y: area.y0, w: area.x1 - area.x0, h: area.y1 - area.y0 };
        if self.env.light.is_none() {
            engine.scan(&self.world, &self.env, &self.light_env, screen);
            engine.blur_and_present_with(&self.light_env, gpu);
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

    /// Frames every section the area touches that is not framed yet, as vanilla does before drawing.
    fn frame_visible(&mut self, area: Area) {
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
        if !self.lit_this_frame {
            self.light(area, None);
        }
        self.lit_this_frame = false;
        self.cmds.clear();
        if self.lighting.is_some() {
            // Stand-in for the underground backgrounds (step 7): below the surface line vanilla shows background art
            // under the same lighting, which is dark away from light; without that art, black, not the sky colour.
            let top = (self.world.world_surface as f32 * 16.0).max(tl[1]);
            let bottom = tl[1] + vh + 32.0;
            if top < bottom {
                self.cmds.push(DrawCmd {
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
        draw::draw_liquid(&self.world, &self.env, liquid_area, style, true, &mut self.cmds);
        draw::draw_walls(&self.world, &self.env, area, &mut self.cmds);
        let after_walls = self.cmds.len();
        draw::draw_tiles(&self.world, &self.env, area, false, style, &mut self.cmds);
        draw::draw_tiles(&self.world, &self.env, area, true, style, &mut self.cmds);
        draw::draw_liquid(&self.world, &self.env, liquid_area, style, false, &mut self.cmds);
        self.waiting = 0;
        // Vanilla draws the world at 1× at integer screen positions (`(int)screenPosition`), then scales the result by
        // the zoom about the screen centre; scaling each quad's destination gives the same pixels with nearest sampling.
        let cam = [tl[0].floor(), tl[1].floor()];
        let z = self.zoom;
        let mut behind = Some(std::mem::take(&mut self.behind));
        for (i, c) in self.cmds.iter().enumerate() {
            if i == after_walls {
                out.extend(behind.take().unwrap_or_default());
            }
            let tex = *self.textures.entry(c.tex).or_insert(None);
            let tex = match tex {
                Some(t) => t,
                None => match content.texture(&c.tex.key(), renderer) {
                    Some(t) => {
                        self.textures.insert(c.tex, Some(t));
                        t
                    }
                    None => {
                        self.waiting += 1;
                        continue;
                    }
                },
            };
            let [sx, sy, sw, sh] = c.src.map(|v| v as f32);
            let src = if c.flip_x { [sx + sw, sy, -sw, sh] } else { [sx, sy, sw, sh] };
            let color = c.color.map(|v| v as f32 / 255.0);
            let corners = c.corners.map(|cs| cs.map(|k| k.map(|v| v as f32 / 255.0)));
            let [dw, dh] = c.size.unwrap_or([sw, sh]);
            let (shader, params) = match (self.paint_passes, c.paint) {
                (true, Some(p)) => paint_sprite(p),
                _ => (trs_render::ShaderId::NONE, [0.0; 8]),
            };
            out.push(Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners, texture: tex, src, dst: [(c.pos[0] - cam[0]) * z, (c.pos[1] - cam[1]) * z, dw * z, dh * z], color, shader, params, dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point });
        }
        out.extend(behind.take().unwrap_or_default());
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

