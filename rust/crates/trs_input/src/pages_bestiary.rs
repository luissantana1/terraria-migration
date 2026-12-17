//! The bestiary screen's gamepad points (`UIBestiaryTest.cs` 525-860, plan 71, sub-step 9c8a): `SetupGamepadPoints` (the
//! seven fixed points 3000-3006 and the grid points from 3007 for whichever grid is open), `MoveToVisuallyClosestPoint`, and
//! `TryMovingPages` (cs 856-859: the entry grid's page offset).
//!
//! The screen's own values are the caller's: the named snap points (`GetSnapPoints()`, the last one of a name wins as in
//! C#'s loop), the open grids with their `GetEntriesToShow` sizes (`trs_ui` `bestiary_grid::entries_to_show` for the entry
//! grid; the filter grid is `perRow` by `howManyRows`, the sort grid is 1 by the button count), and the navigator context.
//!
//! Vanilla quirks kept: a missing named snap point is a C# NullReferenceException (a panic here); an open filter grid with
//! one row reads `gridPoints[w, -1]` in C# (IndexOutOfRange, a panic here); a grid with a zero size reads `[0, 0]` (a panic).
//! The search button's point (3005) is what `GoBackFromVirtualKeyboard` returns to: the virtual keyboard is out of 1.0 (the
//! caller does not call it).
//!
//! Vanilla differences: none intended.

use crate::gamepad_helper::{closest_point_of_ids, ordered_points_by_category, pair_left_right, pair_up_down, pt, pt_mut, set_position, ElementPoint, PointCtx, PointStore};

/// `UILinkPointNavigator.Shortcuts.BackButtonCommand = 1` (`SetupGamepadPoints`, cs 527).
pub const BACK_BUTTON_COMMAND: i32 = 1;

/// The first point (`int num = 3000`).
pub const FIRST_POINT: i32 = 3000;

/// The point of the search button (`searchButtonLink`, the sixth `MakeLinkPointFromSnapPoint`).
pub const SEARCH_BUTTON_POINT: i32 = 3005;

/// The grids of the screen that are open (`Parent != null`), each with its `GetEntriesToShow` width and height. The C# chain
/// tests the filter grid first, then sorting, then the entry grid; only the first open one is set up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BestiaryGrids {
    /// `_filteringGrid`: `Some((maxEntriesWidth, maxEntriesHeight))` when it is open.
    pub filter: Option<(i32, i32)>,
    /// `_sortingGrid`: `Some((1, button count))` when it is open.
    pub sort: Option<(i32, i32)>,
    /// `_entryGrid`: `Some((width, height))` when it is open (the entry size is `trs_ui`'s `entries_to_show`).
    pub entry: Option<(i32, i32)>,
}

/// The screen's inputs: the snap points and the grids.
pub struct BestiaryLayoutIn<'a> {
    /// `GetSnapPoints()` of the screen, in the tree's order.
    pub snap_points: &'a [ElementPoint],
    pub grids: BestiaryGrids,
}

/// What `SetupGamepadPoints` changes outside the points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BestiaryLayoutOut {
    /// `Shortcuts.BackButtonCommand` (1).
    pub back_button_command: i32,
    /// The search button's point, `searchButtonLink.ID` (3005).
    pub search_button_link: i32,
    /// The first ID after the points made (`currentID` at the end).
    pub current_id: i32,
    /// `ChangePoint(target)` of `MoveToVisuallyClosestPoint`, when the current point is past the screen's points.
    pub change_point: Option<i32>,
}

/// A grid of link points (`UILinkPoint[,]`): `at(col, row)` gives the point ID or `None` (a null cell), and panics for an index
/// outside the array (the C# IndexOutOfRangeException). The indices are signed: C# can index with -1.
struct BGrid {
    w: isize,
    h: isize,
    cells: Vec<Option<i32>>,
}

impl BGrid {
    fn new(w: i32, h: i32) -> BGrid {
        assert!(w >= 0 && h >= 0, "NegativeArraySizeException");
        BGrid { w: w as isize, h: h as isize, cells: vec![None; (w * h) as usize] }
    }

    fn at(&self, col: isize, row: isize) -> Option<i32> {
        assert!(col >= 0 && col < self.w && row >= 0 && row < self.h, "IndexOutOfRangeException: [{col}, {row}]");
        self.cells[(row * self.w + col) as usize]
    }

    fn set(&mut self, col: isize, row: isize, id: i32) {
        assert!(col >= 0 && col < self.w && row >= 0 && row < self.h, "IndexOutOfRangeException: [{col}, {row}]");
        self.cells[(row * self.w + col) as usize] = Some(id);
    }
}

/// The last snap point of a name (the C# `switch` in a loop: a later one replaces an earlier one).
fn last_named<'a>(snaps: &'a [ElementPoint], name: &str) -> Option<&'a ElementPoint> {
    snaps.iter().rev().find(|p| p.name == name)
}

/// `MakeLinkPointFromSnapPoint(id, snap)` (cs 828-834): sets the position, unlinks the point, returns its ID. A missing snap
/// point is a C# NullReferenceException.
fn make_link_point(store: &mut dyn PointStore, ctx: &PointCtx, id: i32, snap: Option<&ElementPoint>) -> i32 {
    let snap = snap.expect("NullReferenceException: the bestiary's snap point is missing");
    set_position(store, ctx, id, snap.position);
    pt_mut(store, id).unlink();
    id
}

/// `SetupPointsForFilterGrid` / `SetupPointsForSortingGrid` / `SetupPointsForEntryGrid` (cs 680-820, the same shape): the
/// points of the category in ID order fill the grid row by row (`i % width`, `i / width`), each gets the next ID, then the
/// neighbours of the filled cells are paired (left-right, up-down).
fn setup_grid(store: &mut dyn PointStore, ctx: &PointCtx, current_id: &mut i32, snaps: &[ElementPoint], category: &str, w: i32, h: i32) -> BGrid {
    let ordered = ordered_points_by_category(snaps, category);
    let mut grid = BGrid::new(w, h);
    for (i, snap) in ordered.iter().enumerate() {
        let num = i as i32 % w;
        let num2 = i as i32 / w;
        let id = make_link_point(store, ctx, *current_id, Some(snap));
        *current_id += 1;
        grid.set(num as isize, num2 as isize, id);
    }
    for j in 0..grid.w {
        for k in 0..grid.h {
            let cur = grid.at(j, k);
            if j < grid.w - 1 {
                let next = grid.at(j + 1, k);
                if cur.is_some() && next.is_some() {
                    pair_left_right(store, cur, next);
                }
            }
            if k < grid.h - 1 {
                let below = grid.at(j, k + 1);
                if cur.is_some() && below.is_some() {
                    pair_up_down(store, cur, below);
                }
            }
        }
    }
    grid
}

/// `MoveToVisuallyClosestPoint(lostrefpoints)` for the points `3000..current_id` (cs 698-714 and the call at cs 851-853): the
/// closest to the mouse (the first wins a tie), when the gamepad UI is on and the current point is at or past `current_id`.
fn closest_after_setup(store: &dyn PointStore, ctx: &PointCtx, current_id: i32) -> Option<i32> {
    if !(ctx.using_gamepad_ui && ctx.current_point >= current_id) {
        return None;
    }
    let ids: Vec<i32> = (FIRST_POINT..current_id).collect();
    for &id in &ids {
        pt(store, id);
    }
    closest_point_of_ids(store, ctx, &ids)
}

/// `SetupGamepadPoints(spriteBatch)` (UIBestiaryTest.cs 525-860). Writes the points and the links, then the closest-point move.
pub fn setup_gamepad_points(store: &mut dyn PointStore, ctx: &PointCtx, input: &BestiaryLayoutIn) -> BestiaryLayoutOut {
    let snaps = input.snap_points;
    let snap_back = last_named(snaps, "BackPage");
    let snap_next = last_named(snaps, "NextPage");
    let snap_exit = last_named(snaps, "ExitButton");
    let snap_filter = last_named(snaps, "FilterButton");
    let snap_sort = last_named(snaps, "SortButton");
    let snap_search = last_named(snaps, "SearchButton");
    let snap_cancel = last_named(snaps, "SearchCancelButton");

    let mut current_id = FIRST_POINT;
    let p_back = make_link_point(store, ctx, current_id, snap_back);
    current_id += 1;
    let p_next = make_link_point(store, ctx, current_id, snap_next);
    current_id += 1;
    let p_exit = make_link_point(store, ctx, current_id, snap_exit);
    current_id += 1;
    let p_filter = make_link_point(store, ctx, current_id, snap_filter);
    current_id += 1;
    let p_sort = make_link_point(store, ctx, current_id, snap_sort);
    current_id += 1;
    let p_search = make_link_point(store, ctx, current_id, snap_search);
    current_id += 1;
    let p_cancel = make_link_point(store, ctx, current_id, snap_cancel);
    current_id += 1;
    debug_assert_eq!((p_back, p_next, p_exit, p_filter, p_sort, p_search, p_cancel), (3000, 3001, 3002, 3003, 3004, 3005, 3006));

    // The fixed row (cs 582-590).
    pair_left_right(store, Some(p_back), Some(p_next));
    pair_left_right(store, Some(p_next), Some(p_sort));
    pair_left_right(store, Some(p_sort), Some(p_filter));
    pair_left_right(store, Some(p_filter), Some(p_search));
    pair_left_right(store, Some(p_search), Some(p_cancel));
    pt_mut(store, p_exit).up = p_next;

    let g = input.grids;
    if let Some((w, h)) = g.filter {
        // cs 592-641.
        let grid = setup_grid(store, ctx, &mut current_id, snaps, "Filters", w, h);
        pair_up_down(store, Some(p_next), Some(p_exit));
        pair_up_down(store, Some(p_back), Some(p_exit));
        for num2 in (0..grid.w).rev() {
            let bottom = grid.at(num2, grid.h - 1);
            if bottom.is_some() {
                pair_up_down(store, bottom, Some(p_exit));
            }
            let second_last = grid.at(num2, grid.h - 2);
            if second_last.is_some() && bottom.is_none() {
                pair_up_down(store, second_last, Some(p_exit));
            }
            let top = grid.at(num2, 0);
            if top.is_some() {
                if num2 < grid.w - 3 {
                    pair_up_down(store, Some(p_sort), top);
                } else {
                    pair_up_down(store, Some(p_filter), top);
                }
            }
        }
    } else if let Some((w, h)) = g.sort {
        // cs 643-668.
        let grid = setup_grid(store, ctx, &mut current_id, snaps, "SortSteps", w, h);
        pair_up_down(store, Some(p_next), Some(p_exit));
        pair_up_down(store, Some(p_back), Some(p_exit));
        for num3 in (0..grid.w).rev() {
            let bottom = grid.at(num3, grid.h - 1);
            if bottom.is_some() {
                pair_up_down(store, bottom, Some(p_exit));
            }
            let top = grid.at(num3, 0);
            if top.is_some() {
                pair_up_down(store, Some(p_filter), top);
                pair_up_down(store, Some(p_sort), top);
            }
        }
    } else if let Some((w, h)) = g.entry {
        // cs 670-678 and 822-826: the entry grid's own pairs, then the edges.
        let grid = setup_grid(store, ctx, &mut current_id, snaps, "Entries", w, h);
        for j in 0..grid.w {
            if grid.h - 1 >= 0 {
                let bottom = grid.at(j, grid.h - 1);
                if bottom.is_some() {
                    pair_up_down(store, bottom, Some(p_exit));
                }
                if grid.h - 2 >= 0 {
                    let second_last = grid.at(j, grid.h - 2);
                    if second_last.is_some() && bottom.is_none() {
                        pair_up_down(store, second_last, Some(p_exit));
                    }
                }
            }
            let top = grid.at(j, 0);
            if top.is_some() {
                if j < grid.w / 2 {
                    pair_up_down(store, Some(p_next), top);
                } else if j == grid.w - 1 {
                    pair_up_down(store, Some(p_filter), top);
                } else {
                    pair_up_down(store, Some(p_sort), top);
                }
            }
        }
        let first = grid.at(0, 0);
        if first.is_some() {
            pair_up_down(store, Some(p_next), first);
            pair_up_down(store, Some(p_back), first);
        } else {
            pair_up_down(store, Some(p_next), Some(p_exit));
            pair_up_down(store, Some(p_back), Some(p_exit));
            pair_up_down(store, Some(p_filter), Some(p_exit));
            pair_up_down(store, Some(p_sort), Some(p_exit));
        }
    }

    let change_point = closest_after_setup(store, ctx, current_id);
    BestiaryLayoutOut { back_button_command: BACK_BUTTON_COMMAND, search_button_link: SEARCH_BUTTON_POINT, current_id, change_point }
}

/// `TryMovingPages(direction)` (cs 856-859): `_entryGrid.OffsetLibraryByPages(direction)`, which offsets the library by
/// `direction * maxEntriesToHave` entries (`UIBestiaryEntryGrid.OffsetLibraryByPages`, the offset then goes to `OffsetLibrary`).
/// `max_entries_to_have` is the entry grid's `GetEntriesToShow` count. The caller passes the result to the grid's offset.
pub fn try_moving_pages_offset(direction: i32, max_entries_to_have: i32) -> i32 {
    direction * max_entries_to_have
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_link::UILinkPoint;

    /// `Points[id]` of the test store.
    fn at(s: &MapStore, id: i32) -> &UILinkPoint {
        s.point(id).expect("point present")
    }
    use crate::gamepad_helper::fixture::{ctx, MapStore};
    use crate::gamepad_helper::{END_DOWN, END_LEFT, END_RIGHT, END_UP};

    fn store() -> MapStore {
        MapStore::with_points(3000, 2000, 1004)
    }

    /// The seven named snap points, at distinct positions.
    fn named_snaps() -> Vec<ElementPoint> {
        vec![
            ElementPoint::new("BackPage", 0, (10.0, 10.0)),
            ElementPoint::new("NextPage", 0, (20.0, 10.0)),
            ElementPoint::new("ExitButton", 0, (30.0, 10.0)),
            ElementPoint::new("FilterButton", 0, (40.0, 10.0)),
            ElementPoint::new("SortButton", 0, (50.0, 10.0)),
            ElementPoint::new("SearchButton", 0, (60.0, 10.0)),
            ElementPoint::new("SearchCancelButton", 0, (70.0, 10.0)),
        ]
    }

    fn entries(n: i32, name: &str) -> Vec<ElementPoint> {
        (0..n).map(|i| ElementPoint::new(name, i, (100.0 + i as f32, 100.0 + (i * 10) as f32))).collect()
    }

    fn run(snaps: &[ElementPoint], grids: BestiaryGrids, c: PointCtx) -> (MapStore, BestiaryLayoutOut) {
        let mut s = store();
        let out = setup_gamepad_points(&mut s, &c, &BestiaryLayoutIn { snap_points: snaps, grids });
        (s, out)
    }

    #[test]
    fn fixed_row_without_a_grid() {
        let (s, out) = run(&named_snaps(), BestiaryGrids::default(), ctx());
        assert_eq!(out.back_button_command, 1);
        assert_eq!(out.search_button_link, 3005);
        assert_eq!(out.current_id, 3007, "no grid: the seven points only");
        assert_eq!(at(&s, 3000).right, 3001);
        assert_eq!((at(&s, 3001).left, at(&s, 3001).right), (3000, 3004));
        assert_eq!((at(&s, 3004).left, at(&s, 3004).right), (3001, 3003));
        assert_eq!((at(&s, 3003).left, at(&s, 3003).right), (3004, 3005));
        assert_eq!((at(&s, 3005).left, at(&s, 3005).right), (3003, 3006));
        assert_eq!(at(&s, 3006).left, 3005);
        // The exit button goes up to the next page, and nothing else is paired without a grid.
        assert_eq!(at(&s, 3002).up, 3001);
        assert_eq!(at(&s, 3002).down, END_DOWN);
        assert_eq!(at(&s, 3000).down, END_DOWN);
        assert_eq!(at(&s, 3000).up, END_UP);
    }

    #[test]
    fn positions_come_from_the_named_snaps_scaled() {
        let mut c = ctx();
        c.ui_scale = 2.0;
        let (s, _) = run(&named_snaps(), BestiaryGrids::default(), c);
        assert_eq!(at(&s, 3002).position, (60.0, 20.0));
        assert_eq!(at(&s, 3006).position, (140.0, 20.0));
    }

    #[test]
    fn last_snap_of_a_name_wins() {
        let mut snaps = named_snaps();
        snaps.push(ElementPoint::new("BackPage", 9, (500.0, 500.0)));
        let (s, _) = run(&snaps, BestiaryGrids::default(), ctx());
        assert_eq!(at(&s, 3000).position, (500.0, 500.0));
    }

    #[test]
    #[should_panic(expected = "NullReferenceException")]
    fn a_missing_named_snap_is_a_null_reference() {
        let snaps: Vec<ElementPoint> = named_snaps().into_iter().filter(|p| p.name != "SortButton").collect();
        run(&snaps, BestiaryGrids::default(), ctx());
    }

    #[test]
    fn entry_grid_two_by_two_with_three_entries() {
        // Entries 0, 1, 2 fill (0,0) 3007, (1,0) 3008, (0,1) 3009; (1,1) is empty.
        let mut snaps = named_snaps();
        snaps.extend(entries(3, "Entries"));
        let grids = BestiaryGrids { entry: Some((2, 2)), ..Default::default() };
        let (s, out) = run(&snaps, grids, ctx());
        assert_eq!(out.current_id, 3010);
        // Grid pairs: 3007-3008 across, 3007-3009 down.
        assert_eq!(at(&s, 3007).right, 3008);
        assert_eq!(at(&s, 3008).left, 3007);
        assert_eq!(at(&s, 3007).down, 3009);
        assert_eq!(at(&s, 3009).up, 3007);
        // Bottom row to the exit (3002), the empty cell is skipped: 3009 goes down to 3002.
        assert_eq!(at(&s, 3009).down, 3002);
        assert_eq!(at(&s, 3002).up, 3008, "the last PairUpDown into 3002 is from 3008 (the column 1 top)");
        // Column 0 top 3007 is reached from the next page (3001, j < 1); its up is then the back button.
        assert_eq!(at(&s, 3001).down, 3007);
        assert_eq!(at(&s, 3007).up, 3000);
        // Column 1 top 3008 goes to the filter button (3003, j == width - 1).
        assert_eq!(at(&s, 3003).down, 3008);
        assert_eq!(at(&s, 3008).up, 3003);
        assert_eq!(at(&s, 3008).down, 3002);
        assert_eq!(at(&s, 3000).down, 3007);
    }

    #[test]
    fn filter_grid_two_by_two_with_three_entries() {
        // Filters 0, 1, 2 fill (0,0) 3007, (1,0) 3008, (0,1) 3009.
        let mut snaps = named_snaps();
        snaps.extend(entries(3, "Filters"));
        let grids = BestiaryGrids { filter: Some((2, 2)), ..Default::default() };
        let (s, out) = run(&snaps, grids, ctx());
        assert_eq!(out.current_id, 3010);
        assert_eq!((at(&s, 3007).right, at(&s, 3007).down), (3008, 3009));
        assert_eq!(at(&s, 3007).up, 3003, "the column 0 top goes up to the filter button (num2 < 2 - 3 is false)");
        assert_eq!(at(&s, 3008).up, 3003);
        assert_eq!((at(&s, 3008).down, at(&s, 3009).down), (3002, 3002));
        assert_eq!(at(&s, 3002).up, 3009, "the last bottom-row link: column 0 (num2 = 0)");
        assert_eq!(at(&s, 3003).down, 3007);
        assert_eq!((at(&s, 3000).down, at(&s, 3001).down), (3002, 3002));
    }

    #[test]
    fn sort_grid_one_column_with_two_steps() {
        let mut snaps = named_snaps();
        snaps.extend(entries(2, "SortSteps"));
        let grids = BestiaryGrids { sort: Some((1, 2)), ..Default::default() };
        let (s, out) = run(&snaps, grids, ctx());
        assert_eq!(out.current_id, 3009);
        assert_eq!(at(&s, 3007).down, 3008);
        assert_eq!(at(&s, 3008).up, 3007);
        assert_eq!(at(&s, 3008).down, 3002);
        assert_eq!(at(&s, 3002).up, 3008);
        assert_eq!(at(&s, 3007).up, 3004, "the top step goes up to the sort button last");
        assert_eq!(at(&s, 3003).down, 3007);
        assert_eq!(at(&s, 3004).down, 3007);
    }

    #[test]
    fn the_first_open_grid_in_the_chain_is_the_one_set_up() {
        let mut snaps = named_snaps();
        snaps.extend(entries(1, "Entries"));
        snaps.extend(entries(1, "Filters"));
        let grids = BestiaryGrids { filter: Some((1, 2)), entry: Some((1, 1)), ..Default::default() };
        let (_s, out) = run(&snaps, grids, ctx());
        assert_eq!(out.current_id, 3008, "one filter point, not the entry point too");
    }

    #[test]
    fn closest_point_when_the_current_point_is_past_the_points() {
        let mut snaps = named_snaps();
        snaps.extend(entries(1, "Entries"));
        let grids = BestiaryGrids { entry: Some((1, 1)), ..Default::default() };
        let mut c = ctx();
        c.current_point = 3500;
        c.mouse = (21.0, 10.0);
        let (_s, out) = run(&snaps, grids, c);
        // The points are 3000..3008 (eight). Positions: 3001 (20,10) is nearest to (21,10).
        assert_eq!(out.change_point, Some(3001));
    }

    #[test]
    fn no_closest_move_when_the_current_point_is_inside_or_no_gamepad() {
        let mut c = ctx();
        c.current_point = 3001;
        let (_s, out) = run(&named_snaps(), BestiaryGrids::default(), c);
        assert_eq!(out.change_point, None);
        let mut c = ctx();
        c.current_point = 3500;
        c.using_gamepad_ui = false;
        let (_s, out) = run(&named_snaps(), BestiaryGrids::default(), c);
        assert_eq!(out.change_point, None);
    }

    #[test]
    fn try_moving_pages_offsets_by_whole_pages() {
        assert_eq!(try_moving_pages_offset(1, 12), 12);
        assert_eq!(try_moving_pages_offset(-1, 12), -12);
        assert_eq!(try_moving_pages_offset(2, 0), 0);
    }

    #[test]
    #[should_panic(expected = "IndexOutOfRange")]
    fn a_one_row_filter_grid_reads_row_minus_one_as_csharp() {
        let mut snaps = named_snaps();
        snaps.extend(entries(1, "Filters"));
        let grids = BestiaryGrids { filter: Some((1, 1)), ..Default::default() };
        run(&snaps, grids, ctx());
    }

    #[test]
    fn end_constants_match_unlink() {
        assert_eq!((END_LEFT, END_RIGHT), (-3, -4));
    }
}
