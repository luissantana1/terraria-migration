//! The bestiary screen `UIBestiaryTest` (plan 70, 8g6a: the setup, the panels, the layout and the grid, filter, sort and search
//! wiring), `GameContent/UI/States/UIBestiaryTest.cs` lines 1-352 (the constructor 54-63, `BuildPage` 69-158, the progress bar
//! 159-222, back and forward 223-259, sort and filter buttons 260-304, the search 305-347, the grid range 348-352).
//!
//! `UIBestiaryTest` is the shipped bestiary screen (plan 70, 8g scope correction 1): only its name says "test".
//!
//! Pattern A: the screen is an element tree (`tree.rs`), owned by its [`UserInterface`] (`user_interface.rs`), so the mouse
//! goes through vanilla's dispatch (`input.rs`). The sort and filter grids are built here and kept DETACHED until they are
//! opened (vanilla appends them to the bestiary space on click); the grid's buttons are filled by 8g6b.
//!
//! Caller inputs (decision 129; none is read from the game): the entry list ([`EntryIn`], the database's order), the filters
//! ([`FilterIn`]) with the fit matrix `fits[filter][entry]`, the sort steps (name and `HiddenFromSortOptions`), the three
//! callbacks ([`Callbacks`]: the step comparison, `UpdateBeforeSorting`, the search mask of `Filters.BySearch`) and the
//! localized texts ([`BestiaryTexts`], keyed by the vanilla language keys). The textures are the [`Assets`] table.
//!
//! Gamepad link points (`searchButtonLink`, the snap points) are NOT ported (decision 127: step 9). The search box is a plain
//! text (the OS keyboard types into it, decision 127): its text is client state in [`BestiaryState::search`].
//!
//! Gaps: the search bar's own draw (`UISearchBar`'s text, caret and ticker) is not built here; the `UIBestiaryEntryInfoPage`
//! (8g6c) is a plain panel of the vanilla width and height; the faded exit button's hover colour is the draw's (not in this
//! part); `_progressPercentText` is never appended to the tree in vanilla, so it is kept as state only.

use crate::bestiary_grid::{self, EntryIn, GridState};
use crate::bestiary_info::{self, BestiaryInfoState, InfoElementIn, InfoNodes};
use crate::bestiary_options::{self as opt, FilterButton, FilterGrid, FilterIn, FilterState, Rgba, SortGrid, SortState};
use crate::draw::{draw_tree, Assets, DrawInput};
use crate::input::MouseKind;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::user_interface::UserInterface;
use crate::widgets::{self, Widget};
use trs_render::ui::{UiBatch, UiError};

/// `UIBestiaryEntryInfoPage`'s constructor width (`Width.Set(230f, 0f)`): the info column, and the sort and filter offsets.
pub const INFO_PAGE_WIDTH: f32 = 230.0;
/// `num` in `AddSortAndFilterButtons` (the gap of the info column).
pub const INFO_GAP: f32 = 17.0;
/// `new UIBestiaryTest` constructor: `num = Utils.ToInt(true) * 100` (the widths of the page are 700 to 900).
pub const WIDE_EXTRA: f32 = 100.0;
/// The panel colour of the bestiary page: `new Color(33, 43, 79) * 0.8f`.
pub const PAGE_PANEL: Rgba = [33, 43, 79, 255];
/// `new Color(35, 40, 83)`: the range panel, the search box and the filter and sort buttons' colour.
pub const DARK_PANEL: Rgba = [35, 40, 83, 255];

/// The localized texts the screen shows (vanilla's `Language.GetText` values, resolved by the caller).
#[derive(Clone, Debug, PartialEq)]
pub struct BestiaryTexts {
    /// `UI.Back` (the exit button).
    pub back: String,
    /// `BestiaryInfo.Filters` with the `{Count}` placeholder, e.g. `"Filters ({Count})"`.
    pub filters_format: String,
    /// `BestiaryInfo.PercentCollected` with the `{Percent}` placeholder, e.g. `"{Percent} Collected"`.
    pub percent_collected_format: String,
    /// The range text before the first fill (vanilla's `"9000-9999 (9001)"` placeholder).
    pub range_placeholder: String,
    /// `UIWrappedSearchBar`'s empty text: `Language.GetText("UI.PlayerNameSlot")` (the caller's localized value).
    pub search_placeholder: String,
}

/// One sort step as the caller gives it (`EntrySorter.Steps`): its display text, and `HiddenFromSortOptions`.
#[derive(Clone, Debug, PartialEq)]
pub struct SortStepIn {
    pub name: String,
    pub hidden: bool,
}

/// The callbacks the screen calls (the code of the bestiary filter and sort classes is the caller's).
pub struct Callbacks {
    /// `Steps[i].Compare(x, y)` over the original entry indexes (`x`, `y`) for step `i`.
    pub compare: Box<dyn Fn(usize, usize, usize) -> i32>,
    /// `IUpdateBeforeSorting.UpdateBeforeSorting` of an entry (its original index), run once per entry before each sort.
    pub before_sort: Box<dyn Fn(usize)>,
    /// `Filters.BySearch`: the fit of each entry (by original index) to a non-blank search text (lower-cased by the caller).
    pub search_mask: Box<dyn Fn(&str) -> Vec<bool>>,
}

/// Everything the screen is built from.
pub struct BestiaryInput {
    /// `PlayerInput.OriginalScreenSize` and `Main.UIScale` (the root is the screen over the scale).
    pub screen: [f32; 2],
    pub ui_scale: f32,
    /// The database's entries, in its order (`_originalEntriesList`).
    pub entries: Vec<EntryIn>,
    /// The database's filters (`AddFilters`), and `fits[filter][entry]` (`FitsFilter` over the original entries).
    pub filters: Vec<FilterIn>,
    pub fits: Vec<Vec<bool>>,
    /// The sort steps (`AddSortSteps`).
    pub sort_steps: Vec<SortStepIn>,
    pub texts: BestiaryTexts,
    pub callbacks: Callbacks,
    /// The texture sizes come from this table: the bestiary buttons, the panels, the colour bar and the search icons.
    pub assets: Assets,
}

/// The client-kept UI state of the screen (small, UI-only; the sort and filter and grid structs are in their own modules).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct BestiaryState {
    /// `_filterer`'s active and always-active filters (`bestiary_options::FilterState`).
    pub filter: FilterState,
    /// `_sorter`'s priority and the selected step (`bestiary_options::SortState`).
    pub sort: SortState,
    /// `_entryGrid`'s page (`bestiary_grid::GridState`).
    pub grid: GridState,
    /// The search text (`_filterer`'s search, as the caller typed it; blank means no search).
    pub search: String,
    /// `_selectedEntryButton`: the original index of the selected entry, if any.
    pub selected: Option<usize>,
    /// `_progressReport`: the total entries and the known ones (`GetUnlockProgress`).
    pub progress_total: usize,
    pub progress_known: f32,
    /// `_progressPercentText`'s text (kept as state: vanilla never appends the text).
    pub progress_text: String,
    /// `UISearchBar.ShowInputTicker` (`IsWritingText`): the text box takes the typed text and shows its caret.
    pub writing: bool,
}

/// A box that shows an NPC: whom, how large it is, and whether the pointer is on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureSlot {
    pub node: NodeId,
    pub npc: i32,
    pub size: [f32; 2],
    pub portrait: bool,
    pub hovered: bool,
}

/// The nodes of the screen that the later parts read (named as the vanilla fields).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Nodes {
    pub outer: NodeId,
    pub exit: NodeId,
    pub panel: NodeId,
    pub top: NodeId,
    pub middle: NodeId,
    pub bottom: NodeId,
    pub space: NodeId,
    pub info: NodeId,
    pub search: NodeId,
    pub search_box: NodeId,
    pub filter_button: NodeId,
    pub filter_text: NodeId,
    pub sort_button: NodeId,
    pub sort_text: NodeId,
    pub back: NodeId,
    pub forward: NodeId,
    pub range_panel: NodeId,
    pub range_text: NodeId,
    pub slider: NodeId,
    pub grid: NodeId,
    /// `UISearchBar`: the text box of the search (its text, caret and ticker).
    pub search_text: NodeId,
}

/// `UIBestiaryTest`: the screen, its interface and its client state.
pub struct BestiaryScreen {
    pub ui: UserInterface,
    pub(crate) root: NodeId,
    pub(crate) nodes: Nodes,
    pub(crate) entries: Vec<EntryIn>,
    pub(crate) filters: Vec<FilterIn>,
    pub(crate) fits: Vec<Vec<bool>>,
    pub(crate) sort_names: Vec<String>,
    pub(crate) texts: BestiaryTexts,
    pub(crate) callbacks: Callbacks,
    pub(crate) filter_grid: FilterGrid,
    pub(crate) sort_grid: SortGrid,
    pub(crate) filter_buttons: Vec<FilterButton>,
    /// The grid's buttons: the node and the original entry index it shows.
    pub(crate) shown: Vec<(NodeId, usize)>,
    /// What each of those buttons is made of.
    pub(crate) boxes: Vec<bestiary_grid::BoxNodes>,
    /// The large picture beside the list.
    pub(crate) portrait: Option<NodeId>,
    /// `_workingSetEntries`: the original indexes that fit the filters, sorted.
    pub(crate) working: Vec<usize>,
    pub state: BestiaryState,
    /// The assets of the page (the info rows and the separators are built from them).
    pub(crate) assets: Assets,
    /// The info page's own parts (the list, the bar and the border), built in `new`.
    pub(crate) info_nodes: InfoNodes,
    /// The info page's client state (the shown entry and the item lines).
    pub(crate) info: BestiaryInfoState,
    /// The caller's info elements of each entry (see `set_entry_info`).
    pub(crate) entry_info: Vec<Vec<InfoElementIn>>,
}

/// Registers a mouse handler on an element (vanilla's `OnLeftClick += ...`: the element's `listens` bit).
pub fn listen(tree: &mut ElementTree, id: NodeId, kind: MouseKind) {
    tree.get_mut(id).listens |= kind.bit();
}

/// The colours of a panel (`UIPanel.BackgroundColor` and `BorderColor`), for a plain panel or a text panel.
pub fn set_panel_colors(tree: &mut ElementTree, id: NodeId, background: Rgba, border: Rgba) {
    let panel = match &mut tree.get_mut(id).widget {
        Widget::Panel(p) => p,
        Widget::TextPanel(t) => &mut t.panel,
        _ => panic!("set_panel_colors on a non-panel"),
    };
    panel.background_color = background;
    panel.border_color = border;
}

/// `new UIImageButton(texture)` with `SetVisibility(1, 1)` and an optional hover border (`SetHoverImage`).
fn image_button(tree: &mut ElementTree, assets: &Assets, texture: &str, hover: Option<&str>) -> NodeId {
    let id = widgets::new_image_button(tree, assets, texture, None);
    if let Some(h) = hover {
        widgets::image_button_set_hover_image(tree, assets, id, h, None);
    }
    if let Widget::ImageButton(b) = &mut tree.get_mut(id).widget {
        b.set_visibility(1.0, 1.0);
    }
    id
}

/// The `Left` and `HAlign` of an element, set together (vanilla's `Left = new StyleDimension(...)` and `HAlign`).
fn place(tree: &mut ElementTree, id: NodeId, left: SD, h_align: f32) {
    let e = tree.get_mut(id);
    e.left = left;
    e.h_align = h_align;
}

impl BestiaryScreen {
    /// The constructor (C# 54-63) and `BuildPage` (69-158, 159-347): the page's element tree, with the sort and filter grids
    /// built and detached, and the grid empty. The contents are filled by [`BestiaryScreen::open`] (8g6b).
    pub fn new(input: BestiaryInput) -> Self {
        let BestiaryInput { screen, ui_scale, entries, filters, fits, sort_steps, texts, callbacks, assets } = input;
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIBestiaryTest");
        let sort_names: Vec<String> = sort_steps.iter().map(|s| s.name.clone()).collect();
        let visible: Vec<bool> = sort_steps.iter().map(|s| !s.hidden).collect();
        let state = BestiaryState {
            filter: FilterState::new(filters.len()),
            sort: SortState::default(),
            grid: GridState::new(entries.len()),
            ..BestiaryState::default()
        };
        let nodes = build_page(&mut tree, root, &assets, &texts, &visible);
        let info_nodes = bestiary_info::build_info_page(&mut tree, &assets, nodes.info);
        // `UIWrappedSearchBar`'s `SetContents(null, forced: true)` in its constructor: the placeholder, no bar size yet.
        show_search(&mut tree, &nodes, "", &texts.search_placeholder);
        // The sort and filter grids are detached until they are opened (`_bestiarySpace.Append` on click).
        let filter_grid = opt::new_filter_grid(&mut tree, nodes.space);
        tree.remove(filter_grid.grid);
        let sort_grid = opt::build_sort_grid(&mut tree, nodes.space, &visible);
        tree.remove(sort_grid.grid);
        listen(&mut tree, filter_grid.grid, MouseKind::LeftClick);
        listen(&mut tree, sort_grid.grid, MouseKind::LeftClick);
        // Some sizes are set after their element is appended (vanilla's `Left` in the initializer, then `Append`), and `Append`
        // only lays out the element it attaches: the root's layout is run once here, as `SetState` runs it on open.
        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = false;
        BestiaryScreen {
            ui,
            root,
            nodes,
            entries,
            filters,
            fits,
            sort_names,
            texts,
            callbacks,
            filter_grid,
            sort_grid,
            filter_buttons: Vec::new(),
            shown: Vec::new(),
            boxes: Vec::new(),
            portrait: None,
            working: Vec::new(),
            state,
            assets,
            info_nodes,
            info: BestiaryInfoState::default(),
            entry_info: Vec::new(),
        }
    }

    /// The screen's tree (the layout and the draws read it).
    /// Replaces the entries and their callbacks when the unlock states change (the tracker). The filter, sort, grid and search
    /// state stay; the working set is rebuilt from the new entries (`recalculate`).
    pub fn replace_entries(&mut self, entries: Vec<EntryIn>, callbacks: Callbacks) {
        self.state.grid.update_entries(entries.len());
        self.entries = entries;
        self.callbacks = callbacks;
        self.recalculate();
    }

    pub fn tree(&self) -> &ElementTree {
        &self.ui.tree
    }

    /// `UIBestiaryTest.Draw` (C# 519-524): the page's tree drawn from its root.
    pub fn draw(&mut self, input: DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        draw_tree(&mut self.ui.tree, self.root, input, batch)
    }

    /// The boxes on the page that show an NPC.
    pub fn picture_slots(&self) -> Vec<PictureSlot> {
        let slot = |node: NodeId, entry: usize, portrait: bool, hovered: bool| {
            let (e, d) = (self.entries.get(entry)?, self.ui.tree.dimensions(node));
            Some(PictureSlot { node, npc: e.npc.filter(|_| e.unlocked_icon)?, size: [d.width, d.height], portrait, hovered })
        };
        let grid = self.boxes.iter().zip(&self.shown).enumerate().filter_map(|(k, (b, s))| slot(b.icon, s.1, false, self.state.grid.hover == Some(k)));
        grid.chain(self.portrait.zip(self.info.shown).and_then(|(n, e)| slot(n, e, true, false))).collect()
    }

    /// The sprites of a slot, from the top left of its box.
    pub fn set_picture(&mut self, node: NodeId, sprites: Vec<trs_render::Sprite>) {
        if let Widget::Pictures(p) = &mut self.ui.tree.get_mut(node).widget {
            *p = sprites;
        }
    }

    /// The sounds the widgets asked for since the last call, in order (`ElementTree::sounds`, drained by the host).
    pub fn take_sounds(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.ui.tree.sounds)
    }
}

/// `BuildPage` (C# 69-158, the progress bar 159-222, back and forward 223-259, sort and filter 260-304, search 305-347): the
/// element tree of the page, in vanilla's order of `Append`s. Returns the nodes the later parts use.
fn build_page(tree: &mut ElementTree, root: NodeId, assets: &Assets, texts: &BestiaryTexts, visible: &[bool]) -> Nodes {
    let _ = visible;
    // `uIElement` (the outer container): 87.5 percent wide, clamped to 700 to 900 pixels, 180 down, 220 short of the screen.
    let outer = tree.new_element("UIElement", KIND_ELEMENT);
    {
        let e = tree.get_mut(outer);
        e.width = SD::new(0.0, 0.875);
        e.max_width = SD::from_pixels(800.0 + WIDE_EXTRA);
        e.min_width = SD::from_pixels(600.0 + WIDE_EXTRA);
        e.top = SD::from_pixels(180.0);
        e.height = SD::new(-220.0, 1.0);
        e.h_align = 0.5;
    }
    tree.append(root, outer);

    // `MakeExitButton`: a text panel "UI.Back" (scale 0.7, large), 50 pixels, 25 above the bottom edge.
    let exit = crate::text::new_text_panel(tree, assets, &texts.back, 0.7, true);
    {
        let e = tree.get_mut(exit);
        e.width = SD::new(-10.0, 0.5);
        e.height = SD::from_pixels(50.0);
        e.v_align = 1.0;
        e.h_align = 0.5;
        e.top = SD::from_pixels(-25.0);
    }
    listen(tree, exit, MouseKind::LeftDown);
    tree.append(outer, exit);

    // `uIPanel`: the page panel, 90 pixels short of its container, with its top and bottom padding cut by 4.
    let panel = widgets::new_panel(tree, assets, None);
    set_panel_colors(tree, panel, scale_page(), [0, 0, 0, 255]);
    {
        let e = tree.get_mut(panel);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(-90.0, 1.0);
    }
    tree.get_mut(panel).padding[1] -= 4.0;
    tree.get_mut(panel).padding[3] -= 4.0;
    tree.append(outer, panel);

    // `uIElement2`: the top bar, 24 pixels, at the top of the panel.
    let top = tree.new_element("UIElement", KIND_ELEMENT);
    {
        let e = tree.get_mut(top);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::from_pixels(24.0);
        e.v_align = 0.0;
    }
    tree.set_padding(top, 0.0);
    tree.append(panel, top);

    // `uBestiaryEntryInfoPage` (8g6c): the info column, appended to the middle row below.
    let info = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(info);
        e.width = SD::from_pixels(INFO_PAGE_WIDTH);
        e.height = SD::new(12.0, 1.0);
        e.h_align = 1.0;
    }

    // `AddSortAndFilterButtons`: the filter button and the sort button, to the left of the info column.
    let (filter_button, filter_text) = sort_or_filter_button(tree, assets, top, "Images/UI/Bestiary/Button_Filtering");
    place(tree, filter_button, SD::from_pixels(-INFO_PAGE_WIDTH - INFO_GAP), 1.0);
    listen(tree, filter_button, MouseKind::LeftClick);
    let (sort_button, sort_text) = sort_or_filter_button(tree, assets, top, "Images/UI/Bestiary/Button_Sorting");
    {
        let filter_w = tree.get(filter_button).width.pixels;
        place(tree, sort_button, SD::from_pixels(-INFO_PAGE_WIDTH - filter_w - 3.0 - INFO_GAP), 1.0);
    }
    listen(tree, sort_button, MouseKind::LeftClick);

    // The wrapped search bar (`UIWrappedSearchBar`): 24 pixels high, as wide as the info column, right aligned.
    let (search, search_box, search_text) = search_bar(tree, assets, top);
    {
        let e = tree.get_mut(search);
        e.width = SD::from_pixels(INFO_PAGE_WIDTH);
        e.h_align = 1.0;
    }

    // `AddBackAndForwardButtons`: the back and forward buttons, then the range panel.
    let back = image_button(tree, assets, "Images/UI/Bestiary/Button_Back", Some("Images/UI/Bestiary/Button_Border"));
    listen(tree, back, MouseKind::LeftClick);
    tree.append(top, back);
    let forward = image_button(tree, assets, "Images/UI/Bestiary/Button_Forward", Some("Images/UI/Bestiary/Button_Border"));
    {
        let back_w = tree.get(back).width.pixels;
        place(tree, forward, SD::from_pixels(back_w + 1.0), 0.0);
    }
    listen(tree, forward, MouseKind::LeftClick);
    tree.append(top, forward);
    let range_panel = widgets::new_panel(tree, assets, None);
    {
        let back_w = tree.get(back).width.pixels;
        let fwd_w = tree.get(forward).width.pixels;
        let e = tree.get_mut(range_panel);
        e.left = SD::from_pixels(back_w + 1.0 + fwd_w + 3.0);
        e.width = SD::from_pixels(135.0);
        e.height = SD::new(0.0, 1.0);
        e.v_align = 0.5;
    }
    set_panel_colors(tree, range_panel, DARK_PANEL, DARK_PANEL);
    tree.set_padding(range_panel, 0.0);
    tree.append(top, range_panel);
    let range_text = crate::text::new_ui_text(tree, assets, &texts.range_placeholder, 0.8, false);
    {
        let e = tree.get_mut(range_text);
        e.h_align = 0.5;
        e.v_align = 0.5;
    }
    tree.append(range_panel, range_text);

    // `uIElement3`: the middle row, 50 pixels short of the panel (24 + 6 + 20), 20 pixels up from the bottom.
    let middle = tree.new_element("UIElement", KIND_ELEMENT);
    {
        let e = tree.get_mut(middle);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(-(24.0 + 6.0 + 20.0), 1.0);
        e.v_align = 1.0;
        e.top = SD::from_pixels(-20.0);
    }
    tree.set_padding(middle, 0.0);
    tree.append(panel, middle);

    // `uIElement4`: the progress bar's row, 20 pixels at the bottom of the panel.
    let bottom = tree.new_element("UIElement", KIND_ELEMENT);
    {
        let e = tree.get_mut(bottom);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::from_pixels(20.0);
        e.v_align = 1.0;
    }
    tree.append(panel, bottom);
    tree.set_padding(bottom, 0.0);
    // `FillProgressBottomBar`: the colour bar (15 pixels, bottom aligned). The percent text is never appended in vanilla.
    let slider = crate::sliders::new_colored_slider_simple(tree, assets);
    {
        let e = tree.get_mut(slider);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::from_pixels(15.0);
        e.v_align = 1.0;
    }
    if let Widget::ColoredSliderSimple(s) = &mut tree.get_mut(slider).widget {
        s.filled_color = [51, 137, 255, 255];
        s.empty_color = [35, 43, 81, 255];
        s.fill_percent = 0.0;
    }
    tree.append(bottom, slider);

    // `uIElement5` (the bestiary space): 242 pixels narrower than the middle row (12 and the info column), 4 pixels short.
    let space = tree.new_element("UIElement", KIND_ELEMENT);
    {
        let e = tree.get_mut(space);
        e.width = SD::new(-12.0 - INFO_PAGE_WIDTH, 1.0);
        e.height = SD::new(-4.0, 1.0);
        e.v_align = 1.0;
    }
    tree.set_padding(space, 0.0);
    tree.append(middle, space);

    // `UIBestiaryEntryGrid`: 100 percent of the space; its buttons are filled by 8g6b.
    let grid = bestiary_grid::new_grid(tree, space);
    tree.append(middle, info);

    // `UpdateBestiaryGridRange` and the range text placeholder are set by the fill (8g6b).
    Nodes {
        outer,
        exit,
        panel,
        top,
        middle,
        bottom,
        space,
        info,
        search,
        search_box,
        search_text,
        filter_button,
        filter_text,
        sort_button,
        sort_text,
        back,
        forward,
        range_panel,
        range_text,
        slider,
        grid,
    }
}

/// `uIPanel.BackgroundColor = new Color(33, 43, 79) * 0.8f` (the truncating colour scale, decision 98).
fn scale_page() -> Rgba {
    opt::scale_color(PAGE_PANEL, 0.8)
}

/// The filter and sort button: a 100 percent image button with a hover border, a 0.8 text at (34, 2) from its corner, and a
/// click on it (`OnLeftClick`, registered by the caller). Returns the button and its text.
fn sort_or_filter_button(tree: &mut ElementTree, assets: &Assets, top: NodeId, texture: &str) -> (NodeId, NodeId) {
    let button = image_button(tree, assets, texture, Some("Images/UI/Bestiary/Button_Wide_Border"));
    tree.append(top, button);
    let text = crate::text::new_ui_text(tree, assets, "", 0.8, false);
    {
        let e = tree.get_mut(text);
        e.left = SD::from_pixels(34.0);
        e.top = SD::from_pixels(2.0);
        e.v_align = 0.5;
    }
    if let Widget::Text(t) = &mut tree.get_mut(text).widget {
        t.text_origin_x = 0.0;
        t.text_origin_y = 0.0;
    }
    tree.append(button, text);
    (button, text)
}

/// `UIWrappedSearchBar` (`UIWrappedSearchBar.cs`): the search button, the search box with the text (`UISearchBar`) and the
/// cancel button. Returns the bar and the box.
pub(crate) fn search_bar(tree: &mut ElementTree, assets: &Assets, top: NodeId) -> (NodeId, NodeId, NodeId) {
    themed_search_bar(tree, assets, top, "Images/UI/Bestiary/Button_Search", DARK_PANEL)
}

/// [`search_bar`] with the button's picture and the box's colour of a theme.
pub fn themed_search_bar(tree: &mut ElementTree, assets: &Assets, top: NodeId, button: &str, dark: Rgba) -> (NodeId, NodeId, NodeId) {
    let bar = tree.new_element("UIWrappedSearchBar", KIND_ELEMENT);
    {
        let e = tree.get_mut(bar);
        e.height = SD::from_pixels(24.0);
        e.width = SD::new(0.0, 1.0);
    }
    tree.set_padding(bar, 0.0);
    tree.append(top, bar);

    let search_button = image_button(tree, assets, button, Some("Images/UI/Bestiary/Button_Search_Border"));
    tree.get_mut(search_button).v_align = 0.5;
    listen(tree, search_button, MouseKind::LeftClick);
    tree.append(bar, search_button);

    let search_w = tree.get(search_button).width.pixels;
    let box_panel = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(box_panel);
        e.width = SD::new(-search_w - 3.0, 1.0);
        e.height = SD::new(0.0, 1.0);
        e.v_align = 0.5;
        e.h_align = 1.0;
    }
    set_panel_colors(tree, box_panel, dark, dark);
    tree.set_padding(box_panel, 0.0);
    listen(tree, box_panel, MouseKind::LeftClick);
    listen(tree, box_panel, MouseKind::RightClick);
    tree.append(bar, box_panel);

    // `UISearchBar`: the text box fills the box and ignores the mouse (the box takes the click). Its panel is transparent, the
    // text is aligned left, the maximum length is 50, and the ticker is off until the bar takes the text (`ToggleTakingText`).
    let text = text::new_text_box(tree, assets, "", 0.8, false);
    {
        let e = tree.get_mut(text);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(0.0, 1.0);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.left = SD::from_pixels(0.0);
        e.ignores_mouse = true;
    }
    if let Widget::TextBox(b) = &mut tree.get_mut(text).widget {
        b.panel.panel.background_color = [0, 0, 0, 0];
        b.panel.panel.border_color = [0, 0, 0, 0];
        b.panel.text_h_align = 0.0;
        b.show_input_ticker = false;
        b.max_length = 50;
    }
    tree.append(box_panel, text);

    let cancel = image_button(tree, assets, "Images/UI/SearchCancel", None);
    {
        let e = tree.get_mut(cancel);
        e.h_align = 1.0;
        e.v_align = 0.5;
        e.left = SD::from_pixels(-2.0);
    }
    listen(tree, cancel, MouseKind::LeftClick);
    tree.append(box_panel, cancel);
    (bar, box_panel, text)
}

/// `UISearchBar.SetContents`'s display: the placeholder in gray when the contents are empty, else the contents in white. The
/// text is then cut from its end while it runs past the bar (`TrimDisplayIfOverElementDimensions`, padding 0; the bar is not
/// laid out yet before the first recalculation, and then nothing is cut). The contents themselves are not cut.
pub(crate) fn show_search(tree: &mut ElementTree, nodes: &Nodes, contents: &str, placeholder: &str) {
    show_search_in(tree, nodes.search, nodes.search_text, contents, placeholder);
}

/// [`show_search`] for the text box `node` of any search bar.
pub fn show_search_in(tree: &mut ElementTree, bar: NodeId, node: NodeId, contents: &str, placeholder: &str) {
    let (shown, color) = if contents.is_empty() { (placeholder, [128, 128, 128, 255]) } else { (contents, [255; 4]) };
    let mut text = shown.to_string();
    text::text_box_set_text(tree, node, &text);
    if let Widget::TextBox(b) = &mut tree.get_mut(node).widget {
        b.panel.color = color;
    }
    let bd = tree.dimensions(bar);
    if bd.width == 0.0 && bd.height == 0.0 {
        return;
    }
    let right = bd.x + bd.width;
    loop {
        text::text_box_set_text(tree, node, &text);
        tree.recalculate(bar);
        let t = tree.dimensions(node);
        let min_width = tree.get(node).min_width.pixels;
        if t.x + min_width <= right || text.is_empty() {
            break;
        }
        text.pop();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::style::CalculatedStyle;
    use crate::textdraw::{FontEntry, TextFonts};
    use std::collections::HashMap;
    use std::rc::Rc;

    /// Five empty fonts (no glyphs): the layout tests measure no text.
    pub(crate) fn empty_fonts(a: &mut Assets) -> Rc<TextFonts> {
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

    /// The fixture texture sizes: the real sizes come from the probe's texture table (not in this checkout).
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
        let fonts = empty_fonts(&mut a);
        a.set_fonts(fonts);
        a
    }

    fn noop_callbacks() -> Callbacks {
        Callbacks { compare: Box::new(|_, _, _| 0), before_sort: Box::new(|_| {}), search_mask: Box::new(|_| Vec::new()) }
    }

    fn input(screen: [f32; 2], scale: f32, assets: Assets) -> BestiaryInput {
        BestiaryInput {
            screen,
            ui_scale: scale,
            entries: Vec::new(),
            filters: vec![FilterIn { name: "Day".into(), forced_display: None, image: None }],
            fits: vec![Vec::new()],
            sort_steps: vec![SortStepIn { name: "Alphabetical".into(), hidden: false }, SortStepIn { name: "Hidden".into(), hidden: true }],
            texts: BestiaryTexts {
                back: "Back".into(),
                filters_format: "Filters ({Count})".into(),
                percent_collected_format: "{Percent} Collected".into(),
                range_placeholder: "9000-9999 (9001)".into(),
                search_placeholder: "Player Name".into(),
            },
            callbacks: noop_callbacks(),
            assets,
        }
    }

    fn rect(s: &BestiaryScreen, id: NodeId) -> CalculatedStyle {
        s.tree().dimensions(id)
    }

    #[test]
    fn outer_container_is_clamped_and_centred() {
        let s = BestiaryScreen::new(input([1280.0, 720.0], 1.0, assets()));
        let outer = rect(&s, s.nodes.outer);
        // 87.5 percent of 1280 is 1120, clamped to the 900 maximum; 500 tall (720 less 220); 180 down; centred.
        assert_eq!(outer.width, 900.0);
        assert_eq!(outer.height, 500.0);
        assert_eq!(outer.y, 180.0);
        assert_eq!(outer.x, 190.0);
    }

    #[test]
    fn outer_container_clamps_to_the_minimum_on_small_screens() {
        let s = BestiaryScreen::new(input([640.0, 600.0], 1.0, assets()));
        // 87.5 percent of 640 is 560, raised to the 700 minimum.
        assert_eq!(rect(&s, s.nodes.outer).width, 700.0);
    }

    #[test]
    fn page_panel_is_90_short_and_padded_by_4_less() {
        let s = BestiaryScreen::new(input([1280.0, 720.0], 1.0, assets()));
        let panel = rect(&s, s.nodes.panel);
        assert_eq!(panel.width, 900.0);
        assert_eq!(panel.height, 410.0);
        let p = s.tree().get(s.nodes.panel).padding;
        assert_eq!(p, [12.0, 8.0, 12.0, 8.0]);
    }

    #[test]
    fn top_bar_and_the_filter_sort_search_row() {
        let s = BestiaryScreen::new(input([1280.0, 720.0], 1.0, assets()));
        let top = rect(&s, s.nodes.top);
        assert_eq!(top.height, 24.0);
        assert_eq!(top.width, 876.0);
        let filter = rect(&s, s.nodes.filter_button);
        let sort = rect(&s, s.nodes.sort_button);
        let right = top.x + top.width;
        // The info column is 230 wide and the gap is 17; the filter button's right edge is 247 in from the right.
        assert_eq!(filter.x + filter.width, right - 247.0);
        // The sort button sits 3 pixels to the left of the filter button.
        assert_eq!(filter.x - (sort.x + sort.width), 3.0);
        let search = rect(&s, s.nodes.search);
        assert_eq!(search.width, 230.0);
        assert_eq!(search.height, 24.0);
        assert_eq!(search.x + search.width, right);
    }

    #[test]
    fn back_forward_and_range_are_placed_from_the_button_widths() {
        let s = BestiaryScreen::new(input([1280.0, 720.0], 1.0, assets()));
        let top = rect(&s, s.nodes.top);
        let back = rect(&s, s.nodes.back);
        let forward = rect(&s, s.nodes.forward);
        assert_eq!(back.x, top.x);
        assert_eq!(forward.x, back.x + back.width + 1.0);
        let range = rect(&s, s.nodes.range_panel);
        assert_eq!(range.width, 135.0);
        assert_eq!(range.x, forward.x + forward.width + 3.0);
        assert_eq!(range.height, top.height);
    }

    #[test]
    fn middle_row_and_the_bestiary_space() {
        let s = BestiaryScreen::new(input([1280.0, 720.0], 1.0, assets()));
        let middle = rect(&s, s.nodes.middle);
        // The panel's inner height is 410 less the 8 pixel top and bottom padding; the middle row is 50 less than that.
        assert_eq!(middle.height, 394.0 - 50.0);
        let space = rect(&s, s.nodes.space);
        assert_eq!(space.width, middle.width - 242.0);
        assert_eq!(space.height, middle.height - 4.0);
        let info = rect(&s, s.nodes.info);
        assert_eq!(info.width, 230.0);
        assert_eq!(info.x + info.width, middle.x + middle.width);
    }

    #[test]
    fn progress_bar_is_the_bottom_15_pixels() {
        let s = BestiaryScreen::new(input([1280.0, 720.0], 1.0, assets()));
        let bottom = rect(&s, s.nodes.bottom);
        assert_eq!(bottom.height, 20.0);
        let slider = rect(&s, s.nodes.slider);
        assert_eq!(slider.height, 15.0);
        assert_eq!(slider.width, bottom.width);
        assert_eq!(slider.y + slider.height, bottom.y + bottom.height);
    }

    #[test]
    fn sort_and_filter_grids_start_detached() {
        let s = BestiaryScreen::new(input([1280.0, 720.0], 1.0, assets()));
        assert!(s.tree().get(s.filter_grid.grid).parent.is_none());
        assert!(s.tree().get(s.sort_grid.grid).parent.is_none());
        // One button per visible step (the hidden step has none).
        assert_eq!(s.sort_grid.buttons.len(), 1);
    }

    #[test]
    fn the_exit_button_is_the_back_text_panel() {
        let s = BestiaryScreen::new(input([1280.0, 720.0], 1.0, assets()));
        let exit = rect(&s, s.nodes.exit);
        assert_eq!(exit.height, 50.0);
        let outer = rect(&s, s.nodes.outer);
        // Top is -25 from the bottom edge, so the bottom is 25 above the container's bottom.
        assert_eq!(exit.y + exit.height, outer.y + outer.height - 25.0);
        assert!(s.tree().get(s.nodes.exit).listens & MouseKind::LeftDown.bit() != 0);
    }

    #[test]
    fn scale_halves_the_screen_before_layout() {
        let s = BestiaryScreen::new(input([2560.0, 1440.0], 2.0, assets()));
        // The root is 1280 by 720 at scale 2: the same outer container as the 1280 by 720 test.
        assert_eq!(rect(&s, s.nodes.outer).width, 900.0);
        assert_eq!(rect(&s, s.nodes.outer).height, 500.0);
    }
}
