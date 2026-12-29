//! The character creation screen's own buttons (plan 70, 8g2c): `UIHairStyleButton` (GameContent/UI/Elements/
//! UIHairStyleButton.cs, 97 lines) and `UIClothStyleButton` (UIClothStyleButton.cs, 109 lines).
//!
//! Vanilla's buttons hold the player and write it (`_player.hair = HairStyleId` on a press) or swap its fields while they draw
//! (`_player.skinVariant = ClothStyleId` around the child preview). The port keeps the player out of the widgets (decision 128
//! pattern, as `difficulty_button.rs`): the owner (the creation screen, `character_creation.rs`) sets the `selected` flag before
//! each draw (`_player.hair == HairStyleId`, `_realSkinVariant == ClothStyleId`), handles the press, and turns the head and
//! body draws into records for the caller (the player draw crate draws the player).
//!
//! `UICharacterNameButton` (UICharacterNameButton.cs, 149 lines) is here too (8g2e): the name row of the info menu; its
//! `Description`, `DistanceFromTitleToOption` and `TrimDisplayIfOverElementDimensions` are built for the world creation screen (8g3d).
//!
//! Gaps: the snap points (`SetSnapPoint`) are not ported (decision 127: step 9).

use trs_render::ui::{Margins, UiBatch, UiError};

use crate::character_preview::{BodyIn, CharacterPreview, BACK_TEXTURE};
use crate::draw::{color_mul, Assets, Tex};
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, ImageButton, Widget};

/// `SoundEngine.PlaySound(12)`.
const SOUND_TICK: i32 = 12;

const WHITE: [u8; 4] = [255, 255, 255, 255];

/// `Images/UI/CharCreation/CategoryPanel`, `CategoryPanelHighlight` and `CategoryPanelBorder`.
pub const CATEGORY_PANEL: &str = "Images/UI/CharCreation/CategoryPanel";
pub const CATEGORY_HIGHLIGHT: &str = "Images/UI/CharCreation/CategoryPanelHighlight";
pub const CATEGORY_BORDER: &str = "Images/UI/CharCreation/CategoryPanelBorder";

// ---- UIHairStyleButton ----

/// `UIHairStyleButton`: a `UIImageButton` of the category panel, 44 by 44, with the selected and hovered borders and the
/// player's head drawn in the hair style (the caller's draw, [`HairStyleButton::head_drawn`]).
#[derive(Clone, Debug)]
pub struct HairStyleButton {
    /// The base `UIImageButton` (the category panel; visibility 1 and 0.4).
    pub image: ImageButton,
    /// `HairStyleId`.
    pub hair_style_id: i32,
    /// `_selectedBorderTexture` and `_hoveredBorderTexture`.
    pub selected_border: Tex,
    pub hovered_border: Tex,
    /// `_hovered` (set by `MouseOver`, cleared by `MouseOut`).
    pub hovered: bool,
    /// `_soundedHover`.
    pub sounded_hover: bool,
    /// `_framesToSkip` (`SkipRenderingContent`): the head is not drawn for this many more frames.
    pub frames_to_skip: i32,
    /// The head's quads around its own place, from the caller.
    pub head: Vec<trs_render::Sprite>,
    /// `_player.hair == HairStyleId`, set by the owner before the draw.
    pub selected: bool,
    /// Whether the last draw drew the head (`Main.PlayerRenderer.DrawPlayerHead` at the centre plus (-5, -5)); the owner reads
    /// it after the draw and clears it before the next one (a culled list item is not drawn and leaves it false).
    pub head_drawn: bool,
}

/// `new UIHairStyleButton(player, hairStyleId)`: the image button of the category panel, then 44 by 44.
pub fn new_hair_style_button(tree: &mut ElementTree, assets: &Assets, hair_style_id: i32) -> NodeId {
    let tex = assets.get(CATEGORY_PANEL);
    let b = HairStyleButton {
        image: ImageButton {
            texture: tex,
            frame: None,
            border: None,
            border_frame: None,
            color: WHITE,
            border_color: WHITE,
            visibility_active: 1.0,
            visibility_inactive: 0.4,
        },
        hair_style_id,
        selected_border: assets.get(CATEGORY_HIGHLIGHT),
        hovered_border: assets.get(CATEGORY_BORDER),
        hovered: false,
        sounded_hover: false,
        frames_to_skip: 0,
        selected: false,
        head_drawn: false,
        head: Vec::new(),
    };
    let id = widgets::new_widget(tree, "UIHairStyleButton", Widget::HairStyleButton(b));
    widgets::set_size(tree, id, 44.0, 44.0);
    id
}

/// `SkipRenderingContent(timeInFrames)`.
pub fn skip_rendering_content(tree: &mut ElementTree, id: NodeId, frames: i32) {
    if let Widget::HairStyleButton(b) = &mut tree.get_mut(id).widget {
        b.frames_to_skip = frames;
    }
}

/// The head offset of `DrawSelf` (`new Vector2(-5f, -5f)`).
pub const HEAD_OFFSET: [f32; 2] = [-5.0, -5.0];

impl HairStyleButton {
    /// `DrawSelf`: the hover sound on the first hovered frame, the image button, the selected border and the hovered border at
    /// the centre minus half their size, then the head (unless frames are still skipped).
    pub(crate) fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.hovered {
            if !self.sounded_hover {
                tree.sounds.push(SOUND_TICK);
            }
            self.sounded_hover = true;
        } else {
            self.sounded_hover = false;
        }
        let dims = tree.dimensions(id);
        self.image.draw_self(dims, tree.get(id).is_mouse_hovering, batch)?;
        let center = [dims.x + dims.width / 2.0, dims.y + dims.height / 2.0];
        let at = |t: Tex| [center[0] - t.size[0] as f32 / 2.0, center[1] - t.size[1] as f32 / 2.0];
        if self.selected {
            let t = self.selected_border;
            batch.draw_at(t.id, t.size, None, at(t), WHITE, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
        }
        if self.hovered {
            let t = self.hovered_border;
            batch.draw_at(t.id, t.size, None, at(t), WHITE, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
        }
        if self.frames_to_skip > 0 {
            self.frames_to_skip -= 1;
            return Ok(());
        }
        self.head_drawn = true;
        // Unlike `UICharacter`, which asks for `PointClamp`, the button leaves the list's own sampler: the heads are as smooth as its panels.
        let sampler = batch.sampler()?;
        self.head.iter_mut().for_each(|s| s.sampler = sampler);
        crate::character_preview::draw_figure(&self.head, [center[0] + HEAD_OFFSET[0], center[1] + HEAD_OFFSET[1]], batch)
    }
}

// ---- UIClothStyleButton ----

/// `UIClothStyleButton`: a 44 by 80 panel with a non-animated preview (a [`CharacterPreview`] child, no back panel) of the
/// player in the cloth style.
#[derive(Clone, Debug)]
pub struct ClothStyleButton {
    /// `ClothStyleId`.
    pub cloth_style_id: i32,
    /// `_BasePanelTexture`, `_selectedBorderTexture`, `_hoveredBorderTexture`.
    pub base: Tex,
    pub selected_border: Tex,
    pub hovered_border: Tex,
    /// `_hovered`, `_soundedHover`.
    pub hovered: bool,
    pub sounded_hover: bool,
    /// `_realSkinVariant == ClothStyleId`, set by the owner before the draw.
    pub selected: bool,
    /// `_char`: the preview child.
    pub preview: NodeId,
}

/// `new UIClothStyleButton(player, clothStyleId, prepareAction)`: 44 by 80, with its preview centred (`UICharacter(player,
/// animated: false, hasBackPanel: false)`: 59 by 58, scale 1). `preview_id` is the caller's key of the body draw.
pub fn new_cloth_style_button(tree: &mut ElementTree, assets: &Assets, cloth_style_id: i32, preview_id: &str, body: BodyIn) -> NodeId {
    let preview = widgets::new_widget(
        tree,
        "UICharacter",
        Widget::CharacterPreview(CharacterPreview {
            back: assets.get(BACK_TEXTURE),
            has_back_panel: false,
            animated: false,
            character_scale: 1.0,
            id: preview_id.to_string(),
            body,
            figure: Vec::new(),
        }),
    );
    widgets::set_size(tree, preview, 59.0, 58.0);
    tree.get_mut(preview).h_align = 0.5;
    tree.get_mut(preview).v_align = 0.5;
    let b = ClothStyleButton {
        cloth_style_id,
        base: assets.get(CATEGORY_PANEL),
        selected_border: assets.get(CATEGORY_HIGHLIGHT),
        hovered_border: assets.get(CATEGORY_BORDER),
        hovered: false,
        sounded_hover: false,
        selected: false,
        preview,
    };
    let id = widgets::new_widget(tree, "UIClothStyleButton", Widget::ClothStyleButton(b));
    widgets::set_size(tree, id, 44.0, 80.0);
    tree.append(id, preview);
    id
}

impl ClothStyleButton {
    /// `DrawSelf`: the hover sound on the first hovered frame, the panel (`White * 0.5`), the selected border inset 3, the hovered
    /// border; each `Utils.DrawSplicedPanel` with depths 10.
    pub(crate) fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.hovered {
            if !self.sounded_hover {
                tree.sounds.push(SOUND_TICK);
            }
            self.sounded_hover = true;
        } else {
            self.sounded_hover = false;
        }
        let d = tree.dimensions(id);
        let (x, y, w, h) = (d.x as i32, d.y as i32, d.width as i32, d.height as i32);
        let m = Margins { left: 10, right: 10, top: 10, bottom: 10 };
        batch.nine_slice(self.base.id, self.base.size, [x, y, w, h], m, color_mul(WHITE, 0.5))?;
        if self.selected {
            batch.nine_slice(self.selected_border.id, self.selected_border.size, [x + 3, y + 3, w - 6, h - 6], m, WHITE)?;
        }
        if self.hovered {
            batch.nine_slice(self.hovered_border.id, self.hovered_border.size, [x, y, w, h], m, WHITE)?;
        }
        Ok(())
    }
}

/// The hover handlers of the two buttons (their `MouseOver` and `MouseOut` overrides, after the base): the hair button's base is
/// `UIImageButton.MouseOver` (the tick sound); the cloth button animates its preview while hovered.
pub(crate) fn event_post(tree: &mut ElementTree, id: NodeId, over: bool) {
    let mut animate: Option<(NodeId, bool)> = None;
    match &mut tree.get_mut(id).widget {
        Widget::HairStyleButton(b) => {
            b.hovered = over;
            if over {
                tree.sounds.push(SOUND_TICK);
            }
        }
        Widget::ClothStyleButton(b) => {
            b.hovered = over;
            animate = Some((b.preview, over));
        }
        Widget::NameButton(b) => b.hovered = over,
        _ => {}
    }
    if let Some((p, a)) = animate {
        if let Widget::CharacterPreview(c) = &mut tree.get_mut(p).widget {
            c.animated = a;
        }
    }
}

// ---- UICharacterNameButton (8g2e) ----

/// `UICharacterNameButton` (GameContent/UI/Elements/UICharacterNameButton.cs, 149 lines): the name row of the info menu, a
/// spliced panel with the title and the name (or the grey empty text). The name is the caller's text (decision 127: no
/// on-screen keyboard); `GetTextDimensions` has no caller and is not ported. The world creation screen (8g3d) adds its
/// `Description`, `DistanceFromTitleToOption` setter and `TrimDisplayIfOverElementDimensions`.
#[derive(Clone, Debug)]
pub struct NameButton {
    pub base: Tex,
    pub hovered_border: Tex,
    /// `_hovered`, `_soundedHover`.
    pub hovered: bool,
    pub sounded_hover: bool,
    /// `_textToShowWhenEmpty` (resolved).
    pub empty_text: String,
    /// `actualContents`.
    pub contents: Option<String>,
    /// `_title` and `_text` (UIText children).
    pub title: NodeId,
    pub text: NodeId,
    /// `DistanceFromTitleToOption`.
    pub distance_from_title: f32,
    /// `Description` (the screen's hover text; set by [`name_button_set_description`], the caller's resolved text).
    pub description: Option<String>,
}

/// `new UICharacterNameButton(titleText, emptyContentText)`: 400 by 40, the title at 10 and the slot text (`UI.PlayerNameSlot`,
/// `slot_text`) at 150, both scale 1 and vertically centred, then `SetContents(null)`.
pub fn new_name_button(tree: &mut ElementTree, assets: &Assets, title_text: &str, empty_text: &str, slot_text: &str) -> NodeId {
    let title = crate::text::new_ui_text(tree, assets, title_text, 1.0, false);
    {
        let e = tree.get_mut(title);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.left = crate::style::StyleDimension::new(10.0, 0.0);
    }
    let text = crate::text::new_ui_text(tree, assets, slot_text, 1.0, false);
    {
        let e = tree.get_mut(text);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.left = crate::style::StyleDimension::new(150.0, 0.0);
    }
    let b = NameButton {
        base: assets.get(CATEGORY_PANEL),
        hovered_border: assets.get(CATEGORY_BORDER),
        hovered: false,
        sounded_hover: false,
        empty_text: empty_text.to_string(),
        contents: None,
        title,
        text,
        distance_from_title: 20.0,
        description: None,
    };
    let id = widgets::new_widget(tree, "UICharacterNameButton", Widget::NameButton(b));
    widgets::set_size(tree, id, 400.0, 40.0);
    tree.append(id, title);
    tree.append(id, text);
    name_button_set_contents(tree, id, None);
    id
}

/// `SetContents(name)`: the grey empty text or the white name, then the text 20 right of the title's inner width.
pub fn name_button_set_contents(tree: &mut ElementTree, id: NodeId, name: Option<&str>) {
    let (title, text, empty, distance) = match &mut tree.get_mut(id).widget {
        Widget::NameButton(b) => {
            b.contents = name.map(|s| s.to_string());
            (b.title, b.text, b.empty_text.clone(), b.distance_from_title)
        }
        _ => panic!("SetContents on a non-UICharacterNameButton"),
    };
    let (color, value) = match name {
        Some(n) if !n.is_empty() => (WHITE, n.to_string()),
        _ => ([128, 128, 128, 255], empty),
    };
    if let Widget::Text(t) = &mut tree.get_mut(text).widget {
        t.color = color;
    }
    crate::text::ui_text_set_text(tree, text, &value);
    let w = tree.inner_dimensions(title).width;
    tree.get_mut(text).left = crate::style::StyleDimension::new(w + distance, 0.0);
}

/// The constructor's `description` parameter (`Description`), resolved by the caller.
pub fn name_button_set_description(tree: &mut ElementTree, id: NodeId, description: Option<&str>) {
    if let Widget::NameButton(b) = &mut tree.get_mut(id).widget {
        b.description = description.map(|d| d.to_string());
    }
}

/// `DistanceFromTitleToOption = value` (read by the next `SetContents`).
pub fn name_button_set_distance(tree: &mut ElementTree, id: NodeId, value: f32) {
    if let Widget::NameButton(b) = &mut tree.get_mut(id).widget {
        b.distance_from_title = value;
    }
}

/// `TrimDisplayIfOverElementDimensions(padding)`: while the text's right edge (the `(int)` casts of the rectangle) is past the
/// button's right edge less `padding`, the last character is dropped and the children are laid out again; if any was dropped,
/// the text ends with an ellipsis in place of one more character. One difference: vanilla loops forever on an empty text that
/// is still too wide (a button narrower than its padding); the loop stops there.
pub fn name_button_trim(tree: &mut ElementTree, id: NodeId, padding: i32) {
    let text = match &tree.get(id).widget {
        Widget::NameButton(b) => b.text,
        _ => panic!("TrimDisplayIfOverElementDimensions on a non-UICharacterNameButton"),
    };
    let right = |tree: &ElementTree, n: NodeId| {
        let d = tree.dimensions(n);
        (d.x as i32) + (d.width as i32)
    };
    let current = |tree: &ElementTree| match &tree.get(text).widget {
        Widget::Text(t) => t.text.clone(),
        _ => String::new(),
    };
    let trim_last = |s: &str| {
        let n = s.encode_utf16().count();
        crate::text::trim_user_string(s, n.saturating_sub(1))
    };
    let mut trimmed = false;
    while right(tree, text) > right(tree, id) - padding {
        let now = current(tree);
        if now.is_empty() {
            break;
        }
        crate::text::ui_text_set_text(tree, text, &trim_last(&now));
        trimmed = true;
        tree.recalculate_children(id);
    }
    if trimmed {
        let now = current(tree);
        crate::text::ui_text_set_text(tree, text, &format!("{}\u{2026}", trim_last(&now)));
    }
}

impl NameButton {
    /// `DrawSelf`: the hover sound on the first hovered frame, the panel (`White * 0.5`) and the hovered border (depths 10).
    pub(crate) fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.hovered {
            if !self.sounded_hover {
                tree.sounds.push(SOUND_TICK);
            }
            self.sounded_hover = true;
        } else {
            self.sounded_hover = false;
        }
        let d = tree.dimensions(id);
        let r = [d.x as i32, d.y as i32, d.width as i32, d.height as i32];
        let m = Margins { left: 10, right: 10, top: 10, bottom: 10 };
        batch.nine_slice(self.base.id, self.base.size, r, m, color_mul(WHITE, 0.5))?;
        if self.hovered {
            batch.nine_slice(self.hovered_border.id, self.hovered_border.size, r, m, WHITE)?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use crate::draw::Assets;

    /// The textures of the creation screen (fixture sizes; the category panel and the small panel as the probe's table, the
    /// rest fixtures).
    pub(crate) fn creation_assets() -> Assets {
        let mut a = crate::character_list_item::test_support::test_assets();
        for (n, w, h) in [
            ("Images/UI/CharCreation/CategoryPanel", 44, 44),
            ("Images/UI/CharCreation/CategoryPanelHighlight", 44, 44),
            ("Images/UI/CharCreation/SmallPanel", 36, 36),
            ("Images/UI/CharCreation/SmallPanelBorder", 36, 36),
            ("Images/UI/CharCreation/Separator1", 6, 4),
            ("Images/UI/CharCreation/Separator2", 6, 6),
            ("Images/UI/CharCreation/ClothStyleMale", 30, 30),
            ("Images/UI/CharCreation/ClothStyleFemale", 30, 30),
            ("Images/UI/CharCreation/ColorCharacter", 30, 210),
            ("Images/UI/CharCreation/HairStyle_Hair", 30, 30),
            ("Images/UI/CharCreation/HairStyle_Arrow", 30, 30),
            ("Images/UI/CharCreation/CharInfo", 30, 30),
            ("Images/UI/CharCreation/ColorHair", 30, 30),
            ("Images/UI/CharCreation/ColorEye", 30, 30),
            ("Images/UI/CharCreation/ColorEyeBack", 30, 30),
            ("Images/UI/CharCreation/ColorSkin", 30, 30),
            ("Images/UI/CharCreation/ColorShirt", 30, 30),
            ("Images/UI/CharCreation/ColorUndershirt", 30, 30),
            ("Images/UI/CharCreation/ColorPants", 30, 30),
            ("Images/UI/CharCreation/ColorShoes", 30, 30),
            ("Images/UI/CharCreation/Copy", 20, 20),
            ("Images/UI/CharCreation/Paste", 20, 20),
            ("Images/UI/CharCreation/Randomize", 20, 20),
            ("Images/UI/CharCreation/Voice", 20, 20),
            ("Images/UI/TexturePackButtons", 64, 64),
            ("Images/UI/TexturePackButtonsOutline", 64, 64),
            ("Images/Item_271", 20, 20),
            ("Images/Item_5660", 20, 20),
            ("Images/Item_91", 20, 20),
            ("Images/Item_239", 20, 20),
            ("Images/Item_237", 20, 20),
            ("Images/ColorBar", 178, 16),
            ("Images/ColorBlip", 1, 8),
            ("Images/UI/Slider_Highlight", 178, 16),
            ("Images/ColorSlider", 10, 20),
        ] {
            a.add(n, w, h);
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::creation_assets;
    use super::*;
    use crate::draw::DrawInput;

    fn setup() -> (ElementTree, NodeId, NodeId, NodeId) {
        let assets = creation_assets();
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let hair = new_hair_style_button(&mut tree, &assets, 7);
        let cloth = new_cloth_style_button(&mut tree, &assets, 3, "cloth:3", BodyIn { width: 20, height: 42, has_pet: false });
        tree.append(root, hair);
        tree.append(root, cloth);
        tree.recalculate(root);
        (tree, root, hair, cloth)
    }

    #[test]
    fn the_sizes_are_vanilla_and_the_preview_is_centred() {
        let (tree, _, hair, cloth) = setup();
        let h = tree.dimensions(hair);
        assert_eq!((h.width, h.height), (44.0, 44.0));
        let c = tree.dimensions(cloth);
        assert_eq!((c.width, c.height), (44.0, 80.0));
        let p = tree.get(cloth).children()[0];
        let pd = tree.dimensions(p);
        // The preview's 59 is clamped to the button's 44 (`MaxWidth` is `Fill`, as vanilla's default).
        assert_eq!((pd.x, pd.y, pd.width), (c.x, c.y + (80.0 - 58.0) / 2.0, 44.0));
    }

    /// The figures come with the world's `Point`.
    #[test]
    fn the_head_is_drawn_with_the_lists_sampler() {
        let (mut tree, root, hair, _) = setup();
        if let Widget::HairStyleButton(b) = &mut tree.get_mut(hair).widget {
            b.head = vec![trs_render::Sprite::solid(0.0, 0.0, 7.0, 9.0, [1.0; 4])];
        }
        let mut batch = crate::character_list_item::test_support::open_batch();
        crate::draw::draw_tree(&mut tree, root, DrawInput::default(), &mut batch).expect("draw");
        let heads: Vec<_> = batch.sprites().iter().filter(|s| s.dst[2..] == [7.0, 9.0]).map(|s| s.sampler).collect();
        assert_eq!(heads, [batch.sampler().unwrap()]);
        assert_ne!(heads, [trs_render::SpriteSampler::Point]);
    }

    #[test]
    fn the_head_waits_for_the_skipped_frames_and_the_borders_follow_the_flags() {
        let (mut tree, root, hair, _) = setup();
        skip_rendering_content(&mut tree, hair, 2);
        let mut drawn = Vec::new();
        for _ in 0..3 {
            if let Widget::HairStyleButton(b) = &mut tree.get_mut(hair).widget {
                b.head_drawn = false;
            }
            let mut batch = crate::character_list_item::test_support::open_batch();
            crate::draw::draw_tree(&mut tree, root, DrawInput::default(), &mut batch).expect("draw");
            drawn.push(matches!(&tree.get(hair).widget, Widget::HairStyleButton(b) if b.head_drawn));
        }
        assert_eq!(drawn, vec![false, false, true]);
        // Selected and hovered: two more draws than plain (the two borders), and the sound once.
        let count = |tree: &mut ElementTree| {
            let mut batch = crate::character_list_item::test_support::open_batch();
            crate::draw::draw_tree(tree, root, DrawInput::default(), &mut batch).expect("draw");
            batch.sprites().len()
        };
        let plain = count(&mut tree);
        if let Widget::HairStyleButton(b) = &mut tree.get_mut(hair).widget {
            b.selected = true;
        }
        event_post(&mut tree, hair, true);
        assert_eq!(count(&mut tree), plain + 2);
        count(&mut tree);
        assert_eq!(tree.sounds, vec![12, 12], "the MouseOver tick, then the first hovered draw");
    }

    #[test]
    fn the_cloth_button_draws_its_panels_and_animates_its_preview_while_hovered() {
        let (mut tree, root, _, cloth) = setup();
        let count = |tree: &mut ElementTree| {
            let mut batch = crate::character_list_item::test_support::open_batch();
            crate::draw::draw_tree(tree, root, DrawInput::default(), &mut batch).expect("draw");
            batch.sprites().len()
        };
        let plain = count(&mut tree);
        if let Widget::ClothStyleButton(b) = &mut tree.get_mut(cloth).widget {
            b.selected = true;
        }
        let sel = count(&mut tree);
        assert!(sel > plain, "the selected border is one more spliced panel");
        event_post(&mut tree, cloth, true);
        let p = tree.get(cloth).children()[0];
        assert!(matches!(&tree.get(p).widget, Widget::CharacterPreview(c) if c.animated));
        assert!(count(&mut tree) > sel);
        event_post(&mut tree, cloth, false);
        assert!(matches!(&tree.get(p).widget, Widget::CharacterPreview(c) if !c.animated));
    }
    #[test]
    fn the_name_button_shows_the_grey_empty_text_until_a_name_is_set() {
        let assets = creation_assets();
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let id = new_name_button(&mut tree, &assets, "Name", "Empty", "Slot");
        tree.append(root, id);
        tree.recalculate(root);
        let text = match &tree.get(id).widget { Widget::NameButton(b) => b.text, _ => panic!() };
        let look = |tree: &ElementTree| match &tree.get(text).widget { Widget::Text(t) => (t.text.clone(), t.color), _ => panic!() };
        assert_eq!(look(&tree), ("Empty".to_string(), [128, 128, 128, 255]));
        assert_eq!(tree.dimensions(id).width, 400.0);
        name_button_set_contents(&mut tree, id, Some("Ann"));
        assert_eq!(look(&tree), ("Ann".to_string(), [255; 4]));
        // The test fonts measure 0: the text sits 20 right of the title's (empty) width.
        assert_eq!(tree.get(text).left.pixels, 20.0);
        name_button_set_contents(&mut tree, id, Some(""));
        assert_eq!(look(&tree).0, "Empty");
    }
}
