//! The infinite items window of the creative menu (plan 70, 8g8b): `GameContent/UI/Elements/UICreativeInfiniteItemsDisplay.cs` lines 1-290
//! (the constructor 75, `BuildPage` 106, the hover 131-148, the panels 149-164, `BuildInfinitesMenuContents` 165-206 and the element
//! layout of `BuildSacrificeMenuContents` 207-290 up to the sacrifice panel, which is 8g8c). Pattern A: the window is an element of the
//! menu's tree (`creative_powers_menu.rs`, its placeholder is filled by [`build`]); the items are the grid (`creative_item_grid.rs`),
//! the filter row (`creative_filters.rs`), the search bar (the bestiary's `UIWrappedSearchBar` builder, `search_bar`) and the list
//! with its scroll bar.
//!
//! Client-kept state ([`InfiniteState`]): the page (`_showSacrificesInsteadOfInfinites`), the filter set (`EntryFilterer`'s active
//! filters), the search text (the caller's text: the OS keyboard, decision 127), the tracker identity and its last edit id
//! (`_lastTrackerCheckedForEdits`, `_lastCheckedVersionForEdits`) and the grid's contents (the sorted, filtered entries).
//!
//! Caller inputs ([`InfiniteInput`]): the local tracker's identity, its `ItemSacrifices.LastEditId`, and the items with research
//! progress in the order of `ForEachItemWithResearchProgress`, mapped through `ContentSamples.ItemsByType` ([`ItemEntry`]).
//!
//! Out events ([`InfiniteOut`]): the grid's events (`ItemSlot.Handle`, the newly-researched clear, the mouse interface), the filter
//! tabs' events (`Sound(12)`, the name while hovered, `OptionClicked`), `MouseInterface` while the panels are hovered
//! (`Hover_OnUpdate`), and the search box's open and cancel clicks (the virtual keyboard is dropped, decision 127: the box takes the OS
//! keyboard through the caller).
//!
//! Gaps: the gamepad snap points (decision 127); `CustomOpenVirtualKeyboard` and `GoBackFromVirtualKeyboard` (dropped); the search
//! box's own text ticker and caret (the 8g6 search draw, not built here); the tab hover sound is only emitted by the caller's
//! `creative_filters::mouse_over` on an enter event (no enter event here); the grid's flags are read from the caller's progress at each
//! draw (vanilla reads the tracker in the grid's draw).

use std::collections::HashMap;

use crate::bestiary_options::Rgba;
use crate::bestiary_screen::{search_bar, set_panel_colors};
use crate::creative_filters::{self, FilterNodes, FilterOut, FilterSet, FilterTheme};
use crate::creative_item_filters::{self as filters, ItemEntry, ItemFilter, ICONS, WINDOW_FILTERS};
use crate::creative_item_grid::{self as grid, GridDraw, GridItem, GridOut};
use crate::creative_item_sorting::{sort_entries, WINDOW_PRIORITIZED, WINDOW_STEPS};
use crate::creative_powers_menu::InfinitePage;
use crate::creative_sacrifice::{self as sacrifice, SacrificeDraw, SacrificeNodes, SacrificeOut, SacrificeRequest, SacrificeResult, SacrificeState, SacrificeTexts, SacrificeView};
use crate::draw::Assets;
use crate::list;
use crate::style::{Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::widgets;

/// `SetBasicSizesForCreativeSacrificeOrInfinitesPanel`: `Height = -38` (of the parent), `Top = 38` pixels.
pub const PANEL_TOP: f32 = 38.0;
/// `uIList`: `Width = -25`, `Height = -28` (of the panel).
pub const LIST_WIDTH_LOSS: f32 = 25.0;
pub const LIST_HEIGHT_LOSS: f32 = 28.0;
/// The scroll bar: `num = 4`, `Height = -28 - num * 2`, `Top = -num`.
pub const SCROLL_PAD: f32 = 4.0;
/// The filter row's `Left` (20 pixels) in the infinites container.
pub const FILTER_LEFT: f32 = 20.0;
/// `Color(63, 82, 151)`: the default panel background before the `* 0.7` of `UIPanel` and the `* 0.8` of `CreateBasicPanel`.
pub const PANEL_BASE: Rgba = [63, 82, 151, 255];
/// `Color.Black` (the default border) before `* 0.8`.
pub const BLACK: Rgba = [0, 0, 0, 255];
/// The placeholder text colour of the search box (`Color.Gray`), and the text colour when it has text (`White`).
pub const SEARCH_PLACEHOLDER: Rgba = [128, 128, 128, 255];
pub const SEARCH_TEXT: Rgba = [255, 255, 255, 255];

/// The panel background and border of `CreateBasicPanel`: `(63, 82, 151) * 0.7 * 0.8` (truncating, decision 98) and `Black * 0.8`.
pub fn panel_colours() -> (Rgba, Rgba) {
    use crate::bestiary_options::scale_color;
    (scale_color(scale_color(PANEL_BASE, 0.7), 0.8), scale_color(BLACK, 0.8))
}

/// The client-kept state of the window (UI only).
#[derive(Clone, Debug, PartialEq)]
pub struct InfiniteState {
    /// `_showSacrificesInsteadOfInfinites` (set by [`set_page`]).
    pub show_sacrifices: bool,
    /// The filter set: the available filters of [`filters::WINDOW_FILTERS`] and the active ones in order.
    pub filters: FilterSet,
    /// The search text as typed (blank means no search: `SetSearchFilter`).
    pub search: String,
    /// `_lastTrackerCheckedForEdits` (the tracker's identity) and `_lastCheckedVersionForEdits` (its last edit id, -1 at first).
    pub last_tracker: Option<u64>,
    pub last_edit_id: i32,
    /// The grid's contents: the filtered and sorted entries, as the grid shows them.
    pub contents: Vec<GridItem>,
    /// The sacrifice page's state (8g8c).
    pub sacrifice: SacrificeState,
}

/// The element ids of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct InfiniteNodes {
    pub window: NodeId,
    /// The infinites container (`_containerInfinites`) and the sacrifice container (`_containerSacrifice`, filled by 8g8c).
    pub infinites: NodeId,
    pub sacrifice: NodeId,
    /// The sacrifice panel and its children (8g8c).
    pub sacrifice_nodes: SacrificeNodes,
    /// The infinites panel (`CreateBasicPanel`), the wrapped search bar and its text box, the list, the grid, the scroll bar.
    pub panel: NodeId,
    pub search: NodeId,
    pub search_box: NodeId,
    pub search_text: NodeId,
    pub list: NodeId,
    pub grid: NodeId,
    pub scrollbar: NodeId,
    /// The filter row and its tabs and icons.
    pub filters: FilterNodes,
}

/// The texts the window draws, as the caller localizes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfiniteTexts {
    /// `UIWrappedSearchBar`'s empty text.
    pub search_placeholder: String,
    /// `CreativePowers.ConfirmInfiniteItemSacrifice`.
    pub confirm_label: String,
}

/// The caller inputs of the window (per frame).
#[derive(Clone, Copy, Debug)]
pub struct InfiniteInput<'a> {
    /// The identity of the local `CreativeUnlocksTracker` (a change of tracker resets the edit id).
    pub tracker_id: u64,
    /// `ItemSacrifices.LastEditId`.
    pub last_edit_id: i32,
    /// The items with research progress, in `ForEachItemWithResearchProgress` order, as `ItemEntry` records.
    pub progress: &'a [ItemEntry],
    /// The slot's sacrifice numbers and the mouse item (8g8c).
    pub sacrifice: SacrificeView,
}

/// The out events of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum InfiniteOut {
    Grid(GridOut),
    Filter(FilterOut),
    /// `Main.LocalPlayer.mouseInterface = true` while a panel is hovered (`Hover_OnUpdate`).
    MouseInterface,
    /// The search button or box was clicked: the caller opens the text input (the OS keyboard).
    SearchOpen,
    /// The search cancel button was clicked: the text is cleared (`searchCancelButton_OnClick`).
    SearchCleared,
    /// The sacrifice page's events (8g8c).
    Sacrifice(SacrificeOut),
}

/// The draw record of the infinites page: the panel, the search box, the grid's cells and the filter tabs.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelDraw {
    pub rect: Rect,
    pub background: Rgba,
    pub border: Rgba,
}

/// The search box: its rectangle, the text shown (the placeholder when empty) and its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchDraw {
    pub rect: Rect,
    pub text: String,
    pub colour: Rgba,
}

/// One filter tab: its frame (`SetFrame(2, 4, ...)`), the icon's colour, the icon's source frame in [`ICONS`] and its rectangle.
#[derive(Clone, Debug, PartialEq)]
pub struct TabDraw {
    pub index: usize,
    pub frame: Rect,
    pub icon_colour: Rgba,
    pub icon_source: [i32; 4],
    pub icon_rect: Rect,
}

/// The draw record of the window (the infinites page; the sacrifice page is 8g8c).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct InfiniteDraw {
    pub panel: Option<PanelDraw>,
    pub search: Option<SearchDraw>,
    pub grid: Option<GridDraw>,
    pub tabs: Vec<TabDraw>,
    /// The sacrifice page (8g8c), on the research page only.
    pub sacrifice: Option<SacrificeDraw>,
}

fn container(tree: &mut ElementTree, name: &str) -> NodeId {
    let id = tree.new_element(name, KIND_ELEMENT);
    tree.set_padding(id, 0.0);
    let e = tree.get_mut(id);
    e.width = SD::new(0.0, 1.0);
    e.height = SD::new(0.0, 1.0);
    id
}

/// The constructor and `BuildPage`: the window's two containers, the infinites panel with the search bar, the list and its scroll
/// bar, the item grid, the filter row (at `Left` 20), and the first contents. `window` is the menu's placeholder element, which must
/// have no children yet.
pub fn build(tree: &mut ElementTree, assets: &Assets, window: NodeId, input: &InfiniteInput, texts: &InfiniteTexts) -> (InfiniteState, InfiniteNodes) {
    let infinites = container(tree, "UICreativeInfinitesContainer");
    tree.append(window, infinites);
    let sacrifice = container(tree, "UICreativeSacrificeContainer");
    tree.append(window, sacrifice);
    let sacrifice_nodes = sacrifice::build(tree, assets, sacrifice, &SacrificeTexts { confirm_label: texts.confirm_label.clone() });

    // CreateBasicPanel: the full width, 38 less than the parent, 38 from the top.
    let panel = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(panel);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(-PANEL_TOP, 1.0);
        e.top = SD::from_pixels(PANEL_TOP);
    }
    let (background, border) = panel_colours();
    set_panel_colors(tree, panel, background, border);
    tree.append(infinites, panel);

    // The search bar (UIWrappedSearchBar), the list, the scroll bar.
    let (search, search_box, search_text) = search_bar(tree, assets, panel);
    let list = list::new_list(tree, "UIList");
    {
        let e = tree.get_mut(list);
        e.width = SD::new(-LIST_WIDTH_LOSS, 1.0);
        e.height = SD::new(-LIST_HEIGHT_LOSS, 1.0);
        e.v_align = 1.0;
        e.h_align = 0.0;
    }
    tree.append(panel, list);
    let scrollbar = widgets::new_scrollbar(tree, assets, false);
    {
        let e = tree.get_mut(scrollbar);
        e.height = SD::new(-LIST_HEIGHT_LOSS - SCROLL_PAD * 2.0, 1.0);
        e.top = SD::from_pixels(-SCROLL_PAD);
        e.v_align = 1.0;
        e.h_align = 1.0;
    }
    tree.append(panel, scrollbar);
    list::set_scrollbar(tree, list, scrollbar);

    // The grid is created detached, then added to the list (`uIList.Add(_itemGrid)`).
    let holder = tree.new_element("UICreativeItemGridHolder", KIND_ELEMENT);
    let grid_node = grid::new_item_grid(tree, holder);
    list::add(tree, list, grid_node);

    // The filter row at Left 20 in the infinites container, after the panel (the same order as vanilla).
    let set = filters::window_filter_set(assets.get(ICONS).size);
    let filter_nodes = creative_filters::build(tree, assets, infinites, &set, FilterTheme::Blue);
    tree.get_mut(filter_nodes.root).left = SD::from_pixels(FILTER_LEFT);

    let nodes = InfiniteNodes {
        window,
        infinites,
        sacrifice,
        sacrifice_nodes,
        panel,
        search,
        search_box,
        search_text,
        list,
        grid: grid_node,
        scrollbar,
        filters: filter_nodes,
    };
    let mut state = InfiniteState {
        show_sacrifices: false,
        filters: set,
        search: String::new(),
        last_tracker: None,
        last_edit_id: -1,
        contents: Vec::new(),
        sacrifice: SacrificeState::default(),
    };
    update_contents(tree, &nodes, &mut state, input.progress);
    (state, nodes)
}

/// `UpdateContents`: the progress entries that fit the search and the active filters, sorted by the window's steps (the list's
/// `Sort`), become the grid's contents.
pub fn update_contents(tree: &mut ElementTree, nodes: &InfiniteNodes, state: &mut InfiniteState, progress: &[ItemEntry]) {
    let active: Vec<ItemFilter> = filters::active_kinds(&state.filters);
    let search = filters::normalize_search(&state.search);
    let mut shown: Vec<ItemEntry> = progress.iter().filter(|e| filters::entry_fits(search, &active, e)).cloned().collect();
    sort_entries(&mut shown, &WINDOW_STEPS, WINDOW_PRIORITIZED);
    state.contents = shown
        .iter()
        .map(|e| GridItem { item_type: e.item_type, fully_researched: e.fully_researched, newly_researched: e.newly_researched })
        .collect();
    grid::update_size(tree, nodes.grid, state.contents.len());
}

/// `UICreativeInfiniteItemsDisplay_OnUpdate`: the tracker and edit check (a change rebuilds the contents), the attached container
/// (the page's), and the mouse interface while a panel is hovered. The sacrifice animation is 8g8c's.
pub fn update(tree: &mut ElementTree, nodes: &InfiniteNodes, state: &mut InfiniteState, input: &InfiniteInput, rng: &mut dyn FnMut() -> [f32; 2]) -> Vec<InfiniteOut> {
    if state.last_tracker != Some(input.tracker_id) {
        state.last_tracker = Some(input.tracker_id);
        state.last_edit_id = -1;
    }
    if state.last_edit_id != input.last_edit_id {
        state.last_edit_id = input.last_edit_id;
        update_contents(tree, nodes, state, input.progress);
    }
    tree.remove_all_children(nodes.window);
    tree.append(nodes.window, if state.show_sacrifices { nodes.sacrifice } else { nodes.infinites });
    // `UIDynamicItemCollection.Recalculate` measures it each time: contents that came before the page was laid out had no width to be counted by, and the
    // grid was no line high, so that nothing on it could be pointed at.
    if !state.show_sacrifices {
        let before = tree.get(nodes.grid).min_height;
        grid::update_size(tree, nodes.grid, state.contents.len());
        if tree.get(nodes.grid).min_height != before {
            tree.recalculate(nodes.window);
        }
    }
    // UpdateSacrificeAnimation: every update, on either page.
    sacrifice::tick(&mut state.sacrifice);
    let mut outs = Vec::new();
    if state.show_sacrifices {
        outs.extend(sacrifice::update(tree, &nodes.sacrifice_nodes, &mut state.sacrifice, &input.sacrifice, rng).into_iter().map(InfiniteOut::Sacrifice));
    }
    if hovered(tree, nodes, state) {
        outs.push(InfiniteOut::MouseInterface);
    }
    outs
}

/// `_hovered`: the panels and the filter row are hovered (the sacrifice panel is 8g8c's).
fn hovered(tree: &ElementTree, nodes: &InfiniteNodes, state: &InfiniteState) -> bool {
    if state.show_sacrifices {
        return tree.get(nodes.sacrifice_nodes.panel).is_mouse_hovering;
    }
    tree.get(nodes.panel).is_mouse_hovering || tree.get(nodes.filters.root).is_mouse_hovering
}

/// `SetPageTypeToShow`.
pub fn set_page(state: &mut InfiniteState, page: InfinitePage) {
    state.show_sacrifices = page == InfinitePage::Research;
}

/// `OnClickingOption` of the filter row (a tab's click): the set's click rule, then the contents are rebuilt.
pub fn click_filter(tree: &mut ElementTree, nodes: &InfiniteNodes, state: &mut InfiniteState, progress: &[ItemEntry], index: usize) {
    if index >= state.filters.available.len() {
        return;
    }
    state.filters.click(index);
    update_contents(tree, nodes, state, progress);
}

/// The search text changed (`OnSearchContentsChanged`): the caller's text (the OS keyboard), then the contents are rebuilt.
pub fn set_search(tree: &mut ElementTree, nodes: &InfiniteNodes, state: &mut InfiniteState, progress: &[ItemEntry], text: &str) {
    state.search = text.to_string();
    update_contents(tree, nodes, state, progress);
}

/// A left click on a node of the window: the search box or its button (`SearchOpen`), the search cancel (`SearchCleared`, the text
/// is cleared), or a filter tab (its click rule). Other nodes are not the window's.
pub fn click(tree: &mut ElementTree, nodes: &InfiniteNodes, state: &mut InfiniteState, input: &InfiniteInput, target: NodeId) -> Vec<InfiniteOut> {
    let progress = input.progress;
    if state.show_sacrifices {
        if target == nodes.sacrifice_nodes.confirm {
            return vec![InfiniteOut::Sacrifice(sacrifice::request(&input.sacrifice))];
        }
        return Vec::new();
    }
    if target == nodes.search || target == nodes.search_box || target == nodes.search_text {
        return vec![InfiniteOut::SearchOpen];
    }
    if tree.get(nodes.search_box).children().last().copied() == Some(target) {
        set_search(tree, nodes, state, progress, "");
        return vec![InfiniteOut::SearchCleared];
    }
    if let Some(index) = nodes.filters.tabs.iter().position(|&t| t == target) {
        click_filter(tree, nodes, state, progress, index);
    }
    Vec::new()
}

/// `SacrificeWhatYouCan` (the menu's forward): the request for the caller's sacrifice.
pub fn sacrifice_what_you_can(input: &InfiniteInput) -> Vec<InfiniteOut> {
    vec![InfiniteOut::Sacrifice(sacrifice::request(&input.sacrifice))]
}

/// The caller's reply to a sacrifice request (`SacrificeItem`'s result and the amount it took).
pub fn apply_sacrifice_result(state: &mut InfiniteState, req: SacrificeRequest, result: SacrificeResult, amount_sacrificed: i32) {
    sacrifice::apply_result(&mut state.sacrifice, req, result, amount_sacrificed);
}

/// `StopPlayingAnimation` (the menu's forward).
pub fn stop_playing_animation(state: &mut InfiniteState) {
    sacrifice::stop(&mut state.sacrifice);
}

/// The grid's items with the caller's current research flags (the grid reads the tracker when it draws).
fn current_items(contents: &[GridItem], progress: &[ItemEntry]) -> Vec<GridItem> {
    let flags: HashMap<i32, (bool, bool)> = progress.iter().map(|e| (e.item_type, (e.fully_researched, e.newly_researched))).collect();
    contents
        .iter()
        .map(|g| {
            let (fully, newly) = flags.get(&g.item_type).copied().unwrap_or((g.fully_researched, g.newly_researched));
            GridItem { item_type: g.item_type, fully_researched: fully, newly_researched: newly }
        })
        .collect()
}

/// `Draw`: the infinites page (the panel, the search box, the grid over the list's culling area, and the filter tabs; each tab's update
/// runs here: its name while hovered, its frame and icon colour) or the sacrifice page (8g8c). `mouse` is the mouse position and
/// `ignore_mouse_interface` `PlayerInput.IgnoreMouseInterface`.
pub fn draw(
    tree: &ElementTree,
    assets: &Assets,
    nodes: &InfiniteNodes,
    state: &InfiniteState,
    progress: &[ItemEntry],
    texts: &InfiniteTexts,
    mouse: [i32; 2],
    ignore_mouse_interface: bool,
) -> (InfiniteDraw, Vec<InfiniteOut>) {
    let mut record = InfiniteDraw::default();
    let mut outs = Vec::new();
    if state.show_sacrifices {
        let texts = SacrificeTexts { confirm_label: texts.confirm_label.clone() };
        record.sacrifice = Some(sacrifice::draw(tree, assets, &nodes.sacrifice_nodes, &state.sacrifice, &texts));
        return (record, outs);
    }
    let (background, border) = panel_colours();
    record.panel = Some(PanelDraw { rect: tree.dimensions(nodes.panel).to_rectangle(), background, border });

    let (text, colour) = if state.search.is_empty() { (texts.search_placeholder.clone(), SEARCH_PLACEHOLDER) } else { (state.search.clone(), SEARCH_TEXT) };
    record.search = Some(SearchDraw { rect: tree.dimensions(nodes.search).to_rectangle(), text, colour });

    // `GetViewCullingArea`: the list's own rectangle.
    let cull = tree.dimensions(nodes.list).to_rectangle();
    let items = current_items(&state.contents, progress);
    let (grid_draw, grid_outs) = grid::draw(tree, nodes.grid, &items, cull, mouse, ignore_mouse_interface);
    record.grid = Some(grid_draw);
    outs.extend(grid_outs.into_iter().map(InfiniteOut::Grid));

    let tex = assets.get(creative_filters::theme_texture(FilterTheme::Blue)).size;
    let icon_tex = assets.get(ICONS).size;
    for index in 0..state.filters.available.len() {
        let tab = nodes.filters.tabs[index];
        let hovered_tab = tree.get(tab).is_mouse_hovering;
        let (frame, icon_colour, tab_outs) = creative_filters::update_tab(&state.filters, index, tex, hovered_tab);
        outs.extend(tab_outs.into_iter().map(InfiniteOut::Filter));
        record.tabs.push(TabDraw {
            index,
            frame,
            icon_colour,
            icon_source: filters::icon_frame_rect(icon_tex, WINDOW_FILTERS[index]),
            icon_rect: tree.dimensions(nodes.filters.icons[index]).to_rectangle(),
        });
    }
    if hovered(tree, nodes, state) {
        outs.push(InfiniteOut::MouseInterface);
    }
    (record, outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creative_item_filters::window_filter_set;
    use crate::creative_sacrifice::SacrificeView;
    use crate::style::CalculatedStyle;

    fn entry(item_type: i32, name: &str, group: i32, newly: bool, fully: bool) -> ItemEntry {
        ItemEntry {
            damage: 5,
            creative_group: group,
            newly_researched: newly,
            fully_researched: fully,
            ..ItemEntry::new(item_type, name)
        }
    }

    fn progress() -> Vec<ItemEntry> {
        vec![
            entry(10, "Zeta Blade", 2, false, false),
            entry(11, "Alpha Rod", 1, false, true),
            ItemEntry { material: true, creative_group: 1, ..ItemEntry::new(12, "Ore") },
            entry(13, "Beta Bow", 1, true, false),
        ]
    }

    fn setup() -> (ElementTree, Assets, NodeId, InfiniteNodes, InfiniteState) {
        let mut tree = ElementTree::new([1920.0, 1080.0], 1.0);
        let root = tree.new_element("root", KIND_ELEMENT);
        tree.get_mut(root).width = SD::from_pixels(1920.0);
        tree.get_mut(root).height = SD::from_pixels(1080.0);
        let mut assets = Assets::new();
        let fonts = crate::bestiary_screen::tests::empty_fonts(&mut assets);
        assets.set_fonts(fonts);
        assets.add(ICONS, 1100, 40);
        for (n, w, h) in [(crate::creative_sacrifice::COG_TEXTURES[0], 24, 24), (crate::creative_sacrifice::COG_TEXTURES[1], 20, 20), (crate::creative_sacrifice::COG_TEXTURES[2], 30, 30), (crate::creative_sacrifice::SLOTS, 50, 50), (crate::creative_sacrifice::PISTONS, 40, 90), (crate::creative_sacrifice::SPARK, 6, 6)] {
            assets.add(n, w, h);
        }
        assets.add(creative_filters::TABS_BLUE, 64, 160);
        for n in ["Images/UI/Bestiary/Button_Search", "Images/UI/SearchCancel"] {
            assets.add(n, 28, 28);
        }
        assets.add("Images/UI/Bestiary/Button_Search_Border", 32, 32);
        assets.add("Images/UI/PanelBackground", 28, 28);
        assets.add("Images/UI/PanelBorder", 28, 28);
        assets.add("Images/UI/Scrollbar", 20, 16);
        assets.add("Images/UI/ScrollbarInner", 20, 16);
        assets.add("Images/MagicPixel", 1, 1);
        let window = tree.new_element("UICreativeInfiniteItemsDisplay", KIND_ELEMENT);
        {
            let e = tree.get_mut(window);
            e.width = SD::from_pixels(480.0);
            e.height = SD::from_pixels(500.0);
        }
        tree.append(root, window);
        let p = progress();
        let input = InfiniteInput { tracker_id: 1, last_edit_id: 0, progress: &p, sacrifice: SacrificeView::default() };
        let texts = InfiniteTexts { search_placeholder: "Search".into(), confirm_label: "Confirm".into() };
        let (state, nodes) = build(&mut tree, &assets, window, &input, &texts);
        tree.recalculate(root);
        (tree, assets, root, nodes, state)
    }

    fn names(state: &InfiniteState) -> Vec<i32> {
        state.contents.iter().map(|g| g.item_type).collect()
    }

    #[test]
    fn the_first_contents_are_the_sorted_entries_unlock_first_then_group_then_name() {
        let (_tree, _assets, _root, _nodes, state) = setup();
        // Beta Bow is newly researched (first); Alpha Rod is fully researched; then Ore (group 1), then Zeta Blade (group 2).
        assert_eq!(names(&state), vec![13, 11, 12, 10]);
        assert_eq!(state.last_edit_id, -1, "the build leaves the edit id unset (BuildPage)");
    }

    #[test]
    fn a_filter_click_keeps_only_the_items_of_that_filter() {
        let (mut tree, _assets, _root, nodes, mut state) = setup();
        let p = progress();
        // Index 9 is Materials in the window's order.
        click_filter(&mut tree, &nodes, &mut state, &p, 9);
        assert_eq!(names(&state), vec![12]);
        // A second click on the same filter removes it: every entry shows again.
        click_filter(&mut tree, &nodes, &mut state, &p, 9);
        assert_eq!(state.contents.len(), 4);
    }

    #[test]
    fn a_search_keeps_the_entries_whose_tooltip_contains_the_text() {
        let (mut tree, _assets, _root, nodes, mut state) = setup();
        let p = progress();
        set_search(&mut tree, &nodes, &mut state, &p, "rod");
        assert_eq!(names(&state), vec![11]);
        set_search(&mut tree, &nodes, &mut state, &p, "   ");
        assert_eq!(state.contents.len(), 4, "a blank search is no search");
    }

    #[test]
    fn the_edit_id_rebuilds_the_contents_and_a_new_tracker_resets_it() {
        let (mut tree, _assets, _root, nodes, mut state) = setup();
        let full = progress();
        let first = InfiniteInput { tracker_id: 1, last_edit_id: 0, progress: &full, sacrifice: SacrificeView::default() };
        update(&mut tree, &nodes, &mut state, &first, &mut || [0.0, 0.0]);
        assert_eq!(state.contents.len(), 4);
        let mut p = progress();
        p.retain(|e| e.item_type != 10);
        let input = InfiniteInput { tracker_id: 1, last_edit_id: 0, progress: &p, sacrifice: SacrificeView::default() };
        update(&mut tree, &nodes, &mut state, &input, &mut || [0.0, 0.0]);
        assert_eq!(state.contents.len(), 4, "the same edit id keeps the contents");
        let input2 = InfiniteInput { tracker_id: 1, last_edit_id: 1, progress: &p, sacrifice: SacrificeView::default() };
        update(&mut tree, &nodes, &mut state, &input2, &mut || [0.0, 0.0]);
        assert_eq!(names(&state), vec![13, 11, 12]);
        let input3 = InfiniteInput { tracker_id: 2, last_edit_id: 1, progress: &p, sacrifice: SacrificeView::default() };
        update(&mut tree, &nodes, &mut state, &input3, &mut || [0.0, 0.0]);
        assert_eq!(state.last_tracker, Some(2));
        assert_eq!(state.last_edit_id, 1);
    }

    #[test]
    fn the_page_chooses_the_container_and_the_research_page_draws_nothing_here() {
        let (mut tree, assets, _root, nodes, mut state) = setup();
        let p = progress();
        let input = InfiniteInput { tracker_id: 1, last_edit_id: 0, progress: &p, sacrifice: SacrificeView::default() };
        update(&mut tree, &nodes, &mut state, &input, &mut || [0.0, 0.0]);
        assert_eq!(tree.get(nodes.window).children(), &[nodes.infinites]);
        set_page(&mut state, InfinitePage::Research);
        update(&mut tree, &nodes, &mut state, &input, &mut || [0.0, 0.0]);
        assert_eq!(tree.get(nodes.window).children(), &[nodes.sacrifice]);
        let (record, outs) = draw(&tree, &assets, &nodes, &state, &p, &InfiniteTexts { search_placeholder: "Search".into(), confirm_label: "Confirm".into() }, [0, 0], false);
        assert!(record.panel.is_none() && record.grid.is_none() && record.tabs.is_empty());
        let sacrifice = record.sacrifice.expect("the sacrifice page is drawn");
        assert_eq!(sacrifice.count, "???", "an empty slot with nothing remembered, after the update ran");
        assert_eq!(sacrifice.cogs.len(), 6);
        assert!(outs.is_empty());
    }

    #[test]
    fn contents_that_came_before_the_layout_are_measured_at_the_next_update() {
        let (mut tree, _assets, _root, nodes, mut state) = setup();
        let p = progress();
        let input = InfiniteInput { tracker_id: 1, last_edit_id: 0, progress: &p, sacrifice: SacrificeView::default() };
        update(&mut tree, &nodes, &mut state, &input, &mut || [0.0, 0.0]);
        assert!(!state.contents.is_empty());
        tree.get_mut(nodes.grid).min_height = crate::style::StyleDimension::from_pixels(0.0);
        tree.recalculate(nodes.window);
        assert_eq!(tree.dimensions(nodes.grid).height, 0.0);
        update(&mut tree, &nodes, &mut state, &input, &mut || [0.0, 0.0]);
        assert!(tree.dimensions(nodes.grid).height >= 44.0, "a grid without height cannot be pointed at");
    }

    #[test]
    fn the_panel_is_the_window_less_38_at_the_top_with_the_blend_colours() {
        let (tree, _assets, _root, nodes, _state) = setup();
        let d = tree.dimensions(nodes.panel);
        assert_eq!(d.width, 480.0);
        assert_eq!(d.height, 500.0 - PANEL_TOP);
        assert_eq!(d.y - tree.dimensions(nodes.window).y, PANEL_TOP);
        let (bg, border) = panel_colours();
        assert_eq!(bg, [35, 45, 84, 142]);
        assert_eq!(border, [0, 0, 0, 204]);
    }

    #[test]
    fn the_draw_has_the_panel_search_grid_cells_and_one_tab_per_filter() {
        let (mut tree, assets, _root, nodes, state) = setup();
        let p = progress();
        tree.get_mut(nodes.grid).is_mouse_hovering = false;
        let (record, _outs) = draw(&tree, &assets, &nodes, &state, &p, &InfiniteTexts { search_placeholder: "Search".into(), confirm_label: "Confirm".into() }, [-1, -1], false);
        assert!(record.panel.is_some());
        let search = record.search.clone().expect("the search box");
        assert_eq!(search.text, "Search");
        assert_eq!(search.colour, SEARCH_PLACEHOLDER);
        assert_eq!(record.grid.as_ref().expect("the grid").cells.len(), 4);
        assert_eq!(record.tabs.len(), 11);
        assert_eq!(record.tabs[0].icon_source, filters::icon_frame_rect(assets.get(ICONS).size, ItemFilter::Weapon));
    }

    #[test]
    fn the_filter_set_and_the_window_filters_agree_in_count_and_order() {
        let set = window_filter_set([1100, 40]);
        assert_eq!(set.available.len(), WINDOW_FILTERS.len());
        let _ = CalculatedStyle::new(0.0, 0.0, 0.0, 0.0);
    }
}
