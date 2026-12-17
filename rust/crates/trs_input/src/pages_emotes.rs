//! The emote menu's gamepad points (`UIEmotesMenu.cs` 330-506 `SetupGamepadPoints2`, the live one called from `Draw` at cs 327;
//! and 508-643 `SetupGamepadPoints`, which nothing calls: kept as written, see [`setup_gamepad_points_legacy`]), plan 71,
//! sub-step 9c8b. The helpers `TryGetPointOnGrid` (cs 645-...) and `GetEmoteGroup` (cs 646-...) are here too.
//!
//! The emote buttons carry the snap names `"Group g"` with IDs 0.. (`EmotesGroupListItem.cs` 86: `SetSnapPoint("Group " +
//! groupIndex, i)`). The points are 3001 (the back panel, `_backPanel` centre) and 3002 on: the emotes, row by row in 14
//! columns per group, each group starting on a new row. The screen's own values are the caller's: the snap points
//! (`GetSnapPoints()` in tree order), the back panel centre (`_backPanel.GetInnerDimensions().ToRectangle().Center`), and the
//! container's clipping rectangle (`_container.GetClippingRectangle`, device pixels). `Main.UIScale` and the mouse are in the
//! [`PointCtx`].
//!
//! Vanilla quirks kept:
//! - `UILinkPointNavigator.Shortcuts.BackButtonCommand = 1` is the output `back_button_command`.
//! - The live function ends with `Points[3001].Up = up`, where `up` is the ID of the last column-0 emote placed, or 0 when no
//!   emote is placed (the C# local starts at 0). So an empty menu leaves `Points[3001].Up == 0`, not the 3002 that the start of
//!   the function wrote.
//! - The Down fallback of an emote with no point below is `Points[3001].ID` (`uILinkPoint2.ID`), not its own ID; the Up and
//!   Left/Right fallbacks are the point's own ID.
//! - A point with no point above it in its column stays on itself (`Up = ID`) for every row but the first of a group, and
//!   the legacy function sets `Up = -1` on the first row of the first group.
//! - `GetEmoteGroup` sorts with C#'s `List.Sort` (unstable); the port's sort is stable. The snap IDs inside one group are
//!   distinct (the item index), so no order changes.
//! - Vanilla crashes kept as panics: a `Points[id]` for an absent key (`set_position`, `pt_mut`); the `Points[3001]` read.
//!
//! Vanilla differences: none intended.

use crate::gamepad_helper::{pt, pt_mut, remove_points_out_of_view, set_position, ClipRect, ElementPoint, PointCtx, PointStore};

/// `UILinkPointNavigator.Shortcuts.BackButtonCommand = 1` (`SetupGamepadPoints2`, cs 333).
pub const BACK_BUTTON_COMMAND: i32 = 1;

/// The back point (`int num2 = 3001`).
pub const BACK_POINT: i32 = 3001;

/// The number of emote groups looked at (`int num = 7` in the live function, `num6 = 7` in the legacy one).
pub const GROUP_COUNT: i32 = 7;

/// The emotes per row (the literal 14 of both functions).
pub const PER_ROW: usize = 14;

/// The inputs of the emote menu's `SetupGamepadPoints`.
pub struct EmotesLayoutIn<'a> {
    /// `GetSnapPoints()` of the screen, in tree order (the emote buttons' `Group g` snaps and the `Back` snap).
    pub snap_points: &'a [ElementPoint],
    /// `_backPanel.GetInnerDimensions().ToRectangle().Center.ToVector2()` (unscaled; `SetPosition` scales it).
    pub back_center: (f32, f32),
    /// `_container.GetClippingRectangle(spriteBatch)`, device pixels.
    pub container_clip: ClipRect,
}

/// What the emote menu's setup changes outside the points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmotesLayoutOut {
    /// `Shortcuts.BackButtonCommand` (1).
    pub back_button_command: i32,
    /// The emote points made, in the order C# gives them the IDs (3002, 3003, ...).
    pub ids: Vec<i32>,
}

/// `GetEmoteGroup(ptsOnPage, groupIndex)` (cs 646-651): the snap points named `"Group {groupIndex}"`, sorted by `Id`.
pub fn get_emote_group(pts_on_page: &[ElementPoint], group_index: i32) -> Vec<ElementPoint> {
    let name = format!("Group {group_index}");
    let mut list: Vec<ElementPoint> = pts_on_page.iter().filter(|a| a.name == name).cloned().collect();
    list.sort_by_key(|a| a.id);
    list
}

/// The 14-column grid of the live function: `cells` is row-major (`row * 14 + col`), `rows` is the grid's second length.
struct EmoteGrid {
    rows: usize,
    cells: Vec<Option<i32>>,
}

impl EmoteGrid {
    /// `TryGetPointOnGrid(grid, x, y, offsetX, offsetY)` (cs 645-...) as the value it guards: `Some(array2[x + ox, y + oy])`
    /// when the index is inside both lengths and the cell is not 0 (a null cell), otherwise `None` (C# `false`).
    fn get(&self, x: isize, y: isize) -> Option<i32> {
        if x < 0 || x >= PER_ROW as isize || y < 0 || y >= self.rows as isize {
            return None;
        }
        self.cells[y as usize * PER_ROW + x as usize]
    }
}

/// `ceil(count / 14)` for the group's rows (`(int)Math.Ceiling((float)count / 14f)`).
fn rows_of(count: usize) -> usize {
    (count + PER_ROW - 1) / PER_ROW
}

/// `RemoveSnapPointsOutOfScreen` (cs 495-506) and the same loop of the legacy setup (cs 521-531): the points whose position is
/// outside the container's clip (scaled by `1 / UIScale`, both edges inclusive) are removed, in order.
fn snaps_in_view(input: &EmotesLayoutIn, ctx: &PointCtx) -> Vec<ElementPoint> {
    let mut snaps = input.snap_points.to_vec();
    remove_points_out_of_view(&mut snaps, input.container_clip, ctx.ui_scale);
    snaps
}

/// The non-empty groups `0..GROUP_COUNT`, in group order, and the total number of grid rows (`num3`, which counts the empty
/// groups as 0 rows).
fn groups_and_rows(snaps: &[ElementPoint]) -> (Vec<Vec<ElementPoint>>, usize) {
    let mut list = Vec::new();
    let mut rows = 0usize;
    for i in 0..GROUP_COUNT {
        let group = get_emote_group(snaps, i);
        rows += rows_of(group.len());
        if !group.is_empty() {
            list.push(group);
        }
    }
    (list, rows)
}

/// `SetupGamepadPoints2(spriteBatch)` (UIEmotesMenu.cs 330-506): the live emote menu layout, called from `Draw` every frame.
/// Writes the back point 3001 and the emote points 3002.. (position, unlinked, then the four links), and returns the points
/// it made.
pub fn setup_gamepad_points(store: &mut dyn PointStore, ctx: &PointCtx, input: &EmotesLayoutIn) -> EmotesLayoutOut {
    let snaps = snaps_in_view(input, ctx);
    let mut ids = Vec::new();

    set_position(store, ctx, BACK_POINT, input.back_center);
    pt_mut(store, BACK_POINT).unlink();
    pt_mut(store, BACK_POINT).up = BACK_POINT + 1;
    let mut num2 = BACK_POINT + 1;

    let (list, num3) = groups_and_rows(&snaps);

    // `SnapPoint[14, num3]`: each group starts on a new row, its emote `k` at column `k % 14`, row `start + k / 14`.
    let mut array: Vec<Option<&ElementPoint>> = vec![None; PER_ROW * num3];
    let mut num4 = 0usize;
    for group in &list {
        for (k, snap) in group.iter().enumerate() {
            let num5 = num4 + k / PER_ROW;
            let num6 = k % PER_ROW;
            array[num5 * PER_ROW + num6] = Some(snap);
        }
        num4 += rows_of(group.len());
    }

    // `int[14, num3]` of the IDs: row-major placement, the IDs in that order. `up` is the last column-0 ID placed.
    let mut array2 = EmoteGrid { rows: num3, cells: vec![None; PER_ROW * num3] };
    let mut up = 0;
    for l in 0..num3 {
        for m in 0..PER_ROW {
            if let Some(snap) = array[l * PER_ROW + m] {
                pt_mut(store, num2).unlink();
                set_position(store, ctx, num2, snap.position);
                array2.cells[l * PER_ROW + m] = Some(num2);
                if m == 0 {
                    up = num2;
                }
                ids.push(num2);
                num2 += 1;
            }
        }
    }
    pt_mut(store, BACK_POINT).up = up;

    // The links of every emote (cs 398-505). Each direction reads only the grid, so the order of the writes does not matter.
    let down_fallback = pt(store, BACK_POINT).id;
    let rows = num3 as isize;
    for n in 0..rows {
        for num7 in 0..PER_ROW as isize {
            let Some(id) = array2.get(num7, n) else { continue };
            let self_id = pt(store, id).id;

            let left = match array2.get(num7 - 1, n) {
                Some(v) => v,
                None => {
                    // The last emote of the row at or after this column (the loop keeps overwriting).
                    let mut v = self_id;
                    for num9 in num7..PER_ROW as isize {
                        if let Some(w) = array2.get(num9, n) {
                            v = w;
                        }
                    }
                    v
                }
            };
            let right = match array2.get(num7 + 1, n) {
                Some(v) => v,
                None => {
                    // The first emote of the row at or before this column (the loop runs down to 0 and keeps overwriting).
                    let mut v = self_id;
                    for num10 in (0..=num7).rev() {
                        if let Some(w) = array2.get(num10, n) {
                            v = w;
                        }
                    }
                    v
                }
            };
            let up_v = match array2.get(num7, n - 1) {
                Some(v) => v,
                None => {
                    // The nearest emote above in this column.
                    let mut v = self_id;
                    for num11 in (0..n).rev() {
                        if let Some(w) = array2.get(num7, num11) {
                            v = w;
                            break;
                        }
                    }
                    v
                }
            };
            let down = match array2.get(num7, n + 1) {
                Some(v) => v,
                None => {
                    // The nearest emote below in this column; none means the back point (the fallback of cs 500-503).
                    let mut v = self_id;
                    for num12 in (n + 1)..rows {
                        if let Some(w) = array2.get(num7, num12) {
                            v = w;
                            break;
                        }
                    }
                    if v == self_id {
                        v = down_fallback;
                    }
                    v
                }
            };

            let p = pt_mut(store, id);
            p.left = left;
            p.right = right;
            p.up = up_v;
            p.down = down;
        }
    }

    EmotesLayoutOut { back_button_command: BACK_BUTTON_COMMAND, ids }
}

/// `SetupGamepadPoints(spriteBatch)` (UIEmotesMenu.cs 508-643). Nothing calls it in vanilla (`Draw` calls
/// [`setup_gamepad_points`] only); it is ported as written. Its own quirks: the first emote of the first group has `Up = -1`;
/// a row below the first gets `Up` from the previous groups' widths (the loop `while num11 > 0`, which never reads group 0);
/// the group padding `num2 += 14 - num8`; and `Points[3001].Up` is the last column-0 point of a row.
pub fn setup_gamepad_points_legacy(store: &mut dyn PointStore, ctx: &PointCtx, input: &EmotesLayoutIn) -> EmotesLayoutOut {
    let mut ids = Vec::new();
    set_position(store, ctx, BACK_POINT, input.back_center);
    pt_mut(store, BACK_POINT).unlink();
    pt_mut(store, BACK_POINT).up = BACK_POINT + 1;
    let mut num2 = BACK_POINT + 1;
    let snaps = snaps_in_view(input, ctx);

    let mut num4: usize = 0;
    let (groups, _) = groups_and_rows(&snaps);
    let len = groups.len();
    for k in 0..len {
        let list2 = &groups[k];
        let count = list2.len();
        let num7 = count / PER_ROW + usize::from(count % PER_ROW > 0);
        let num8 = if count % PER_ROW != 0 { count % PER_ROW } else { PER_ROW };
        for l in 0..count {
            let p = num2;
            pt_mut(store, p).unlink();
            set_position(store, ctx, p, list2[l].position);
            let num9 = if l / PER_ROW == num7 - 1 && count % PER_ROW != 0 { count % PER_ROW } else { PER_ROW };
            let num10 = l % PER_ROW;

            let mut left = p - 1;
            let mut right = p + 1;
            let mut up = p - 14;
            let mut down = p + 14;
            if num10 == num9 - 1 {
                right = p - num9 as i32 + 1;
            }
            if num10 == 0 {
                left = p + num9 as i32 - 1;
            }
            if num10 == 0 {
                pt_mut(store, BACK_POINT).up = p;
            }
            if l < PER_ROW {
                if num4 == 0 {
                    up = -1;
                } else {
                    up = p - 14;
                    if num10 >= num4 {
                        up -= 14;
                    }
                    let mut num11 = k as isize - 1;
                    while num11 > 0 && groups[num11 as usize].len() <= num10 {
                        up -= 14;
                        num11 -= 1;
                    }
                }
            }
            let back = BACK_POINT;
            if k == len - 1 {
                if l / PER_ROW < num7 - 1 && num10 >= count % PER_ROW {
                    down = back;
                }
                if l / PER_ROW == num7 - 1 {
                    down = back;
                }
            } else if l / PER_ROW == num7 - 1 {
                down = p + 14;
                let mut m = k + 1;
                while m < len && groups[m].len() <= num10 {
                    down += 14;
                    m += 1;
                }
            } else if num10 >= num8 {
                down = p + 28;
                let mut n = k + 1;
                while n < len && groups[n].len() <= num10 {
                    down += 14;
                    n += 1;
                }
            }

            let point = pt_mut(store, p);
            point.left = left;
            point.right = right;
            point.up = up;
            point.down = down;
            ids.push(p);
            num2 += 1;
        }
        num4 = num8;
        let num5 = PER_ROW - num4;
        num2 += num5 as i32;
    }

    EmotesLayoutOut { back_button_command: BACK_BUTTON_COMMAND, ids }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad_helper::fixture::{ctx, snap, MapStore};
    use crate::gamepad_helper::{END_DOWN, END_LEFT, END_RIGHT};
    use crate::ui_link::UILinkPoint;

    fn store() -> MapStore {
        MapStore::with_points(3000, 100, 1005)
    }

    fn clip_all() -> ClipRect {
        ClipRect { x: 0, y: 0, width: 10_000, height: 10_000 }
    }

    /// A group of `count` snaps named `Group {g}`, IDs 0.., at `(k, 10 * g)`.
    fn group(g: i32, count: i32) -> Vec<ElementPoint> {
        (0..count).map(|k| snap(&format!("Group {g}"), k, k as f32, 10.0 * g as f32)).collect()
    }

    fn run(snaps: &[ElementPoint], clip: ClipRect) -> (MapStore, EmotesLayoutOut) {
        let mut s = store();
        let c = ctx();
        let out = setup_gamepad_points(&mut s, &c, &EmotesLayoutIn { snap_points: snaps, back_center: (7.0, 8.0), container_clip: clip });
        (s, out)
    }

    fn links(s: &MapStore, id: i32) -> (i32, i32, i32, i32) {
        let p: &UILinkPoint = s.point(id).expect("point present");
        (p.left, p.right, p.up, p.down)
    }

    #[test]
    fn groups_are_sorted_by_id_and_filtered_by_name() {
        let mut snaps = group(2, 3);
        snaps.push(snap("Group 1", 9, 0.0, 0.0));
        snaps.push(snap("Back", 0, 0.0, 0.0));
        snaps.push(snap("Group 2", 1, 0.0, 0.0));
        let g = get_emote_group(&snaps, 2);
        assert_eq!(g.iter().map(|s| s.id).collect::<Vec<_>>(), vec![0, 1, 1, 2]);
        assert!(get_emote_group(&snaps, 5).is_empty());
    }

    /// Groups 0 (3 emotes), 2 (15) and 3 (1); group 1 is empty. Rows: group 0 is row 0; group 2 rows 1-2 (its 15th emote at
    /// row 2 column 0); group 3 is row 3. Row-major IDs: 3002-3004 (row 0), 3005-3018 (row 1), 3019 (row 2), 3020 (row 3).
    /// Expected links, derived from cs 398-505 (the C# loops read the same grid): see the comments per point.
    #[test]
    fn three_groups_with_a_partial_row_and_a_wrap() {
        let mut snaps = group(0, 3);
        snaps.extend(group(2, 15));
        snaps.extend(group(3, 1));
        let (s, out) = run(&snaps, clip_all());
        assert_eq!(out.back_button_command, 1);
        assert_eq!(out.ids, (3002..=3020).collect::<Vec<i32>>());

        // The back point: Up is the last column-0 ID (3020, row 3); Down and the sides keep the unlink values.
        let b = s.point(3001).unwrap();
        assert_eq!((b.left, b.right, b.up, b.down), (END_LEFT, END_RIGHT, 3020, END_DOWN));
        // Row 0: 3002 left wraps to 3004 (the last emote of row 0), right 3003, up stays on itself, down 3005.
        assert_eq!(links(&s, 3002), (3004, 3003, 3002, 3005));
        // 3003: its neighbours; down 3006.
        assert_eq!(links(&s, 3003), (3002, 3004, 3003, 3006));
        // 3004 (row 0, column 2): right has no emote to the right, so it takes the first emote of the row (3002).
        assert_eq!(links(&s, 3004), (3003, 3002, 3004, 3007));
        // 3005 (row 1, column 0): left wraps to 3018 (the row's last), up is 3002 (the emote above), down is 3019 (row 2).
        assert_eq!(links(&s, 3005), (3018, 3006, 3002, 3019));
        // 3006: down finds nothing below in column 1 (row 2 and row 3 have only column 0), so Down is the back point 3001.
        assert_eq!(links(&s, 3006), (3005, 3007, 3003, 3001));
        // 3007: the same, column 2.
        assert_eq!(links(&s, 3007), (3006, 3008, 3004, 3001));
        // 3018 (row 1, column 13): right wraps to 3005 (row 1, column 0), left 3017, up stays on itself, down 3001.
        assert_eq!(links(&s, 3018), (3017, 3005, 3018, 3001));
        // 3019 (row 2, column 0): the row has one emote, so left and right stay on itself; up 3005, down 3020.
        assert_eq!(links(&s, 3019), (3019, 3019, 3005, 3020));
        // 3020 (row 3, column 0): alone in its row and column; Down has no emote below, so Down is 3001.
        assert_eq!(links(&s, 3020), (3020, 3020, 3019, 3001));
    }

    /// A group of exactly 14 is one full row: the first and last emote wrap to each other.
    #[test]
    fn a_full_row_of_fourteen_wraps_on_both_sides() {
        let snaps = group(0, 14);
        let (s, out) = run(&snaps, clip_all());
        assert_eq!(out.ids, (3002..=3015).collect::<Vec<i32>>());
        assert_eq!(links(&s, 3002), (3015, 3003, 3002, 3001));
        assert_eq!(links(&s, 3015), (3014, 3002, 3015, 3001));
        // The back point's Up is the last column-0 ID: 3002.
        assert_eq!(s.point(3001).unwrap().up, 3002);
    }

    /// Fifteen emotes in one group: 14 in row 0 and one in row 1, column 0. The 15th has Up on the row above and wraps.
    #[test]
    fn a_fifteenth_emote_starts_a_second_row() {
        let snaps = group(4, 15);
        let (s, _) = run(&snaps, clip_all());
        // 3016 (row 1, column 0): Up is 3002 (row 0 column 0), Left and Right on itself (alone in its row), Down the back point.
        assert_eq!(links(&s, 3016), (3016, 3016, 3002, 3001));
        // 3002's Down is 3016 (the emote below in column 0).
        assert_eq!(links(&s, 3002).3, 3016);
        // 3003 (row 0, column 1): Down finds nothing in column 1, so it goes to the back point.
        assert_eq!(links(&s, 3003).3, 3001);
    }

    /// No emotes (every group empty, or every snap outside the clip): only the back point is set, and its Up is the 0 of the
    /// empty `up` local (not the 3002 written at the start).
    #[test]
    fn an_empty_menu_sets_the_back_point_only() {
        let (s, out) = run(&[], clip_all());
        assert!(out.ids.is_empty());
        assert_eq!(s.point(3001).unwrap().up, 0);
        assert_eq!(s.point(3002).unwrap().position, (0.0, 0.0));
    }

    /// Points outside the container's clip are removed before the groups are made (cs 495-506): the second emote is outside,
    /// so the group has 2 emotes and the IDs stop at 3003.
    #[test]
    fn a_snap_outside_the_clip_is_dropped() {
        let mut snaps = group(0, 3);
        snaps[1].position = (500.0, 0.0);
        let clip = ClipRect { x: 0, y: 0, width: 100, height: 100 };
        let (s, out) = run(&snaps, clip);
        assert_eq!(out.ids, vec![3002, 3003]);
        // The two emotes are 3002 (position 0) and 3003 (the third snap, at position (2, 0)).
        assert_eq!(s.point(3003).unwrap().position, (2.0, 0.0));
        assert_eq!(links(&s, 3002), (3003, 3003, 3002, 3001));
    }

    /// The positions go through `SetPosition` (times `UIScale`), and the back point takes its centre the same way.
    #[test]
    fn positions_are_scaled_by_ui_scale() {
        let snaps = group(0, 1);
        let mut s = store();
        let mut c = ctx();
        c.ui_scale = 2.0;
        setup_gamepad_points(&mut s, &c, &EmotesLayoutIn { snap_points: &snaps, back_center: (7.0, 8.0), container_clip: clip_all() });
        assert_eq!(s.point(3001).unwrap().position, (14.0, 16.0));
        assert_eq!(s.point(3002).unwrap().position, (0.0, 0.0));
    }

    /// The legacy function (never called): one group of three. Row 0 only: Up -1 (first group, first row), Down the back point,
    /// Left and Right wrap at the ends; the back point's Up is the last column-0 emote (3002).
    #[test]
    fn legacy_single_group_of_three() {
        let snaps = group(0, 3);
        let mut s = store();
        let out = setup_gamepad_points_legacy(&mut s, &ctx(), &EmotesLayoutIn { snap_points: &snaps, back_center: (7.0, 8.0), container_clip: clip_all() });
        assert_eq!(out.ids, vec![3002, 3003, 3004]);
        assert_eq!(links(&s, 3002), (3004, 3003, -1, 3001));
        assert_eq!(links(&s, 3003), (3002, 3004, -1, 3001));
        assert_eq!(links(&s, 3004), (3003, 3002, -1, 3001));
        assert_eq!(s.point(3001).unwrap().up, 3002);
    }
}
