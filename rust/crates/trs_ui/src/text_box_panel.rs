//! Plan 72, 10a.9 item 3 (box panels): the box of the menus' name, world name and seed fields while a text box is open.
//!
//! Vanilla opens a `UIVirtualKeyboard` (`UICharacterCreation` 1665/1676, `UIWorldCreation` 690-709) whose text is a large
//! `UITextBox` under the keyboard's label. The field of the creation screen (`UICharacterNameButton`, `creation_buttons.rs`)
//! shows the name when the box closes; while the box is open the port draws this panel over the menu: the label above, the
//! framed box (the `CategoryPanel` sliced art of the name button, at half alpha, with the 10 pixel margins), the typed text in
//! white with the input ticker (the caret) on, or the hint in gray while the text is empty (`UISearchBar`'s placeholder rule).
//! The text is cut from its end while it runs past the frame (the name button's `TrimDisplayIfOverElementDimensions`, padding
//! 0), and the typed contents are never cut. The keyboard's own keys are not drawn (decision 127: the OS keyboard).

use crate::creation_buttons::CATEGORY_PANEL;
use crate::draw::{draw_tree, Assets, DrawInput};
use crate::style::StyleDimension as SD;
use crate::text;
use crate::tree::{ElementTree, NodeId};
use crate::user_interface::UserInterface;
use crate::widgets::Widget;
use trs_render::ui::{UiBatch, UiError};

/// The width of the box (the name button's 400 pixels) and its height (40).
pub const BOX_WIDTH: f32 = 400.0;
pub const BOX_HEIGHT: f32 = 40.0;
/// The gap between the label's bottom and the frame's top.
pub const LABEL_GAP: f32 = 4.0;
/// The gray of the hint (`UISearchBar`'s placeholder colour, `128`).
pub const HINT_COLOR: [u8; 4] = [128, 128, 128, 255];
/// The text's left inset inside the frame (the name button's 10 pixels).
pub const TEXT_INSET: f32 = 10.0;

/// One open box: its UI tree, the label, the frame and the text box.
pub struct TextBoxPanel {
    pub ui: UserInterface,
    root: NodeId,
    label: NodeId,
    text: NodeId,
    /// The label as given (the menu rebuilds the panel when another box opens).
    title: String,
    /// The hint shown while the contents are empty.
    hint: String,
    /// The most units the box takes (the caller's maximum length).
    max_length: usize,
}

impl TextBoxPanel {
    /// Builds the panel centred on the screen. `title` is the label, `hint` the empty-text placeholder, `max_length` the box's limit.
    pub fn new(screen: [f32; 2], ui_scale: f32, assets: &Assets, title: &str, hint: &str, max_length: usize) -> Self {
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UITextBoxPanel");

        // The label: a text box that takes no mouse and no caret, centred above the frame.
        let label = text::new_text_box(&mut tree, assets, title, 0.8, false);
        {
            let e = tree.get_mut(label);
            e.width = SD::from_pixels(BOX_WIDTH);
            e.height = SD::from_pixels(24.0);
            e.h_align = 0.5;
            e.v_align = 0.5;
            e.top = SD::from_pixels(-(BOX_HEIGHT * 0.5 + LABEL_GAP + 12.0));
            e.ignores_mouse = true;
        }
        if let Widget::TextBox(b) = &mut tree.get_mut(label).widget {
            b.panel.panel.background_color = [0, 0, 0, 0];
            b.panel.panel.border_color = [0, 0, 0, 0];
            b.show_input_ticker = false;
        }
        tree.append(root, label);

        // The frame: the name button's sliced panel, half alpha, 10 pixel margins.
        let frame = crate::widgets::new_sliced_image(&mut tree, assets, CATEGORY_PANEL);
        {
            let e = tree.get_mut(frame);
            e.width = SD::from_pixels(BOX_WIDTH);
            e.height = SD::from_pixels(BOX_HEIGHT);
            e.h_align = 0.5;
            e.v_align = 0.5;
            e.ignores_mouse = true;
        }
        if let Widget::Sliced(s) = &mut tree.get_mut(frame).widget {
            s.left = 10;
            s.right = 10;
            s.top = 10;
            s.bottom = 10;
            s.color = [255, 255, 255, 128];
        }
        tree.append(root, frame);

        // The text box: transparent, left aligned, the caret on (the ticker), taking the frame's inner width.
        let text = text::new_text_box(&mut tree, assets, "", 0.8, true);
        {
            let e = tree.get_mut(text);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(0.0, 1.0);
            e.h_align = 0.0;
            e.v_align = 0.5;
            e.left = SD::from_pixels(TEXT_INSET);
            e.ignores_mouse = true;
        }
        if let Widget::TextBox(b) = &mut tree.get_mut(text).widget {
            b.panel.panel.background_color = [0, 0, 0, 0];
            b.panel.panel.border_color = [0, 0, 0, 0];
            b.panel.text_h_align = 0.0;
            b.show_input_ticker = true;
            b.max_length = max_length;
            b.panel.color = HINT_COLOR;
        }
        tree.append(frame, text);

        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = true;
        TextBoxPanel { ui, root, label, text, title: title.to_string(), hint: hint.to_string(), max_length }
    }

    /// The label this panel was built with.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The hint this panel was built with.
    pub fn hint(&self) -> &str {
        &self.hint
    }

    /// The box's limit.
    pub fn max_length(&self) -> usize {
        self.max_length
    }

    /// The label's text (the node's, as drawn).
    pub fn label_text(&self) -> String {
        match &self.ui.tree.get(self.label).widget {
            Widget::TextBox(b) => b.panel.text.clone(),
            _ => String::new(),
        }
    }

    /// The box's contents: the typed text in white (the caret on), or the hint in gray while empty.
    pub fn set_contents(&mut self, contents: &str) {
        let (shown, color, ticker) = if contents.is_empty() { (self.hint.as_str(), HINT_COLOR, true) } else { (contents, [255; 4], true) };
        text::text_box_set_text(&mut self.ui.tree, self.text, shown);
        if let Widget::TextBox(b) = &mut self.ui.tree.get_mut(self.text).widget {
            b.panel.color = color;
            b.show_input_ticker = ticker;
        }
        self.ui.tree.recalculate(self.root);
    }

    /// The text the box shows now (the hint or the contents).
    pub fn shown_text(&self) -> String {
        match &self.ui.tree.get(self.text).widget {
            Widget::TextBox(b) => b.panel.text.clone(),
            _ => String::new(),
        }
    }

    /// The box's colour now (the hint's gray or the contents' white).
    pub fn shown_color(&self) -> [u8; 4] {
        match &self.ui.tree.get(self.text).widget {
            Widget::TextBox(b) => b.panel.color,
            _ => [0; 4],
        }
    }

    /// Whether the caret is on (the ticker).
    pub fn caret_on(&self) -> bool {
        match &self.ui.tree.get(self.text).widget {
            Widget::TextBox(b) => b.show_input_ticker,
            _ => false,
        }
    }

    /// Draws the panel (its label, frame and box).
    pub fn draw(&mut self, input: DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        draw_tree(&mut self.ui.tree, self.root, input, batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Assets;

    /// The fixture assets of the tests: the category panel at its size (44 by 44, as the creation buttons use), and the fonts
    /// of the bestiary screen's tests (empty glyph tables).
    fn fixture_assets() -> Assets {
        let mut a = Assets::new();
        a.add(CATEGORY_PANEL, 44, 44);
        a.add("Images/UI/PanelBackground", 28, 28);
        a.add("Images/UI/PanelBorder", 28, 28);
        let fonts = crate::bestiary_screen::tests::empty_fonts(&mut a);
        a.set_fonts(fonts);
        a
    }

    #[test]
    fn the_empty_box_shows_the_hint_in_gray_with_the_caret_on() {
        let mut p = TextBoxPanel::new([1280.0, 720.0], 1.0, &fixture_assets(), "Name", "Player Name", 20);
        p.set_contents("");
        assert_eq!(p.shown_text(), "Player Name");
        assert_eq!(p.shown_color(), HINT_COLOR);
        assert!(p.caret_on());
        assert_eq!(p.title(), "Name");
        assert_eq!(p.max_length(), 20);
    }

    #[test]
    fn typed_text_is_white_and_the_hint_is_gone() {
        let mut p = TextBoxPanel::new([1280.0, 720.0], 1.0, &fixture_assets(), "World Name", "Empty", 27);
        p.set_contents("Terra");
        assert_eq!(p.shown_text(), "Terra");
        assert_eq!(p.shown_color(), [255; 4]);
        assert!(p.caret_on());
        p.set_contents("");
        assert_eq!(p.shown_text(), "Empty");
    }

    #[test]
    fn the_label_is_the_title_and_the_frame_takes_no_mouse() {
        let p = TextBoxPanel::new([1280.0, 720.0], 1.0, &fixture_assets(), "Seed", "", 0);
        assert_eq!(p.label_text(), "Seed");
        assert!(p.ui.tree.get(p.text).ignores_mouse);
    }
}
