//! The frame of the crafting window (`NewCraftingUI`): the panel, the search box, the line, the bar and the row of categories around
//! the grid that `trs_ui::crafting` draws. Kept by the client, like the window itself: what is searched for and which category is on.

use std::collections::HashMap;

use trs_render::ui::{UiBatch, UiError};
use trs_ui::bestiary_options::scale_color;
use trs_ui::bestiary_screen::{listen, set_panel_colors, show_search_in, themed_search_bar};
use trs_ui::crafting::CraftingUiState;
use trs_ui::crafting_layout::{self, LayoutInput};
use trs_ui::creative_filters::{self, FilterNodes, FilterSet, FilterTheme, TABS_CYAN};
use trs_ui::creative_item_filters::{active_kinds, entry_fits, icon_frame_rect, normalize_search, window_filter_set, ItemEntry, ICONS, WINDOW_FILTERS};
use trs_ui::draw::{draw_tree, Assets, DrawInput};
use trs_ui::input::MouseKind;
use trs_ui::sliders::OUR_FAVORITE_COLOR;
use trs_ui::slot::shift_blue_to_cyan;
use trs_ui::style::StyleDimension as SD;
use trs_ui::textdraw::TextInput;
use trs_ui::tree::{ElementTree, NodeId, KIND_ELEMENT};
use trs_ui::user_interface::{FrameInput, UserInterface};
use trs_ui::widgets::{self, Widget};

use crate::creative_client::within;
use crate::text_entry::{feed, EntryTarget, TextEntry};

const PLACEHOLDER: &str = "UI.PlayerNameSlot";
/// `UISearchBar.MaxInputLength`.
const SEARCH_MAX: usize = 50;
/// The box of the red theme.
const BOX: [u8; 4] = [35, 40, 83, 255];
const TICK_MS: f64 = 1000.0 / 60.0;

/// What the window is laid out for; another one builds it anew.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub screen: [f32; 2],
    pub ui_scale: f32,
    pub description_size: [f32; 2],
    pub guide: bool,
}

struct Page {
    ui: UserInterface,
    place: Place,
    panel: NodeId,
    bar: NodeId,
    search_box: NodeId,
    text: NodeId,
    cancel: NodeId,
    scrollbar: NodeId,
    tabs: FilterNodes,
}

/// What one frame of the frame reports.
#[derive(Default)]
pub struct FrameOut {
    pub sounds: Vec<i32>,
    /// The name of the category under the pointer, by language key.
    pub tab_key: Option<&'static str>,
}

#[derive(Default)]
pub struct CraftingWindow {
    page: Option<Page>,
    filters: Option<FilterSet>,
    search: String,
    entry: Option<TextEntry>,
    placeholder: Option<String>,
    items: HashMap<i32, ItemEntry>,
    /// The search or the category changed: the grid is filled anew.
    changed: bool,
    clock_ms: f64,
    pressed: bool,
    /// The corners of the categories, as they were just drawn.
    pub corners: Vec<[f32; 2]>,
}

impl CraftingWindow {
    /// `OnActivate`: nothing searched for, no category. The words are taken anew (the language, the mods).
    pub fn open(&mut self) {
        *self = Self { clock_ms: self.clock_ms, pressed: true, ..Self::default() };
    }

    pub fn close(&mut self) {
        (self.page, self.entry) = (None, None);
    }

    pub fn wants_text(&self) -> bool {
        self.placeholder.is_none()
    }

    pub fn learn(&mut self, lookup: &dyn Fn(&str) -> String) {
        self.placeholder = Some(lookup(PLACEHOLDER));
    }

    fn filtering(&self) -> bool {
        normalize_search(&self.search).is_some() || self.filters.as_ref().is_some_and(|f| !f.active.is_empty())
    }

    /// The names and lines of what the recipes make are read when the first filter needs them.
    pub fn wants_items(&self) -> bool {
        self.items.is_empty() && self.filtering()
    }

    pub fn learn_items(&mut self, entries: impl Iterator<Item = ItemEntry>) {
        self.items = entries.map(|e| (e.item_type, e)).collect();
    }

    /// `FitsFilter` for what a recipe makes.
    pub fn fits(&self, made: i32) -> bool {
        if !self.filtering() {
            return true;
        }
        let active = self.filters.as_ref().map(active_kinds).unwrap_or_default();
        self.items.is_empty() || self.items.get(&made).is_some_and(|e| entry_fits(normalize_search(&self.search), &active, e))
    }

    /// Whether the grid is to be filled anew (once per change).
    pub fn take_changed(&mut self) -> bool {
        !self.wants_items() && std::mem::take(&mut self.changed)
    }

    /// The search box takes the keys.
    pub fn text_input_wanted(&self) -> bool {
        self.entry.is_some()
    }

    /// The typed text of the frame. Enter and Escape end the typing; what is written stays (`UISearchBar.DrawSelf`).
    pub fn feed_text(&mut self, typed: &str, keys: &[u32]) {
        let Some(mut e) = self.entry.take() else { return };
        let ended = feed(&mut e, typed, keys).is_some();
        let text = e.text.clone();
        if !ended {
            self.entry = Some(e);
        }
        self.set_search(&text);
    }

    fn set_search(&mut self, text: &str) {
        if self.search != text {
            self.search = text.to_string();
            self.changed = true;
        }
        self.show_search();
    }

    fn show_search(&mut self) {
        let Some(p) = self.page.as_mut() else { return };
        let writing = self.entry.is_some();
        show_search_in(&mut p.ui.tree, p.bar, p.text, &self.search, self.placeholder.as_deref().unwrap_or(""));
        if let Widget::TextBox(b) = &mut p.ui.tree.get_mut(p.text).widget {
            b.show_input_ticker = writing;
        }
        let dark = shift_blue_to_cyan(BOX);
        set_panel_colors(&mut p.ui.tree, p.search_box, dark, if writing { OUR_FAVORITE_COLOR } else { dark });
    }

    fn write(&mut self) {
        let text = self.search.clone();
        self.entry = Some(TextEntry { target: EntryTarget::BestiarySearch, title: String::new(), text, max_units: SEARCH_MAX });
    }

    /// The keyboard alone: something new is searched for, without a click on the box.
    pub fn find(&mut self) {
        self.set_search("");
        self.write();
        self.show_search();
    }

    /// The keyboard alone: the next category or the one before. Between the last and the first stands none, with all recipes.
    pub fn turn(&mut self, next: bool) {
        let Some(f) = self.filters.as_mut() else { return };
        let n = f.available.len();
        let now = f.active.first().map_or(0, |i| i + 1);
        let to = (now + if next { 1 } else { n }) % (n + 1);
        f.active.clear();
        f.active.extend(to.checked_sub(1));
        self.changed = true;
    }

    /// The keyboard alone: this category, as a click on it.
    pub fn pick(&mut self, n: usize) {
        if let Some(f) = self.filters.as_mut() {
            f.click(n);
            self.changed = true;
        }
    }

    fn build(&mut self, assets: &Assets, place: Place) {
        let filters = self.filters.get_or_insert_with(|| window_filter_set(assets.get(ICONS).size));
        let lay = crafting_layout::build(&LayoutInput { screen: place.screen, ui_scale: place.ui_scale, description_size: place.description_size, filter_count: filters.available.len(), items: 0, view: 0.0, guide: place.guide });
        let mut t = ElementTree::new(place.screen, place.ui_scale);
        let root = t.new_state("NewCraftingUI");
        size(&mut t, root, [20.0, 312.0], SD::new(490.0, 0.0), SD::new(-350.0, 1.0));
        t.set_padding(root, 0.0);
        let panel = widgets::new_panel(&mut t, assets, None);
        size(&mut t, panel, [0.0, 38.0], SD::new(0.0, 1.0), SD::new(-38.0, 1.0));
        t.get_mut(panel).padding[2] = 8.0;
        if let Widget::Panel(p) = &mut t.get_mut(panel).widget {
            p.background_color = scale_color(shift_blue_to_cyan(p.background_color), 0.8);
            p.border_color = scale_color(shift_blue_to_cyan(p.border_color), 0.8);
        }
        t.append(root, panel);
        let (bar, search_box, text) = themed_search_bar(&mut t, assets, panel, "Images/UI/Bestiary/Button_Search_2", shift_blue_to_cyan(BOX));
        size(&mut t, bar, [0.0, -4.0], SD::new(-place.description_size[0] - 10.0, 1.0), SD::new(24.0, 0.0));
        t.get_mut(bar).h_align = 1.0;
        let cancel = t.get(search_box).children().last().copied().unwrap_or(search_box);
        listen(&mut t, cancel, MouseKind::MouseOver);
        let grid = t.new_element("gridContainer", KIND_ELEMENT);
        size(&mut t, grid, [0.0, 0.0], SD::FILL, SD::new(lay.grid_container.height - lay.panel.height + 24.0, 1.0));
        t.get_mut(grid).v_align = 1.0;
        t.append(panel, grid);
        let line = widgets::new_horizontal_separator(&mut t, assets, true);
        t.get_mut(line).width = SD::new(-8.0, 1.0);
        t.get_mut(line).h_align = 0.5;
        if let Widget::HSeparator(s) = &mut t.get_mut(line).widget {
            s.color = shift_blue_to_cyan(scale_color([89, 116, 213, 255], 0.9));
        }
        t.append(grid, line);
        let scrollbar = widgets::new_scrollbar(&mut t, assets, true);
        t.get_mut(scrollbar).height = SD::new(-19.0, 1.0);
        t.get_mut(scrollbar).top = SD::from_pixels(-4.0);
        t.get_mut(scrollbar).v_align = 1.0;
        t.get_mut(scrollbar).h_align = 1.0;
        if let Widget::Scrollbar(s) = &mut t.get_mut(scrollbar).widget {
            s.auto_hide = true;
        }
        t.append(grid, scrollbar);
        let tabs = creative_filters::build(&mut t, assets, root, filters, FilterTheme::Cyan);
        t.get_mut(tabs.root).h_align = 0.5;
        for &tab in &tabs.tabs {
            listen(&mut t, tab, MouseKind::LeftClick);
            listen(&mut t, tab, MouseKind::MouseOver);
        }
        t.recalculate(root);
        let mut ui = UserInterface::new(t);
        ui.set_state(Some(root), &self.input([0.0; 2], [false; 2], 0.0));
        self.page = Some(Page { ui, place, panel, bar, search_box, text, cancel, scrollbar, tabs });
        self.show_search();
    }

    fn input(&self, mouse: [f32; 2], buttons: [bool; 2], elapsed_ms: f64) -> FrameInput {
        FrameInput { mouse, left: buttons[0], right: buttons[1], scroll: 0, total_ms: self.clock_ms, elapsed_ms, game_menu: false, ignore_mouse_interface: false }
    }

    /// The clicks of the frame, then the panel under the grid. The bar and the grid's view follow each other.
    pub fn draw(&mut self, batch: &mut UiBatch, assets: &Assets, place: Place, grid: &mut CraftingUiState, mouse: [f32; 2], buttons: [bool; 2], text: &TextInput) -> Result<FrameOut, UiError> {
        let mut out = FrameOut::default();
        if self.page.as_ref().is_none_or(|p| p.place != place) {
            self.build(assets, place);
        }
        self.clock_ms += TICK_MS;
        let input = self.input(mouse, buttons, TICK_MS);
        let Some(p) = self.page.as_mut() else { return Ok(out) };
        if let Widget::Scrollbar(s) = &mut p.ui.tree.get_mut(p.scrollbar).widget {
            s.set_view(grid.bar[0], grid.bar[1]);
            s.set_view_position(grid.view);
        }
        p.ui.events.clear();
        p.ui.update(&input);
        let events = std::mem::take(&mut p.ui.events);
        let over_bar = p.ui.tree.get(p.bar).is_mouse_hovering;
        let (mut toggle, mut clear, mut right, mut tab) = (false, false, false, None);
        for ev in &events {
            let on = |n: NodeId| within(&p.ui.tree, ev.listening, n);
            let at = p.tabs.tabs.iter().position(|t| *t == ev.listening);
            match ev.kind {
                MouseKind::MouseOver if at.is_some() || ev.listening == p.cancel => out.sounds.push(12),
                MouseKind::LeftClick if at.is_some() => tab = at,
                MouseKind::LeftClick if ev.listening == p.cancel => clear = true,
                // `Click_SearchArea`: not for what lies in the box (the cancel button).
                MouseKind::LeftClick if on(p.bar) && !within(&p.ui.tree, ev.target, p.cancel) => toggle = true,
                MouseKind::RightClick if ev.listening == p.search_box => right = true,
                _ => {}
            }
        }
        if let (Some(i), Some(f)) = (tab, self.filters.as_mut()) {
            f.click(i);
            self.changed = true;
            out.sounds.push(12);
        }
        if clear {
            out.sounds.push(if self.search.is_empty() { 12 } else { 11 });
        }
        if clear || right {
            self.changed |= !self.search.is_empty();
            self.search.clear();
            if let Some(e) = &mut self.entry {
                e.text.clear();
            }
        }
        // A press beside the box ends the typing.
        let press = buttons[0] || buttons[1];
        if press && !self.pressed && !over_bar {
            self.entry = None;
        }
        self.pressed = press;
        if right {
            self.write();
        } else if toggle {
            match self.entry.is_some() {
                true => self.entry = None,
                false => self.write(),
            }
        }
        self.show_search();
        let Some(p) = self.page.as_mut() else { return Ok(out) };
        draw_tree(&mut p.ui.tree, p.panel, DrawInput { mouse, left: buttons[0], trigger_left: buttons[0], ignore_mouse_interface: false, using_gamepad: false, text: *text }, batch)?;
        if let Widget::Scrollbar(s) = &p.ui.tree.get(p.scrollbar).widget {
            grid.view = s.view_position;
        }
        out.sounds.extend(p.ui.tree.sounds.drain(..));
        // The categories lie above the panel.
        self.corners.clear();
        let (sheet, icons) = (assets.get(TABS_CYAN), assets.get(ICONS));
        if let Some(f) = self.filters.as_ref().filter(|_| sheet.size != [0, 0] && icons.size != [0, 0]) {
            for (i, &node) in p.tabs.tabs.iter().enumerate() {
                let hovered = p.ui.tree.get(node).is_mouse_hovering;
                let (frame, colour) = creative_filters::tab_visual(sheet.size, f.is_active(i), hovered);
                let (at, icon) = (p.ui.tree.dimensions(node), p.ui.tree.dimensions(p.tabs.icons[i]));
                self.corners.push([at.x, at.y]);
                batch.draw_at(sheet.id, sheet.size, Some([frame.x, frame.y, frame.width, frame.height]), [at.x, at.y], [255; 4], 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
                batch.draw_at(icons.id, icons.size, Some(icon_frame_rect(icons.size, WINDOW_FILTERS[i])), [icon.x, icon.y], colour, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
                if hovered {
                    out.tab_key = Some(WINDOW_FILTERS[i].display_key());
                }
            }
        }
        Ok(out)
    }
}

fn size(t: &mut ElementTree, id: NodeId, at: [f32; 2], width: SD, height: SD) {
    let e = t.get_mut(id);
    (e.left, e.top, e.width, e.height) = (SD::from_pixels(at[0]), SD::from_pixels(at[1]), width, height);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> CraftingWindow {
        let mut w = CraftingWindow::default();
        w.open();
        w.filters = Some(window_filter_set([330, 30]));
        w
    }

    #[test]
    fn the_search_and_the_category_choose_what_the_grid_shows() {
        let mut w = window();
        assert!(w.fits(1) && !w.wants_items(), "nothing asked: everything, and no names are read");
        w.write();
        w.feed_text("TOR", &[]);
        assert!(w.text_input_wanted() && w.wants_items() && !w.take_changed(), "the grid waits for the names");
        let sword = ItemEntry { damage: 5, ..ItemEntry::new(2, "Copper Shortsword") };
        w.learn_items([ItemEntry::new(1, "Torch"), sword].into_iter());
        assert!(w.take_changed() && !w.take_changed());
        assert!(w.fits(1) && !w.fits(2));
        w.feed_text("", &[crate::text_entry::KEY_ESCAPE]);
        assert!(!w.text_input_wanted() && w.search == "TOR", "Escape ends the typing and keeps the words");
        w.set_search("");
        w.turn(true);
        assert_eq!(w.filters.as_ref().unwrap().active, [0]);
        w.turn(false);
        assert!(w.filters.as_ref().unwrap().active.is_empty(), "all of them");
        w.turn(false);
        assert_eq!(w.filters.as_ref().unwrap().active, [w.filters.as_ref().unwrap().available.len() - 1]);
        w.turn(true);
        w.pick(3);
        w.pick(0);
        assert_eq!(w.filters.as_ref().unwrap().active, [0]);
        assert!(!w.fits(1) && w.fits(2), "weapons");
        w.open();
        assert!(w.fits(1) && w.fits(2) && w.search.is_empty(), "opened again it shows everything");
    }
}
