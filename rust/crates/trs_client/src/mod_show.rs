//! Plan 82, 14d and 14e: what the mods want to have shown now (`modded::Show`, kind 0x9C): texts, boxes and pictures in the world and on the window, the
//! color of the sky, and their shaders. Their keys and clicks go to the game as client actions 11 and 12.

use crate::background::BgMisc;
use crate::content::Content;
use crate::hud_inputs::HudScreen;
use crate::world_view::WorldView;
use std::collections::HashMap;
use std::sync::Arc;
use terraria_rs::item::modded::{self, place, Drawn, DrawnWhat, Show};
use trs_platform::Event;
use trs_render::ui::{Affine2, UiBatch, UiError};
use trs_render::{premultiply, Blend, MiscSampler, MiscVertex, Renderer, ScreenDraw, ShaderId, Sprite, SpriteSampler};
use trs_ui::chat;
use trs_ui::draw::Assets;
use trs_ui::style::Rect;
use trs_ui::textdraw::{draw_string, measure, FontId, TextFonts};

/// What a picture of a mod is called among the files.
pub fn picture_key(name: &str) -> String {
    if name.starts_with("Images/") { name.into() } else { format!("Mods/Pictures/{name}") }
}

#[derive(Default)]
pub struct ModShow {
    now: Arc<Show>,
    /// Creatures and projectiles whose own picture is left out.
    pub without: [Vec<i32>; 2],
    /// By file: the pass and whether it is behind the world. `None`: it does not work.
    shaders: HashMap<String, Option<u16>>,
    /// The keys: their names and places, for the mods with this number.
    keys: (u64, Vec<String>),
    down: u64,
    /// What the game was told last of the window.
    view: Vec<u8>,
    letters: bool,
}

fn color(c: [u8; 4]) -> [f32; 4] {
    premultiply(c.map(|v| v as f32 / 255.0))
}

impl ModShow {
    /// Once a frame.
    pub fn frame(&mut self) {
        self.now = modded::show();
        let all = |of: &str| self.now.hidden.iter().filter_map(|h| h.strip_prefix("Vanilla: ")?.strip_prefix(of)?.trim().parse().ok()).collect();
        self.without = [all("Npc "), all("Projectile ")];
    }
    pub fn hides(&self, layer: &str) -> bool {
        self.now.hidden.iter().any(|h| h == layer)
    }

    /// The player has set them anew while the game runs.
    pub fn set_keys(&mut self, names: Vec<String>) {
        if names.len() == self.keys.1.len() {
            (self.keys.1, self.down) = (names, 0);
        }
    }

    /// The keys that changed, for the game. While something is written none is down.
    pub fn keys(&mut self, events: &[Event], writing: bool) -> Option<Vec<u8>> {
        let (times, all) = modded::all();
        if self.keys.0 != times {
            self.keys = (times, all.keys.iter().map(|k| k.1.clone()).collect());
            self.down = 0;
        }
        let before = self.down;
        for (name, pressed, _) in events.iter().filter_map(crate::controls_client::press_name) {
            for (n, _) in self.keys.1.iter().take(64).enumerate().filter(|k| k.1 == name) {
                self.down = self.down & !(1 << n) | u64::from(pressed && !writing) << n;
            }
        }
        if writing {
            self.down = 0;
        }
        (self.down != before).then(|| {
            let mut f = vec![0u8; crate::town_client::ACTION_BYTES];
            (f[0], f[1]) = (crate::town_client::ACTION_KIND, 11);
            f[4..12].copy_from_slice(&self.down.to_le_bytes());
            f
        })
    }

    /// The window's size and the pointer in its own points, for mods that draw on it; when something of it is new.
    pub fn view(&mut self, screen: &HudScreen, ui_scale: f32, shift: bool, fonts: Option<&TextFonts>) -> Option<Vec<u8>> {
        if modded::all().1.pictures.is_empty() {
            return None;
        }
        if let (false, Some(fonts)) = (self.letters, fonts) {
            self.letters = true;
            let font = fonts.font(FontId::MouseText);
            let font = trs_assets::font::Font { pages: vec![], glyphs: font.glyphs.clone(), ..*font };
            modded::set_letters(Box::new(move |t| chat::string_size_of_text(&font, &t.encode_utf16().collect::<Vec<_>>(), [1.0; 2], -1.0, false).unwrap_or_default()));
        }
        let mut f = vec![0u8; crate::town_client::ACTION_BYTES];
        (f[0], f[1], f[2]) = (crate::town_client::ACTION_KIND, 13, screen.mouse_left as u8 | (screen.mouse_right as u8) << 1 | (shift as u8) << 2);
        for (n, v) in [screen.width, screen.height, ui_scale.to_bits() as i32, screen.mouse[0], screen.mouse[1]].into_iter().enumerate() {
            f[4 + 4 * n..8 + 4 * n].copy_from_slice(&v.to_le_bytes());
        }
        (f != self.view).then(|| self.view = f.clone()).map(|_| f)
    }

    /// The boxes and pictures at `BEHIND` or `WORLD`. `tl`: the upper left corner of the window in the world.
    pub fn world(&self, at: i32, v: &WorldView, px: (u32, u32), content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(trs_render::TextureId) -> Option<(u32, u32)>, out: &mut Vec<Sprite>) {
        if at == place::BEHIND && !modded::all().1.pictures.is_empty() {
            if let Some(l) = v.env.light.clone() {
                modded::set_light(Box::new(move |x, y| l.color(x, y)));
            }
        }
        if self.now.drawn.is_empty() {
            return;
        }
        let (tl, zoom) = (v.top_left(px), v.zoom);
        for d in self.now.drawn.iter().filter(|d| d.place == at) {
            let p = [0, 1].map(|k| (d.at[k] - tl[k]) * zoom);
            match &d.what {
                DrawnWhat::Text(_) => {}
                DrawnWhat::Sprite { picture, part, turn, origin, flip } => {
                    let Some(id) = content.texture(&picture_key(picture), renderer) else { continue };
                    let (part, s) = (part.map(|v| v as f32), d.size.map(|s| s * zoom));
                    let dst = [p[0] - origin[0] * s[0], p[1] - origin[1] * s[1], part[2] * s[0], part[3] * s[1]];
                    // The color is multiplied with its alpha already.
                    out.push(Sprite { rot: *turn, origin: *origin, flip_x: flip & 1 != 0, flip_y: flip & 2 != 0, ..Sprite::plain(id, part, dst, d.color.map(|c| c as f32 / 255.0)) });
                }
                DrawnWhat::Box => out.push(Sprite::plain(trs_render::TextureId::WHITE, [0.0, 0.0, 1.0, 1.0], [p[0], p[1], d.size[0] * zoom, d.size[1] * zoom], color(d.color))),
                DrawnWhat::Picture(name) => {
                    let Some((id, (w, h))) = content.texture(&picture_key(name), renderer).and_then(|t| Some((t, size_of(t)?))) else { continue };
                    let (w, h, s) = (w as f32, h as f32, d.size[0] * zoom);
                    out.push(Sprite::plain(id, [0.0, 0.0, w, h], [p[0], p[1], w * s, h * s], color(d.color)));
                }
            }
        }
    }

    /// The texts in the world, in the batch that is open: it has the window's own pixels.
    pub fn world_texts(&self, batch: &mut UiBatch, fonts: &TextFonts, screen: &HudScreen) -> Result<(), UiError> {
        for d in self.now.drawn.iter().filter(|d| place::in_world(d.place)) {
            if let DrawnWhat::Text(t) = &d.what {
                let p = [0, 1].map(|k| (d.at[k] - screen.camera[k]) * screen.zoom);
                text(batch, fonts, t, p, d.color, d.size[0] * screen.zoom)?;
            }
        }
        Ok(())
    }

    /// What is on the window. Gives what the pointer is on, the topmost that can be clicked: the frame of the click, and whether it is one.
    pub fn window(&self, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, screen: &HudScreen) -> Result<Option<(i32, i32)>, UiError> {
        let mut on = None;
        if !self.now.drawn.iter().any(|d| !place::in_world(d.place)) {
            return Ok(on);
        }
        batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(Affine2::scale(screen.ui_scale)))?;
        let (w, h) = (screen.width as f32, screen.height as f32);
        for d in self.now.drawn.iter().filter(|d| !place::in_world(d.place)) {
            let from = match d.place {
                place::TOP_RIGHT => [w, 0.0],
                place::BOTTOM_LEFT => [0.0, h],
                place::BOTTOM_RIGHT => [w, h],
                place::CENTRE => [w / 2.0, h / 2.0],
                _ => [0.0; 2],
            };
            let p = [from[0] + d.at[0], from[1] + d.at[1]];
            let size = self.put(batch, assets, fonts, d, p)?;
            let m = screen.mouse.map(|v| v as f32);
            if (0..2).all(|k| (p[k]..p[k] + size[k]).contains(&m[k])) {
                // A box without a number still lies over the world.
                if d.id > 0 || on.is_none() && d.what == DrawnWhat::Box {
                    on = Some((d.of, d.id));
                }
            }
        }
        batch.end()?;
        Ok(on)
    }

    fn put(&self, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, d: &Drawn, p: [f32; 2]) -> Result<[f32; 2], UiError> {
        Ok(match &d.what {
            DrawnWhat::Text(t) => {
                let t = modded::with_keys(t, |k| self.bound(k));
                text(batch, fonts, &t, p, d.color, d.size[0])?;
                let lines: Vec<[f32; 2]> = t.lines().map(|l| measure(fonts, FontId::MouseText, &l.encode_utf16().collect::<Vec<_>>())).collect();
                [lines.iter().fold(0.0f32, |w, l| w.max(l[0])) * d.size[0], lines.len() as f32 * LINE * d.size[0]]
            }
            // Only for the pointer.
            DrawnWhat::Box if d.color[3] == 0 => d.size,
            DrawnWhat::Box => {
                let r = Rect { x: p[0] as i32, y: p[1] as i32, width: d.size[0] as i32, height: d.size[1] as i32 };
                // The border of vanilla's windows, as dark as there.
                let border = [0, 0, 0, d.color[3]];
                let c = d.color;
                let a = c[3] as u32;
                crate::ui_panels::panel(batch, assets, r, [(c[0] as u32 * a / 255) as u8, (c[1] as u32 * a / 255) as u8, (c[2] as u32 * a / 255) as u8, c[3]], border)?;
                d.size
            }
            DrawnWhat::Picture(name) => {
                let t = assets.get(&picture_key(name));
                let c = color(d.color).map(|v| (v * 255.0) as u8);
                batch.draw_at(t.id, t.size, None, p, c, 0.0, [0.0; 2], [d.size[0]; 2], 0, 0.0)?;
                t.size.map(|v| v as f32 * d.size[0])
            }
            DrawnWhat::Sprite { picture, part, turn, origin, flip } => {
                let t = assets.get(&picture_key(picture));
                batch.draw_at(t.id, t.size, Some(*part), p, d.color, *turn, *origin, d.size, *flip, 0.0)?;
                [0.0; 2]
            }
        })
    }

    fn bound(&self, key: &str) -> Option<String> {
        let n = modded::all().1.keys.iter().position(|k| k.0 == key)?;
        self.keys.1.get(n).cloned()
    }

    /// The pass of a shader; made the first time it runs.
    fn pass(&mut self, renderer: &mut dyn Renderer, s: &modded::ModShader) -> Option<u16> {
        *self.shaders.entry(s.file.clone()).or_insert_with(|| {
            let made = std::fs::read_to_string(&s.file).map_err(|e| e.to_string()).and_then(|t| trs_shader::compile(&t, s.sky)).and_then(|c| renderer.add_shader(s.sky, &c).map_err(|e| e.0));
            made.map_err(|e| eprintln!("[client] the shader {} of a mod does not work: {e}", s.key)).ok()
        })
    }
    fn running(&mut self, sky: bool, renderer: &mut dyn Renderer) -> Vec<(u16, [f32; 4])> {
        let now = self.now.clone();
        if now.shaders.is_empty() {
            return vec![];
        }
        let all = modded::all().1;
        let known = now.shaders.iter().filter_map(|(k, with)| Some((all.shaders.iter().find(|s| s.key == *k && s.sky == sky)?, *with)));
        known.filter_map(|(s, with)| Some((self.pass(renderer, s)?, with))).collect()
    }
    fn registers(v: &WorldView, px: (u32, u32), time: f32, with: [f32; 4]) -> [[f32; 4]; 16] {
        let (tl, mut r) = (v.top_left(px), [[0.0; 4]; 16]);
        r[0] = [px.0 as f32, px.1 as f32, tl[0], tl[1]];
        r[1] = [time, with[0].min(1.0), 0.0, 0.0];
        r[2] = [with[1], with[2], with[3], 0.0];
        r
    }
    /// In front of the sky: after the first `after` sprites.
    pub fn sky(&mut self, renderer: &mut dyn Renderer, v: &WorldView, px: (u32, u32), time: f32, after: usize) -> Vec<BgMisc> {
        let run = self.running(true, renderer);
        let corner = |x: f32, y: f32| MiscVertex { position: [x * px.0 as f32, y * px.1 as f32, 0.0], color: [255; 4], uv: [x, y, 0.0] };
        run.into_iter()
            .map(|(pass, with)| BgMisc {
                pass: ShaderId::own(pass),
                vertices: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0)],
                indices: [0, 1, 2, 2, 1, 3],
                registers: Self::registers(v, px, time, with),
                matrix: [[0.0; 4]; 4],
                s0: trs_render::MiscS0::White,
                after_sprites: after,
            })
            .collect()
    }
    /// Over the finished picture of the world, after vanilla's own.
    pub fn screen(&mut self, renderer: &mut dyn Renderer, v: &WorldView, px: (u32, u32), time: f32) -> Vec<ScreenDraw> {
        let run = self.running(false, renderer);
        run.into_iter()
            .map(|(pass, with)| ScreenDraw {
                pass: trs_render::shaders::OWN_SCREEN + pass as u32,
                block: Self::registers(v, px, time, with),
                blend: Blend::Alpha,
                tint: [1.0; 4],
                images: [None; 3],
                scene_sampler: MiscSampler::LinearClamp,
                image_sampler: MiscSampler::LinearClamp,
            })
            .collect()
    }
}

/// A click on something of a mod.
pub fn click((of, id): (i32, i32), right: bool) -> Vec<u8> {
    let mut f = vec![0u8; crate::town_client::ACTION_BYTES];
    (f[0], f[1], f[2]) = (crate::town_client::ACTION_KIND, 12, right as u8);
    f[4..8].copy_from_slice(&of.to_le_bytes());
    f[8..12].copy_from_slice(&id.to_le_bytes());
    f
}

/// The height of a line.
const LINE: f32 = 28.0;

/// With the black border of vanilla's texts, and the marks of the chat for colors.
fn text(batch: &mut UiBatch, fonts: &TextFonts, t: &str, at: [f32; 2], c: [u8; 4], scale: f32) -> Result<(), UiError> {
    for (n, l) in t.lines().enumerate() {
        let (units, y) = (l.encode_utf16().collect::<Vec<_>>(), at[1] + n as f32 * LINE * scale);
        let parts = chat::parse_message(&units, c).unwrap_or_else(|_| vec![chat::Snippet::text(&units, c)]);
        let placed = chat::layout_snippets(fonts.font(FontId::MouseText), &parts, [scale; 2], -1.0, false);
        for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
            for p in &placed {
                draw_string(batch, fonts, FontId::MouseText, &p.snippet.text, [at[0] + p.position[0] + dx * scale, y + dy * scale], [0, 0, 0, c[3]], [0.0; 2], [scale; 2])?;
            }
        }
        for p in &placed {
            let s = p.snippet.color;
            let front = color([s[0], s[1], s[2], c[3]]).map(|v| (v * 255.0) as u8);
            draw_string(batch, fonts, FontId::MouseText, &p.snippet.text, [at[0] + p.position[0], y], front, [0.0; 2], [scale; 2])?;
        }
    }
    Ok(())
}

/// The sky's color with what the mods say of it.
pub fn sky_color(vanilla: [u8; 4]) -> [u8; 4] {
    let Some((c, much)) = modded::show().sky else { return vanilla };
    let mut now = vanilla;
    (0..3).for_each(|k| now[k] = (vanilla[k] as f32 * (1.0 - much) + c[k] * 255.0 * much) as u8);
    now
}
