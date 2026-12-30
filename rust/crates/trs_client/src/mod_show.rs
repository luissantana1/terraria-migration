//! Plan 82, 14d and 14e: what the mods want to have shown now (`modded::Show`, kind 0x9C): texts, boxes and pictures in the world and on the window, the
//! color of the sky, and their shaders. Their keys and clicks go to the game as client actions 11 and 12.

use crate::background::BgMisc;
use crate::content::Content;
use crate::hud_inputs::HudScreen;
use crate::projectiles::{shield_quad, MiscOwned};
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

/// In `flip`: not the picture but a round shield of its size.
const SHIELD: u8 = 4;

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
    /// The pointer is on something of a mod: the wheel is for it.
    over: bool,
    /// Held down: the middle button, alt, control.
    middle: bool,
    others: [bool; 2],
    /// The noise of round shields, once one was drawn, and the time they are drawn for.
    perlin: Option<(trs_render::MiscImageId, (i32, i32))>,
    time: f32,
    shields: std::cell::RefCell<Vec<MiscOwned>>,
}

/// What the window has for the pictures of items.
pub struct Slots<'a> {
    pub frame: &'a trs_ui::slot::SlotFrame,
    pub input: &'a trs_ui::textdraw::TextInput,
}
/// `Up`, `Down` and the others as the letters of `typed`.
fn control(keycode: i32) -> Option<char> {
    Some(match keycode {
        8 | 9 | 13 | 27 | 127 => keycode as u8 as char,
        0x4000_0050 => '\u{11}',
        0x4000_004F => '\u{12}',
        0x4000_0052 => '\u{13}',
        0x4000_0051 => '\u{14}',
        0x4000_004A => '\u{1}',
        0x4000_004D => '\u{5}',
        0x4000_0058 => '\r',
        _ => return None,
    })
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

    /// A field of a mod is written into.
    pub fn writes(&self) -> bool {
        self.now.writing
    }
    pub fn takes_wheel(&self) -> bool {
        self.over
    }
    /// What the game must know of the wheel and of what was typed.
    pub fn typed(&mut self, events: &[Event]) -> Option<Vec<u8>> {
        let (mut t, mut wheel) = (String::new(), 0.0);
        for e in events {
            match e {
                Event::MouseButton { button: trs_platform::MouseButton::Middle, pressed, .. } => self.middle = *pressed,
                Event::Key { keycode, pressed, .. } if matches!(*keycode as i32, 0x4000_00E2 | 0x4000_00E6) => self.others[0] = *pressed,
                Event::Key { keycode, pressed, .. } if matches!(*keycode as i32, 0x4000_00E0 | 0x4000_00E4) => self.others[1] = *pressed,
                Event::Text { utf8 } if self.now.writing => t.push_str(utf8),
                Event::Key { keycode, pressed: true, .. } if self.now.writing => t.extend(control(*keycode as i32)),
                Event::MouseWheel { dy, .. } if self.over => wheel += dy * 120.0,
                _ => {}
            }
        }
        if t.is_empty() && wheel == 0.0 {
            return None;
        }
        let mut f = vec![0u8; crate::town_client::ACTION_BYTES];
        let t = &t.as_bytes()[..t.floor_char_boundary(crate::town_client::ACTION_BYTES - 10)];
        (f[0], f[1]) = (crate::town_client::ACTION_KIND, 14);
        f[4..8].copy_from_slice(&(wheel as i32).to_le_bytes());
        f[8..10].copy_from_slice(&(t.len() as u16).to_le_bytes());
        f[10..10 + t.len()].copy_from_slice(t);
        Some(f)
    }
    /// What stands at the pointer.
    pub fn hint(&self) -> Option<&(String, i32, i32)> {
        self.now.hint.as_ref()
    }

    /// The window's size and the pointer in its own points, for mods that draw on it; when something of it is new.
    pub fn view(&mut self, screen: &HudScreen, ui_scale: f32, shift: bool, hovered: Option<&terraria_rs::item_record::ItemRecord>, fonts: Option<&TextFonts>) -> Option<Vec<u8>> {
        if modded::all().1.pictures.is_empty() {
            return None;
        }
        if let (false, Some(fonts)) = (self.letters, fonts) {
            self.letters = true;
            let font = fonts.font(FontId::MouseText);
            let font = trs_assets::font::Font { pages: vec![], glyphs: font.glyphs.clone(), ..*font };
            modded::set_letters(Box::new(move |t| chat::string_size_of_text(&font, &t.encode_utf16().collect::<Vec<_>>(), [1.0; 2], -1.0, false).unwrap_or_default()));
            let of = |id| {
                let f = fonts.font(id);
                trs_assets::font::Font { pages: vec![], glyphs: f.glyphs.clone(), ..*f }
            };
            let all = [of(FontId::ItemStack), of(FontId::MouseText), of(FontId::DeathText)];
            modded::set_fonts(Box::new(move |n, t| {
                let (w, h) = all[(n as usize).min(2)].measure_units(&t.encode_utf16().collect::<Vec<_>>());
                [w, h]
            }));
        }
        let mut f = vec![0u8; crate::town_client::ACTION_BYTES];
        (f[0], f[1], f[2]) = (crate::town_client::ACTION_KIND, 13, screen.mouse_left as u8 | (screen.mouse_right as u8) << 1 | (shift as u8) << 2 | (self.others[0] as u8) << 3 | (self.others[1] as u8) << 4 | (self.middle as u8) << 5);
        for (n, v) in hovered.map_or([0; 3], |r| [r.type_, r.stack, r.prefix as i32]).into_iter().enumerate() {
            f[24 + 4 * n..28 + 4 * n].copy_from_slice(&v.to_le_bytes());
        }
        for (n, v) in [screen.width, screen.height, ui_scale.to_bits() as i32, screen.mouse[0], screen.mouse[1]].into_iter().enumerate() {
            f[4 + 4 * n..8 + 4 * n].copy_from_slice(&v.to_le_bytes());
        }
        (f != self.view).then(|| self.view = f.clone()).map(|_| f)
    }

    /// Before the frame's first `world`: what its shields need.
    pub fn ready(&mut self, content: &mut Content, renderer: &mut dyn Renderer, time: f32) {
        self.time = time;
        if self.perlin.is_none() && self.now.drawn.iter().any(|d| matches!(d.what, DrawnWhat::Sprite { flip, .. } if flip & SHIELD != 0)) {
            self.perlin = content.misc_image(trs_present::npc_draw_boss::PERLIN, renderer);
        }
    }
    /// The round shields among the sprites since the last call.
    pub fn take_shields(&self) -> Vec<MiscOwned> {
        self.shields.take()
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
                // The others are for the window only.
                DrawnWhat::Text(_) | DrawnWhat::Shape { .. } | DrawnWhat::Letters { .. } | DrawnWhat::Item { .. } | DrawnWhat::Clip | DrawnWhat::Unclip => {}
                DrawnWhat::Sprite { picture, part, turn, origin, flip } => {
                    let Some(id) = content.texture(&picture_key(picture), renderer) else { continue };
                    let (part, s) = (part.map(|v| v as f32), d.size.map(|s| s * zoom));
                    let size = [part[2] * s[0], part[3] * s[1]];
                    if flip & SHIELD != 0 {
                        let s = Sprite::plain(id, part, [p[0] - origin[0] * s[0], p[1] - origin[1] * s[1], size[0], size[1]], d.color.map(|c| c as f32 / 255.0));
                        self.shields.borrow_mut().extend(self.perlin.and_then(|i| shield_quad(&s, i, self.time, [px.0 as f32, px.1 as f32], out.len())));
                        continue;
                    }
                    // The origin comes to lie on `p`: the renderer takes it off. The color is multiplied with its alpha already.
                    out.push(Sprite { rot: *turn, origin: *origin, flip_x: flip & 1 != 0, flip_y: flip & 2 != 0, ..Sprite::plain(id, part, [p[0], p[1], size[0], size[1]], d.color.map(|c| c as f32 / 255.0)) });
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
    pub fn window(&mut self, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, screen: &HudScreen, slots: &Slots) -> Result<Option<(i32, i32)>, UiError> {
        self.over = false;
        let on = self.draw_window(batch, assets, fonts, screen, slots)?;
        self.over = on.is_some();
        Ok(on)
    }
    fn draw_window(&self, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, screen: &HudScreen, slots: &Slots) -> Result<Option<(i32, i32)>, UiError> {
        let (mut on, mut clips) = (None, 0);
        let s = screen.ui_scale;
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
            match &d.what {
                DrawnWhat::Clip => {
                    let (x, y) = ((p[0] * s).round() as i32, (p[1] * s).round() as i32);
                    batch.push_clip(x, y, ((p[0] + d.size[0]) * s).round() as i32 - x, ((p[1] + d.size[1]) * s).round() as i32 - y)?;
                    clips += 1;
                    continue;
                }
                DrawnWhat::Unclip => {
                    if clips > 0 {
                        batch.pop_clip()?;
                        clips -= 1;
                    }
                    continue;
                }
                DrawnWhat::Shape { round, border, rim } => {
                    shape(batch, p, d.size, *round, d.color, *border, *rim, s)?;
                    continue;
                }
                DrawnWhat::Letters { text, font, border, rim } => {
                    let font = [FontId::ItemStack, FontId::MouseText, FontId::DeathText][(*font as usize).min(2)];
                    let t: Vec<u16> = text.encode_utf16().collect();
                    let c = |c: [u8; 4]| color(c).map(|v| (v * 255.0) as u8);
                    if *border > 0.0 && rim[3] > 0 {
                        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                            draw_string(batch, fonts, font, &t, [p[0] + dx * border * d.size[0], p[1] + dy * border * d.size[1]], c(*rim), [0.0; 2], d.size)?;
                        }
                    }
                    draw_string(batch, fonts, font, &t, p, c(d.color), [0.0; 2], d.size)?;
                    continue;
                }
                DrawnWhat::Item { kind, stack } => {
                    item(batch, assets, fonts, slots, *kind, *stack, p, d.size, d.color)?;
                    continue;
                }
                _ => {}
            }
            let size = self.put(batch, assets, fonts, d, p)?;
            let m = screen.mouse.map(|v| v as f32);
            if (0..2).all(|k| (p[k]..p[k] + size[k]).contains(&m[k])) {
                // A box without a number still lies over the world.
                if d.id > 0 || on.is_none() && d.what == DrawnWhat::Box {
                    on = Some((d.of, d.id));
                }
            }
        }
        for _ in 0..clips {
            batch.pop_clip()?;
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
            _ => [0.0; 2],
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

/// A box with round corners, row by row of the window's own pixels where it is round; the rows' ends are as strong as the pixel is covered.
#[allow(clippy::too_many_arguments)]
fn shape(batch: &mut UiBatch, p: [f32; 2], size: [f32; 2], round: [f32; 4], fill: [u8; 4], border: f32, rim: [u8; 4], s: f32) -> Result<(), UiError> {
    let (x0, y0) = ((p[0] * s).round(), (p[1] * s).round());
    let (w, h) = (((p[0] + size[0]) * s).round() - x0, ((p[1] + size[1]) * s).round() - y0);
    if w <= 0.0 || h <= 0.0 || fill[3] == 0 && (rim[3] == 0 || border <= 0.0) {
        return Ok(());
    }
    // What lies outside of what shows costs nothing.
    if batch.device_scissor().is_some_and(|c| x0 >= (c[0] + c[2]) as f32 || y0 >= (c[1] + c[3]) as f32 || x0 + w <= c[0] as f32 || y0 + h <= c[1] as f32) {
        return Ok(());
    }
    let most = (w / 2.0).min(h / 2.0);
    let r = round.map(|r| (r * s).clamp(0.0, most));
    let b = if border > 0.0 && rim[3] > 0 { (border * s).max(1.0).min(most).round() } else { 0.0 };
    let colors = [fill, rim].map(|c| color(c));
    let mut put = |x: f32, y: f32, w: f32, h: f32, c: [f32; 4], much: f32| {
        if w <= 0.0 || h <= 0.0 || much <= 0.004 || c[3] <= 0.0 {
            return Ok(());
        }
        let c = c.map(|v| (v * much * 255.0 + 0.5) as u8);
        batch.draw_at(trs_render::TextureId::WHITE, [1, 1], None, [(x0 + x) / s, (y0 + y) / s], c, 0.0, [0.0; 2], [w / s, h / s], 0, 0.0)
    };
    // How far the edge is from the side in this row, for a shape that is `by` smaller on each side.
    let inset = |r: f32, row: f32, by: f32| {
        let (r, d) = ((r - by).max(0.0), row - by);
        if d < r { by + r - (r * r - (r - d) * (r - d)).max(0.0).sqrt() } else { by }
    };
    let edge = |y: f32, by: f32| {
        let (up, down) = (y + 0.5, h - y - 0.5);
        (inset(r[0], up, by).max(inset(r[3], down, by)), w - inset(r[1], up, by).max(inset(r[2], down, by)))
    };
    let mut row = |y: f32, tall: f32| -> Result<(), UiError> {
        let (l, e) = edge(y, 0.0);
        let inner = (y + 0.5 > b && h - y - 0.5 > b).then(|| edge(y, b)).filter(|i| i.1 > i.0);
        let (il, ie) = inner.unwrap_or((e, e));
        let one = |put: &mut dyn FnMut(f32, f32, f32, f32, [f32; 4], f32) -> Result<(), UiError>, from: f32, to: f32, c: [f32; 4], smooth: (bool, bool)| -> Result<(), UiError> {
            let (a, z) = (if smooth.0 { from.ceil() } else { from.round() }, if smooth.1 { to.floor() } else { to.round() });
            if smooth.0 {
                put(a - 1.0, y, 1.0, tall, c, a - from)?;
            }
            if smooth.1 {
                put(z, y, 1.0, tall, c, to - z)?;
            }
            put(a, y, z - a, tall, c, 1.0)
        };
        if b > 0.0 {
            if inner.is_some() {
                one(&mut put, l, il, colors[1], (true, false))?;
                one(&mut put, ie, e, colors[1], (false, true))?;
                one(&mut put, il, ie, colors[0], (false, false))
            } else {
                one(&mut put, l, e, colors[1], (true, true))
            }
        } else {
            one(&mut put, l, e, colors[0], (true, true))
        }
    };
    let (top, bottom) = (r[0].max(r[1]).max(b).ceil(), r[2].max(r[3]).max(b).ceil());
    let mut y = 0.0;
    while y < top.min(h) {
        row(y, 1.0)?;
        y += 1.0;
    }
    if h - bottom > y {
        row(y, h - bottom - y)?;
        y = h - bottom;
    }
    while y < h {
        row(y, 1.0)?;
        y += 1.0;
    }
    Ok(())
}

/// `ItemSlot.DrawItemIcon` around `middle`, and how many there are.
#[allow(clippy::too_many_arguments)]
fn item(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, slots: &Slots, kind: i32, stack: i32, middle: [f32; 2], [limit, scale]: [f32; 2], light: [u8; 4]) -> Result<(), UiError> {
    let Some(mut record) = crate::item_defaults::defaults_for(kind) else { return Ok(()) };
    record.stack = stack;
    let d = trs_ui::slot::SlotDraw {
        item: record,
        color: crate::item_defaults::color_for(kind),
        context: 14,
        slot: 0,
        position: [0.0; 2],
        light,
        scale,
        count: -1,
        animated: crate::hud_inputs::item_animated(kind),
        pulse: 0,
        glow: Default::default(),
        link_point_id: -1,
    };
    match trs_ui::slot::draw_icon(batch, assets, fonts, slots.frame, &d, middle, limit, slots.input) {
        Err(trs_ui::slot::SlotDrawError::Ui(e)) => Err(e),
        _ => Ok(()),
    }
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
