//! The page on which the menus ask for a name or a seed (`UIVirtualKeyboard`, GameContent/UI/States/UIVirtualKeyboard.cs, without a gamepad:
//! `outerLayer2`). It takes the place of the screen that opened it (`Main.MenuUI.SetState`): the label, the text with its caret, Submit and
//! Cancel. The keys of the on-screen keyboard are only for a gamepad (decision 127). The typed text is the caller's.

use crate::draw::{draw_tree, Assets, DrawInput};
use crate::input::MouseKind;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::tree::{ElementTree, NodeId};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};
use trs_render::ui::{UiBatch, UiError};

const SILVER: [u8; 4] = [192, 192, 192, 255];
const WHITE: [u8; 4] = [255; 4];
/// The texts are `num4` wide, and the buttons' part begins at `num2`.
const WIDTH: f32 = 516.0;
const TOP: f32 = 270.0;
/// Without the keyboard everything moves down (`DrawSelf`).
const DOWN: f32 = 50.0;

const AT_REST: FrameInput = FrameInput { mouse: [0.0; 2], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamingOut {
    Submit,
    Cancel,
}

pub struct TextBoxPanel {
    pub ui: UserInterface,
    root: NodeId,
    label: NodeId,
    text: NodeId,
    submit: NodeId,
    cancel: NodeId,
    title: String,
    max_length: usize,
    allow_empty: bool,
}

/// Its words: `labelText`, `UI.Submit`, `UI.Cancel`.
pub struct NamingWords<'a> {
    pub title: &'a str,
    pub submit: &'a str,
    pub cancel: &'a str,
}

impl TextBoxPanel {
    pub fn new(screen: [f32; 2], ui_scale: f32, assets: &Assets, words: NamingWords, max_length: usize, allow_empty: bool) -> Self {
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIVirtualKeyboard");

        let text = text::new_text_box(&mut tree, assets, "", 0.78, true);
        let e = tree.get_mut(text);
        (e.h_align, e.width, e.height, e.top) = (0.5, SD::from_pixels(WIDTH), SD::from_pixels(37.0), SD::from_pixels(TOP - 60.0 + DOWN));
        if let Widget::TextBox(b) = &mut tree.get_mut(text).widget {
            (b.panel.panel.background_color, b.panel.panel.border_color) = ([0; 4], [0; 4]);
            b.max_length = max_length;
        }
        tree.append(root, text);

        let label = text::new_ui_text(&mut tree, assets, words.title, 0.75, true);
        let e = tree.get_mut(label);
        (e.h_align, e.width, e.height, e.top) = (0.5, SD::from_pixels(WIDTH), SD::from_pixels(37.0), SD::from_pixels(TOP - 91.0 + DOWN));
        tree.append(root, label);

        let outer = widgets::new_widget(&mut tree, "UIElement", Widget::Plain);
        let e = tree.get_mut(outer);
        (e.h_align, e.width, e.height, e.top) = (0.5, SD::from_pixels(WIDTH + 24.0), SD::from_pixels(266.0), SD::from_pixels(TOP));
        tree.append(root, outer);
        let mut button = |words: &str, top: f32| {
            let b = text::new_text_panel(&mut tree, assets, words, 0.72, true);
            let e = tree.get_mut(b);
            (e.h_align, e.width, e.height, e.top) = (0.5, SD::new(0.0, 0.4), SD::from_pixels(60.0), SD::from_pixels(top));
            e.listens |= [MouseKind::MouseOver, MouseKind::MouseOut, MouseKind::LeftClick].iter().fold(0, |b, k| b | k.bit());
            if let Widget::TextPanel(t) = &mut tree.get_mut(b).widget {
                (t.color, t.draw_panel) = (SILVER, false);
            }
            tree.append(outer, b);
            b
        };
        let (submit, cancel) = (button(words.submit, 50.0), button(words.cancel, 114.0));
        let e = tree.get_mut(submit);
        (e.padding[0], e.padding[2]) = (0.0, 0.0);

        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = true;
        ui.set_state(Some(root), &AT_REST);
        TextBoxPanel { ui, root, label, text, submit, cancel, title: words.title.into(), max_length, allow_empty }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn max_length(&self) -> usize {
        self.max_length
    }

    /// `TextIsValidForSubmit`.
    pub fn can_submit(contents: &str, allow_empty: bool) -> bool {
        allow_empty || !contents.trim().is_empty()
    }

    /// The typed text, and the colour of the light outside (`tileColor.R`). A text wider than the page keeps its end in sight.
    pub fn set_contents(&mut self, contents: &str, tile_red: u8) {
        let t = &mut self.ui.tree;
        text::text_box_set_text(t, self.text, contents);
        t.recalculate(self.root);
        let wide = t.outer_dimensions(self.text).width > t.inner_dimensions(self.root).width;
        t.get_mut(self.text).h_align = if wide { 1.0 } else { 0.5 };
        let light = ((255 + u32::from(tile_red) * 2) / 3) as f32;
        let c = (255.0 + (light - 255.0) * 0.2) as u8;
        if let Widget::TextBox(b) = &mut t.get_mut(self.text).widget {
            b.panel.color = [c, c, c, 255];
        }
        if let Widget::Text(b) = &mut t.get_mut(self.label).widget {
            b.color = [c, c, c, 255];
        }
        t.recalculate(self.root);
    }

    pub fn shown_text(&self) -> String {
        match &self.ui.tree.get(self.text).widget {
            Widget::TextBox(b) => b.panel.text.clone(),
            _ => String::new(),
        }
    }

    /// The mouse on the two buttons.
    pub fn update(&mut self, input: &FrameInput) -> Option<NamingOut> {
        self.ui.events.clear();
        self.ui.update(input);
        let mut out = None;
        for ev in std::mem::take(&mut self.ui.events) {
            let b = ev.listening;
            if b != self.submit && b != self.cancel {
                continue;
            }
            match ev.kind {
                MouseKind::MouseOver | MouseKind::MouseOut => {
                    let over = ev.kind == MouseKind::MouseOver;
                    let words = match &self.ui.tree.get(b).widget {
                        Widget::TextPanel(t) => t.text.clone(),
                        _ => continue,
                    };
                    text::text_panel_set_text(&mut self.ui.tree, b, &words, if over { 0.85 } else { 0.72 }, true);
                    if let Widget::TextPanel(t) = &mut self.ui.tree.get_mut(b).widget {
                        t.color = if over { WHITE } else { SILVER };
                    }
                    self.ui.tree.recalculate(b);
                    if over {
                        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
                    }
                }
                MouseKind::LeftClick if b == self.cancel => {
                    self.ui.tree.sounds.push(11);
                    out = Some(NamingOut::Cancel);
                }
                MouseKind::LeftClick if Self::can_submit(&self.shown_text(), self.allow_empty) => {
                    self.ui.tree.sounds.push(10);
                    out = Some(NamingOut::Submit);
                }
                _ => {}
            }
        }
        out
    }

    pub fn draw(&mut self, input: DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        draw_tree(&mut self.ui.tree, self.root, input, batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(allow_empty: bool) -> TextBoxPanel {
        let mut a = Assets::new();
        a.add("Images/UI/PanelBackground", 28, 28);
        a.add("Images/UI/PanelBorder", 28, 28);
        let fonts = crate::bestiary_screen::tests::empty_fonts(&mut a);
        a.set_fonts(fonts);
        TextBoxPanel::new([1280.0, 720.0], 1.0, &a, NamingWords { title: "Name", submit: "Submit", cancel: "Cancel" }, 20, allow_empty)
    }

    /// Without a gamepad: the label at 229, the text at 260, the buttons at 270 + 50 and 270 + 114, all in the middle.
    #[test]
    fn it_lies_where_vanilla_has_it() {
        let p = page(true);
        let d = |id| {
            let d = p.ui.tree.dimensions(id);
            (d.x, d.y, d.width, d.height)
        };
        assert_eq!(d(p.label), (382.0, 229.0, 516.0, 37.0));
        // `UITextPanel.SetText`: at least a line of 0.78 and its padding.
        assert_eq!(d(p.text), (382.0, 260.0, 516.0, 48.96));
        assert_eq!(d(p.submit), (532.0, 320.0, 216.0, 60.0));
        assert_eq!(d(p.cancel), (532.0, 384.0, 216.0, 60.0));
    }

    /// Long enough after the page opened: it takes no click for its first 200 ms.
    fn click(p: &mut TextBoxPanel, y: f32) -> Option<NamingOut> {
        let at = |left| FrameInput { mouse: [640.0, y], left, total_ms: 1000.0, elapsed_ms: 250.0, ..AT_REST };
        [false, true, false].into_iter().filter_map(|l| p.update(&at(l))).last()
    }

    #[test]
    fn the_buttons_answer_and_an_empty_name_is_not_taken_where_one_is_needed() {
        let mut p = page(false);
        p.set_contents("", 255);
        assert_eq!(click(&mut p, 350.0), None);
        p.set_contents("Ann", 255);
        assert_eq!((p.shown_text().as_str(), click(&mut p, 350.0)), ("Ann", Some(NamingOut::Submit)));
        assert_eq!(click(&mut p, 414.0), Some(NamingOut::Cancel));
        assert_eq!(p.ui.tree.sounds, [12, 10, 12, 11]);
        assert_eq!(click(&mut page(true), 350.0), Some(NamingOut::Submit));
    }
}
