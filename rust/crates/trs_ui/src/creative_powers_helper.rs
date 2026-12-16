//! The creative powers' element helpers (plan 70, 8g8d): `GameContent/Creative/CreativePowersHelper.cs` (217, the parts the
//! powers menu uses), `UI/Elements/PowerStripUIElement.cs` (44), `UICreativePowerButton.cs` (7, an empty `UIElement`: a power button
//! is a `GroupOptionButton` element with its icon child, not a class of its own).
//!
//! The power classes (`CreativePowers.cs`, 1,762 lines) are NOT here: their `ProvidePowerButtons`, `GetOptionButton` and
//! `ProvideSlider` decide which buttons and sliders a power adds, their icon, their option texture and what a click sends. The
//! menu takes those as caller input ([`PowerButtonInput`], [`SubcategoryInput`]); this module builds the elements from them.
//!
//! Caller inputs (none is read from the game): the power's unlock state (`GetIsUnlocked`), its permission (`IsAvailableForPlayer`,
//! from `CurrentPermissionLevel` and the host flags), its icon location on `Images/UI/Creative/Infinite_Powers` (a 21 by 1 sheet,
//! the `CreativePowerIconLocations` points), its current value and the value a click sends.
//!
//! Out events: the click of a power button is `SetPower { power_id, value }` (decision 129), emitted by the menu; this module
//! only carries the value. Gamepad snap points (`SetSnapPoint`) are dropped (decision 127: step 9).

use crate::bestiary_options::{scale_color, Rgba};
use crate::draw::Assets;
use crate::group_option::{GroupOptionButton, SelectionColors, INVENTORY_DEFAULT};
use crate::style::{Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};

/// `Images/UI/Creative/Infinite_Powers`: the power icons, 21 columns and 1 row.
pub const ICON_SHEET: &str = "Images/UI/Creative/Infinite_Powers";
/// `CreativePowersHelper.TextureIconColumns` and `TextureIconRows`.
pub const ICON_COLUMNS: i32 = 21;
pub const ICON_ROWS: i32 = 1;
/// `CreativePowersHelper.CommonSelectedColor` (`new Color(152, 175, 235)`).
pub const COMMON_SELECTED: Rgba = [152, 175, 235, 255];
/// `Main.OurFavoriteColor` (`new Color(255, 231, 69)`): the picked colour of a toggle button.
pub const OUR_FAVORITE: Rgba = [255, 231, 69, 255];
/// `Color.DimGray`, `Color.Crimson`, `Color.Red`, `Color.White` (XNA named colours).
pub const DIM_GRAY: Rgba = [105, 105, 105, 255];
pub const CRIMSON: Rgba = [220, 20, 60, 255];
pub const RED: Rgba = [255, 0, 0, 255];
pub const WHITE: Rgba = [255, 255, 255, 255];
/// `new Color(60, 60, 60)`: the colour of a power the player may not change.
pub const NO_PERMISSION: Rgba = [60, 60, 60, 255];
/// The power button's size (`PreferredButtonWidth`, `PreferredButtonHeight` in `UICreativePowersMenu`).
pub const BUTTON_SIZE: f32 = 40.0;
/// `PowerStripUIElement`: the gap (`num`) and the button step (`num3 + num`, the 40 pixel button and the gap).
pub const STRIP_GAP: f32 = 4.0;
pub const STRIP_STEP: f32 = 44.0;
/// `PowerStripUIElement`: the strip's inner panel is 40 wide with the gap on each side.
pub const STRIP_WIDTH: f32 = 48.0;

/// The value of a power as the menu sends it (`SetPower`): a flag (toggles, godmode), an integer (an option or a count) or a
/// float (a slider, `0..1`). The power decides how it reads them; the menu only carries them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PowerValue {
    Flag(bool),
    Int(i32),
    Float(f32),
}

/// How a power's own button behaves: a toggle shows its current value as selected; a simple button never shows as selected
/// (`CreateSimpleButton`: option true, current false).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerButtonKind {
    Toggle,
    Simple,
}

/// The unlock state of a power for its buttons (`UpdateUnlockStateByPowerInternal`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnlockState {
    /// `GetIsUnlocked()`.
    pub unlocked: bool,
    /// `IsAvailableForPlayer(power, Main.myPlayer)`.
    pub permission_ok: bool,
}

/// `UpdateUnlockStateByPowerInternal`: the border colour and the selection colours of a button for its power's state.
/// `colour_when_selected` is [`COMMON_SELECTED`] for the menu's buttons.
pub fn unlock_style(state: UnlockState, colour_when_selected: Rgba) -> (Rgba, SelectionColors) {
    if !state.permission_ok {
        // `flag` true: DimGray border, grey colours at 0.7 both ways.
        (DIM_GRAY, SelectionColors { picked: NO_PERMISSION, unpicked: NO_PERMISSION, opacity_picked: 0.7, opacity_unpicked: 0.7 })
    } else if state.unlocked {
        (WHITE, SelectionColors { picked: colour_when_selected, unpicked: INVENTORY_DEFAULT, opacity_picked: 1.0, opacity_unpicked: 0.7 })
    } else {
        (WHITE, SelectionColors { picked: CRIMSON, unpicked: RED, opacity_picked: 0.7, opacity_unpicked: 0.7 })
    }
}

/// `UpdateUnlockStateByPower`'s per-frame body on a button: the border and the selection colours.
pub fn apply_unlock<T: PartialEq + Clone>(button: &mut GroupOptionButton<T>, state: UnlockState, colour_when_selected: Rgba) {
    let (border, colours) = unlock_style(state, colour_when_selected);
    button.set_border_color(border);
    button.set_colors_by_selection(colours);
}

/// `CreativePowersHelper.CreateCategoryButton`: the category button (`GroupOptionButton<T>` with the option and current option).
/// Its colours are the common selected colour and the inventory default.
pub fn category_button(option: i32, current: i32) -> GroupOptionButton<i32> {
    let mut b = GroupOptionButton::new(option, None, None, None);
    b.set_color(WHITE, 0.8);
    b.show_highlight_when_selected = false;
    b.set_current(current);
    b.set_colors_by_selection(SelectionColors { picked: COMMON_SELECTED, unpicked: INVENTORY_DEFAULT, opacity_picked: 1.0, opacity_unpicked: 0.7 });
    b
}

/// `CreativePowersHelper.CreateSimpleButton`: option `true` (as the option 1), current `false` (0): never selected.
pub fn simple_button() -> GroupOptionButton<i32> {
    let mut b = category_button(1, 0);
    b.set_colors_by_selection(SelectionColors { picked: COMMON_SELECTED, unpicked: INVENTORY_DEFAULT, opacity_picked: 1.0, opacity_unpicked: 0.7 });
    b
}

/// `CreativePowersHelper.CreateToggleButton`: option `true`, current `value`. The second colour call in vanilla wins: the picked
/// colour is [`OUR_FAVORITE`].
pub fn toggle_button(value: bool) -> GroupOptionButton<i32> {
    let mut b = category_button(1, if value { 1 } else { 0 });
    b.set_colors_by_selection(SelectionColors { picked: OUR_FAVORITE, unpicked: INVENTORY_DEFAULT, opacity_picked: 1.0, opacity_unpicked: 0.7 });
    b
}

/// The button's element: 40 by 40 (`Width`, `Height` from the request info).
pub fn button_node(tree: &mut ElementTree, name: &str) -> NodeId {
    let id = tree.new_element(name, KIND_ELEMENT);
    {
        let e = tree.get_mut(id);
        e.width = SD::from_pixels(BUTTON_SIZE);
        e.height = SD::from_pixels(BUTTON_SIZE);
    }
    id
}

/// `GetIconImage(point)`: the icon child of a button. Its frame is the sheet's cell (`Frame(21, 1, x, y)`), its margins are 4 and 4,
/// `VAlign` 0.5, `HAlign` 1, and it ignores the mouse. Returns the node and its source frame.
pub fn icon_node(tree: &mut ElementTree, assets: &Assets, point: [i32; 2]) -> (NodeId, Rect) {
    let frame = icon_frame(assets.get(ICON_SHEET).size, point);
    let id = tree.new_element("UIImageFramed", KIND_ELEMENT);
    {
        let e = tree.get_mut(id);
        e.width = SD::from_pixels(frame.width as f32);
        e.height = SD::from_pixels(frame.height as f32);
        e.margin = [4.0, 4.0, 0.0, 0.0];
        e.v_align = 0.5;
        e.h_align = 1.0;
        e.ignores_mouse = true;
    }
    tree.set_padding(id, 0.0);
    (id, frame)
}

/// `Texture2D.Frame(21, 1, x, y)`: the cell of the icon sheet (integer division, as XNA).
pub fn icon_frame(size: [u32; 2], point: [i32; 2]) -> Rect {
    let w = size[0] as i32 / ICON_COLUMNS;
    let h = size[1] as i32 / ICON_ROWS;
    Rect { x: w * point[0], y: h * point[1], width: w, height: h }
}

/// The sub-category slider's element (`CreateSlider` with `Left` set to `20 + depth * 60`, `CreateSubcategoryButton`): 12 wide, the
/// height is the parent's minus 10, `HAlign` 0, `VAlign` 0.5.
pub fn slider_node(tree: &mut ElementTree, depth: i32) -> NodeId {
    let id = tree.new_element("UIVerticalSlider", KIND_ELEMENT);
    {
        let e = tree.get_mut(id);
        e.width = SD::from_pixels(12.0);
        e.height = SD::new(-10.0, 1.0);
        e.left = SD::from_pixels((20 + depth * 60) as f32);
        e.h_align = 0.0;
        e.v_align = 0.5;
    }
    id
}

/// The two colours of a power strip's panel: `new Color(89, 116, 213, 255) * 0.9f` (border) and `new Color(73, 94, 171) * 0.9f`
/// (background).
pub fn strip_colours() -> (Rgba, Rgba) {
    (scale_color([89, 116, 213, 255], 0.9), scale_color([73, 94, 171, 255], 0.9))
}

/// The nodes of a power strip: the strip (`PowerStripUIElement`) and its inner panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripNodes {
    pub strip: NodeId,
    pub panel: NodeId,
}

/// `PowerStripUIElement(gamepadGroupName, buttons)`: the strip is `48 wide` and `40 * count + 4 * (1 + count)` high. Its panel has the
/// same size. Each button is `HAlign` 0.5 and `Top = 4 + 44 * i`, appended to the panel. The strip's padding is 0. The gamepad snap
/// points are not set (decision 127).
pub fn new_power_strip(tree: &mut ElementTree, buttons: &[NodeId]) -> StripNodes {
    let count = buttons.len() as f32;
    let height = BUTTON_SIZE * count + STRIP_GAP * (1.0 + count);
    let strip = tree.new_element("PowerStripUIElement", KIND_ELEMENT);
    {
        let e = tree.get_mut(strip);
        e.width = SD::from_pixels(STRIP_WIDTH);
        e.height = SD::from_pixels(height);
    }
    tree.set_padding(strip, 0.0);
    let panel = tree.new_element("UIPanel", KIND_ELEMENT);
    {
        let e = tree.get_mut(panel);
        e.width = SD::from_pixels(STRIP_WIDTH);
        e.height = SD::from_pixels(height);
    }
    tree.set_padding(panel, 0.0);
    tree.append(strip, panel);
    for (i, &b) in buttons.iter().enumerate() {
        {
            let e = tree.get_mut(b);
            e.h_align = 0.5;
            e.top = SD::from_pixels(STRIP_GAP + STRIP_STEP * i as f32);
        }
        tree.append(panel, b);
    }
    StripNodes { strip, panel }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::StyleDimension as SD;

    #[test]
    fn the_strip_panel_colours_are_truncated_at_0_9() {
        // 89 * 0.9 = 80.1, 116 * 0.9 = 104.4, 213 * 0.9 = 191.7; 73 * 0.9 = 65.7, 94 * 0.9 = 84.6, 171 * 0.9 = 153.9.
        assert_eq!(strip_colours(), ([80, 104, 191, 229], [65, 84, 153, 229]));
    }

    #[test]
    fn an_unlocked_power_takes_the_selected_colour_and_a_locked_one_the_crimson() {
        let (border, c) = unlock_style(UnlockState { unlocked: true, permission_ok: true }, COMMON_SELECTED);
        assert_eq!(border, WHITE);
        assert_eq!((c.picked, c.opacity_picked, c.unpicked), (COMMON_SELECTED, 1.0, INVENTORY_DEFAULT));
        let (border, c) = unlock_style(UnlockState { unlocked: false, permission_ok: true }, COMMON_SELECTED);
        assert_eq!(border, WHITE);
        assert_eq!((c.picked, c.unpicked, c.opacity_picked), (CRIMSON, RED, 0.7));
    }

    #[test]
    fn a_power_without_permission_is_dim_grey_whatever_its_unlock_state() {
        for unlocked in [true, false] {
            let (border, c) = unlock_style(UnlockState { unlocked, permission_ok: false }, COMMON_SELECTED);
            assert_eq!(border, DIM_GRAY);
            assert_eq!((c.picked, c.unpicked, c.opacity_picked, c.opacity_unpicked), (NO_PERMISSION, NO_PERMISSION, 0.7, 0.7));
        }
    }

    #[test]
    fn the_toggle_button_is_picked_in_favourite_colour_and_selected_by_its_value() {
        let on = toggle_button(true);
        assert!(on.is_selected());
        assert_eq!(on.style(), (OUR_FAVORITE, 1.0));
        let off = toggle_button(false);
        assert!(!off.is_selected());
        assert_eq!(off.style(), (INVENTORY_DEFAULT, 0.7));
        assert!(!simple_button().is_selected());
    }

    #[test]
    fn the_icon_cell_is_the_sheet_divided_by_21_columns() {
        // The sheet is 210 wide: each cell 10 wide; point (3, 0) starts at x 30.
        assert_eq!(icon_frame([210, 30], [3, 0]), Rect { x: 30, y: 0, width: 10, height: 30 });
    }

    #[test]
    fn a_strip_of_three_buttons_is_stacked_with_gaps_and_centred() {
        let mut tree = ElementTree::new([1920.0, 1080.0], 1.0);
        let buttons: Vec<NodeId> = (0..3).map(|_| button_node(&mut tree, "B")).collect();
        let strip = new_power_strip(&mut tree, &buttons);
        let root = tree.new_element("root", KIND_ELEMENT);
        tree.get_mut(root).width = SD::from_pixels(400.0);
        tree.get_mut(root).height = SD::from_pixels(400.0);
        tree.append(root, strip.strip);
        tree.recalculate(root);
        // 40 * 3 + 4 * 4 = 136 high, 48 wide.
        let d = tree.dimensions(strip.strip);
        assert_eq!((d.width as i32, d.height as i32), (48, 136));
        // Buttons at 4, 48, 92 inside the panel, centred (HAlign 0.5 in the 48 wide panel).
        let tops: Vec<f32> = buttons.iter().map(|&b| tree.dimensions(b).y - tree.dimensions(strip.panel).y).collect();
        assert_eq!(tops, vec![4.0, 48.0, 92.0]);
        assert_eq!(tree.dimensions(buttons[0]).x - tree.dimensions(strip.panel).x, 4.0);
    }
}
