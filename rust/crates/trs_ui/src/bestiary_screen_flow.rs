//! The bestiary screen's refresh, entry click and page switching (plan 70, 8g6b): `UIBestiaryTest.cs` lines 353-518 (recalculate
//! 353, the entries to show 359-367, exit 368-384, the grid open and close 385-463, the contents 436-449, the select 477-500, and
//! `GetUnlockProgress` 501-518), with the mouse wiring of 8g6a (the handlers of the page's elements).
//!
//! Out events (never performed here; the host acts on them): [`BestiaryOut`]. The sounds of the widgets (`SoundEngine.PlaySound`)
//! are pushed to `ElementTree::sounds` (the host drains them). The client-kept state is [`BestiaryState`] (8g6a).
//!
//! Gaps: `UpdateBeforeSorting` and the sort and search classes are the caller's ([`crate::bestiary_screen::Callbacks`]); the
//! percent text uses the `P2` format of `Utils.PrettifyPercentDisplay` (invariant culture); the info page (8g6c) reads the
//! selection through [`BestiaryState::selected`] and is not drawn here; the exit button's colour change on hover is not drawn.

use crate::bestiary_grid::{entries_to_show, fill_grid, EntryIn, UnlockState};
use crate::bestiary_options::{self as opt, FilterState};
use crate::bestiary_info::{self as info, FANCY_MOUSE_OVER, INFO_BG};
use crate::bestiary_screen::{listen, set_panel_colors, BestiaryScreen};
use crate::input::{MouseEvent, MouseKind};
use crate::tree::NodeId;
use crate::user_interface::FrameInput;
use crate::widgets::Widget;

/// Which of the two grids a click opens or closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridKind {
    Filter,
    Sort,
}

/// The out events of the screen (the host performs them: the menu or the in-game state, the OS keyboard, the info page).
#[derive(Clone, Debug, PartialEq)]
pub enum BestiaryOut {
    /// `Click_GoBack`: the host returns to the menu (`Main.menuMode = 0`) or closes the in-game screen.
    Back,
    /// `Click_SelectEntryButton`: the entry at this original index is selected (the info page is the host's to fill, 8g6c).
    OpenEntry { entry: usize },
    /// A filter or sort grid was opened or closed by its button, or by a click on its background.
    GridToggled { grid: GridKind, open: bool },
    /// `ClickOption` of the filter grid: the filter at this index was toggled (available filters only).
    FilterToggled { filter: usize },
    /// `ClickOption` of the sort grid: the sort step was clicked.
    SortClicked { step: usize },
    /// A page button moved the grid to this first entry index (`OffsetLibrary`).
    Page { at_entry: i32 },
    /// The search text changed (`OnSearchContentsChanged`); the contents are refreshed here.
    SearchChanged { text: String },
    /// The search box or its button was clicked (`Click_SearchArea`): the host toggles the OS keyboard.
    SearchToggled,
    /// The completion text while the progress bar is hovered (`ShowStats_Completion`'s `MouseText`).
    MouseText(String),
    /// A hovered item line of the info page (`UIBestiaryInfoItemLine.DrawMouseOver`): the host shows the item's tooltip (the
    /// item's `BestiaryNotes` are the joined condition descriptions).
    HoverItem { item_id: i32, notes: String },
}

/// `Utils.PrettifyPercentDisplay(percent, "P2")`: the invariant `P2` text, then the trailing zeros, the percent sign, the dot and
/// the leading zeros removed, and a `%` added. A zero percent therefore reads as `%` (vanilla's result).
pub fn pretty_percent(percent: f32) -> String {
    info::pretty_percent(percent, 2)
}

/// `GetProgressPercent`: `CompletionAmountTotal / EntriesTotal`, or 1 when there are no entries.
pub fn completion(total: usize, known: f32) -> f32 {
    if total == 0 {
        1.0
    } else {
        known / total as f32
    }
}

impl BestiaryScreen {
    /// `OnOpenPage` after the host sets the screen as the current state: the interface's `SetState` (the layout), then the
    /// contents. The sort and filter grids start closed.
    pub fn open(&mut self, input: &FrameInput) {
        self.ui.set_state(Some(self.root), input);
        self.wire();
        self.update_contents();
    }

    /// The listeners of the elements that are not rebuilt (vanilla's `+=` in the constructor and `FillProgressBottomBar`).
    fn wire(&mut self) {
        let exit = self.nodes.exit;
        listen(&mut self.ui.tree, exit, MouseKind::MouseOver);
        listen(&mut self.ui.tree, exit, MouseKind::MouseOut);
        // `UIBestiaryTest.ScrollWheel`: the screen takes the wheel of its whole page (the info page's bar).
        listen(&mut self.ui.tree, self.root, MouseKind::ScrollWheel);
        let cancel = self.search_cancel();
        listen(&mut self.ui.tree, cancel, MouseKind::MouseOver);
        for i in 0..self.sort_grid.buttons.len() {
            let node = self.sort_grid.buttons[i].0;
            listen(&mut self.ui.tree, node, MouseKind::LeftClick);
        }
    }

    /// `Recalculate`: the base layout, then `FillBestiarySpaceWithEntries`.
    pub fn recalculate(&mut self) {
        self.ui.tree.recalculate(self.root);
        self.fill_space();
    }

    /// The search cancel button: the last child of the search box (`UIWrappedSearchBar`'s `_searchCancelButton`).
    fn search_cancel(&self) -> NodeId {
        *self.ui.tree.get(self.nodes.search_box).children().last().expect("search box has a cancel button")
    }

    /// `UpdateBestiaryContents` (C# 436-449): the availability and the filter buttons, the two button texts, the filter and sort of
    /// the entries, the fill, the progress text and the bar.
    pub(crate) fn update_contents(&mut self) {
        let unlock: Vec<UnlockState> = self.entries.iter().map(|e| e.unlock).collect();
        let available = FilterState::availability(&self.filters, &self.fits, &unlock);
        self.filter_buttons = opt::rebuild_filter_grid(&mut self.ui.tree, &self.assets, &self.filter_grid, &self.filters, &available, &mut self.state.filter);
        for i in 0..self.filter_buttons.len() {
            let node = self.filter_buttons[i].node;
            listen(&mut self.ui.tree, node, MouseKind::LeftClick);
        }
        let sort_text = self.sort_display_name();
        crate::text::ui_text_set_text(&mut self.ui.tree, self.nodes.sort_text, &sort_text);
        let filter_text = self.texts.filters_format.replace("{Count}", &self.state.filter.active.len().to_string());
        crate::text::ui_text_set_text(&mut self.ui.tree, self.nodes.filter_text, &filter_text);
        self.working = self.filter_entries();
        self.sort_working();
        self.fill_space();
        let (total, known) = self.unlock_progress();
        self.state.progress_total = total;
        self.state.progress_known = known;
        let percent = completion(total, known);
        self.state.progress_text = self.texts.percent_collected_format.replace("{Percent}", &pretty_percent(percent));
        if let Widget::ColoredSliderSimple(s) = &mut self.ui.tree.get_mut(self.nodes.slider).widget {
            s.fill_percent = percent;
        }
    }

    /// `EntrySorter.GetDisplayName`: the text of the prioritized step.
    fn sort_display_name(&self) -> String {
        usize::try_from(self.state.sort.prioritized).ok().and_then(|i| self.sort_names.get(i)).cloned().unwrap_or_default()
    }

    /// `FilterEntries` (C# 317-320): the original entries that fit the filters and the search, in their order.
    fn filter_entries(&self) -> Vec<usize> {
        let mask = if self.state.search.trim().is_empty() { None } else { Some((self.callbacks.search_mask)(&self.state.search)) };
        (0..self.entries.len()).filter(|&i| self.state.filter.fits_entry(i, &self.fits, mask.as_deref())).collect()
    }

    /// `SortEntries` (C# 322-334): `UpdateBeforeSorting` of each entry, then the list sort with the sorter as comparer.
    fn sort_working(&mut self) {
        for &e in &self.working {
            (self.callbacks.before_sort)(e);
        }
        let steps = self.sort_names.len();
        let compare = &self.callbacks.compare;
        let mut working = std::mem::take(&mut self.working);
        self.state.sort.sort(&mut working, steps, &|step, a, b| compare(step, a, b));
        self.working = working;
    }

    /// `FillBestiarySpaceWithEntries` (C# 359-367 with 353-358): the selection is cleared, the progress is read, then the grid is
    /// filled from the first entry of the page.
    fn fill_space(&mut self) {
        self.state.selected = None;
        let (total, known) = self.unlock_progress();
        self.state.progress_total = total;
        self.state.progress_known = known;
        self.fill_grid_only();
        self.fill_info(None);
    }

    /// `UIBestiaryEntryGrid.FillBestiarySpaceWithEntries`: the buttons of the shown window, with their listeners, and the range
    /// text (`OnGridContentsChanged`).
    fn fill_grid_only(&mut self) {
        let entries_in: Vec<EntryIn> = self.working.iter().map(|&i| self.entries[i].clone()).collect();
        let placed = fill_grid(&mut self.ui.tree, self.nodes.grid, &entries_in, &mut self.state.grid);
        self.shown = placed.iter().map(|&(node, wi)| (node, self.working[wi])).collect();
        self.state.grid.hover = None;
        self.boxes.clear();
        for i in 0..self.shown.len() {
            let node = self.shown[i].0;
            listen(&mut self.ui.tree, node, MouseKind::LeftClick);
            listen(&mut self.ui.tree, node, MouseKind::MouseOver);
            listen(&mut self.ui.tree, node, MouseKind::MouseOut);
            let entry = self.entries[self.shown[i].1].clone();
            let parts = crate::bestiary_grid::furnish(&mut self.ui.tree, &self.assets, node, &entry);
            self.boxes.push(parts);
        }
        self.ui.tree.recalculate(self.nodes.grid);
        self.update_range();
    }

    /// `UpdateBestiaryGridRange`: the range text of the shown window.
    fn update_range(&mut self) {
        let max = self.max_entries();
        let text = self.state.grid.range_text(max);
        crate::text::ui_text_set_text(&mut self.ui.tree, self.nodes.range_text, &text);
    }

    /// `GetEntriesToShow` (C# 359-367): the cells of the bestiary space that fit the grid.
    fn max_entries(&self) -> i32 {
        let dims = self.ui.tree.dimensions(self.nodes.grid).to_rectangle();
        entries_to_show(dims.width, dims.height).2
    }

    /// `GetUnlockProgress` (C# 501-518): the entries and how many are known at all (`UnlockState` above `NotKnownAtAll`).
    pub(crate) fn unlock_progress(&self) -> (usize, f32) {
        let known = self.entries.iter().filter(|e| e.unlock > UnlockState::NotKnownAtAll).count() as f32;
        (self.entries.len(), known)
    }

    /// The update of the interface (the mouse, the clicks, the hover) and the screen's mapping of its events to out events.
    pub fn update(&mut self, input: &FrameInput) -> Vec<BestiaryOut> {
        self.ui.events.clear();
        self.ui.update(input);
        let events = std::mem::take(&mut self.ui.events);
        let mut out = Vec::new();
        for ev in &events {
            self.handle(ev, &mut out);
        }
        self.hovered_items(&mut out);
        for (k, b) in self.boxes.iter().enumerate() {
            let over = self.state.grid.hover == Some(k);
            for (id, color) in [(b.overlay, if over { [0; 4] } else { [153; 4] }), (b.glow, if over { [255; 4] } else { [0; 4] })] {
                if let Widget::Image(i) = &mut self.ui.tree.get_mut(id).widget {
                    i.color = color;
                }
            }
            if over {
                out.push(BestiaryOut::MouseText(self.entries[self.shown[k].1].hover_text.clone()));
            }
        }
        if self.ui.tree.get(self.nodes.slider).is_mouse_hovering {
            out.push(BestiaryOut::MouseText(self.state.progress_text.clone()));
        }
        out
    }

    /// The search text as the host has it after the OS keyboard or the clear (`SetContents`). A change refreshes the contents.
    pub fn set_search_text(&mut self, text: &str) -> Vec<BestiaryOut> {
        let mut out = Vec::new();
        self.change_search(text, &mut out);
        out
    }

    fn change_search(&mut self, text: &str, out: &mut Vec<BestiaryOut>) {
        if self.state.search == text {
            return;
        }
        self.state.search = text.to_string();
        self.refresh_search();
        self.update_contents();
        out.push(BestiaryOut::SearchChanged { text: text.to_string() });
    }

    /// Whether the search box takes typed text (`UISearchBar.IsWritingText`).
    pub fn is_writing(&self) -> bool {
        self.state.writing
    }

    /// The host's end of typing (the OS keyboard closed by Enter or Escape): the box lets go of the text, as a toggle would.
    pub fn end_writing(&mut self) {
        if self.state.writing {
            self.toggle_search();
        }
    }

    /// `UISearchBar.ToggleTakingText`: the text box takes the typed text (its caret shows) or lets go of it.
    fn toggle_search(&mut self) {
        self.state.writing = !self.state.writing;
        let writing = self.state.writing;
        if let Widget::TextBox(b) = &mut self.ui.tree.get_mut(self.nodes.search_text).widget {
            b.show_input_ticker = writing;
        }
    }

    /// `OpenOrCloseFilteringGrid` and `OpenOrCloseSortingOptions`: a grid that is shown is closed, else it replaces the other.
    fn toggle_grid(&mut self, kind: GridKind, out: &mut Vec<BestiaryOut>) {
        let (grid, other) = match kind {
            GridKind::Filter => (self.filter_grid.grid, self.sort_grid.grid),
            GridKind::Sort => (self.sort_grid.grid, self.filter_grid.grid),
        };
        if self.ui.tree.get(grid).parent.is_some() {
            self.close_grid(kind);
            out.push(BestiaryOut::GridToggled { grid: kind, open: false });
            return;
        }
        self.ui.tree.remove(other);
        self.ui.tree.remove(grid);
        self.ui.tree.append(self.nodes.space, grid);
        out.push(BestiaryOut::GridToggled { grid: kind, open: true });
    }

    /// `CloseFilteringGrid` and `CloseSortingGrid`: the contents are refreshed, then the grid is removed.
    fn close_grid(&mut self, kind: GridKind) {
        self.update_contents();
        let grid = match kind {
            GridKind::Filter => self.filter_grid.grid,
            GridKind::Sort => self.sort_grid.grid,
        };
        self.ui.tree.remove_child(self.nodes.space, grid);
    }

    /// `OffsetLibraryByPages`: the page moves by `pages` windows (the grid's own fill; the selection is kept).
    fn page(&mut self, pages: i32, out: &mut Vec<BestiaryOut>) {
        let max = self.max_entries();
        self.state.grid.offset_by_pages(pages, max);
        self.fill_grid_only();
        out.push(BestiaryOut::Page { at_entry: self.state.grid.at_entry });
    }

    /// The mapping of one handler call to the screen's behaviour and out events.
    fn handle(&mut self, ev: &MouseEvent, out: &mut Vec<BestiaryOut>) {
        let n = self.nodes;
        let l = ev.listening;
        let cancel = self.search_cancel();
        let filter_bg = self.filter_grid.grid;
        let sort_bg = self.sort_grid.grid;
        match ev.kind {
            MouseKind::LeftDown if l == n.exit => {
                self.ui.tree.sounds.push(11);
                out.push(BestiaryOut::Back);
            }
            // `FadedMouseOver` (the exit button): the sound, the lighter background and the bright border.
            MouseKind::MouseOver if l == n.exit => {
                self.ui.tree.sounds.push(12);
                set_panel_colors(&mut self.ui.tree, n.exit, INFO_BG, FANCY_MOUSE_OVER);
            }
            // `FadedMouseOut`: the dimmed background (`new Color(63, 82, 151) * 0.8f`) and the black border.
            MouseKind::MouseOut if l == n.exit => {
                set_panel_colors(&mut self.ui.tree, n.exit, opt::scale_color([63, 82, 151, 255], 0.8), [0, 0, 0, 255]);
            }
            MouseKind::ScrollWheel if l == self.root => {
                if let Some(w) = ev.scroll {
                    self.scroll_info(w);
                }
            }
            // `UIBestiaryInfoItemLine.MouseOver` and `MouseOut`: the sound and the border.
            MouseKind::MouseOver if self.is_item_line(l) => {
                self.ui.tree.sounds.push(12);
                if let Widget::Panel(p) = &mut self.ui.tree.get_mut(l).widget {
                    p.border_color = FANCY_MOUSE_OVER;
                }
            }
            MouseKind::MouseOut if self.is_item_line(l) => {
                if let Widget::Panel(p) = &mut self.ui.tree.get_mut(l).widget {
                    p.border_color = info::INFO_BORDER;
                }
            }
            MouseKind::LeftClick if l == n.filter_button => self.toggle_grid(GridKind::Filter, out),
            MouseKind::LeftClick if l == n.sort_button => self.toggle_grid(GridKind::Sort, out),
            MouseKind::LeftClick if l == filter_bg && ev.target == filter_bg => {
                self.close_grid(GridKind::Filter);
                out.push(BestiaryOut::GridToggled { grid: GridKind::Filter, open: false });
            }
            MouseKind::LeftClick if l == sort_bg && ev.target == sort_bg => {
                self.close_grid(GridKind::Sort);
                out.push(BestiaryOut::GridToggled { grid: GridKind::Sort, open: false });
            }
            MouseKind::LeftClick if l == n.back => self.page(-1, out),
            MouseKind::LeftClick if l == n.forward => self.page(1, out),
            // `Click_SearchArea`: a click on the box's children (the cancel button) does not toggle the search.
            MouseKind::LeftClick if l == n.search || l == n.search_box => {
                if self.ui.tree.get(ev.target).parent != Some(n.search_box) {
                    self.toggle_search();
                    out.push(BestiaryOut::SearchToggled);
                }
            }
            // `SearchBox_OnRightClick`: the text is cleared, and the bar takes the text unless it already does.
            MouseKind::RightClick if l == n.search_box => {
                self.change_search("", out);
                if !self.state.writing {
                    self.toggle_search();
                    out.push(BestiaryOut::SearchToggled);
                }
            }
            MouseKind::LeftClick if l == cancel => {
                let had = !self.state.search.is_empty();
                self.ui.tree.sounds.push(if had { 11 } else { 12 });
                self.change_search("", out);
            }
            MouseKind::MouseOver if l == cancel => self.ui.tree.sounds.push(12),
            MouseKind::LeftClick if self.filter_button_option(l).is_some() => {
                let option = self.filter_button_option(l).unwrap_or(-2);
                opt::click_filter(&mut self.state.filter, option);
                self.update_contents();
                if option >= 0 {
                    out.push(BestiaryOut::FilterToggled { filter: option as usize });
                }
            }
            MouseKind::LeftClick if self.sort_button_step(l).is_some() => {
                let step = self.sort_button_step(l).unwrap_or(0);
                self.state.sort.click(step as i32);
                self.update_contents();
                out.push(BestiaryOut::SortClicked { step });
            }
            MouseKind::LeftClick if self.shown_index(l).is_some() => {
                let entry = self.shown[self.shown_index(l).unwrap_or(0)].1;
                // `SelectEntryButton`: the previous selection is cleared, then the entry is shown.
                self.state.selected = Some(entry);
                self.select_info(entry);
                out.push(BestiaryOut::OpenEntry { entry });
            }
            MouseKind::MouseOver if self.shown_index(l).is_some() => {
                let idx = self.shown_index(l).unwrap_or(0);
                if let Some(s) = self.state.grid.set_hover(Some(idx)) {
                    self.ui.tree.sounds.push(s as i32);
                }
            }
            MouseKind::MouseOut if self.shown_index(l).is_some() => {
                self.state.grid.set_hover(None);
            }
            _ => {}
        }
    }

    /// Whether `node` is an item line of the info page.
    fn is_item_line(&self, node: NodeId) -> bool {
        self.info.item_lines.iter().any(|r| r.node == node)
    }

    /// The filter option of a filter button (`-2` when unavailable), if `node` is one of the filter buttons.
    fn filter_button_option(&self, node: NodeId) -> Option<i32> {
        self.filter_buttons.iter().find(|b| b.node == node).map(|b| b.option)
    }

    /// The step of a sort button, if `node` is one of the sort buttons.
    fn sort_button_step(&self, node: NodeId) -> Option<usize> {
        self.sort_grid.buttons.iter().find(|&&(n, _)| n == node).map(|&(_, step)| step)
    }

    /// The window index of a shown entry button, if `node` is one.
    fn shown_index(&self, node: NodeId) -> Option<usize> {
        self.shown.iter().position(|&(n, _)| n == node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bestiary_screen::{BestiaryInput, BestiaryTexts, Callbacks, SortStepIn};
    use crate::bestiary_options::FilterIn;
    use crate::draw::Assets;
    use crate::style::CalculatedStyle;
    use crate::textdraw::{FontEntry, TextFonts};
    use std::collections::HashMap;
    use std::rc::Rc;

    fn empty_fonts(a: &mut Assets) -> Rc<TextFonts> {
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        for n in [
            "Images/UI/Bestiary/Button_Back",
            "Images/UI/Bestiary/Button_Forward",
            "Images/UI/Bestiary/Button_Filtering",
            "Images/UI/Bestiary/Button_Sorting",
            "Images/UI/Bestiary/Button_Search",
            "Images/UI/SearchCancel",
        ] {
            a.add(n, 28, 28);
        }
        for n in ["Images/UI/Bestiary/Button_Border", "Images/UI/Bestiary/Button_Wide_Border", "Images/UI/Bestiary/Button_Search_Border"] {
            a.add(n, 32, 32);
        }
        a.add("Images/UI/PanelBackground", 28, 28);
        a.add("Images/UI/PanelBorder", 28, 28);
        a.add("Images/ColorBar", 178, 16);
        a.add("Images/MagicPixel", 1, 1);
        a.add("Images/UI/Scrollbar", 20, 16);
        a.add("Images/UI/ScrollbarInner", 20, 16);
        a.add("Images/UI/CharCreation/Separator1", 6, 4);
        a.add("Images/UI/Bestiary/Icon_Locked", 24, 34);
        for n in ["Back", "Overlay", "Front", "Selection"] {
            a.add(&format!("Images/UI/Bestiary/Slot_{n}"), 72, 72);
        }
        a.add("Images/UI/Bestiary/Portrait_Front", 193, 112);
        a.add("Images/Item_5", 16, 16);
        a.add(&format!("Images/Item_{}", crate::bestiary_rows::KILL_COUNTER_ITEM), 32, 32);
        for n in ["Stat_HP", "Stat_Attack", "Stat_Defense", "Stat_Knockback", "Stat_Platinum", "Stat_Gold", "Stat_Silver", "Stat_Copper"] {
            a.add(&format!("Images/UI/Bestiary/{n}"), 96, 34);
        }
        a.add("Images/UI/Bestiary/Stat_Panel", 25, 25);
        a.add("Images/UI/Bestiary/Icon_Tags_Shadow", 512, 160);
        let fonts = empty_fonts(&mut a);
        a.set_fonts(fonts);
        a
    }

    fn entry(unlock: UnlockState) -> EntryIn {
        EntryIn { npc: None, unlock, unlocked_icon: unlock > UnlockState::NotKnownAtAll, display_index: None, hover_text: String::new(), has_background: false }
    }

    /// Four entries (two known), one filter that fits entries 0, 1 and 3, two sort steps (the second hidden) where step 0 sorts
    /// by descending index, and a search that fits only entry 0 for the text "ab".
    fn screen_with(entries: Vec<EntryIn>, fits: Vec<Vec<bool>>) -> BestiaryScreen {
        let n = entries.len();
        let callbacks = Callbacks {
            compare: Box::new(|_, a, b| b as i32 - a as i32),
            before_sort: Box::new(|_| {}),
            search_mask: Box::new(move |t: &str| (0..n).map(|i| t == "ab" && i == 0).collect()),
        };
        BestiaryScreen::new(BestiaryInput {
            screen: [1280.0, 720.0],
            ui_scale: 1.0,
            entries,
            filters: vec![FilterIn { name: "Day".into(), forced_display: None, image: None }],
            fits,
            sort_steps: vec![SortStepIn { name: "Descending".into(), hidden: false }, SortStepIn { name: "Hidden".into(), hidden: true }],
            texts: BestiaryTexts {
                back: "Back".into(),
                filters_format: "Filters ({Count})".into(),
                percent_collected_format: "{Percent} Collected".into(),
                range_placeholder: "9000-9999 (9001)".into(),
                search_placeholder: "Player Name".into(),
            },
            callbacks,
            assets: assets(),
        })
    }

    fn four() -> BestiaryScreen {
        let entries = vec![entry(UnlockState::NotKnownAtAll), entry(UnlockState::CanShowPortraitOnly), entry(UnlockState::CanShowStats), entry(UnlockState::NotKnownAtAll)];
        screen_with(entries, vec![vec![true, true, false, true]])
    }

    fn input() -> FrameInput {
        FrameInput { mouse: [0.0, 0.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false }
    }

    fn click(s: &mut BestiaryScreen, kind: MouseKind, listening: NodeId, target: NodeId) -> Vec<BestiaryOut> {
        let ev = MouseEvent { kind, listening, target, mouse: [0.0, 0.0], scroll: None };
        let mut out = Vec::new();
        s.handle(&ev, &mut out);
        out
    }

    fn shown_entries(s: &BestiaryScreen) -> Vec<usize> {
        s.shown.iter().map(|&(_, e)| e).collect()
    }

    #[test]
    fn the_percent_text_is_the_p2_text_with_the_zeros_trimmed() {
        assert_eq!(pretty_percent(0.5), "50%");
        assert_eq!(pretty_percent(1.0), "100%");
        assert_eq!(pretty_percent(0.1), "10%");
        assert_eq!(pretty_percent(0.4567), "45.67%");
        // Vanilla's trim leaves nothing of a zero percent but the sign.
        assert_eq!(pretty_percent(0.0), "%");
    }

    #[test]
    fn completion_is_known_over_total_and_one_when_empty() {
        assert_eq!(completion(4, 1.0), 0.25);
        assert_eq!(completion(0, 0.0), 1.0);
    }

    #[test]
    fn open_fills_the_contents_sorted_and_with_the_progress() {
        let mut s = four();
        s.open(&input());
        // The descending step: 3, 2, 1, 0 (all fit the empty filter set).
        assert_eq!(shown_entries(&s), vec![3, 2, 1, 0]);
        assert_eq!(s.state.progress_total, 4);
        assert_eq!(s.state.progress_known, 2.0);
        assert_eq!(s.state.progress_text, "50% Collected");
        assert_eq!(s.ui_text(s.nodes.range_text), "1-4 (4)");
        assert_eq!(s.ui_text(s.nodes.filter_text), "Filters (0)");
        assert_eq!(s.ui_text(s.nodes.sort_text), "Descending");
        assert_eq!(s.ui.tree.get(s.nodes.slider).is_mouse_hovering, false);
    }

    #[test]
    fn a_filter_click_toggles_the_filter_and_refreshes_the_entries() {
        let mut s = four();
        s.open(&input());
        let button = s.filter_buttons[0].node;
        let out = click(&mut s, MouseKind::LeftClick, button, button);
        assert_eq!(out, vec![BestiaryOut::FilterToggled { filter: 0 }]);
        assert!(s.state.filter.is_active(0));
        // Entries 0, 1 and 3 fit the filter; descending order.
        assert_eq!(shown_entries(&s), vec![3, 1, 0]);
        assert_eq!(s.ui_text(s.nodes.filter_text), "Filters (1)");
    }

    #[test]
    fn the_search_text_filters_the_entries_and_is_reported() {
        let mut s = four();
        s.open(&input());
        let out = s.set_search_text("ab");
        assert_eq!(out, vec![BestiaryOut::SearchChanged { text: "ab".into() }]);
        assert_eq!(shown_entries(&s), vec![0]);
        // A blank text is no search.
        s.set_search_text("   ");
        assert_eq!(shown_entries(&s), vec![3, 2, 1, 0]);
    }

    #[test]
    fn an_entry_click_selects_it_and_a_refresh_clears_it() {
        let mut s = four();
        s.open(&input());
        let first = s.shown[0].0;
        let out = click(&mut s, MouseKind::LeftClick, first, first);
        assert_eq!(out, vec![BestiaryOut::OpenEntry { entry: 3 }]);
        assert_eq!(s.state.selected, Some(3));
        // A refresh (here the search) deselects, as `FillBestiarySpaceWithEntries` does.
        s.set_search_text("x");
        assert_eq!(s.state.selected, None);
    }

    #[test]
    fn the_exit_click_goes_back_with_its_sound() {
        let mut s = four();
        s.open(&input());
        let exit = s.nodes.exit;
        let out = click(&mut s, MouseKind::LeftDown, exit, exit);
        assert_eq!(out, vec![BestiaryOut::Back]);
        assert_eq!(s.ui.tree.sounds.last(), Some(&11));
    }

    #[test]
    fn the_page_buttons_move_by_one_window_and_clamp() {
        let entries: Vec<EntryIn> = (0..40).map(|i| entry(if i % 2 == 0 { UnlockState::CanShowStats } else { UnlockState::NotKnownAtAll })).collect();
        let fits = vec![vec![true; 40]];
        let mut s = screen_with(entries, fits);
        s.open(&input());
        // 8 by 4 cells on the 634 by 340 space: a window of 32.
        assert_eq!(s.shown.len(), 32);
        assert_eq!(s.ui_text(s.nodes.range_text), "1-32 (40)");
        let forward = s.nodes.forward;
        // `FixBestiaryRange` clamps the start to `last - max` (8), so the last window is entries 9 to 40 (8 shown).
        let out = click(&mut s, MouseKind::LeftClick, forward, forward);
        assert_eq!(out, vec![BestiaryOut::Page { at_entry: 8 }]);
        assert_eq!(s.shown.len(), 32);
        assert_eq!(s.ui_text(s.nodes.range_text), "9-40 (40)");
        // Forward again stays at the last window; back returns to the first.
        click(&mut s, MouseKind::LeftClick, forward, forward);
        assert_eq!(s.state.grid.at_entry, 8);
        let back = s.nodes.back;
        click(&mut s, MouseKind::LeftClick, back, back);
        assert_eq!(s.state.grid.at_entry, 0);
    }

    #[test]
    fn the_filter_grid_opens_and_closes_from_its_button_and_background() {
        let mut s = four();
        s.open(&input());
        let space = s.nodes.space;
        let button = s.nodes.filter_button;
        let out = click(&mut s, MouseKind::LeftClick, button, button);
        assert_eq!(out, vec![BestiaryOut::GridToggled { grid: GridKind::Filter, open: true }]);
        assert_eq!(s.ui.tree.get(s.filter_grid.grid).parent, Some(space));
        // A click on the grid's background closes it; a click on a child does not.
        let bg = s.filter_grid.grid;
        let out = click(&mut s, MouseKind::LeftClick, bg, bg);
        assert_eq!(out, vec![BestiaryOut::GridToggled { grid: GridKind::Filter, open: false }]);
        assert!(s.ui.tree.get(s.filter_grid.grid).parent.is_none());
    }

    #[test]
    fn opening_the_sort_grid_replaces_the_filter_grid() {
        let mut s = four();
        s.open(&input());
        let fbtn = s.nodes.filter_button;
        click(&mut s, MouseKind::LeftClick, fbtn, fbtn);
        let sbtn = s.nodes.sort_button;
        click(&mut s, MouseKind::LeftClick, sbtn, sbtn);
        assert!(s.ui.tree.get(s.filter_grid.grid).parent.is_none());
        assert_eq!(s.ui.tree.get(s.sort_grid.grid).parent, Some(s.nodes.space));
        // The visible sort button is clicked: step 0, selected.
        let (node, step) = s.sort_grid.buttons[0];
        let out = click(&mut s, MouseKind::LeftClick, node, node);
        assert_eq!(out, vec![BestiaryOut::SortClicked { step }]);
        assert_eq!(s.state.sort.current_selected, 0);
    }

    impl BestiaryScreen {
        fn ui_text(&self, id: NodeId) -> String {
            match &self.ui.tree.get(id).widget {
                Widget::Text(t) => t.text.clone(),
                _ => panic!("not a text"),
            }
        }
    }

    #[test]
    fn the_recalculated_grid_keeps_the_page_and_the_size_is_as_laid_out() {
        let mut s = four();
        s.open(&input());
        let before = s.shown_entries_for_test();
        s.recalculate();
        assert_eq!(s.shown_entries_for_test(), before);
        let dims: CalculatedStyle = s.ui.tree.dimensions(s.nodes.grid);
        assert_eq!(dims.width, 634.0);
    }

    impl BestiaryScreen {
        fn shown_entries_for_test(&self) -> Vec<usize> {
            shown_entries(self)
        }
    }

    fn info_elements(unlock_item: i32) -> Vec<crate::bestiary_info::InfoElementIn> {
        use crate::bestiary_info::{InfoCategory, InfoElementIn, InfoRowIn};
        vec![
            InfoElementIn { category: InfoCategory::Portrait, priority: 0.0, row: Some(InfoRowIn::Caller { min_height: 40.0 }) },
            InfoElementIn {
                category: InfoCategory::ItemsFromDrops,
                priority: 0.0,
                row: Some(InfoRowIn::ItemLine {
                    item_id: unlock_item,
                    item_texture: "Images/Item_5".into(),
                    stack_min: 1,
                    stack_max: 1,
                    drop_rate: 0.5,
                    conditions: None,
                    text_scale: 1.0,
                }),
            },
            InfoElementIn { category: InfoCategory::Nameplate, priority: 0.0, row: Some(InfoRowIn::Line { text: "Zombie".into(), text_scale: 1.0 }) },
        ]
    }

    fn panel_colors(s: &BestiaryScreen, id: NodeId) -> (crate::bestiary_options::Rgba, crate::bestiary_options::Rgba) {
        match &s.tree().get(id).widget {
            Widget::TextPanel(t) => (t.panel.background_color, t.panel.border_color),
            _ => panic!("a text panel"),
        }
    }

    fn text_box(s: &BestiaryScreen, id: NodeId) -> (String, crate::bestiary_options::Rgba, bool) {
        match &s.tree().get(id).widget {
            Widget::TextBox(b) => (b.panel.text.clone(), b.panel.color, b.show_input_ticker),
            _ => panic!("a text box"),
        }
    }

    #[test]
    fn the_info_rows_are_added_in_vanilla_order_with_separators_between_the_groups() {
        let mut s = screen_with(vec![entry(UnlockState::CanShowDropsWithDropRates)], vec![vec![true]]);
        s.set_entry_info(vec![info_elements(5)]);
        s.open(&input());
        assert!(s.ui.tree.get(s.nodes.info).children().contains(&s.info_nodes.scrollbar));
        let first = s.shown[0].0;
        click(&mut s, MouseKind::LeftClick, first, first);
        // Name plate, portrait, drops: three rows and a separator after each group but the last.
        assert_eq!(crate::list::count(&s.ui.tree, s.info_nodes.list), 5);
        assert_eq!(s.info.item_lines.len(), 1);
        assert!(!s.info.item_lines[0].hide_hover);
        assert_eq!(s.info.shown, Some(0));
        // A refresh clears the page.
        s.set_search_text("x");
        assert_eq!(crate::list::count(&s.ui.tree, s.info_nodes.list), 0);
        assert_eq!(s.info.shown, None);
    }

    /// Plan 72, 10a.9 round 4 item 3: the element rows (`NPCStatsReportInfoElement` 109 px minus the missing coin row, the
    /// spawn panel's 34 px, the kill counter's 30 px, the name plate's 24 px) with their hover texts.
    #[test]
    fn the_element_rows_take_vanilla_s_sizes_and_hover_texts() {
        use crate::bestiary_info::{InfoCategory, InfoElementIn, InfoRowIn};
        use crate::bestiary_rows::StatsRow;
        let stats = |monetary: i32| {
            InfoRowIn::Stats(StatsRow { life_max: 50, damage: 7, defense: 2, knockback_word: "None".into(), monetary, hide_stats: false, hover: ["Life", "Attack", "Defense", "Knockback"].map(String::from) })
        };
        let mk = |row| InfoElementIn { category: InfoCategory::Misc, priority: 0.0, row: Some(row) };
        let rows = vec![
            mk(InfoRowIn::NamePlate { name: "Slime".into() }),
            mk(stats(0)),
            mk(stats(12_000)),
            mk(InfoRowIn::Spawn { name: "Forest".into(), frame: [3, 1] }),
            mk(InfoRowIn::KillCounter { count: 12, hover: "Slain".into() }),
            mk(InfoRowIn::Flavor { text: "A gooey blob.".into() }),
        ];
        let mut s = screen_with(vec![entry(UnlockState::CanShowDropsWithDropRates)], vec![vec![true]]);
        s.set_entry_info(vec![rows]);
        s.open(&input());
        let first = s.shown[0].0;
        click(&mut s, MouseKind::LeftClick, first, first);
        let height = |s: &BestiaryScreen, n: NodeId| s.tree().get(n).height.pixels;
        // Four stats tips per stats row, one for the spawn panel, one for the kill counter.
        let texts: Vec<&str> = s.info.tips.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, ["Life", "Attack", "Defense", "Knockback", "Life", "Attack", "Defense", "Knockback", "Forest", "Slain"]);
        let plain = s.tree().get(s.info.tips[0].node).parent.unwrap();
        let coins = s.tree().get(s.info.tips[4].node).parent.unwrap();
        // 66 + 4 for the bottom edge without coins; 66 + 4 (separator) + 34 (coin row) + 4 with them.
        assert_eq!(height(&s, plain), 70.0);
        assert_eq!(height(&s, coins), 108.0);
        assert_eq!(height(&s, s.info.tips[8].node), 34.0, "the spawn panel");
        let counter = s.tree().get(s.info.tips[9].node).parent.unwrap();
        assert_eq!(height(&s, counter), 30.0, "the kill counter's row");
        // A hovered stats icon feeds the mouse text.
        let node = s.info.tips[1].node;
        s.ui.tree.get_mut(node).is_mouse_hovering = true;
        let mut out = Vec::new();
        s.hovered_items(&mut out);
        assert_eq!(out, vec![BestiaryOut::MouseText("Attack".into())]);
    }

    #[test]
    fn a_stats_row_of_an_unknown_state_reads_question_marks() {
        use crate::bestiary_info::{InfoCategory, InfoElementIn, InfoRowIn};
        use crate::bestiary_rows::StatsRow;
        let row = InfoRowIn::Stats(StatsRow { life_max: 50, damage: 7, defense: 2, knockback_word: "None".into(), monetary: 0, hide_stats: false, hover: Default::default() });
        let el = vec![InfoElementIn { category: InfoCategory::Stats, priority: 0.0, row: Some(row) }];
        let mut s = screen_with(vec![entry(UnlockState::CanShowPortraitOnly)], vec![vec![true]]);
        s.set_entry_info(vec![el]);
        s.open(&input());
        let first = s.shown[0].0;
        click(&mut s, MouseKind::LeftClick, first, first);
        let tip = s.info.tips[0].node;
        let t = s.tree().get(tip).children()[0];
        assert!(matches!(&s.tree().get(t).widget, Widget::Text(w) if w.text == "???"), "CanShowStats_2 is the first state that shows the numbers");
    }

    #[test]
    fn a_locked_item_line_shows_the_lock_and_no_tooltip() {
        let mut s = four();
        let mut info = vec![Vec::new(); 4];
        info[0] = info_elements(5);
        s.set_entry_info(info);
        s.open(&input());
        let node = s.shown.iter().find(|&&(_, e)| e == 0).map(|&(n, _)| n).expect("entry 0 is shown");
        click(&mut s, MouseKind::LeftClick, node, node);
        assert_eq!(s.info.item_lines.len(), 1);
        assert_eq!(s.info.item_lines[0].item_id, 5);
        assert!(s.info.item_lines[0].hide_hover);
        // The hover border still follows the mouse (`MouseOver` is always wired).
        let line = s.info.item_lines[0].node;
        click(&mut s, MouseKind::MouseOver, line, line);
        assert!(matches!(&s.tree().get(line).widget, Widget::Panel(p) if p.border_color == crate::bestiary_info::FANCY_MOUSE_OVER));
        click(&mut s, MouseKind::MouseOut, line, line);
        assert!(matches!(&s.tree().get(line).widget, Widget::Panel(p) if p.border_color == crate::bestiary_info::INFO_BORDER));
    }

    #[test]
    fn the_exit_button_brightens_on_hover_and_dims_on_leave() {
        let mut s = four();
        s.open(&input());
        let exit = s.nodes.exit;
        click(&mut s, MouseKind::MouseOver, exit, exit);
        assert_eq!(panel_colors(&s, exit), (crate::bestiary_info::INFO_BG, crate::bestiary_info::FANCY_MOUSE_OVER));
        click(&mut s, MouseKind::MouseOut, exit, exit);
        assert_eq!(panel_colors(&s, exit), (opt::scale_color([63, 82, 151, 255], 0.8), [0, 0, 0, 255]));
    }

    #[test]
    fn the_search_box_shows_the_placeholder_in_gray_and_takes_the_text_with_its_ticker() {
        let mut s = four();
        s.open(&input());
        let text = s.nodes.search_text;
        assert_eq!(text_box(&s, text), ("Player Name".to_string(), [128, 128, 128, 255], false));
        let bx = s.nodes.search_box;
        click(&mut s, MouseKind::LeftClick, bx, bx);
        assert!(s.state.writing);
        assert_eq!(text_box(&s, text).2, true);
        s.set_search_text("ab");
        assert_eq!(text_box(&s, text), ("ab".to_string(), [255; 4], true));
        // A right click clears the text; the bar is already taking text, so it stays on.
        click(&mut s, MouseKind::RightClick, bx, bx);
        assert!(s.state.writing);
        assert_eq!(text_box(&s, text), ("Player Name".to_string(), [128, 128, 128, 255], true));
    }
}
