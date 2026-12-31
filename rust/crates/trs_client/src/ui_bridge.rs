//! Plan 72, 10a.5 (part 1, the asset bridge): the production `Assets` and `TextFonts` of `trs_ui`, built from the loaded content,
//! and the remap of the batch's sprites from the UI's own texture ids to the renderer's.
//!
//! - **Sizes** come from the loaded textures (`Content::texture_dims`), never from the fixture sizes of the tests.
//! - **Static sheets** (`ui_sheets::UI_SHEETS`, the literal names of `trs_ui`): the layers wait for them. Until every one of them is
//!   loaded or has failed, [`UiBridge::ready`] is false and the caller draws no layer. A name that failed (no file) is left out
//!   and its draws are skipped.
//! - **Dynamic sheets** (`Item_{n}`, `Buff_{n}`, ...): a name that a draw asks for and the set does not have gives
//!   [`trs_ui::draw::MISSING_TEXTURE`] (soft, see `Assets::production`); the name is requested from the content and added with its
//!   real size on a later frame. Until then that draw is skipped. The user decides whether to preload these (see plan 72).
//! - **Fonts**: the five `FontAssets` fonts (`FONT_BY_ID`, in `FontId` order) and their pages. A font page is named `Font:<key>:<page>`
//!   and uploaded through `Content::font_page` when first used.
//! - **Remap**: `UiBatch::take` gives sprites with the set's own ids; [`UiBridge::finish`] maps each id to the renderer's texture
//!   once that texture is ready and drops the sprites of a missing one.
//!
//! The client's text strings come from `trs_lang` in each layer's wiring sub-step, not here.

use std::collections::BTreeSet;
use std::rc::Rc;

use trs_render::ui::UiBatch;
use trs_render::{Renderer, Sprite, TextureId};
use trs_ui::draw::{Assets, Tex, MISSING_TEXTURE};
use trs_ui::textdraw::{FontEntry, FontId, TextFonts};

use crate::content::Content;
use crate::ui_sheets::{static_sheet_keys, BRIDGE_EXTRA_SHEETS, NOT_VANILLA_LITERALS, UI_SHEETS};

/// The glyph sheet of the text widgets (`TextureAssets.TextGlyph[0]`).
pub const GLYPH_KEY: &str = "Images/UI/Glyphs_0";

/// The five sprite fonts in `FontId` order (`FontAssets`), with their content keys.
pub const FONT_BY_ID: [(&str, FontId); 5] = [
    ("Fonts/Item_Stack", FontId::ItemStack),
    ("Fonts/Mouse_Text", FontId::MouseText),
    ("Fonts/Death_Text", FontId::DeathText),
    ("Fonts/Combat_Text", FontId::CombatText0),
    ("Fonts/Combat_Crit", FontId::CombatText1),
];

/// The name of a font page in the set (`Font:<key>:<page>`).
pub fn font_page_name(key: &str, page: usize) -> String {
    format!("Font:{key}:{page}")
}

const FONT_PAGES_A_FRAME: u32 = 4;
/// Without a splash the menu opens with the pages of [`first_letter`] and the rest follow behind it, this many a frame: about half of what
/// the renderer uploads in a frame, so the menu's own pictures do not wait.
const FONT_PAGES_BEHIND: u32 = 2;

/// Latin, Greek, Cyrillic and the general punctuation. Most of the 797 pages hold Chinese, Japanese and Korean.
fn first_letter(c: char) -> bool {
    matches!(c as u32, 0..=0x52f | 0x2000..=0x206f)
}

/// The font key and page of a font page name, `None` for any other name.
pub fn parse_font_page(name: &str) -> Option<(&str, usize)> {
    let rest = name.strip_prefix("Font:")?;
    let (key, page) = rest.rsplit_once(':')?;
    Some((key, page.parse().ok()?))
}

/// The state of a static sheet while the bridge waits for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    /// Requested or still uploading.
    Pending,
    /// Loaded and uploaded, with its unpadded size.
    Ready([u32; 2]),
    /// No file or a bad decode (the content keeps the reason).
    Failed,
}

/// The bridge's counts, for the exit report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeReport {
    pub static_total: usize,
    pub static_ready: usize,
    pub static_failed: usize,
    pub fonts_ready: bool,
    pub dynamic_ready: usize,
    pub dynamic_failed: usize,
    pub dynamic_pending: usize,
}

pub struct UiBridge {
    assets: Assets,
    /// The static sheets' states, in `UI_SHEETS` order (empty until the first `begin_frame`).
    statics: Vec<Sheet>,
    /// The static sheets are all settled and the assets are added.
    statics_done: bool,
    /// The fonts, once built (`None` until every font is loaded, and forever when one failed).
    fonts: Option<Rc<TextFonts>>,
    fonts_failed: bool,
    /// The content's font index of each `FONT_BY_ID` entry, once requested.
    font_index: Option<[usize; 5]>,
    /// The renderer's texture of each of the set's ids, once it is ready (by the id's index).
    resolved: Vec<Option<TextureId>>,
    /// Dynamic names: asked for and not yet in the set.
    dynamic_pending: BTreeSet<String>,
    dynamic_failed: BTreeSet<String>,
    dynamic_ready: usize,
    /// Names already announced once on stderr.
    warned: BTreeSet<String>,
    /// The font pages that this frame may still prepare: under the splash a few, all of them at once hold a frame up.
    pages_left: u32,
    /// No splash: the pages of the first letters come first, the others behind the menu.
    behind: bool,
    /// The set's ids of the font pages that can come later.
    later: BTreeSet<usize>,
}

impl Default for UiBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl UiBridge {
    pub fn new() -> Self {
        Self {
            assets: Assets::production(),
            statics: Vec::new(),
            statics_done: false,
            fonts: None,
            fonts_failed: false,
            font_index: None,
            resolved: Vec::new(),
            dynamic_pending: BTreeSet::new(),
            dynamic_failed: BTreeSet::new(),
            dynamic_ready: 0,
            warned: BTreeSet::new(),
            pages_left: 0,
            behind: false,
            later: BTreeSet::new(),
        }
    }

    /// Under the splash: the same work as a drawn frame, so that the first page comes up at once. True when nothing is left.
    /// `splash` false: the menu opens as soon as the first letters are there, the other pages follow in [`UiBridge::finish`].
    pub fn warm(&mut self, splash: bool, content: &mut Content, renderer: &mut dyn Renderer) -> bool {
        self.begin_frame(content, renderer);
        self.behind = !splash;
        self.pages_left = FONT_PAGES_A_FRAME;
        self.resolve(content, renderer);
        self.fonts_failed || self.ready() && self.resolved.iter().enumerate().all(|(id, t)| self.behind && self.later.contains(&id) || t.is_some_and(|t| renderer.texture_ready(t)))
    }

    /// The layers can draw: the static sheets are settled and the fonts are built.
    pub fn ready(&self) -> bool {
        self.statics_done && self.fonts.is_some()
    }

    /// The set (for the widgets' `Assets` argument).
    pub fn assets(&self) -> &Assets {
        &self.assets
    }

    /// Adds a texture the client made itself (plan 72, 10a.9 item 1: the map's pieces) under `name`, already on the renderer as
    /// `id`. The set's id maps to `id` at once (the bridge's `resolve` keeps a mapping it has). A name already in the set keeps
    /// its texture (the caller makes names unique).
    pub fn register_external(&mut self, name: &str, size: [u32; 2], id: TextureId) -> Tex {
        let tex = self.assets.add(name, size[0], size[1]);
        let idx = tex.id.0 as usize;
        if self.resolved.len() <= idx {
            self.resolved.resize(idx + 1, None);
        }
        if self.resolved[idx].is_none() {
            self.resolved[idx] = Some(id);
        }
        tex
    }

    /// See [`Content::forget`].
    pub fn forget(&mut self, key: &str) {
        self.assets.forget(key);
        self.dynamic_failed.remove(key);
    }

    /// The fonts (`None` until the bridge is ready).
    pub fn fonts(&self) -> Option<Rc<TextFonts>> {
        self.fonts.clone()
    }

    /// The start of a frame: requests and settles the static sheets, builds the fonts once they are loaded, and admits the
    /// dynamic names that a previous frame asked for and that have arrived.
    pub fn begin_frame(&mut self, content: &mut Content, renderer: &mut dyn Renderer) {
        if !self.statics_done {
            self.settle_statics(content, &*renderer);
        }
        if self.fonts.is_none() && !self.fonts_failed && self.statics_done {
            self.build_fonts(content);
        }
        if self.ready() {
            self.admit_dynamic(content, &*renderer);
        }
    }

    fn settle_statics(&mut self, content: &mut Content, renderer: &dyn Renderer) {
        if self.statics.is_empty() {
            self.statics = vec![Sheet::Pending; UI_SHEETS.len() + BRIDGE_EXTRA_SHEETS.len()];
        }
        for (i, key) in static_sheet_keys().enumerate() {
            if self.statics[i] != Sheet::Pending {
                continue;
            }
            if content.failed_key(key) {
                self.statics[i] = Sheet::Failed;
                self.announce(key, "no file or a bad decode: its draws are skipped");
                continue;
            }
            if content.texture(key, renderer).is_some() {
                if let Some((w, h)) = content.texture_dims(key) {
                    self.assets.add(key, w, h);
                    self.statics[i] = Sheet::Ready([w, h]);
                }
            }
        }
        self.statics_done = self.statics.iter().all(|s| *s != Sheet::Pending);
    }

    /// Builds the five fonts and their page names once every font has loaded (or one has failed).
    fn build_fonts(&mut self, content: &mut Content) {
        let index = match self.font_index {
            Some(i) => i,
            None => {
                let mut idx = [0usize; 5];
                for (k, (key, _)) in FONT_BY_ID.iter().enumerate() {
                    idx[k] = content.request_font(key);
                }
                self.font_index = Some(idx);
                idx
            }
        };
        if !content.fonts_done() {
            return;
        }
        let mut entries = Vec::with_capacity(5);
        for (k, (key, _)) in FONT_BY_ID.iter().enumerate() {
            let Some(font) = content.font(index[k]) else {
                self.fonts_failed = true;
                self.announce(key, "the font did not load: the text of the UI is not drawn");
                return;
            };
            let mut pages = Vec::with_capacity(font.pages.len());
            let first: BTreeSet<u32> = font.glyphs.iter().filter(|(c, _)| first_letter(**c)).map(|(_, g)| g.page).collect();
            for (p, page) in font.pages.iter().enumerate() {
                let tex = self.assets.add(&font_page_name(key, p), page.width, page.height);
                if !first.contains(&(p as u32)) {
                    self.later.insert(tex.id.0 as usize);
                }
                pages.push((tex.id, [page.width, page.height]));
            }
            // Without the pictures of the letters: `pages` names them, the text code measures by the glyphs.
            entries.push(FontEntry { font: trs_assets::font::Font { pages: Vec::new(), glyphs: font.glyphs.clone(), ..*font }, pages });
        }
        let glyph = self.assets.find(GLYPH_KEY).unwrap_or(Tex { id: MISSING_TEXTURE, size: [0, 0] });
        // The English culture: the text does not break between most glyphs (`Language.ActiveCulture`, the 8b5 rule).
        let fonts = TextFonts::new(entries, glyph, false);
        // The screens of the title menu build their texts from the set itself.
        self.assets.set_fonts(fonts.clone());
        self.fonts = Some(fonts);
    }

    /// Asks for each dynamic name the last frame missed, and admits the ones that have arrived with their real size.
    fn admit_dynamic(&mut self, content: &mut Content, renderer: &dyn Renderer) {
        for name in self.assets.take_missing() {
            if self.dynamic_failed.contains(&name) || self.assets.find(&name).is_some() {
                continue;
            }
            self.dynamic_pending.insert(name);
        }
        let pending: Vec<String> = self.dynamic_pending.iter().cloned().collect();
        for name in pending {
            if content.failed_key(&name) {
                self.dynamic_pending.remove(&name);
                self.dynamic_failed.insert(name.clone());
                self.announce(&name, "no file or a bad decode: its draws are skipped");
                continue;
            }
            if content.texture(&name, renderer).is_some() {
                if let Some((w, h)) = content.texture_dims(&name) {
                    self.assets.add(&name, w, h);
                    self.dynamic_pending.remove(&name);
                    self.dynamic_ready += 1;
                }
            }
        }
    }

    /// The end of a frame: maps the set's ids to the renderer's textures (once ready), takes the batch's sprites and remaps them.
    /// A sprite whose texture is missing or not ready is dropped (its draw shows nothing).
    pub fn finish(&mut self, batch: &mut UiBatch, content: &mut Content, renderer: &mut dyn Renderer) -> Vec<Sprite> {
        self.pages_left = if self.behind { FONT_PAGES_BEHIND } else { u32::MAX };
        self.resolve(content, renderer);
        let (mut sprites, _calls) = batch.take();
        self.remap(&mut sprites);
        sprites
    }

    /// The renderer's texture of each id of the set that is ready (pages included).
    fn resolve(&mut self, content: &mut Content, renderer: &mut dyn Renderer) {
        let count = self.assets.len();
        if self.resolved.len() < count {
            self.resolved.resize(count, None);
        }
        // The later pages only once all the others are there.
        let hold = self.behind && self.resolved.iter().enumerate().any(|(id, t)| t.is_none() && !self.later.contains(&id));
        for id in 0..count {
            if self.resolved[id].is_some() || hold && self.later.contains(&id) {
                continue;
            }
            let Some(name) = self.assets.find_name(TextureId(id as u32)).map(str::to_string) else { continue };
            let tex = match parse_font_page(&name) {
                Some((key, page)) => {
                    let Some(index) = self.font_index.and_then(|idx| FONT_BY_ID.iter().position(|(k, _)| *k == key).map(|k| idx[k])) else { continue };
                    if self.pages_left == 0 {
                        continue;
                    }
                    self.pages_left -= 1;
                    content.font_page(index, page as u32, renderer)
                }
                None => content.texture(&name, &*renderer),
            };
            self.resolved[id] = tex;
        }
    }

    /// Maps each sprite's id to the renderer's texture. A sprite of an id with no texture is dropped.
    pub fn remap(&self, sprites: &mut Vec<Sprite>) {
        sprites.retain_mut(|s| {
            if let Some(t) = trs_ui::draw::renderer_texture(s.texture) {
                s.texture = t;
                return true;
            }
            let Some(Some(t)) = self.resolved.get(s.texture.0 as usize) else { return false };
            if s.texture == MISSING_TEXTURE {
                return false;
            }
            s.texture = *t;
            true
        });
    }

    /// The counts for the exit report.
    pub fn report(&self) -> BridgeReport {
        let static_ready = self.statics.iter().filter(|s| matches!(s, Sheet::Ready(_))).count();
        BridgeReport {
            static_total: UI_SHEETS.len() + BRIDGE_EXTRA_SHEETS.len(),
            static_ready,
            static_failed: self.statics.iter().filter(|s| **s == Sheet::Failed).count(),
            fonts_ready: self.fonts.is_some(),
            dynamic_ready: self.dynamic_ready,
            dynamic_failed: self.dynamic_failed.len(),
            dynamic_pending: self.dynamic_pending.len(),
        }
    }

    /// One stderr line per name, the first time it fails.
    fn announce(&mut self, name: &str, why: &str) {
        if self.warned.insert(name.to_string()) {
            eprintln!("[client] UI {name}: {why}");
        }
    }
}

/// The static sheets' sizes as the set holds them (test and report helper): `None` for a name not in the set.
pub fn sheet_size(assets: &Assets, key: &str) -> Option<[u32; 2]> {
    assets.find(key).map(|t| t.size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_page_names_round_trip() {
        let n = font_page_name("Fonts/Mouse_Text", 3);
        assert_eq!(n, "Font:Fonts/Mouse_Text:3");
        assert_eq!(parse_font_page(&n), Some(("Fonts/Mouse_Text", 3)));
        assert_eq!(parse_font_page("Images/UI/Glyphs_0"), None);
        assert_eq!(parse_font_page("Font:Fonts/X:notanumber"), None);
    }

    #[test]
    fn fonts_are_in_font_id_order() {
        for (k, (_, id)) in FONT_BY_ID.iter().enumerate() {
            assert_eq!(*id as usize, k);
        }
    }

    #[test]
    fn the_static_list_is_the_literal_list_of_trs_ui() {
        // Every `"Images/..."` literal of trs_ui's source is in the list, and the list has no other names.
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../trs_ui/src");
        let mut found = BTreeSet::new();
        for entry in std::fs::read_dir(&src).expect("trs_ui/src") {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let mut rest = text.as_str();
            while let Some(at) = rest.find("\"Images/") {
                rest = &rest[at + 1..];
                let end = rest.find('"').unwrap();
                let name = &rest[..end];
                if name.chars().all(|c| c.is_ascii_alphanumeric() || "_/.-".contains(c)) {
                    found.insert(name.to_string());
                }
            }
        }
        for n in NOT_VANILLA_LITERALS {
            found.remove(n);
        }
        let list: BTreeSet<String> = UI_SHEETS.iter().map(|s| s.to_string()).collect();
        assert_eq!(list.len(), UI_SHEETS.len(), "no duplicate names");
        let missing: Vec<&String> = found.difference(&list).collect();
        let extra: Vec<&String> = list.difference(&found).collect();
        assert!(missing.is_empty() && extra.is_empty(), "missing {missing:?}, extra {extra:?}");
    }

    #[test]
    fn a_missing_name_is_soft_and_recorded_once() {
        let mut a = Assets::production();
        a.add("Images/UI/PanelBorder", 28, 28);
        let t = a.get("Images/Nope");
        assert_eq!(t.id, MISSING_TEXTURE);
        assert_eq!(t.size, [0, 0]);
        a.get("Images/Nope");
        assert_eq!(a.take_missing(), vec!["Images/Nope".to_string()]);
        assert!(a.take_missing().is_empty(), "the call clears the names");
        assert_eq!(a.get("Images/UI/PanelBorder").size, [28, 28]);
    }

    #[test]
    #[should_panic(expected = "UI texture not loaded")]
    fn a_fixture_set_still_panics_on_a_missing_name() {
        let a = Assets::new();
        a.get("Images/Nope");
    }

    #[test]
    fn remap_uses_the_renderer_ids_and_drops_missing_ones() {
        let mut a = Assets::production();
        let ready = a.add("Images/UI/PanelBorder", 28, 28);
        let mut b = UiBridge::new();
        b.assets = a;
        b.resolved = vec![Some(TextureId(77)), None];
        let mut sprites = vec![
            Sprite::solid(0.0, 0.0, 1.0, 1.0, [1.0; 4]),
            Sprite::solid(0.0, 0.0, 1.0, 1.0, [1.0; 4]),
            Sprite::solid(0.0, 0.0, 1.0, 1.0, [1.0; 4]),
        ];
        sprites[0].texture = ready.id;
        sprites[1].texture = TextureId(1);
        sprites[2].texture = MISSING_TEXTURE;
        sprites.push(Sprite { texture: trs_ui::draw::from_renderer(TextureId(1)), ..sprites[0] });
        b.remap(&mut sprites);
        let left: Vec<TextureId> = sprites.iter().map(|s| s.texture).collect();
        assert_eq!(left, [TextureId(77), TextureId(1)], "the unresolved and the missing sprites are dropped, the renderer's own stay");
    }

    #[test]
    fn a_fresh_bridge_is_not_ready_and_reports_nothing_loaded() {
        let b = UiBridge::new();
        assert!(!b.ready());
        let r = b.report();
        assert_eq!(r.static_ready, 0);
        assert!(!r.fonts_ready);
        assert_eq!(r.static_total, UI_SHEETS.len() + BRIDGE_EXTRA_SHEETS.len());
    }

    #[test]
    fn sizes_come_from_the_set_and_not_the_fixture_list() {
        // The bridge adds what the content reports (dims); a fixture size is not used by the bridge.
        let mut a = Assets::production();
        a.add("Images/UI/Achievements", 1054, 1186);
        assert_eq!(sheet_size(&a, "Images/UI/Achievements"), Some([1054, 1186]));
        assert_eq!(sheet_size(&a, "Images/UI/Missing"), None);
    }
}
