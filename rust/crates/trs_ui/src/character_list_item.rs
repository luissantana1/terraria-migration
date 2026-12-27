//! `UICharacterListItem` (GameContent/UI/Elements/UICharacterListItem.cs, plan 70, 8g2b): one saved character in the select list.
//! A 96-high panel with the preview (`UICharacter`), the play, favourite, rename and delete buttons, the hover label, the
//! delete label, and its draw: the name (grey with the load status when the file did not load), the divider, the life and
//! mana panel, the difficulty panel and the play time panel.
//!
//! Caller inputs (decision 128: the host reads the `.plr` files and sends the list): [`PlayerIn`] (one saved file:
//! `id` is the file path as an opaque key, the name, the file name for the tie-break, the favourite flag, last played, the
//! difficulty, the play time, the stats, the load status and the body size) and the localized texts ([`ItemTexts`], keyed by the
//! vanilla language keys) and the difficulty colours ([`DifficultyColors`]).
//!
//! The cloud button is NOT built: vanilla adds it only when `SocialAPI.Cloud` is set (Steam cloud, not ported in 1.0, decision
//! 15b), but the cloud's 24 pixels stay as a gap (user decision 2026-12-16): the rename button sits at 76 and the label at 104,
//! exactly where vanilla puts them with the button present. Out events are the screen's (`character_select.rs`); the item only shows the state.

use std::rc::Rc;

use trs_render::ui::{UiBatch, UiError};

use crate::character_preview::{self, BodyIn, CharacterPreview};
use crate::draw::{color_mul, Assets, Tex};
use crate::style::StyleDimension as SD;
use crate::text;
use crate::textdraw::{TextFonts, TextInput};
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Panel, Widget};

/// The load status of a saved file: `StatusID.Ok`, or the name of the failed status (`StatusID.Search.GetName`, resolved by the
/// caller).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum LoadStatus {
    #[default]
    Ok,
    Failed(String),
}

/// One saved character (`PlayerFileData` as the UI reads it). Every value is the host's, read from the file.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerIn {
    /// The file's path, an opaque key the out events carry back (decision 128).
    pub id: String,
    /// `Name`.
    pub name: String,
    /// `GetFileName()`, the tie-break of the sort.
    pub file_name: String,
    /// `IsFavorite`.
    pub is_favorite: bool,
    /// `LastPlayed` as .NET ticks (100 ns); larger is more recent.
    pub last_played: i64,
    /// `Player.difficulty`: 0 softcore, 1 mediumcore, 2 hardcore, 3 creative.
    pub difficulty: u8,
    /// `GetPlayTime()` in whole seconds.
    pub play_time_secs: i64,
    /// `Player.statLifeMax` and `statManaMax`.
    pub life_max: i32,
    pub mana_max: i32,
    /// `Player.loadStatus`.
    pub load_status: LoadStatus,
    /// The body the preview draws (`Player.width`, `height`, the pet slot).
    pub body: BodyIn,
}

/// The localized texts of the list item and the list (vanilla's `Language.GetTextValue` keys; a caller value).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemTexts {
    /// `UI.Play`.
    pub play: String,
    /// `UI.Favorite` and `UI.Unfavorite`.
    pub favorite: String,
    pub unfavorite: String,
    /// `UI.Rename`.
    pub rename: String,
    /// `UI.Delete` and `UI.CannotDeleteFavorited`.
    pub delete: String,
    pub cannot_delete_favorited: String,
    /// `UI.Softcore`, `UI.Mediumcore`, `UI.Hardcore`, `UI.Creative`.
    pub softcore: String,
    pub mediumcore: String,
    pub hardcore: String,
    pub creative: String,
    /// The suffixes of `GameUI.PlayerLifeMax` and `GameUI.PlayerManaMax` (the stat's number comes first).
    pub life_max_suffix: String,
    pub mana_max_suffix: String,
}

/// The difficulty colours (`Main.mcColor`, `hcColor`, `creativeModeColor`), as the caller resolves them: `mcColor` is
/// `Color(1f, 0.6f, 0f)`, `hcColor` is `Color(1f, 0.15f, 0.1f)`, `creativeModeColor` is `Color.Lerp(HotPink, White, 0.1f)`
/// (Main.cs 978-982; the byte conversion is the caller's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DifficultyColors {
    pub medium: [u8; 4],
    pub hard: [u8; 4],
    pub creative: [u8; 4],
}

pub const WHITE: [u8; 4] = [255, 255, 255, 255];
/// `Color.Gray`.
pub const GRAY: [u8; 4] = [128, 128, 128, 255];
/// `new Color(89, 116, 213)`: the item's border.
pub const ITEM_BORDER: [u8; 4] = [89, 116, 213, 255];
/// `new Color(73, 94, 171)`: the item's hover background.
pub const ITEM_HOVER: [u8; 4] = [73, 94, 171, 255];
/// `new Color(63, 82, 151)`: the item's background (dimmed by `* 0.7f` in the constructor and on mouse out).
pub const ITEM_BASE: [u8; 4] = [63, 82, 151, 255];
/// The item's height (`Height.Set(96)`) and padding (`SetPadding(6)`).
pub const ITEM_HEIGHT: f32 = 96.0;
pub const ITEM_PADDING: f32 = 6.0;

/// `GetTextValue`-free difficulty text and colour (`DrawSelf`'s switch): an unknown value gives an empty text, white.
pub fn difficulty_label(texts: &ItemTexts, colors: &DifficultyColors, difficulty: u8) -> (String, [u8; 4]) {
    match difficulty {
        0 => (texts.softcore.clone(), WHITE),
        1 => (texts.mediumcore.clone(), colors.medium),
        2 => (texts.hardcore.clone(), colors.hard),
        3 => (texts.creative.clone(), colors.creative),
        _ => (String::new(), WHITE),
    }
}

/// The play time as vanilla shows it: `(Days * 24 + Hours)` with a leading zero below 10, then `:mm:ss`.
pub fn play_time_text(secs: i64) -> String {
    let hours = secs / 3600;
    let minutes = (secs / 60) % 60;
    let seconds = secs % 60;
    format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
}

/// The item's draw state and its nodes (the screen reads the nodes for the clicks, the labels and the favourite).
#[derive(Clone, Debug)]
pub struct CharListItem {
    pub panel: Panel,
    pub fonts: Rc<TextFonts>,
    /// `_orderInList`: the `CompareTo` key (the list order of the sort).
    pub order: i32,
    /// The saved file's id and its load status (the play gate).
    pub id: String,
    pub load_ok: bool,
    /// The favourite flag as shown (`_data.IsFavorite`; the screen toggles it on the click).
    pub is_favorite: bool,
    pub preview: NodeId,
    pub play: NodeId,
    pub favorite: NodeId,
    pub rename: NodeId,
    pub delete: NodeId,
    /// `_buttonLabel` and `_deleteButtonLabel` (UIText children).
    pub label: NodeId,
    pub delete_label: NodeId,
    pub name: String,
    pub name_color: [u8; 4],
    pub life_text: String,
    pub mana_text: String,
    pub difficulty_text: String,
    pub difficulty_color: [u8; 4],
    /// `Russian` is active (the difficulty panel is 180 wide, not 140).
    pub wide_difficulty: bool,
    pub play_time_text: String,
    pub divider: Tex,
    pub inner_panel: Tex,
    pub heart: Tex,
    pub mana: Tex,
}

/// The inner panel's three pieces (`DrawPanel`): the 8-pixel caps and the stretched middle.
pub(crate) fn draw_inner_panel(tex: Tex, batch: &mut UiBatch, x: f32, y: f32, width: f32) -> Result<(), UiError> {
    let h = tex.size[1] as i32;
    let (px, py) = (x as i32, y as i32);
    batch.draw_rect(tex.id, tex.size, Some([0, 0, 8, h]), [px, py, 8, h], WHITE)?;
    batch.draw_rect(tex.id, tex.size, Some([8, 0, 8, h]), [px + 8, py, width as i32 - 16, h], WHITE)?;
    batch.draw_rect(tex.id, tex.size, Some([16, 0, 8, h]), [px + width as i32 - 8, py, 8, h], WHITE)
}

impl CharListItem {
    /// `DrawSelf`: the base panel, then the name, the divider, the life and mana panel (200 wide), the difficulty panel (140, or
    /// 180 when `wide_difficulty`) and the play time panel (the rest of the row). Positions and the centring are vanilla's.
    pub fn draw_self(&self, id: NodeId, tree: &ElementTree, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let dims = tree.dimensions(id);
        self.panel.draw_self(dims, batch)?;
        let inner = tree.inner_dimensions(id);
        let pd = tree.dimensions(self.preview);
        let num = pd.x + pd.width;
        text::draw_border_small(&self.fonts, &self.name, [num + 6.0, pd.y - 2.0], self.name_color, 1.0, input, batch)?;
        // The divider: 8 pixels wide, stretched over the rest of the row.
        let w = dims.x + dims.width - num;
        let d = self.divider;
        batch.draw_rect(d.id, d.size, None, [num as i32, (inner.y + 21.0) as i32, (w / 8.0 * d.size[0] as f32) as i32, d.size[1] as i32], WHITE)?;
        // Life and mana, in a 200-wide panel.
        let mut v = [num + 6.0, inner.y + 29.0];
        let mut v2 = v;
        draw_inner_panel(self.inner_panel, batch, v2[0], v2[1], 200.0)?;
        batch.draw_rect(self.heart.id, self.heart.size, None, [(v2[0] + 5.0) as i32, (v2[1] + 2.0) as i32, self.heart.size[0] as i32, self.heart.size[1] as i32], WHITE)?;
        v2[0] += 10.0 + self.heart.size[0] as f32;
        text::draw_border_small(&self.fonts, &self.life_text, [v2[0], v2[1] + 3.0], WHITE, 1.0, input, batch)?;
        v2[0] += 65.0;
        batch.draw_rect(self.mana.id, self.mana.size, None, [(v2[0] + 5.0) as i32, (v2[1] + 2.0) as i32, self.mana.size[0] as i32, self.mana.size[1] as i32], WHITE)?;
        v2[0] += 10.0 + self.mana.size[0] as f32;
        text::draw_border_small(&self.fonts, &self.mana_text, [v2[0], v2[1] + 3.0], WHITE, 1.0, input, batch)?;
        // The difficulty panel, centred.
        v[0] += 200.0 + 5.0;
        let w3 = if self.wide_difficulty { 180.0 } else { 140.0 };
        draw_inner_panel(self.inner_panel, batch, v[0], v[1], w3)?;
        let tw = text::measure_small(&self.fonts, &self.difficulty_text, 1.0)[0];
        text::draw_border_small(&self.fonts, &self.difficulty_text, [v[0] + w3 * 0.5 - tw * 0.5, v[1] + 3.0], self.difficulty_color, 1.0, input, batch)?;
        // The play time panel: the rest of the row.
        v[0] += w3 + 5.0;
        let w4 = inner.x + inner.width - v[0];
        draw_inner_panel(self.inner_panel, batch, v[0], v[1], w4)?;
        let pt = text::measure_small(&self.fonts, &self.play_time_text, 1.0)[0];
        text::draw_border_small(&self.fonts, &self.play_time_text, [v[0] + w4 * 0.5 - pt * 0.5, v[1] + 3.0], WHITE, 1.0, input, batch)?;
        Ok(())
    }
}

fn image_button(tree: &mut ElementTree, assets: &Assets, texture: &str) -> NodeId {
    widgets::new_image_button(tree, assets, texture, None)
}

/// The favourite button's texture and visibility (`SetImage` and `SetVisibility(1, on ? 0.8 : 0.4)`).
pub fn set_favorite_look(tree: &mut ElementTree, assets: &Assets, button: NodeId, favorite: bool) {
    let tex = if favorite { "Images/UI/ButtonFavoriteActive" } else { "Images/UI/ButtonFavoriteInactive" };
    if let Widget::ImageButton(b) = &mut tree.get_mut(button).widget {
        b.texture = assets.get(tex);
        b.visibility_active = 1.0;
        b.visibility_inactive = if favorite { 0.8 } else { 0.4 };
    }
}

/// Builds one list item (`new UICharacterListItem(data, orderInList)`): its panel, the preview, the buttons and the two labels,
/// in vanilla's append order. The mouse handlers are the screen's: the listens bits are set here for the ones vanilla adds.
pub fn build_item(tree: &mut ElementTree, assets: &Assets, p: &PlayerIn, order: i32, texts: &ItemTexts, colors: &DifficultyColors, wide_difficulty: bool) -> NodeId {
    let fonts = assets.fonts();
    let mut panel = widgets::make_panel(assets, None);
    panel.border_color = color_mul(ITEM_BORDER, 0.7);
    let id = widgets::new_widget(tree, "UICharacterListItem", Widget::Plain);
    let is_fav = p.is_favorite;
    // The preview (`UICharacter(data.Player, animated: false, hasBackPanel: true, 1f, useAClone: true)`), 59 by 58 at left 4.
    let preview = widgets::new_widget(
        tree,
        "UICharacter",
        Widget::CharacterPreview(CharacterPreview { back: assets.get(character_preview::BACK_TEXTURE), has_back_panel: true, animated: false, character_scale: 1.0, id: p.id.clone(), body: p.body.clone(), figure: Vec::new() }),
    );
    widgets::set_size(tree, preview, 59.0, 58.0);
    tree.get_mut(preview).left = SD::new(4.0, 0.0);
    tree.get_mut(preview).listens |= crate::input::MouseKind::LeftDoubleClick.bit();

    let play = image_button(tree, assets, "Images/UI/ButtonPlay");
    place_bottom(tree, play, 4.0);
    let favorite = image_button(tree, assets, if is_fav { "Images/UI/ButtonFavoriteActive" } else { "Images/UI/ButtonFavoriteInactive" });
    place_bottom(tree, favorite, 28.0);
    if let Widget::ImageButton(b) = &mut tree.get_mut(favorite).widget {
        b.visibility_active = 1.0;
        b.visibility_inactive = if is_fav { 0.8 } else { 0.4 };
    }
    // No cloud button (`SocialAPI.Cloud` is null in 1.0), but its 24 px gap stays: the rename button is at 76 as in vanilla.
    let rename = image_button(tree, assets, "Images/UI/ButtonRename");
    place_bottom(tree, rename, 76.0);
    let delete = image_button(tree, assets, "Images/UI/ButtonDelete");
    {
        let e = tree.get_mut(delete);
        e.v_align = 1.0;
        e.h_align = 1.0;
    }
    let label = text::new_ui_text(tree, assets, "", 1.0, false);
    {
        let e = tree.get_mut(label);
        e.v_align = 1.0;
        e.left = SD::new(104.0, 0.0);
        e.top = SD::new(-3.0, 0.0);
    }
    let delete_label = text::new_ui_text(tree, assets, "", 1.0, false);
    {
        let e = tree.get_mut(delete_label);
        e.v_align = 1.0;
        e.h_align = 1.0;
        e.left = SD::new(-30.0, 0.0);
        e.top = SD::new(-3.0, 0.0);
    }

    let (difficulty_text, difficulty_color) = difficulty_label(texts, colors, p.difficulty);
    let (name, name_color) = match &p.load_status {
        LoadStatus::Ok => (p.name.clone(), WHITE),
        LoadStatus::Failed(status) => (format!("({}) {}", status, p.name), GRAY),
    };
    let item = CharListItem {
        panel,
        fonts,
        order,
        id: p.id.clone(),
        load_ok: p.load_status == LoadStatus::Ok,
        is_favorite: is_fav,
        preview,
        play,
        favorite,
        rename,
        delete,
        label,
        delete_label,
        name,
        name_color,
        life_text: format!("{}{}", p.life_max, texts.life_max_suffix),
        mana_text: format!("{}{}", p.mana_max, texts.mana_max_suffix),
        difficulty_text,
        difficulty_color,
        wide_difficulty,
        play_time_text: play_time_text(p.play_time_secs),
        divider: assets.get("Images/UI/Divider"),
        inner_panel: assets.get("Images/UI/InnerPanelBackground"),
        heart: assets.get("Images/Heart"),
        mana: assets.get("Images/Mana"),
    };
    tree.get_mut(id).widget = Widget::CharListItem(item);
    tree.set_padding(id, ITEM_PADDING);
    {
        let e = tree.get_mut(id);
        e.height = SD::new(ITEM_HEIGHT, 0.0);
        e.width = SD::new(0.0, 1.0);
    }
    for child in [preview, play, favorite, rename, delete, label, delete_label] {
        tree.append(id, child);
    }
    // The item's own handlers: a double click plays, and the hover colours (`MouseOver` and `MouseOut`).
    use crate::input::MouseKind;
    for k in [MouseKind::LeftDoubleClick, MouseKind::MouseOver, MouseKind::MouseOut] {
        tree.get_mut(id).listens |= k.bit();
    }
    for b in [play, favorite, rename] {
        tree.get_mut(b).listens |= MouseKind::LeftClick.bit() | MouseKind::MouseOver.bit() | MouseKind::MouseOut.bit();
    }
    if !is_fav {
        tree.get_mut(delete).listens |= MouseKind::LeftClick.bit();
    }
    tree.get_mut(delete).listens |= MouseKind::MouseOver.bit() | MouseKind::MouseOut.bit();
    id
}

/// `VAlign = 1` and `Left = left` (the bottom row of the item's buttons).
fn place_bottom(tree: &mut ElementTree, id: NodeId, left: f32) {
    let e = tree.get_mut(id);
    e.v_align = 1.0;
    e.left = SD::new(left, 0.0);
}

/// The item's favourite flag as shown, read by the screen.
pub fn is_favorite(tree: &ElementTree, id: NodeId) -> bool {
    matches!(&tree.get(id).widget, Widget::CharListItem(i) if i.is_favorite)
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::textdraw::FontEntry;
    use std::collections::HashMap;

    /// The textures of the character screens (sizes as the probe's table; the stat icons and the divider are fixtures).
    pub(crate) fn test_assets() -> Assets {
        let mut a = Assets::new();
        for (n, w, h) in [
            ("Images/UI/PanelBackground", 28, 28),
            ("Images/UI/PanelBorder", 28, 28),
            ("Images/UI/PlayerBackground", 59, 58),
            ("Images/UI/ButtonPlay", 22, 22),
            ("Images/UI/ButtonFavoriteActive", 22, 22),
            ("Images/UI/ButtonFavoriteInactive", 22, 22),
            ("Images/UI/ButtonRename", 22, 22),
            ("Images/UI/ButtonDelete", 22, 22),
            ("Images/UI/Scrollbar", 20, 16),
            ("Images/UI/ScrollbarInner", 20, 16),
            ("Images/UI/Divider", 8, 2),
            ("Images/UI/InnerPanelBackground", 24, 20),
            ("Images/Heart", 16, 16),
            ("Images/Mana", 16, 16),
            ("Images/UI/CharCreation/PanelGrayscale", 16, 16),
            ("Images/UI/CharCreation/CategoryPanelBorder", 16, 16),
            ("Images/MagicPixel", 1, 1),
        ] {
            a.add(n, w, h);
        }
        let fonts = test_fonts(&mut a);
        a.set_fonts(fonts);
        a
    }

    /// Five empty fonts (no glyphs): the layout tests measure no text.
    pub(crate) fn test_fonts(a: &mut Assets) -> std::rc::Rc<TextFonts> {
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                FontEntry { font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' }, pages: Vec::new() }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    /// A batch with its begin call (the draws need an open batch, as the probe's draws have one).
    pub(crate) fn open_batch() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).expect("begin");
        b
    }

    pub(crate) fn item_texts() -> ItemTexts {
        ItemTexts {
            play: "Play".into(),
            favorite: "Favorite".into(),
            unfavorite: "Unfavorite".into(),
            rename: "Rename".into(),
            delete: "Delete".into(),
            cannot_delete_favorited: "Cannot delete".into(),
            softcore: "Softcore".into(),
            mediumcore: "Mediumcore".into(),
            hardcore: "Hardcore".into(),
            creative: "Creative".into(),
            life_max_suffix: " Life".into(),
            mana_max_suffix: " Mana".into(),
        }
    }

    pub(crate) fn colors() -> DifficultyColors {
        DifficultyColors { medium: [255, 153, 0, 255], hard: [255, 38, 25, 255], creative: [255, 120, 187, 255] }
    }

    pub(crate) fn player(id: &str, name: &str) -> PlayerIn {
        PlayerIn {
            id: id.into(),
            name: name.into(),
            file_name: format!("{id}.plr"),
            is_favorite: false,
            last_played: 0,
            difficulty: 0,
            play_time_secs: 3725,
            life_max: 400,
            mana_max: 200,
            load_status: LoadStatus::Ok,
            body: BodyIn { width: 20, height: 42, has_pet: false },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::draw::DrawInput;
    use crate::input::{MouseEvent, MouseKind};

    #[test]
    fn play_time_and_difficulty_texts_are_vanilla() {
        assert_eq!(play_time_text(0), "00:00:00");
        assert_eq!(play_time_text(3725), "01:02:05");
        assert_eq!(play_time_text(100 * 3600 + 61), "100:01:01");
        let t = item_texts();
        let c = colors();
        assert_eq!(difficulty_label(&t, &c, 0), ("Softcore".to_string(), WHITE));
        assert_eq!(difficulty_label(&t, &c, 1), ("Mediumcore".to_string(), c.medium));
        assert_eq!(difficulty_label(&t, &c, 2), ("Hardcore".to_string(), c.hard));
        assert_eq!(difficulty_label(&t, &c, 3), ("Creative".to_string(), c.creative));
        assert_eq!(difficulty_label(&t, &c, 9), (String::new(), WHITE));
    }

    /// A root with one item laid out at 800 by 600.
    fn item_tree(p: &PlayerIn) -> (ElementTree, NodeId, NodeId) {
        let assets = test_assets();
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let item = build_item(&mut tree, &assets, p, 0, &item_texts(), &colors(), false);
        tree.append(root, item);
        tree.recalculate(root);
        (tree, root, item)
    }

    fn data(tree: &ElementTree, id: NodeId) -> &CharListItem {
        match &tree.get(id).widget {
            Widget::CharListItem(i) => i,
            _ => panic!("not an item"),
        }
    }

    #[test]
    fn the_item_shows_the_file_and_its_buttons_follow_the_favourite() {
        let mut p = player("a.plr", "Terry");
        let (tree, _, item) = item_tree(&p);
        let d = data(&tree, item);
        assert_eq!(d.name, "Terry");
        assert_eq!(d.name_color, WHITE);
        assert_eq!(d.life_text, "400 Life");
        assert_eq!(d.mana_text, "200 Mana");
        assert_eq!(d.difficulty_text, "Softcore");
        assert_eq!(d.play_time_text, "01:02:05");
        assert_eq!(d.order, 0);
        assert!(d.load_ok);
        // Not a favourite: the delete button listens to clicks, the favourite button is at 0.4 visibility.
        assert_ne!(tree.get(d.delete).listens & MouseKind::LeftClick.bit(), 0);
        match &tree.get(d.favorite).widget {
            Widget::ImageButton(b) => {
                assert_eq!(b.visibility_active, 1.0);
                assert_eq!(b.visibility_inactive, 0.4);
            }
            _ => panic!("favourite is an image button"),
        }
        p.is_favorite = true;
        let (tree, _, item) = item_tree(&p);
        let d = data(&tree, item);
        assert_eq!(tree.get(d.delete).listens & MouseKind::LeftClick.bit(), 0, "a favourite cannot be deleted");
        match &tree.get(d.favorite).widget {
            Widget::ImageButton(b) => assert_eq!(b.visibility_inactive, 0.8),
            _ => panic!(),
        }
    }

    #[test]
    fn a_file_that_did_not_load_is_grey_with_its_status() {
        let mut p = player("b.plr", "Lost");
        p.load_status = LoadStatus::Failed("Corrupted".into());
        let (tree, _, item) = item_tree(&p);
        let d = data(&tree, item);
        assert_eq!(d.name, "(Corrupted) Lost");
        assert_eq!(d.name_color, GRAY);
        assert!(!d.load_ok);
    }

    #[test]
    fn the_item_draws_its_panels_divider_and_icons_at_vanilla_positions() {
        let p = player("a.plr", "Terry");
        let (mut tree, root, item) = item_tree(&p);
        let assets = test_assets();
        let mut batch = test_support::open_batch();
        crate::draw::draw_tree(&mut tree, root, DrawInput::default(), &mut batch).expect("draw");
        let d = data(&tree, item).clone();
        let inner = tree.inner_dimensions(item);
        let pd = tree.dimensions(d.preview);
        let num = pd.x + pd.width;
        let count = |tex: Tex| batch.sprites().iter().filter(|s| s.texture == tex.id).count();
        // The divider: one sprite, stretched over the row to the item's right edge.
        let div = batch.sprites().iter().find(|s| s.texture == assets.get("Images/UI/Divider").id).expect("divider");
        let row = tree.dimensions(item);
        assert_eq!(div.dst[0], num as i32 as f32);
        assert_eq!(div.dst[1], (inner.y + 21.0) as i32 as f32);
        assert_eq!(div.dst[2], (row.x + row.width - num) / 8.0 * 8.0);
        // Three inner panels of three pieces each (life and mana, difficulty, play time).
        assert_eq!(count(assets.get("Images/UI/InnerPanelBackground")), 9);
        // The two stat icons.
        assert_eq!(count(assets.get("Images/Heart")), 1);
        assert_eq!(count(assets.get("Images/Mana")), 1);
        // The heart sits at (panel x + 5, panel y + 2): the panel starts at num + 6, 29 below the inner top.
        let heart = batch.sprites().iter().find(|s| s.texture == assets.get("Images/Heart").id).expect("heart");
        assert_eq!(heart.dst[0], num + 6.0 + 5.0);
        assert_eq!(heart.dst[1], (inner.y + 29.0 + 2.0) as i32 as f32);
        // The preview's back panel is drawn at the preview's position.
        let back = batch.sprites().iter().find(|s| s.texture == assets.get("Images/UI/PlayerBackground").id).expect("back");
        assert_eq!(back.dst[0], pd.x as i32 as f32);
    }

    #[test]
    fn the_wide_difficulty_panel_is_180_and_the_play_time_panel_takes_the_rest() {
        let p = player("a.plr", "Terry");
        let assets = test_assets();
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let item = build_item(&mut tree, &assets, &p, 0, &item_texts(), &colors(), true);
        tree.append(root, item);
        tree.recalculate(root);
        let mut batch = test_support::open_batch();
        crate::draw::draw_tree(&mut tree, root, DrawInput::default(), &mut batch).expect("draw");
        // The inner panels' middle pieces are the panel width less 16: 200 - 16, 180 - 16 and the play time width less 16.
        let inner_tex = assets.get("Images/UI/InnerPanelBackground").id;
        let mids: Vec<f32> = batch.sprites().iter().filter(|s| s.texture == inner_tex && s.src[0] == 8.0).map(|s| s.dst[2]).collect();
        assert_eq!(mids.len(), 3);
        assert_eq!(mids[0], 184.0);
        assert_eq!(mids[1], 164.0);
        let row = tree.dimensions(item);
        let inner = tree.inner_dimensions(item);
        let pd = tree.dimensions(data(&tree, item).preview);
        let num = pd.x + pd.width;
        let x4 = num + 6.0 + 200.0 + 5.0 + 180.0 + 5.0;
        assert_eq!(mids[2], (inner.x + inner.width - x4) - 16.0);
        assert!(row.width > 0.0);
    }

    #[test]
    fn the_item_panel_has_the_vanilla_colours_and_height() {
        let p = player("a.plr", "Terry");
        let (tree, _, item) = item_tree(&p);
        let d = data(&tree, item);
        assert_eq!(d.panel.background_color, color_mul([63, 82, 151, 255], 0.7));
        assert_eq!(d.panel.border_color, color_mul([89, 116, 213, 255], 0.7));
        assert_eq!(tree.dimensions(item).height, ITEM_HEIGHT);
    }

    #[test]
    fn the_buttons_keep_the_cloud_gap_at_vanilla_x() {
        let p = player("a.plr", "Terry");
        let (tree, _, item) = item_tree(&p);
        let d = data(&tree, item);
        assert_eq!(tree.get(d.play).left.pixels, 4.0);
        assert_eq!(tree.get(d.favorite).left.pixels, 28.0);
        assert_eq!(tree.get(d.rename).left.pixels, 76.0);
        assert_eq!(tree.get(d.label).left.pixels, 104.0);
    }
}
