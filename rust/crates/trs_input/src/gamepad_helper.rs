//! `UIGamepadHelper` (GameContent/UI/States/UIGamepadHelper.cs 1-369; plan 71, sub-step 9c7a): the link strips and grids
//! that the screens build from their snap points, the cull of the points outside a clipping rectangle, the visually closest
//! point, and the grid scroll that keeps the current point in range.
//!
//! The C# helper is a struct of methods over the global `UILinkPointNavigator.Points` dictionary and `Main.MouseScreen`,
//! `Main.UIScale`. Here the dictionary is the [`PointStore`] the caller gives (the navigator implements it in 10a; the tests
//! use a map), and the globals are the [`PointCtx`] fields. A `ChangePoint` call of vanilla is not made here: the functions
//! that end with one return the point's ID, and the caller calls `UILinkPointNavigator.ChangePoint` with it (as the other
//! 9c-stops do with `Out` values).
//!
//! Element positions come from the screen's laid-out elements as [`ElementPoint`] values: the same three fields as vanilla's
//! `SnapPoint` (`Name`, `Id`, `Position`), which `trs_ui`'s `SnapPoint` already carries (`tree.get_snap_points(root)`), so the
//! caller maps them one to one.
//!
//! Vanilla quirks kept: `RemovePointsOutOfView` and `CullPointsOutOfElementArea` are the same code; `LinkVerticalStrips` reads
//! `stripOnRight[^1]` and `LinkVerticalStripBottomSideToSingle` reads `strip[^1]` (both throw on an empty array in C#, and
//! panic here); `KeepCurrentPointInRangeAfterGridScroll` tests `Up >= 0 || Up < iD || Up >= CurrentPoint` as written (a
//! negative `Up` then reaches `Points[Up]`, which throws in C#, and panics here). `Invariant.Assert` does not throw in
//! release: it prints `Invariant Failed: ...` and goes on, and so does [`invariant`].
//!
//! Vanilla differences: none intended. `Vector2.Distance` is computed as C# does (float sum, double square root, cast).

use crate::ui_link::UILinkPoint;

/// The point IDs that `Unlink` writes (`UILinkPoint.Unlink`, the `EndLeft`/`EndRight`/`EndUp`/`EndDown` values).
pub const END_LEFT: i32 = -3;
pub const END_RIGHT: i32 = -4;
pub const END_UP: i32 = -1;
pub const END_DOWN: i32 = -2;

/// A snap point of a laid-out element (`SnapPoint`: `Name`, `Id`, `Position`). `position` is the snap's calculated position
/// in UI-unscaled screen units (vanilla's `snap.Position`, before `UILinkPointNavigator.SetPosition` multiplies by `UIScale`).
#[derive(Clone, Debug, PartialEq)]
pub struct ElementPoint {
    pub name: String,
    pub id: i32,
    pub position: (f32, f32),
}

impl ElementPoint {
    pub fn new(name: &str, id: i32, position: (f32, f32)) -> Self {
        ElementPoint { name: name.to_string(), id, position }
    }
}

/// A clipping rectangle in device pixels (XNA `Rectangle`: `TopLeft()` is (X, Y), `BottomRight()` is (X + Width, Y + Height)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The globals of `UIGamepadHelper` and the navigator: `Main.UIScale`, `Main.MouseScreen`, `PlayerInput.UsingGamepadUI` and
/// `UILinkPointNavigator.CurrentPoint`, read as the call starts (the caller changes the point after the call).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointCtx {
    pub ui_scale: f32,
    pub mouse: (f32, f32),
    pub using_gamepad_ui: bool,
    pub current_point: i32,
}

/// `UILinkPointNavigator.Points`: the points by ID. `point` and `point_mut` return `None` for an absent key (C# throws in the
/// indexer); `write_position` is `UILinkPointNavigator.SetPosition`'s write, which C# makes at once, so a later distance read
/// sees it. The navigator's deferred `NavigatorOut` path does not give that, so 10a needs an immediate write for this trait.
pub trait PointStore {
    fn point(&self, id: i32) -> Option<&UILinkPoint>;
    fn point_mut(&mut self, id: i32) -> Option<&mut UILinkPoint>;
    fn write_position(&mut self, id: i32, position: (f32, f32));
}

/// `Points[id]`: the point, or the C# `KeyNotFoundException` as a panic.
pub fn pt(store: &dyn PointStore, id: i32) -> &UILinkPoint {
    store.point(id).unwrap_or_else(|| panic!("KeyNotFoundException: Points[{id}]"))
}

/// `Points[id]` for a write.
pub fn pt_mut(store: &mut dyn PointStore, id: i32) -> &mut UILinkPoint {
    store.point_mut(id).unwrap_or_else(|| panic!("KeyNotFoundException: Points[{id}]"))
}

/// `UILinkPointNavigator.SetPosition(id, position)`: `Points[id]` must exist, and its position becomes `position * UIScale`.
pub fn set_position(store: &mut dyn PointStore, ctx: &PointCtx, id: i32, position: (f32, f32)) {
    assert!(store.point(id).is_some(), "KeyNotFoundException: Points[{id}]");
    store.write_position(id, (position.0 * ctx.ui_scale, position.1 * ctx.ui_scale));
}

/// `Invariant.Assert(condition, message)` in a release build: a failure is printed and the code goes on.
pub fn invariant(condition: bool, message: &str) {
    if !condition {
        eprintln!("Invariant Failed: {message}");
    }
}

/// `Vector2.Distance`: the float sum of squares, the square root in double, then the float cast (as the C# does).
pub fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

/// `Vector2.Between(min, max)` (Utils.cs 1806-1813): both coordinates inclusive.
pub fn between(v: (f32, f32), min: (f32, f32), max: (f32, f32)) -> bool {
    v.0 >= min.0 && v.0 <= max.0 && v.1 >= min.1 && v.1 <= max.1
}

/// `UIGamepadHelper.PairLeftRight(leftSide, rightSide)` (cs 236-246). `None` is a null point.
pub fn pair_left_right(store: &mut dyn PointStore, left: Option<i32>, right: Option<i32>) {
    if let Some(l) = left {
        pt_mut(store, l).right = right.unwrap_or(-1);
    }
    if let Some(r) = right {
        pt_mut(store, r).left = left.unwrap_or(-1);
    }
}

/// `UIGamepadHelper.PairUpDown(upSide, downSide)` (cs 248-258).
pub fn pair_up_down(store: &mut dyn PointStore, up: Option<i32>, down: Option<i32>) {
    if let Some(u) = up {
        pt_mut(store, u).down = down.unwrap_or(-1);
    }
    if let Some(d) = down {
        pt_mut(store, d).up = up.unwrap_or(-1);
    }
}

/// `MakeLinkPointFromSnapPoint(id, snap)` (cs 260-266): sets the position, unlinks the point, returns its ID.
pub fn make_link_point(store: &mut dyn PointStore, ctx: &PointCtx, id: i32, snap: &ElementPoint) -> i32 {
    set_position(store, ctx, id, snap.position);
    pt_mut(store, id).unlink();
    id
}

/// `GetLinkPoint(id, element)` (cs 268-275): the element's snap point, if it has one.
pub fn get_link_point(store: &mut dyn PointStore, ctx: &PointCtx, id: i32, snap: Option<&ElementPoint>) -> Option<i32> {
    snap.map(|s| make_link_point(store, ctx, id, s))
}

/// `TryMakeLinkPoint(ref id, snap)` (cs 277-284): `id` is used and then incremented, only when there is a snap point.
pub fn try_make_link_point(store: &mut dyn PointStore, ctx: &PointCtx, id: &mut i32, snap: Option<&ElementPoint>) -> Option<i32> {
    let s = snap?;
    let made = make_link_point(store, ctx, *id, s);
    *id += 1;
    Some(made)
}

/// `GetOrderedPointsByCategoryName(pts, name)` (cs 228-234): the points with that name, ordered by `Id` (LINQ `orderby` is
/// stable).
pub fn ordered_points_by_category(pts: &[ElementPoint], name: &str) -> Vec<ElementPoint> {
    let mut list: Vec<ElementPoint> = pts.iter().filter(|p| p.name == name).cloned().collect();
    list.sort_by_key(|p| p.id);
    list
}

/// `CreateUILinkStripVertical(ref currentID, currentStrip)` (cs 169-181): one point per snap, consecutive IDs, each paired
/// with the next one below. Returns the IDs in order.
pub fn create_strip_vertical(store: &mut dyn PointStore, ctx: &PointCtx, current_id: &mut i32, strip: &[ElementPoint]) -> Vec<i32> {
    let ids: Vec<i32> = strip
        .iter()
        .map(|s| {
            let id = make_link_point(store, ctx, *current_id, s);
            *current_id += 1;
            id
        })
        .collect();
    for j in 0..strip.len().saturating_sub(1) {
        pair_up_down(store, Some(ids[j]), Some(ids[j + 1]));
    }
    ids
}

/// `CreateUILinkStripHorizontal(ref currentID, currentStrip)` (cs 183-195): as the vertical strip, paired left and right.
pub fn create_strip_horizontal(store: &mut dyn PointStore, ctx: &PointCtx, current_id: &mut i32, strip: &[ElementPoint]) -> Vec<i32> {
    let ids: Vec<i32> = strip
        .iter()
        .map(|s| {
            let id = make_link_point(store, ctx, *current_id, s);
            *current_id += 1;
            id
        })
        .collect();
    for j in 0..strip.len().saturating_sub(1) {
        pair_left_right(store, Some(ids[j]), Some(ids[j + 1]));
    }
    ids
}

/// `GetVerticalStripFromCategoryName(ref currentID, pts, categoryName)` (cs 286-295): `None` when there is no such point.
pub fn vertical_strip_from_category(store: &mut dyn PointStore, ctx: &PointCtx, current_id: &mut i32, pts: &[ElementPoint], name: &str) -> Option<Vec<i32>> {
    let ordered = ordered_points_by_category(pts, name);
    if ordered.is_empty() {
        None
    } else {
        Some(create_strip_vertical(store, ctx, current_id, &ordered))
    }
}

/// A grid of link points (`UILinkPoint[,]`): `cols` is `pointsPerLine`, `rows` is `ceil(count / pointsPerLine)`. A cell is
/// `None` where no snap point fills it (the last row). Cells hold point IDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    cells: Vec<Option<i32>>,
}

impl Grid {
    /// `grid[col, row]`.
    pub fn get(&self, col: usize, row: usize) -> Option<i32> {
        self.cells[row * self.cols + col]
    }
}

/// `CreateUILinkPointGrid(ref currentID, pointsForGrid, pointsPerLine, top, left, right, bottom)` (cs 17-71). Point `i` is at
/// column `i % pointsPerLine`, row `i / pointsPerLine`. The four outer links are IDs (`None` is a null point).
#[allow(clippy::too_many_arguments)]
pub fn create_point_grid(
    store: &mut dyn PointStore,
    ctx: &PointCtx,
    current_id: &mut i32,
    points: &[ElementPoint],
    points_per_line: usize,
    top: Option<i32>,
    left: Option<i32>,
    right: Option<i32>,
    bottom: Option<i32>,
) -> Grid {
    let rows = points.len().div_ceil(points_per_line);
    let cols = points_per_line;
    let mut grid = Grid { cols, rows, cells: vec![None; cols * rows] };
    for (i, snap) in points.iter().enumerate() {
        let (c, r) = (i % points_per_line, i / points_per_line);
        let id = make_link_point(store, ctx, *current_id, snap);
        *current_id += 1;
        grid.cells[r * cols + c] = Some(id);
    }
    for j in 0..cols {
        for k in 0..rows {
            let Some(cur) = grid.get(j, k) else { continue };
            if j < cols - 1 {
                if let Some(next) = grid.get(j + 1, k) {
                    pair_left_right(store, Some(cur), Some(next));
                }
            }
            if k < rows - 1 {
                if let Some(below) = grid.get(j, k + 1) {
                    pair_up_down(store, Some(cur), Some(below));
                }
            }
            if left.is_some() && j == 0 {
                pt_mut(store, cur).left = left.unwrap();
            }
            if top.is_some() && k == 0 {
                pt_mut(store, cur).up = top.unwrap();
            }
            if right.is_some() && j == cols - 1 {
                pt_mut(store, cur).right = right.unwrap();
            }
            if bottom.is_some() && k == rows - 1 {
                pt_mut(store, cur).down = bottom.unwrap();
            }
        }
    }
    grid
}

/// `LinkVerticalStrips(stripOnLeft, stripOnRight, leftStripStartOffset)` (cs 73-100). Either strip `None` does nothing.
///
/// The offset is a C# `int`: a negative one makes the first loop do nothing, and `stripOnLeft[j + offset]` then throws in C#
/// (IndexOutOfRange) when the index is below zero, and panics here.
pub fn link_vertical_strips(store: &mut dyn PointStore, left: Option<&[i32]>, right: Option<&[i32]>, left_start_offset: i32) {
    let (Some(l), Some(r)) = (left, right) else { return };
    let num = l.len().max(r.len());
    let num2 = l.len().min(r.len());
    for i in 0..left_start_offset.max(0) as usize {
        pair_left_right(store, Some(l[i]), Some(r[0]));
    }
    for j in 0..num2 {
        let index = j as i32 + left_start_offset;
        let index = usize::try_from(index).ok().filter(|&x| x < l.len()).expect("IndexOutOfRangeException: stripOnLeft");
        pair_left_right(store, Some(l[index]), Some(r[j]));
    }
    for k in num2..num {
        if l.len() > k {
            let last = *r.last().expect("IndexOutOfRangeException: stripOnRight[^1]");
            pt_mut(store, l[k]).right = last;
        }
        if r.len() > k {
            let last = *l.last().expect("IndexOutOfRangeException: stripOnLeft[^1]");
            pt_mut(store, r[k]).left = last;
        }
    }
}

/// `LinkVerticalStripRightSideToSingle(strip, theSingle)` (cs 102-121).
pub fn link_vertical_strip_right_side_to_single(store: &mut dyn PointStore, strip: Option<&[i32]>, single: Option<i32>) {
    let (Some(s), Some(t)) = (strip, single) else { return };
    let num = s.len().max(1);
    let num2 = s.len().min(1);
    for i in 0..num2 {
        pair_left_right(store, Some(s[i]), Some(t));
    }
    for j in num2..num {
        if s.len() > j {
            pt_mut(store, s[j]).right = t;
        }
    }
}

/// `LinkHorizontalStripBottomSideToSingle(strip, theSingle)` (cs 139-148): from the last strip point up to the first, each
/// pair is `PairUpDown(strip[k], theSingle)`, so the single's `Up` ends as the first strip point.
pub fn link_horizontal_strip_bottom_side_to_single(store: &mut dyn PointStore, strip: Option<&[i32]>, single: Option<i32>) {
    let (Some(s), Some(t)) = (strip, single) else { return };
    for k in (0..s.len()).rev() {
        pair_up_down(store, Some(s[k]), Some(t));
    }
}

/// `LinkHorizontalStripUpSideToSingle(strip, theSingle)` (cs 150-159): `PairUpDown(theSingle, strip[k])` from the last to the
/// first, so the single's `Down` ends as the first strip point.
pub fn link_horizontal_strip_up_side_to_single(store: &mut dyn PointStore, strip: Option<&[i32]>, single: Option<i32>) {
    let (Some(s), Some(t)) = (strip, single) else { return };
    for k in (0..s.len()).rev() {
        pair_up_down(store, Some(t), Some(s[k]));
    }
}

/// `LinkVerticalStripBottomSideToSingle(strip, theSingle)` (cs 161-167): `PairUpDown(strip[^1], theSingle)`.
pub fn link_vertical_strip_bottom_side_to_single(store: &mut dyn PointStore, strip: Option<&[i32]>, single: Option<i32>) {
    let (Some(s), Some(t)) = (strip, single) else { return };
    let last = *s.last().expect("IndexOutOfRangeException: strip[^1]");
    pair_up_down(store, Some(last), Some(t));
}

/// `RemovePointsOutOfView(pts, containerPanel, spriteBatch)` (cs 123-137). `clip` is `containerPanel.GetClippingRectangle`.
/// The points whose position is outside the rectangle (scaled by `1 / UIScale`, both edges inclusive) are removed, in order.
pub fn remove_points_out_of_view(pts: &mut Vec<ElementPoint>, clip: ClipRect, ui_scale: f32) {
    let num = 1.0f32 / ui_scale;
    let min = (clip.x as f32 * num, clip.y as f32 * num);
    let max = (((clip.x + clip.width) as f32) * num, ((clip.y + clip.height) as f32) * num);
    pts.retain(|p| between(p.position, min, max));
}

/// `CullPointsOutOfElementArea(spriteBatch, pointsAtMiddle, container)` (cs 323-337): the same code as
/// [`remove_points_out_of_view`].
pub fn cull_points_out_of_element_area(pts: &mut Vec<ElementPoint>, clip: ClipRect, ui_scale: f32) {
    remove_points_out_of_view(pts, clip, ui_scale);
}

/// The closest of `ids` to the mouse, as `MoveToVisuallyClosestPoint` picks it (the first wins a tie: a later point replaces
/// the best only when the best is strictly farther). `None` for an empty list, or when an ID is not in the store (C# returns
/// without a change). Returns the point's ID for the caller's `ChangePoint`.
pub fn closest_point_of_ids(store: &dyn PointStore, ctx: &PointCtx, ids: &[i32]) -> Option<i32> {
    let mut best: Option<&UILinkPoint> = None;
    for &id in ids {
        let Some(p) = store.point(id) else { return None };
        match best {
            None => best = Some(p),
            Some(b) => {
                if distance(ctx.mouse, b.position) > distance(ctx.mouse, p.position) {
                    best = Some(p);
                }
            }
        }
    }
    best.map(|b| b.id)
}

/// `MoveToVisuallyClosestPoint(int idRangeStartInclusive, int idRangeEndExclusive)` (cs 297-321): nothing when the current
/// point is already in the range; otherwise the closest point of the range (`None` when an ID of the range is missing).
pub fn closest_point_in_range(store: &dyn PointStore, ctx: &PointCtx, start: i32, end: i32) -> Option<i32> {
    if ctx.current_point >= start && ctx.current_point < end {
        return None;
    }
    let ids: Vec<i32> = (start..end).collect();
    closest_point_of_ids(store, ctx, &ids)
}

/// `TryMovingBackIntoCreativeGridIfOutOfIt(start, currentID)` (cs 197-208): the points `start..current_id` (each must exist),
/// and when the gamepad UI is on and the current point is at or past `current_id`, the closest of them.
pub fn try_moving_back_into_creative_grid(store: &dyn PointStore, ctx: &PointCtx, start: i32, current_id: i32) -> Option<i32> {
    let ids: Vec<i32> = (start..current_id).inspect(|&i| {
        pt(store, i);
    }).collect();
    if ctx.using_gamepad_ui && ctx.current_point >= current_id {
        closest_point_of_ids(store, ctx, &ids)
    } else {
        None
    }
}

/// `KeepCurrentPointInRangeAfterGridScroll(grid)` (cs 339-368): when the current point is one of the grid's rows (or the
/// row after the grid, from the `Up` link), the point the caller should change to, if any. The `Up` test is the C# one as
/// written: `Up >= 0 || Up < iD || Up >= CurrentPoint`.
pub fn keep_current_point_in_range_after_grid_scroll(store: &dyn PointStore, ctx: &PointCtx, grid: &Grid) -> Option<i32> {
    let (length, length2) = (grid.cols as i32, grid.rows as i32);
    if length == 0 || length2 == 0 {
        return None;
    }
    let Some(id0) = grid.get(0, 0) else { return None };
    let num = ctx.current_point - id0;
    if num < 0 || num >= length * (length2 + 1) {
        return None;
    }
    let cur = pt(store, ctx.current_point);
    let cell = if num < length * length2 {
        grid.get((num % length) as usize, (num / length) as usize)
    } else {
        None
    };
    if let Some(c) = cell {
        invariant(c == cur.id, "Grid point mismatch");
        return None;
    }
    let g00_page = pt(store, id0).page();
    invariant(cur.page() == g00_page, "Page mismatch");
    if cur.page() == g00_page && (cur.up >= 0 || cur.up < id0 || cur.up >= ctx.current_point) {
        let up = pt(store, cur.up);
        invariant(cur.page() == up.page(), "Page mismatch 2");
        return Some(up.id);
    }
    None
}

#[cfg(test)]
pub(crate) mod fixture {
    use super::*;
    use std::collections::BTreeMap;

    /// A map-backed store: `write_position` writes at once, as `SetPosition` does in C#.
    #[derive(Default)]
    pub struct MapStore(pub BTreeMap<i32, UILinkPoint>);

    impl MapStore {
        /// `n` points with IDs `from..from + n`, unlinked at the origin, on page `page`.
        pub fn with_points(from: i32, n: i32, page: i32) -> Self {
            let mut m = BTreeMap::new();
            for id in from..from + n {
                let mut p = UILinkPoint::new(id, true, END_LEFT, END_RIGHT, END_UP, END_DOWN);
                p.set_page(page);
                m.insert(id, p);
            }
            MapStore(m)
        }
    }

    impl PointStore for MapStore {
        fn point(&self, id: i32) -> Option<&UILinkPoint> {
            self.0.get(&id)
        }
        fn point_mut(&mut self, id: i32) -> Option<&mut UILinkPoint> {
            self.0.get_mut(&id)
        }
        fn write_position(&mut self, id: i32, position: (f32, f32)) {
            self.0.get_mut(&id).unwrap().position = position;
        }
    }

    pub fn ctx() -> PointCtx {
        PointCtx { ui_scale: 1.0, mouse: (0.0, 0.0), using_gamepad_ui: true, current_point: 0 }
    }

    pub fn snap(name: &str, id: i32, x: f32, y: f32) -> ElementPoint {
        ElementPoint::new(name, id, (x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::*;
    use super::*;

    #[test]
    fn vertical_strip_pairs_and_keeps_the_end_links() {
        let mut s = MapStore::with_points(10, 3, 0);
        let snaps = [snap("a", 0, 0.0, 0.0), snap("a", 1, 0.0, 10.0), snap("a", 2, 0.0, 20.0)];
        let ids = create_strip_vertical(&mut s, &ctx(), &mut 10, &snaps);
        assert_eq!(ids, vec![10, 11, 12]);
        // Unlink first (-3, -4, -1, -2), then the pairs: 10.down = 11, 11.up = 10, 11.down = 12, 12.up = 11.
        assert_eq!((s.0[&10].left, s.0[&10].right, s.0[&10].up, s.0[&10].down), (-3, -4, -1, 11));
        assert_eq!((s.0[&11].up, s.0[&11].down), (10, 12));
        assert_eq!((s.0[&12].up, s.0[&12].down), (11, -2));
        assert_eq!(s.0[&12].position, (0.0, 20.0));
    }

    #[test]
    fn horizontal_strip_pairs_left_and_right() {
        let mut s = MapStore::with_points(20, 3, 0);
        let snaps = [snap("b", 0, 0.0, 0.0), snap("b", 1, 5.0, 0.0), snap("b", 2, 10.0, 0.0)];
        let ids = create_strip_horizontal(&mut s, &ctx(), &mut 20, &snaps);
        assert_eq!(ids, vec![20, 21, 22]);
        assert_eq!((s.0[&20].left, s.0[&20].right), (-3, 21));
        assert_eq!((s.0[&21].left, s.0[&21].right), (20, 22));
        assert_eq!((s.0[&22].left, s.0[&22].right), (21, -4));
    }

    #[test]
    fn strip_from_empty_list_is_empty_and_category_strip_is_none() {
        let mut s = MapStore::with_points(0, 1, 0);
        assert!(create_strip_vertical(&mut s, &ctx(), &mut 0, &[]).is_empty());
        let pts = [snap("Low", 0, 0.0, 0.0)];
        assert_eq!(vertical_strip_from_category(&mut s, &ctx(), &mut 0, &pts, "Top"), None);
        assert_eq!(vertical_strip_from_category(&mut s, &ctx(), &mut 0, &pts, "Low"), Some(vec![0]));
    }

    #[test]
    fn category_points_are_ordered_by_id_and_stable_for_equal_ids() {
        let pts = [snap("Top", 2, 0.0, 0.0), snap("Mid", 0, 0.0, 0.0), snap("Top", 0, 1.0, 0.0), snap("Top", 1, 2.0, 0.0)];
        let ordered = ordered_points_by_category(&pts, "Top");
        let ids: Vec<i32> = ordered.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![0, 1, 2]);
        assert_eq!(ordered[0].position, (1.0, 0.0));
    }

    #[test]
    fn grid_of_five_in_two_columns_links_the_cells_and_the_outer_ends() {
        // 5 points, 2 per line: cells (0,0)=10 (1,0)=11 (0,1)=12 (1,1)=13 (0,2)=14, (1,2) empty.
        let mut s = MapStore::with_points(10, 5, 0);
        let snaps: Vec<ElementPoint> = (0..5).map(|i| snap("g", i, i as f32, 0.0)).collect();
        let grid = create_point_grid(&mut s, &ctx(), &mut 10, &snaps, 2, Some(1), Some(2), Some(3), Some(4));
        assert_eq!((grid.cols, grid.rows), (2, 3));
        assert_eq!(grid.get(1, 2), None);
        assert_eq!(grid.get(0, 2), Some(14));
        // Pairs: right neighbours in the same row, down neighbours in the same column.
        assert_eq!((s.0[&10].right, s.0[&11].left), (11, 10));
        assert_eq!((s.0[&10].down, s.0[&12].up), (12, 10));
        assert_eq!((s.0[&12].right, s.0[&13].left), (13, 12));
        assert_eq!((s.0[&11].down, s.0[&13].up), (13, 11));
        // 14 has no right neighbour: the unlink's -4 stays.
        assert_eq!(s.0[&14].right, END_RIGHT);
        assert_eq!(s.0[&14].up, 12);
        // Outer ends: left on column 0, top on row 0, right on the last column, bottom on the last row.
        assert_eq!((s.0[&10].left, s.0[&10].up), (2, 1));
        assert_eq!((s.0[&11].right, s.0[&13].right), (3, 3));
        assert_eq!(s.0[&14].down, 4);
    }

    #[test]
    fn strips_link_with_an_offset_and_the_last_point_repeats() {
        // left [10, 11, 12], right [20, 21], offset 1: pairs (11,20), (12,21); the leftover 10 gets (10,20) first,
        // then the loop of the common length overwrites 20.left with 11; k = 2 sets 12.right to 21.
        let mut s = MapStore::with_points(10, 13, 0);
        link_vertical_strips(&mut s, Some(&[10, 11, 12]), Some(&[20, 21]), 1);
        assert_eq!(s.0[&10].right, 20);
        assert_eq!(s.0[&11].right, 20);
        assert_eq!(s.0[&20].left, 11);
        assert_eq!((s.0[&12].right, s.0[&21].left), (21, 12));
        // A null strip does nothing.
        let before = s.0[&10].right;
        link_vertical_strips(&mut s, None, Some(&[20]), 0);
        assert_eq!(s.0[&10].right, before);
    }

    #[test]
    fn strip_to_single_links_follow_the_c_order() {
        let mut s = MapStore::with_points(10, 4, 0);
        // Bottom side of a horizontal strip to the single 13: the loop runs from the last point to the first, so the
        // single's Up is the first point (10), and every strip point's Down is 13.
        link_horizontal_strip_bottom_side_to_single(&mut s, Some(&[10, 11, 12]), Some(13));
        assert_eq!(s.0[&13].up, 10);
        assert_eq!((s.0[&10].down, s.0[&11].down, s.0[&12].down), (13, 13, 13));
        assert_eq!((s.0[&12].up, s.0[&11].up), (-1, -1));
        // Up side: the single's Down is the first point (10); each strip point's Up is 13.
        let mut t = MapStore::with_points(10, 4, 0);
        link_horizontal_strip_up_side_to_single(&mut t, Some(&[10, 11, 12]), Some(13));
        assert_eq!(t.0[&13].down, 10);
        assert_eq!((t.0[&10].up, t.0[&11].up, t.0[&12].up), (13, 13, 13));
        // Vertical bottom: the last strip point's Down is the single.
        let mut v = MapStore::with_points(10, 4, 0);
        link_vertical_strip_bottom_side_to_single(&mut v, Some(&[10, 11, 12]), Some(13));
        assert_eq!((v.0[&12].down, v.0[&13].up), (13, 12));
        // Right side of a strip to the single: every strip point's Right is the single from index 1 on, and index 0 pairs
        // left and right.
        let mut r = MapStore::with_points(10, 4, 0);
        link_vertical_strip_right_side_to_single(&mut r, Some(&[10, 11, 12]), Some(13));
        assert_eq!((r.0[&10].right, r.0[&13].left), (13, 10));
        assert_eq!((r.0[&11].right, r.0[&12].right), (13, 13));
    }

    #[test]
    fn remove_points_out_of_view_keeps_both_edges() {
        let clip = ClipRect { x: 0, y: 0, width: 100, height: 100 };
        let mut pts = vec![
            snap("p", 0, 50.0, 50.0),
            snap("p", 1, 100.0, 50.0),
            snap("p", 2, 101.0, 50.0),
            snap("p", 3, -1.0, 0.0),
            snap("p", 4, 0.0, 0.0),
        ];
        remove_points_out_of_view(&mut pts, clip, 1.0);
        let ids: Vec<i32> = pts.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![0, 1, 4]);
        // At UI scale 2 the clip is (0,0)-(50,50) in unscaled units: (51, 0) is out, (50, 50) is in.
        let mut scaled = vec![snap("p", 0, 50.0, 50.0), snap("p", 1, 51.0, 0.0)];
        remove_points_out_of_view(&mut scaled, clip, 2.0);
        assert_eq!(scaled.iter().map(|p| p.id).collect::<Vec<_>>(), vec![0]);
        // The cull is the same code.
        let mut culled = vec![snap("p", 9, 101.0, 0.0)];
        cull_points_out_of_element_area(&mut culled, clip, 1.0);
        assert!(culled.is_empty());
    }

    #[test]
    fn closest_point_takes_the_first_of_a_tie_and_skips_nothing_else() {
        let mut s = MapStore::with_points(1, 2, 0);
        s.write_position(1, (0.0, 0.0));
        s.write_position(2, (10.0, 0.0));
        let mut c = ctx();
        c.mouse = (5.0, 0.0);
        // Both are 5 away: the first (1) stays.
        assert_eq!(closest_point_of_ids(&s, &c, &[1, 2]), Some(1));
        c.mouse = (6.0, 0.0);
        assert_eq!(closest_point_of_ids(&s, &c, &[1, 2]), Some(2));
        // An empty list, and a list with a missing ID, change nothing.
        assert_eq!(closest_point_of_ids(&s, &c, &[]), None);
        assert_eq!(closest_point_of_ids(&s, &c, &[1, 99]), None);
    }

    #[test]
    fn closest_point_in_range_does_nothing_inside_the_range() {
        let mut s = MapStore::with_points(10, 3, 0);
        s.write_position(10, (0.0, 0.0));
        s.write_position(11, (100.0, 0.0));
        s.write_position(12, (200.0, 0.0));
        let mut c = ctx();
        c.mouse = (150.0, 0.0);
        c.current_point = 11;
        assert_eq!(closest_point_in_range(&s, &c, 10, 13), None);
        c.current_point = 5;
        assert_eq!(closest_point_in_range(&s, &c, 10, 13), Some(11));
        // A missing ID in the range: no change.
        assert_eq!(closest_point_in_range(&s, &c, 10, 14), None);
    }

    #[test]
    fn move_back_into_the_grid_only_outside_it_and_with_the_gamepad() {
        let mut s = MapStore::with_points(10, 4, 0);
        s.write_position(10, (0.0, 0.0));
        s.write_position(11, (30.0, 0.0));
        let mut c = ctx();
        c.mouse = (28.0, 0.0);
        c.current_point = 12; // at or past current_id 12
        assert_eq!(try_moving_back_into_creative_grid(&s, &c, 10, 12), Some(11));
        c.current_point = 3; // inside the rest of the page: nothing
        assert_eq!(try_moving_back_into_creative_grid(&s, &c, 10, 12), None);
        c.current_point = 12;
        c.using_gamepad_ui = false;
        assert_eq!(try_moving_back_into_creative_grid(&s, &c, 10, 12), None);
    }

    #[test]
    fn grid_scroll_keeps_the_current_point_on_the_grid_up_link() {
        // 2 columns x 2 rows at 10..13; point 14 is in the extra row (num = 4 < 2 * 3), with no cell, so its Up decides.
        let mut s = MapStore::with_points(10, 5, 0);
        let snaps: Vec<ElementPoint> = (0..4).map(|i| snap("g", i, i as f32, 0.0)).collect();
        let grid = create_point_grid(&mut s, &ctx(), &mut 10, &snaps, 2, None, None, None, None);
        pt_mut(&mut s, 14).up = 13;
        let mut c = ctx();
        c.current_point = 14;
        assert_eq!(keep_current_point_in_range_after_grid_scroll(&s, &c, &grid), Some(13));
        // A point that is a grid cell: nothing.
        c.current_point = 11;
        assert_eq!(keep_current_point_in_range_after_grid_scroll(&s, &c, &grid), None);
        // Outside the grid's rows: nothing.
        c.current_point = 30;
        assert_eq!(keep_current_point_in_range_after_grid_scroll(&s, &c, &grid), None);
    }

    #[test]
    fn distance_and_between_match_the_c_definitions() {
        assert_eq!(distance((0.0, 0.0), (3.0, 4.0)), 5.0);
        assert!(between((1.0, 1.0), (1.0, 1.0), (1.0, 1.0)));
        assert!(!between((1.0, 1.1), (1.0, 1.0), (2.0, 1.0)));
    }
}
