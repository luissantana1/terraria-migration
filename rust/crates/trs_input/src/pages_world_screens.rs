//! The world and character list screens' gamepad points (plan 71, sub-step 9c7b): `UICharacterSelect.SetupGamepadPoints`
//! (cs 219-311), `UIWorldSelect.SetupGamepadPoints` (cs 254-349), `UIWorldCreation.SetupGamepadPoints` (cs 1195-1378),
//! `UIWorldCreationAdvanced.SetupGamepadPoints` (cs 507-535), `UIWorldCreationAdvancedSecretSeedsList.SetupGamepadPoints`
//! (cs 449-462), and the `UIWorldLoad` points (`OnActivate` from cs 37, `UpdateGamepadSquiggle` from cs 122).
//!
//! The points 3000-3099 belong to page 1004 (`UILinksInitializer.cs` 1903-1906), which the navigator holds already, so the
//! functions here link them and write their positions through [`PointStore`]. The screen's snap points come from the
//! caller as [`ElementPoint`] values (the same mapping as 9c7a: `trs_ui`'s `get_snap_points` in tree order). The panel and
//! button positions the C# reads (`GetInnerDimensions().ToRectangle().Center`, `GetSnapPoint`) are the caller's too.
//!
//! The grid of the two list screens (`UICharacterSelect` and `UIWorldSelect`) is one function: the columns are the snap
//! names in C# order (`Play`, `Favorite`, `Cloud`, then `Seed` for the worlds only, then `Rename`, `Delete`).
//!
//! Vanilla quirks kept (the C# as written): the list screens' `array[item.Id, column]` throws when an ID is outside the
//! list (IndexOutOfRange; a panic here); the world creation's `if (true)` keeps only its first branch (the `else` is dead);
//! an empty group (`array[0]`, `array3[^1]`) and an empty grid (`array[0, GetLength(1) - 1]`, which `UILinkPoint[pointsPerLine, 0]`
//! throws on) panic as in C#. The C# `List.Sort` of the groups is not stable and the port's is: the snap IDs of a group are
//! distinct, so no difference is expected.
//!
//! Outputs: `ChangePoint` and the `Shortcuts` writes are returned, and the caller applies them (`ChangePoint` after the
//! call, as in 9c7a). `UILinkPointNavigator.ChangePoint` in the middle of a C# method is not observable by the rest of that
//! method (the rest reads no `CurrentPoint`), so applying it at the end is the same.
//!
//! Vanilla differences: none intended.

use crate::gamepad_helper::{
    closest_point_in_range, create_point_grid, get_link_point, make_link_point, ordered_points_by_category, pair_left_right, pair_up_down,
    pt_mut, remove_points_out_of_view, set_position, ClipRect, ElementPoint, Grid, PointCtx, PointStore,
};

/// The first point of the screen's page-1004 range (`UILinkPointNavigator.Points[3000]`, every screen here starts at it).
pub const FIRST_POINT: i32 = 3000;

/// `UILinkPointNavigator.Shortcuts.BackButtonCommand` of the character and world lists (cs 221 and 256): 1 and 2.
/// The world creation and its advanced and secret seed screens use 7 (`IHaveBackButtonCommand`, `FancyExit` case 7).
pub const BACK_COMMAND_WORLD_CREATION: i32 = 7;

/// The two list screens: the character list (`UICharacterSelect`) and the world list (`UIWorldSelect`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListScreen {
    Characters,
    Worlds,
}

impl ListScreen {
    /// `BackButtonCommand` (cs 221 for characters, 256 for worlds).
    pub fn back_button_command(self) -> i32 {
        match self {
            ListScreen::Characters => 1,
            ListScreen::Worlds => 2,
        }
    }

    /// The column names of the grid, in the C# order of the `foreach` passes (`array[.., 0..]`).
    pub fn columns(self) -> &'static [&'static str] {
        match self {
            ListScreen::Characters => &["Play", "Favorite", "Cloud", "Rename", "Delete"],
            ListScreen::Worlds => &["Play", "Favorite", "Cloud", "Seed", "Rename", "Delete"],
        }
    }
}

/// The inputs of a list screen's `SetupGamepadPoints`.
pub struct ListScreenInput<'a> {
    /// `GetSnapPoints()` of the screen, in tree order.
    pub snap_points: &'a [ElementPoint],
    /// `_backPanel.GetInnerDimensions().ToRectangle().Center.ToVector2()`: the panel's inner rectangle centre (the
    /// caller uses integer `Rectangle` arithmetic: `X + Width / 2`, `Y + Height / 2`).
    pub back_center: (f32, f32),
    /// `_newPanel.GetInnerDimensions().ToRectangle().Center.ToVector2()`.
    pub new_center: (f32, f32),
    /// `_containerPanel.GetClippingRectangle(spriteBatch)`, device pixels.
    pub container_clip: ClipRect,
    /// `_playerList.Count` (characters) or `_worldList.Count` (worlds).
    pub count: usize,
}

/// What a list screen's setup changes outside the points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListScreenOut {
    /// `Shortcuts.BackButtonCommand`.
    pub back_button_command: i32,
    /// `Shortcuts.FANCYUI_HIGHEST_INDEX` (the last point id that the grid used); `None` when no grid point was made, and the
    /// caller then keeps its value.
    pub fancyui_highest_index: Option<i32>,
    /// The ids the screen linked, in C# order (3000, 3001, then the grid's points, column by column).
    pub ids: Vec<i32>,
    /// `ChangePoint(3001)` of the empty-list rule (cs 309-310), when it applies.
    pub change_point: Option<i32>,
}

/// `SetupGamepadPoints` of `UICharacterSelect` (cs 219-311) and `UIWorldSelect` (cs 254-349).
pub fn setup_list_screen(store: &mut dyn PointStore, ctx: &PointCtx, screen: ListScreen, input: &ListScreenInput) -> ListScreenOut {
    let num = FIRST_POINT;
    set_position(store, ctx, num, input.back_center);
    set_position(store, ctx, num + 1, input.new_center);
    pt_mut(store, num).unlink();
    pt_mut(store, num).right = num + 1;
    pt_mut(store, num + 1).unlink();
    pt_mut(store, num + 1).left = num;

    let mut snaps: Vec<ElementPoint> = input.snap_points.to_vec();
    remove_points_out_of_view(&mut snaps, input.container_clip, ctx.ui_scale);

    let columns = screen.columns();
    let n = input.count;
    // `array[item.Id, column] = item` for each pass: a later snap with the same name and ID replaces an earlier one.
    let mut array: Vec<Vec<Option<ElementPoint>>> = vec![vec![None; columns.len()]; n];
    for (column, name) in columns.iter().enumerate() {
        for s in snaps.iter().filter(|s| s.name == *name) {
            assert!(s.id >= 0 && (s.id as usize) < n, "IndexOutOfRangeException: array[{}, {column}]", s.id);
            array[s.id as usize][column] = Some(s.clone());
        }
    }

    let mut num2 = num + 2;
    let mut last_in_row = vec![-1i32; n];
    let mut ids = vec![num, num + 1];
    let mut highest = None;
    for column in 0..columns.len() {
        let mut above = -1i32;
        for row in 0..n {
            let Some(snap) = array[row][column].clone() else { continue };
            let id = num2;
            pt_mut(store, id).unlink();
            set_position(store, ctx, id, snap.position);
            if above != -1 {
                pt_mut(store, id).up = above;
                pt_mut(store, above).down = id;
            }
            if last_in_row[row] != -1 {
                pt_mut(store, id).left = last_in_row[row];
                pt_mut(store, last_in_row[row]).right = id;
            }
            pt_mut(store, id).down = num;
            if column == 0 {
                pt_mut(store, num).up = id;
                pt_mut(store, num + 1).up = id;
            }
            above = id;
            last_in_row[row] = id;
            highest = Some(id);
            ids.push(id);
            num2 += 1;
        }
    }

    let change_point = if ctx.using_gamepad_ui && n == 0 && ctx.current_point > num + 1 { Some(num + 1) } else { None };
    ListScreenOut { back_button_command: screen.back_button_command(), fancyui_highest_index: highest, ids, change_point }
}

/// The snap point a name is read from in the world creation's `switch` (a later snap with the name replaces an earlier one).
fn last_named<'a>(snaps: &'a [ElementPoint], name: &str) -> Option<&'a ElementPoint> {
    snaps.iter().filter(|s| s.name == name).last()
}

/// `LoopHorizontalLineLinks`: the interior points link both ways to their neighbours (the ends are left to the caller's links).
fn loop_horizontal_line(store: &mut dyn PointStore, line: &[i32]) {
    for i in 1..line.len().saturating_sub(1) {
        pt_mut(store, line[i - 1]).right = line[i];
        pt_mut(store, line[i]).left = line[i - 1];
        pt_mut(store, line[i]).right = line[i + 1];
        pt_mut(store, line[i + 1]).left = line[i];
    }
}

/// `EstablishUpDownRelationship(topSide, bottomSide)`: the longer side's entries use the last entry of the
/// shorter one. An empty side with a non-empty other side is an IndexOutOfRange in C#, and a panic here.
fn establish_up_down(store: &mut dyn PointStore, top: &[i32], bottom: &[i32]) {
    let index = |i: usize, len: usize| -> usize {
        assert!(len > 0, "IndexOutOfRangeException: empty side");
        i.min(len - 1)
    };
    let num = top.len().max(bottom.len());
    for i in 0..num {
        let t = top[index(i, top.len())];
        let b = bottom[index(i, bottom.len())];
        pt_mut(store, t).down = b;
        pt_mut(store, b).up = t;
    }
}

/// The world creation's link points as `SetupGamepadPoints` makes them (cs 1195-1378), with the `if (true)` branch of the
/// vertical links (the `else` is dead code in C#).
pub struct WorldCreateInput<'a> {
    /// `GetSnapPoints()` of the screen, in tree order. Names: `Back`, `Create`, `Name`, `Seed`, `RandomizeName`,
    /// `RandomizeSeed`, and the groups `size`, `difficulty`, `evil` (the option buttons).
    pub snap_points: &'a [ElementPoint],
}

/// `SetupGamepadPoints` of `UIWorldCreation` (cs 1195-1378): the ids 3000-3005 are back, create, randomize name, name,
/// randomize seed and seed; then the size, difficulty and evil groups, in that order.
pub fn setup_world_creation(store: &mut dyn PointStore, ctx: &PointCtx, input: &WorldCreateInput) -> WorldCreateOutput {
    let snaps = input.snap_points;
    let back = last_named(snaps, "Back").expect("NullReferenceException: Back snap point");
    let create = last_named(snaps, "Create").expect("NullReferenceException: Create snap point");
    let rand_name = last_named(snaps, "RandomizeName").expect("NullReferenceException: RandomizeName snap point");
    let name = last_named(snaps, "Name").expect("NullReferenceException: Name snap point");
    let rand_seed = last_named(snaps, "RandomizeSeed").expect("NullReferenceException: RandomizeSeed snap point");
    let seed = last_named(snaps, "Seed").expect("NullReferenceException: Seed snap point");
    let size = ordered_points_by_category(snaps, "size");
    let difficulty = ordered_points_by_category(snaps, "difficulty");
    let evil = ordered_points_by_category(snaps, "evil");

    let b = make_link_point(store, ctx, FIRST_POINT, back);
    let c = make_link_point(store, ctx, FIRST_POINT + 1, create);
    let rn = make_link_point(store, ctx, FIRST_POINT + 2, rand_name);
    let nm = make_link_point(store, ctx, FIRST_POINT + 3, name);
    let rs = make_link_point(store, ctx, FIRST_POINT + 4, rand_seed);
    let sd = make_link_point(store, ctx, FIRST_POINT + 5, seed);
    let mut next = FIRST_POINT + 6;
    let size_ids = make_group(store, ctx, &mut next, &size);
    let difficulty_ids = make_group(store, ctx, &mut next, &difficulty);
    let evil_ids = make_group(store, ctx, &mut next, &evil);

    loop_horizontal_line(store, &size_ids);
    loop_horizontal_line(store, &difficulty_ids);
    establish_up_down(store, &size_ids, &difficulty_ids);
    for &id in &size_ids {
        pt_mut(store, id).up = sd;
    }

    loop_horizontal_line(store, &evil_ids);
    establish_up_down(store, &difficulty_ids, &evil_ids);
    for &id in &evil_ids {
        pt_mut(store, id).down = b;
    }
    let last_evil = *evil_ids.last().expect("IndexOutOfRangeException: array3[^1]");
    pt_mut(store, last_evil).down = c;
    pt_mut(store, c).up = last_evil;
    pt_mut(store, b).up = evil_ids[0];

    pt_mut(store, c).left = b;
    pt_mut(store, b).right = c;
    pt_mut(store, nm).down = sd;
    pt_mut(store, nm).left = rn;
    pt_mut(store, rn).right = nm;
    pt_mut(store, sd).up = nm;
    let first_size = *size_ids.first().expect("IndexOutOfRangeException: array[0]");
    pt_mut(store, sd).down = first_size;
    pt_mut(store, sd).left = rs;
    pt_mut(store, rs).right = sd;
    pt_mut(store, rs).up = rn;
    pt_mut(store, rs).down = first_size;
    pt_mut(store, rn).down = rs;

    let mut ids = vec![b, c, rn, nm, rs, sd];
    ids.extend(size_ids);
    ids.extend(difficulty_ids);
    ids.extend(evil_ids);
    WorldCreateOutput { back_button_command: BACK_COMMAND_WORLD_CREATION, ids }
}

/// `SetPosition` and `Unlink` of each point of a group, in order: the IDs run on from `next`.
fn make_group(store: &mut dyn PointStore, ctx: &PointCtx, next: &mut i32, group: &[ElementPoint]) -> Vec<i32> {
    group
        .iter()
        .map(|s| {
            let id = make_link_point(store, ctx, *next, s);
            *next += 1;
            id
        })
        .collect()
}

/// What `UIWorldCreation.SetupGamepadPoints` changes outside the points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldCreateOutput {
    pub back_button_command: i32,
    /// The ids the screen linked, in C# order.
    pub ids: Vec<i32>,
}

/// The inputs of `UIWorldCreationAdvanced.SetupGamepadPoints`: the back, seed plate and random buttons (`GetLinkPoint`:
/// `None` for a button without a snap point, and its ID is still used up, as the C# `currentID++` does), and the option list.
pub struct AdvancedInput<'a> {
    pub back: Option<&'a ElementPoint>,
    pub seed_plate: Option<&'a ElementPoint>,
    pub random: Option<&'a ElementPoint>,
    /// `_optionList.GetSnapPoints()`: six per line.
    pub options: &'a [ElementPoint],
}

/// `SetupGamepadPoints` of `UIWorldCreationAdvanced` (cs 507-535) and of the secret seeds list (cs 449-462): the result of
/// the screen's points, with the closest-point move of the last step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeedScreenOut {
    pub back_button_command: i32,
    /// The ids the screen linked (the buttons that exist, then the grid's points).
    pub ids: Vec<i32>,
    /// `MoveToVisuallyClosestPoint(3000, currentID)` (cs 532): `ChangePoint` to this id, when the current point is outside.
    pub change_point: Option<i32>,
}

/// `SetupGamepadPoints` of `UIWorldCreationAdvanced` (cs 507-535).
pub fn setup_advanced(store: &mut dyn PointStore, ctx: &PointCtx, input: &AdvancedInput) -> SeedScreenOut {
    let num = FIRST_POINT;
    let mut current = num;
    let link = get_link_point(store, ctx, current, input.back);
    current += 1;
    let seed = get_link_point(store, ctx, current, input.seed_plate);
    current += 1;
    let random = get_link_point(store, ctx, current, input.random);
    current += 1;
    let grid_start = current;
    let grid = create_point_grid(store, ctx, &mut current, input.options, 6, seed, None, None, link);
    pair_left_right(store, random, seed);
    let down = grid.get(0, 0);
    pair_up_down(store, random, down);
    pair_up_down(store, seed, down);
    let up = last_row_first_column(&grid);
    pair_up_down(store, up, link);
    let ids = button_ids(&[link, seed, random]).into_iter().chain(grid_start..current).collect();
    SeedScreenOut { back_button_command: BACK_COMMAND_WORLD_CREATION, ids, change_point: closest_point_in_range(store, ctx, num, current) }
}

/// `SetupGamepadPoints` of `UIWorldCreationAdvancedSecretSeedsList` (cs 449-462): the back button, then one column of seeds.
///
/// VANILLA DIFFERENCE (user decision 2026-12-17): with no seed in the list, vanilla throws at cs 458
/// (`array[0, array.GetLength(1) - 1]` on a grid with no rows: IndexOutOfRangeException), after it has made the back
/// button's point (cs 455). This port makes it a no-op instead: no point is made or linked, the navigator's current
/// point does not move, and the result is the back command only (7, set first at cs 451) with no ids and no
/// `ChangePoint`. The page is left without gamepad points.
pub fn setup_secret_seeds(store: &mut dyn PointStore, ctx: &PointCtx, back: Option<&ElementPoint>, worlds: &[ElementPoint]) -> SeedScreenOut {
    if worlds.is_empty() {
        return SeedScreenOut { back_button_command: BACK_COMMAND_WORLD_CREATION, ids: Vec::new(), change_point: None };
    }
    let num = FIRST_POINT;
    let mut current = num;
    let link = get_link_point(store, ctx, current, back);
    current += 1;
    let grid_start = current;
    let grid = create_point_grid(store, ctx, &mut current, worlds, 1, None, None, None, link);
    let up = last_row_first_column(&grid);
    pair_up_down(store, up, link);
    let ids = button_ids(&[link]).into_iter().chain(grid_start..current).collect();
    SeedScreenOut { back_button_command: BACK_COMMAND_WORLD_CREATION, ids, change_point: closest_point_in_range(store, ctx, num, current) }
}

/// `array[0, array.GetLength(1) - 1]`: the first column of the last row (IndexOutOfRange in C# for an empty grid).
fn last_row_first_column(grid: &Grid) -> Option<i32> {
    assert!(grid.rows > 0, "IndexOutOfRangeException: array[0, -1]");
    grid.get(0, grid.rows - 1)
}

fn button_ids(buttons: &[Option<i32>]) -> Vec<i32> {
    buttons.iter().flatten().copied().collect()
}

/// `UIWorldLoad.OnActivate` (cs 37): when the gamepad UI is on, point 3000 is unlinked and the point changes to it.
/// Returns the `ChangePoint` target.
pub fn world_load_activate(store: &mut dyn PointStore, ctx: &PointCtx) -> Option<i32> {
    if !ctx.using_gamepad_ui {
        return None;
    }
    pt_mut(store, FIRST_POINT).unlink();
    Some(FIRST_POINT)
}

/// The squiggle's offset from the screen centre (`UpdateGamepadSquiggle`, cs 122): a figure of eight of 30 by 15 pixels,
/// lowered by 20. `time` is `Main.GlobalTimeWrappedHourly`. The float order is C#'s: `t * (PI * 2)`, then `* 2` for the
/// sine; each trig call is in double and cast back to float.
pub fn squiggle_offset(time: f32) -> (f32, f32) {
    let tau = std::f32::consts::PI * 2.0;
    let a = time * tau;
    let b = time * tau * 2.0;
    let x = (a as f64).cos() as f32 * 30.0;
    let y = (b as f64).sin() as f32 * 15.0 + 20.0;
    (x, y)
}

/// `UpdateGamepadSquiggle` (cs 122): point 3000 is unlinked and set at the screen centre plus the squiggle offset.
/// `screen` is `Main.screenWidth`, `Main.screenHeight` (device pixels, as C# `Vector2(screenWidth, screenHeight) / 2f`).
pub fn update_gamepad_squiggle(store: &mut dyn PointStore, ctx: &PointCtx, time: f32, screen: (i32, i32)) {
    let (ox, oy) = squiggle_offset(time);
    let centre = (screen.0 as f32 / 2.0, screen.1 as f32 / 2.0);
    pt_mut(store, FIRST_POINT).unlink();
    set_position(store, ctx, FIRST_POINT, (centre.0 + ox, centre.1 + oy));
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad_helper::fixture::{ctx, snap, MapStore};
    use crate::gamepad_helper::{END_DOWN, END_LEFT, END_RIGHT, END_UP};

    /// The navigator's page-1004 points 3000..3100.
    fn store() -> MapStore {
        MapStore::with_points(3000, 100, 1004)
    }

    fn at(current: i32) -> PointCtx {
        PointCtx { current_point: current, ..ctx() }
    }

    /// (left, right, up, down) of a point.
    fn links(s: &MapStore, id: i32) -> (i32, i32, i32, i32) {
        let p = &s.0[&id];
        (p.left, p.right, p.up, p.down)
    }

    fn input<'a>(snaps: &'a [ElementPoint], count: usize) -> ListScreenInput<'a> {
        ListScreenInput {
            snap_points: snaps,
            back_center: (100.0, 800.0),
            new_center: (700.0, 800.0),
            container_clip: ClipRect { x: 0, y: 0, width: 1000, height: 600 },
            count,
        }
    }

    /// Two players: Play (column 0, x 100), Favorite (x 150), Cloud (x 200), Rename (x 250), Delete (x 300). Player 0 at
    /// y 100, player 1 at y 300.
    fn two_player_snaps() -> Vec<ElementPoint> {
        let names = ["Play", "Favorite", "Cloud", "Rename", "Delete"];
        let mut v = Vec::new();
        for (c, name) in names.iter().enumerate() {
            for p in 0..2 {
                v.push(snap(name, p, 100.0 + 50.0 * c as f32, 100.0 + 200.0 * p as f32));
            }
        }
        v
    }

    #[test]
    fn character_list_links_hand_derived_for_two_players() {
        // Grid from 3002, column by column: Play 3002 (p0), 3003 (p1); Favorite 3004, 3005; Cloud 3006, 3007;
        // Rename 3008, 3009; Delete 3010, 3011. Within a column Down goes to the next row, and the last row's Down is the
        // back button 3000. Within a row, Left goes to the previous column. Column 0 sets 3000's and 3001's Up, and the
        // last write (the player 1 Play, 3003) stays.
        let snaps = two_player_snaps();
        let mut s = store();
        let out = setup_list_screen(&mut s, &at(3000), ListScreen::Characters, &input(&snaps, 2));
        assert_eq!(out.back_button_command, 1);
        assert_eq!(out.fancyui_highest_index, Some(3011));
        assert_eq!(out.change_point, None);
        assert_eq!(out.ids, (3000..3012).collect::<Vec<i32>>());
        assert_eq!(links(&s, 3000), (END_LEFT, 3001, 3003, END_DOWN));
        assert_eq!(links(&s, 3001), (3000, END_RIGHT, 3003, END_DOWN));
        assert_eq!(links(&s, 3002), (END_LEFT, 3004, END_UP, 3003));
        assert_eq!(links(&s, 3003), (END_LEFT, 3005, 3002, 3000));
        assert_eq!(links(&s, 3004), (3002, 3006, END_UP, 3005));
        assert_eq!(links(&s, 3005), (3003, 3007, 3004, 3000));
        assert_eq!(links(&s, 3006), (3004, 3008, END_UP, 3007));
        assert_eq!(links(&s, 3007), (3005, 3009, 3006, 3000));
        assert_eq!(links(&s, 3008), (3006, 3010, END_UP, 3009));
        assert_eq!(links(&s, 3009), (3007, 3011, 3008, 3000));
        assert_eq!(links(&s, 3010), (3008, END_RIGHT, END_UP, 3011));
        assert_eq!(links(&s, 3011), (3009, END_RIGHT, 3010, 3000));
        // SetPosition at UI scale 1: the Play snap of player 0 and the Rename snap of player 1.
        assert_eq!(s.0[&3002].position, (100.0, 100.0));
        assert_eq!(s.0[&3009].position, (250.0, 300.0));
    }

    #[test]
    fn empty_character_list_moves_to_the_new_button_when_the_current_point_is_past_it() {
        let snaps = two_player_snaps();
        let mut s = store();
        let out = setup_list_screen(&mut s, &at(3050), ListScreen::Characters, &input(&snaps[..0], 0));
        assert_eq!(out.fancyui_highest_index, None);
        assert_eq!(out.change_point, Some(3001));
        assert_eq!(out.ids, vec![3000, 3001]);
        assert_eq!(links(&s, 3000), (END_LEFT, 3001, END_UP, END_DOWN));
        // At or below 3001 nothing changes.
        let mut s = store();
        let out = setup_list_screen(&mut s, &at(3001), ListScreen::Characters, &input(&snaps[..0], 0));
        assert_eq!(out.change_point, None);
    }

    #[test]
    fn world_list_has_the_seed_column_between_cloud_and_rename() {
        // One world: Play 3002, Favorite 3003, Cloud 3004, Seed 3005, Rename 3006, Delete 3007. One row, so every
        // point's Up stays -1 and Down is the back button. Back command 2.
        let names = ["Play", "Favorite", "Cloud", "Seed", "Rename", "Delete"];
        let snaps: Vec<ElementPoint> = names.iter().enumerate().map(|(c, n)| snap(n, 0, 10.0 + 10.0 * c as f32, 50.0)).collect();
        let mut s = store();
        let out = setup_list_screen(&mut s, &at(3000), ListScreen::Worlds, &input(&snaps, 1));
        assert_eq!(out.back_button_command, 2);
        assert_eq!(out.ids, (3000..3008).collect::<Vec<i32>>());
        assert_eq!(out.fancyui_highest_index, Some(3007));
        assert_eq!(links(&s, 3000).2, 3002);
        assert_eq!(links(&s, 3002), (END_LEFT, 3003, END_UP, 3000));
        assert_eq!(links(&s, 3005), (3004, 3006, END_UP, 3000));
        assert_eq!(links(&s, 3007), (3006, END_RIGHT, END_UP, 3000));
    }

    #[test]
    fn list_snaps_outside_the_container_are_dropped() {
        // Player 0's Delete at y 700 is below the 600 high clip: it is not linked, so the Delete column has only
        // player 1, which takes the first id of that column (3010).
        let mut snaps = two_player_snaps();
        let delete0 = snaps.iter_mut().find(|p| p.name == "Delete" && p.id == 0).unwrap();
        delete0.position = (300.0, 700.0);
        let mut s = store();
        let out = setup_list_screen(&mut s, &at(3000), ListScreen::Characters, &input(&snaps, 2));
        assert_eq!(out.ids.len(), 2 + 9);
        assert_eq!(out.ids.last(), Some(&3010));
        assert_eq!(out.fancyui_highest_index, Some(3010));
        assert_eq!(links(&s, 3010), (3009, END_RIGHT, END_UP, 3000));
    }

    #[test]
    #[should_panic(expected = "IndexOutOfRangeException")]
    fn an_id_outside_the_list_throws_as_in_c_sharp() {
        let snaps = vec![snap("Play", 2, 10.0, 10.0)];
        let mut s = store();
        setup_list_screen(&mut s, &at(3000), ListScreen::Characters, &input(&snaps, 2));
    }

    fn world_creation_snaps(size: usize, difficulty: usize, evil: usize) -> Vec<ElementPoint> {
        let mut v = vec![
            snap("Back", 0, 100.0, 900.0),
            snap("Create", 0, 900.0, 900.0),
            snap("RandomizeName", 0, 300.0, 200.0),
            snap("Name", 0, 300.0, 250.0),
            snap("RandomizeSeed", 0, 300.0, 300.0),
            snap("Seed", 0, 300.0, 350.0),
        ];
        for i in 0..size {
            v.push(snap("size", i as i32, 100.0 + 40.0 * i as f32, 400.0));
        }
        for i in 0..difficulty {
            v.push(snap("difficulty", i as i32, 100.0 + 40.0 * i as f32, 500.0));
        }
        for i in 0..evil {
            v.push(snap("evil", i as i32, 100.0 + 40.0 * i as f32, 600.0));
        }
        v
    }

    #[test]
    fn world_creation_links_hand_derived_for_3_2_2_groups() {
        // Ids: 3000 Back, 3001 Create, 3002 RandomizeName, 3003 Name, 3004 RandomizeSeed, 3005 Seed; size 3006-3008;
        // difficulty 3009-3010; evil 3011-3012. A line gets its interior Left and Right only (size has one interior point,
        // 3007; difficulty and evil have none). EstablishUpDown pairs the top and bottom sides, and the longer side's
        // extra entries use the shorter side's last entry.
        let snaps = world_creation_snaps(3, 2, 2);
        let mut s = store();
        let out = setup_world_creation(&mut s, &at(3000), &WorldCreateInput { snap_points: &snaps });
        assert_eq!(out.back_button_command, 7);
        assert_eq!(out.ids, (3000..3013).collect::<Vec<i32>>());
        assert_eq!(links(&s, 3006), (END_LEFT, 3007, 3005, 3009));
        assert_eq!(links(&s, 3007), (3006, 3008, 3005, 3010));
        assert_eq!(links(&s, 3008), (3007, END_RIGHT, 3005, 3010));
        assert_eq!(links(&s, 3009), (END_LEFT, END_RIGHT, 3006, 3011));
        assert_eq!(links(&s, 3010), (END_LEFT, END_RIGHT, 3008, 3012));
        assert_eq!(links(&s, 3011), (END_LEFT, END_RIGHT, 3009, 3000));
        assert_eq!(links(&s, 3012), (END_LEFT, END_RIGHT, 3010, 3001));
        // Back: Right Create, Up the first evil point. Create: Left Back, Up the last evil point.
        assert_eq!(links(&s, 3000), (END_LEFT, 3001, 3011, END_DOWN));
        assert_eq!(links(&s, 3001), (3000, END_RIGHT, 3012, END_DOWN));
        // The names: RandomizeName (Right Name, Down RandomizeSeed), Name (Left RandomizeName, Down Seed),
        // RandomizeSeed (Up RandomizeName, Right Seed, Down size 0), Seed (Up Name, Left RandomizeSeed, Down size 0).
        assert_eq!(links(&s, 3002), (END_LEFT, 3003, END_UP, 3004));
        assert_eq!(links(&s, 3003), (3002, END_RIGHT, END_UP, 3005));
        assert_eq!(links(&s, 3004), (END_LEFT, 3005, 3002, 3006));
        assert_eq!(links(&s, 3005), (3004, END_RIGHT, 3003, 3006));
    }

    #[test]
    fn world_creation_without_evil_options_panics_as_c_sharp_does() {
        let snaps = world_creation_snaps(1, 1, 0);
        let mut s = store();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            setup_world_creation(&mut s, &at(3000), &WorldCreateInput { snap_points: &snaps });
        }));
        assert!(r.is_err(), "EstablishUpDownRelationship with an empty side throws in C#");
    }

    #[test]
    fn advanced_creation_links_seven_options_in_two_rows() {
        // Ids: 3000 Back, 3001 Seed plate, 3002 Random button, then the grid of seven at 3003..3009 (six per line: row 0
        // is 3003-3008, row 1 is 3009 in column 0). The grid's top is the seed plate, its bottom is the back button.
        let options: Vec<ElementPoint> = (0..7).map(|i| snap("opt", i, 100.0 + 50.0 * (i % 6) as f32, 300.0 + 60.0 * (i / 6) as f32)).collect();
        let back = snap("Back", 0, 50.0, 700.0);
        let seed = snap("Seed", 0, 300.0, 200.0);
        let random = snap("Random", 0, 500.0, 200.0);
        let mut s = store();
        let input = AdvancedInput { back: Some(&back), seed_plate: Some(&seed), random: Some(&random), options: &options };
        let out = setup_advanced(&mut s, &at(3000), &input);
        assert_eq!(out.back_button_command, 7);
        assert_eq!(out.ids, (3000..3010).collect::<Vec<i32>>());
        // Random pairs left with the seed plate (Random.Right = 3001, seed.Left = 3002), and up/down with the grid's first
        // cell 3003 (Random.Down = 3003). The seed plate's Down is 3003 too, so 3003's Up ends as the seed plate.
        assert_eq!(links(&s, 3002), (END_LEFT, 3001, END_UP, 3003));
        assert_eq!(links(&s, 3001), (3002, END_RIGHT, END_UP, 3003));
        // Cell (0, 0): Up is the seed plate, Right 3004, Down 3009 (row 1). Cell (0, 1): Up 3003, Down is the back button.
        assert_eq!(links(&s, 3003), (END_LEFT, 3004, 3001, 3009));
        assert_eq!(links(&s, 3009), (END_LEFT, END_RIGHT, 3003, 3000));
        // The last row's first cell is paired with the back button both ways: the back button's Up is 3009.
        assert_eq!(links(&s, 3000).2, 3009);
        // The current point (3000) is in range: no change.
        assert_eq!(out.change_point, None);
    }

    #[test]
    fn advanced_creation_moves_to_the_closest_point_when_outside() {
        let options: Vec<ElementPoint> = (0..2).map(|i| snap("opt", i, 100.0 + 50.0 * i as f32, 300.0)).collect();
        let back = snap("Back", 0, 50.0, 700.0);
        let seed = snap("Seed", 0, 300.0, 200.0);
        let random = snap("Random", 0, 500.0, 200.0);
        let mut s = store();
        let input = AdvancedInput { back: Some(&back), seed_plate: Some(&seed), random: Some(&random), options: &options };
        let mut c = at(9000);
        c.mouse = (120.0, 290.0);
        let out = setup_advanced(&mut s, &c, &input);
        // The range is 3000..3005 (the ids 3000-3004). The closest to (120, 290): option 3003 at (100, 300) (22.4 away),
        // then 3004 at (150, 300) (31.6 away).
        assert_eq!(out.change_point, Some(3003));
    }

    #[test]
    fn advanced_creation_consumes_an_id_for_a_missing_button() {
        // `GetLinkPoint(currentID++, ...)`: a missing back button still uses 3000, so the seed plate is 3001, random
        // 3002 and the grid starts at 3003.
        let options: Vec<ElementPoint> = vec![snap("opt", 0, 100.0, 300.0)];
        let seed = snap("Seed", 0, 300.0, 200.0);
        let random = snap("Random", 0, 500.0, 200.0);
        let mut s = store();
        let input = AdvancedInput { back: None, seed_plate: Some(&seed), random: Some(&random), options: &options };
        let out = setup_advanced(&mut s, &at(3000), &input);
        assert_eq!(out.ids, vec![3001, 3002, 3003]);
    }

    #[test]
    fn secret_seeds_list_is_one_column_above_the_back_button() {
        // 3000 back; the seeds 3001, 3002, 3003 in one column; the last seed's Down is the back button, its Up 3000.
        let worlds: Vec<ElementPoint> = (0..3).map(|i| snap("world", i, 200.0, 100.0 + 50.0 * i as f32)).collect();
        let back = snap("Back", 0, 50.0, 700.0);
        let mut s = store();
        let out = setup_secret_seeds(&mut s, &at(3000), Some(&back), &worlds);
        assert_eq!(out.back_button_command, 7);
        assert_eq!(out.ids, vec![3000, 3001, 3002, 3003]);
        assert_eq!(links(&s, 3001), (END_LEFT, END_RIGHT, END_UP, 3002));
        assert_eq!(links(&s, 3002), (END_LEFT, END_RIGHT, 3001, 3003));
        assert_eq!(links(&s, 3003), (END_LEFT, END_RIGHT, 3002, 3000));
        assert_eq!(links(&s, 3000).2, 3003);
        assert_eq!(out.change_point, None);
    }

    #[test]
    fn secret_seeds_list_with_no_world_is_a_no_op() {
        // VANILLA DIFFERENCE (user decision 2026-12-17): vanilla throws at cs 458. Here nothing is linked, no point is
        // made and the current point stays where it is (3000 is not moved, and 3001 does not exist).
        let back = snap("Back", 0, 50.0, 700.0);
        let mut s = store();
        let links_before: Vec<(i32, i32, i32, i32)> = s.0.values().map(|p| (p.left, p.right, p.up, p.down)).collect();
        let out = setup_secret_seeds(&mut s, &at(3000), Some(&back), &[]);
        assert_eq!(out, SeedScreenOut { back_button_command: 7, ids: Vec::new(), change_point: None });
        let links_after: Vec<(i32, i32, i32, i32)> = s.0.values().map(|p| (p.left, p.right, p.up, p.down)).collect();
        assert_eq!(links_after, links_before, "no point is linked");
        assert_eq!(links(&s, 3000), (END_LEFT, END_RIGHT, END_UP, END_DOWN), "the back point is not linked");
    }

    #[test]
    fn world_load_activate_only_with_the_gamepad() {
        let mut s = store();
        assert_eq!(world_load_activate(&mut s, &at(0)), Some(3000));
        let mut no = at(0);
        no.using_gamepad_ui = false;
        assert_eq!(world_load_activate(&mut s, &no), None);
    }

    #[test]
    fn squiggle_offsets_at_hand_values() {
        // t = 0: cos 0 = 1 and sin 0 = 0, so (30, 20).
        assert_eq!(squiggle_offset(0.0), (30.0, 20.0));
        // t = 0.25: the cosine's angle is pi/2 and the sine's is pi: (0, 20) within float rounding.
        let (x, y) = squiggle_offset(0.25);
        assert!(x.abs() < 1e-4, "{x}");
        assert!((y - 20.0).abs() < 1e-4, "{y}");
        // t = 0.125: the cosine's angle is pi/4 and the sine's is pi/2: (21.213, 35).
        let (x, y) = squiggle_offset(0.125);
        assert!((x - 30.0 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3, "{x}");
        assert!((y - 35.0).abs() < 1e-4, "{y}");
    }

    #[test]
    fn squiggle_point_sits_at_the_screen_centre_plus_the_offset() {
        // A 1280 by 720 screen at UI scale 1 and t = 0: centre (640, 360) plus (30, 20). The point is unlinked first.
        let mut s = store();
        s.0.get_mut(&3000).unwrap().left = 5;
        update_gamepad_squiggle(&mut s, &at(0), 0.0, (1280, 720));
        assert_eq!(s.0[&3000].position, (670.0, 380.0));
        assert_eq!(links(&s, 3000), (END_LEFT, END_RIGHT, END_UP, END_DOWN));
        // UI scale 2 multiplies the position (SetPosition).
        let mut c = at(0);
        c.ui_scale = 2.0;
        update_gamepad_squiggle(&mut s, &c, 0.0, (1280, 720));
        assert_eq!(s.0[&3000].position, (1340.0, 760.0));
    }
}
