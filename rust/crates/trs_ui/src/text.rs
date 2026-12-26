//! The text widgets (plan 70, 8b3b slice 3 and 8b4 slice 5), ported 1:1: `UITextPanel<string>`, `UITextBox`,
//! `UISelectableTextPanel<string>`, `UIText`, `UIHeader` and `UIIconTextButton`. Text is measured with the font
//! (`FontAssets.MouseText`, or `DeathText` when large) and drawn with `textdraw` (`Utils.DrawBorderString`, `ChatManager`).
//!
//! The IME composition (`Platform.Get<IImeService>`) is empty headless; its input is 8g4b. A `LocalizedText` (the title of a
//! `UIIconTextButton`) is its resolved value here: the Language module is 8b5. A text that holds an item or achievement tag
//! stops the port ("blocked", `chat::ChatError`), as the chat parse does.
//!
//! Vanilla order kept: `UITextPanel.Recalculate` runs `SetText` (which sets `MinWidth` and `MinHeight`) before the base
//! layout, and `UIText.Recalculate` runs `InternalSetText` first (wrapping with the inner width cached from the last
//! layout). The box's `_maxLength` is 20 when its text is first set (the probe measured "abc" kept in a new box, width 51).

use std::rc::Rc;

use trs_render::ui::{Margins, UiBatch, UiError};

use crate::chat::{self, Positioned, Rgba};
use crate::draw::{color_mul, Assets, Tex};
use crate::style::{CalculatedStyle, StyleDimension};
use crate::textdraw::{self, FontId, TextFonts, TextInput};
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{make_panel, new_widget, Panel, Widget, SOUND_UI_HOVER};

/// The port stops on a text that holds a tag it cannot draw yet (item and achievement tags).
fn unblocked<T>(r: Result<T, chat::ChatError>) -> T {
    match r {
        Ok(v) => v,
        Err(chat::ChatError::Blocked(why)) => panic!("text widget: blocked tag: {why}"),
    }
}

fn font_of(large: bool) -> FontId {
    if large { FontId::DeathText } else { FontId::MouseText }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `Utils.TrimUserString(s, length)`: the first `length` UTF-16 units, not splitting a surrogate pair.
pub fn trim_user_string(s: &str, length: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() <= length {
        return s.to_string();
    }
    let mut l = length;
    if l > 0 && (0xD800..=0xDBFF).contains(&units[l - 1]) {
        l -= 1;
    }
    String::from_utf16_lossy(&units[..l])
}

/// `Utils.TrimLastCharacter(s)` for a non-empty `s` (the caller's cursor guard keeps it non-empty).
fn trim_last_character(s: &str) -> String {
    let len = s.encode_utf16().count();
    trim_user_string(s, len - 1)
}

/// `UITextPanel.SetText`'s `_textSize`: `Vector2(Font.MeasureString(text).X, large ? 32 : 16) * textScale`.
fn measure(fonts: &TextFonts, text: &str, large: bool, scale: f32) -> [f32; 2] {
    let x = textdraw::measure(fonts, font_of(large), &units(text))[0];
    [x * scale, (if large { 32.0 } else { 16.0 }) * scale]
}

/// `UITextPanel<string>`: a `UIPanel` with a text. `text_size` is `_textSize` (the measured size).
#[derive(Clone, Debug)]
pub struct TextPanel {
    pub panel: Panel,
    pub text: String,
    pub text_scale: f32,
    pub large: bool,
    pub text_size: [f32; 2],
    pub color: [u8; 4],
    pub draw_panel: bool,
    pub text_h_align: f32,
    pub hide_contents: bool,
    pub fonts: Rc<TextFonts>,
}

impl TextPanel {
    fn new(assets: &Assets) -> Self {
        TextPanel {
            panel: make_panel(assets, None),
            text: String::new(),
            text_scale: 1.0,
            large: false,
            text_size: [0.0, 0.0],
            color: [255; 4],
            draw_panel: true,
            text_h_align: 0.5,
            hide_contents: false,
            fonts: assets.fonts(),
        }
    }

    /// `UITextPanel.SetText(text, textScale, large)` without the min sizes (the caller applies them, `apply_min`).
    fn set_text(&mut self, text: &str, text_scale: f32, large: bool) -> [f32; 2] {
        self.text = text.to_string();
        self.text_scale = text_scale;
        self.large = large;
        self.text_size = measure(&self.fonts, text, large, text_scale);
        self.text_size
    }

    /// `TextDrawPosition`: the inner rectangle's position, the text centred by `TextHAlign`, lifted by the line's offset.
    fn text_draw_position(&self, inner: CalculatedStyle) -> [f32; 2] {
        let x = inner.x + (inner.width - self.text_size[0]) * self.text_h_align;
        let s = self.text_scale;
        let y = if self.large { inner.y - 10.0 * s * s } else { inner.y - 2.0 * s };
        [x, y]
    }

    /// `DrawText(spriteBatch, text, position, color)`: `Utils.DrawBorderStringBig` when large, else `DrawBorderString`.
    fn draw_text_at(&self, text: &str, position: [f32; 2], color: Rgba, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.large {
            textdraw::draw_border_string_big(batch, &self.fonts, text, position, color, self.text_scale, 0.0, 0.0)?;
        } else {
            unblocked(textdraw::draw_border_string(batch, &self.fonts, text, position, color, self.text_scale, 0.0, 0.0, -1, input)?);
        }
        Ok(())
    }

    /// `DrawText(spriteBatch)`: the text (asterisks of its length when `HideContents`) at `TextDrawPosition` in `_color`.
    fn draw_text_contents(&self, position: [f32; 2], input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let text = if self.hide_contents { "*".repeat(self.text.encode_utf16().count()) } else { self.text.clone() };
        self.draw_text_at(&text, position, self.color, input, batch)
    }

    /// `UITextPanel.DrawSelf`: the panel if `DrawPanel`, then the text.
    fn draw_self(&self, dims: CalculatedStyle, inner: CalculatedStyle, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.draw_panel {
            self.panel.draw_self(dims, batch)?;
        }
        self.draw_text_contents(self.text_draw_position(inner), input, batch)
    }
}

/// `UITextBox`: a `TextPanel` with a cursor, a maximum length (20 by default) and a blinking ticker.
#[derive(Clone, Debug)]
pub struct TextBox {
    pub panel: TextPanel,
    /// `_cursor`, in UTF-16 units.
    pub cursor: usize,
    pub frame_count: i32,
    pub max_length: usize,
    pub show_input_ticker: bool,
    pub hide_self: bool,
}

impl TextBox {
    /// `UITextBox.SetText(text, textScale, large)`: trims to `_maxLength`, sets the panel's text, clamps the cursor.
    fn set_text(&mut self, text: &str, text_scale: f32, large: bool) -> [f32; 2] {
        let trimmed = trim_user_string(text, self.max_length);
        let size = self.panel.set_text(&trimmed, text_scale, large);
        let len = self.panel.text.encode_utf16().count();
        self.cursor = self.cursor.min(len);
        size
    }

    /// `UITextBox.DrawSelf`: the cursor follows the end of the text, the panel is drawn, then (with the ticker on) the
    /// composition (empty headless) and the blinking bar every 40 frames, its first 21 frames shown.
    fn draw_self(&mut self, dims: CalculatedStyle, inner: CalculatedStyle, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.hide_self {
            return Ok(());
        }
        self.cursor = self.panel.text.encode_utf16().count();
        self.panel.draw_self(dims, inner, input, batch)?;
        if !self.show_input_ticker {
            return Ok(());
        }
        let mut position = self.panel.text_draw_position(inner);
        self.frame_count += 1;
        self.frame_count %= 40;
        if self.frame_count <= 20 {
            let prefix: Vec<u16> = self.panel.text.encode_utf16().take(self.cursor).collect();
            let prefix = String::from_utf16_lossy(&prefix);
            let scale = self.panel.text_scale;
            position[0] += textdraw::measure(&self.panel.fonts, font_of(self.panel.large), &units(&prefix))[0] * scale;
            position[0] += 6.0 - (if self.panel.large { 8.0 } else { 4.0 }) * scale;
            if self.panel.large {
                position[1] += 2.0 * scale;
            }
            self.panel.draw_text_at("|", position, self.panel.color, input, batch)?;
        }
        Ok(())
    }

    /// `Write(text)`: `SetText(Text.Insert(_cursor, text))`, then `_cursor += text.Length` (not clamped again, as vanilla).
    fn write(&mut self, text: &str) -> [f32; 2] {
        let mut units: Vec<u16> = self.panel.text.encode_utf16().collect();
        let ins: Vec<u16> = text.encode_utf16().collect();
        let at = self.cursor.min(units.len());
        units.splice(at..at, ins.iter().copied());
        let new_text = String::from_utf16_lossy(&units);
        let size = self.set_text(&new_text, self.panel.text_scale, self.panel.large);
        self.cursor += ins.len();
        size
    }

    /// `Backspace()`: `SetText(TrimLastCharacter(Text))` when the cursor is not at 0.
    fn backspace(&mut self) -> Option<[f32; 2]> {
        if self.cursor == 0 {
            return None;
        }
        let new_text = trim_last_character(&self.panel.text);
        Some(self.set_text(&new_text, self.panel.text_scale, self.panel.large))
    }
}

/// `UISelectableTextPanel<string>`: a text panel with the grayscale panel, a selected inset and a hover border.
#[derive(Clone, Debug)]
pub struct SelectablePanel {
    pub panel: TextPanel,
    pub base_panel: Tex,
    pub hovered_border: Tex,
    /// `IsSelected(this)`: the delegate's result (the caller's state, set before the draw).
    pub selected: bool,
}

impl SelectablePanel {
    /// `DrawSelf`: with `_drawPanel`, the grayscale panel (`Lerp(Black, _color, 0.8) * 0.5`), the selected inset
    /// (`Lerp(_color, White, 0.7) * 0.5`, 4 px in) and the hover border, then the text.
    fn draw_self(&self, dims: CalculatedStyle, inner: CalculatedStyle, hovering: bool, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let t = &self.panel;
        if t.draw_panel {
            let (x, y, w, h) = (dims.x as i32, dims.y as i32, dims.width as i32, dims.height as i32);
            let num = 4;
            let m = Margins { left: 10, right: 10, top: 10, bottom: 10 };
            let black = [0, 0, 0, 255];
            batch.nine_slice(self.base_panel.id, self.base_panel.size, [x, y, w, h], m, color_mul(chat::color_lerp(black, t.color, 0.8), 0.5))?;
            if self.selected {
                batch.nine_slice(
                    self.base_panel.id,
                    self.base_panel.size,
                    [x + num, y + num, w - num * 2, h - num * 2],
                    m,
                    color_mul(chat::color_lerp(t.color, [255; 4], 0.7), 0.5),
                )?;
            }
            if hovering {
                batch.nine_slice(self.hovered_border.id, self.hovered_border.size, [x, y, w, h], m, [255; 4])?;
            }
        }
        t.draw_text_contents(t.text_draw_position(inner), input, batch)
    }
}

/// `UIText`: wrapped or scaled text, laid out as chat snippets (`ParseMessage`, `LayoutSnippets`) and drawn with a shadow.
#[derive(Clone, Debug)]
pub struct UiText {
    pub text: String,
    pub text_scale: f32,
    pub large: bool,
    pub color: Rgba,
    pub shadow_color: Rgba,
    pub is_wrapped: bool,
    pub dynamically_scale_down_to_width: bool,
    pub text_origin_x: f32,
    pub text_origin_y: f32,
    pub wrapped_bottom_padding: f32,
    layout: Vec<Positioned>,
    text_size: [f32; 2],
    fonts: Rc<TextFonts>,
}

impl UiText {
    fn new(assets: &Assets, text: &str, text_scale: f32, large: bool) -> Self {
        UiText {
            text: text.to_string(),
            text_scale,
            large,
            color: [255; 4],
            shadow_color: [0, 0, 0, 255],
            is_wrapped: false,
            dynamically_scale_down_to_width: false,
            text_origin_x: 0.5,
            text_origin_y: 0.0,
            wrapped_bottom_padding: 20.0,
            layout: Vec::new(),
            text_size: [0.0, 0.0],
            fonts: assets.fonts(),
        }
    }

    /// `InternalSetText(text, textScale, large)`: parse in the current colour, lay out (wrapped to `inner_width`, the cached
    /// inner width of the element, when `IsWrapped`), and measure. Returns the element's `MinWidth` and `MinHeight` pixels
    /// without the padding: `(width, height)`.
    fn internal_set_text(&mut self, text: &str, text_scale: f32, large: bool, inner_width: f32) -> [f32; 2] {
        self.text = text.to_string();
        self.large = large;
        self.text_scale = text_scale;
        let mut snippets = unblocked(chat::parse_message(&units(text), self.color));
        chat::convert_normal_snippets(&mut snippets);
        let id = font_of(large);
        let scale = [text_scale, text_scale];
        self.layout = textdraw::layout(&self.fonts, id, &snippets, scale, if self.is_wrapped { inner_width } else { -1.0 });
        self.text_size = chat::string_size(&self.layout);
        if self.is_wrapped {
            self.text_size[1] += self.wrapped_bottom_padding * text_scale;
        } else {
            self.text_size[1] = (if large { 32.0 } else { 16.0 }) * text_scale;
        }
        let w = if self.is_wrapped || self.dynamically_scale_down_to_width { 0.0 } else { self.text_size[0] };
        [w, self.text_size[1]]
    }

    /// `DrawSelf`: the layout drawn twice, the shadow (`_shadowColor` scaled by the colour's alpha) at four offsets of 1.5 and
    /// then the snippets, at the text origin inside the inner rectangle. The overflow scale-down only scales the draw's scale
    /// and size (vanilla builds an empty list and never uses it).
    fn draw_self(&self, inner: CalculatedStyle, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let mut position = inner.position();
        if self.large {
            position[1] -= 10.0 * self.text_scale;
        } else {
            position[1] -= 2.0 * self.text_scale;
        }
        let mut scale = [self.text_scale, self.text_scale];
        let mut text_size = self.text_size;
        if self.dynamically_scale_down_to_width && text_size[0] > inner.width {
            let num = inner.width / text_size[0];
            scale = [scale[0] * num, scale[1] * num];
            text_size = [text_size[0] * num, text_size[1] * num];
        }
        position[0] += (inner.width - text_size[0]) * self.text_origin_x;
        position[1] += (inner.height - text_size[1]) * self.text_origin_y;
        let shadow = color_mul(self.shadow_color, self.color[3] as f32 / 255.0);
        let id = font_of(self.large);
        textdraw::draw_snippets_shadow(batch, &self.fonts, id, &self.layout, position, shadow, 0.0, [0.0; 2], scale, 1.5, input)?;
        textdraw::draw_snippets(batch, &self.fonts, id, &self.layout, position, 0.0, [0.0; 2], scale, None, input)?;
        Ok(())
    }
}

/// `UIHeader`: large text with a four-corner outline of 1.2 px, in white (hot pink when the world is a tenth-anniversary
/// world, `WorldGen.tenthAnniversaryWorldGen && !Main.zenithWorld`: a world flag the caller sets).
#[derive(Clone, Debug)]
pub struct Header {
    pub text: Option<String>,
    pub hot_pink: bool,
    fonts: Rc<TextFonts>,
}

impl Header {
    fn draw_self(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        let text = units(self.text.as_deref().unwrap_or(""));
        let num = 1.2f32;
        let black = [0, 0, 0, 255];
        let id = FontId::DeathText;
        let o = [0.0, 0.0];
        let s = [1.0, 1.0];
        textdraw::draw_string(batch, &self.fonts, id, &text, [dims.x - num, dims.y - num], black, o, s)?;
        textdraw::draw_string(batch, &self.fonts, id, &text, [dims.x + num, dims.y - num], black, o, s)?;
        textdraw::draw_string(batch, &self.fonts, id, &text, [dims.x - num, dims.y + num], black, o, s)?;
        textdraw::draw_string(batch, &self.fonts, id, &text, [dims.x + num, dims.y + num], black, o, s)?;
        let color = if self.hot_pink { [255, 105, 180, 255] } else { [255; 4] };
        textdraw::draw_string(batch, &self.fonts, id, &text, [dims.x, dims.y], color, o, s)
    }
}

/// `Colors.InventoryDefaultColor`.
const INVENTORY_DEFAULT: Rgba = [63, 65, 151, 255];

/// `UIIconTextButton`: a grayscale panel with a title (a `UIText` child) and an optional icon at the right.
#[derive(Clone, Debug)]
pub struct IconTextButton {
    base_panel: Tex,
    icon: Option<Tex>,
    color: Rgba,
    opacity: f32,
    pub fade_from_black: f32,
    white_lerp: f32,
    hovered: bool,
    sounded_hover: bool,
    title: Option<NodeId>,
}

impl IconTextButton {
    /// `DrawSelf`: the hover sound once per hover, the spliced panel, the icon.
    pub(crate) fn draw_self(&mut self, dims: CalculatedStyle, sounds: &mut Vec<i32>, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.hovered {
            if !self.sounded_hover {
                sounds.push(SOUND_UI_HOVER);
            }
            self.sounded_hover = true;
        } else {
            self.sounded_hover = false;
        }
        let black = [0, 0, 0, 255];
        let color = self.color;
        let opacity = self.opacity;
        let m = Margins { left: 10, right: 10, top: 10, bottom: 10 };
        let panel = [dims.x as i32, dims.y as i32, dims.width as i32, dims.height as i32];
        batch.nine_slice(self.base_panel.id, self.base_panel.size, panel, m, color_mul(chat::color_lerp(black, color, self.fade_from_black), opacity))?;
        if let Some(icon) = self.icon {
            let color2 = color_mul(chat::color_lerp(color, [255; 4], self.white_lerp), opacity);
            let center_y = dims.y + dims.height * 0.5;
            let pos = [dims.x + dims.width - icon.size[0] as f32 - 5.0, center_y - (icon.size[1] as i32 / 2) as f32];
            batch.draw_at(icon.id, icon.size, None, pos, color2, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
        }
        Ok(())
    }

    fn set_color(&mut self, color: Rgba, opacity: f32) {
        self.color = color;
        self.opacity = opacity;
    }
}

/// `UIElement`'s min sizes after `MinWidth.Set(v, 0)` and `MinHeight.Set(v, 0)`, with the element's padding.
fn apply_min(tree: &mut ElementTree, id: NodeId, size: [f32; 2]) {
    let p = tree.get(id).padding;
    let e = tree.get_mut(id);
    e.min_width = StyleDimension::new(size[0] + p[0] + p[2], 0.0);
    e.min_height = StyleDimension::new(size[1] + p[1] + p[3], 0.0);
}

/// `UITextPanel.Recalculate`, `UITextBox`'s and `UIText.Recalculate`: `SetText` with the current text, then the base layout
/// (called from `ElementTree::recalculate` before the element's own layout).
pub fn before_recalculate(tree: &mut ElementTree, id: NodeId) {
    let inner_width = tree.inner_dimensions(id).width;
    let size = match &mut tree.get_mut(id).widget {
        Widget::TextPanel(t) => {
            let (s, sc, l) = (t.text.clone(), t.text_scale, t.large);
            t.set_text(&s, sc, l)
        }
        Widget::SelectablePanel(p) => {
            let (s, sc, l) = (p.panel.text.clone(), p.panel.text_scale, p.panel.large);
            p.panel.set_text(&s, sc, l)
        }
        Widget::TextBox(b) => {
            let (s, sc, l) = (b.panel.text.clone(), b.panel.text_scale, b.panel.large);
            b.set_text(&s, sc, l)
        }
        Widget::Text(t) => {
            let (s, sc, l) = (t.text.clone(), t.text_scale, t.large);
            let [w, h] = t.internal_set_text(&s, sc, l, inner_width);
            return apply_min_text(tree, id, w, h);
        }
        _ => return,
    };
    apply_min(tree, id, size);
}

/// `UIText`'s `MinWidth.Set(w + PaddingLeft + PaddingRight, 0)` and `MinHeight.Set(h + PaddingTop + PaddingBottom, 0)`.
fn apply_min_text(tree: &mut ElementTree, id: NodeId, w: f32, h: f32) {
    let wrapped_or_scaled = match &tree.get(id).widget {
        Widget::Text(t) => t.is_wrapped || t.dynamically_scale_down_to_width,
        _ => false,
    };
    let p = tree.get(id).padding;
    let e = tree.get_mut(id);
    e.min_width = StyleDimension::new(if wrapped_or_scaled { 0.0 } else { w + p[0] + p[2] }, 0.0);
    e.min_height = StyleDimension::new(h + p[1] + p[3], 0.0);
}

/// `new UITextPanel<string>(text, textScale, large)`.
pub fn new_text_panel(tree: &mut ElementTree, assets: &Assets, text: &str, text_scale: f32, large: bool) -> NodeId {
    let mut t = TextPanel::new(assets);
    let size = t.set_text(text, text_scale, large);
    let corner = t.panel.corner as f32;
    // The generic class name, as the layout dump reports it.
    let id = new_widget(tree, "UITextPanel`1", Widget::TextPanel(t));
    tree.set_padding(id, corner);
    apply_min(tree, id, size);
    id
}

/// `new UISelectableTextPanel<string>(text, textScale, large)`.
pub fn new_selectable_text_panel(tree: &mut ElementTree, assets: &Assets, text: &str, text_scale: f32, large: bool) -> NodeId {
    let mut t = TextPanel::new(assets);
    let size = t.set_text(text, text_scale, large);
    let corner = t.panel.corner as f32;
    let p = SelectablePanel {
        panel: t,
        base_panel: assets.get("Images/UI/CharCreation/PanelGrayscale"),
        hovered_border: assets.get("Images/UI/CharCreation/CategoryPanelBorder"),
        selected: false,
    };
    let id = new_widget(tree, "UISelectableTextPanel`1", Widget::SelectablePanel(p));
    tree.set_padding(id, corner);
    apply_min(tree, id, size);
    id
}

/// `new UITextBox(text, textScale, large)`: `_maxLength` 20, the cursor 0, the ticker on (vanilla's initialisers), then the
/// text is set (trimmed to 20).
pub fn new_text_box(tree: &mut ElementTree, assets: &Assets, text: &str, text_scale: f32, large: bool) -> NodeId {
    let mut b = TextBox {
        panel: TextPanel::new(assets),
        cursor: 0,
        frame_count: 0,
        max_length: 20,
        show_input_ticker: true,
        hide_self: false,
    };
    let size = b.set_text(text, text_scale, large);
    let corner = b.panel.panel.corner as f32;
    let id = new_widget(tree, "UITextBox", Widget::TextBox(b));
    tree.set_padding(id, corner);
    apply_min(tree, id, size);
    id
}

/// `new UIText(text, textScale, large)` (the `LocalizedText` constructor is the same with the resolved value).
pub fn new_ui_text(tree: &mut ElementTree, assets: &Assets, text: &str, text_scale: f32, large: bool) -> NodeId {
    let mut t = UiText::new(assets, text, text_scale, large);
    // The constructor's `IsWrapped = false` runs InternalSetText on the empty text first; the real text follows. The inner
    // width of a new element is 0.
    let [w, h] = t.internal_set_text(text, text_scale, large, 0.0);
    let id = new_widget(tree, "UIText", Widget::Text(t));
    apply_min_text(tree, id, w, h);
    id
}

/// `UIBestiaryInfoLine.SetText`'s size: `new Vector2(FontAssets.MouseText.MeasureString(text).X, 16) * textScale`.
pub(crate) fn measure_small(fonts: &TextFonts, text: &str, scale: f32) -> [f32; 2] {
    measure(fonts, text, false, scale)
}

/// `Utils.DrawBorderString` in the MouseText font, at `position` (`UIBestiaryInfoLine.DrawSelf`'s draw).
pub(crate) fn draw_border_small(fonts: &TextFonts, text: &str, position: [f32; 2], color: Rgba, scale: f32, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
    unblocked(textdraw::draw_border_string(batch, fonts, text, position, color, scale, 0.0, 0.0, -1, input)?);
    Ok(())
}

/// `UITextPanel.SetText(text, textScale, large)`.
pub fn text_panel_set_text(tree: &mut ElementTree, id: NodeId, text: &str, text_scale: f32, large: bool) {
    let size = match &mut tree.get_mut(id).widget {
        Widget::TextPanel(t) => t.set_text(text, text_scale, large),
        _ => panic!("SetText on a non-UITextPanel"),
    };
    apply_min(tree, id, size);
}

/// `UITextBox.SetText(text)` at the box's own scale and size: trims to its maximum length and sets the min size.
pub fn text_box_set_text(tree: &mut ElementTree, id: NodeId, text: &str) {
    let (sc, l) = match &tree.get(id).widget {
        Widget::TextBox(b) => (b.panel.text_scale, b.panel.large),
        _ => panic!("SetText on a non-UITextBox"),
    };
    let size = match &mut tree.get_mut(id).widget {
        Widget::TextBox(b) => b.set_text(text, sc, l),
        _ => unreachable!(),
    };
    apply_min(tree, id, size);
}

/// A `UIText` member the caller sets through a property (`SetText(string)` calls `InternalSetText`).
pub fn ui_text_set_text(tree: &mut ElementTree, id: NodeId, text: &str) {
    let inner_width = tree.inner_dimensions(id).width;
    let (sc, l) = match &tree.get(id).widget {
        Widget::Text(t) => (t.text_scale, t.large),
        _ => panic!("SetText on a non-UIText"),
    };
    let [w, h] = match &mut tree.get_mut(id).widget {
        Widget::Text(t) => t.internal_set_text(text, sc, l, inner_width),
        _ => unreachable!(),
    };
    apply_min_text(tree, id, w, h);
}

/// `UIText.IsWrapped = value`: the setter runs `InternalSetText` with the current text.
pub fn ui_text_set_wrapped(tree: &mut ElementTree, id: NodeId, wrapped: bool) {
    let inner_width = tree.inner_dimensions(id).width;
    let [w, h] = match &mut tree.get_mut(id).widget {
        Widget::Text(t) => {
            t.is_wrapped = wrapped;
            let (s, sc, l) = (t.text.clone(), t.text_scale, t.large);
            t.internal_set_text(&s, sc, l, inner_width)
        }
        _ => panic!("IsWrapped on a non-UIText"),
    };
    apply_min_text(tree, id, w, h);
}

/// `new UIHeader()` (`text` is `None`: the text is set to "") or `new UIHeader(text)`.
pub fn new_header(tree: &mut ElementTree, assets: &Assets, text: Option<&str>) -> NodeId {
    let h = Header { text: None, hot_pink: false, fonts: assets.fonts() };
    let id = new_widget(tree, "UIHeader", Widget::Header(h));
    header_set_text(tree, id, text.unwrap_or(""));
    id
}

/// `UIHeader.Text = value`: when it changes, the size is the large font's measure (pixels, no percent), then `Recalculate`.
pub fn header_set_text(tree: &mut ElementTree, id: NodeId, value: &str) {
    let size = match &mut tree.get_mut(id).widget {
        Widget::Header(h) => {
            if h.text.as_deref() == Some(value) {
                return;
            }
            h.text = Some(value.to_string());
            textdraw::measure(&h.fonts, FontId::DeathText, &units(value))
        }
        _ => panic!("Text on a non-UIHeader"),
    };
    let e = tree.get_mut(id);
    e.width = StyleDimension::new(size[0], 0.0);
    e.height = StyleDimension::new(size[1], 0.0);
    tree.recalculate(id);
}

/// `new UIIconTextButton(title, textColor, iconTexturePath, textSize, titleAlignmentX, titleWidthReduction)`: 44 by 34, the
/// panel textures, the default colour (lerped from black by `FadeFromBlack`, 1), then `SetText` when there is a title. The
/// last two arguments are not used by vanilla's constructor either.
pub fn new_icon_text_button(tree: &mut ElementTree, assets: &Assets, title: Option<&str>, text_color: Rgba, icon: Option<&str>, text_size: f32) -> NodeId {
    let mut b = IconTextButton {
        base_panel: assets.get("Images/UI/CharCreation/PanelGrayscale"),
        icon: icon.map(|p| assets.get(p)),
        color: [0; 4],
        opacity: 0.7,
        fade_from_black: 1.0,
        white_lerp: 0.7,
        hovered: false,
        sounded_hover: false,
        title: None,
    };
    b.set_color(chat::color_lerp([0, 0, 0, 255], INVENTORY_DEFAULT, b.fade_from_black), 1.0);
    let id = new_widget(tree, "UIIconTextButton", Widget::IconButton(b));
    crate::widgets::set_size(tree, id, 44.0, 34.0);
    if let Some(t) = title {
        icon_button_set_text(tree, assets, id, t, text_size, text_color);
    }
    id
}

/// `UIIconTextButton.SetText(text, textSize, color)`: the old title is removed, a new `UIText` (left aligned, centred
/// vertically, 10 px in, ignoring the mouse) is appended, and with an icon the button is sized to the title.
pub fn icon_button_set_text(tree: &mut ElementTree, assets: &Assets, id: NodeId, text: &str, text_size: f32, color: Rgba) {
    if let Widget::IconButton(b) = &tree.get(id).widget {
        if let Some(old) = b.title {
            tree.remove(old);
        }
    }
    let t = new_ui_text(tree, assets, text, text_size, false);
    {
        let e = tree.get_mut(t);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.top = StyleDimension::new(0.0, 0.0);
        e.left = StyleDimension::new(10.0, 0.0);
        e.ignores_mouse = true;
        if let Widget::Text(u) = &mut e.widget {
            u.color = color;
        }
    }
    tree.append(id, t);
    let icon = match &mut tree.get_mut(id).widget {
        Widget::IconButton(b) => {
            b.title = Some(t);
            b.icon
        }
        _ => panic!("SetText on a non-UIIconTextButton"),
    };
    if let Some(icon) = icon {
        let d = tree.dimensions(t);
        let e = tree.get_mut(id);
        e.width = StyleDimension::new(d.width + icon.size[0] as f32 + 26.0, 0.0);
        e.height = StyleDimension::new(d.height.max(icon.size[1] as f32) + 16.0, 0.0);
    }
}

/// `UIIconTextButton.MouseOver`: after the base, the hover colour and flag; `MouseOut` the default colour. The `LeftMouseDown`
/// sound is the caller's (`widgets::event_pre`).
pub(crate) fn icon_button_hover(b: &mut IconTextButton, over: bool) {
    if over {
        b.set_color(chat::color_lerp(INVENTORY_DEFAULT, [255; 4], b.white_lerp), 0.7);
        b.hovered = true;
    } else {
        b.set_color(chat::color_lerp([0, 0, 0, 255], INVENTORY_DEFAULT, b.fade_from_black), 1.0);
        b.hovered = false;
    }
}

/// `UIIconTextButton.FadeFromBlack = v`.
pub fn icon_button_set_fade(tree: &mut ElementTree, id: NodeId, v: f32) {
    if let Widget::IconButton(b) = &mut tree.get_mut(id).widget {
        b.fade_from_black = v;
    }
}

/// `UITextBox.Write(text)`, with the min sizes that `SetText` sets applied to the element.
pub fn write(tree: &mut ElementTree, id: NodeId, text: &str) {
    let size = match &mut tree.get_mut(id).widget {
        Widget::TextBox(b) => b.write(text),
        _ => panic!("Write on a non-text box"),
    };
    apply_min(tree, id, size);
}

/// `UITextBox.Backspace()`.
pub fn backspace(tree: &mut ElementTree, id: NodeId) {
    let size = match &mut tree.get_mut(id).widget {
        Widget::TextBox(b) => b.backspace(),
        _ => panic!("Backspace on a non-text box"),
    };
    if let Some(size) = size {
        apply_min(tree, id, size);
    }
}

/// `CursorLeft()` and `CursorRight()` (no size change).
pub fn cursor_left(tree: &mut ElementTree, id: NodeId) {
    if let Widget::TextBox(b) = &mut tree.get_mut(id).widget {
        if b.cursor != 0 {
            b.cursor -= 1;
        }
    }
}

pub fn cursor_right(tree: &mut ElementTree, id: NodeId) {
    if let Widget::TextBox(b) = &mut tree.get_mut(id).widget {
        if b.cursor < b.panel.text.encode_utf16().count() {
            b.cursor += 1;
        }
    }
}

/// `SetTextMaxLength(n)`.
pub fn set_text_max_length(tree: &mut ElementTree, id: NodeId, n: usize) {
    if let Widget::TextBox(b) = &mut tree.get_mut(id).widget {
        b.max_length = n;
    }
}

/// Dispatch of the draw for the text widgets (`widgets.rs` calls these with the inner rectangle).
pub(crate) fn draw_text_panel(t: &TextPanel, dims: CalculatedStyle, inner: CalculatedStyle, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
    t.draw_self(dims, inner, input, batch)
}

pub(crate) fn draw_text_box(b: &mut TextBox, dims: CalculatedStyle, inner: CalculatedStyle, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
    b.draw_self(dims, inner, input, batch)
}

pub(crate) fn draw_selectable(p: &SelectablePanel, dims: CalculatedStyle, inner: CalculatedStyle, hovering: bool, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
    p.draw_self(dims, inner, hovering, input, batch)
}

pub(crate) fn draw_ui_text(t: &UiText, inner: CalculatedStyle, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
    t.draw_self(inner, input, batch)
}

pub(crate) fn draw_header(h: &Header, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
    h.draw_self(dims, batch)
}
