//! The creative item grid (plan 70, 8g8d): `GameContent/UI/Elements/UICreativeItemGrid.cs` (35), a `UIDynamicItemCollection<Item>`
//! (`UIDynamicItemCollection.cs`, 171: the cell arithmetic, the culling range, the size rule). The grid of the infinite items window
//! (8g8b) and the research window (8g8c) shows its cells through this.
//!
//! Layout: the grid is `Width = 100%`, `HAlign` 0.5, and its min height is `44 * ceil(count / items_per_line)` (`UpdateSize`, run after
//! `Recalculate`). `items_per_line` is the grid's width over 44 (int). The cell arithmetic is the one of `crafting_layout.rs`
//! (`cell_rect`, `visible_cells`), written here for the creative grid's own inputs.
//!
//! Caller inputs: the entries ([`GridItem`]: the item type and the two research flags of `ItemsSacrificedUnlocksTracker`, which
//! are not in the snapshot), the mouse position, the mouse-interface flag and the culling rectangle (`Parent.GetViewCullingArea()`).
//!
//! Draw: [`draw`] returns one record per visible cell ([`GridSlotDraw`]: the context 29 when fully researched, else 34; the
//! hovered cell's `ItemSlot.Handle` and the clear of the newly researched status are out events).
//!
//! Out events ([`GridOut`]): `ItemSlotHandle { context, item_type }` (`ItemSlot.Handle` on the hovered cell),
//! `ClearNewlyResearched { item_type }` (`ClearNewlyResearchedStatus`), `MouseInterface` (`Main.LocalPlayer.mouseInterface = true`).
//!
//! Gaps: the `Main.inventoryScale` (`3465 / 4095`, the cells' scale) is recorded; the texture-load skip of `DrawSelf` (a texture not
//! loaded is skipped and counted down) is not modelled: every item texture is taken as loaded. The gamepad shortcut
//! (`UILinkPointNavigator.Shortcuts`) is dropped (decision 127). `ItemSlot.Handle` on the hovered clone is the host's.

use crate::crafting_layout::{CELL, GRID_SCALE};
use crate::style::{CalculatedStyle, Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use std::ops::Range;

/// `UIItemGrid`'s context of a fully researched item (`ItemSlot` context 29) and of one not yet researched (34).
pub const CONTEXT_RESEARCHED: i32 = 29;
pub const CONTEXT_UNRESEARCHED: i32 = 34;

/// One entry of the grid: the item type, and the research flags of the tracker for this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridItem {
    pub item_type: i32,
    /// `ItemsSacrificedUnlocksTracker.IsFullyResearched(type)`.
    pub fully_researched: bool,
    /// `ItemsSacrificedUnlocksTracker.IsNewlyResearched(type)`.
    pub newly_researched: bool,
}

/// One drawn cell: the item, the slot context, the draw position (the cell's top-left), whether it is hovered, and the
/// new-and-shiny highlight (`DrawNewAndShinyHighlightOverride`), after the hovered clear.
#[derive(Clone, Debug, PartialEq)]
pub struct GridSlotDraw {
    pub index: usize,
    pub item_type: i32,
    pub context: i32,
    pub pos: [f32; 2],
    pub hovering: bool,
    pub new_and_shiny: bool,
    pub scale: f32,
}

/// The out events of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridOut {
    ItemSlotHandle { context: i32, item_type: i32 },
    ClearNewlyResearched { item_type: i32 },
    MouseInterface,
}

/// The draw record of the grid: its visible cells in order.
#[derive(Clone, Debug, PartialEq)]
pub struct GridDraw {
    pub cells: Vec<GridSlotDraw>,
}

/// `UIDynamicItemCollection.Recalculate`'s `UpdateSize`: the items per line (the grid's width over 44, int), and the min height.
pub fn items_per_line(width: f32) -> i32 {
    width as i32 / CELL
}

/// The rows needed for `count` entries at `per_line` columns: `ceil(count / per_line)`. A grid with no column has no rows here
/// (vanilla divides by zero; the port keeps the grid empty).
pub fn rows(count: usize, per_line: i32) -> i32 {
    if per_line <= 0 {
        return 0;
    }
    ((count as i32) + per_line - 1) / per_line
}

/// The grid element (`UICreativeItemGrid` constructor): `Width = 100%`, `HAlign` 0.5, the padding 0 (the base's default in this port).
pub fn new_item_grid(tree: &mut ElementTree, parent: NodeId) -> NodeId {
    let id = tree.new_element("UICreativeItemGrid", KIND_ELEMENT);
    {
        let e = tree.get_mut(id);
        e.width = SD::from_percent(1.0);
        e.h_align = 0.5;
    }
    tree.append(parent, id);
    id
}

/// `UpdateSize`: sets the grid's min height from its current width and the count. The host runs `tree.recalculate` after it (the
/// port has no override hook, as for the emote menu's scrollbar rule).
pub fn update_size(tree: &mut ElementTree, grid: NodeId, count: usize) {
    let width = tree.dimensions(grid).width;
    let per = items_per_line(width);
    tree.get_mut(grid).min_height = SD::from_pixels((CELL * rows(count, per)) as f32);
}

/// `GetGridParameters`' start (the cell offset of the first visible row) and end (the entry after the last visible one).
/// `dims` is the grid's rectangle, `cull` the parent's culling area.
pub fn visible_range(dims: CalculatedStyle, cull: Rect, per_line: i32, count: usize) -> Range<usize> {
    let rect = dims.to_rectangle();
    let per = per_line.max(0) as usize;
    let num = (cull.y.min(rect.y) - cull.y) / CELL;
    let start = ((-num).max(0) as usize) * per;
    let rows_shown = (cull.height as f32 / CELL as f32).ceil().max(0.0) as usize;
    let end = rows_shown * per + start + per;
    let s = start.min(count);
    s..end.min(count).max(s)
}

/// `GetItemSlotHitbox`: the cell `index` of the grid at `dims`. `startX` is the centre minus `22 * per_line`; the row is `index / per_line`
/// from the grid's top, so the culled start (`GetGridParameters`) moves the origin and the index together and the cell stays put.
pub fn cell_rect(dims: CalculatedStyle, per_line: i32, index: usize) -> Rect {
    let rect = dims.to_rectangle();
    let per = per_line.max(1) as usize;
    let start_x = rect.x + rect.width / 2 - (CELL * per as i32) / 2;
    let (col, row) = ((index % per) as i32, (index / per) as i32);
    Rect { x: start_x + col * CELL, y: rect.y + row * CELL, width: CELL, height: CELL }
}

/// `DrawSelf`: the visible cells, in order, with the hover of each. `hovered` is the grid's `IsMouseHovering`, `mouse` the mouse
/// position, `ignore_mouse_interface` `PlayerInput.IgnoreMouseInterface`. A hovered cell draws the clone (the same type), so the
/// record keeps the type. Returns the record and the out events in vanilla's order (per cell: the handle, the clear, then the draw).
pub fn draw(
    tree: &ElementTree,
    grid: NodeId,
    items: &[GridItem],
    cull: Rect,
    mouse: [i32; 2],
    ignore_mouse_interface: bool,
) -> (GridDraw, Vec<GridOut>) {
    let dims = tree.dimensions(grid);
    let hovering_grid = tree.get(grid).is_mouse_hovering;
    let per = items_per_line(dims.width);
    let range = visible_range(dims, cull, per, items.len());
    let mut cells = Vec::new();
    let mut outs = Vec::new();
    for i in range {
        let item = items[i];
        let rect = cell_rect(dims, per, i);
        let context = if item.fully_researched { CONTEXT_RESEARCHED } else { CONTEXT_UNRESEARCHED };
        let hovering = hovering_grid && !ignore_mouse_interface && rect.contains(mouse[0], mouse[1]);
        let mut new_and_shiny = item.newly_researched;
        if hovering {
            outs.push(GridOut::MouseInterface);
            outs.push(GridOut::ItemSlotHandle { context, item_type: item.item_type });
            outs.push(GridOut::ClearNewlyResearched { item_type: item.item_type });
            // The clear runs before the highlight flag is read (`DrawNewAndShinyHighlightOverride`). Assumed: the clear resets the flag
            // of this type (the tracker is not in this part).
            new_and_shiny = false;
        }
        cells.push(GridSlotDraw {
            index: i,
            item_type: item.item_type,
            context,
            pos: [rect.x as f32, rect.y as f32],
            hovering,
            new_and_shiny,
            scale: GRID_SCALE,
        });
    }
    (GridDraw { cells }, outs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(n: usize) -> Vec<GridItem> {
        (0..n).map(|i| GridItem { item_type: 100 + i as i32, fully_researched: i % 2 == 0, newly_researched: false }).collect()
    }

    #[test]
    fn items_per_line_is_the_width_over_44() {
        assert_eq!(items_per_line(440.0), 10);
        assert_eq!(items_per_line(439.9), 9);
        assert_eq!(rows(21, 10), 3);
        assert_eq!(rows(20, 10), 2);
        assert_eq!(rows(0, 10), 0);
        assert_eq!(rows(5, 0), 0);
    }

    #[test]
    fn the_cells_are_centred_in_rows_of_44() {
        let dims = CalculatedStyle::new(100.0, 50.0, 440.0, 200.0);
        // 10 per line: startX = 100 + 220 - 220 = 100.
        let r0 = cell_rect(dims, 10, 0);
        assert_eq!(r0, Rect { x: 100, y: 50, width: 44, height: 44 });
        let r11 = cell_rect(dims, 10, 11);
        assert_eq!(r11, Rect { x: 144, y: 94, width: 44, height: 44 });
    }

    #[test]
    fn the_visible_range_starts_at_the_first_row_in_view_and_ends_one_row_past_the_list() {
        let dims = CalculatedStyle::new(0.0, 0.0, 440.0, 2000.0);
        // The culling area starts at 88 (two rows above the grid's top at 0 are not in it: num = (min(88, 0) - 88) / 44 = -2).
        let cull = Rect { x: 0, y: 88, width: 440, height: 176 };
        let r = visible_range(dims, cull, 10, 500);
        // start = 2 rows = 20 entries; rows shown = ceil(176 / 44) = 4; end = 4 * 10 + 20 + 10 = 70.
        assert_eq!(r, 20..70);
        assert_eq!(visible_range(dims, cull, 10, 30), 20..30);
    }

    #[test]
    fn a_hovered_cell_handles_the_item_and_clears_its_new_status() {
        let mut tree = ElementTree::new([1920.0, 1080.0], 1.0);
        let root = tree.new_element("root", KIND_ELEMENT);
        let grid = new_item_grid(&mut tree, root);
        tree.get_mut(grid).height = SD::from_pixels(200.0);
        tree.get_mut(root).width = SD::from_pixels(440.0);
        tree.get_mut(root).height = SD::from_pixels(200.0);
        tree.recalculate(root);
        let mut its = items(3);
        its[0].newly_researched = true;
        let cull = tree.dimensions(grid).to_rectangle();
        tree.get_mut(grid).is_mouse_hovering = true;
        let d = tree.dimensions(grid);
        let first = cell_rect(d, 10, 0);
        let (rec, outs) = draw(&tree, grid, &its, cull, [first.x + 2, first.y + 2], false);
        assert_eq!(rec.cells.len(), 3);
        assert!(rec.cells[0].hovering && !rec.cells[0].new_and_shiny);
        assert_eq!(rec.cells[0].context, CONTEXT_RESEARCHED);
        assert_eq!(rec.cells[1].context, CONTEXT_UNRESEARCHED);
        assert!(outs.contains(&GridOut::ClearNewlyResearched { item_type: 100 }));
        assert!(outs.contains(&GridOut::ItemSlotHandle { context: CONTEXT_RESEARCHED, item_type: 100 }));
        assert!(outs.contains(&GridOut::MouseInterface));
        // With the mouse interface ignored, nothing is hovered and nothing is handled.
        let (rec2, outs2) = draw(&tree, grid, &its, cull, [first.x + 2, first.y + 2], true);
        assert!(!rec2.cells[0].hovering && outs2.is_empty());
        assert!(rec2.cells[0].new_and_shiny);
    }
}
