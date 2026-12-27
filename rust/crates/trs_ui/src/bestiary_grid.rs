//! The bestiary entry grid, its buttons and their icons (plan 70, 8g5a): `GameContent/UI/Elements/UIBestiaryEntryGrid.cs` (126: the
//! window of entries that fits the grid, the page offset and clamp, the range text, the cell layout), `UIBestiaryEntryButton.cs`
//! (171: the 72 pixel slot, its display number, its borders and the hover sound) and `UIBestiaryEntryIcon.cs` (73: the locked icon
//! and the hover flag).
//!
//! Pattern A: the grid and its buttons are elements of the port's tree (`tree.rs`). [`fill_grid`] makes the buttons as
//! `FillBestiarySpaceWithEntries` does (children of the grid, percent positions at the cell centres, 0.5 alignment); the caller
//! then runs `tree.recalculate` on the grid, so the rectangles are the tree's `Recalculate` arithmetic. Vanilla's `Recalculate`
//! override of the grid calls the fill again; the port's caller does that step (no override hook in `tree.rs`).
//!
//! Caller inputs (none is read from the game): the entry list ([`EntryIn`]: the unlock state, whether the icon is unlocked
//! (`Icon.GetUnlockState`), the display index, the hover text (`Icon.GetHoverText`)). The icon's own draw (the bestiary icon
//! textures and the portrait rules) is not in this part: [`IconDraw`] records the rectangle and the flags.
//!
//! Out events (never performed here): the hover sound 12 ([`GridState::set_hover`]); the click on an entry is the host's
//! `OnLeftClick` (the grid's `_clickOnEntryEvent`), not a port event.
//!
//! Gaps: the `UIText` number is recorded as text and position (its font layout is the text port's); the hover text is the
//! caller's string (`Main.instance.MouseText` is drawn by the host).

use crate::draw::Assets;
use crate::widgets;
use crate::style::{CalculatedStyle, Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use std::ops::Range;

/// `UIBestiaryEntryButton`: the slot is 72 by 72 pixels (`Height.Set(72f, 0f)`, `Width.Set(72f, 0f)`).
pub const SLOT: i32 = 72;
/// The icon container inside the slot is `Width.Set(-4f, 1f)`: 2 pixels in from each side.
pub const CONTAINER_INSET: f32 = 2.0;
/// The display number's offset from the slot (`Top` and `Left` 10 pixels), scale 0.9.
pub const NUMBER_OFFSET: f32 = 10.0;
pub const NUMBER_SCALE: f32 = 0.9;
/// `Color.White * 0.15f` for the locked icon (`UIBestiaryEntryIcon.DrawSelf`).
pub const LOCKED_ALPHA: f32 = 0.15;
/// `SoundEngine.PlaySound(12)` on the button's `MouseOver`.
pub const HOVER_SOUND: u32 = 12;

/// `BestiaryEntryUnlockState` (the order is vanilla's: `>` compares it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnlockState {
    NotKnownAtAll = 0,
    CanShowPortraitOnly = 1,
    CanShowStats = 2,
    CanShowDropsWithoutDropRates = 3,
    CanShowDropsWithDropRates = 4,
}

/// One entry as the caller gives it for the grid (the vanilla `BestiaryEntry`'s icon and collection info).
#[derive(Clone, Debug, PartialEq)]
pub struct EntryIn {
    /// The net id of the NPC on its picture.
    pub npc: Option<i32>,
    /// `UIInfoProvider.GetEntryUICollectionInfo().UnlockState`.
    pub unlock: UnlockState,
    /// `Icon.GetUnlockState(collectionInfo)`: whether the icon is drawn (else the locked icon).
    pub unlocked_icon: bool,
    /// `IBestiaryEntryDisplayIndex.BestiaryDisplayIndex`, when the entry has one.
    pub display_index: Option<i32>,
    /// `Icon.GetHoverText(collectionInfo)`.
    pub hover_text: String,
    /// Whether the entry has a background image provider (the portrait variant only; `TryGettingBackgroundImageProvider`).
    pub has_background: bool,
}

/// `Utils.Clamp<int>`.
fn clamp_i(value: i32, min: i32, max: i32) -> i32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// `FixBestiaryRange(offset, maxEntriesToHave)`: the new first index, clamped to `0..=max(0, last - max)`.
pub fn fix_range(at: i32, offset: i32, max: i32, last: i32) -> i32 {
    clamp_i(at + offset, 0, (last - max).max(0))
}

/// `GetEntriesToShow`: the grid's cells per row and per column, and the total (`w * h`, the number of entries shown).
/// `width` and `height` are the grid's dimensions in whole pixels (`GetDimensions().ToRectangle()`).
pub fn entries_to_show(width: i32, height: i32) -> (i32, i32, i32) {
    let w = width / SLOT;
    let h = height / SLOT;
    (w, h, w * h)
}

/// The grid's paging state: `_atEntryIndex`, `_lastEntry` (the list's count) and the hovered button (client state).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridState {
    pub at_entry: i32,
    pub last_entry: i32,
    /// The index (into the shown window) of the button under the mouse, if any (`IsMouseHovering`).
    pub hover: Option<usize>,
}

impl GridState {
    /// The constructor: `UpdateEntries` (the count) and the page at 0.
    pub fn new(entry_count: usize) -> Self {
        GridState { at_entry: 0, last_entry: entry_count as i32, hover: None }
    }

    /// `UpdateEntries`: `_lastEntry = _workingSetEntries.Count`.
    pub fn update_entries(&mut self, entry_count: usize) {
        self.last_entry = entry_count as i32;
    }

    /// `OffsetLibrary(offset)` with the `FixBestiaryRange` clamp (the fill calls it with 0).
    pub fn offset(&mut self, offset: i32, max: i32) {
        self.at_entry = fix_range(self.at_entry, offset, max, self.last_entry);
    }

    /// `OffsetLibraryByPages(howManyPages)`: the offset is `pages * maxEntriesToHave`.
    pub fn offset_by_pages(&mut self, pages: i32, max: i32) {
        self.offset(pages * max, max);
    }

    /// The entries shown: `workingSet[at .. min(last, at + max))`.
    pub fn visible(&self, max: i32) -> Range<usize> {
        let num = self.last_entry.min(self.at_entry + max);
        (self.at_entry.max(0) as usize)..(num.max(0) as usize)
    }

    /// `GetRangeText`: `"{first}-{last} ({count})"` for the shown window (the first is 1-based).
    pub fn range_text(&self, max: i32) -> String {
        let num = self.last_entry.min(self.at_entry + max);
        let num2 = (self.at_entry + 1).min(num);
        format!("{}-{} ({})", num2, num, self.last_entry)
    }

    /// `SetHover`: the button under the mouse. Returns the hover sound when a button is entered (vanilla's `MouseOver`).
    pub fn set_hover(&mut self, hovered: Option<usize>) -> Option<u32> {
        let entered = hovered.is_some() && hovered != self.hover;
        self.hover = hovered;
        if entered {
            Some(HOVER_SOUND)
        } else {
            None
        }
    }
}

/// `FillBestiarySpaceWithEntries`: removes the grid's children, fixes the range for the grid's current size, and appends one
/// button per shown entry (row by row, `k` across and `j` down). Returns the buttons with the entry index each shows.
///
/// The grid's size must be laid out (`tree.recalculate(grid)`) before the call, as the C# `GetDimensions` reads it.
pub fn fill_grid(tree: &mut ElementTree, grid: NodeId, entries: &[EntryIn], state: &mut GridState) -> Vec<(NodeId, usize)> {
    tree.remove_all_children(grid);
    state.update_entries(entries.len());
    let dims = tree.dimensions(grid).to_rectangle();
    let (w, h, max) = entries_to_show(dims.width, dims.height);
    state.offset(0, max);
    let range = state.visible(max);
    let mut out = Vec::new();
    if w <= 0 || h <= 0 {
        return out;
    }
    let num3 = 0.5f32 / w as f32;
    let num4 = 0.5f32 / h as f32;
    let mut num2 = 0usize;
    let shown = range.len();
    for j in 0..h {
        for k in 0..w {
            if num2 >= shown {
                break;
            }
            let entry = range.start + num2;
            num2 += 1;
            let button = tree.new_element("BestiaryEntryButton", KIND_ELEMENT);
            {
                let e = tree.get_mut(button);
                e.width = SD::from_pixels(SLOT as f32);
                e.height = SD::from_pixels(SLOT as f32);
                e.h_align = 0.5;
                e.v_align = 0.5;
                e.left = SD::new(0.0, k as f32 / w as f32 - 0.5 + num3);
                e.top = SD::new(0.0, j as f32 / h as f32 - 0.5 + num4);
            }
            tree.set_padding(button, 0.0);
            tree.set_snap_point(button, "Entries", num2 as i32, Some([0.2, 0.7]), None);
            tree.append(grid, button);
            out.push((button, entry));
        }
    }
    out
}

/// The grid element's size and the initial state: `new UIBestiaryEntryGrid`'s `Width` and `Height` at 100 percent.
pub fn new_grid(tree: &mut ElementTree, parent: NodeId) -> NodeId {
    let grid = tree.new_element("BestiaryEntryGrid", KIND_ELEMENT);
    {
        let e = tree.get_mut(grid);
        e.width = SD::from_percent(1.0);
        e.height = SD::from_percent(1.0);
    }
    tree.set_padding(grid, 0.0);
    tree.append(parent, grid);
    grid
}

/// One layer of a button, in draw order (the children order of `UIBestiaryEntryButton`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// `Images/UI/Bestiary/Slot_Back` (in the icon container).
    Back,
    /// The portrait background image (the pretty variant only, when the entry has one).
    Background,
    /// The icon container's icon ([`IconDraw`]).
    Icon,
    /// The display number text.
    Number,
    /// `Images/UI/Bestiary/Slot_Overlay` (drawn only while not hovered; the pretty variant removes it).
    Overlay,
    /// `Images/UI/Bestiary/Slot_Front`.
    Front,
    /// `Images/UI/Bestiary/Slot_Selection` (the glow, appended on hover).
    Selection,
}

/// The layer order of a button. Not hovered: the overlay sits under the front. Hovered (`MouseOver`): the front and the glow
/// are moved to the end, so the overlay is gone and the glow is last. The pretty variant has no overlay and no hover.
pub fn button_layers(pretty: bool, hovered: bool, has_background: bool, has_number: bool) -> Vec<Layer> {
    let mut out = vec![Layer::Back];
    if pretty && has_background {
        out.push(Layer::Background);
    }
    out.push(Layer::Icon);
    if has_number {
        out.push(Layer::Number);
    }
    if pretty {
        out.push(Layer::Front);
    } else if hovered {
        out.push(Layer::Front);
        out.push(Layer::Selection);
    } else {
        out.push(Layer::Overlay);
        out.push(Layer::Front);
    }
    out
}

/// What `UIBestiaryEntryIcon.DrawSelf` draws: the icon over its rectangle, or the locked texture at the centre at alpha 0.15.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconDraw {
    Unlocked { rect: Rect, portrait: bool, hovered: bool },
    Locked { center: [f32; 2], alpha: f32 },
}

/// The record of one button: its rectangle, its layers in order, its icon, its number and its hover text (when hovered).
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonDraw {
    pub rect: Rect,
    pub layers: Vec<Layer>,
    pub icon: IconDraw,
    /// The display number and its top-left position (`Left` and `Top` 10 pixels).
    pub number: Option<(String, [f32; 2])>,
    pub hover_text: Option<String>,
}

/// What a button of the grid is made of: the box of its picture, and what changes under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxNodes {
    pub icon: NodeId,
    pub overlay: NodeId,
    pub glow: NodeId,
}

fn centred(tree: &mut ElementTree, assets: &Assets, name: &str) -> NodeId {
    let id = widgets::new_image(tree, assets, name);
    let e = tree.get_mut(id);
    (e.h_align, e.v_align, e.ignores_mouse) = (0.5, 0.5, true);
    id
}

/// The box of a picture, or the lock (`UIBestiaryEntryIcon`), in a frame that cuts it off.
fn icon(tree: &mut ElementTree, assets: &Assets, parent: NodeId, unlocked: bool) -> NodeId {
    let id = tree.new_element("BestiaryEntryIcon", KIND_ELEMENT);
    let e = tree.get_mut(id);
    (e.width, e.height, e.ignores_mouse) = (SD::from_percent(1.0), SD::from_percent(1.0), true);
    e.widget = widgets::Widget::Pictures(Vec::new());
    tree.set_padding(id, 0.0);
    tree.append(parent, id);
    if !unlocked {
        let lock = centred(tree, assets, "Images/UI/Bestiary/Icon_Locked");
        if let widgets::Widget::Image(i) = &mut tree.get_mut(lock).widget {
            i.color = [(255.0 * LOCKED_ALPHA) as u8; 4];
        }
        tree.append(id, lock);
    }
    id
}

fn frame(tree: &mut ElementTree, parent: NodeId) -> NodeId {
    let id = tree.new_element("BestiaryEntryFrame", KIND_ELEMENT);
    let e = tree.get_mut(id);
    (e.width, e.height) = (SD::new(-4.0, 1.0), SD::new(-4.0, 1.0));
    (e.h_align, e.v_align, e.ignores_mouse, e.overflow_hidden) = (0.5, 0.5, true, true);
    tree.set_padding(id, 0.0);
    tree.append(parent, id);
    id
}

/// `new UIBestiaryEntryButton(entry, isAPrettyPortrait: false)`: its parts, in the order they are drawn.
pub fn furnish(tree: &mut ElementTree, assets: &Assets, button: NodeId, entry: &EntryIn) -> BoxNodes {
    let holder = frame(tree, button);
    let back = centred(tree, assets, "Images/UI/Bestiary/Slot_Back");
    tree.append(holder, back);
    let icon = icon(tree, assets, holder, entry.unlocked_icon);
    if let Some(n) = entry.display_index {
        let number = crate::text::new_ui_text(tree, assets, &n.to_string(), NUMBER_SCALE, false);
        let e = tree.get_mut(number);
        (e.left, e.top, e.ignores_mouse) = (SD::from_pixels(NUMBER_OFFSET), SD::from_pixels(NUMBER_OFFSET), true);
        tree.append(button, number);
    }
    let [overlay, front, glow] = ["Overlay", "Front", "Selection"].map(|n| centred(tree, assets, &format!("Images/UI/Bestiary/Slot_{n}")));
    [overlay, front, glow].iter().for_each(|&id| tree.append(button, id));
    BoxNodes { icon, overlay, glow }
}

/// `UIBestiaryNPCEntryPortrait`: 193 by 112, with its frame in front. Left: the background of the NPC's home and the stars.
pub fn portrait(tree: &mut ElementTree, assets: &Assets, parent: NodeId, unlocked: bool) -> NodeId {
    let id = tree.new_element("BestiaryNPCEntryPortrait", KIND_ELEMENT);
    let e = tree.get_mut(id);
    (e.width, e.height, e.left) = (SD::from_pixels(193.0), SD::from_pixels(112.0), SD::from_pixels(4.0));
    tree.set_padding(id, 0.0);
    tree.append(parent, id);
    let holder = frame(tree, id);
    let icon = icon(tree, assets, holder, unlocked);
    let front = centred(tree, assets, "Images/UI/Bestiary/Portrait_Front");
    tree.append(id, front);
    icon
}

/// The record of a button (the entry's `EntryIn`, the button's laid-out rectangle, the grid's hover state).
pub fn button_draw(tree: &ElementTree, button: NodeId, entry: &EntryIn, hovered: bool) -> ButtonDraw {
    let d: CalculatedStyle = tree.dimensions(button);
    let rect = d.to_rectangle();
    let icon_style = CalculatedStyle::new(d.x + CONTAINER_INSET, d.y + CONTAINER_INSET, d.width - 2.0 * CONTAINER_INSET, d.height - 2.0 * CONTAINER_INSET);
    let icon_rect = icon_style.to_rectangle();
    let icon = if entry.unlocked_icon {
        IconDraw::Unlocked { rect: icon_rect, portrait: false, hovered }
    } else {
        IconDraw::Locked { center: [icon_style.x + icon_style.width / 2.0, icon_style.y + icon_style.height / 2.0], alpha: LOCKED_ALPHA }
    };
    let number = entry
        .display_index
        .map(|n| (n.to_string(), [d.x + NUMBER_OFFSET, d.y + NUMBER_OFFSET]));
    ButtonDraw {
        rect,
        layers: button_layers(false, hovered, entry.has_background, number.is_some()),
        icon,
        number: number.clone(),
        hover_text: if hovered { Some(entry.hover_text.clone()) } else { None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(i: i32) -> EntryIn {
        EntryIn {
            npc: None,
            unlock: UnlockState::CanShowStats,
            unlocked_icon: i % 3 != 0,
            display_index: if i % 2 == 0 { Some(i) } else { None },
            hover_text: format!("e{i}"),
            has_background: false,
        }
    }

    fn grid_tree(width: f32, height: f32) -> (ElementTree, NodeId) {
        let mut tree = ElementTree::new([width, height], 1.0);
        let root = tree.new_state("Root");
        let grid = new_grid(&mut tree, root);
        tree.recalculate(root);
        (tree, grid)
    }

    #[test]
    fn cell_counts_follow_the_grid_size() {
        assert_eq!(entries_to_show(1000, 700), (13, 9, 117));
        assert_eq!(entries_to_show(71, 71), (0, 0, 0));
        assert_eq!(entries_to_show(400, 300), (5, 4, 20));
    }

    #[test]
    fn range_is_clamped_and_the_text_matches() {
        let mut s = GridState::new(250);
        assert_eq!(s.range_text(117), "1-117 (250)");
        s.offset_by_pages(1, 117);
        assert_eq!(s.range_text(117), "118-234 (250)");
        s.offset_by_pages(5, 117);
        assert_eq!(s.at_entry, 133);
        assert_eq!(s.range_text(117), "134-250 (250)");
        s.offset(-1000, 117);
        assert_eq!(s.at_entry, 0);
    }

    #[test]
    fn empty_list_has_the_zero_range() {
        let s = GridState::new(0);
        assert_eq!(s.range_text(20), "0-0 (0)");
        assert_eq!(s.visible(20), 0..0);
    }

    #[test]
    fn a_short_list_fills_from_the_top_left() {
        let (mut tree, grid) = grid_tree(400.0, 300.0);
        let entries: Vec<EntryIn> = (0..7).map(entry).collect();
        let mut s = GridState::new(entries.len());
        let buttons = fill_grid(&mut tree, grid, &entries, &mut s);
        tree.recalculate(grid);
        assert_eq!(buttons.len(), 7);
        let idx: Vec<usize> = buttons.iter().map(|b| b.1).collect();
        assert_eq!(idx, (0..7).collect::<Vec<usize>>());
        // Row 0 holds entries 0-4, row 1 holds 5-6: the first centre is at (k + 0.5) * 72 for a 400 wide grid of 5 cells.
        let d0 = tree.dimensions(buttons[0].0);
        assert!((d0.x + d0.width / 2.0 - 40.0).abs() < 1e-3);
        let d5 = tree.dimensions(buttons[5].0);
        assert!((d5.x + d5.width / 2.0 - 40.0).abs() < 1e-3);
        assert!((d5.y + d5.height / 2.0 - (37.5 + 75.0)).abs() < 1e-3);
    }

    #[test]
    fn full_window_fills_all_cells_and_the_page_moves() {
        let (mut tree, grid) = grid_tree(400.0, 300.0);
        let entries: Vec<EntryIn> = (0..45).map(entry).collect();
        let mut s = GridState::new(entries.len());
        let first = fill_grid(&mut tree, grid, &entries, &mut s);
        assert_eq!(first.len(), 20);
        s.offset_by_pages(1, 20);
        let second = fill_grid(&mut tree, grid, &entries, &mut s);
        assert_eq!(second.first().unwrap().1, 20);
        assert_eq!(second.last().unwrap().1, 39);
        // The last page is clamped to the last 20 entries.
        s.offset_by_pages(5, 20);
        let last = fill_grid(&mut tree, grid, &entries, &mut s);
        assert_eq!(last.first().unwrap().1, 25);
        assert_eq!(last.len(), 20);
    }

    #[test]
    fn hover_sound_fires_on_entering_a_button() {
        let mut s = GridState::new(3);
        assert_eq!(s.set_hover(Some(0)), Some(HOVER_SOUND));
        assert_eq!(s.set_hover(Some(0)), None);
        assert_eq!(s.set_hover(None), None);
        assert_eq!(s.set_hover(Some(2)), Some(HOVER_SOUND));
    }

    #[test]
    fn layers_follow_the_mouse_over_order() {
        assert_eq!(button_layers(false, false, false, false), vec![Layer::Back, Layer::Icon, Layer::Overlay, Layer::Front]);
        assert_eq!(button_layers(false, true, false, true), vec![Layer::Back, Layer::Icon, Layer::Number, Layer::Front, Layer::Selection]);
        assert_eq!(button_layers(true, false, true, true), vec![Layer::Back, Layer::Background, Layer::Icon, Layer::Number, Layer::Front]);
    }

    #[test]
    fn button_record_has_icon_inset_number_and_locked_icon() {
        let (mut tree, grid) = grid_tree(400.0, 300.0);
        let entries = vec![entry(0), entry(1)];
        let mut s = GridState::new(2);
        let buttons = fill_grid(&mut tree, grid, &entries, &mut s);
        tree.recalculate(grid);
        // Entry 0: display index 0 (even), icon unlocked (0 % 3 == 0 means locked).
        let d0 = button_draw(&tree, buttons[0].0, &entries[0], true);
        assert_eq!(d0.rect.width, 72);
        let b0 = tree.dimensions(buttons[0].0);
        assert_eq!(d0.number, Some(("0".to_string(), [b0.x + 10.0, b0.y + 10.0])));
        assert!(matches!(d0.icon, IconDraw::Locked { alpha, .. } if alpha == LOCKED_ALPHA));
        assert_eq!(d0.hover_text.as_deref(), Some("e0"));
        // Entry 1: no number, icon unlocked, not hovered.
        let d1 = button_draw(&tree, buttons[1].0, &entries[1], false);
        assert_eq!(d1.number, None);
        match d1.icon {
            IconDraw::Unlocked { rect, hovered, .. } => {
                assert_eq!(rect.width, 68);
                assert!(!hovered);
            }
            _ => panic!("entry 1 should be unlocked"),
        }
        assert_eq!(d1.hover_text, None);
    }
}
