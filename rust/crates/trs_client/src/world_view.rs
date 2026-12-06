//! The client's world view (plans/67-world-layers.md, 5d/5e): a loaded world, framed lazily by section as it comes
//! into view (vanilla's `SectionTileFrameWithCheck`), drawn in vanilla's layer order through `trs_world::draw`.

use std::collections::HashMap;

use trs_render::{Renderer, Sprite, TextureId};
use trs_world::draw::{self, Area, DrawCmd, DrawEnv, Tex};
use trs_world::frame::{Framer, SECTION_H, SECTION_W};
use trs_world::rng::UnifiedRandom;
use trs_world::World;

use crate::content::Content;

pub struct WorldView {
    pub world: World,
    pub env: DrawEnv,
    /// Camera: the world pixel at the view's top left.
    pub camera: [f32; 2],
    framed: Vec<bool>,
    sections_y: i32,
    rng: Option<UnifiedRandom>,
    cmds: Vec<DrawCmd>,
    textures: HashMap<Tex, Option<TextureId>>,
    /// Draw commands whose texture was not loaded yet (last frame).
    pub waiting: usize,
    /// The biome's water style (`Main.waterStyle`); 0 (pure water) until biomes are tracked.
    pub water_style: i32,
}

impl WorldView {
    pub fn new(world: World, seed: i32) -> Self {
        let sections_x = (world.width as i32 + SECTION_W - 1) / SECTION_W;
        let sections_y = (world.height as i32 + SECTION_H - 1) / SECTION_H;
        Self {
            world,
            env: DrawEnv::default(),
            camera: [0.0, 0.0],
            framed: vec![false; (sections_x * sections_y) as usize],
            sections_y,
            rng: Some(UnifiedRandom::new(seed)),
            cmds: Vec::new(),
            textures: HashMap::new(),
            waiting: 0,
            water_style: 0,
        }
    }

    /// Centres the camera on a tile.
    pub fn look_at_tile(&mut self, x: i32, y: i32, view: (u32, u32)) {
        self.camera = [(x * 16) as f32 - view.0 as f32 / 2.0, (y * 16) as f32 - view.1 as f32 / 2.0];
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
        let area = Area::for_view(self.camera[0], self.camera[1], view.0 as f32, view.1 as f32, self.world.width as i32, self.world.height as i32);
        if area.x1 <= area.x0 || area.y1 <= area.y0 {
            return;
        }
        self.frame_visible(area);
        self.cmds.clear();
        let (mx, my) = (self.world.width as i32, self.world.height as i32);
        let liquid_area = area.grown(12, mx, my);
        let style = self.water_style;
        // Main's order: background liquid, walls, non-solid tiles, solid tiles (with liquid behind them), liquid.
        draw::draw_liquid(&self.world, &self.env, liquid_area, style, true, &mut self.cmds);
        draw::draw_walls(&self.world, &self.env, area, &mut self.cmds);
        draw::draw_tiles(&self.world, &self.env, area, false, style, &mut self.cmds);
        draw::draw_tiles(&self.world, &self.env, area, true, style, &mut self.cmds);
        draw::draw_liquid(&self.world, &self.env, liquid_area, style, false, &mut self.cmds);
        self.waiting = 0;
        // Vanilla draws at integer screen positions: `(int)screenPosition`.
        let cam = [self.camera[0].floor(), self.camera[1].floor()];
        for c in &self.cmds {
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
            out.push(Sprite { texture: tex, src, dst: [c.pos[0] - cam[0], c.pos[1] - cam[1], sw, sh], color });
        }
    }
}
