//! The creative menu's gamepad points (plan 71, sub-step 9c7b, the 9c6 deferred rows): `UICreativePowersMenu.SetupGamepadPoints`
//! (`UICreativePowersMenu.cs` 494-604: the 7 sites, three `MakeLinkPointFromSnapPoint`, three `CreateUILinkStripVertical`,
//! one `CreateUILinkStripHorizontal`) and the snap names that `UICreativeInfiniteItemsDisplay` registers (4 sites:
//! `SetSearchSnapPoint` and `SetSearchCancelSnapPoint` (cs 176-177), `SetSnapPoint` for the sacrifice slot (cs 254) and
//! the confirm button (cs 282)). The registrations are the tree's (trs_ui, not built: decision 127); the names are here so
//! the two sides agree.
//!
//! The points 10000 on (the strips and the new points) and 15000 (the research button) belong to page 1005 (the creative
//! menu), which the navigator holds already. The confirm, search and search cancel points are made here from the caller's
//! snap points, ids from the running `currentID` in snap order.
//!
//! `GetOrderedPointsByCategoryName` is [`ordered_points_by_category`]. The strips are the `PowerStripUIElement` snaps
//! "strip 0", "strip 1", "strip 2" (`UICreativePowersMenu.cs` 87-91 and 116, 126).
//!
//! Vanilla quirks kept: `array[0]` (strip 0's first point) is read when the dynamic grid or the sacrifice confirm is linked,
//! and throws in C# when strip 0 is missing (`NullReferenceException`) or empty (`IndexOutOfRangeException`); the second
//! `LinkVerticalStrips` reads `array.Length` (strip 0), so it throws when strip 0 is missing and strips 1 and 2 are there.
//! The `LinkVerticalStrips` of strip 0 with strip 1 and of strip 1 with strip 2 read indices by the offset as in C#.
//!
//! Vanilla difference: none intended. The `ChangePoint` of `KeepCurrentPointInRangeAfterGridScroll` is returned, and the
//! search's `ChangePoint` (the last statement of the method) replaces it when the hack is set, as the later call in C# wins.
//! Nothing between the two reads `CurrentPoint`, so applying the first one at the end is the same.

use crate::gamepad_helper::{
    create_point_grid, create_strip_horizontal, create_strip_vertical, keep_current_point_in_range_after_grid_scroll, link_vertical_strip_right_side_to_single,
    link_vertical_strips, make_link_point, ordered_points_by_category, pair_left_right, pair_up_down, pt, pt_mut, ElementPoint, Grid, PointCtx, PointStore,
};

/// The snap names of the powers menu's strips (`STRIP_MAIN`, `STRIP_DEPTH_1`, `STRIP_DEPTH_2`).
pub const STRIP_MAIN: &str = "strip 0";
pub const STRIP_DEPTH_1: &str = "strip 1";
pub const STRIP_DEPTH_2: &str = "strip 2";
/// The snap names the infinite items display registers (`SnapPointName_*`, `UICreativeInfiniteItemsDisplay.cs` 39-47).
pub const SNAP_SACRIFICE_SLOT: &str = "CreativeSacrificeSlot";
pub const SNAP_SACRIFICE_CONFIRM: &str = "CreativeSacrificeConfirm";
pub const SNAP_INFINITES_FILTER: &str = "CreativeInfinitesFilter";
pub const SNAP_INFINITES_SEARCH: &str = "CreativeInfinitesSearch";
pub const SNAP_INFINITES_SEARCH_CANCEL: &str = "CreativeInfinitesSearchCancel";
/// `UIDynamicItemCollection.SnapPointName_ItemSlot`: the item grid's cells.
pub const SNAP_DYNAMIC_ITEM_SLOT: &str = "DynamicItemCollectionSlot";
/// The research button's point (`UILinkPointNavigator.Points[15000]`, page 1005).
pub const RESEARCH_POINT: i32 = 15000;
/// The first id of the powers menu's own points (`int currentID = 10000`).
pub const FIRST_ID: i32 = 10000;

/// The screen's inputs for one `SetupGamepadPoints` call.
pub struct PowersMenuInput<'a> {
    /// `GetSnapPoints()` of the powers menu, in tree order.
    pub snap_points: &'a [ElementPoint],
    /// `_infiniteItemsWindow.GetItemsPerLine()`.
    pub items_per_line: usize,
    /// `IsShowingResearchMenu`: the research button joins strip 0 (cs 587-589).
    pub is_showing_research_menu: bool,
    /// `Main.CreativeMenu.GamepadMoveToSearchButtonHack`: set when the search was entered from the gamepad.
    pub search_move_hack: bool,
}

/// What the powers menu's setup changes outside the points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowersMenuOut {
    /// The `ChangePoint` target of the setup: the keep-in-range move of the grid, or the search move at the end when
    /// `search_move_hack` is set (the later one wins). `None` when no change.
    pub change_point: Option<i32>,
    /// `Main.CreativeMenu.GamepadMoveToSearchButtonHack = false`: the caller clears its flag when this is true.
    pub clear_search_move_hack: bool,
}

/// `SetupGamepadPoints` of `UICreativePowersMenu` (cs 494-604).
pub fn setup_powers_menu(store: &mut dyn PointStore, ctx: &PointCtx, input: &PowersMenuInput) -> PowersMenuOut {
    let snaps = input.snap_points;
    let mut current = FIRST_ID;

    // The three strips (cs 496-516): one vertical strip per name, in that order.
    let strip0 = ordered_points_by_category(snaps, STRIP_MAIN);
    let strip1 = ordered_points_by_category(snaps, STRIP_DEPTH_1);
    let strip2 = ordered_points_by_category(snaps, STRIP_DEPTH_2);
    let a0: Option<Vec<i32>> = if strip0.is_empty() { None } else { Some(create_strip_vertical(store, ctx, &mut current, &strip0)) };
    let a1: Option<Vec<i32>> = if strip1.is_empty() { None } else { Some(create_strip_vertical(store, ctx, &mut current, &strip1)) };
    let a2: Option<Vec<i32>> = if strip2.is_empty() { None } else { Some(create_strip_vertical(store, ctx, &mut current, &strip2)) };

    // Strip 0 with strip 1 (offset (len0 - len1) / 2), then strip 1 with strip 2 with the same offset from strip 0's length (cs 517-523).
    if let (Some(l), Some(r)) = (a0.as_deref(), a1.as_deref()) {
        link_vertical_strips(store, Some(l), Some(r), (l.len() as i32 - r.len() as i32) / 2);
    }
    if a1.is_some() && a2.is_some() {
        let len0 = a0.as_ref().expect("NullReferenceException: strip 0").len() as i32;
        let offset = (len0 - a1.as_ref().unwrap().len() as i32) / 2;
        link_vertical_strips(store, a1.as_deref(), a2.as_deref(), offset);
    }

    // The sacrifice confirm, the search and the search cancel take the next ids in snap order (each match uses one; the
    // last match of a name is kept) (cs 527-541).
    let mut confirm: Option<i32> = None;
    let mut search: Option<i32> = None;
    let mut cancel: Option<i32> = None;
    for s in snaps {
        match s.name.as_str() {
            SNAP_SACRIFICE_CONFIRM => {
                confirm = Some(make_link_point(store, ctx, current, s));
                current += 1;
            }
            SNAP_INFINITES_SEARCH => {
                search = Some(make_link_point(store, ctx, current, s));
                current += 1;
            }
            SNAP_INFINITES_SEARCH_CANCEL => {
                cancel = Some(make_link_point(store, ctx, current, s));
                current += 1;
            }
            _ => {}
        }
    }

    // `uILinkPoint = Points[15000]` (cs 544): read at once (absent is a KeyNotFoundException).
    pt(store, RESEARCH_POINT);

    // The filter strip (horizontal) above the search and the cancel (cs 545-556).
    let filter = ordered_points_by_category(snaps, SNAP_INFINITES_FILTER);
    let filter_ids: Option<Vec<i32>> = if filter.is_empty() { None } else { Some(create_strip_horizontal(store, ctx, &mut current, &filter)) };
    if let Some(f) = &filter_ids {
        if let Some(s) = search {
            pt_mut(store, s).up = f[0];
            for &j in f {
                pt_mut(store, j).down = s;
            }
        }
        if let Some(c) = cancel {
            pt_mut(store, c).up = f[0];
        }
    }
    pair_left_right(store, search, cancel);

    // The dynamic item grid (cs 564-575): its top is the search, its left is strip 0's first point.
    let slots = ordered_points_by_category(snaps, SNAP_DYNAMIC_ITEM_SLOT);
    let mut change_point: Option<i32> = None;
    let mut grid: Option<Grid> = None;
    if !slots.is_empty() {
        let left = first_of_strip0(&a0);
        let g = create_point_grid(store, ctx, &mut current, &slots, input.items_per_line, search, Some(left), None, None);
        if let Some(target) = keep_current_point_in_range_after_grid_scroll(store, ctx, &g) {
            change_point = Some(target);
        }
        link_vertical_strip_right_side_to_single(store, a0.as_deref(), g.get(0, 0));
        grid = Some(g);
    } else if let Some(s) = search {
        link_vertical_strip_right_side_to_single(store, a0.as_deref(), Some(s));
    }
    if let Some(g) = &grid {
        let first = g.get(0, 0);
        if let Some(s) = search {
            pair_up_down(store, Some(s), first);
        }
        if let Some(c) = cancel {
            pt_mut(store, c).down = first.expect("NullReferenceException: grid[0, 0]");
        }
    }

    // The research button joins strip 0 when the research menu is shown (cs 587-589).
    if input.is_showing_research_menu {
        link_vertical_strip_right_side_to_single(store, a0.as_deref(), Some(RESEARCH_POINT));
    }

    // The sacrifice confirm pairs Up with the research button, and its Left is strip 0's first point (cs 593-594).
    if let Some(c) = confirm {
        pair_up_down(store, Some(RESEARCH_POINT), Some(c));
        pt_mut(store, c).left = first_of_strip0(&a0);
    }

    // The gamepad search move (the flag is cleared by the caller, cs 596-598); it is the last ChangePoint of the method.
    if input.search_move_hack {
        if let Some(s) = search {
            change_point = Some(s);
        }
    }
    PowersMenuOut { change_point, clear_search_move_hack: input.search_move_hack }
}

/// `array[0].ID` of strip 0: a null strip is a NullReferenceException, an empty one an IndexOutOfRangeException.
fn first_of_strip0(a0: &Option<Vec<i32>>) -> i32 {
    *a0.as_ref().expect("NullReferenceException: strip 0").first().expect("IndexOutOfRangeException: strip 0[0]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad_helper::fixture::{ctx, snap, MapStore};
    use crate::gamepad_helper::{END_DOWN, END_LEFT, END_RIGHT, END_UP};

    /// The navigator's page-1005 points 10000..10100 and the research button 15000.
    fn store() -> MapStore {
        let mut s = MapStore::with_points(10000, 100, 1005);
        s.0.extend(MapStore::with_points(15000, 1, 1005).0);
        s
    }

    fn at(current: i32) -> PointCtx {
        PointCtx { current_point: current, ..ctx() }
    }

    fn links(s: &MapStore, id: i32) -> (i32, i32, i32, i32) {
        let p = &s.0[&id];
        (p.left, p.right, p.up, p.down)
    }

    fn input(snaps: &[ElementPoint]) -> PowersMenuInput<'_> {
        PowersMenuInput { snap_points: snaps, items_per_line: 2, is_showing_research_menu: false, search_move_hack: false }
    }

    /// Strip 0: three points (x 10, y 100/140/180). Strip 1: two (x 60). Strip 2: two (x 110). The confirm (400, 400),
    /// the search (300, 50) and the cancel (350, 50); a filter strip of two points (y 20); five dynamic slots in two
    /// per line (x 200/240, y 100/140/180).
    fn snaps() -> Vec<ElementPoint> {
        let mut v = Vec::new();
        for i in 0..3 {
            v.push(snap(STRIP_MAIN, i, 10.0, 100.0 + 40.0 * i as f32));
        }
        for i in 0..2 {
            v.push(snap(STRIP_DEPTH_1, i, 60.0, 100.0 + 40.0 * i as f32));
        }
        for i in 0..2 {
            v.push(snap(STRIP_DEPTH_2, i, 110.0, 100.0 + 40.0 * i as f32));
        }
        v.push(snap(SNAP_SACRIFICE_CONFIRM, 0, 400.0, 400.0));
        v.push(snap(SNAP_INFINITES_SEARCH, 0, 300.0, 50.0));
        v.push(snap(SNAP_INFINITES_SEARCH_CANCEL, 0, 350.0, 50.0));
        for i in 0..2 {
            v.push(snap(SNAP_INFINITES_FILTER, i, 300.0 + 30.0 * i as f32, 20.0));
        }
        for i in 0..5 {
            v.push(snap(SNAP_DYNAMIC_ITEM_SLOT, i, 200.0 + 40.0 * (i % 2) as f32, 100.0 + 40.0 * (i / 2) as f32));
        }
        v
    }

    #[test]
    fn strips_link_hand_derived() {
        // Ids: strip 0 = 10000-10002, strip 1 = 10003-10004, strip 2 = 10005-10006. Offsets are 0 ((3 - 2) / 2), so the
        // strips pair row by row. The grid's single (the dynamic grid's first cell 10012) then takes strip 0's Right
        // (cs 102-121: strip[0] pairs with the single, and each later point's Right is the single).
        let s_ = snaps();
        let mut s = store();
        let out = setup_powers_menu(&mut s, &at(10000), &input(&s_));
        assert_eq!(out.change_point, None);
        assert!(!out.clear_search_move_hack);
        assert_eq!(links(&s, 10000), (END_LEFT, 10012, END_UP, 10001));
        assert_eq!(links(&s, 10001), (END_LEFT, 10012, 10000, 10002));
        assert_eq!(links(&s, 10002), (END_LEFT, 10012, 10001, END_DOWN));
        assert_eq!(links(&s, 10003), (10000, 10005, END_UP, 10004));
        assert_eq!(links(&s, 10004), (10001, 10006, 10003, END_DOWN));
        assert_eq!(links(&s, 10005), (10003, END_RIGHT, END_UP, 10006));
        assert_eq!(links(&s, 10006), (10004, END_RIGHT, 10005, END_DOWN));
    }

    #[test]
    fn search_filter_and_confirm_link_hand_derived() {
        // Ids: confirm 10007, search 10008, cancel 10009 (snap order), filter 10010-10011, grid 10012-10016.
        let s_ = snaps();
        let mut s = store();
        setup_powers_menu(&mut s, &at(10000), &input(&s_));
        assert_eq!(s.0[&10007].position, (400.0, 400.0));
        assert_eq!(s.0[&10008].position, (300.0, 50.0));
        assert_eq!(s.0[&10009].position, (350.0, 50.0));
        // The search: Right the cancel, Up the filter's first point, Down the grid's first cell. The cancel: Left the search,
        // Up the filter's first point, Down the grid's first cell.
        assert_eq!(links(&s, 10008), (END_LEFT, 10009, 10010, 10012));
        assert_eq!(links(&s, 10009), (10008, END_RIGHT, 10010, 10012));
        // The filter strip: horizontal pairs, and each point's Down is the search.
        assert_eq!(links(&s, 10010), (END_LEFT, 10011, END_UP, 10008));
        assert_eq!(links(&s, 10011), (10010, END_RIGHT, END_UP, 10008));
        // The confirm: Left strip 0's first point, Up the research button (paired with it both ways).
        assert_eq!(links(&s, 10007), (10000, END_RIGHT, RESEARCH_POINT, END_DOWN));
        assert_eq!(links(&s, RESEARCH_POINT), (END_LEFT, END_RIGHT, END_UP, 10007));
    }

    #[test]
    fn dynamic_grid_links_hand_derived() {
        // Five slots in two per line: (0,0) 10012, (1,0) 10013, (0,1) 10014, (1,1) 10015, (0,2) 10016.
        let s_ = snaps();
        let mut s = store();
        setup_powers_menu(&mut s, &at(10000), &input(&s_));
        assert_eq!(links(&s, 10012), (10000, 10013, 10008, 10014));
        assert_eq!(links(&s, 10013), (10012, END_RIGHT, 10008, 10015));
        assert_eq!(links(&s, 10014), (10000, 10015, 10012, 10016));
        assert_eq!(links(&s, 10015), (10014, END_RIGHT, 10013, END_DOWN));
        assert_eq!(links(&s, 10016), (10000, END_RIGHT, 10014, END_DOWN));
    }

    #[test]
    fn the_grid_scroll_keeps_a_point_inside_the_grid_and_moves_nothing() {
        // The current point 10014 is a grid cell (0, 1): the scroll rule finds it in place (no change). Before the grid
        // (10000) the rule does nothing either.
        let s_ = snaps();
        let mut s = store();
        assert_eq!(setup_powers_menu(&mut s, &at(10014), &input(&s_)).change_point, None);
        let mut s = store();
        assert_eq!(setup_powers_menu(&mut s, &at(10000), &input(&s_)).change_point, None);
    }

    #[test]
    fn the_search_hack_moves_to_the_search_and_is_cleared() {
        let s_ = snaps();
        let mut s = store();
        let mut i = input(&s_);
        i.search_move_hack = true;
        let out = setup_powers_menu(&mut s, &at(10000), &i);
        assert_eq!(out.change_point, Some(10008));
        assert!(out.clear_search_move_hack);
    }

    #[test]
    fn the_research_button_takes_strip_zero_only_while_shown() {
        let s_ = snaps();
        let mut s = store();
        let mut i = input(&s_);
        i.is_showing_research_menu = true;
        setup_powers_menu(&mut s, &at(10000), &i);
        // Strip 0's Right ends as the research button (cs 587-589), replacing the grid's single.
        assert_eq!(links(&s, 10000).1, RESEARCH_POINT);
        assert_eq!(links(&s, 10002).1, RESEARCH_POINT);
        assert_eq!(links(&s, RESEARCH_POINT).0, 10000);
        let mut s = store();
        setup_powers_menu(&mut s, &at(10000), &input(&s_));
        assert_eq!(links(&s, 10002).1, 10012, "without the research menu the grid's single is strip 0's right");
    }

    #[test]
    #[should_panic(expected = "KeyNotFoundException")]
    fn the_research_point_must_exist_as_in_c_sharp() {
        let s_ = snaps();
        let mut s = MapStore::with_points(10000, 100, 1005);
        setup_powers_menu(&mut s, &at(10000), &input(&s_));
    }

    #[test]
    fn the_names_match_the_c_sharp_snap_names() {
        // UICreativeInfiniteItemsDisplay.cs 39-47 (the `SnapPointName_*` constants) and the registrations at 176-177, 254, 282.
        assert_eq!(SNAP_SACRIFICE_SLOT, "CreativeSacrificeSlot");
        assert_eq!(SNAP_SACRIFICE_CONFIRM, "CreativeSacrificeConfirm");
        assert_eq!(SNAP_INFINITES_FILTER, "CreativeInfinitesFilter");
        assert_eq!(SNAP_INFINITES_SEARCH, "CreativeInfinitesSearch");
        assert_eq!(SNAP_INFINITES_SEARCH_CANCEL, "CreativeInfinitesSearchCancel");
        assert_eq!(SNAP_DYNAMIC_ITEM_SLOT, "DynamicItemCollectionSlot");
        assert_eq!(STRIP_MAIN, "strip 0");
        assert_eq!(STRIP_DEPTH_1, "strip 1");
        assert_eq!(STRIP_DEPTH_2, "strip 2");
    }
}
