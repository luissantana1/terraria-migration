//! The bestiary's filter grid, sort grid and NPC entry portrait (plan 70, 8g5b): `GameContent/UI/Elements/UIBestiaryFilteringOptionsGrid.cs`
//! (237: the 12 per row filter buttons, the availability test, the toggle), `UIBestiarySortingOptionsGrid.cs` (123: the sort step
//! buttons, the priority click) and `UIBestiaryNPCEntryPortrait.cs` (66: the 193 by 112 portrait with its background, overlays,
//! icon and front frame). The state is client-kept ([`FilterState`], [`SortState`]); nothing here is in the snapshot.
//!
//! Pattern A for the layout: the grids and the portrait are elements of the port's tree (`tree.rs`); the rectangles are the tree's
//! `Recalculate`. The option buttons are plain elements here (vanilla's `GroupOptionButton` is not ported; its draw is a gap, see
//! below), so each button's draw is a record ([`OptionDraw`]).
//!
//! Caller inputs (none is read from the game): per filter the display name, the `ForcedDisplay` flag and whether it has an image
//! (`GetImage() != null`); the fit matrix `fits[filter][entry]` (`IBestiaryEntryFilter.FitsFilter`, in the bestiary filter files);
//! the entries' unlock states; the search mask (`ISearchFilter`, the 8g6a search); per sort step its display name and its
//! `HiddenFromSortOptions`; the step comparison `Compare(x, y)` for the sort; the portrait's background, overlays and front size.
//!
//! Out events (never performed here): none. The filter and sort clicks change the client state and tell the host that the list
//! changed (vanilla's `OnClickingOption`); the host then rebuilds the grid.
//!
//! Gaps: `GroupOptionButton` (its panel textures, the highlight rim and the title text) and the `UIImage` textures are the
//! texture port's; the colours are recorded. The portrait's front image is laid out at the caller's size (vanilla takes it from the
//! texture).

use crate::bestiary_grid::{IconDraw, UnlockState};
use crate::draw::Assets;
use crate::list::dotnet_sort;
use crate::style::{Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};

/// An RGBA colour as the draw sends it (the `Color` of XNA, 0 to 255 per channel).
pub type Rgba = [u8; 4];

/// `Colors.InventoryDefaultColor` (`new Color(63, 65, 151, 255)`, Colors.cs 93).
pub const INVENTORY_DEFAULT: Rgba = [63, 65, 151, 255];
/// `SetColor(new Color(152, 175, 235), 1f)`: the selected button.
pub const SELECTED: Rgba = [152, 175, 235, 255];
/// `SetColor(Colors.InventoryDefaultColor, 0.7f)`: the unselected button's opacity.
pub const UNSELECTED_OPACITY: f32 = 0.7;
pub const SELECTED_OPACITY: f32 = 1.0;
/// `FadeFromBlack` of an unavailable filter button.
pub const UNAVAILABLE_FADE: f32 = 0.5;
/// `Color.White * 0.2f` for the unavailable filter's shadow icon.
pub const SHADOW_ALPHA: f32 = 0.2;

/// `SetColorsBasedOnSelectionState` of the filter and sort buttons (8g7e, `group_option`): picked `SELECTED` at 1.0, unpicked
/// `INVENTORY_DEFAULT` at 0.7 (the same values as the constants above).
pub const OPTION_COLORS: crate::group_option::SelectionColors = crate::group_option::SelectionColors {
    picked: SELECTED,
    unpicked: INVENTORY_DEFAULT,
    opacity_picked: SELECTED_OPACITY,
    opacity_unpicked: UNSELECTED_OPACITY,
};
/// The filter grid: 12 buttons per row, 32 pixels each, 2 pixels of spacing, 6 pixels of offset (the constants of
/// `GetDisplaySettings`; the values of the first `offsetLeft` and `offsetTop` are overwritten there).
pub const FILTER_PER_ROW: i32 = 12;
pub const FILTER_BUTTON: i32 = 32;
pub const FILTER_SPACING: i32 = 2;
pub const FILTER_OFFSET: f32 = 6.0;
/// The shadow icon's sheet (`Icon_Tags_Shadow`): `Frame(16, 5, 0, 4)`. The filters' shadow images (`ByUnlockState`, `ByBoss`) use
/// the same sheet with their own frames (the dump's image field).
pub const SHADOW_TEXTURE: &str = "Images/UI/Bestiary/Icon_Tags_Shadow";
pub const SHADOW_FRAME: (i32, i32, i32, i32) = (16, 5, 0, 4);
/// The sort grid: 26 pixel rows with 2 pixels of spacing, a 126 wide panel that sits 118 pixels in from the right.
pub const SORT_ROW: i32 = 28;
pub const SORT_BUTTON_W: f32 = 114.0;
pub const SORT_BUTTON_H: f32 = 26.0;
pub const SORT_PANEL_W: f32 = 126.0;
pub const SORT_PANEL_LEFT: f32 = -118.0;

/// `Color * scale` as the draw computes it: each channel `(byte)(channel * scale)` (truncation, decision 98).
pub fn scale_color(c: Rgba, scale: f32) -> Rgba {
    [
        (c[0] as f32 * scale) as u8,
        (c[1] as f32 * scale) as u8,
        (c[2] as f32 * scale) as u8,
        (c[3] as f32 * scale) as u8,
    ]
}

/// `Color.Lerp(a, b, t)` per channel (`a + (b - a) * t`, truncated).
pub fn lerp_color(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let ch = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8;
    [ch(0), ch(1), ch(2), ch(3)]
}

/// The grid's panel colours: `BackgroundColor = new Color(35, 40, 83) * 0.5f` (the grid), `new Color(73, 94, 171) * 0.9f`
/// and `BorderColor = new Color(89, 116, 213, 255) * 0.9f` (the inner panels).
pub const GRID_BG: Rgba = [17, 20, 41, 127];
pub const PANEL_BG: Rgba = [65, 84, 153, 229];
pub const PANEL_BORDER: Rgba = [80, 104, 191, 229];

/// One filter as the caller gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct FilterIn {
    /// `Language.GetTextValue(GetDisplayNameKey())`: the hover name.
    pub name: String,
    /// `ForcedDisplay` (`bool?`): when set, it decides the availability.
    pub forced_display: Option<bool>,
    /// `GetImage()`: the filter's image (texture asset name and source rectangle), drawn centred on its button; `None` for no image.
    pub image: Option<(String, [i32; 4])>,
}

/// The client-kept filter state: `ActiveFilters` and `AlwaysActiveFilters` as indices into the available filters.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FilterState {
    /// `AvailableFilters.Count`.
    pub count: usize,
    pub active: Vec<usize>,
    pub always_active: Vec<usize>,
}

impl FilterState {
    /// `new` with the filter count of the list (`AddFilters`).
    pub fn new(count: usize) -> Self {
        FilterState { count, active: Vec::new(), always_active: Vec::new() }
    }

    /// `IsFilterActive(filterIndex)`: false for an index out of range (the unavailable buttons carry -2).
    pub fn is_active(&self, option: i32) -> bool {
        option >= 0 && (option as usize) < self.count && self.active.contains(&(option as usize))
    }

    /// `ToggleFilter(filterIndex)`: removes the filter from the active list, or adds it.
    pub fn toggle(&mut self, filter: usize) {
        if filter >= self.count {
            return;
        }
        if let Some(pos) = self.active.iter().position(|&f| f == filter) {
            self.active.remove(pos);
        } else {
            self.active.push(filter);
        }
    }

    /// `GetIsFilterAvailableForEntries`: the forced flag, else some entry that fits the filter and is known at all
    /// (`UnlockState > NotKnownAtAll`).
    pub fn is_available(filter: &FilterIn, fits_row: &[bool], unlock: &[UnlockState]) -> bool {
        if let Some(forced) = filter.forced_display {
            return forced;
        }
        fits_row.iter().zip(unlock.iter()).any(|(&fits, &u)| fits && u > UnlockState::NotKnownAtAll)
    }

    /// The availability of every filter (`SetupAvailabilityTest` and `UpdateAvailability`'s test).
    pub fn availability(filters: &[FilterIn], fits: &[Vec<bool>], unlock: &[UnlockState]) -> Vec<bool> {
        filters
            .iter()
            .enumerate()
            .map(|(i, f)| FilterState::is_available(f, fits.get(i).map(|v| v.as_slice()).unwrap_or(&[]), unlock))
            .collect()
    }

    /// `UpdateAvailability`'s side effect: an unavailable filter leaves the active list (`ActiveFilters.Remove`).
    pub fn drop_unavailable(&mut self, available: &[bool]) {
        self.active.retain(|&f| available.get(f).copied().unwrap_or(false));
    }

    /// `EntryFilterer.FitsFilter`: the search mask, then every always-active filter, then any active filter (all entries fit
    /// when no filter is active).
    pub fn fits_entry(&self, entry: usize, fits: &[Vec<bool>], search: Option<&[bool]>) -> bool {
        if let Some(mask) = search {
            if !mask.get(entry).copied().unwrap_or(false) {
                return false;
            }
        }
        let fit = |f: usize| fits.get(f).and_then(|row| row.get(entry)).copied().unwrap_or(false);
        if !self.always_active.iter().all(|&f| fit(f)) {
            return false;
        }
        if self.active.is_empty() {
            return true;
        }
        self.active.iter().any(|&f| fit(f))
    }
}

/// The nodes of the filter grid: the container panel and its buttons (`option` is the filter index, or -2 when unavailable).
#[derive(Clone, Debug, PartialEq)]
pub struct FilterButton {
    pub node: NodeId,
    pub option: i32,
    pub available: bool,
}

/// `UIBestiaryFilteringOptionsGrid`: the grid element (100 percent) and its container panel, which holds the buttons.
pub struct FilterGrid {
    pub grid: NodeId,
    pub container: NodeId,
}

/// The constructor: the grid at 100 percent of `parent`, and its container (`BuildContainer`: right-aligned, 0 top).
pub fn new_filter_grid(tree: &mut ElementTree, parent: NodeId) -> FilterGrid {
    let grid = tree.new_element("BestiaryFilterGrid", KIND_ELEMENT);
    {
        let e = tree.get_mut(grid);
        e.width = SD::from_percent(1.0);
        e.height = SD::from_percent(1.0);
    }
    tree.set_padding(grid, 0.0);
    tree.append(parent, grid);
    let container = tree.new_element("BestiaryFilterContainer", KIND_ELEMENT);
    tree.set_padding(container, 0.0);
    tree.append(grid, container);
    FilterGrid { grid, container }
}

/// `UpdateAvailability`: drops the unavailable filters from the active list, sizes the container for the rows, and makes one
/// button per filter (at its index's cell, in the order of the list, the unavailable ones at -2 with the shadow).
pub fn rebuild_filter_grid(
    tree: &mut ElementTree,
    assets: &Assets,
    grid: &FilterGrid,
    filters: &[FilterIn],
    available: &[bool],
    state: &mut FilterState,
) -> Vec<FilterButton> {
    state.drop_unavailable(available);
    tree.remove_all_children(grid.container);
    let count = filters.len() as i32;
    let rows = (count as f32 / FILTER_PER_ROW as f32).ceil() as i32;
    let spacing = FILTER_BUTTON + FILTER_SPACING;
    {
        let c = tree.get_mut(grid.container);
        c.width = SD::from_pixels((FILTER_PER_ROW * spacing + 10) as f32);
        c.height = SD::from_pixels((rows * spacing + 10) as f32);
        c.h_align = 1.0;
        c.v_align = 0.0;
        c.left = SD::from_pixels(0.0);
        c.top = SD::from_pixels(0.0);
    }
    let mut out = Vec::new();
    for i in 0..filters.len() {
        let is_available = available.get(i).copied().unwrap_or(false);
        let num3 = (i as i32) / FILTER_PER_ROW;
        let num4 = (i as i32) % FILTER_PER_ROW;
        let node = tree.new_element("BestiaryFilterButton", KIND_ELEMENT);
        {
            let b = tree.get_mut(node);
            b.width = SD::from_pixels(FILTER_BUTTON as f32);
            b.height = SD::from_pixels(FILTER_BUTTON as f32);
            b.h_align = 0.0;
            b.v_align = 0.0;
            b.top = SD::from_pixels(FILTER_OFFSET + (num3 * spacing) as f32);
            b.left = SD::from_pixels(FILTER_OFFSET + (num4 * spacing) as f32);
        }
        tree.set_padding(node, 0.0);
        tree.set_snap_point(node, "Filters", i as i32, None, None);
        tree.append(grid.container, node);
        // `GetImage()` on the button: a framed image centred on it (`UIImageFramed`, HAlign and VAlign 0.5).
        if let Some((texture, frame)) = &filters[i].image {
            let img = crate::widgets::new_image_framed(tree, assets, texture, *frame);
            {
                let e = tree.get_mut(img);
                e.h_align = 0.5;
                e.v_align = 0.5;
            }
            tree.append(node, img);
        }
        out.push(FilterButton { node, option: if is_available { i as i32 } else { -2 }, available: is_available });
    }
    out
}

/// The record of one filter button: its rectangle, its colours and opacity, its fade, its image flags, and the hover name.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionDraw {
    pub rect: Rect,
    pub option: i32,
    pub selected: bool,
    pub color: Rgba,
    pub opacity: f32,
    /// `FadeFromBlack`: 0.5 for an unavailable filter, else 1.
    pub fade: f32,
    /// The filter's image at (-1, -1) of the button (available buttons only, with an image).
    pub image: bool,
    /// The shadow icon at the centre at alpha 0.2 (unavailable buttons only).
    pub shadow: Option<IconDraw>,
    /// The hover name (available buttons only, while hovered).
    pub hover_name: Option<String>,
}

/// `UpdateButtonSelections`: the selected state, colour and opacity of every button.
pub fn filter_button_draws(tree: &ElementTree, buttons: &[FilterButton], filters: &[FilterIn], state: &FilterState, hovered: Option<usize>) -> Vec<OptionDraw> {
    buttons
        .iter()
        .enumerate()
        .map(|(idx, b)| {
            let selected = state.is_active(b.option);
            let rect = tree.dimensions(b.node).to_rectangle();
            let center = {
                let d = tree.dimensions(b.node);
                [d.x + d.width / 2.0, d.y + d.height / 2.0]
            };
            let (color, opacity) = crate::group_option::selection_style(selected, &OPTION_COLORS);
            let filter = if b.available { filters.get(b.option as usize) } else { None };
            let hover_name = match (filter, hovered == Some(idx)) {
                (Some(f), true) => Some(f.name.clone()),
                _ => None,
            };
            OptionDraw {
                rect,
                option: b.option,
                selected,
                color,
                opacity,
                fade: if b.available { 1.0 } else { UNAVAILABLE_FADE },
                image: filter.map(|f| f.image.is_some()).unwrap_or(false),
                shadow: if b.available {
                    None
                } else {
                    Some(IconDraw::Locked { center, alpha: SHADOW_ALPHA })
                },
                hover_name,
            }
        })
        .collect()
}

/// `ClickOption` of the filter grid: the toggle. The host then rebuilds the buttons (`UpdateButtonSelections`).
pub fn click_filter(state: &mut FilterState, option: i32) {
    if option >= 0 {
        state.toggle(option as usize);
    }
}

/// `GetEntriesToShow` of the filter grid: the cells per row, the rows, and the number of filters.
pub fn filter_entries_to_show(count: usize) -> (i32, i32, i32) {
    let rows = (count as f32 / FILTER_PER_ROW as f32).ceil() as i32;
    (FILTER_PER_ROW, rows, count as i32)
}

/// The client-kept sort state: `EntrySorter._prioritizedStep` (0 by default), `_currentSelected` (-1) and the default step (0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortState {
    pub prioritized: i32,
    pub current_selected: i32,
    pub default_step: i32,
}

impl Default for SortState {
    fn default() -> Self {
        SortState { prioritized: 0, current_selected: -1, default_step: 0 }
    }
}

impl SortState {
    /// `ClickOption`: a click on the selected step returns to the default step. Sets the priority to the new step.
    pub fn click(&mut self, option: i32) {
        let mut num = option;
        if num == self.current_selected {
            num = self.default_step;
        }
        self.current_selected = num;
        self.prioritized = num;
    }

    /// Whether a button is the selected one (`SetCurrentOption(num)` for the selected, -1 for the rest).
    pub fn is_selected(&self, option: i32) -> bool {
        option == self.current_selected
    }

    /// `EntrySorter.Compare`: the prioritized step first, then the others in order (skipping the prioritized one).
    /// `step(i, x, y)` is `Steps[i].Compare(x, y)`.
    pub fn compare<T: Copy>(&self, steps: usize, step: &dyn Fn(usize, T, T) -> i32, x: T, y: T) -> i32 {
        let mut num = 0;
        if self.prioritized != -1 && (self.prioritized as usize) < steps {
            num = step(self.prioritized as usize, x, y);
            if num != 0 {
                return num;
            }
        }
        for i in 0..steps {
            if i as i32 != self.prioritized {
                num = step(i, x, y);
                if num != 0 {
                    return num;
                }
            }
        }
        num
    }

    /// `List.Sort` with the sorter as the comparer (.NET's introsort, `list::dotnet_sort`).
    pub fn sort<T: Copy>(&self, entries: &mut [T], steps: usize, step: &dyn Fn(usize, T, T) -> i32) {
        dotnet_sort(entries, &|a: T, b: T| self.compare(steps, step, a, b));
    }
}

/// `SortingSteps.Alphabetical.Compare` (Bestiary): `names` are `Language.GetTextValue(NpcsByNetId[netId].TypeName)` of each entry, `None`
/// when the entry has no `NPCNetIdBestiaryInfoElement`. An entry without the element sorts last; two of them tie; otherwise
/// `string.CompareTo` under the active culture (`culture_compare.rs`).
pub fn alphabetical_compare(x: Option<&str>, y: Option<&str>) -> i32 {
    match (x, y) {
        (None, Some(_)) => 1,
        (Some(_), None) => -1,
        (None, None) => 0,
        (Some(a), Some(b)) => crate::culture_compare::compare_active(a, b),
    }
}

/// The nodes of the sort grid: the grid, the inner panel and one button per visible step (with the step index).
pub struct SortGrid {
    pub grid: NodeId,
    pub panel: NodeId,
    pub buttons: Vec<(NodeId, usize)>,
}

/// `UIBestiarySortingOptionsGrid`: the grid at 100 percent, and the panel with one button per step that is not hidden.
pub fn build_sort_grid(tree: &mut ElementTree, parent: NodeId, visible_steps: &[bool]) -> SortGrid {
    let grid = tree.new_element("BestiarySortGrid", KIND_ELEMENT);
    {
        let e = tree.get_mut(grid);
        e.width = SD::from_percent(1.0);
        e.height = SD::from_percent(1.0);
    }
    tree.set_padding(grid, 0.0);
    tree.append(parent, grid);
    let shown = visible_steps.iter().filter(|&&v| v).count() as i32;
    let panel = tree.new_element("BestiarySortPanel", KIND_ELEMENT);
    {
        let p = tree.get_mut(panel);
        p.width = SD::from_pixels(SORT_PANEL_W);
        p.height = SD::from_pixels((shown * SORT_ROW + 5 + 3) as f32);
        p.h_align = 1.0;
        p.v_align = 0.0;
        p.left = SD::from_pixels(SORT_PANEL_LEFT);
        p.top = SD::from_pixels(0.0);
    }
    tree.set_padding(panel, 0.0);
    tree.append(grid, panel);
    let mut buttons = Vec::new();
    let mut row = 0;
    for (j, &v) in visible_steps.iter().enumerate() {
        if !v {
            continue;
        }
        let node = tree.new_element("BestiarySortButton", KIND_ELEMENT);
        {
            let b = tree.get_mut(node);
            b.width = SD::from_pixels(SORT_BUTTON_W);
            b.height = SD::from_pixels(SORT_BUTTON_H);
            b.h_align = 0.5;
            b.top = SD::from_pixels((5 + SORT_ROW * row) as f32);
        }
        tree.set_padding(node, 0.0);
        tree.set_snap_point(node, "SortSteps", row, None, None);
        tree.append(panel, node);
        buttons.push((node, j));
        row += 1;
    }
    SortGrid { grid, panel, buttons }
}

/// The record of the sort buttons: the rectangle, the selected flag, the colour and the opacity.
pub fn sort_button_draws(tree: &ElementTree, grid: &SortGrid, state: &SortState) -> Vec<OptionDraw> {
    grid.buttons
        .iter()
        .map(|&(node, step)| {
            let selected = state.is_selected(step as i32);
            let (color, opacity) = crate::group_option::selection_style(selected, &OPTION_COLORS);
            OptionDraw {
                rect: tree.dimensions(node).to_rectangle(),
                option: step as i32,
                selected,
                color,
                opacity,
                fade: 1.0,
                image: false,
                shadow: None,
                hover_name: None,
            }
        })
        .collect()
}

/// `GetEntriesToShow` of the sort grid: one column, one row per visible step.
pub fn sort_entries_to_show(grid: &SortGrid) -> (i32, i32, i32) {
    (1, grid.buttons.len() as i32, grid.buttons.len() as i32)
}

/// The NPC entry portrait's layers in draw order (`UIBestiaryNPCEntryPortrait` and its container).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PortraitLayer {
    /// The portrait background image, in `portraitColor`.
    Background(Rgba),
    /// The overlay at this index of the entry's overlays, with its colour (its own, or the white to portrait lerp at 0.5).
    Overlay { index: usize, color: Rgba },
    /// The icon (portrait variant of the entry icon): `unlocked` is `Icon.GetUnlockState`.
    Icon { unlocked: bool },
}

/// The caller's portrait inputs: the background image flag and colour, the overlays and the front image size.
#[derive(Clone, Debug, PartialEq)]
pub struct PortraitIn {
    pub has_background: bool,
    pub portrait_color: Rgba,
    /// Per overlay: whether it has an image, and its colour (`GetBackgroundOverlayColor`).
    pub overlays: Vec<(bool, Option<Rgba>)>,
    /// The size of `Images/UI/Bestiary/Portrait_Front` (its texture size).
    pub front_size: [i32; 2],
    pub unlocked_icon: bool,
}

/// The portrait's nodes: the portrait (193 by 112), its container (4 pixels smaller), and the front image (centred).
pub struct PortraitNodes {
    pub portrait: NodeId,
    pub container: NodeId,
    pub front: NodeId,
}

fn fill_element(tree: &mut ElementTree, name: &str) -> NodeId {
    let id = tree.new_element(name, KIND_ELEMENT);
    {
        let e = tree.get_mut(id);
        e.width = SD::from_percent(1.0);
        e.height = SD::from_percent(1.0);
        e.h_align = 0.5;
        e.v_align = 0.5;
        e.ignores_mouse = true;
    }
    tree.set_padding(id, 0.0);
    id
}

/// The constructor's element tree: the portrait (`Width.Set(193f, 0f)`, `Height.Set(112f, 0f)`), the container
/// (`Width -4 + 100%`, `OverflowHidden`), and the front image (centred, the texture's size). Returns the nodes; the layers are
/// appended by [`fill_portrait`].
pub fn new_portrait(tree: &mut ElementTree, parent: NodeId, front_size: [i32; 2]) -> PortraitNodes {
    let portrait = tree.new_element("BestiaryNPCEntryPortrait", KIND_ELEMENT);
    {
        let p = tree.get_mut(portrait);
        p.width = SD::from_pixels(193.0);
        p.height = SD::from_pixels(112.0);
    }
    tree.set_padding(portrait, 0.0);
    tree.append(parent, portrait);
    let container = tree.new_element("BestiaryPortraitContainer", KIND_ELEMENT);
    {
        let c = tree.get_mut(container);
        c.width = SD::new(-4.0, 1.0);
        c.height = SD::new(-4.0, 1.0);
        c.h_align = 0.5;
        c.v_align = 0.5;
        c.ignores_mouse = true;
        c.overflow_hidden = true;
    }
    tree.set_padding(container, 0.0);
    tree.append(portrait, container);
    let front = tree.new_element("BestiaryPortraitFront", KIND_ELEMENT);
    {
        let f = tree.get_mut(front);
        f.width = SD::from_pixels(front_size[0] as f32);
        f.height = SD::from_pixels(front_size[1] as f32);
        f.h_align = 0.5;
        f.v_align = 0.5;
        f.ignores_mouse = true;
    }
    tree.set_padding(front, 0.0);
    tree.append(portrait, front);
    PortraitNodes { portrait, container, front }
}

/// The container's children in order: the background (when there is one), the overlays (each with its colour), and the icon.
/// Returns the layer nodes with their layer.
pub fn fill_portrait(tree: &mut ElementTree, nodes: &PortraitNodes, input: &PortraitIn) -> Vec<(NodeId, PortraitLayer)> {
    tree.remove_all_children(nodes.container);
    let mut out = Vec::new();
    if input.has_background {
        let bg = fill_element(tree, "BestiaryPortraitBackground");
        tree.append(nodes.container, bg);
        out.push((bg, PortraitLayer::Background(input.portrait_color)));
    }
    for (i, (has_image, color)) in input.overlays.iter().enumerate() {
        if !has_image {
            continue;
        }
        let ov = fill_element(tree, "BestiaryPortraitOverlay");
        tree.append(nodes.container, ov);
        let c = color.unwrap_or_else(|| lerp_color([255, 255, 255, 255], input.portrait_color, 0.5));
        out.push((ov, PortraitLayer::Overlay { index: i, color: c }));
    }
    let icon = fill_element(tree, "BestiaryPortraitIcon");
    tree.append(nodes.container, icon);
    out.push((icon, PortraitLayer::Icon { unlocked: input.unlocked_icon }));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn alphabetical_sorts_missing_entries_last_and_names_by_culture() {
        assert_eq!(alphabetical_compare(None, Some("a")), 1);
        assert_eq!(alphabetical_compare(Some("a"), None), -1);
        assert_eq!(alphabetical_compare(None, None), 0);
        // Mono: lower case first at the same letter, so "blue slime" < "Blue slime"; both before "Bunny".
        assert_eq!(alphabetical_compare(Some("blue slime"), Some("Bunny")), -1);
        assert_eq!(alphabetical_compare(Some("a"), Some("A")), -1);
    }

    use super::*;

    fn filters() -> Vec<FilterIn> {
        (0..5)
            .map(|i| FilterIn { name: format!("f{i}"), forced_display: None, image: (i % 2 == 0).then(|| ("Images/UI/Bestiary/Icon_Rank_Light".to_string(), [0, 0, 20, 20])) })
            .collect()
    }

    /// Five entries, each in one filter; filter 3 fits nothing (unavailable), filter 4 is forced on.
    fn fixture() -> (Vec<Vec<bool>>, Vec<UnlockState>) {
        let fits = vec![
            vec![true, false, false, false, false],
            vec![false, true, false, false, true],
            vec![false, false, true, false, false],
            vec![false, false, false, false, false],
            vec![false, false, false, false, false],
        ];
        let unlock = vec![
            UnlockState::CanShowStats,
            UnlockState::CanShowPortraitOnly,
            UnlockState::NotKnownAtAll,
            UnlockState::CanShowDropsWithDropRates,
            UnlockState::CanShowStats,
        ];
        (fits, unlock)
    }

    #[test]
    fn availability_needs_a_known_fitting_entry_or_a_forced_flag() {
        let (fits, unlock) = fixture();
        let mut f = filters();
        f[4].forced_display = Some(true);
        let avail = FilterState::availability(&f, &fits, &unlock);
        // Filter 2 fits only a NotKnownAtAll entry: unavailable. Filter 3 fits nothing. Filter 4 is forced on.
        assert_eq!(avail, vec![true, true, false, false, true]);
    }

    #[test]
    fn toggle_and_unavailable_drop_keep_the_active_list_right() {
        let (fits, unlock) = fixture();
        let f = filters();
        let mut s = FilterState::new(f.len());
        s.toggle(1);
        s.toggle(2);
        assert!(s.is_active(1) && s.is_active(2) && !s.is_active(0));
        s.toggle(2);
        assert!(!s.is_active(2));
        // Filter 1 becomes unavailable (its entries are forgotten) and leaves the active list.
        let mut avail = FilterState::availability(&f, &fits, &unlock);
        avail[1] = false;
        s.drop_unavailable(&avail);
        assert!(!s.is_active(1));
        assert!(!s.is_active(-2));
    }

    #[test]
    fn filter_sets_give_the_grid_entries_in_order() {
        let (fits, unlock) = fixture();
        let f = filters();
        let avail = FilterState::availability(&f, &fits, &unlock);
        let mut s = FilterState::new(f.len());
        // No active filter: every entry shows.
        let all: Vec<usize> = (0..5).filter(|&e| s.fits_entry(e, &fits, None)).collect();
        assert_eq!(all, vec![0, 1, 2, 3, 4]);
        // Filter 0 only.
        s.toggle(0);
        let one: Vec<usize> = (0..5).filter(|&e| s.fits_entry(e, &fits, None)).collect();
        assert_eq!(one, vec![0]);
        // Filters 1 and 0 (any match), and a search mask that drops entry 4.
        s.toggle(1);
        let search = vec![true, true, true, true, false];
        let two: Vec<usize> = (0..5).filter(|&e| s.fits_entry(e, &fits, Some(&search))).collect();
        assert_eq!(two, vec![0, 1]);
        // Filters 0 and 1 are available (filter 2 only fits a NotKnownAtAll entry; 3 and 4 fit nothing, unforced).
        assert_eq!(avail.iter().filter(|&&a| a).count(), 2);
    }

    /// Vanilla's `GetImage()` on a filter button: a framed image centred on the button, only for the filters that have one. The
    /// fixture's filters 0, 2 and 4 have an image (`filters()` in this module).
    #[test]
    fn a_filter_with_an_image_gets_one_framed_child_centred_on_its_button() {
        let mut tree = ElementTree::new([1000.0, 1000.0], 1.0);
        let root = tree.new_state("Root");
        let grid = new_filter_grid(&mut tree, root);
        let mut f = filters();
        f[0].image = Some(("Images/UI/Bestiary/Icon_Rank_Light".to_string(), [0, 0, 20, 20]));
        f[1].image = None;
        let (fits, unlock) = fixture();
        let avail = FilterState::availability(&f, &fits, &unlock);
        let mut s = FilterState::new(f.len());
        let buttons = rebuild_filter_grid(&mut tree, &Assets::production(), &grid, &f, &avail, &mut s);
        let kids = |i: usize| tree.get(buttons[i].node).children().len();
        assert_eq!(kids(0), 1, "the filter with an image has its image child");
        assert_eq!(kids(1), 0, "the filter without one has none");
        let img = tree.get(buttons[0].node).children()[0];
        assert_eq!((tree.get(img).h_align, tree.get(img).v_align), (0.5, 0.5));
    }

    #[test]
    fn filter_grid_layout_and_selection_records() {
        let mut tree = ElementTree::new([1000.0, 1000.0], 1.0);
        let root = tree.new_state("Root");
        let grid = new_filter_grid(&mut tree, root);
        let mut f = filters();
        f[4].forced_display = Some(true);
        let (fits, unlock) = fixture();
        let avail = FilterState::availability(&f, &fits, &unlock);
        let mut s = FilterState::new(f.len());
        s.toggle(0);
        let buttons = rebuild_filter_grid(&mut tree, &Assets::production(), &grid, &f, &avail, &mut s);
        tree.recalculate(root);
        assert_eq!(buttons.iter().map(|b| b.option).collect::<Vec<_>>(), vec![0, 1, -2, -2, 4]);
        let draws = filter_button_draws(&tree, &buttons, &f, &s, Some(0));
        assert!(draws[0].selected);
        assert_eq!(draws[0].color, SELECTED);
        assert_eq!(draws[0].opacity, 1.0);
        assert_eq!(draws[0].hover_name.as_deref(), Some("f0"));
        assert!(draws[0].image);
        assert!(!draws[1].selected);
        assert_eq!(draws[1].color, INVENTORY_DEFAULT);
        assert_eq!(draws[1].opacity, UNSELECTED_OPACITY);
        // The unavailable button: faded, shadow at alpha 0.2, no image and no hover name.
        assert_eq!(draws[3].fade, UNAVAILABLE_FADE);
        assert!(matches!(draws[3].shadow, Some(IconDraw::Locked { alpha, .. }) if alpha == SHADOW_ALPHA));
        assert_eq!(draws[3].hover_name, None);
        // Positions: button 1 is at column 1 of row 0 (6 + 34), and the container is 12 * 34 + 10 wide.
        let d1 = tree.dimensions(buttons[1].node);
        let d0 = tree.dimensions(buttons[0].node);
        assert!((d1.x - d0.x - 34.0).abs() < 1e-3);
        assert_eq!(filter_entries_to_show(5), (12, 1, 5));
    }

    #[test]
    fn filter_click_toggles_only_available_filters() {
        let mut s = FilterState::new(3);
        click_filter(&mut s, -2);
        assert!(s.active.is_empty());
        click_filter(&mut s, 2);
        assert!(s.is_active(2));
    }

    #[test]
    fn sort_click_goes_back_to_the_default_step() {
        let mut s = SortState::default();
        assert_eq!((s.prioritized, s.current_selected), (0, -1));
        s.click(3);
        assert_eq!((s.prioritized, s.current_selected), (3, 3));
        assert!(s.is_selected(3) && !s.is_selected(0));
        s.click(3);
        assert_eq!((s.prioritized, s.current_selected), (0, 0));
    }

    #[test]
    fn sort_results_for_five_sets() {
        // Entries as (a, b) pairs; the steps compare a, then b, then a descending.
        let entries: Vec<(i32, i32)> = vec![(2, 1), (1, 9), (2, 0), (1, 3), (3, 3)];
        let step = |i: usize, x: (i32, i32), y: (i32, i32)| -> i32 {
            match i {
                0 => x.0 - y.0,
                1 => x.1 - y.1,
                _ => y.0 - x.0,
            }
        };
        let run = |state: SortState| {
            let mut v = entries.clone();
            state.sort(&mut v, 3, &step);
            v
        };
        // Set 1: the default (step 0 first, then the others in order): a ascending, then b ascending.
        assert_eq!(run(SortState::default()), vec![(1, 3), (1, 9), (2, 0), (2, 1), (3, 3)]);
        // Set 2: step 1 first (b ascending), then a.
        let mut s = SortState::default();
        s.click(1);
        // b ascending (0, 1, 3, 3, 9); the tie on b = 3 falls to a ascending.
        assert_eq!(run(s), vec![(2, 0), (2, 1), (1, 3), (3, 3), (1, 9)]);
        // Set 3: step 2 first (a descending).
        let mut s = SortState::default();
        s.click(2);
        assert_eq!(run(s), vec![(3, 3), (2, 0), (2, 1), (1, 3), (1, 9)]);
        // Set 4: the click on the selected step falls back to the default step 0.
        let mut s = SortState::default();
        s.click(2);
        s.click(2);
        assert_eq!(run(s), vec![(1, 3), (1, 9), (2, 0), (2, 1), (3, 3)]);
    }

    #[test]
    fn sort_grid_skips_hidden_steps_and_stacks_rows() {
        let mut tree = ElementTree::new([1000.0, 1000.0], 1.0);
        let root = tree.new_state("Root");
        let grid = build_sort_grid(&mut tree, root, &[true, false, true, true]);
        tree.recalculate(root);
        assert_eq!(grid.buttons.iter().map(|b| b.1).collect::<Vec<_>>(), vec![0, 2, 3]);
        let d0 = tree.dimensions(grid.buttons[0].0);
        let d1 = tree.dimensions(grid.buttons[1].0);
        assert_eq!(d0.width, SORT_BUTTON_W);
        assert_eq!(d0.height, SORT_BUTTON_H);
        assert!((d1.y - d0.y - 28.0).abs() < 1e-3);
        // The panel is 3 rows of 28 plus 8, and sits 118 pixels in from the right of the grid (1000 - 118 - 126).
        let p = tree.dimensions(grid.panel);
        assert_eq!(p.height, (3 * 28 + 8) as f32);
        assert!((p.x - (1000.0 - 118.0 - 126.0)).abs() < 1e-3);
        let mut state = SortState::default();
        state.click(2);
        let draws = sort_button_draws(&tree, &grid, &state);
        assert_eq!(draws.iter().map(|d| d.selected).collect::<Vec<_>>(), vec![false, true, false]);
        assert_eq!(sort_entries_to_show(&grid), (1, 3, 3));
    }

    #[test]
    fn colour_helpers_truncate_like_the_draw() {
        assert_eq!(scale_color([73, 94, 171, 255], 0.9), [65, 84, 153, 229]);
        assert_eq!(scale_color([35, 40, 83, 255], 0.5), GRID_BG);
        assert_eq!(scale_color([89, 116, 213, 255], 0.9), PANEL_BORDER);
        assert_eq!(lerp_color([255, 255, 255, 255], [0, 0, 0, 255], 0.5), [127, 127, 127, 255]);
    }

    #[test]
    fn portrait_is_193_by_112_with_layers_in_order() {
        let mut tree = ElementTree::new([1000.0, 1000.0], 1.0);
        let root = tree.new_state("Root");
        let nodes = new_portrait(&mut tree, root, [40, 50]);
        let input = PortraitIn {
            has_background: true,
            portrait_color: [200, 100, 50, 255],
            overlays: vec![(true, None), (false, None), (true, Some([9, 8, 7, 255]))],
            front_size: [40, 50],
            unlocked_icon: true,
        };
        let layers = fill_portrait(&mut tree, &nodes, &input);
        tree.recalculate(root);
        let p = tree.dimensions(nodes.portrait);
        assert_eq!((p.width, p.height), (193.0, 112.0));
        let c = tree.dimensions(nodes.container);
        assert_eq!((c.width, c.height), (189.0, 108.0));
        assert_eq!(layers.len(), 4);
        assert_eq!(layers[0].1, PortraitLayer::Background([200, 100, 50, 255]));
        assert_eq!(layers[1].1, PortraitLayer::Overlay { index: 0, color: lerp_color([255; 4], [200, 100, 50, 255], 0.5) });
        assert_eq!(layers[2].1, PortraitLayer::Overlay { index: 2, color: [9, 8, 7, 255] });
        assert_eq!(layers[3].1, PortraitLayer::Icon { unlocked: true });
        let f = tree.dimensions(nodes.front);
        assert_eq!((f.width, f.height), (40.0, 50.0));
        assert!((f.x + f.width / 2.0 - (p.x + p.width / 2.0)).abs() < 1e-3);
        assert!(!layers.iter().any(|(_, l)| matches!(l, PortraitLayer::Overlay { index: 1, .. })));
    }
}
