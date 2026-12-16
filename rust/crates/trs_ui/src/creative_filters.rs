//! The creative infinite-items filter tabs (plan 70, 8g8d): `GameContent/UI/Elements/UICreativeItemsInfiniteFilteringOptions.cs`
//! (136). One framed tab per available filter, a row of them at the top of the infinite items window.
//!
//! Layout: the row is `40 * count` wide and 40 high, `Top` 4, padding 0. Each tab is a `UIImageFramed` of the theme's texture
//! (`Images/UI/Creative/Infinite_Tabs_B`, or `_2` for cyan) cut as `Frame(2, 4).OffsetSize(-2, -2)`: its size is the texture's
//! cell minus 2 in each direction, at `Left = 40 * i`. The filter's icon is a child at `Left` 6, `HAlign` 0, ignoring the mouse.
//!
//! The filter set is the client-kept `EntryFilterer` state of the window ([`FilterSet`]: the available filters and the active
//! filters in their order). The filter's own icon and display key come from the caller (`ItemFilters.cs` is 8g8e).
//!
//! Behaviour (vanilla's, kept): a click on an inactive filter first clears the active filters, then toggles the clicked one; a
//! click on an active one removes it (the set may become empty). Each click fires `OnClickingOption`. The tab's frame is
//! `(active ? 1 : 0, active * 2 + hovered)` and its icon is white when active, white at half opacity when not.
//!
//! Out events ([`FilterOut`]): `Sound(12)` on a tab's mouse over (`button_OnMouseOver`), `MouseText` with the filter's display key
//! while hovered (`ShowButtonName`, `MouseTextNoOverride`), `OptionClicked` (the `OnClickingOption` event, whose subscriber is the
//! window, 8g8b). Gaps: the gamepad snap points (decision 127); the icon's size comes from the caller.

use crate::bestiary_options::{scale_color, Rgba};
use crate::draw::Assets;
use crate::style::{Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};

/// `UICreativeItemsInfiniteFilteringOptions.barFramesX` and `barFramesY`: the tab texture is 2 by 4 cells.
pub const FRAMES_X: i32 = 2;
pub const FRAMES_Y: i32 = 4;
/// `new UICreativeItemsInfiniteFilteringOptions` `num` (the tab step, 40).
pub const TAB_STEP: f32 = 40.0;
/// `Images/UI/Creative/Infinite_Tabs_B` (blue, the default) and `Infinite_Tabs_B_2` (cyan).
pub const TABS_BLUE: &str = "Images/UI/Creative/Infinite_Tabs_B";
pub const TABS_CYAN: &str = "Images/UI/Creative/Infinite_Tabs_B_2";
/// `SoundEngine.PlaySound(12)`: the tab's hover sound.
pub const SOUND_UI_HOVER: u32 = 12;

/// The colour theme (`ColorTheme`): blue by default, cyan for the research window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTheme {
    Blue,
    Cyan,
}

/// One available filter: its display-name key (`GetDisplayNameKey`), its icon texture and the icon's size (from `GetImage`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterInput {
    pub display_key: String,
    pub icon: String,
    pub icon_size: [i32; 2],
}

/// The filter set of the window: the available filters and the active ones in their list order (`EntryFilterer.ActiveFilters`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterSet {
    pub available: Vec<FilterInput>,
    /// Indices into `available`, in the order they were activated.
    pub active: Vec<usize>,
}

impl FilterSet {
    /// `EntryFilterer.IsFilterActive(i)`: false out of range.
    pub fn is_active(&self, index: usize) -> bool {
        index < self.available.len() && self.active.contains(&index)
    }

    /// `singleFilterButtonClick` on `index`: clear the active set when the clicked filter is not active, then toggle it
    /// (`EntryFilterer.ToggleFilter`). Returns the `OnClickingOption` event.
    pub fn click(&mut self, index: usize) -> Vec<FilterOut> {
        if index >= self.available.len() {
            return Vec::new();
        }
        if !self.active.contains(&index) {
            self.active.clear();
        }
        if let Some(p) = self.active.iter().position(|&a| a == index) {
            self.active.remove(p);
        } else {
            self.active.push(index);
        }
        vec![FilterOut::OptionClicked]
    }
}

/// The out events of the filter tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilterOut {
    Sound(u32),
    MouseText { key: String },
    OptionClicked,
}

/// The texture name of a theme.
pub fn theme_texture(theme: FilterTheme) -> &'static str {
    match theme {
        FilterTheme::Blue => TABS_BLUE,
        FilterTheme::Cyan => TABS_CYAN,
    }
}

/// `Texture2D.Frame(2, 4).OffsetSize(dx, dy)` at cell `(x, y)`: the cell's size (integer division) plus the offset.
pub fn tab_frame(tex: [u32; 2], x: i32, y: i32, offset: [i32; 2]) -> Rect {
    let w = tex[0] as i32 / FRAMES_X;
    let h = tex[1] as i32 / FRAMES_Y;
    Rect { x: w * x, y: h * y, width: w + offset[0], height: h + offset[1] }
}

/// The frame and icon colour of a tab: `SetFrame(2, 4, frameX, frameY, -2, -2)` with `frameX = active`, `frameY = active * 2 +
/// hovered`, and the icon colour white or white times 0.5 (`Color.White * 0.5f`, alpha included).
pub fn tab_visual(tex: [u32; 2], active: bool, hovered: bool) -> (Rect, Rgba) {
    let frame_x = active as i32;
    let frame_y = (active as i32) * 2 + hovered as i32;
    let icon = if active { [255, 255, 255, 255] } else { scale_color([255, 255, 255, 255], 0.5) };
    (tab_frame(tex, frame_x, frame_y, [-2, -2]), icon)
}

/// The element ids of the tab row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterNodes {
    pub root: NodeId,
    pub tabs: Vec<NodeId>,
    pub icons: Vec<NodeId>,
}

/// The constructor: the row (`40 * count` wide, 40 high, `Top` 4, padding 0), and one tab per available filter with its icon child.
/// The tab's size is the theme texture's cell minus 2 in each direction (`UIImageFramed` takes the frame's size).
pub fn build(tree: &mut ElementTree, assets: &Assets, parent: NodeId, set: &FilterSet, theme: FilterTheme) -> FilterNodes {
    let tex = assets.get(theme_texture(theme)).size;
    let count = set.available.len();
    let root = tree.new_element("UICreativeItemsInfiniteFilteringOptions", KIND_ELEMENT);
    {
        let e = tree.get_mut(root);
        e.height = SD::from_pixels(TAB_STEP);
        e.width = SD::from_pixels(TAB_STEP * count as f32);
        e.top = SD::from_pixels(4.0);
    }
    tree.set_padding(root, 0.0);
    tree.append(parent, root);
    let mut tabs = Vec::new();
    let mut icons = Vec::new();
    for (i, f) in set.available.iter().enumerate() {
        let frame = tab_frame(tex, 0, 0, [-2, -2]);
        let tab = tree.new_element("UIImageFramed", KIND_ELEMENT);
        {
            let e = tree.get_mut(tab);
            e.width = SD::from_pixels(frame.width as f32);
            e.height = SD::from_pixels(frame.height as f32);
            e.left = SD::from_pixels(TAB_STEP * i as f32);
        }
        tree.set_padding(tab, 0.0);
        tree.append(root, tab);
        let icon = tree.new_element("UIElement", KIND_ELEMENT);
        {
            let e = tree.get_mut(icon);
            e.width = SD::from_pixels(f.icon_size[0] as f32);
            e.height = SD::from_pixels(f.icon_size[1] as f32);
            e.left = SD::from_pixels(6.0);
            e.h_align = 0.0;
            e.ignores_mouse = true;
        }
        tree.append(tab, icon);
        tabs.push(tab);
        icons.push(icon);
    }
    FilterNodes { root, tabs, icons }
}

/// `button_OnMouseOver`: the hover sound on entering a tab.
pub fn mouse_over() -> Vec<FilterOut> {
    vec![FilterOut::Sound(SOUND_UI_HOVER)]
}

/// The per-frame update of a tab (`AddOnHover`'s two `OnUpdate` handlers): the name while hovered, and the visuals. Returns the
/// frame rectangle and the icon colour the tab draws with, plus the events.
pub fn update_tab(set: &FilterSet, index: usize, tex: [u32; 2], hovered: bool) -> (Rect, Rgba, Vec<FilterOut>) {
    let mut outs = Vec::new();
    if hovered {
        outs.push(FilterOut::MouseText { key: set.available[index].display_key.clone() });
    }
    let (frame, icon) = tab_visual(tex, set.is_active(index), hovered);
    (frame, icon, outs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(n: usize) -> FilterSet {
        FilterSet {
            available: (0..n).map(|i| FilterInput { display_key: format!("Filter{i}"), icon: format!("I{i}"), icon_size: [16, 16] }).collect(),
            active: Vec::new(),
        }
    }

    #[test]
    fn a_click_on_an_inactive_filter_replaces_the_active_set() {
        let mut s = set(4);
        assert_eq!(s.click(1), vec![FilterOut::OptionClicked]);
        assert_eq!(s.active, vec![1]);
        s.click(3);
        assert_eq!(s.active, vec![3]);
        s.click(0);
        assert_eq!(s.active, vec![0]);
        // 3 is not active: the set is cleared and 3 is added (not a second entry).
        s.click(3);
        assert_eq!(s.active, vec![3]);
    }

    #[test]
    fn a_click_on_an_active_filter_removes_only_it() {
        let mut s = set(3);
        s.active = vec![0, 2];
        s.click(2);
        assert_eq!(s.active, vec![0]);
        s.click(0);
        assert!(s.active.is_empty());
        assert!(!s.is_active(7));
    }

    #[test]
    fn a_tab_frame_is_the_theme_cell_minus_two() {
        // A 2 by 4 sheet of 64 by 160: cells 32 by 40. The frame is (x, y) times the cell, sized minus 2.
        assert_eq!(tab_frame([64, 160], 0, 0, [-2, -2]), Rect { x: 0, y: 0, width: 30, height: 38 });
        assert_eq!(tab_frame([64, 160], 1, 2, [-2, -2]), Rect { x: 32, y: 80, width: 30, height: 38 });
    }

    #[test]
    fn the_visual_follows_active_and_hover_with_the_half_white_icon_when_idle() {
        let tex = [64, 160];
        assert_eq!(tab_visual(tex, false, false), (Rect { x: 0, y: 0, width: 30, height: 38 }, [127, 127, 127, 127]));
        assert_eq!(tab_visual(tex, false, true), (Rect { x: 0, y: 40, width: 30, height: 38 }, [127, 127, 127, 127]));
        assert_eq!(tab_visual(tex, true, false), (Rect { x: 32, y: 80, width: 30, height: 38 }, [255, 255, 255, 255]));
        assert_eq!(tab_visual(tex, true, true), (Rect { x: 32, y: 120, width: 30, height: 38 }, [255, 255, 255, 255]));
    }

    #[test]
    fn the_row_is_forty_per_filter_and_each_tab_sits_at_forty_times_its_index() {
        let mut tree = ElementTree::new([1920.0, 1080.0], 1.0);
        let root = tree.new_element("root", KIND_ELEMENT);
        tree.get_mut(root).width = SD::from_pixels(600.0);
        tree.get_mut(root).height = SD::from_pixels(600.0);
        let mut assets = Assets::new();
        assets.add(TABS_BLUE, 64, 160);
        let s = set(5);
        let nodes = build(&mut tree, &assets, root, &s, FilterTheme::Blue);
        tree.recalculate(root);
        assert_eq!(tree.dimensions(nodes.root).width as i32, 200);
        assert_eq!(tree.dimensions(nodes.root).height as i32, 40);
        let lefts: Vec<f32> = nodes.tabs.iter().map(|&t| tree.dimensions(t).x - tree.dimensions(nodes.root).x).collect();
        assert_eq!(lefts, vec![0.0, 40.0, 80.0, 120.0, 160.0]);
        assert_eq!(tree.dimensions(nodes.tabs[0]).width as i32, 30);
    }

    #[test]
    fn hovering_a_named_tab_shows_its_key_and_plays_the_hover_sound() {
        let s = set(2);
        let (_, _, outs) = update_tab(&s, 1, [64, 160], true);
        assert_eq!(outs, vec![FilterOut::MouseText { key: "Filter1".into() }]);
        assert!(update_tab(&s, 1, [64, 160], false).2.is_empty());
        assert_eq!(mouse_over(), vec![FilterOut::Sound(12)]);
    }
}
