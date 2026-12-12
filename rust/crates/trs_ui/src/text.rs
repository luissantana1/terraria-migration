//! `UITextPanel<string>` and `UITextBox` (plan 70, 8b3b slice 3), ported 1:1 where they do not need the font.
//!
//! Text measure and text drawing are the font's (`FontAssets.MouseText`, `Utils.DrawBorderString`), which is 8b4. Empty text
//! has no glyphs: its width is 0 and its line height is the constant 16 (or 32 when large) times the scale, so an empty
//! panel is laid out and drawn as vanilla does. Any non-empty text stops with "blocked on 8b4" rather than guess glyph output.
//! The IME composition (`Platform.Get<IImeService>`) is empty headless; its input is 8g4b.
//!
//! Vanilla order kept: `UITextPanel.Recalculate` runs `SetText` (which sets `MinWidth` and `MinHeight`) before the base
//! layout. The box's `_maxLength` is 20 when its text is first set (the probe measured "abc" kept in a new box, width 51).

use trs_render::ui::{UiBatch, UiError};

use crate::draw::Assets;
use crate::style::{CalculatedStyle, StyleDimension};
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{make_panel, new_widget, Panel, Widget};

const BLOCKED: &str = "blocked on 8b4 (font measure and text drawing)";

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

/// The font's `MeasureString(text)` of the X axis, times the scale, and the line height: `Vector2(X, large ? 32 : 16) * scale`.
fn measure(text: &str, large: bool, scale: f32) -> [f32; 2] {
    let x = if text.is_empty() { 0.0 } else { panic!("UITextPanel: text measure {BLOCKED}") };
    [x * scale, (if large { 32.0 } else { 16.0 }) * scale]
}

/// `Utils.DrawBorderString` / `DrawBorderStringBig`: nothing for empty text (no glyphs).
fn draw_text(text: &str) {
    if !text.is_empty() {
        panic!("UITextPanel: text drawing {BLOCKED}");
    }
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
        }
    }

    /// `UITextPanel.SetText(text, textScale, large)` without the min sizes (the caller applies them, `apply_min`).
    fn set_text(&mut self, text: &str, text_scale: f32, large: bool) -> [f32; 2] {
        self.text = text.to_string();
        self.text_scale = text_scale;
        self.large = large;
        self.text_size = measure(text, large, text_scale);
        self.text_size
    }

    /// `TextDrawPosition`: the inner rectangle's position, the text centred by `TextHAlign`, lifted by the line's offset.
    fn text_draw_position(&self, inner: CalculatedStyle) -> [f32; 2] {
        let x = inner.x + (inner.width - self.text_size[0]) * self.text_h_align;
        let s = self.text_scale;
        let y = if self.large { inner.y - 10.0 * s * s } else { inner.y - 2.0 * s };
        [x, y]
    }

    /// `UITextPanel.DrawSelf`: the panel if `DrawPanel`, then the text (asterisks when `HideContents`).
    fn draw_self(&self, dims: CalculatedStyle, inner: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.draw_panel {
            self.panel.draw_self(dims, batch)?;
        }
        self.draw_text_contents(inner);
        Ok(())
    }

    fn draw_text_contents(&self, inner: CalculatedStyle) {
        let text = if self.hide_contents { "*".repeat(self.text.encode_utf16().count()) } else { self.text.clone() };
        let _position = self.text_draw_position(inner);
        draw_text(&text);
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
    /// composition (empty headless) and the blinking bar every 40 frames, its first 20 frames shown.
    fn draw_self(&mut self, dims: CalculatedStyle, inner: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.hide_self {
            return Ok(());
        }
        self.cursor = self.panel.text.encode_utf16().count();
        self.panel.draw_self(dims, inner, batch)?;
        if !self.show_input_ticker {
            return Ok(());
        }
        self.frame_count = (self.frame_count + 1) % 40;
        if self.frame_count <= 20 {
            let prefix: Vec<u16> = self.panel.text.encode_utf16().take(self.cursor).collect();
            let prefix = String::from_utf16_lossy(&prefix);
            let mx = measure(&prefix, self.panel.large, self.panel.text_scale)[0];
            let _ = mx;
            draw_text("|");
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

/// `UIElement`'s min sizes after `MinWidth.Set(v, 0)` and `MinHeight.Set(v, 0)`, with the element's padding.
fn apply_min(tree: &mut ElementTree, id: NodeId, size: [f32; 2]) {
    let p = tree.get(id).padding;
    let e = tree.get_mut(id);
    e.min_width = StyleDimension::new(size[0] + p[0] + p[2], 0.0);
    e.min_height = StyleDimension::new(size[1] + p[1] + p[3], 0.0);
}

/// `UITextPanel.Recalculate` and `UITextBox`'s: `SetText` with the current text, then the base layout (called from
/// `ElementTree::recalculate` before the element's own layout).
pub fn before_recalculate(tree: &mut ElementTree, id: NodeId) {
    let size = match &mut tree.get_mut(id).widget {
        Widget::TextPanel(t) => {
            let (s, sc, l) = (t.text.clone(), t.text_scale, t.large);
            t.set_text(&s, sc, l)
        }
        Widget::TextBox(b) => {
            let (s, sc, l) = (b.panel.text.clone(), b.panel.text_scale, b.panel.large);
            b.set_text(&s, sc, l)
        }
        _ => return,
    };
    apply_min(tree, id, size);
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
pub(crate) fn draw_text_panel(t: &TextPanel, dims: CalculatedStyle, inner: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
    t.draw_self(dims, inner, batch)
}

pub(crate) fn draw_text_box(b: &mut TextBox, dims: CalculatedStyle, inner: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
    b.draw_self(dims, inner, batch)
}
