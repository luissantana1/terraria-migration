//! The client's side of the assets (plans/66-assets.md): requests to the asset thread, results into the renderer's
//! atlas, the font and its pages on demand, and the loading report.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use trs_assets::stream::{AssetThread, Kind, Loaded};
use trs_assets::{atlas, AssetRoot, Font, Placed, Texture};
use trs_render::{DyeImageId, MiscImageId, Renderer, Sprite, TextureData, TextureId};

const FONT_ID: u64 = u64::MAX;

pub struct Content {
    thread: Option<AssetThread>,
    root: Option<Arc<AssetRoot>>,
    font: Option<Font>,
    font_pages: HashMap<u32, TextureId>,
    /// Requested sheets by request id: key, then the texture once it arrives.
    sheets: Vec<(String, Option<TextureId>)>,
    /// Sheet index by key, for requests on demand ([`Content::texture`]).
    by_key: HashMap<String, usize>,
    arrived: usize,
    failed: Vec<String>,
    decode_time: Duration,
    pub load_started: Option<Instant>,
    pub load_finished: Option<Instant>,
    glyphs: Vec<Placed>,
    /// The dye images by asset key (plan 69, 7g3 e), loaded once: `None` when the content has no such image.
    dye_images: HashMap<String, Option<DyeImageId>>,
    misc_images: HashMap<String, Option<(MiscImageId, (i32, i32))>>,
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
        if let Some(t) = &thread {
            t.request(FONT_ID, "Fonts/Mouse_Text", Kind::Font);
        }
        Self {
            thread,
            root,
            font: None,
            font_pages: HashMap::new(),
            sheets: Vec::new(),
            by_key: HashMap::new(),
            arrived: 0,
            failed: Vec::new(),
            decode_time: Duration::ZERO,
            load_started: None,
            load_finished: None,
            glyphs: Vec::new(),
            dye_images: HashMap::new(),
            misc_images: HashMap::new(),
        }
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
                Ok(Loaded::Font(f)) if r.id == FONT_ID => {
                    eprintln!("[client] font {}: {} glyphs, {} pages, {:?}", r.key, f.glyphs.len(), f.pages.len(), r.took);
                    self.font = Some(*f);
                }
                Ok(Loaded::Texture(t)) => batch.push((r.id, t)),
                Ok(_) => {}
                Err(e) => {
                    if r.id != FONT_ID {
                        self.arrived += 1;
                    }
                    self.failed.push(format!("{}: {e}", r.key));
                }
            }
        }
        batch.sort_by_key(|(_, t)| std::cmp::Reverse(t.height));
        for (id, t) in batch {
            self.arrived += 1;
            let data = TextureData { width: t.width, height: t.height, pad: atlas::PAD, rgba: t.rgba };
            match renderer.add_texture(data) {
                Ok(tex) => self.sheets[id as usize].1 = Some(tex),
                Err(e) => self.failed.push(format!("{}: {e}", self.sheets[id as usize].0)),
            }
        }
        if self.load_finished.is_none() && self.load_started.is_some() && self.loading_done(renderer) {
            self.load_finished = Some(Instant::now());
        }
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

    /// Text in the game's font with a dark border, as vanilla's `Utils.DrawBorderString` draws it (the four
    /// diagonal-free offsets, then the text). Font pages are added to the atlas the first time a glyph uses them.
    pub fn draw_text(&mut self, renderer: &mut dyn Renderer, text: &str, x: f32, y: f32, color: [f32; 4], out: &mut Vec<Sprite>) {
        let Some(font) = &self.font else { return };
        font.layout(text, &mut self.glyphs);
        let border = [0.0, 0.0, 0.0, color[3]];
        for (dx, dy, c) in [(-2.0, 0.0, border), (2.0, 0.0, border), (0.0, -2.0, border), (0.0, 2.0, border), (0.0, 0.0, color)] {
            for g in &self.glyphs {
                let tex = match self.font_pages.get(&g.page) {
                    Some(t) => *t,
                    None => {
                        let page = &font.pages[g.page as usize];
                        let padded = atlas::extrude(page, atlas::PAD);
                        let data = TextureData { width: padded.width, height: padded.height, pad: atlas::PAD, rgba: padded.rgba };
                        match renderer.add_texture(data) {
                            Ok(t) => {
                                self.font_pages.insert(g.page, t);
                                t
                            }
                            Err(_) => continue,
                        }
                    }
                };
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
