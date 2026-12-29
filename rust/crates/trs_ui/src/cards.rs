//! Plan 82, 14e-1: the pages of the Mods menu, which vanilla does not have: a title, a list of cards with a text and buttons each, and buttons under the
//! list. They look like vanilla's lists of characters and worlds (`world_select`). A question or a message is one card.

use crate::bestiary_info::FANCY_MOUSE_OVER;
use crate::bestiary_screen::set_panel_colors;
use crate::draw::{color_mul, draw_tree, Assets, DrawInput};
use crate::input::MouseKind;
use crate::list;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::textdraw::TextFonts;
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};
use trs_render::ui::{UiBatch, UiError};

pub const WHITE: [u8; 4] = [255; 4];
pub const GREY: [u8; 4] = [170, 170, 180, 255];
pub const GREEN: [u8; 4] = [120, 220, 120, 255];
pub const RED: [u8; 4] = [255, 120, 110, 255];
pub const GOLD: [u8; 4] = [255, 231, 69, 255];
const LINE: f32 = 22.0;
const TEXT: f32 = 0.9;
const BUTTON: f32 = 32.0;
/// The search field with the space under it.
pub(crate) const SEARCH: f32 = 42.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub title: String,
    /// At the right of the title.
    pub state: (String, [u8; 4]),
    pub lines: Vec<(String, [u8; 4])>,
    pub buttons: Vec<String>,
    /// A bar to drag beside the buttons, from 0 to 1.
    pub slider: Option<f32>,
    /// The state is being written: the blinking line stands behind it.
    pub writes: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub title: String,
    pub cards: Vec<Card>,
    /// One or two in a row; the first row is as large as vanilla's Back and New, a second one is small.
    pub buttons: Vec<String>,
    /// The text of a search field over the list; the caller has the keys and builds the page anew.
    pub search: Option<String>,
    /// A key is waited for: nothing that is typed goes to the search.
    pub waits: bool,
    /// Over a world: there is no title picture above it.
    pub in_game: bool,
    /// The bar of the world creation over the list.
    pub progress: Option<Progress>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// How much is done, 0 to 1: of the whole, and of the step it is at.
    pub part: [f32; 2],
    /// Over the bar, between the two numbers, as the world creation says it.
    pub step: String,
    /// Under that: what it is at within the step.
    pub doing: String,
}

impl Progress {
    fn says(&self) -> String {
        format!("{:.0}% - {} - {:.0}%", self.part[0].min(1.0) * 100.0, self.step, self.part[1].min(1.0) * 100.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardsOut {
    /// The button of a card: the card, and which of its buttons.
    Card(usize, usize),
    Button(usize),
    /// The bar of a card is where, and whether it was let go there.
    Slide(usize, f32, bool),
}

/// The bar, what is moved on it, and the text it changes.
struct Slider {
    card: usize,
    bar: NodeId,
    knob: NodeId,
    says: NodeId,
    at: f32,
}
/// The room for the bar of the world creation (612 by 70, its lower piece hangs out) and the two lines over it.
const PROGRESS: f32 = 154.0;
const BAR_TOP: f32 = 50.0;
/// Vanilla's bar has its ends this far in.
const ENDS: f32 = 5.0;

pub struct CardsScreen {
    pub ui: UserInterface,
    root: NodeId,
    list: NodeId,
    scrollbar: NodeId,
    buttons: Vec<(NodeId, CardsOut)>,
    caret: Option<Caret>,
    /// The bar, the line with the step, and the one under that.
    progress: Option<[NodeId; 3]>,
    sliders: Vec<Slider>,
    /// The one that is held, and whether the button was down before.
    held: Option<usize>,
    down: bool,
}

/// The line in the search field. It has the keys as long as the page is open, so the line always blinks.
pub(crate) struct Caret {
    pub(crate) field: NodeId,
    pub(crate) line: NodeId,
    pub(crate) ms: f64,
}

impl Caret {
    /// `on`: what is typed goes there.
    pub(crate) fn tick(&mut self, tree: &mut ElementTree, input: &FrameInput, on: bool) {
        let d = tree.dimensions(self.field);
        let on_it = input.left && (d.x..d.x + d.width).contains(&input.mouse[0]) && (d.y..d.y + d.height).contains(&input.mouse[1]);
        self.ms = if on_it { 0.0 } else { (self.ms + input.elapsed_ms) % (2.0 * BLINK) };
        text::ui_text_set_text(tree, self.line, if on && self.ms < BLINK { "|" } else { "" });
    }
}

/// The time it is there, and then not; from the last key or click on.
const BLINK: f64 = 530.0;

fn at_rest() -> ([u8; 4], [u8; 4]) {
    (color_mul([63, 82, 151, 255], 0.7), [0, 0, 0, 255])
}

/// The text in lines of at most `width`; a word that is longer is cut.
fn wrap(fonts: &TextFonts, s: &str, width: f32) -> Vec<String> {
    let fits = |t: &str| text::measure_small(fonts, t, TEXT)[0] <= width;
    let mut all = vec![];
    for part in s.lines() {
        let mut line = String::new();
        for word in part.split_whitespace() {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if fits(&longer) {
                line = longer;
                continue;
            }
            if !line.is_empty() {
                all.push(std::mem::take(&mut line));
            }
            for c in word.chars() {
                line.push(c);
                if !fits(&line) && line.chars().count() > 1 {
                    line.pop();
                    all.push(std::mem::replace(&mut line, c.to_string()));
                }
            }
        }
        all.push(line);
    }
    all
}

fn button(tree: &mut ElementTree, assets: &Assets, words: &str, scale: f32, large: bool) -> NodeId {
    let b = text::new_text_panel(tree, assets, words, scale, large);
    tree.get_mut(b).listens |= [MouseKind::MouseOver, MouseKind::MouseOut, MouseKind::LeftClick].iter().fold(0, |n, k| n | k.bit());
    b
}

pub(crate) fn words(tree: &mut ElementTree, assets: &Assets, words: &str, scale: f32, color: [u8; 4]) -> NodeId {
    let t = text::new_ui_text(tree, assets, words, scale, false);
    if let Widget::Text(w) = &mut tree.get_mut(t).widget {
        w.color = color;
    }
    t
}

/// The field, its text, and the line where the next letter goes.
pub(crate) fn search_field(tree: &mut ElementTree, assets: &Assets, search: &str) -> [NodeId; 3] {
    let field = widgets::new_panel(tree, assets, None);
    let e = tree.get_mut(field);
    (e.width, e.height) = (SD::new(0.0, 1.0), SD::from_pixels(SEARCH - 6.0));
    e.padding = [10.0, 9.0, 10.0, 5.0];
    set_panel_colors(tree, field, color_mul([63, 82, 151, 255], 0.7), [150, 165, 215, 255]);
    let t = words(tree, assets, "", TEXT, WHITE);
    tree.append(field, t);
    let line = words(tree, assets, "|", TEXT, WHITE);
    tree.append(field, line);
    say_search(tree, assets, [field, t, line], search);
    [field, t, line]
}
/// Another text in the field.
pub(crate) fn say_search(tree: &mut ElementTree, assets: &Assets, [_, t, line]: [NodeId; 3], search: &str) {
    let (says, color) = if search.is_empty() { ("Type to search", GREY) } else { (search, WHITE) };
    text::ui_text_set_text(tree, t, says);
    if let Widget::Text(w) = &mut tree.get_mut(t).widget {
        w.color = color;
    }
    // The hint begins behind the line.
    tree.get_mut(t).left = SD::from_pixels(if search.is_empty() { 5.0 } else { 0.0 });
    let after = if search.is_empty() { -2.0 } else { text::measure_small(&assets.fonts(), search, TEXT)[0] };
    tree.get_mut(line).left = SD::from_pixels(after);
}

/// The button under the two of a list of vanilla ("Copy one from vanilla").
pub fn button_below(tree: &mut ElementTree, assets: &Assets, outer: NodeId, label: &str) -> NodeId {
    let b = button(tree, assets, label, 0.45, true);
    let e = tree.get_mut(b);
    (e.width, e.height, e.v_align) = (SD::new(0.0, 1.0), SD::from_pixels(38.0), 1.0);
    // Its text lies in the middle of the lower height.
    (e.padding[1], e.padding[3]) = (8.0, 8.0);
    tree.append(outer, b);
    b
}

/// The look of a button under the mouse, with vanilla's sound.
pub fn hover(tree: &mut ElementTree, b: NodeId, kind: MouseKind) {
    match kind {
        MouseKind::MouseOver => {
            tree.sounds.push(widgets::SOUND_UI_HOVER);
            set_panel_colors(tree, b, [73, 94, 171, 255], FANCY_MOUSE_OVER);
        }
        MouseKind::MouseOut => {
            let (back, border) = at_rest();
            set_panel_colors(tree, b, back, border);
        }
        _ => {}
    }
}

impl CardsScreen {
    pub fn new(screen: [f32; 2], ui_scale: f32, assets: &Assets, page: &Page, input: &FrameInput) -> Self {
        let fonts = assets.fonts();
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIMods");
        // Rows of buttons; there is room for two.
        let rows = page.buttons.len().div_ceil(2).max(2);
        let outer = tree.new_element("UIElement", KIND_ELEMENT);
        let e = tree.get_mut(outer);
        (e.width, e.max_width, e.h_align) = (SD::new(0.0, 0.8), SD::from_pixels(650.0), 0.5);
        let top = if page.in_game { 120.0 } else { 220.0 };
        (e.top, e.height) = (SD::from_pixels(top), SD::new(-top, 1.0));
        tree.append(root, outer);
        let container = widgets::new_panel(&mut tree, assets, None);
        let e = tree.get_mut(container);
        (e.width, e.height) = (SD::new(0.0, 1.0), SD::new(-110.0 - 45.0 * (rows - 2) as f32, 1.0));
        set_panel_colors(&mut tree, container, color_mul([33, 43, 79, 255], 0.8), [0, 0, 0, 255]);
        tree.append(outer, container);
        let list = list::new_list(&mut tree, "UIList");
        let e = tree.get_mut(list);
        (e.width, e.height) = (SD::new(-25.0, 1.0), SD::new(0.0, 1.0));
        list::configure(&mut tree, list, 5.0, true);
        let mut caret = None;
        if let Some(search) = &page.search {
            let [field, _, line] = search_field(&mut tree, assets, search);
            // The keys go to the number that is written, or are waited for.
            if page.waits || page.cards.iter().any(|c| c.writes) {
                tree.remove(line);
            } else {
                caret = Some(Caret { field, line, ms: 0.0 });
            }
            tree.append(container, field);
            let e = tree.get_mut(list);
            (e.top, e.height) = (SD::from_pixels(SEARCH), SD::new(-SEARCH, 1.0));
        }
        let progress = page.progress.as_ref().map(|p| {
            let bar = widgets::new_widget(&mut tree, "UIGenProgressBar", Widget::GenProgressBar(crate::world_load::GenProgressBar::new(assets)));
            widgets::set_size(&mut tree, bar, 612.0, 70.0);
            let e = tree.get_mut(bar);
            (e.h_align, e.top) = (0.5, SD::from_pixels(BAR_TOP));
            tree.append(container, bar);
            let mut said = |words: &str, scale: f32, top: f32, color: [u8; 4]| {
                let t = text::new_ui_text(&mut tree, assets, words, scale, false);
                if let Widget::Text(w) = &mut tree.get_mut(t).widget {
                    w.color = color;
                }
                let e = tree.get_mut(t);
                (e.h_align, e.top) = (0.5, SD::from_pixels(top));
                tree.append(container, t);
                t
            };
            let (step, doing) = (said(&p.says(), 1.0, 4.0, WHITE), said(&p.doing, 0.8, 30.0, GREY));
            let e = tree.get_mut(list);
            (e.top, e.height) = (SD::from_pixels(PROGRESS), SD::new(-PROGRESS, 1.0));
            [bar, step, doing]
        });
        tree.append(container, list);
        let scrollbar = widgets::new_scrollbar(&mut tree, assets, false);
        let e = tree.get_mut(scrollbar);
        (e.height, e.h_align) = (SD::new(0.0, 1.0), 1.0);
        if page.search.is_some() {
            (e.top, e.height) = (SD::from_pixels(SEARCH), SD::new(-SEARCH, 1.0));
        }
        if progress.is_some() {
            (e.top, e.height) = (SD::from_pixels(PROGRESS), SD::new(-PROGRESS, 1.0));
        }
        list::set_scrollbar(&mut tree, list, scrollbar);
        tree.append(container, scrollbar);

        let title = text::new_text_panel(&mut tree, assets, &page.title, 0.8, true);
        let e = tree.get_mut(title);
        (e.h_align, e.top) = (0.5, SD::from_pixels(-40.0));
        tree.set_padding(title, 15.0);
        set_panel_colors(&mut tree, title, [73, 94, 171, 255], [0, 0, 0, 255]);
        tree.append(outer, title);

        let mut buttons = vec![];
        for (row, two) in page.buttons.chunks(2).enumerate() {
            for (n, label) in two.iter().enumerate() {
                let b = button(&mut tree, assets, label, if row == 0 { 0.7 } else { 0.45 }, true);
                let e = tree.get_mut(b);
                e.width = if two.len() == 1 { SD::new(0.0, 1.0) } else { SD::new(-10.0, 0.5) };
                (e.v_align, e.h_align) = (1.0, n as f32);
                if row == 0 {
                    (e.height, e.top) = (SD::from_pixels(50.0), SD::from_pixels(-45.0 * (rows - 1) as f32));
                } else {
                    (e.height, e.top) = (SD::from_pixels(38.0), SD::from_pixels(-45.0 * (rows - 1 - row) as f32));
                    (e.padding[1], e.padding[3]) = (8.0, 8.0);
                }
                tree.append(outer, b);
                buttons.push((b, CardsOut::Button(row * 2 + n)));
            }
        }

        tree.recalculate(root);
        // The list has the room for the scroll bar kept free, so the width does not depend on it.
        let width = tree.inner_dimensions(container).width - 25.0 - 20.0;
        let mut sliders = vec![];
        for (i, c) in page.cards.iter().enumerate() {
            let card = widgets::new_panel(&mut tree, assets, None);
            tree.set_padding(card, 10.0);
            let mut y = 0.0;
            if !c.title.is_empty() {
                let t = words(&mut tree, assets, &c.title, 1.1, WHITE);
                tree.append(card, t);
                let s = words(&mut tree, assets, &c.state.0, 1.0, c.state.1);
                tree.get_mut(s).h_align = 1.0;
                tree.append(card, s);
                if c.writes {
                    tree.get_mut(s).margin[2] = 8.0;
                    let line = words(&mut tree, assets, "|", 1.0, c.state.1);
                    let e = tree.get_mut(line);
                    (e.h_align, e.width) = (1.0, SD::from_pixels(6.0));
                    tree.append(card, line);
                    caret = Some(Caret { field: card, line, ms: 0.0 });
                }
                if let Some(at) = c.slider {
                    let bar = widgets::new_image(&mut tree, assets, "Images/ColorBar");
                    let knob = widgets::new_image(&mut tree, assets, "Images/ColorSlider");
                    sliders.push(Slider { card: i, bar, knob, says: s, at });
                }
                y += 28.0;
            }
            for (line, color) in c.lines.iter().flat_map(|(l, color)| wrap(&fonts, l, width).into_iter().map(move |l| (l, *color))) {
                let t = words(&mut tree, assets, &line, TEXT, color);
                tree.get_mut(t).top = SD::from_pixels(y);
                tree.append(card, t);
                y += LINE;
            }
            if !c.buttons.is_empty() {
                y += 4.0;
                let mut x = 0.0;
                for (n, label) in c.buttons.iter().enumerate() {
                    let b = button(&mut tree, assets, label, 0.9, false);
                    let wide = text::measure_small(&fonts, label, 0.9)[0] + 28.0;
                    let e = tree.get_mut(b);
                    (e.left, e.top) = (SD::from_pixels(x), SD::from_pixels(y));
                    (e.width, e.height) = (SD::from_pixels(wide), SD::from_pixels(BUTTON));
                    (e.padding[1], e.padding[3]) = (7.0, 5.0);
                    tree.append(card, b);
                    buttons.push((b, CardsOut::Card(i, n)));
                    x += wide + 8.0;
                }
                if let Some(s) = sliders.last().filter(|s| s.card == i) {
                    let e = tree.get_mut(s.bar);
                    let (w, h) = (e.width.pixels, e.height.pixels);
                    (e.left, e.top) = (SD::from_pixels(x + 14.0), SD::from_pixels(y + (BUTTON - h) / 2.0));
                    tree.append(card, s.bar);
                    let e = tree.get_mut(s.knob);
                    let (kw, kh) = (e.width.pixels, e.height.pixels);
                    (e.left, e.top) = (SD::from_pixels(ENDS + (w - 2.0 * ENDS) * s.at - kw / 2.0), SD::from_pixels((h - kh) / 2.0));
                    // From black to white, as vanilla's bars (`DrawValueBar`).
                    let shade = tree.new_element("Shade", KIND_ELEMENT);
                    let blip = assets.get("Images/ColorBlip");
                    let mut fill = trs_render::Sprite::image(blip.id, 5.0, 4.0, blip.size[0] as f32, blip.size[1] as f32);
                    fill.dst[2] = w - 11.0;
                    fill.corners = Some([[0.0, 0.0, 0.0, 1.0], [1.0; 4], [0.0, 0.0, 0.0, 1.0], [1.0; 4]]);
                    tree.get_mut(shade).widget = Widget::Pictures(vec![fill]);
                    tree.append(s.bar, shade);
                    tree.append(s.bar, s.knob);
                }
                y += BUTTON;
            }
            let e = tree.get_mut(card);
            (e.width, e.height) = (SD::new(0.0, 1.0), SD::from_pixels(y + 20.0));
            list::add(&mut tree, list, card);
        }
        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = true;
        ui.set_state(Some(root), input);
        let mut s = CardsScreen { ui, root, list, scrollbar, buttons, caret, progress, sliders, held: None, down: input.left };
        s.set_progress(page.progress.as_ref().unwrap_or(&Progress::default()));
        s
    }

    /// Moves the bar and changes its words; the page stays, so its buttons can be pressed all the time.
    pub fn set_progress(&mut self, p: &Progress) {
        let Some([bar, step, doing]) = self.progress else { return };
        if let Widget::GenProgressBar(b) = &mut self.ui.tree.get_mut(bar).widget {
            b.set_progress(p.part[0].clamp(0.0, 1.0), p.part[1].clamp(0.0, 1.0));
        }
        for (line, words) in [(step, p.says().as_str()), (doing, p.doing.as_str())] {
            text::ui_text_set_text(&mut self.ui.tree, line, words);
            self.ui.tree.recalculate(line);
        }
    }

    /// How far down the list is, for a page that is built anew.
    pub fn scrolled(&self) -> f32 {
        match &self.ui.tree.get(self.scrollbar).widget {
            Widget::Scrollbar(s) => s.view_position,
            _ => 0.0,
        }
    }
    pub fn scroll_to(&mut self, at: f32) {
        list::update_scrollbar(&mut self.ui.tree, self.list);
        if let Widget::Scrollbar(s) = &mut self.ui.tree.get_mut(self.scrollbar).widget {
            s.set_view_position(at);
        }
    }

    /// The first button pressed in this frame. The caller plays the click's sound, which depends on what it does.
    pub fn update(&mut self, input: &FrameInput) -> Option<CardsOut> {
        self.ui.events.clear();
        // The wheel moves the list wherever the mouse is: there is nothing else to move.
        if input.scroll != 0 {
            list::scroll_wheel_own(&mut self.ui.tree, self.list, input.scroll);
        }
        self.ui.update(&FrameInput { scroll: 0, ..*input });
        if let Some(c) = &mut self.caret {
            c.tick(&mut self.ui.tree, input, true);
        }
        let mut out = self.slide(input);
        for ev in std::mem::take(&mut self.ui.events) {
            let Some(&(b, what)) = self.buttons.iter().find(|b| b.0 == ev.listening) else { continue };
            hover(&mut self.ui.tree, b, ev.kind);
            if ev.kind == MouseKind::LeftClick {
                out = out.or(Some(what));
            }
        }
        out
    }

    /// The bar that is held goes with the mouse, wherever that is.
    fn slide(&mut self, input: &FrameInput) -> Option<CardsOut> {
        let fresh = !std::mem::replace(&mut self.down, input.left) && input.left;
        let tree = &mut self.ui.tree;
        let l = tree.dimensions(self.list);
        let on = |d: crate::style::CalculatedStyle, by: f32| (d.x - by..d.x + d.width + by).contains(&input.mouse[0]) && (d.y - by..d.y + d.height + by).contains(&input.mouse[1]);
        if fresh && on(l, 0.0) {
            self.held = self.sliders.iter().position(|s| on(tree.dimensions(s.bar), 4.0));
        }
        let s = &mut self.sliders[self.held?];
        let (d, half) = (tree.dimensions(s.bar), tree.get(s.knob).width.pixels / 2.0);
        if !input.left {
            self.held = None;
            return Some(CardsOut::Slide(s.card, s.at, true));
        }
        let at = ((input.mouse[0] - d.x - ENDS) / (d.width - 2.0 * ENDS)).clamp(0.0, 1.0);
        if at == s.at && !fresh {
            return None;
        }
        s.at = at;
        tree.get_mut(s.knob).left = SD::from_pixels(ENDS + (d.width - 2.0 * ENDS) * at - half);
        tree.recalculate(s.bar);
        Some(CardsOut::Slide(s.card, at, false))
    }
    /// What a card with a bar says while that is dragged.
    pub fn say(&mut self, card: usize, words: &str) {
        if let Some(s) = self.sliders.iter().find(|s| s.card == card) {
            text::ui_text_set_text(&mut self.ui.tree, s.says, words);
            self.ui.tree.recalculate(s.says);
        }
    }

    pub fn draw(&mut self, input: DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        draw_tree(&mut self.ui.tree, self.root, input, batch)
    }

    /// The middle of a button, for tests and for scripts.
    pub fn place(&self, what: CardsOut) -> Option<[f32; 2]> {
        let d = self.ui.tree.dimensions(self.buttons.iter().find(|b| b.1 == what)?.0);
        Some([d.x + d.width / 2.0, d.y + d.height / 2.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rest(mouse: [f32; 2], left: bool) -> FrameInput {
        FrameInput { mouse, left, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 16.0, game_menu: true, ignore_mouse_interface: false }
    }
    fn screen(cards: usize) -> CardsScreen {
        let card = Card { title: "One".into(), state: ("On".into(), GREEN), lines: vec![("a text".into(), WHITE), ("two\nlines".into(), GREY)], buttons: vec!["Turn off".into(), "Delete".into()], ..Card::default() };
        let page = Page { title: "Mods".into(), cards: vec![card; cards], buttons: ["Back", "Open", "All on", "All off"].map(String::from).to_vec(), ..Page::default() };
        CardsScreen::new([1280.0, 720.0], 1.0, &crate::world_list_item::test_support::world_assets(), &page, &rest([0.0; 2], false))
    }

    #[test]
    fn every_button_says_which_it_is() {
        let mut s = screen(2);
        // A page takes no click at first.
        s.update(&FrameInput { elapsed_ms: 500.0, ..rest([0.0; 2], false) });
        for what in [CardsOut::Card(0, 0), CardsOut::Card(0, 1), CardsOut::Card(1, 1), CardsOut::Button(0), CardsOut::Button(1), CardsOut::Button(3)] {
            let at = s.place(what).unwrap();
            let said: Vec<_> = [false, true, false].iter().filter_map(|l| s.update(&rest(at, *l))).collect();
            assert_eq!(said, [what], "at {at:?}");
        }
        // Three lines, the title and the buttons.
        let items = s.ui.tree.get(s.list).list.as_ref().unwrap().items.clone();
        assert_eq!(s.ui.tree.dimensions(items[0]).height, 20.0 + 28.0 + 3.0 * LINE + 4.0 + BUTTON);
    }

    #[test]
    fn the_bar_of_the_world_creation_stands_over_the_list_and_moves_by_itself() {
        let p = |part, doing: &str| Progress { part, step: "reading".into(), doing: doing.into() };
        let page = Page { progress: Some(p([0.25, 0.5], "")), cards: vec![Card { title: "One".into(), ..Card::default() }], buttons: vec!["Back".into()], ..Page::default() };
        let mut assets = crate::world_list_item::test_support::world_assets();
        for (n, w, h) in [("Corrupt", 612, 70), ("Crimson", 612, 70), ("Random", 612, 70), ("Lower", 520, 10)] {
            assets.add(&format!("Images/UI/WorldGen/Outer_{n}"), w, h);
        }
        let mut s = CardsScreen::new([1280.0, 720.0], 1.0, &assets, &page, &rest([0.0; 2], false));
        let at = |s: &CardsScreen| match &s.ui.tree.get(s.progress.unwrap()[0]).widget {
            Widget::GenProgressBar(b) => [b.target_overall, b.target_current],
            _ => panic!(),
        };
        assert_eq!(at(&s), [0.25, 0.5]);
        s.set_progress(&p([0.5, 7.0], "Blade (1 of 2)"));
        let said = |s: &CardsScreen, n: usize| match &s.ui.tree.get(s.progress.unwrap()[n]).widget {
            Widget::Text(t) => t.text.clone(),
            _ => panic!(),
        };
        assert_eq!((said(&s, 1).as_str(), said(&s, 2).as_str()), ("50% - reading - 100%", "Blade (1 of 2)"));
        assert_eq!(at(&s), [0.5, 1.0]);
        // Its lower piece ends over the first card, and it is not wider than the page.
        let (bar, list) = (s.ui.tree.dimensions(s.progress.unwrap()[0]), s.ui.tree.dimensions(s.list));
        assert!(bar.y + 70.0 < list.y && bar.width == 612.0 && bar.x >= (1280.0 - 650.0) / 2.0, "{bar:?} {list:?}");
        // The button is there all the time.
        s.update(&FrameInput { elapsed_ms: 500.0, ..rest([0.0; 2], false) });
        let b = s.place(CardsOut::Button(0)).unwrap();
        assert_eq!([false, true, false].iter().filter_map(|l| { s.set_progress(&p([0.6, 0.1], "x")); s.update(&rest(b, *l)) }).collect::<Vec<_>>(), [CardsOut::Button(0)]);
    }

    #[test]
    fn the_line_of_the_search_blinks_and_a_click_shows_it() {
        let page = Page { search: Some("cala".into()), ..Page::default() };
        let mut s = CardsScreen::new([1280.0, 720.0], 1.0, &crate::world_list_item::test_support::world_assets(), &page, &rest([0.0; 2], false));
        let d = s.ui.tree.dimensions(s.caret.as_ref().unwrap().field);
        let mut there = |ms: f64, mouse: [f32; 2], left: bool| {
            s.update(&FrameInput { elapsed_ms: ms, ..rest(mouse, left) });
            matches!(&s.ui.tree.get(s.caret.as_ref().unwrap().line).widget, Widget::Text(t) if t.text == "|")
        };
        assert_eq!([100.0, 500.0, 500.0].map(|ms| there(ms, [0.0; 2], false)), [true, false, true]);
        assert!(!there(500.0, [0.0; 2], false) && there(16.0, [d.x + 20.0, d.y + 10.0], true));
    }

    #[test]
    fn a_bar_is_dragged_and_let_go() {
        let card = Card { title: "Speed".into(), state: ("5".into(), WHITE), buttons: vec!["Less".into()], slider: Some(0.5), ..Card::default() };
        let page = Page { cards: vec![card], in_game: true, ..Page::default() };
        let mut assets = crate::world_list_item::test_support::world_assets();
        assets.add("Images/ColorBar", 178, 16);
        assets.add("Images/ColorSlider", 11, 25);
        assets.add("Images/ColorBlip", 2, 8);
        let mut s = CardsScreen::new([1280.0, 720.0], 1.0, &assets, &page, &rest([0.0; 2], false));
        s.update(&FrameInput { elapsed_ms: 500.0, ..rest([0.0; 2], false) });
        let d = s.ui.tree.dimensions(s.sliders[0].bar);
        let (left, y) = (d.x + ENDS, d.y + d.height / 2.0);
        // Pressed elsewhere and then moved over it is no drag.
        assert_eq!([rest([0.0; 2], true), rest([left, y], true), rest([left, y], false)].map(|i| s.update(&i)), [None; 3]);
        assert_eq!(s.update(&rest([left, y], true)), Some(CardsOut::Slide(0, 0.0, false)));
        assert_eq!(s.update(&rest([left, y], true)), None);
        s.say(0, "10");
        assert_eq!(s.update(&rest([left + 5000.0, 0.0], true)), Some(CardsOut::Slide(0, 1.0, false)));
        assert_eq!(s.update(&rest([left + 5000.0, 0.0], false)), Some(CardsOut::Slide(0, 1.0, true)));
        assert_eq!(s.update(&rest([left, y], false)), None);
    }

    #[test]
    fn the_wheel_moves_the_list_wherever_the_mouse_is() {
        let mut s = screen(20);
        s.scroll_to(300.0);
        s.update(&FrameInput { scroll: -120, ..rest([0.0; 2], false) });
        assert_eq!(s.scrolled(), 420.0);
        let mid = s.ui.tree.dimensions(s.list);
        s.update(&FrameInput { scroll: 120, ..rest([mid.x + 50.0, mid.y + 50.0], false) });
        assert_eq!(s.scrolled(), 300.0);
    }

    #[test]
    fn a_list_built_anew_stays_where_it_was() {
        let mut s = screen(20);
        s.scroll_to(300.0);
        assert_eq!(s.scrolled(), 300.0);
        let mut again = screen(20);
        again.scroll_to(s.scrolled());
        assert_eq!(again.scrolled(), 300.0);
    }
}
