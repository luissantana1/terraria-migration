//! The client's side of the assets (plans/66-assets.md): requests to the asset thread, results into the renderer's
//! atlas, the font and its pages on demand, and the loading report.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use trs_assets::stream::{AssetThread, Kind, Loaded};
use trs_assets::{atlas, AssetRoot, Font, Placed, Texture};
use trs_render::{DyeImageId, MiscImageId, Renderer, Sprite, TextureData, TextureId};

/// Request ids of the fonts start here (`FONT_BASE + index`); index 0 is `Fonts/Mouse_Text`, the font `draw_text` uses.
const FONT_BASE: u64 = u64::MAX - 64;

/// A font request: the key, and `None` while it is pending, `Some(None)` when it failed, `Some(Some(_))` when it is loaded.
struct FontSlot {
    key: String,
    font: Option<Option<Font>>,
}

pub struct Content {
    thread: Option<AssetThread>,
    root: Option<Arc<AssetRoot>>,
    fonts: Vec<FontSlot>,
    /// Atlas pages of each font: keyed by (font index, page).
    font_pages: HashMap<(usize, u32), TextureId>,
    /// Requested sheets by request id: key, then the texture once it arrives.
    sheets: Vec<(String, Option<TextureId>)>,
    /// Sheet index by key, for requests on demand ([`Content::texture`]).
    by_key: HashMap<String, usize>,
    arrived: usize,
    /// The unpadded size of each uploaded sheet by key (the splash draws need it before the texture is drawn).
    dims: HashMap<String, (u32, u32)>,
    failed: Vec<String>,
    decode_time: Duration,
    pub load_started: Option<Instant>,
    pub load_finished: Option<Instant>,
    glyphs: Vec<Placed>,
    /// The dye images by asset key (plan 69, 7g3 e), loaded once: `None` when the content has no such image.
    dye_images: HashMap<String, Option<DyeImageId>>,
    misc_images: HashMap<String, Option<(MiscImageId, (i32, i32))>>,
    /// How solid the backgrounds and clouds are, a texel in four each way: what hides the sun ([`Content::solidity`]).
    solid: HashMap<TextureId, (usize, Vec<u8>)>,
    /// Where the sheets of tiles and walls hide the sky ([`crate::sky_box`]).
    pub hiding: HashMap<TextureId, crate::sky_box::Solid>,
}

impl Content {
    /// Finds the install and starts the asset thread; without an install everything stays a placeholder.
    pub fn new() -> Self {
        let root = match AssetRoot::find() {
            Ok(r) => Some(Arc::new(r)),
            Err(e) => {
                eprintln!("[client] {e}");
                eprintln!("[client] run trs-extract-assets once (or set TRS_CONTENT to your Terraria install or its Content folder); drawing placeholders");
                None
            }
        };
        let thread = root.clone().map(AssetThread::spawn);
        let mut content = Self {
            thread,
            root,
            fonts: Vec::new(),
            font_pages: HashMap::new(),
            sheets: Vec::new(),
            by_key: HashMap::new(),
            arrived: 0,
            dims: HashMap::new(),
            failed: Vec::new(),
            decode_time: Duration::ZERO,
            load_started: None,
            load_finished: None,
            glyphs: Vec::new(),
            dye_images: HashMap::new(),
            misc_images: HashMap::new(), solid: HashMap::new(), hiding: HashMap::new(),
        };
        content.request_font("Fonts/Mouse_Text");
        content
    }

    /// Requests a sprite font by its content key (`Fonts/Mouse_Text`), once; a font that is already requested keeps its
    /// index. Returns the index; without an install the font stays pending and the text is not drawn.
    pub fn request_font(&mut self, key: &str) -> usize {
        if let Some(i) = self.fonts.iter().position(|f| f.key == key) {
            return i;
        }
        let i = self.fonts.len();
        if let Some(t) = &self.thread {
            t.request(FONT_BASE + i as u64, key, Kind::Font);
        }
        // With no install there is no thread: the font can never arrive, so it counts as failed.
        let font = if self.thread.is_some() { None } else { Some(None) };
        self.fonts.push(FontSlot { key: key.to_string(), font });
        i
    }

    /// Every requested font has arrived or failed.
    pub fn fonts_done(&self) -> bool {
        self.fonts.iter().all(|f| f.font.is_some())
    }

    /// The loaded font at `index`, if it arrived.
    pub fn font(&self, index: usize) -> Option<&Font> {
        self.fonts.get(index)?.font.as_ref()?.as_ref()
    }

    /// `TRS_LOAD`: comma-separated groups of `Images/` sheets to stream (`tiles`, `walls`, or any file-name prefix such
    /// as `NPC_`). Requested in numeric order.
    pub fn request_groups(&mut self, spec: &str) {
        let (Some(root), Some(thread)) = (&self.root, &self.thread) else { return };
        let mut keys = Vec::new();
        let names: Vec<String> = std::fs::read_dir(root.content_dir().join("Images"))
            .map(|d| d.flatten().filter_map(|e| e.file_name().to_str().map(str::to_string)).collect())
            .unwrap_or_default();
        for group in spec.split(',').map(str::trim).filter(|g| !g.is_empty()) {
            let prefix = match group {
                "tiles" => "Tiles_",
                "walls" => "Wall_",
                other => other,
            };
            let mut found: Vec<(u64, String)> = names
                .iter()
                .filter_map(|n| {
                    let stem = n.strip_suffix(".xnb")?;
                    let rest = stem.strip_prefix(prefix)?;
                    Some((rest.parse::<u64>().unwrap_or(u64::MAX), format!("Images/{stem}")))
                })
                .collect();
            found.sort();
            keys.extend(found.into_iter().map(|(_, k)| k));
        }
        for key in keys {
            let id = self.sheets.len() as u64;
            thread.request(id, key.clone(), Kind::Texture);
            self.by_key.insert(key.clone(), self.sheets.len());
            self.sheets.push((key, None));
        }
        if !self.sheets.is_empty() {
            self.load_started = Some(Instant::now());
            eprintln!("[client] streaming {} sheets ({spec})", self.sheets.len());
        }
    }

    /// Moves finished results into the renderer. The frame's arrivals are added tallest first, so they pack well.
    pub fn pump(&mut self, renderer: &mut dyn Renderer) {
        let Some(thread) = &self.thread else { return };
        let mut batch: Vec<(u64, Texture)> = Vec::new();
        while let Some(r) = thread.poll() {
            self.decode_time += r.took;
            match r.result {
                Ok(Loaded::Font(f)) if r.id >= FONT_BASE => {
                    eprintln!("[client] font {}: {} glyphs, {} pages, {:?}", r.key, f.glyphs.len(), f.pages.len(), r.took);
                    if let Some(slot) = self.fonts.get_mut((r.id - FONT_BASE) as usize) {
                        slot.font = Some(Some(*f));
                    }
                }
                Ok(Loaded::Texture(t)) => batch.push((r.id, t)),
                Ok(_) => {}
                Err(e) => {
                    if r.id >= FONT_BASE {
                        if let Some(slot) = self.fonts.get_mut((r.id - FONT_BASE) as usize) {
                            slot.font = Some(None);
                        }
                    } else {
                        self.arrived += 1;
                    }
                    self.failed.push(format!("{}: {e}", r.key));
                }
            }
        }
        batch.sort_by_key(|(_, t)| std::cmp::Reverse(t.height));
        for (id, t) in batch {
            self.arrived += 1;
            let key = self.sheets[id as usize].0.clone();
            let (w, pad) = (t.width as usize, atlas::PAD as usize);
            let inner = [w - 2 * pad, t.height as usize - 2 * pad];
            let solid = (key.starts_with("Images/Background_") || key.starts_with("Images/Cloud_")).then(|| {
                let texels = (0..inner[1]).step_by(4).flat_map(|y| (0..inner[0]).step_by(4).map(move |x| (x, y)));
                (inner[0].div_ceil(4), texels.map(|(x, y)| t.rgba[((y + pad) * w + x + pad) * 4 + 3]).collect::<Vec<u8>>())
            });
            let hiding = (key.starts_with("Images/Tiles_") || key.starts_with("Images/Wall_"))
                .then(|| crate::sky_box::Solid::new(inner[0], inner[1], |x, y| t.rgba[((y + pad) * w + x + pad) * 4 + 3]));
            let data = TextureData { width: t.width, height: t.height, pad: atlas::PAD, rgba: t.rgba };
            self.dims.insert(key, (t.width - 2 * atlas::PAD, t.height - 2 * atlas::PAD));
            match renderer.add_texture(data) {
                Ok(tex) => {
                    self.sheets[id as usize].1 = Some(tex);
                    self.solid.extend(solid.map(|s| (tex, s)));
                    self.hiding.extend(hiding.map(|s| (tex, s)));
                }
                Err(e) => self.failed.push(format!("{}: {e}", self.sheets[id as usize].0)),
            }
        }
        if self.load_finished.is_none() && self.load_started.is_some() && self.loading_done(renderer) {
            self.load_finished = Some(Instant::now());
        }
    }

    /// A file has changed (a mod's stands in its place, or no longer): the next one who asks gets the new one. The old picture stays for who has it.
    pub fn forget(&mut self, key: &str) {
        self.by_key.remove(key);
        self.dims.remove(key);
        self.dye_images.remove(key);
        self.misc_images.remove(key);
        let prefix = format!("{key}: ");
        self.failed.retain(|f| !f.starts_with(&prefix));
    }

    /// The dye image for `key` (`Images/Misc/noise`, `Images/Extra_156`; plan 69, 7g3 e), read from the content on the first
    /// call and held by the renderer as a dye image (not an atlas placement). `None` when there is no content or no such image.
    pub fn dye_image(&mut self, key: &str, renderer: &mut dyn Renderer) -> Option<DyeImageId> {
        if let Some(id) = self.dye_images.get(key) {
            return *id;
        }
        let loaded = self.root.as_ref().and_then(|root| {
            let file = root.read(key).map_err(|e| eprintln!("[client] dye image {key}: {e}")).ok()?;
            let t = Texture::from_xnb(&file).map_err(|e| eprintln!("[client] dye image {key}: {e}")).ok()?;
            renderer.add_dye_image(TextureData { width: t.width, height: t.height, pad: 0, rgba: t.rgba }).map_err(|e| eprintln!("[client] dye image {key}: {e}")).ok()
        });
        self.dye_images.insert(key.to_string(), loaded);
        loaded
    }

    /// A standalone image of the misc passes (`Images/Extra_192`; plan 69, 7g4 s4: the strips' `UseImage0..2`), read from the content on
    /// the first call and held by the renderer (not an atlas placement), with its size. `None` when there is no content or no such image.
    pub fn misc_image(&mut self, key: &str, renderer: &mut dyn Renderer) -> Option<(MiscImageId, (i32, i32))> {
        if let Some(id) = self.misc_images.get(key) {
            return *id;
        }
        let loaded = self.root.as_ref().and_then(|root| {
            let file = root.read(key).map_err(|e| eprintln!("[client] misc image {key}: {e}")).ok()?;
            let t = Texture::from_xnb(&file).map_err(|e| eprintln!("[client] misc image {key}: {e}")).ok()?;
            let size = (t.width as i32, t.height as i32);
            let id = renderer.add_misc_image(TextureData { width: t.width, height: t.height, pad: 0, rgba: t.rgba }).map_err(|e| eprintln!("[client] misc image {key}: {e}")).ok()?;
            Some((id, size))
        });
        self.misc_images.insert(key.to_string(), loaded);
        loaded
    }

    /// The texture for `key` once it is loaded and uploaded; the first call requests it from the asset thread.
    pub fn texture(&mut self, key: &str, renderer: &dyn Renderer) -> Option<TextureId> {
        if let Some(&i) = self.by_key.get(key) {
            return self.sheets[i].1.filter(|t| renderer.texture_ready(*t));
        }
        let thread = self.thread.as_ref()?;
        let id = self.sheets.len();
        thread.request(id as u64, key.to_string(), Kind::Texture);
        self.by_key.insert(key.to_string(), id);
        self.sheets.push((key.to_string(), None));
        None
    }

    /// How solid a background's or cloud's sheet is at a texel, 0 to 1; any other sheet is solid throughout.
    pub fn solidity(&self, texture: TextureId, x: f32, y: f32) -> f32 {
        let Some((row, all)) = self.solid.get(&texture) else { return 1.0 };
        let (x, y) = ((x.max(0.0) as usize / 4).min(row.saturating_sub(1)), y.max(0.0) as usize / 4);
        all.get(y * row + x).map_or(0.0, |a| f32::from(*a) / 255.0)
    }

    /// The size of a sheet [`Content::solidity`] knows, to four pixels.
    pub fn size_of_solid(&self, texture: TextureId) -> Option<(f32, f32)> {
        self.solid.get(&texture).map(|(row, all)| ((row * 4) as f32, (all.len() / row.max(&1) * 4) as f32))
    }

    /// The content root, for reads that must not wait for the asset thread (the CPU render targets of the map heads).
    pub fn asset_root(&self) -> Option<Arc<AssetRoot>> {
        self.root.clone()
    }

    /// The unpadded size of the sheet `key` once it is uploaded.
    pub fn texture_dims(&self, key: &str) -> Option<(u32, u32)> {
        self.dims.get(key).copied()
    }

    /// An install (or the port's own copy) was found; without one nothing can be requested.
    pub fn installed(&self) -> bool {
        self.root.is_some()
    }

    /// The content has the file for `key` (`.xnb` added by the resolver), without reading it.
    pub fn has_file(&self, key: &str) -> bool {
        self.root.as_ref().is_some_and(|r| r.resolve(key).is_ok())
    }

    /// The request for `key` failed (a missing file or a bad decode); the report keeps the reason.
    pub fn failed_key(&self, key: &str) -> bool {
        let prefix = format!("{key}: ");
        self.failed.iter().any(|f| f.starts_with(&prefix))
    }

    /// Every requested sheet has arrived and is uploaded (or failed).
    pub fn loading_done(&self, renderer: &dyn Renderer) -> bool {
        self.arrived == self.sheets.len() && self.sheets.iter().all(|(_, t)| t.is_none_or(|t| renderer.texture_ready(t)))
    }

    pub fn progress(&self, renderer: &dyn Renderer) -> (usize, usize) {
        let ready = self.sheets.iter().filter(|(_, t)| t.is_some_and(|t| renderer.texture_ready(t))).count();
        (ready, self.sheets.len())
    }

    /// The ready sheets as a contact sheet: each scaled to fit a `cell` square, laid out in rows from `top`.
    pub fn draw_sheets(&self, renderer: &dyn Renderer, size: (u32, u32), top: f32, cell: f32, out: &mut Vec<Sprite>, sizes: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        let cols = ((size.0 as f32 / cell).floor() as usize).max(1);
        let mut i = 0;
        for tex in self.sheets.iter().filter_map(|(_, t)| *t) {
            if !renderer.texture_ready(tex) {
                continue;
            }
            let Some((w, h)) = sizes(tex) else { continue };
            let scale = (cell - 4.0) / w.max(h) as f32;
            let (x, y) = ((i % cols) as f32 * cell + 2.0, top + (i / cols) as f32 * cell + 2.0);
            if y > size.1 as f32 {
                break;
            }
            out.push(Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: tex, src: [0.0, 0.0, w as f32, h as f32], dst: [x, y, w as f32 * scale, h as f32 * scale], color: [1.0; 4], shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point });
            i += 1;
        }
    }

    /// The atlas texture of page `page` of the font at `index`, uploaded (extruded, as the atlas does) the first time it is
    /// asked for (plan 72, 10a.5: the production UI bridge gives its font pages to the batch). `None` when the font is not
    /// loaded or the upload fails.
    pub fn font_page(&mut self, index: usize, page: u32, renderer: &mut dyn Renderer) -> Option<TextureId> {
        Self::upload_font_page(&mut self.font_pages, &mut self.fonts, index, page, renderer)
    }

    fn upload_font_page(pages: &mut HashMap<(usize, u32), TextureId>, fonts: &mut [FontSlot], index: usize, page: u32, renderer: &mut dyn Renderer) -> Option<TextureId> {
        if let Some(t) = pages.get(&(index, page)) {
            return Some(*t);
        }
        let font = fonts.get_mut(index)?.font.as_mut()?.as_mut()?;
        let texture = font.pages.get_mut(page as usize)?;
        let padded = atlas::extrude(texture, atlas::PAD);
        let data = TextureData { width: padded.width, height: padded.height, pad: atlas::PAD, rgba: padded.rgba };
        let t = renderer.add_texture(data).ok()?;
        pages.insert((index, page), t);
        // The card has it now: nobody asks for the pixels again (800 MB for the letters of all languages).
        texture.rgba = Vec::new();
        Some(t)
    }

    /// Text in the game's font with a dark border, as vanilla's `Utils.DrawBorderString` draws it (the four
    /// diagonal-free offsets, then the text). Font pages are added to the atlas the first time a glyph uses them.
    pub fn draw_text(&mut self, renderer: &mut dyn Renderer, text: &str, x: f32, y: f32, color: [f32; 4], out: &mut Vec<Sprite>) {
        let Some(font) = self.fonts.first().and_then(|f| f.font.as_ref()).and_then(|f| f.as_ref()) else { return };
        font.layout(text, &mut self.glyphs);
        let border = [0.0, 0.0, 0.0, color[3]];
        for (dx, dy, c) in [(-2.0, 0.0, border), (2.0, 0.0, border), (0.0, -2.0, border), (0.0, 2.0, border), (0.0, 0.0, color)] {
            for g in &self.glyphs {
                let Some(tex) = Self::upload_font_page(&mut self.font_pages, &mut self.fonts, 0, g.page, renderer) else { continue };
                let [sx, sy, sw, sh] = g.src.map(|v| v as f32);
                out.push(Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: tex, src: [sx, sy, sw, sh], dst: [x + g.x + dx, y + g.y + dy, sw, sh], color: trs_render::premultiply(c), shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point });
            }
        }
    }

    pub fn report(&self) -> String {
        let took = match (self.load_started, self.load_finished) {
            (Some(a), Some(b)) => format!("{:.2} s", (b - a).as_secs_f64()),
            (Some(_), None) => "not finished".into(),
            _ => "nothing requested".into(),
        };
        let mut s = format!(
            "sheets {}/{} arrived, {} failed, loaded in {took}, decode time on the asset thread {:.2} s, font pages {}",
            self.arrived,
            self.sheets.len(),
            self.failed.len(),
            self.decode_time.as_secs_f64(),
            self.font_pages.len()
        );
        for f in self.failed.iter().take(5) {
            s.push_str(&format!("\n[client]   failed: {f}"));
        }
        s
    }
}
