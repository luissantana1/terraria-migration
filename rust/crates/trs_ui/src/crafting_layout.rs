//! Plan 70, 8d6a2: the element layout of the NewCraftingUI window (NewCraftingUI.cs: the constructor and `BuildInfinitesMenuContents`,
//! `UpdateCraftAreaSize` 0-, the grid's `ItemGrid`; UIDynamicItemCollection.cs for the cells). The rectangles are resolved by the
//! UIElement tree port (`tree.rs`, `list.rs`), so each one is vanilla's `Recalculate` arithmetic. The caller gives the screen size, the
//! UI scale (`UserInterface.GetDimensions` is the screen over `Main.UIScale`), the description's measured size and the counts.
//!
//! Not in the tree (named gaps): the search bar's children (the search button and the text box), the filter buttons' own sizes (their
//! frames come from the textures; each button is 40 px and sits at `Left = 40 * i`), the separator's height (from its texture), and the
//! scroll bar widget: the list's `_scrollbar` is not attached, so the view is the caller's `view` (`UIScrollbar.ViewPosition`), clamped
//! here as `UIScrollbar.SetView` and the setter do.

use crate::list;
use crate::style::{clamp, CalculatedStyle, Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use std::ops::Range;

/// `UIDynamicItemCollection.sizePerEntryX` and `sizePerEntryY` (44).
pub const CELL: i32 = 44;
/// `Main.inventoryScale` in `UIDynamicItemCollection.DrawSelf` (`3465f / 4095f`): the grid cells' scale.
pub const GRID_SCALE: f32 = 3465.0 / 4095.0;
/// `UpdateCraftAreaSize` (non-guide): the grid container is the window's bottom 77 pixels cut off, so its height is `-77` plus fill.
pub const CRAFT_AREA: f32 = 77.0;
/// The same with the Guide's menu open: his slot lies in the window.
pub const CRAFT_AREA_GUIDE: f32 = 130.0;
/// `UICreativeItemsInfiniteFilteringOptions`: one 40 pixel button per filter.
pub const FILTER_STEP: f32 = 40.0;

/// The caller's inputs of one layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutInput {
    /// The screen size in pixels (`originalScreenSize`).
    pub screen: [f32; 2],
    /// `Main.UIScale`: the root is the screen over this.
    pub ui_scale: f32,
    /// The description text's outer size (`_text.GetOuterDimensions()`, measured by the caller).
    pub description_size: [f32; 2],
    /// `_filterer.AvailableFilters.Count`: the ten categories and the fallback (11).
    pub filter_count: usize,
    /// `_itemGrid.Count`: the entries of the grid (`_filteredRecipes`).
    pub items: usize,
    /// The scroll view position before this frame (`UIScrollbar.ViewPosition`, pixels).
    pub view: f32,
    /// `Main.InGuideCraftMenu`.
    pub guide: bool,
}

/// The laid-out window. The tree is kept: the list's overflow clip (`list::clipping_rectangle`) reads it when the grid is drawn.
pub struct CraftingLayout {
    pub tree: ElementTree,
    pub list: NodeId,
    pub collection: NodeId,
    /// `NewCraftingUI`'s rectangle, and its inner top-left (the detail's origin: `GetInnerDimensions().ToRectangle().TopLeft()`).
    pub window: CalculatedStyle,
    pub inner_origin: [f32; 2],
    /// The description text (`_text`).
    pub description: CalculatedStyle,
    /// The search bar (`_searchBar`): its width is `-description - 10` plus the panel's inner width.
    pub search_bar: CalculatedStyle,
    /// The panel (`uIPanel`), and the grid container below the search bar (`_gridContainer`).
    pub panel: CalculatedStyle,
    pub grid_container: CalculatedStyle,
    /// The item list (`UIList`), its scroll bar, and the filter bar.
    pub list_rect: CalculatedStyle,
    pub scrollbar: CalculatedStyle,
    pub filters: CalculatedStyle,
    /// The 40 by 40 filter buttons: `[x, y, 40, 40]` each.
    pub filter_buttons: Vec<[f32; 4]>,
    /// The item collection's rectangle (`UIDynamicItemCollection`), its items per line, and the number of entries.
    pub collection_rect: Rect,
    pub items_per_line: i32,
    pub items: usize,
    /// `innerListHeight` (the grid's rows times 44) and the bar's view size (the list's inner height, clamped to the content).
    pub content_height: f32,
    pub view_size: f32,
    /// The clamped view position (`UIScrollbar.ViewPosition`), which the cells are drawn at.
    pub view: f32,
}

fn place(t: &mut ElementTree, id: NodeId, left: f32, top: f32, width: SD, height: SD) {
    let e = t.get_mut(id);
    e.left = SD::new(left, 0.0);
    e.top = SD::new(top, 0.0);
    e.width = width;
    e.height = height;
}

/// `UIScrollbar.SetView` and the `ViewPosition` setter: the view size is clamped to the content, the view position to
/// `0 ..= content - view size`. Returns (view position, view size).
pub fn clamp_view(view: f32, view_size: f32, content: f32) -> (f32, f32) {
    let size = clamp(view_size, 0.0, content);
    (clamp(view, 0.0, content - size), size)
}

/// `UIList.ScrollWheel` (the list's own part): `ViewPosition -= ScrollWheelValue`, clamped by the setter. Only the list takes it.
pub fn wheel_view(view: f32, view_size: f32, content: f32, scroll_wheel_value: i32) -> f32 {
    clamp_view(view - scroll_wheel_value as f32, view_size, content).0
}

/// `NewCraftingUI` and its children, laid out as vanilla's constructor and `UpdateCraftAreaSize` set them.
pub fn build(input: &LayoutInput) -> CraftingLayout {
    let mut t = ElementTree::new(input.screen, input.ui_scale);
    // NewCraftingUI: Left 20, Top 312, Width 490, Height -350 plus the parent's height (VAlign 0, HAlign 0, padding 0).
    let window = t.new_state("NewCraftingUI");
    place(&mut t, window, 20.0, 312.0, SD::new(490.0, 0.0), SD::new(-350.0, 1.0));
    // The total container fills the window; the panel is below its 38 px top, 490 wide and 38 px shorter than the container.
    let total = t.new_element("UIElement", KIND_ELEMENT);
    place(&mut t, total, 0.0, 0.0, SD::FILL, SD::FILL);
    t.append(window, total);
    let panel = t.new_element("UIPanel", KIND_ELEMENT);
    place(&mut t, panel, 0.0, 38.0, SD::new(0.0, 1.0), SD::new(-38.0, 1.0));
    // UIPanel's constructor pads by 12; the window sets PaddingRight to 8 afterwards (left, top, right, bottom).
    t.get_mut(panel).padding = [12.0, 12.0, 8.0, 12.0];
    t.append(total, panel);
    // The description text: Left -1, Top -2, its measured size.
    let text = t.new_element("UIText", KIND_ELEMENT);
    place(&mut t, text, -1.0, -2.0, SD::new(input.description_size[0], 0.0), SD::new(input.description_size[1], 0.0));
    t.append(panel, text);
    // The search bar: Top -4, HAlign 1, 24 high, and its width is the description's width plus 10 taken from the panel's width.
    let search = t.new_element("UIWrappedSearchBar", KIND_ELEMENT);
    place(&mut t, search, 0.0, -4.0, SD::new(-input.description_size[0] - 10.0, 1.0), SD::new(24.0, 0.0));
    t.get_mut(search).h_align = 1.0;
    t.append(panel, search);
    // The grid container: the panel's inner rectangle without the bottom 77 pixels, aligned to the bottom (VAlign 1).
    let grid = t.new_element("gridContainer", KIND_ELEMENT);
    place(&mut t, grid, 0.0, 0.0, SD::FILL, SD::new(-if input.guide { CRAFT_AREA_GUIDE } else { CRAFT_AREA }, 1.0));
    t.get_mut(grid).v_align = 1.0;
    t.append(panel, grid);
    // The separator: 8 narrower than the container, centred.
    let sep = t.new_element("UIHorizontalSeparator", KIND_ELEMENT);
    place(&mut t, sep, 0.0, 0.0, SD::new(-8.0, 1.0), SD::EMPTY);
    t.get_mut(sep).h_align = 0.5;
    t.append(grid, sep);
    // The list: 20 narrower and 7 shorter than the container, bottom-aligned (its top is 7 below the container's).
    let list = list::new_list(&mut t, "UIList");
    place(&mut t, list, 0.0, 0.0, SD::new(-20.0, 1.0), SD::new(-7.0, 1.0));
    t.get_mut(list).v_align = 1.0;
    t.append(grid, list);
    // The scroll bar: 20 wide, its height is the container's less 19, 4 above the bottom and on the right edge.
    let bar = t.new_element("UIScrollbar", KIND_ELEMENT);
    place(&mut t, bar, 0.0, -4.0, SD::new(20.0, 0.0), SD::new(-19.0, 1.0));
    {
        let e = t.get_mut(bar);
        e.width = SD::new(20.0, 0.0);
        e.max_width = SD::new(20.0, 0.0);
        e.padding = [0.0, 5.0, 0.0, 5.0];
        e.v_align = 1.0;
        e.h_align = 1.0;
    }
    t.append(grid, bar);
    // The item grid: the UIDynamicItemCollection, 100 percent of the list's inner width, centred. Its height is `MinHeight`, set below.
    let coll = t.new_element("UIDynamicItemCollection", KIND_ELEMENT);
    place(&mut t, coll, 0.0, 0.0, SD::new(0.0, 1.0), SD::EMPTY);
    t.get_mut(coll).h_align = 0.5;
    list::add(&mut t, list, coll);
    // The filter bar: 40 per filter, 40 high, 4 below the window's top, centred in the window.
    let filters = t.new_element("UICreativeItemsInfiniteFilteringOptions", KIND_ELEMENT);
    place(&mut t, filters, 0.0, 4.0, SD::new(FILTER_STEP * input.filter_count as f32, 0.0), SD::new(FILTER_STEP, 0.0));
    t.get_mut(filters).h_align = 0.5;
    t.append(total, filters);

    // `UpdateSize`: items per line is the collection's width over 44 (an int division); the height is the rows times 44.
    t.recalculate(window);
    let per = (t.dimensions(coll).to_rectangle().width / CELL).max(1);
    let rows = (input.items as i32 + per - 1) / per;
    t.get_mut(coll).min_height = SD::new((CELL * rows) as f32, 0.0);
    t.recalculate(window);

    // `UIScrollbar.SetView(list inner height, innerListHeight)`, then `DrawSelf` moves the inner list by `-ViewPosition`.
    let content = list::total_height(&t, list);
    let inner = t.get(list).list.as_ref().expect("a UIList element").inner;
    let (view, view_size) = clamp_view(input.view, t.inner_dimensions(list).height, content);
    t.get_mut(inner).top = SD::new(-view, 0.0);
    t.recalculate(window);

    let inner_window = t.inner_dimensions(window).to_rectangle();
    let filters_rect = t.dimensions(filters);
    let filter_buttons = (0..input.filter_count).map(|i| [filters_rect.x + FILTER_STEP * i as f32, filters_rect.y, FILTER_STEP, FILTER_STEP]).collect();
    CraftingLayout {
        window: t.dimensions(window),
        inner_origin: [inner_window.x as f32, inner_window.y as f32],
        description: t.dimensions(text),
        search_bar: t.dimensions(search),
        panel: t.dimensions(panel),
        grid_container: t.dimensions(grid),
        list_rect: t.dimensions(list),
        scrollbar: t.dimensions(bar),
        filters: filters_rect,
        filter_buttons,
        collection_rect: t.dimensions(coll).to_rectangle(),
        items_per_line: per,
        items: input.items,
        content_height: content,
        view_size,
        view,
        list,
        collection: coll,
        tree: t,
    }
}

impl CraftingLayout {
    /// `NewCraftingUI.IsMouseHovering`'s rectangle: the window.
    pub fn window_contains(&self, mouse: [i32; 2]) -> bool {
        self.window.to_rectangle().contains(mouse[0], mouse[1])
    }

    /// The list's rectangle (`ContainsPoint`): the wheel goes to the list only when the mouse is on it.
    pub fn list_contains(&self, mouse: [i32; 2]) -> bool {
        self.list_rect.to_rectangle().contains(mouse[0], mouse[1])
    }

    /// `GetItemSlotHitbox`: the 44 by 44 box of entry `index` (row-major, `items_per_line` columns). `startX` is the collection's
    /// centre minus `22 * items_per_line` (the C# `Rectangle.Center`, int division), `startY` the collection's top at this view.
    pub fn cell_rect(&self, index: usize) -> Rect {
        let per = self.items_per_line.max(1) as usize;
        let c = self.collection_rect;
        let start_x = c.x + c.width / 2 - (CELL * per as i32) / 2;
        let (col, row) = ((index % per) as i32, (index / per) as i32);
        Rect { x: start_x + col * CELL, y: c.y + row * CELL, width: CELL, height: CELL }
    }

    /// `GetGridParameters`: the entries whose cells can show in the list at this view (the list's rectangle is the culling area).
    /// The first row is the rows that lie fully above the list (C# int division), the last is `ceil(list height / 44)` rows further
    /// and one more row, as vanilla; the cells of the range are drawn and clipped to the list.
    pub fn visible_cells(&self) -> Range<usize> {
        let per = self.items_per_line.max(1) as usize;
        let cull = self.list_rect.to_rectangle();
        let num = (cull.y.min(self.collection_rect.y) - cull.y) / CELL;
        let start = ((-num) as usize) * per;
        let rows = (cull.height as f32 / CELL as f32).ceil().max(0.0) as usize;
        let limit = rows * per + start + per;
        let s = start.min(self.items);
        s..limit.min(self.items).max(s)
    }

    /// `UIDynamicItemCollection.DrawSelf`'s hover: the collection is hovered and the cell's box holds the mouse (not while the mouse
    /// interface is ignored). Only the visible range is looked at.
    pub fn hovered_cell(&self, mouse: [i32; 2], ignore_mouse_interface: bool) -> Option<usize> {
        if ignore_mouse_interface || !self.collection_rect.contains(mouse[0], mouse[1]) {
            return None;
        }
        self.visible_cells().find(|&i| self.cell_rect(i).contains(mouse[0], mouse[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(screen: [f32; 2], items: usize, view: f32) -> LayoutInput {
        LayoutInput { screen, ui_scale: 1.0, description_size: [100.0, 16.0], filter_count: 11, items, view, guide: false }
    }

    #[test]
    fn layout_at_1920x1080_is_the_hand_derived_rectangles() {
        // Root 1920 x 1080. Window: Left 20, Top 312, Width 490, Height 1080 - 350 = 730.
        let l = build(&input([1920.0, 1080.0], 25, 0.0));
        assert_eq!(l.window, CalculatedStyle::new(20.0, 312.0, 490.0, 730.0));
        assert_eq!(l.inner_origin, [20.0, 312.0]);
        // Panel: Top 38, height 730 - 38 = 692. Inner: left 12, top 12, right 8, bottom 12, so 470 by 668 from (32, 362).
        assert_eq!(l.panel, CalculatedStyle::new(20.0, 350.0, 490.0, 692.0));
        // Description: Left -1, Top -2 inside the panel's inner rectangle.
        assert_eq!(l.description.position(), [31.0, 360.0]);
        // Search bar: width 470 - 100 - 10 = 360, HAlign 1 (right edge at 32 + 470 = 502), Top -4.
        assert_eq!(l.search_bar, CalculatedStyle::new(142.0, 358.0, 360.0, 24.0));
        // Grid container: 668 - 77 = 591, VAlign 1 (so its top is 362 + 77 = 439).
        assert_eq!(l.grid_container, CalculatedStyle::new(32.0, 439.0, 470.0, 591.0));
        // List: 470 - 20 = 450 wide, 591 - 7 = 584 high, 7 below the container's top: y = 446.
        assert_eq!(l.list_rect, CalculatedStyle::new(32.0, 446.0, 450.0, 584.0));
        // Scroll bar: 20 wide at the container's right edge (32 + 470 - 20 = 482), height 591 - 19 = 572, Top -4 with VAlign 1:
        // y = 439 + (591 - 572) - 4 = 454.
        assert_eq!(l.scrollbar, CalculatedStyle::new(482.0, 454.0, 20.0, 572.0));
        // Filters: 11 * 40 = 440 wide, centred in 490 (x = 20 + 25), Top 4 (y = 316).
        assert_eq!(l.filters, CalculatedStyle::new(45.0, 316.0, 440.0, 40.0));
        assert_eq!(l.filter_buttons[0], [45.0, 316.0, 40.0, 40.0]);
        assert_eq!(l.filter_buttons[10], [445.0, 316.0, 40.0, 40.0]);
    }

    #[test]
    fn cells_are_centred_in_the_collection_with_ten_per_line() {
        // The collection is the list's width, 450: 450 / 44 = 10 per line. startX = centre 32 + 225 minus 220 = 37.
        let l = build(&input([1920.0, 1080.0], 25, 0.0));
        assert_eq!(l.items_per_line, 10);
        assert_eq!(l.collection_rect, Rect { x: 32, y: 446, width: 450, height: 132 });
        assert_eq!(l.cell_rect(0), Rect { x: 37, y: 446, width: 44, height: 44 });
        assert_eq!(l.cell_rect(9), Rect { x: 433, y: 446, width: 44, height: 44 });
        assert_eq!(l.cell_rect(10), Rect { x: 37, y: 490, width: 44, height: 44 });
        assert_eq!(l.cell_rect(24), Rect { x: 213, y: 534, width: 44, height: 44 });
        // 25 entries, 3 rows of 44: nothing scrolls (132 < 584), and every entry is in the visible range.
        assert_eq!(l.view, 0.0);
        assert_eq!(l.visible_cells(), 0..25);
    }

    #[test]
    fn layout_at_1280x720_shrinks_the_grid_and_the_list() {
        // Root 1280 x 720: window height 370, panel 332, inner 308 (the container is 231 high, the list 224, the bar 212).
        let l = build(&input([1280.0, 720.0], 100, 0.0));
        assert_eq!(l.window, CalculatedStyle::new(20.0, 312.0, 490.0, 370.0));
        assert_eq!(l.grid_container, CalculatedStyle::new(32.0, 439.0, 470.0, 231.0));
        assert_eq!(l.list_rect, CalculatedStyle::new(32.0, 446.0, 450.0, 224.0));
        assert_eq!(l.scrollbar, CalculatedStyle::new(482.0, 454.0, 20.0, 212.0));
        // 100 entries: 10 rows, 440 high. The view can move 440 - 224 = 216 pixels.
        assert_eq!(l.content_height, 440.0);
        assert_eq!(l.view_size, 224.0);
    }

    #[test]
    fn scroll_clamps_to_the_content_and_the_view() {
        // UIScrollbar.SetView: the view size is clamped to the content, the position to 0 ..= content - view size.
        assert_eq!(clamp_view(1000.0, 224.0, 440.0), (216.0, 224.0));
        assert_eq!(clamp_view(-5.0, 224.0, 440.0), (0.0, 224.0));
        // Everything fits (132 of 584): the view size becomes the content, and the position is 0.
        assert_eq!(clamp_view(10.0, 584.0, 132.0), (0.0, 132.0));
        let l = build(&input([1280.0, 720.0], 100, 1000.0));
        assert_eq!(l.view, 216.0);
        // At the bottom the first visible row is row 216 / 44 = 4 (fully above: rows 0 to 3 = 176 px, row 4 partly).
        assert_eq!(l.cell_rect(40).y, 446 - 216 + 4 * 44);
        assert_eq!(l.visible_cells().start, 40);
    }

    #[test]
    fn the_wheel_moves_the_view_only_over_the_list_and_clamps() {
        // ScrollWheelValue 120 (one notch up) moves the view down by 120 (`ViewPosition -= value`), clamped to 0 ..= 216.
        assert_eq!(wheel_view(96.0, 224.0, 440.0, 120), 0.0);
        assert_eq!(wheel_view(96.0, 224.0, 440.0, -120), 216.0);
        assert_eq!(wheel_view(100.0, 224.0, 440.0, -60), 160.0);
        let l = build(&input([1280.0, 720.0], 100, 96.0));
        assert!(l.list_contains([100, 500]));
        assert!(!l.list_contains([5, 5]));
        // The view 96: the first visible entry is row 2 (rows 0 and 1 are 88 px above the list's top) at 2 * 10 = 20.
        assert_eq!(l.visible_cells(), 20..90);
        assert_eq!(l.cell_rect(20).y, 446 - 96 + 2 * 44);
    }

    #[test]
    fn hover_needs_the_collection_and_the_cell_box() {
        let l = build(&input([1920.0, 1080.0], 25, 0.0));
        assert_eq!(l.hovered_cell([40, 450], false), Some(0));
        assert_eq!(l.hovered_cell([82, 450], false), Some(1), "the second cell starts at 81");
        assert_eq!(l.hovered_cell([40, 450], true), None, "an ignored mouse interface hovers nothing");
        assert_eq!(l.hovered_cell([5, 450], false), None);
    }
}
